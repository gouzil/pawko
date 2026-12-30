//! Protected v2 application lifecycle in the isolated Android AppView.
use super::*;

#[path = "app_management.rs"]
mod app_management;
use app_management::{SelectedApp, perform};
use nsh_engine::HostChannel;

const PAGE_ACTIONS: [&str; 6] = [
    "version.open",
    "version.start",
    "draft.read",
    "draft.write",
    "split.calculate",
    "version.status",
];

fn page_scope(action: &str) -> Scope {
    Scope {
        page: PAGE.into(),
        task: REQ.into(),
        ..scope(action)
    }
}

fn lifecycle(base: &Path) -> Option<(i64, bool)> {
    let sql = db(base);
    let has_table: bool = sql
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='app_lifecycle')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    if !has_table {
        return None;
    }
    sql.query_row(
        "SELECT generation,disabled FROM app_lifecycle WHERE user=?1 AND app=?2",
        [USER, APP],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .unwrap()
}

fn grants(base: &Path) -> i64 {
    db(base)
        .query_row(
            "SELECT count(*) FROM authority_grants WHERE user=?1 AND resource=?2
             AND action NOT IN ('app.status','app.disable','app.reenable')",
            [USER, APP],
            |row| row.get(0),
        )
        .unwrap()
}

fn evidence(base: &Path, stage: &str) {
    let (generation, disabled) = lifecycle(base).unwrap_or_default();
    let snapshot = hot_snapshot(base);
    log::warn!(
        "P09_LIFECYCLE stage={stage} pid={} generation={generation} disabled={disabled} business_grants={} snapshot={snapshot} run={RUN_ID}",
        std::process::id(),
        grants(base)
    );
}

pub(super) fn blocks_open(base: &Path) -> bool {
    let Some((_, disabled)) = lifecycle(base) else {
        return false;
    };
    let mut h = reopen_host(base);
    let authorized = h
        .execute(|s| Ok(s.authorize(page_scope("version.start")).is_ok()))
        .unwrap();
    if disabled {
        assert!(!authorized && grants(base) == 0);
        let denial = h
            .execute(|s| Ok(s.grant(page_scope("version.start"))))
            .unwrap()
            .unwrap_err();
        assert_eq!(denial, "application disabled");
        log::warn!("P09_START_DENIED reason={denial:?} run={RUN_ID}");
        evidence(base, "cold_disabled");
    } else if !authorized {
        assert_eq!(grants(base), 0);
        evidence(base, "cold_needs_grant");
    }
    !authorized
}

fn managed(
    h: &mut ExclusiveHost,
    base: &Path,
    action: &str,
    channel: Option<HostChannel>,
) -> Result<Value, String> {
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    let selection = SelectedApp {
        scope: page_scope("app.status"),
        package_digest: offline::TWO_HASH.into(),
        trust_dir: base.join("trust"),
        head: Some(Arc::new(head(base, &root))),
        root,
        approved: approved(),
        runtime: "0.11.1".into(),
        split_views: channel
            .map(|channel| (APP.into(), channel))
            .into_iter()
            .collect(),
    };
    ticket(h, REQ, "app.status");
    if action != "app.status" {
        ticket(h, REQ, action);
    }
    let receipt = perform(h, &selection, action)?;
    assert_eq!(receipt["build"], 2);
    assert_eq!(receipt["draft_retained"], true);
    assert_eq!(receipt["startup_unconfirmed"], false);
    assert_eq!(receipt["startup_failed"], false);
    log::warn!("P09_MANAGEMENT_RECEIPT action={action} receipt={receipt} run={RUN_ID}");
    Ok(receipt)
}

fn status(receipt: &Value) -> String {
    let state = if receipt["disabled"] == true {
        "应用已停用"
    } else {
        "打开应用须按现有规则授权"
    };
    let pending = if receipt["in_flight"].as_u64().unwrap() > 0 {
        " · 在途结果待核对"
    } else {
        ""
    };
    format!("{state} · 保留已安装版本 2 · 草稿和本地标题已保留{pending}")
}

fn manage_stopped(context: &ComponentContext, h: &mut ExclusiveHost, base: &Path, action: &str) {
    match action {
        "manage-status" => {
            let receipt = managed(h, base, "app.status", None).unwrap();
            context.emit("caption", json!(status(&receipt)));
            evidence(base, "status");
        }
        "manage-reenable" => {
            let previous = lifecycle(base).unwrap();
            assert!(previous.1);
            let before = hot_snapshot(base);
            let result = managed(h, base, "app.reenable", None);
            assert_eq!(hot_snapshot(base), before);
            assert_eq!(grants(base), 0);
            match result {
                Ok(receipt) => {
                    assert_eq!(lifecycle(base), Some((previous.0, false)));
                    context.emit("caption", json!(status(&receipt)));
                    evidence(base, "reenabled");
                }
                Err(error) => {
                    assert!(error.starts_with("revoked: "), "{error}");
                    assert_eq!(lifecycle(base), Some(previous));
                    context.emit("caption", json!("当前包已吊销 · 应用保持停用"));
                    log::warn!("P09_REENABLE_DENIED reason={error:?} run={RUN_ID}");
                    evidence(base, "reenable_denied");
                }
            }
        }
        "manage-revoke" => {
            assert!(lifecycle(base).unwrap().1);
            let root = PublicKey::from_base64(ROOT.trim()).unwrap();
            let trust = TrustInput {
                directory: &base.join("trust"),
                root: &root,
                approved: &approved(),
                runtime: "0.11.1",
            };
            let before = hot_snapshot(base);
            let list = nsh_package::Revocations::from_json(n06_hot::NEXT).unwrap();
            let accepted = h.apply_package_revocations(&trust, list).unwrap();
            assert_eq!(accepted.sequence, 2);
            let package = n06::trust_for_build(&trust, 2).verify(offline::TWO, "");
            assert!(matches!(package, Err(nsh_package::Error::Revoked(_))));
            assert_eq!(hot_snapshot(base), before);
            context.emit("caption", json!("当前包吊销清单已核验"));
            log::warn!(
                "P09_REVOCATION sequence=2 list={} package={} run={RUN_ID}",
                super::super::digest(n06_hot::NEXT.as_bytes()),
                offline::TWO_HASH
            );
            evidence(base, "revoked");
        }
        _ => (),
    }
}

pub(crate) fn cold_control(page: &mut MiniApp, context: &ComponentContext, action: &str) {
    let base = storage_dir(context);
    if !base.exists() {
        return;
    }
    let Some((_, disabled)) = lifecycle(&base) else {
        return;
    };
    let mut h = reopen_host(&base);
    if action != "manage-authorize" {
        manage_stopped(context, &mut h, &base, action);
        return;
    }
    if disabled {
        manage_stopped(context, &mut h, &base, "manage-status");
        return;
    }
    assert_eq!(grants(&base), 0);
    let before = hot_snapshot(&base);
    for action in PAGE_ACTIONS {
        ticket(&mut h, REQ, action);
    }
    assert_eq!(grants(&base), PAGE_ACTIONS.len() as i64);
    assert_eq!(hot_snapshot(&base), before);
    evidence(&base, "authorized");
    let (bundle, state) = prepare_open(context, &base, 2, h);
    MiniApp::bind_split(&page.app.host(), &state);
    page._health = MiniApp::load_split(context, &page.app, bundle, &state);
    page.state = Some(state);
    page.first_context = None;
}

pub(crate) fn live_control(app: &AppView, state: &Mutex<State>, action: &str) -> bool {
    if !action.starts_with("manage-") {
        return false;
    }
    let mut s = state.lock().unwrap();
    if s.build != 2 || !s.healthy {
        return true;
    }
    let base = s.trust_dir.parent().unwrap().to_path_buf();
    match action {
        "manage-disable" => {
            let was_active = s.active;
            let previous = lifecycle(&base).unwrap_or_default();
            let before = hot_snapshot(&base);
            let pending = usize::from(s.hot.held.is_some());
            if let Some(call) = &s.hot.held {
                assert_eq!(s.hot.original.as_ref().unwrap(), &before);
                s.hot.submitted = Some(serde_json::to_vec(call.data()).unwrap());
            }
            let receipt = managed(&mut s.h, &base, "app.disable", Some(app.host())).unwrap();
            assert_eq!(receipt["disabled"], true);
            assert_eq!(receipt["in_flight"], pending);
            assert_eq!(
                lifecycle(&base),
                Some((previous.0 + i64::from(!previous.1), true))
            );
            assert_eq!(grants(&base), 0);
            assert_eq!(hot_snapshot(&base), before);
            assert!(format!("{:?}", app.host()).contains("handlers: []"));
            s.active = false;
            s.outer.emit("caption", json!(status(&receipt)));
            evidence(
                &base,
                if previous.1 {
                    "disable_repeat"
                } else {
                    "disabled"
                },
            );
            drop(s);
            if was_active {
                app.load(n06_hot::stopped_bundle());
            }
        }
        "manage-deliver" => {
            let call = s.hot.held.take().unwrap();
            let data = s.hot.submitted.clone().unwrap();
            let before = hot_snapshot(&base);
            assert!(call.sender().is_closed());
            let expected = "application disabled or permission retired";
            let result = n06_hot::dispatch(&mut s, &data);
            assert_eq!(result.as_ref().unwrap_err(), expected);
            call.reply(result);
            assert_eq!(hot_snapshot(&base), before);
            log::warn!("P09_INFLIGHT rejected=1 sender_closed=1 writes_delta=0 run={RUN_ID}");
            assert_eq!(n06_hot::dispatch(&mut s, &data).unwrap_err(), expected);
            assert_eq!(hot_snapshot(&base), before);
            s.outer.emit("caption", json!("在途和迟到回调均已拒绝"));
            log::warn!("P09_LATE replay_rejected=1 writes_delta=0 run={RUN_ID}");
            evidence(&base, "after_callbacks");
        }
        _ if !s.active => {
            let context = s.outer.clone();
            manage_stopped(&context, &mut s.h, &base, action);
        }
        _ => (),
    }
    true
}
