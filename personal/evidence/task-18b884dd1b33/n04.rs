use super::*;
use nsh_engine::parse_capabilities;
use nsh_testing::StubNetwork;
use rusqlite::{OpenFlags, OptionalExtension, params};
use std::time::Duration;

const BASE: &str = "n04-manual";
const EXTRA: &str = "n04-expanded";
const LEDGER: &str = "pawko.ledger.read";
const OPEN: &str = "pawko.split.open";
const UPDATE: &str = "pawko.split.update";
const URL: &str = "https://example.invalid/n04";
const FILE: &str = "/synthetic/ledger/n04.txt";

fn db(job: &Path) -> Connection {
    Connection::open_with_flags(job.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

fn count(db: &Connection, table: &str, build: u64) -> i64 {
    db.query_row(
        &format!("SELECT count(*) FROM {table} WHERE app=?1 AND build=?2"),
        params![APP, build],
        |r| r.get(0),
    )
    .unwrap()
}

fn writes(db: &Connection) -> i64 {
    db.query_row("SELECT count(*) FROM draft_audit", [], |r| r.get(0))
        .unwrap()
}

fn draft(db: &Connection) -> Option<(String, Value)> {
    db.query_row(
        "SELECT title,inputs FROM drafts WHERE user='alice' AND app=?1",
        [APP],
        |r| Ok((r.get(0)?, r.get::<_, String>(1)?)),
    )
    .optional()
    .unwrap()
    .map(|(title, input)| (title, serde_json::from_str(&input).unwrap()))
}

fn inputs(total: u64, weights: [u64; 3]) -> Value {
    json!({"total":total,"fixed":0,"ids":["adult1","adult2","child"],"weights":weights})
}

pub(crate) fn install(d: &Path, key: &SecretKey, cert: &nsh_package::Certificate, t: &TrustInput) {
    let source = fs::read_to_string(d.join("bundle.js")).unwrap();
    let approved = t.approved.as_ref().unwrap();
    assert_eq!(&jsonfile(&d.join("capabilities.json")), approved);
    let mut expanded = approved.clone();
    expanded["network"]["hosts"] = json!(["example.invalid"]);
    expanded["fs"]["read"] = json!(["/synthetic/ledger"]);
    for (number, declared) in [(1, approved), (2, &expanded)] {
        let bytes = build(
            &Contents::new(
                App {
                    id: APP.into(),
                    name: "Synthetic N04".into(),
                    version: number.to_string(),
                    build: number,
                },
                &source,
            )
            .capabilities(declared.clone()),
            key,
            cert,
        )
        .unwrap();
        let mut truth = nsh_package::TrustStore::new();
        truth.add_root(t.root.clone());
        let verified = pawko_personal_trust::verify(
            &truth,
            &bytes,
            "",
            APP,
            &HostProfile::new(t.runtime),
            &Some(declared.clone()),
        )
        .unwrap();
        assert_eq!(verified.source, source);
        fs::write(d.join(format!("v{number}.nshpkg")), &bytes).unwrap();
        println!(
            "SIGN pid={} build={number} package={} source={} declared={declared}",
            std::process::id(),
            digest(&bytes),
            digest(source.as_bytes())
        );
    }

    let mut h = host(d);
    let db = Connection::open(d.join("state.sqlite")).unwrap();
    let source = "synthetic standalone N04 base";
    assert_eq!(
        db.execute(
            "INSERT INTO requests VALUES ('alice',?1,?2,?3,?4,'pending')",
            params![APP, BASE, source, digest(source.as_bytes())],
        )
        .unwrap(),
        1
    );
    db.execute_batch(
        "CREATE TABLE draft_audit(kind TEXT);
         CREATE TRIGGER n04_insert AFTER INSERT ON drafts BEGIN INSERT INTO draft_audit VALUES('insert'); END;
         CREATE TRIGGER n04_update AFTER UPDATE ON drafts BEGIN INSERT INTO draft_audit VALUES('update'); END;
         CREATE TRIGGER n04_delete AFTER DELETE ON drafts BEGIN INSERT INTO draft_audit VALUES('delete'); END;
         CREATE TABLE grant_audit(action TEXT, task TEXT);
         CREATE TRIGGER n04_grant AFTER INSERT ON authority_grants BEGIN
           INSERT INTO grant_audit VALUES (new.action,new.task); END;"
    ).unwrap();
    let base = fs::read(d.join("v1.nshpkg")).unwrap();
    let digest = digest(&base);
    let p = issue(&mut h, BASE, "version.preview");
    let e = issue(&mut h, BASE, "version.enable");
    h.execute(|s| s.preview_candidate(&p, APP, BASE, &base, &digest, t))
        .unwrap();
    h.execute(|s| s.prepare_recovery(&e, APP, BASE, &digest, t))
        .unwrap();
    assert!(
        h.execute(|s| s.resume_recovery(&e, APP, BASE, &digest, t))
            .unwrap()
    );
    assert_eq!(draft(&db), None);
    assert_eq!(count(&db, "activations", 1), 1);
    println!("INSTALL draft_rows=0 manual_activation=1 expanded_activation=0");
}

fn configured(source: String, approval: &Value, grant_text: &str) -> Result<Bundle, String> {
    let mut bundle = Bundle::source(source).with_capabilities_json(Some(&approval.to_string()))?;
    bundle.policy.granted = Some(parse_capabilities(grant_text)?);
    let access = bundle.policy.access();
    assert!(!access.allows_http("GET", URL));
    assert!(nsh_core::host_channel::check_call(&access, LEDGER).is_err());
    assert!(nsh_core::host_channel::check_call(&access, OPEN).is_ok());
    assert!(nsh_core::host_channel::check_call(&access, UPDATE).is_ok());
    Ok(bundle)
}

fn read_source(
    d: &Path,
    h: &mut ExclusiveHost,
    base: &[u8],
    t: &TrustInput,
    open: &Ticket,
) -> String {
    assert_eq!(
        h.execute(|s| s.reopen_version(open, APP, &digest(base), t))
            .unwrap()
            .as_deref(),
        Some(base)
    );
    let mut store = open_store(t.directory, StoreAccess::Existing).unwrap();
    store.add_root(t.root.clone());
    let verified = pawko_personal_trust::verify(
        &store,
        base,
        "",
        APP,
        &HostProfile::new(t.runtime),
        t.approved,
    )
    .unwrap();
    assert_eq!(
        verified.source.as_bytes(),
        fs::read(d.join("bundle.js")).unwrap()
    );
    verified.source
}

fn deny_and_recover(
    d: &Path,
    mut h: ExclusiveHost,
    base: &[u8],
    t: &TrustInput,
    db: &Connection,
) -> ExclusiveHost {
    let before = (draft(db), writes(db));
    assert!(before.0.is_some());
    let q = issue(&mut h, EXTRA, "draft.enqueue");
    h.execute(|s| s.enqueue(&q, APP, EXTRA).map(|_| ()))
        .unwrap();
    let p = issue(&mut h, EXTRA, "version.preview");
    let extra = fs::read(d.join("v2.nshpkg")).unwrap();
    assert_eq!(
        h.execute(|s| s.preview_candidate(&p, APP, EXTRA, &extra, &digest(&extra), t))
            .unwrap_err(),
        "capability approval mismatch",
    );
    assert_eq!(h.execute(|_| Ok(())).unwrap_err(), "host recovery required");
    for table in [
        "candidates",
        "recovery_intents",
        "activations",
        "startup_attempts",
    ] {
        assert_eq!(count(db, table, 2), 0);
    }
    assert_eq!((draft(db), writes(db)), before);
    println!(
        "PREVIEW_DENIED error=capability_approval_mismatch host_blocked=true user_choice=not_reached candidate=0 start=0 activation=0"
    );
    retention::show(&[
        "宿主策略拒绝联网与账单读取声明",
        "候选未启用，旧页与草稿保留",
    ]);
    h.recover().unwrap();

    let opened = count(db, "startup_attempts", 1);
    let open = issue(&mut h, "n04-config", "version.open");
    let source = read_source(d, &mut h, base, t, &open);
    let invalid = "{invalid grant";
    let result = configured(source, t.approved.as_ref().unwrap(), invalid);
    let error = result
        .err()
        .expect("invalid runtime authorization was accepted");
    assert!(error.starts_with("capabilities:"), "{error}");
    // A failed preflight never reaches begin_start or Headless::start.
    assert_eq!(count(db, "startup_attempts", 1), opened);
    assert_eq!((draft(db), writes(db)), before);
    println!(
        "GRANT_CONFIG_DENIED parse_error={error:?} page_launches=0 startup_delta=0 draft_delta=0"
    );
    retention::show(&["授权配置失败，分账页未启动", "原草稿保留"]);
    h
}

pub(crate) fn phase(d: &Path, phase: &str) {
    let db = db(d);
    let reopened = match phase {
        "manual" => false,
        "reopen" => true,
        _ => panic!("unknown N04 phase"),
    };
    let before = (draft(&db), writes(&db));
    if !reopened {
        assert_eq!(before, (None, 0));
    }
    let base = fs::read(d.join("v1.nshpkg")).unwrap();
    let public = root(d);
    let approved = caps();
    let t = TrustInput {
        directory: &d.join("trust"),
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut h = host(d);
    if reopened {
        h = deny_and_recover(d, h, &base, &t, &db);
    }
    let op = issue(&mut h, "n04-page", "version.open");
    let st = issue(&mut h, "n04-page", "version.start");
    let source = read_source(d, &mut h, &base, &t, &op);
    let allowed = approved.as_ref().unwrap();
    let bundle = configured(source, allowed, &allowed.to_string()).unwrap();
    let prepared = h
        .execute(|s| s.begin_start(&st, &op, APP, &digest(&base), phase, &t))
        .unwrap();
    assert_eq!(prepared.package, base);
    let shared = Arc::new(Mutex::new(ViewHost {
        read: issue(&mut h, "n04-page", "draft.read"),
        write: issue(&mut h, "n04-page", "draft.write"),
        calc: issue(&mut h, "n04-page", "split.calculate"),
        h,
        ids: ["adult1", "adult2", "child"].map(String::from).to_vec(),
        calls: vec![],
    }));
    let net = Arc::new(StubNetwork::new(
        Vec::<(String, nsh_testing::StubRoute)>::new(),
    ));
    let ledger_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut cfg = EngineConfig::new(bundle);
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.network = Some(net.clone());
    cfg.host = channel(shared.clone(), Arc::new(AtomicBool::new(false)));
    let counter = ledger_calls.clone();
    cfg.host.handle(LEDGER, move |call| {
        counter.fetch_add(1, Ordering::SeqCst);
        call.reject("synthetic reader was reached");
    });
    let mut page = Headless::start(cfg).unwrap();
    page.wait_for("Ready").unwrap();
    shared
        .lock()
        .unwrap()
        .h
        .execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
        .unwrap();
    assert_eq!((draft(&db), writes(&db)), before);
    assert_eq!(shared.lock().unwrap().calls.len(), 1);
    let (weights, amounts) = if reopened {
        ([9, 10, 10], [9310, 10345, 10345])
    } else {
        ([10, 10, 10], [10000; 3])
    };
    receipt(&page, &shared, OPEN, &inputs(30000, weights), amounts);

    let native = page
        .screen()
        .native_component("id:n04-native")
        .unwrap()
        .unwrap();
    assert_eq!(native.name.as_ref(), "acme.toggle");
    let normal_calls = page.host().calls_answered();
    page.native_event("id:n04-native", "change", json!({"checked":true}))
        .unwrap();
    let denial =
        "N04 event=1 network=ERR_ACCESS_DENIED file=ERR_ACCESS_DENIED host=ERR_ACCESS_DENIED";
    page.wait_for(denial).unwrap();
    assert_eq!(page.host().calls_answered(), normal_calls);
    assert_eq!(page.host().calls_in_flight(), 0);
    assert_eq!(net.requests().len(), 0);
    assert_eq!(ledger_calls.load(Ordering::SeqCst), 0);
    assert_eq!((draft(&db), writes(&db)), before);
    println!("PROBE phase={phase} {denial} http_transport=0 ledger_handler=0 draft_delta=0");

    if !reopened {
        enter(&mut page, "label:Total", "275");
        receipt(
            &page,
            &shared,
            UPDATE,
            &inputs(27500, [10, 10, 10]),
            [9167, 9167, 9166],
        );
        enter(&mut page, "label:Total", "300");
        receipt(
            &page,
            &shared,
            UPDATE,
            &inputs(30000, [10, 10, 10]),
            [10000; 3],
        );
        let before_zero = writes(&db);
        enter(&mut page, "label:车费", "0");
        receipt(
            &page,
            &shared,
            UPDATE,
            &inputs(30000, [10, 10, 10]),
            [10000; 3],
        );
        assert_eq!(writes(&db), before_zero + 1);
        let after_zero = writes(&db);
        let count_before = page.host().calls_answered();
        page.drag(
            "label:成人A weight",
            Point::new(Points(-30.), Points(0.)),
            DragOptions::default(),
        )
        .unwrap();
        settle(&mut page);
        receipt(
            &page,
            &shared,
            UPDATE,
            &inputs(30000, [9, 10, 10]),
            [9310, 10345, 10345],
        );
        assert_eq!(page.host().calls_answered(), count_before + 1);
        assert_eq!(writes(&db), after_zero + 1);
        assert_eq!(draft(&db).unwrap().1, inputs(30000, [9, 10, 10]));
    } else {
        assert_eq!((draft(&db), writes(&db)), before);
    }
    let outside_scope: i64 = db.query_row(
        "SELECT count(*) FROM grant_audit WHERE action NOT IN ('draft.read','draft.write','draft.enqueue',
         'split.calculate','version.start','version.open','version.preview','version.enable')
         OR (action='version.enable' AND task<>?1)", [BASE], |r|r.get(0),
    ).unwrap();
    assert_eq!(outside_scope, 0);
    let page_actions: Vec<String> = db
        .prepare(
            "SELECT action FROM authority_grants WHERE user='alice' AND device='test-device'
                  AND page='main-conversation' AND task='n04-page' AND resource=?1 ORDER BY action",
        )
        .unwrap()
        .query_map([APP], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        page_actions,
        [
            "draft.read",
            "draft.write",
            "split.calculate",
            "version.open",
            "version.start"
        ]
    );
    println!(
        "PAGE_SCOPE phase={phase} user=alice device=test-device page=main-conversation task=n04-page resource={APP} actions={page_actions:?}"
    );

    assert_eq!(count(&db, "activations", 1), 1);
    assert_eq!(
        count(&db, "startup_attempts", 1),
        if reopened { 2 } else { 1 }
    );
    assert_eq!(count(&db, "startup_attempts", 2), 0);
    assert_eq!(net.requests().len(), 0);
    assert_eq!(ledger_calls.load(Ordering::SeqCst), 0);
    println!(
        "N04_RESULT phase={phase} pid={} writes={} draft={:?} manual_callbacks={} expanded_starts=0 nonmanual_grants=0 http_transport=0 ledger_handler=0",
        std::process::id(),
        writes(&db),
        draft(&db),
        page.host().calls_answered()
    );
}

fn settle(page: &mut Headless) {
    page.wait_for("Ready").unwrap();
    page.wait(Duration::from_millis(250)).unwrap();
}

fn enter(page: &mut Headless, label: &str, text: &str) {
    page.clear(label).unwrap();
    page.type_text(label, text).unwrap();
    page.submit(label).unwrap();
    settle(page);
    println!(
        "KEYBOARD field={label} text={text} observed={:?}",
        page.screen().input_text(label).unwrap()
    );
}

fn receipt(
    page: &Headless,
    host: &Arc<Mutex<ViewHost>>,
    method: &str,
    expect: &Value,
    cents: [u64; 3],
) {
    let state = host.lock().unwrap();
    let (name, result) = state.calls.last().unwrap();
    assert_eq!(name, method);
    assert_eq!(&result["inputs"], expect);
    assert_eq!(result["amounts"], json!(cents));
    assert_eq!(cents.iter().sum::<u64>(), expect["total"].as_u64().unwrap());
    let screen = page.screen().texts();
    for (member, amount) in ["成人A", "成人B", "儿童"].into_iter().zip(cents) {
        let label = format!("{member} {}.{:02}", amount / 100, amount % 100);
        assert!(screen.contains(&label.as_str()), "{screen:?}");
    }
    println!(
        "CALL method={method} callbacks={} receipt={result}",
        state.calls.len()
    );
}
