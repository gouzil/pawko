//! Isolated target-directory fixture. The product copy entry stays untouched.
use super::{ROOT, album::Album, session::scope};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use pawko_album::{
    Error, Snapshot, Status, WriteAuthorized, authorize_write,
    policy::{Policy, Scope},
    services::AlbumRuntime,
    task::AlbumTask,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[cfg(feature = "n05-durable")]
#[path = "n05_durable.rs"]
mod durable;
#[path = "n05_gate.rs"]
mod gate;

const DENIED: &str = "目标目录许可不可用，未导出";
const PENDING: &str = "另存结果待核实，暂未重发";
const COPIED: &str = "目标目录另存已回读";
const TARGETS: [&str; 4] = ["positive", "revoked", "late", "lost"];

#[derive(Default)]
pub(super) struct Fixture {
    album: Option<Album>,
    policy: Policy,
    #[cfg(feature = "n05-durable")]
    journal: durable::Journal,
    preview: Option<(Scope, WriteAuthorized)>,
    held: Option<(Scope, WriteAuthorized, &'static str)>,
    calls: u32,
    step: u32,
}

struct Target {
    key: String,
    directory: PathBuf,
    scope: Scope,
    device: u64,
    inode: u64,
}

impl Target {
    fn open(root: &Path, key: String) -> Self {
        assert!(TARGETS.contains(&key.as_str()));
        let directory = root.join(&key).canonicalize().unwrap();
        assert_eq!(directory, root.canonicalize().unwrap().join(&key));
        let stat = directory.metadata().unwrap();
        assert!(stat.is_dir());
        let identity = format!("{}\0{}\0{}", directory.display(), stat.dev(), stat.ino());
        let scope = Scope {
            resource: format!("dir-{}", URL_SAFE_NO_PAD.encode(Sha256::digest(identity))),
            ..scope("album", "export.copy")
        };
        Self {
            key,
            directory,
            scope,
            device: stat.dev(),
            inode: stat.ino(),
        }
    }

    fn marker(&self, root: &Path, name: &str) -> PathBuf {
        root.join(format!("{}-{name}", self.key))
    }
}

fn snapshot(root: &Path) -> Snapshot {
    let task: AlbumTask = serde_json::from_slice(&fs::read(root.join("task")).unwrap()).unwrap();
    assert_eq!(task.resource(), "private-album");
    assert_eq!(task.snapshot().cover, 2);
    task.snapshot().clone()
}

impl Fixture {
    fn submit(
        &mut self,
        root: &Path,
        target: &Target,
        source: &Snapshot,
    ) -> (&'static str, &'static str) {
        if target.marker(root, "issued").exists() {
            return if target.marker(root, "accepted").exists() {
                (COPIED, "already_confirmed")
            } else {
                (PENDING, "already_issued")
            };
        }
        let grant = match self.preview.take() {
            Some((scope, grant)) if scope == target.scope => grant,
            Some(_) => return (DENIED, "directory_changed"),
            None => match authorize_write(&self.policy, &target.scope, source) {
                Ok(grant) => grant,
                Err(Error::NotAuthorized) => return (DENIED, "NotAuthorized"),
                Err(error) => panic!("unexpected copy authorization: {error:?}"),
            },
        };
        match grant.recheck(&self.policy, source) {
            Ok(()) => {}
            Err(Error::Revoked) => return (DENIED, "Revoked"),
            Err(error) => panic!("unexpected copy recheck: {error:?}"),
        }
        assert_eq!(source.status, Status::Done);
        let bytes = fs::read(root.join("album.html")).unwrap();
        let request = json!({
            "allowed": true, "scope": {
                "user":target.scope.user, "device":target.scope.device, "page":target.scope.page,
                "action":target.scope.action, "task":target.scope.task, "resource":target.scope.resource,
            },
            "snapshot":source, "expected_term":source.term, "expected_revision":source.revision,
            "expected_view":source.view_id, "copy":{
                "directory":target.directory, "device":target.device, "inode":target.inode,
                "name":format!("Pawko-{}.html", source.task_id), "data":STANDARD.encode(bytes),
            },
        });
        // Test-stimulus marker, not a completion receipt. Record the dispatch before the copy.
        fs::File::create_new(target.marker(root, "issued"))
            .unwrap()
            .sync_all()
            .unwrap();
        self.calls += 1;
        let reply = gate::submit(&request.to_string());
        match reply {
            "written" if target.key == "positive" => {
                fs::File::create_new(target.marker(root, "accepted")).unwrap();
                (COPIED, reply)
            }
            "written" => {
                self.held = Some((target.scope.clone(), grant, reply));
                (PENDING, "reply_held")
            }
            "unverified" => (PENDING, reply),
            _ => (DENIED, reply),
        }
    }

    pub(super) fn apply(&mut self, action: &str) -> &'static str {
        let root = PathBuf::from(ROOT).join("n05");
        let (notice, outcome) = match action {
            "preview" => {
                fs::create_dir_all(ROOT).unwrap();
                fs::create_dir(&root).unwrap();
                for key in TARGETS {
                    let dir = root.join(key);
                    fs::create_dir(&dir).unwrap();
                    fs::write(dir.join("sentinel"), b"synthetic sentinel").unwrap();
                }
                self.album = Some(Album::new(&mut self.policy, root.clone()));
                ("私有相册预览 · 封面二", "preview")
            }
            "approve" | "export" => {
                let proof = self
                    .album
                    .as_mut()
                    .unwrap()
                    .observe(&self.policy, action, "page");
                if action == "approve" {
                    assert_eq!(proof["calls"], 0);
                    ("已确认私有导出", "private_confirm")
                } else {
                    assert_eq!(proof["calls"], 1);
                    ("私有相册已写入并回读", "private_written")
                }
            }
            #[cfg(not(feature = "n05-durable"))]
            key if TARGETS.contains(&key) => {
                assert!(self.held.is_none());
                let source = snapshot(&root);
                let target = Target::open(&root, key.into());
                assert!(!target.marker(&root, "issued").exists());
                assert!(self.policy.grant(target.scope.clone()));
                let grant = authorize_write(&self.policy, &target.scope, &source).unwrap();
                self.preview = Some((target.scope.clone(), grant));
                fs::write(root.join("target"), key).unwrap();
                ("已预览目标目录 · 封面二", "copy_preview")
            }
            #[cfg(feature = "n05-durable")]
            op => self.journal.command(
                &root,
                &mut self.policy,
                self.album.as_ref().map(Album::task),
                op,
            ),
            #[cfg(not(feature = "n05-durable"))]
            op => {
                let target = Target::open(&root, fs::read_to_string(root.join("target")).unwrap());
                let source = snapshot(&root);
                match op {
                    "revoke" => {
                        self.policy.revoke(&target.scope);
                        ("模拟目录许可已撤销", "revoked")
                    }
                    "submit" => self.submit(&root, &target, &source),
                    "query" => {
                        let recovery = Scope {
                            action: "export.reconcile".into(),
                            ..target.scope.clone()
                        };
                        assert!(
                            AlbumRuntime::new()
                                .unwrap()
                                .activate_recovery("画册", &self.policy, &recovery)
                                .is_none()
                        );
                        ("原私有相册已核实 · 另存结果仍待核实", "no_external_query")
                    }
                    "deliver" => match self.held.take() {
                        Some((scope, permit, "written"))
                            if scope == target.scope
                                && permit.recheck(&self.policy, &source).is_ok() =>
                        {
                            fs::File::create_new(target.marker(&root, "accepted")).unwrap();
                            (COPIED, "original_reply_delivered")
                        }
                        _ => (PENDING, "no_current_reply"),
                    },
                    "status" if target.marker(&root, "issued").exists() => {
                        (PENDING, "observed_issued")
                    }
                    "status" => (DENIED, "no_restored_grant"),
                    _ => panic!("unexpected N05 command"),
                }
            }
        };
        self.step += 1;
        let source = snapshot(&root);
        let target = fs::read_to_string(root.join("target")).ok();
        #[allow(unused_mut)]
        let mut event = json!({"op":action,"notice":notice,"outcome":outcome,"pid":std::process::id(),
            "step":self.step,"dispatches":self.calls,"target":target,"source":source});
        #[cfg(feature = "n05-durable")]
        {
            event["dispatches"] = json!(self.journal.calls);
            event["audit"] = self.journal.audit(&root);
        }
        fs::write(root.join("next-observation"), event.to_string()).unwrap();
        fs::rename(root.join("next-observation"), root.join("observation")).unwrap();
        notice
    }
}
