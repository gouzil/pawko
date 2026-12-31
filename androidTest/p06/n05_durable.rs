//! Android test transport for the pinned personal copy journal.
use super::{COPIED, PENDING, Target, gate, scope};
use pawko_album::{
    policy::{Policy, Scope},
    task::AlbumTask,
};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::{fs, io::Write, os::unix::fs::MetadataExt, path::Path};

#[path = "n05_receipt.rs"]
mod receipt;
use receipt::{Outcome, Preview};

const HISTORY: &str = "已核实当次另存历史回执，未检查当前副本";
const NO_GRANT: &str = "当前目录许可不可用，另存结果仍待核实";

#[derive(Default)]
pub(super) struct Journal {
    pub(super) calls: u32,
    lookups: u32,
    preview: Option<Preview>,
    view: Option<AlbumTask>,
    adapter: Value,
    reply: Value,
    version: Option<i64>,
}

fn binding(root: &Path) -> Scope {
    Scope {
        resource: fs::read_to_string(root.join("approval-binding")).unwrap(),
        ..scope("album", "export.copy")
    }
}

fn read_only(root: &Path) -> Connection {
    Connection::open_with_flags(root.join("copy.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

fn row(db: &Connection) -> Value {
    db.query_row(
        "SELECT request,COUNT(*) OVER(),resource,name,digest,operation,term,revision,view,confirmed FROM album_copy_requests",
        [],
        |r| Ok(json!({
            "request":r.get::<_, i64>(0)?, "rows":r.get::<_, i64>(1)?,
            "resource":r.get::<_, String>(2)?, "name":r.get::<_, String>(3)?,
            "digest":r.get::<_, String>(4)?, "operation":r.get::<_, String>(5)?,
            "term":r.get::<_, i64>(6)?, "revision":r.get::<_, i64>(7)?,
            "view":r.get::<_, String>(8)?, "confirmed":r.get::<_, bool>(9)?,
        })),
    ).unwrap_or_else(|err| match err {
        rusqlite::Error::QueryReturnedNoRows => Value::Null,
        _ => panic!("copy journal read failed: {err}"),
    })
}

fn version(db: &Connection) -> i64 {
    db.query_row("PRAGMA data_version", [], |r| r.get(0))
        .unwrap()
}

fn bind(root: &Path, policy: &mut Policy) -> AlbumTask {
    let current = root.join("copy-view");
    let bytes = if current.exists() {
        fs::read(&current)
    } else {
        fs::read(root.join("task"))
    };
    let mut task: AlbumTask = serde_json::from_slice(&bytes.unwrap()).unwrap();
    let snap = task.snapshot();
    let bind = Scope {
        resource: task.resource().into(),
        ..scope("album", "session.rebind")
    };
    assert!(policy.grant(bind.clone()));
    task.rebind_view(
        policy,
        &bind,
        snap.term,
        snap.revision,
        format!("n05-{}-{}", std::process::id(), snap.revision),
        |next| {
            let staging = root.join("next-copy-view");
            let mut out = fs::File::create(&staging).map_err(|_| ())?;
            out.write_all(&serde_json::to_vec(next).map_err(|_| ())?)
                .map_err(|_| ())?;
            out.sync_all().map_err(|_| ())?;
            fs::rename(staging, &current).map_err(|_| ())
        },
    )
    .unwrap();
    task
}

impl Journal {
    pub(super) fn command(
        &mut self,
        root: &Path,
        policy: &mut Policy,
        live: Option<&AlbumTask>,
        action: &str,
    ) -> (&'static str, &'static str) {
        self.reply = Value::Null;
        self.adapter = Value::Null;
        self.version = None;
        let outcome = match action {
            key @ ("positive" | "lost" | "late") => {
                let Some(task) = live else {
                    return (PENDING, "cold_preview_blocked");
                };
                self.lookups += 1;
                let target = Target::open(root, key.into());
                if root.join("approval-binding").exists() {
                    assert_eq!(binding(root), target.scope);
                } else {
                    fs::write(root.join("approval-binding"), &target.scope.resource).unwrap();
                    fs::write(root.join("target"), key).unwrap();
                    receipt::initialize(&Connection::open(root.join("copy.sqlite")).unwrap())
                        .unwrap();
                }
                if policy.authorize(&target.scope).is_none() {
                    assert!(policy.grant(target.scope.clone()));
                }
                self.preview = Some(
                    Preview::new(
                        policy,
                        task,
                        target.scope,
                        target.directory,
                        target.device,
                        target.inode,
                    )
                    .unwrap(),
                );
                return ("已预览目标目录 · 封面二", "copy_preview");
            }
            "bind" => {
                assert!(live.is_none() && self.view.is_none());
                self.view = Some(bind(root, policy));
                return (PENDING, "view_rebound");
            }
            "allow" => {
                assert!(live.is_none() && self.view.is_some());
                assert!(policy.grant(binding(root)));
                return ("已模拟提供当前目录许可", "current_permission");
            }
            "revoke" => {
                policy.revoke(&binding(root));
                return (NO_GRANT, "revoked");
            }
            "status" => return (PENDING, "no_page_receipt"),
            "submit" => {
                let Some(preview) = self.preview.take() else {
                    return (PENDING, "no_new_dispatch");
                };
                let store = Connection::open_with_flags(
                    root.join("copy.sqlite"),
                    OpenFlags::SQLITE_OPEN_READ_WRITE,
                )
                .unwrap();
                let key = fs::read_to_string(root.join("target")).unwrap();
                if key == "late" {
                    store.execute_batch(
                        "CREATE TEMP TRIGGER reject_copy_confirmation BEFORE UPDATE OF confirmed ON album_copy_requests
                         BEGIN SELECT RAISE(ABORT,'synthetic confirmation write failure'); END;",
                    ).unwrap();
                }
                let bytes = fs::read(root.join("album.html")).unwrap();
                let result = preview.submit(&store, policy, live.unwrap(), &bytes, &mut |payload, request| {
                    let registered = row(&read_only(root));
                    assert_eq!(registered["request"], request);
                    assert_eq!(registered["confirmed"], false);
                    self.calls += 1;
                    let reply = gate::submit(&payload.to_string());
                    self.adapter = json!({"request":request,"reply":reply,"registered_before_dispatch":true});
                    reply == "written"
                }).unwrap();
                if key == "lost" {
                    if let Outcome::Confirmed(ref receipt) = result {
                        self.reply = json!(receipt);
                        assert_eq!(row(&read_only(root))["confirmed"], true);
                        return (PENDING, "confirmed_reply_withheld");
                    }
                }
                result
            }
            "query" | "mismatch" => {
                let task = live.or(self.view.as_ref()).unwrap();
                let reader = read_only(root);
                let before = (row(&reader), version(&reader));
                let result = if action == "mismatch" {
                    let mut fault = Connection::open_with_flags(
                        root.join("copy.sqlite"),
                        OpenFlags::SQLITE_OPEN_READ_WRITE,
                    )
                    .unwrap();
                    let tx = fault.transaction().unwrap();
                    assert_eq!(
                        tx.execute(
                            "UPDATE album_copy_requests SET digest='synthetic-mismatch'",
                            []
                        )
                        .unwrap(),
                        1
                    );
                    let result = receipt::inspect(&tx, policy, task).unwrap();
                    tx.rollback().unwrap();
                    result
                } else {
                    receipt::inspect(&reader, policy, task).unwrap()
                };
                assert_eq!((row(&reader), version(&reader)), before);
                self.version = Some(before.1);
                result
            }
            _ => panic!("unexpected durable copy control"),
        };
        match outcome {
            Outcome::Confirmed(receipt) => {
                self.reply = json!(receipt);
                if action == "submit" {
                    (COPIED, "copy_confirmed")
                } else {
                    (HISTORY, "history_confirmed")
                }
            }
            Outcome::NotSubmitted | Outcome::Pending => (PENDING, "pending"),
            Outcome::Denied => (NO_GRANT, "permission_unavailable"),
            Outcome::Mismatch => ("另存回执与原请求不符，结果待核实", "evidence_mismatch"),
            Outcome::Duplicate => ("已有另存请求，本次未重发", "already_registered"),
        }
    }

    pub(super) fn audit(&self, root: &Path) -> Value {
        let db = root.join("copy.sqlite");
        let stat = db.metadata().ok();
        json!({
            "inode": stat.as_ref().map(MetadataExt::ino),
            "record": stat.map(|_| row(&read_only(root))),
            "view": self.view.as_ref().map(|task| task.snapshot().view_id.as_str()),
            "view_revision":self.view.as_ref().map(|task| task.snapshot().revision),
            "adapter": self.adapter,
            "receipt": self.reply,
            "directory_lookups": self.lookups,
            "unchanged_data_version": self.version,
        })
    }
}
