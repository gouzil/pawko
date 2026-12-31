//! Isolated host-owned status surface. Candidate code never receives the inspection tickets.
use super::*;
use pawko_personal_shared::recovery::StartupState;

#[path = "queue_review.rs"]
pub(crate) mod queue_review;
#[cfg(feature = "app-lifecycle")]
#[path = "app_lifecycle_case.rs"]
pub(crate) mod app_lifecycle_case;
#[cfg(feature = "app-lifecycle")]
#[path = "app_uninstall_case.rs"]
pub(crate) mod app_uninstall_case;

const CHECK: &str = "host-inspection";
const TITLE: &str = "合成的本地标题";
const REVIEW: &str = "network-preview";
const UNKNOWN: &str = "本地数据暂时无法核对";
const STOPPED: &str = "此页已停用，分账编辑已停止";
const ACTIVE: &str = "本机分账页已重新打开";
const DENIED: &str = "新版要求联网，宿主策略已拒绝更新";

// Only host-owned labels reach this separate NSH view. The test reads the rendered text.
fn show(lines: &[&str]) {
    let source = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../nsh_split_fixture/management_view.js"))
        .replace("__PAWKO_MANAGEMENT_CONTROLS__", "false")
        .replace("__PAWKO_STATUS_LABELS__", &serde_json::to_string(lines).unwrap());
    let mut local = caps().unwrap();
    local["host"] = json!([]);
    let shell = Bundle::source(source)
        .with_capabilities_json(Some(&local.to_string()))
        .unwrap();
    let mut screen = Headless::start(EngineConfig::new(shell)).unwrap();
    screen.wait_for(lines[0]).unwrap();
    assert_eq!(screen.screen().texts(), lines);
    assert!(format!("{:?}", screen.host()).contains("handlers: []"));
    println!("NOTICE {}", screen.screen().texts().join(" | "));
}

// Read the installation again for each screen. Never transfer titles, draft values or prompts.
fn inspect(h: &mut ExclusiveHost, t: &TrustInput, old: &[u8]) -> Option<bool> {
    h.execute(|s| {
        let Ok(read) = s.authorize(scope(CHECK, "draft.read")) else {
            return Ok(None);
        };
        let Ok(status) = s.authorize(scope(CHECK, "version.status")) else {
            return Ok(None);
        };
        let Ok(open) = s.authorize(scope(CHECK, "version.open")) else {
            return Ok(None);
        };
        let Some((title, _, raw)) = s.open_draft(&read, APP)? else {
            return Ok(None);
        };
        let Ok(data) = serde_json::from_str::<Value>(&raw) else {
            return Ok(None);
        };
        if title.trim().is_empty()
            || data["total"].as_u64().is_none()
            || !data["weights"].is_array()
            || !data["ids"].is_array()
            || !s
                .pending(&read, APP)?
                .iter()
                .any(|(request, _, _)| request == REVIEW)
            || s.startup_state(&status, APP)? != Some(StartupState::Eligible)
            || s.reopen_version(&open, APP, &digest(old), t)?.as_deref() != Some(old)
        {
            return Ok(None);
        }
        match s.authorize(scope("view", "draft.write")) {
            Ok(_) => Ok(Some(true)),
            Err(reason) if reason == "denied" => Ok(Some(false)),
            Err(_) => Ok(None),
        }
    })
    .ok()
    .flatten()
}

fn notice(h: &mut ExclusiveHost, t: &TrustInput, old: &[u8], event: &'static str) {
    let Some(write) = inspect(h, t, old) else {
        show(&[UNKNOWN]);
        return;
    };
    let mut lines = vec![event];
    if event == STOPPED {
        lines.push("还有一项调整待核对，请勿重复提交");
    }
    if event == DENIED {
        lines.push("候选版本 2 未启用，版本 1 可继续使用");
        lines.push("原编辑许可已失效");
    }
    lines.extend(["草稿和本地标题已保留", "本机保留版本 1", "升级请求仍待处理"]);
    lines.push(if write {
        "本次已重新获准编辑"
    } else {
        "当前未获编辑授权"
    });
    show(&lines);
}

fn audit(d: &Path, old: &[u8], expected_writes: i64) {
    let db =
        Connection::open_with_flags(d.join("state.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let active: (i64, Vec<u8>) = db
        .query_row(
            "SELECT build,package FROM current_versions WHERE user='alice' AND app=?1",
            [APP],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(active.0, 1);
    assert_eq!(active.1, old);
    for table in [
        "candidates",
        "recovery_intents",
        "activations",
        "startup_attempts",
    ] {
        let n = db
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE app=?1 AND build=2"),
                [APP],
                |r| r.get::<_, i64>(0),
            )
            .unwrap();
        assert_eq!(n, 0, "{table}");
    }
    let net: i64 = db
        .query_row(
            "SELECT count(*) FROM grant_audit
         WHERE action NOT IN ('draft.enqueue','draft.read','draft.write','split.calculate',
                              'version.start','version.open','version.status','version.preview',
                              'app.status','app.disable','app.reenable','app.uninstall','app.reinstall')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(net, 0);
    assert_eq!(
        db.query_row(
            "SELECT status FROM requests WHERE app=?1 AND request=?2",
            [APP, REVIEW],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "pending"
    );
    let n: i64 = db
        .query_row("SELECT count(*) FROM write_audit", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, expected_writes);
    println!(
        "AUDIT installed=1 candidate=0 intent=0 activation2=0 startup2=0 network_or_enable_grants=0 draft_updates={n}"
    );
}

fn open_page(
    d: &Path,
    mut h: ExclusiveHost,
    version: (u64, &[u8]),
    t: &TrustInput,
    phase: &str,
    prior: &Value,
) -> (Headless, Arc<Mutex<ViewHost>>) {
    let (build, old) = version;
    let st = issue(&mut h, "view", "version.start");
    let op = issue(&mut h, "view", "version.open");
    let prepared = h
        .execute(|s| s.begin_start(&st, &op, APP, &digest(old), phase, t))
        .unwrap();
    assert_eq!(prepared.package, old);
    let mut tr = open_store(t.directory, StoreAccess::Existing).unwrap();
    tr.add_root(t.root.clone());
    let verified = pawko_personal_trust::verify(
        &tr,
        &prepared.package,
        "",
        APP,
        &HostProfile::new(t.runtime),
        t.approved,
    )
    .unwrap();
    assert_eq!(verified.app.build, build);
    assert_eq!(tr.accepted_build(APP), Some(build));
    assert_eq!(
        verified.source.as_bytes(),
        fs::read(d.join(format!("output-{}/build/bundle.js", build.min(2)))).unwrap()
    );
    let raw = input(d);
    let ids = raw["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap().to_string())
        .collect();
    let shared = Arc::new(Mutex::new(ViewHost {
        read: issue(&mut h, "view", "draft.read"),
        write: issue(&mut h, "view", "draft.write"),
        calc: issue(&mut h, "view", "split.calculate"),
        h,
        ids,
        calls: vec![],
    }));
    let mut cfg = EngineConfig::new(
        Bundle::source(verified.source)
            .with_capabilities_json(Some(&t.approved.as_ref().unwrap().to_string()))
            .unwrap(),
    );
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.host = channel(shared.clone(), Arc::new(AtomicBool::new(false)));
    let mut page = Headless::start(cfg).unwrap();
    page.wait_for("Ready").unwrap();
    let mut state = shared.lock().unwrap();
    assert_eq!(state.calls.len(), 1);
    assert_eq!(&state.calls[0].1["inputs"], prior);
    state
        .h
        .execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, t))
        .unwrap();
    drop(state);
    println!("START phase={phase} build={build} verified=true ready=true stored_input=true");
    (page, shared)
}

fn exercise(page: &mut Headless, shared: &Arc<Mutex<ViewHost>>, offset: f32) -> Value {
    page.drag(
        "label:成人A weight",
        Point::new(Points(offset), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    page.wait_for("Ready").unwrap();
    page.wait(std::time::Duration::from_millis(250)).unwrap();
    let state = shared.lock().unwrap();
    assert_eq!(state.calls.len(), 2);
    assert_eq!(state.calls[1].0, "pawko.split.update");
    let result = &state.calls[1].1;
    assert_ne!(result["inputs"], state.calls[0].1["inputs"]);
    assert_eq!(
        result["amounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .sum::<u64>(),
        30000
    );
    result["inputs"].clone()
}

fn inspector(h: &mut ExclusiveHost, trust: &TrustInput, old: &[u8]) {
    assert!(inspect(h, trust, old).is_none());
    notice(h, trust, old, ACTIVE);
    issue(h, CHECK, "version.open");
    issue(h, CHECK, "version.status");
    assert!(inspect(h, trust, old).is_none());
    notice(h, trust, old, DENIED);
    issue(h, CHECK, "draft.read");
    assert!(inspect(h, trust, old).is_some());
    let read = issue(h, CHECK, "draft.read");
    assert!(
        h.execute(|s| Ok(s.open_draft(&read, "com.example.different")))
            .unwrap()
            .is_err()
    );
    assert!(
        h.execute(|s| Ok(s.authorize(scope("view", "draft.write"))))
            .unwrap()
            .is_err()
    );
}

pub(crate) fn deny(d: &Path, mut h: ExclusiveHost, packages: &[Vec<u8>], t: &TrustInput) {
    println!("REVIEW_PID {}", std::process::id());
    let old = &packages[0];
    let candidate = &packages[1];
    let mut tr = open_store(t.directory, StoreAccess::Existing).unwrap();
    tr.add_root(t.root.clone());
    let installed =
        pawko_personal_trust::verify(&tr, old, "", APP, &HostProfile::new(t.runtime), t.approved).unwrap();
    let next = tr.verify(candidate, "").unwrap();
    HostProfile::new(t.runtime).check(&next.requirements).unwrap();
    assert_eq!(installed.app.id, next.app.id);
    assert_eq!(
        next.source.as_bytes(),
        fs::read(d.join("output-2/build/bundle.js")).unwrap()
    );
    assert_eq!(installed.app.version, next.app.version);
    assert_ne!(installed.source, next.source);
    assert_eq!(installed.key_id, next.key_id);
    assert_eq!((installed.app.build, next.app.build), (1, 2));
    assert_ne!(installed.sha256, next.sha256);
    let mut extra = installed.capabilities.unwrap();
    assert_eq!(extra["network"], json!({"hosts":[],"http":[]}));
    extra["network"]["hosts"] = json!(["example.invalid"]);
    assert_eq!(next.capabilities, Some(extra));
    assert_eq!(tr.accepted_build(APP), Some(1));
    assert_eq!(t.approved, &caps());
    assert!(next.extension.is_none());
    let mut corrupt = candidate.clone();
    *corrupt.last_mut().unwrap() ^= 1;
    assert!(tr.verify(&corrupt, "").is_err());

    println!(
        "SIGNATURE id={APP} old_build=1 new_build=2 key_same=true old={} candidate={} only_capability_delta=network.hosts[example.invalid] tamper_rejected=true",
        digest(old),
        digest(candidate)
    );
    drop(tr);

    // Finish the separately approved installation session before reviewing the successor.
    assert!(
        h.execute(|s| Ok(s.authorize(scope("replay-1", "version.enable"))))
            .unwrap()
            .is_ok()
    );
    h.recover().unwrap();
    assert!(
        h.execute(|s| Ok(s.authorize(scope("replay-1", "version.enable"))))
            .unwrap()
            .is_err()
    );
    println!(
        "BASELINE old_enable_ticket_available=true explicit_session_recovery=true old_grant_after=false"
    );
    let seed = issue(&mut h, "setup", "draft.write");
    h.execute(|s| s.save_draft(&seed, APP, TITLE, "approved test", &input(d).to_string()))
        .unwrap();
    h.execute(|s| s.revoke(&scope("setup", "draft.write"))).unwrap();
    let db = Connection::open(d.join("state.sqlite")).unwrap();
    db.execute_batch("CREATE TABLE write_audit (id INTEGER PRIMARY KEY);
        CREATE TRIGGER draft_changes AFTER UPDATE ON drafts BEGIN INSERT INTO write_audit VALUES (NULL); END;
        CREATE TABLE grant_audit (action TEXT NOT NULL);
        CREATE TRIGGER granted AFTER INSERT ON authority_grants BEGIN INSERT INTO grant_audit VALUES (NEW.action); END;").unwrap();
    let q = issue(&mut h, REVIEW, "draft.enqueue");
    let source = h.execute(|s| s.enqueue(&q, APP, REVIEW)).unwrap();
    draft_preview::dispatch(d, REVIEW, &source, REVIEW, 2);
    let (mut current, initial) = open_page(d, h, (1, old), t, "baseline", &input(d));
    audit(d, old, 0);
    let changed = exercise(&mut current, &initial, 30.);
    fs::write(d.join("expected.json"), serde_json::to_vec(&changed).unwrap()).unwrap();
    audit(d, old, 1);
    println!("BEFORE_PREVIEW open=1 update=1 writes=1");
    let mut baseline = initial.lock().unwrap();
    let h = &mut baseline.h;
    let job = draft_preview::select(d, h, REVIEW, REVIEW, 2).unwrap();
    let error = job.deliver(h, REVIEW, candidate, t).unwrap_err();
    assert_eq!(error, "capability approval mismatch");
    assert!(h.execute(|_| Ok(())).is_err());
    assert!(current.screen().texts().contains(&"Ready"));
    audit(d, old, 1);
    notice(h, t, old, DENIED);
    println!("PREVIEW signed=true policy=capability_mismatch user_decision=not_reached blocked=true");
    drop(baseline);
    cycles::stop(current);
    audit(d, old, 1);
    println!("VIEW_CLOSED installed=1 application_uninstall=not_called");
    let mut baseline = initial.lock().unwrap();
    let h = &mut baseline.h;
    h.recover().unwrap();
    assert!(
        h.execute(|s| Ok(s.authorize(scope("view", "draft.write"))))
            .unwrap()
            .is_err()
    );
    drop(baseline);
    drop(initial);
    let mut h = host(d);
    inspector(&mut h, t, old);
    notice(&mut h, t, old, DENIED);
    let (mut page, shared) = open_page(d, h, (1, old), t, "after-policy", &changed);
    {
        let mut state = shared.lock().unwrap();
        assert_eq!(inspect(&mut state.h, t, old), Some(true));
        notice(&mut state.h, t, old, DENIED);
    }
    audit(d, old, 1);
    #[cfg(feature = "app-lifecycle")]
    if std::env::var("PAWKO_APP_LIFECYCLE").as_deref() == Ok("failed") {
        app_lifecycle_case::failed(d, page, shared, t, old);
        return;
    }
    let held = Arc::new(Mutex::new(None));
    let queue = held.clone();
    page.host().handle("pawko.split.update", move |call| {
        assert!(queue.lock().unwrap().replace(call).is_none())
    });
    page.drag(
        "label:成人B weight",
        Point::new(Points(-30.), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    let call = held.lock().unwrap().take().unwrap();
    let sender = call.sender();
    assert!(!sender.is_closed());
    let retired = page.host().clone();
    assert_ne!(call.data(), &changed);
    assert_eq!(page.host().calls_in_flight(), 1);
    #[cfg(feature = "app-lifecycle")]
    if let Ok(mode) = std::env::var("PAWKO_APP_REMOVAL") {
        app_uninstall_case::remove(&mode, d, page, shared, call, t, old);
        return;
    }
    #[cfg(feature = "app-lifecycle")]
    if let Ok(mode) = std::env::var("PAWKO_APP_LIFECYCLE") {
        app_lifecycle_case::disable(&mode, d, page, shared, call, t, old);
        return;
    }
    {
        let mut state = shared.lock().unwrap();
        for action in [
            "draft.write",
            "draft.read",
            "split.calculate",
            "version.start",
            "version.open",
        ] {
            state.h.execute(|s| s.revoke(&scope("view", action))).unwrap();
        }
    }
    cycles::stop(page);
    assert!(sender.is_closed() && !sender.send("probe", json!(null)).unwrap());
    assert_eq!(retired.calls_in_flight(), 1);
    let mut state = shared.lock().unwrap();
    let ViewHost { h, read, write, .. } = &mut *state;
    assert_eq!(
        h.execute(|s| Ok(s.rename_draft(write, APP, "stale")))
            .unwrap()
            .unwrap_err(),
        "stale or denied"
    );
    assert_eq!(
        h.execute(|s| Ok(s.open_draft(read, APP))).unwrap().unwrap_err(),
        "stale or denied"
    );
    assert_eq!(inspect(h, t, old), Some(false));
    notice(h, t, old, STOPPED);
    let view_grants: i64 = db
        .query_row(
            "SELECT count(*) FROM authority_grants WHERE resource=?1 AND task='view'",
            [APP],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(view_grants, 0);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM authority_grants WHERE resource=?1 AND action='draft.write'",
            [APP],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    let inspected = issue(h, CHECK, "draft.read");
    let (title, _, raw) = h.execute(|s| s.open_draft(&inspected, APP)).unwrap().unwrap();
    assert_eq!(title, TITLE);
    assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), changed);
    // Renew the same scopes under simulated approval before the real held call is dispatched.
    for action in ["draft.read", "draft.write", "split.calculate"] {
        issue(h, "view", action);
    }
    drop(state);
    answer(shared.clone(), call);
    let late = shared.lock().unwrap().calls.last().unwrap().1.clone();
    assert_eq!(late["rejected"], true);
    assert_eq!(late["error"], "stale or denied");
    assert_eq!(retired.calls_in_flight(), 0);
    audit(d, old, 1);
    let mut state = shared.lock().unwrap();
    assert!(state.h.execute(|_| Ok(())).is_err());
    state.h.recover().unwrap();
    assert!(inspect(&mut state.h, t, old).is_none());
    let cleared: i64 = db
        .query_row("SELECT count(*) FROM authority_grants", [], |r| r.get(0))
        .unwrap();
    assert_eq!(cleared, 0);
    // A fresh, read-only simulated review can now distinguish the held edit from the saved one.
    for action in ["version.open", "version.status", "draft.read"] {
        issue(&mut state.h, CHECK, action);
    }
    let inspection = issue(&mut state.h, CHECK, "draft.read");
    let (name, _, raw) = state
        .h
        .execute(|s| s.open_draft(&inspection, APP))
        .unwrap()
        .unwrap();
    assert_eq!(name, TITLE);
    assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), changed);
    notice(&mut state.h, t, old, "此页已停用，最后一项调整未写入");
    state.h.recover().unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM authority_grants", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    println!(
        "STOP handlers=0 sender_closed=true old_read_denied=true old_write_denied=true late_writes=0 grants_after_recovery=0"
    );
}

pub(crate) fn reopen(d: &Path, check_only: bool) {
    println!("REOPEN_PID {}", std::process::id());
    let public = root(d);
    let approved = caps();
    let trust = TrustInput {
        directory: &d.join("trust"),
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let old = fs::read(d.join("v1.nshpkg")).unwrap();
    let mut h = ExclusiveHost::acquire(d, "alice", "test-device").unwrap();
    assert!(h.execute(|_| Ok(())).is_err());
    let prior =
        Connection::open_with_flags(d.join("state.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let grants_before: i64 = prior
        .query_row("SELECT count(*) FROM authority_grants", [], |r| r.get(0))
        .unwrap();
    assert_eq!(grants_before == 0, !check_only);
    h.recover().unwrap();
    let writes_before = if check_only { 2 } else { 1 };
    audit(d, &old, writes_before);
    inspector(&mut h, &trust, &old);
    let r = issue(&mut h, CHECK, "draft.read");
    let (title, source, raw) = h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap();
    assert_eq!(title, TITLE);
    assert_eq!(source, "approved test");
    let saved: Value = serde_json::from_str(&raw).unwrap();
    let snapshot = if check_only { "after-edit.json" } else { "expected.json" };
    assert_eq!(saved, jsonfile(&d.join(snapshot)));
    assert_ne!(saved, input(d));
    assert_eq!(inspect(&mut h, &trust, &old), Some(false));
    notice(&mut h, &trust, &old, "已重开，编辑需重新授权");
    let attempt = if check_only { "reopen-check" } else { "reopen" };
    let (mut page, shared) = open_page(d, h, (1, &old), &trust, attempt, &saved);
    notice(&mut shared.lock().unwrap().h, &trust, &old, ACTIVE);
    audit(d, &old, writes_before);
    if check_only {
        page.wait(std::time::Duration::from_millis(250)).unwrap();
        assert_eq!(shared.lock().unwrap().calls.len(), 1);
        cycles::stop(page);
        audit(d, &old, writes_before);
        println!("REOPEN_CHECK retained_inputs=true old_build=1 open=1 update=0 writes_delta=0");
        return;
    }
    let result = exercise(&mut page, &shared, 30.);
    assert_ne!(result, saved);
    fs::write(d.join("after-edit.json"), serde_json::to_vec(&result).unwrap()).unwrap();
    cycles::stop(page);
    audit(d, &old, 2);
    println!(
        "REOPEN fresh_authorization=true preserved_title=true retained_inputs=true old_build=1 open=1 update=1 writes=1"
    );
}
