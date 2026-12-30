use super::*;
use nsh_engine::{HostReply, HostSender};

const COPY_PENDING: &str = "另存结果待核实，暂未重发";
const COPY_REPEAT: &str = "另存结果仍待核实，本次未提交";
const COPY_NO_QUERY: &str = "另存结果待核实，现有接口无法只读核对";
const COPY_NO_GRANT: &str = "另存结果待核实，目标目录许可不可用";

struct Held {
    reply: HostReply,
    sender: HostSender,
    notice: Value,
    permit: WriteAuthorized,
}

struct Transport {
    issued: bool,
    held: Option<Held>,
    calls: Vec<String>,
    old_receipt_events: usize,
}

fn page_source() -> String {
    let page = include_str!("n05-album.js");
    let call = r#"    const result = await host.call("pawko.test.album", {action});"#;
    assert_eq!(page.matches(call).count(), 1);
    page.replace(
        call,
        r#"    const reply = host.call("pawko.test.album", {action});
    if (action === "copy") {
        const progress = await host.call("pawko.test.album", {action: "copy-progress"});
        state.set(progress.notice);
    }
    const result = await reply;"#,
    )
    .replace(
        r#"["核对原产物", "reconcile"]"#,
        r#"["核对另存结果", "copy-status"]"#,
    )
}

fn transport_page(
    owner: ExclusiveHost,
    album: Album,
    reopened: bool,
) -> (Headless, Arc<Mutex<(ExclusiveHost, Album, Transport)>>) {
    let source = Bundle::source(page_source())
        .with_capabilities_json(Some(r#"{"host":["pawko.test.album"]}"#))
        .unwrap();
    let mut config = EngineConfig::new(source);
    let shared = Arc::new(Mutex::new((
        owner,
        album,
        Transport {
            issued: reopened,
            held: None,
            calls: vec![],
            old_receipt_events: 0,
        },
    )));
    let state = shared.clone();
    config.host.handle("pawko.test.album", move |call| {
        let mut state = state.lock().unwrap();
        let (owner, album, transport) = &mut *state;
        let action = call.data()["action"].as_str().unwrap().to_owned();
        assert_eq!(call.data(), &json!({"action":action}));
        let mut call = Some(call);
        transport.calls.push(action.clone());
        let outcome = owner.execute(|_| {
            Ok(match action.as_str() {
                "copy" if transport.issued => Some(json!({"notice":COPY_REPEAT})),
                "copy" => {
                    let grant = external(&album.destination);
                    let permit = authorize_write(&album.policy, &grant, album.task.snapshot()).unwrap();
                    let notice = album.act("copy");
                    assert_eq!(notice["notice"], COPIED);
                    let raw = album.gate_reply.take().unwrap();
                    assert_eq!(raw, b"written\n");
                    create(&album.files.dir.join("driver-observed-stdout"), &raw);
                    transport.issued = true;
                    let original = call.take().unwrap();
                    let sender = original.sender();
                    assert!(!sender.is_closed());
                    transport.held = Some(Held {
                        reply: original.into_reply().unwrap(), sender, notice, permit,
                    });
                    println!("COPY_TRANSPORT adapter_written=true original_reply_held=true page_completion_delivered=false");
                    return Ok(None);
                }
                "copy-status" => {
                    assert!(transport.issued);
                    let grant = external(&album.destination);
                    let current_copy_permission = album.policy.authorize(&grant).is_some();
                    let unsupported = scope("export.reconcile", &grant.resource);
                    assert!(album.runtime.activate_recovery("画册", &album.policy, &unsupported).is_none());
                    println!("COPY_LOOKUP current_copy_permission={current_copy_permission} external_recovery_scope_available=false adapter_query_calls=0");
                    Some(json!({"notice":if current_copy_permission { COPY_NO_QUERY } else { COPY_NO_GRANT }}))
                }
                "copy-progress" => Some(json!({"notice":COPY_PENDING})),
                "status" if transport.issued => Some(json!({"notice":COPY_PENDING})),
                _ => Some(album.act(&action)),
            })
        }).unwrap();
        if let Some(outcome) = outcome {
            println!("COPY_CALLBACK action={action} notice={:?}", outcome["notice"]);
            call.unwrap().resolve(outcome);
        }
    });
    (Headless::start(config).unwrap(), shared)
}

pub(super) fn run(owner: ExclusiveHost, mut album: Album, dir: &Path, case: &str, reopened: bool) {
    let target = dir.join("positive");
    album.destination = target.canonicalize().unwrap();
    let archive = dir.join("private-album.html");
    let private_state = dir.join("state.json");
    let raw = dir.join("driver-observed-stdout");
    let before = files(&target);
    let (mut page, shared) = transport_page(owner, album, reopened);

    if reopened {
        assert_eq!(case, "copy-restart");
        assert!(raw.exists());
        assert_eq!(before.len(), 1);
        let original = stamp(&archive);
        let private_checkpoint = fs::read(&private_state).unwrap();
        page.wait_for(COPY_PENDING).unwrap();
        click(&mut page, "提交到目录", COPY_REPEAT, 3);
        click(&mut page, "核对另存结果", COPY_NO_GRANT, 4);
        let late = fs::read(raw).unwrap();
        assert_eq!(late, b"written\n");
        {
            let mut state = shared.lock().unwrap();
            assert!(state.2.held.is_none());
            state.2.old_receipt_events += 1;
        }
        println!(
            "COPY_LATE prior_process_stdout=written original_reply_in_new_process=false delivered=false"
        );
        click(&mut page, "核对另存结果", COPY_NO_GRANT, 5);
        assert!(!page.screen().texts().contains(&COPIED));
        assert_eq!(page.host().calls_in_flight(), 0);
        assert_eq!(files(&target), before);
        let state = shared.lock().unwrap();
        assert_eq!(state.1.gate_calls, 0);
        assert_eq!(state.1.files.archive_writes, 0);
        assert_eq!(state.1.files.reconcile_reads, 0);
        assert_eq!(state.2.old_receipt_events, 1);
        assert_eq!(state.2.calls.len(), 5);
        assert_eq!(stamp(&archive), original);
        assert_eq!(original.1, before[COPY_NAME].1);
        assert_eq!(fs::read(&private_state).unwrap(), private_checkpoint);
        println!(
            "COPY_RESULT phase=reopen gate_calls=0 page_requests=5 page_answers=5 delivered_copy_receipts=0 copy_files=1 added=0 modified=0"
        );
        return;
    }

    assert!(before.is_empty());
    page.wait_for(READY).unwrap();
    click(&mut page, "预览相册", PREVIEW, 2);
    click(&mut page, "生成本机相册", WRITTEN, 3);
    let original = stamp(&archive);
    let private_checkpoint = fs::read(&private_state).unwrap();
    click(&mut page, "预览目标目录", DESTINATION, 4);
    click(&mut page, "提交到目录", COPY_PENDING, 5);
    assert_eq!(page.host().calls_in_flight(), 1);
    let copied = files(&target);
    assert_eq!(copied.len(), 1);
    assert_eq!(copied[COPY_NAME].1, original.1);
    assert_eq!(fs::read(&private_state).unwrap(), private_checkpoint);
    println!("COPY_BASELINE private_checkpoint_changed=false existing_receipt_is_private=true");
    click(&mut page, "提交到目录", COPY_REPEAT, 7);
    click(&mut page, "核对另存结果", COPY_NO_QUERY, 8);
    assert_eq!(page.host().calls_in_flight(), 1);
    assert!(!page.screen().texts().contains(&COPIED));
    assert_eq!(files(&target), copied);
    assert_eq!(stamp(&archive), original);
    assert_eq!(fs::read(&private_state).unwrap(), private_checkpoint);
    {
        let state = shared.lock().unwrap();
        assert_eq!(state.1.gate_calls, 1);
        assert_eq!(state.1.files.reconcile_reads, 0);
        assert_eq!(state.2.calls.len(), 9);
    }
    if case == "copy-live" {
        {
            let mut state = shared.lock().unwrap();
            let held = state.2.held.take().unwrap();
            assert!(!held.sender.is_closed());
            assert!(
                held.permit
                    .recheck(&state.1.policy, state.1.task.snapshot())
                    .is_ok()
            );
            held.reply.resolve(held.notice);
        }
        page.wait_for(COPIED).unwrap();
        assert!(page.screen().texts().contains(&COPIED));
        assert_eq!(page.host().calls_answered(), 9);
        assert_eq!(page.host().calls_in_flight(), 0);
        println!(
            "COPY_LATE direct_adapter_stdout=written original_reply=true delivered=true visible={COPIED:?}"
        );
        println!(
            "COPY_RESULT phase=live gate_calls=1 page_requests=9 page_answers=9 delivered_copy_receipts=1 copy_files=1 added_after_copy=0 modified=0"
        );
    } else {
        assert_eq!(case, "copy-restart");
        let held = shared.lock().unwrap().2.held.take().unwrap();
        drop(page);
        assert!(held.sender.is_closed());
        assert!(
            !held
                .sender
                .send("copy-result", json!({"adapter_stdout":"written"}))
                .unwrap()
        );
        drop(held);
        println!("COPY_LATE old_sender_closed=true late_event_accepted=false delivered=false");
        println!(
            "COPY_RESULT phase=exit gate_calls=1 page_requests=9 page_answers=8 delivered_copy_receipts=0 copy_files=1 added_after_copy=0 modified=0"
        );
    }
    assert_eq!(files(&target), copied);
    assert_eq!(stamp(&archive), original);
    assert_eq!(fs::read(&private_state).unwrap(), private_checkpoint);
}
