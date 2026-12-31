use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use nsh_engine::{Bundle, EngineConfig, HostChannel};
use nsh_testing::Headless;
use pawko_album::{
    Error, Snapshot, Status, WriteAuthorized, WriteOutcome, WritePermit,
    agent::{Photo, Sort, built_in},
    authorize_write,
    handoff::{Lease, Write as LeaseWrite},
    policy::{Policy, Scope},
    services::{AlbumRuntime, AlbumTicket, RuntimeAccess, album_exporter},
    task::{AlbumTask, AlbumTaskHost, ReadPermit},
};
use pawko_personal_shared::{Service, exclusive::ExclusiveHost};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
};

const OPERATION: &str = "operation-1";
const TASK: &str = "00000000-0000-4000-8000-000000000005";
const COPY_NAME: &str = "Pawko-00000000-0000-4000-8000-000000000005.html";
const PRIVATE: &str = "private-album";
const READY: &str = "合成相册待预览";
const PREVIEW: &str = "合成相册预览，2 张，第 2 张封面";
const WRITTEN: &str = "本机相册已生成并回读";
const DESTINATION: &str = "目标目录预览，已选 2 张";
const COPIED: &str = "目标目录导出完成，已回读";
const DENIED: &str = "目标目录许可不可用，未导出";
const PENDING: &str = "结果待核实，暂未重发";
const UNAVAILABLE: &str = "结果待核实，原产物暂不可核对";
const VERIFIED: &str = "原相册已核实，未重复导出";
const VERIFIED_ALREADY: &str = "原相册已有核实结果，未重新读取";

fn sha(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(bytes))
}

fn scope(action: &str, resource: &str) -> Scope {
    Scope {
        user: "synthetic-user".into(),
        device: "synthetic-device".into(),
        page: "album".into(),
        action: action.into(),
        task: TASK.into(),
        resource: resource.into(),
    }
}

fn external(dir: &Path) -> Scope {
    let metadata = fs::metadata(dir).unwrap();
    let identity = format!("{}\0{}\0{}", dir.display(), metadata.dev(), metadata.ino());
    scope("export.copy", &format!("dir-{}", sha(identity.as_bytes())))
}

fn copy_with_gate(dir: &Path, snapshot: &Snapshot, data: &[u8]) {
    let scope = external(dir);
    let metadata = fs::metadata(dir).unwrap();
    let request = json!({
        "allowed":true,
        "scope":{"user":scope.user,"device":scope.device,"page":scope.page,
                 "action":scope.action,"task":scope.task,"resource":scope.resource},
        "snapshot":snapshot, "intent":null, "expected_term":snapshot.term,
        "expected_revision":snapshot.revision, "expected_view":snapshot.view_id,
        "copy":{"directory":dir,"device":metadata.dev(),"inode":metadata.ino(),
                "name":COPY_NAME,"data":STANDARD.encode(data)}
    });
    let mut child = Command::new(env::var_os("PAWKO_N05_GATE").unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    let mut input = child.stdin.take().unwrap();
    serde_json::to_writer(&mut input, &request).unwrap();
    input.write_all(b"\n").unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"written\n");
    println!("EVENT verified_copy_gate=written gate_pid={pid}");
}

struct Files {
    dir: PathBuf,
    album: Vec<u8>,
    archive_writes: usize,
    reconcile_calls: usize,
    reconcile_reads: usize,
    lose_result: bool,
    hide_result: bool,
}

impl Files {
    fn archive(&self) -> PathBuf {
        self.dir.join("private-album.html")
    }
}

fn create(path: &Path, bytes: &[u8]) {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}

impl AlbumTaskHost for Files {
    fn checkpoint(&mut self, task: &AlbumTask) -> Result<(), ()> {
        let stage = self.dir.join("state.next");
        create(&stage, &serde_json::to_vec(task).unwrap());
        fs::rename(stage, self.dir.join("state.json")).unwrap();
        fs::File::open(&self.dir).unwrap().sync_all().unwrap();
        Ok(())
    }

    fn recheck(&mut self) -> bool {
        true
    }

    fn write_and_readback(
        &mut self,
        operation: &str,
        permit: WritePermit<'_>,
    ) -> Result<String, ()> {
        assert_eq!(operation, OPERATION);
        assert!(permit.matches(TASK, operation, &sha(&self.album)));
        create(&self.archive(), &self.album);
        self.archive_writes += 1;
        if self.lose_result {
            println!(
                "EVENT backend_synced=true completion_delivered=false archive_writes={}",
                self.archive_writes
            );
            return Err(());
        }
        Ok(sha(&fs::read(self.archive()).unwrap()))
    }

    fn readback(&mut self, operation: &str, permit: ReadPermit<'_>) -> Result<Option<String>, ()> {
        assert_eq!(operation, OPERATION);
        let expected = fs::read_to_string(self.dir.join("preview-digest")).unwrap();
        assert!(permit.matches(TASK, operation, &expected));
        self.reconcile_calls += 1;
        if self.hide_result {
            println!("EVENT original_result_available=false archive_reads=0");
            return Ok(None);
        }
        let bytes = fs::read(self.archive()).unwrap();
        self.reconcile_reads += 1;
        println!(
            "EVENT original_result_available=true archive_reads={}",
            self.reconcile_reads
        );
        Ok(Some(sha(&bytes)))
    }
}

struct Album {
    task: AlbumTask,
    policy: Policy,
    runtime: AlbumRuntime,
    ticket: AlbumTicket,
    files: Files,
    photos: [Vec<u8>; 2],
    copy_permit: Option<(Scope, WriteAuthorized)>,
    destination: PathBuf,
    copies: usize,
    actions: Vec<String>,
}

impl Album {
    fn act(&mut self, action: &str) -> Value {
        self.actions.push(action.into());
        let access = RuntimeAccess {
            runtime: &self.runtime,
            ticket: &self.ticket,
        };
        let (term, revision) = (self.task.snapshot().term, self.task.snapshot().revision);
        let token = self.task.lease().token();
        let notice = match action {
            "status" => match self.task.lease().write() {
                LeaseWrite::Submitted { .. } => PENDING,
                LeaseWrite::Verified { .. } => WRITTEN,
                LeaseWrite::Ready => READY,
            },
            "preview" => {
                let photos = [
                    Photo {
                        data: &self.photos[0],
                        captured_at: 1,
                    },
                    Photo {
                        data: &self.photos[1],
                        captured_at: 2,
                    },
                ];
                self.files.album = self
                    .task
                    .preview(
                        &self.policy,
                        &scope("export.confirm", PRIVATE),
                        &scope("album.read", PRIVATE),
                        term,
                        revision,
                        &token,
                        &photos,
                        &album_exporter("画册").unwrap(),
                        &access,
                        |task| self.files.checkpoint(task),
                    )
                    .unwrap();
                let html = String::from_utf8_lossy(&self.files.album);
                assert!(html.contains("封面 · 第 2 张"));
                assert_eq!(html.matches("<img ").count(), 2);
                let thumbnails: Vec<String> = self
                    .photos
                    .iter()
                    .rev()
                    .map(|p| {
                        let uri = format!("data:image/png;base64,{}", STANDARD.encode(p));
                        assert!(html.contains(&uri));
                        uri
                    })
                    .collect();
                let digest = sha(&self.files.album);
                create(&self.files.dir.join("preview-digest"), digest.as_bytes());
                println!(
                    "EVENT preview_count=2 cover=2 archive_writes=0 sha256_base64url={digest}"
                );
                return json!({"notice":PREVIEW,"photos":thumbnails});
            }
            "archive" => {
                if matches!(self.task.lease().write(), LeaseWrite::Verified { .. }) {
                    return json!({"notice":VERIFIED});
                }
                self.task
                    .confirm(
                        &self.policy,
                        &scope("export.confirm", PRIVATE),
                        term,
                        revision,
                        &token,
                        &access,
                        |task| self.files.checkpoint(task),
                    )
                    .unwrap();
                let expected = sha(&self.files.album);
                let outcome = self.task.execute(
                    &self.policy,
                    &scope("export.write", PRIVATE),
                    term,
                    revision + 1,
                    &token,
                    OPERATION,
                    &expected,
                    &access,
                    &mut self.files,
                );
                println!(
                    "EVENT archive_outcome={outcome:?} archive_writes={}",
                    self.files.archive_writes
                );
                match outcome {
                    WriteOutcome::Written => {
                        assert_eq!(
                            self.task.snapshot().receipt.as_ref().unwrap().digest,
                            expected
                        );
                        WRITTEN
                    }
                    WriteOutcome::Unknown => {
                        assert!(self.task.snapshot().receipt.is_none());
                        PENDING
                    }
                    WriteOutcome::Denied => panic!("authorized archive denied"),
                }
            }
            "destination" => {
                let scope = external(&self.destination);
                let permit = authorize_write(&self.policy, &scope, self.task.snapshot()).unwrap();
                self.copy_permit = Some((scope, permit));
                DESTINATION
            }
            "copy" => {
                let target = &self.destination;
                let target_scope = external(target);
                let permission = match self.copy_permit.take() {
                    Some((scope, permit)) => {
                        assert_eq!(scope, target_scope);
                        permit.recheck(&self.policy, self.task.snapshot())
                    }
                    None => {
                        match authorize_write(&self.policy, &target_scope, self.task.snapshot()) {
                            Ok(_) => panic!("copy requires the bound preview"),
                            Err(error) => Err(error),
                        }
                    }
                };
                match permission {
                    Ok(()) => {
                        let bytes = fs::read(self.files.archive()).unwrap();
                        let digest = self
                            .task
                            .snapshot()
                            .receipt
                            .as_ref()
                            .unwrap()
                            .digest
                            .as_str();
                        assert_eq!(sha(&bytes), digest);
                        copy_with_gate(target, self.task.snapshot(), &bytes);
                        assert_eq!(sha(&fs::read(target.join(COPY_NAME)).unwrap()), digest);
                        self.copies += 1;
                        println!(
                            "EVENT destination_verified=true copy_writes={}",
                            self.copies
                        );
                        COPIED
                    }
                    Err(err @ (Error::Revoked | Error::NotAuthorized)) => {
                        println!(
                            "EVENT destination_permission={err:?} copy_writes={}",
                            self.copies
                        );
                        DENIED
                    }
                    other => panic!("unexpected destination decision {other:?}"),
                }
            }
            "reconcile" => {
                let outcome = self.task.reconcile(
                    &self.policy,
                    &scope("export.write", PRIVATE),
                    term,
                    revision,
                    &token,
                    &access,
                    &mut self.files,
                );
                println!(
                    "EVENT reconcile_outcome={outcome:?} archive_writes={} reconcile_calls={} reconcile_reads={}",
                    self.files.archive_writes,
                    self.files.reconcile_calls,
                    self.files.reconcile_reads
                );
                match outcome {
                    WriteOutcome::Written => VERIFIED,
                    WriteOutcome::Unknown => UNAVAILABLE,
                    WriteOutcome::Denied if self.task.snapshot().status == Status::Done => {
                        VERIFIED_ALREADY
                    }
                    WriteOutcome::Denied => panic!("authorized verification denied"),
                }
            }
            _ => panic!("unexpected fixture action"),
        };
        json!({"notice":notice})
    }
}

fn open_page(owner: ExclusiveHost, album: Album) -> (Headless, Arc<Mutex<(ExclusiveHost, Album)>>) {
    let bundle = Bundle::source(include_str!("n05-album.js").into())
        .with_capabilities_json(Some(r#"{"host":["pawko.test.album"]}"#))
        .unwrap();
    let mut cfg = EngineConfig::new(bundle);
    cfg.host = HostChannel::new();
    let shared = Arc::new(Mutex::new((owner, album)));
    let channel = shared.clone();
    cfg.host.handle("pawko.test.album", move |call| {
        let mut state = channel.lock().unwrap();
        let (host, album) = &mut *state;
        let action = call.data()["action"].as_str().unwrap();
        assert_eq!(call.data(), &json!({"action":action}));
        let response = host.execute(|_| Ok(album.act(action))).unwrap();
        println!("CALL action={action} visible={:?}", response["notice"]);
        call.resolve(response);
    });
    (Headless::start(cfg).unwrap(), shared)
}

fn click(page: &mut Headless, button: &str, text: &str, callbacks: u64) {
    page.press(&format!("label:{button}")).unwrap();
    page.wait_for(text).unwrap();
    assert!(page.screen().texts().contains(&text));
    assert_eq!(page.host().calls_answered() as u64, callbacks);
    println!("VISIBLE action={button:?} text={text:?} answered={callbacks}");
}

type FileStamp = (u64, String, u64, std::time::SystemTime);

fn stamp(path: &Path) -> FileStamp {
    let metadata = fs::metadata(path).unwrap();
    (
        metadata.len(),
        sha(&fs::read(path).unwrap()),
        metadata.ino(),
        metadata.modified().unwrap(),
    )
}

fn files(dir: &Path) -> BTreeMap<String, FileStamp> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().into_string().unwrap(),
                stamp(&entry.path()),
            )
        })
        .collect()
}

#[test]
#[ignore = "requires isolated synthetic album asset paths"]
fn album_preview_and_export() {
    let case = env::var("PAWKO_N05_CASE").unwrap();
    let phase = env::var("PAWKO_N05_PHASE").unwrap();
    let dir = PathBuf::from(env::var("PAWKO_N05_DIR").unwrap());
    let reopened = phase == "reopen";
    let interrupted = case == "issued";
    println!(
        "N05 case={case} phase={phase} pid={} install={}",
        std::process::id(),
        dir.display()
    );
    let mut policy = Policy::default();
    let actions: &[&str] = match (reopened, interrupted) {
        (true, true) => &["session.rebind", "export.write", "export.reconcile"],
        (true, false) => &["session.rebind", "export.reconcile"],
        (false, _) => &["album.read", "export.confirm", "export.write"],
    };
    for action in actions {
        assert!(policy.grant(scope(action, PRIVATE)));
    }
    let target = dir.join("destination").canonicalize().unwrap();
    let positive = dir.join("positive").canonicalize().unwrap();
    if !reopened && !interrupted {
        assert!(policy.grant(external(&positive)));
        assert!(policy.grant(external(&target)));
    }
    let photos = if reopened {
        Default::default()
    } else {
        ["red", "blue"].map(|name| fs::read(dir.join(format!("{name}.png"))).unwrap())
    };
    let mut host = Files {
        dir: dir.clone(),
        album: vec![],
        archive_writes: 0,
        reconcile_calls: 0,
        reconcile_reads: 0,
        lose_result: interrupted && !reopened,
        hide_result: interrupted && reopened,
    };
    let mut runtime = AlbumRuntime::new().unwrap();
    let ticket = if reopened {
        runtime.activate_recovery("画册", &policy, &scope("export.reconcile", PRIVATE))
    } else {
        runtime.activate("画册", &policy, &scope("album.read", PRIVATE))
    }
    .unwrap();
    let task = if reopened {
        let mut task: AlbumTask =
            serde_json::from_slice(&fs::read(dir.join("state.json")).unwrap()).unwrap();
        let (term, revision) = (task.snapshot().term, task.snapshot().revision);
        task.rebind_view(
            &policy,
            &scope("session.rebind", PRIVATE),
            term,
            revision,
            "reopened-view".into(),
            |task| host.checkpoint(task),
        )
        .unwrap();
        task
    } else {
        Service::initialize(
            &dir.join("state.sqlite"),
            "synthetic-user",
            "synthetic-device",
        )
        .unwrap();
        create(&dir.join("authority.lock"), b"");
        let read = scope("album.read", PRIVATE);
        let input = [
            Photo {
                data: &photos[0],
                captured_at: 1,
            },
            Photo {
                data: &photos[1],
                captured_at: 2,
            },
        ];
        let plan = built_in("original-first", 1)
            .unwrap()
            .prepare(&input, Sort::Original, &policy, &read)
            .unwrap();
        let state = Snapshot {
            task_id: read.task.clone(),
            owner_id: read.user.clone(),
            executing_device: read.device.clone(),
            term: 1,
            revision: 1,
            view_id: "initial-view".into(),
            status: Status::Review,
            cover: 2,
            count: 2,
            confirmed: false,
            receipt: None,
        };
        let lease = Lease::new(read.task, "original-first".into(), "round-robin".into()).unwrap();
        AlbumTask::new_planned(
            &policy,
            &scope("export.confirm", PRIVATE),
            state,
            lease,
            2,
            "synthetic".into(),
            plan,
        )
        .unwrap()
    };
    let mut owner = ExclusiveHost::acquire(&dir, "synthetic-user", "synthetic-device").unwrap();
    assert!(owner.execute(|_| Ok(())).is_err());
    owner.recover().unwrap();
    let (mut page, shared) = open_page(
        owner,
        Album {
            task,
            policy,
            runtime,
            ticket,
            files: host,
            photos,
            copy_permit: None,
            destination: if reopened {
                target.clone()
            } else {
                positive.clone()
            },
            copies: 0,
            actions: vec![],
        },
    );

    if !reopened {
        page.wait_for(READY).unwrap();
        click(&mut page, "预览相册", PREVIEW, 2);
        assert!(!dir.join("private-album.html").exists());
        click(
            &mut page,
            "生成本机相册",
            if interrupted { PENDING } else { WRITTEN },
            3,
        );
    }
    let original = stamp(&dir.join("private-album.html"));
    let expected = fs::read_to_string(dir.join("preview-digest")).unwrap();
    assert_eq!(original.1, expected);

    if interrupted {
        assert_eq!(files(&target).len(), 1);
        if !reopened {
            let checkpoint: AlbumTask =
                serde_json::from_slice(&fs::read(dir.join("state.json")).unwrap()).unwrap();
            assert!(
                matches!(checkpoint.lease().write(), LeaseWrite::Submitted { operation, digest, .. } if operation == OPERATION && digest == &expected)
            );
            assert!(checkpoint.snapshot().receipt.is_none());
        } else {
            page.wait_for(PENDING).unwrap();
            click(&mut page, "核对原产物", UNAVAILABLE, 2);
            {
                let mut state = shared.lock().unwrap();
                assert_eq!(state.1.files.reconcile_reads, 0);
                assert!(state.1.task.snapshot().receipt.is_none());
                state.1.files.hide_result = false;
                println!("CONTROL original_readback_released=true");
            }
            click(&mut page, "核对原产物", VERIFIED, 3);
            click(&mut page, "核对原产物", VERIFIED_ALREADY, 4);
        }
    } else {
        if !reopened {
            click(&mut page, "预览目标目录", DESTINATION, 4);
            click(&mut page, "提交到目录", COPIED, 5);
            shared.lock().unwrap().1.destination = target.clone();
            println!("CONTROL selected_distinct_restricted_directory=true");
            click(&mut page, "预览目标目录", DESTINATION, 6);
        } else {
            page.wait_for(WRITTEN).unwrap();
        }
        let allowed = files(&positive);
        let before = files(&target);
        assert_eq!(allowed.len(), 1);
        assert_eq!(allowed[COPY_NAME].1, expected);
        assert_eq!(before.len(), 1);
        assert_eq!(before["sentinel.txt"].1, sha(b"synthetic sentinel"));
        if !reopened {
            let mut state = shared.lock().unwrap();
            let album = &mut state.1;
            assert!(album.copy_permit.is_some());
            album.policy.revoke(&external(&target));
            assert!(album.policy.authorize(&external(&target)).is_none());
            println!("CONTROL destination_revoked=true existing_page_retained=true");
        }
        click(
            &mut page,
            "提交到目录",
            DENIED,
            if reopened { 2 } else { 7 },
        );
        assert_eq!(files(&target), before);
        assert_eq!(files(&positive), allowed);
        println!(
            "FILES destination_new_after_denial=0 destination_modified_after_denial=0 checked_fields=length,digest,inode,mtime prior_files={:?}",
            before.keys().collect::<Vec<_>>()
        );
    }

    let state = shared.lock().unwrap();
    let album = &state.1;
    assert_eq!(album.files.archive_writes, usize::from(!reopened));
    assert_eq!(album.copies, usize::from(!reopened && !interrupted));
    assert_eq!(
        album.files.reconcile_calls,
        if reopened && interrupted { 2 } else { 0 }
    );
    assert_eq!(
        album.files.reconcile_reads,
        usize::from(reopened && interrupted)
    );
    assert_eq!(page.host().calls_in_flight(), 0);
    assert_eq!(page.host().calls_answered(), album.actions.len() as u64);
    assert_eq!(stamp(&dir.join("private-album.html")), original);
    let receipt = album
        .task
        .snapshot()
        .receipt
        .as_ref()
        .map(|r| r.digest.as_str());
    assert_eq!(
        receipt,
        if interrupted && !reopened {
            None
        } else {
            Some(expected.as_str())
        }
    );
    println!(
        "RESULT archive_sha256_base64url={expected} archive_writes={} copy_writes={} readbacks={} receipt_confirmed={} callbacks={:?}",
        album.files.archive_writes,
        album.copies,
        album.files.reconcile_reads,
        receipt.is_some(),
        album.actions
    );
}
