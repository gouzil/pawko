use super::*;
use nsh_engine::HostReply;
use rusqlite::{Connection, OpenFlags};

#[path = "copy_receipt.rs"]
mod copy_receipt;
use copy_receipt::{Outcome, Preview};

const WAITING: &str = "另存结果待核实，暂未重发";
const COMPLETED: &str = "已核实当次另存结果，未重新复制";
const NO_GRANT: &str = "另存结果待核实，当前没有目标目录许可";
const NO_REPEAT: &str = "已有另存请求，本次未重发";
const MISMATCH: &str = "另存回执与原请求不符，结果待核实";

fn approved_scope(dir: &Path) -> Scope {
    let binding = fs::read_to_string(dir.join("synthetic-policy-scope")).unwrap();
    scope("export.copy", &binding)
}

pub(super) fn fixture_policy(policy: &mut Policy, dir: &Path, phase: &str) {
    // This fixture supplies the simulated current authority independently of the copy journal.
    if phase == "initial" {
        let binding = external(&dir.join("positive")).resource;
        create(&dir.join("synthetic-policy-scope"), binding.as_bytes());
    }
    if phase != "revoked-reopen" {
        assert!(policy.grant(approved_scope(dir)));
    }
    println!(
        "FIXTURE current_directory_permission={} read_from_copy_receipt=false",
        phase != "revoked-reopen"
    );
}

struct CopyView {
    album: Album,
    store: Connection,
    reader: Connection,
    target: PathBuf,
    scope: Scope,
    preview: Option<Preview>,
    held: Option<HostReply>,
}

impl CopyView {
    fn request(&mut self, action: &str) -> Value {
        let album = &mut self.album;
        let outcome = match action {
            "destination" => {
                if album.policy.authorize(&self.scope).is_none() {
                    return json!({"notice":NO_GRANT});
                }
                let meta = fs::metadata(&self.target).unwrap();
                self.preview = Some(
                    Preview::new(
                        &album.policy,
                        &album.task,
                        self.scope.clone(),
                        self.target.clone(),
                        meta.dev(),
                        meta.ino(),
                    )
                    .unwrap(),
                );
                return json!({"notice":DESTINATION});
            }
            "copy" => {
                let Some(preview) = self.preview.take() else {
                    return json!({"notice":NO_REPEAT});
                };
                let bytes = fs::read(album.files.archive()).unwrap();
                preview.submit(
                    &self.store,
                    &album.policy,
                    &album.task,
                    &bytes,
                    Path::new(&env::var_os("PAWKO_N05_GATE").unwrap()),
                )
            }
            "status" | "copy-status" => {
                copy_receipt::inspect(&self.reader, &album.policy, &album.task)
            }
            "copy-progress" => return json!({"notice":WAITING}),
            _ => return album.act(action),
        };
        match outcome {
            Ok(Outcome::Confirmed(receipt)) => json!({"notice":COMPLETED,"receipt":receipt}),
            Ok(Outcome::NotSubmitted) if action == "status" => album.act(action),
            Ok(Outcome::Denied) => json!({"notice":NO_GRANT}),
            Ok(Outcome::Duplicate) => json!({"notice":NO_REPEAT}),
            Ok(Outcome::Mismatch) => json!({"notice":MISMATCH}),
            Ok(Outcome::Pending | Outcome::NotSubmitted) | Err(_) => json!({"notice":WAITING}),
        }
    }
}

fn view_source(withhold: bool) -> String {
    let source = include_str!("n05-album.js").replace(
        r#"["核对原产物", "reconcile"],"#,
        r#"["核对原产物", "reconcile"],
        ["核对另存结果", "copy-status"],"#,
    );
    if withhold {
        source.replace(
            r#"    const result = await host.call("pawko.test.album", {action});"#,
            r#"    const original = host.call("pawko.test.album", {action});
    if (action === "copy") {
        const pending = await host.call("pawko.test.album", {action: "copy-progress"});
        state.set(pending.notice);
    }
    const result = await original;"#,
        )
    } else {
        source
    }
}

fn row(db: &Connection) -> (i64, i64, String, String, String, bool) {
    db.query_row(
        "SELECT request, COUNT(*) OVER(), resource, name, digest, confirmed FROM album_copy_requests",
        [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    ).unwrap()
}

fn version(db: &Connection) -> i64 {
    db.query_row("PRAGMA data_version", [], |r| r.get(0))
        .unwrap()
}

pub(super) fn run(mut owner: ExclusiveHost, album: Album, case: &str, phase: &str, target: &Path) {
    let initial = phase == "initial";
    let withhold = case == "durable-restart" && initial;
    let unknown = case == "durable-unknown";
    let dir = &album.files.dir;
    let db = dir.join("state.sqlite");
    let inode = fs::metadata(&db).unwrap().ino();
    let store = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap();
    let reader = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    if initial {
        owner.execute(|_| copy_receipt::initialize(&store)).unwrap();
        if unknown {
            store.execute_batch(
                "CREATE TRIGGER reject_test_receipt BEFORE UPDATE OF confirmed ON album_copy_requests
                 BEGIN SELECT RAISE(ABORT,'isolated completion journal write failure'); END;",
            ).unwrap();
        }
    }
    let readonly_version = version(&reader);
    let prior = (!initial).then(|| row(&reader));
    let scope = approved_scope(dir);
    let state = Arc::new(Mutex::new((
        owner,
        CopyView {
            album,
            store,
            reader,
            target: target.into(),
            scope,
            preview: None,
            held: None,
        },
    )));
    let bundle = Bundle::source(view_source(withhold))
        .with_capabilities_json(Some(r#"{"host":["pawko.test.album"]}"#))
        .unwrap();
    let mut config = EngineConfig::new(bundle);
    let channel_state = state.clone();
    config.host.handle("pawko.test.album", move |call| {
        let mut guard = channel_state.lock().unwrap();
        let (host, view) = &mut *guard;
        let action = call.data()["action"].as_str().unwrap();
        assert_eq!(call.data(), &json!({"action":action}));
        let reply = host.execute(|_| Ok(view.request(action))).unwrap();
        if withhold && action == "copy" {
            assert_eq!(reply["notice"], COMPLETED);
            assert_eq!(reply["receipt"]["request"], 1);
            assert!(row(&view.reader).5);
            assert!(view.held.is_none());
            view.held = Some(call.into_reply().unwrap());
            println!("HOST_COMMITTED request=1 successful_page_reply_delivered=false");
        } else {
            println!("PAGE_REPLY action={action} result={reply}");
            call.resolve(reply);
        }
    });
    let mut page = Headless::start(config).unwrap();
    let mut answer_count = 1;
    if initial {
        page.wait_for(READY).unwrap();
        click(&mut page, "预览相册", PREVIEW, 2);
        click(&mut page, "生成本机相册", WRITTEN, 3);
        click(&mut page, "预览目标目录", DESTINATION, 4);
        click(
            &mut page,
            "提交到目录",
            if withhold || unknown {
                WAITING
            } else {
                COMPLETED
            },
            5,
        );
        answer_count = 5;
        if withhold {
            assert_eq!(page.host().calls_in_flight(), 1);
            assert!(!page.screen().texts().contains(&COMPLETED));
            drop(page);
            drop(
                state
                    .lock()
                    .unwrap()
                    .1
                    .held
                    .take()
                    .expect("undelivered real page reply"),
            );
            println!("PAGE_CLOSED request=1 success_delivered=false answered={answer_count}");
        } else {
            if !unknown {
                click(&mut page, "预览目标目录", DESTINATION, 6);
                click(&mut page, "提交到目录", NO_REPEAT, 7);
                answer_count = 7;
            }
            click(
                &mut page,
                "核对另存结果",
                if unknown { WAITING } else { COMPLETED },
                answer_count + 1,
            );
            answer_count += 1;
            assert_eq!(page.host().calls_in_flight(), 0);
        }
    } else {
        let expected = match phase {
            "revoked-reopen" => NO_GRANT,
            _ if unknown => WAITING,
            _ => COMPLETED,
        };
        page.wait_for(expected).unwrap();
        click(&mut page, "提交到目录", NO_REPEAT, 2);
        click(&mut page, "核对另存结果", expected, 3);
        click(&mut page, "核对另存结果", expected, 4);
        answer_count = 4;
        if phase == "reopen" && !unknown {
            let state = state.lock().unwrap();
            let view = &state.1;
            let fault = view.store.unchecked_transaction().unwrap();
            fault
                .execute(
                    "UPDATE album_copy_requests SET digest='different-receipt-digest'",
                    [],
                )
                .unwrap();
            assert_eq!(
                copy_receipt::inspect(&fault, &view.album.policy, &view.album.task).unwrap(),
                Outcome::Mismatch
            );
            fault.rollback().unwrap();
            println!(
                "MISMATCH_PROBE altered_receipt_digest rejected=true transaction_rolled_back=true"
            );
        }
        assert_eq!(page.host().calls_in_flight(), 0);
    }
    let state = state.lock().unwrap();
    let view = &state.1;
    let record = row(&view.reader);
    let (request, rows, resource, name, digest, confirmed) = &record;
    assert_eq!((*request, *rows, *confirmed), (1, 1, !unknown));
    assert_eq!(resource, &view.scope.resource);
    assert_eq!(name, COPY_NAME);
    assert_eq!(
        digest,
        &view.album.task.snapshot().receipt.as_ref().unwrap().digest
    );
    if let Some(prior) = prior {
        assert_eq!(record, prior);
        assert_eq!(version(&view.reader), readonly_version);
        assert_eq!(view.album.files.archive_writes, 0);
    }
    println!(
        "DURABLE_COPY case={case} phase={phase} sqlite_inode={inode} request={request} journal_rows={rows} confirmed={confirmed} page_answers={answer_count} target_lookup=0 name={name} digest={digest}"
    );
}
