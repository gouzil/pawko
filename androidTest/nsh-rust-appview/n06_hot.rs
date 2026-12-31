//! Hold one real update while the isolated host receives a signed test list.
use super::*;
use nsh_engine::{HostCall, HostSender};
use nsh_package::{Error, PublicKey, Revocations};
use offline::{TWO, TWO_HASH};
use std::{fs, path::Path};

pub(super) const NEXT: &str = include_str!("../revoke-next.json");
const CURRENT: &str = include_str!("../revoke-current.json");
const FIXED: bool = cfg!(feature = "n06-hot-fixed");

#[derive(Default)]
pub(super) struct Probe {
    pub(super) armed: bool,
    pub(super) held: Option<HostCall>,
    pub(super) original: Option<Value>,
    pub(super) submitted: Option<Vec<u8>>,
    sender: Option<HostSender>,
    current: bool,
}

fn base(state: &State) -> &Path {
    state.trust_dir.parent().unwrap()
}

fn audit(state: &State) -> Value {
    #[cfg(feature = "protected-hot")]
    return first::hot_snapshot(base(state));
    #[cfg(not(feature = "protected-hot"))]
    n06::audit_candidate(base(state), true)
}

pub(super) fn dispatch(state: &mut State, data: &[u8]) -> Result<Value, String> {
    let State {
        h,
        read,
        write,
        calc,
        ..
    } = state;
    let ids = ["adult1".into(), "adult2".into(), "child".into()];
    let bytes = page::dispatch_json(
        h,
        "pawko.split.update",
        false,
        read,
        write,
        calc,
        APP,
        "Synthetic",
        "test-only",
        &ids,
        data,
    )?;
    Ok(serde_json::from_slice(&bytes).unwrap())
}

pub(super) fn hold_update(state: &mut State, call: HostCall) {
    assert!(!call.is_post() && state.hot.held.is_none());
    assert_eq!(&audit(state), state.hot.original.as_ref().unwrap());
    state.hot.armed = false;
    state.hot.held = Some(call);
    log::warn!(
        "N06_HOT_HELD dispatched=0 snapshot={} run={RUN_ID}",
        audit(state)
    );
}

#[cfg(feature = "n06-hot-fixed")]
pub(super) fn stopped_bundle() -> Bundle {
    Bundle::source(r#"
        import { append, element, insert, setup } from 'nsh:rt';
        import { mount } from 'nsh';
        setup(null, null, null, null, '{"id":"com.example.local-status","name":"Local status","version":"1","build":1,"development":true}');
        mount(() => {
            const panel = element('view');
            const text = element('text');
            insert(text, '分账页已停用');
            append(panel, text);
            return panel;
        });
    "#.to_owned())
}

fn receive(app: &AppView, state: &Mutex<State>, current: bool) {
    let channel = app.host();
    let mut s = state.lock().unwrap();
    assert!(s.active && s.healthy);
    let build = if cfg!(feature = "protected-hot") {
        2
    } else {
        1
    };
    assert_eq!(s.build, build);
    let hold = build == 1 || current;
    let original = audit(&s);
    assert_eq!(channel.calls_in_flight(), usize::from(hold));
    if hold {
        assert_eq!(&original, s.hot.original.as_ref().unwrap());
        let call = s.hot.held.as_ref().unwrap();
        s.hot.submitted = Some(serde_json::to_vec(call.data()).unwrap());
        s.hot.sender = s.hot.held.as_ref().map(HostCall::sender);
    } else {
        assert!(s.hot.held.is_none());
        s.hot.original = Some(original.clone());
    }
    let revoke_v2 = current == (build == 2);
    let (text, revoked) = if revoke_v2 {
        (NEXT, TWO)
    } else {
        (CURRENT, PACKAGE)
    };
    let list = Revocations::from_json(text).unwrap();
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    let trust_dir = s.trust_dir.clone();
    let input = TrustInput {
        directory: &trust_dir,
        root: &root,
        approved: &approved(),
        runtime: "0.11.1",
    };
    let active = if build == 2 { TWO } else { PACKAGE };
    let identity = n06::trust_for_build(&input, build)
        .verify(active, "")
        .unwrap()
        .sha256;
    let begun = std::time::Instant::now();
    #[cfg(feature = "n06-hot-fixed")]
    let accepted = s.h.apply_package_revocations(&input, list).unwrap();
    #[cfg(not(feature = "n06-hot-fixed"))]
    let sequence = n06::trust(&input).update_revocations(list).unwrap();
    #[cfg(feature = "n06-hot-fixed")]
    let sequence = accepted.sequence;
    assert_eq!(sequence, 2);
    let store = n06::trust_for_build(&input, build);
    let old = store.verify(PACKAGE, "").map(|p| p.app.build);
    let next = store.verify(TWO, "").map(|p| p.app.build);
    let retained = if revoke_v2 { &old } else { &next };
    if revoke_v2 && build == 2 {
        assert!(matches!(retained, Err(Error::Rollback { .. })));
    } else {
        assert_eq!(retained.as_ref().ok(), Some(&if revoke_v2 { 1 } else { 2 }));
    }
    let error = store.verify(revoked, "").unwrap_err();
    assert!(matches!(error, Error::Revoked(_)));
    let micros = begun.elapsed().as_micros();
    assert_eq!(audit(&s), original);
    log::warn!(
        "N06_HOT_ACCEPTED fixed={FIXED} current={current} build={build} old={old:?} next={next:?} sequence={sequence} list={} identity={identity} result={error:?} pending={} writes={} verify_us={micros} run={RUN_ID}",
        digest(text.as_bytes()),
        usize::from(hold),
        original["writes"]
    );
    #[cfg(feature = "n06-hot-fixed")]
    if current {
        let payload = s.hot.submitted.clone().unwrap();
        assert_eq!(
            dispatch(&mut s, &payload).unwrap_err(),
            "page package revoked"
        );
        assert_eq!(audit(&s), original);
        assert!(!s.hot.sender.as_ref().unwrap().is_closed());
        log::warn!("N06_HOT_FENCED before_teardown=1 attempted=1 write_delta=0 run={RUN_ID}");
        s.active = false;
    }
    s.hot.current = current;
    s.outer.emit("caption", json!("吊销清单已核验"));
    drop(s);
    // Replacing the AppView guest can stop an engine thread waiting on the host lock.
    #[cfg(feature = "n06-hot-fixed")]
    view_revocation::stop_revoked_split_view(&accepted, &identity, &channel, || {
        app.load(stopped_bundle());
        Ok(())
    })
    .unwrap();
}

pub(super) fn control(app: &AppView, state: &Mutex<State>, action: &str) -> bool {
    if matches!(action, "hot-current" | "hot-next") {
        receive(app, state, action == "hot-current");
        return true;
    }
    let mut s = state.lock().unwrap();
    match action {
        "hot-preview" => {
            assert!(s.healthy && s.active && s.build == 1);
            let before = n06::audit(base(&s));
            let root = PublicKey::from_base64(ROOT.trim()).unwrap();
            let trust_dir = s.trust_dir.clone();
            let input = TrustInput {
                directory: &trust_dir,
                root: &root,
                approved: &approved(),
                runtime: "0.11.1",
            };
            let enqueue = issue(&mut s.h, "draft.enqueue");
            let preview = issue(&mut s.h, "version.preview");
            s.h.execute(|v| v.enqueue(&enqueue, APP, "n06-hot"))
                .unwrap();
            s.h.execute(|v| v.preview_candidate(&preview, APP, "n06-hot", TWO, TWO_HASH, &input))
                .unwrap();
            assert_eq!(audit(&s), before);
            s.outer.emit("caption", json!("新版仅预览"));
            log::warn!(
                "N06_HOT_PREVIEW candidate={TWO_HASH} candidate_enabled=0 draft={before} run={RUN_ID}"
            );
        }
        "hot-arm" => {
            assert!(s.healthy && s.active && !s.hot.armed && s.hot.held.is_none());
            s.hot.original = Some(audit(&s));
            s.hot.armed = true;
            s.outer.emit("caption", json!("等待在途更新"));
        }
        "hot-deliver" => {
            let call = s.hot.held.take().unwrap();
            let data = s.hot.submitted.clone().unwrap();
            let result = dispatch(&mut s, &data);
            let original = s.hot.original.as_ref().unwrap();
            if FIXED && s.hot.current {
                assert_eq!(result.as_ref().unwrap_err(), "page package revoked");
                assert_eq!(&audit(&s), original);
            } else {
                let value = result.as_ref().unwrap();
                assert_eq!(
                    audit(&s)["writes"].as_i64(),
                    original["writes"].as_i64().map(|x| x + 1)
                );
                travel::receipt(&s, true, value);
            }
            log::warn!(
                "N06_HOT_DELIVER rejected={} writes={} run={RUN_ID}",
                result.is_err(),
                audit(&s)["writes"]
            );
            call.reply(result);
            assert_eq!(app.host().calls_in_flight(), 0);
        }
        "hot-audit" => {
            let snapshot = audit(&s);
            let original = s.hot.original.as_ref().unwrap();
            let closed = s.hot.sender.as_ref().is_some_and(HostSender::is_closed);
            if FIXED && s.hot.current {
                assert!(closed);
                assert!(format!("{:?}", app.host()).contains("handlers: []"));
                let data = s.hot.submitted.clone().unwrap();
                assert_eq!(dispatch(&mut s, &data).unwrap_err(), "page package revoked");
                assert_eq!(audit(&s), snapshot);
                assert_eq!(&snapshot, s.hot.original.as_ref().unwrap());
                log::warn!(
                    "N06_HOT_LATE replay_rejected=1 retained_sender_closed=1 writes_delta=0 run={RUN_ID}"
                );
            } else {
                assert!(!closed);
                assert_eq!(
                    snapshot["writes"].as_i64(),
                    original["writes"]
                        .as_i64()
                        .map(|x| x + if s.build == 2 { 1 } else { 2 })
                );
            }
            if cfg!(feature = "protected-hot") {
                if s.hot.current {
                    fs::write(
                        base(&s).join("protected-hot-snapshot.json"),
                        snapshot.to_string(),
                    )
                    .unwrap();
                }
                fs::write(
                    base(&s).join("protected-hot-state"),
                    if s.hot.current { "current" } else { "old" },
                )
                .unwrap();
            } else if s.hot.current {
                fs::write(base(&s).join("n06-cold-snapshot"), snapshot.to_string()).unwrap();
                fs::write(base(&s).join("n06-case"), "hot-current").unwrap();
            } else {
                fs::write(base(&s).join("n06-case"), "hot-next").unwrap();
            }
            log::warn!(
                "N06_HOT_FINAL fixed={FIXED} current={} sender_closed={closed} snapshot={snapshot} run={RUN_ID}",
                s.hot.current
            );
            s.outer.emit("caption", json!("已核对回调与草稿"));
        }
        _ => return false,
    }
    true
}
