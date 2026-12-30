use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn now_ns() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn writes(db: &Connection) -> i64 {
    ledger(db, "SELECT count(*) FROM write_audit")
}

fn check_candidate(db: &Connection, starts: i64) {
    assert_eq!(
        ledger(db, "SELECT count(*) FROM candidates WHERE build=2"),
        1
    );
    assert_eq!(
        ledger(db, "SELECT count(*) FROM activations WHERE build=2"),
        0
    );
    assert_eq!(
        ledger(db, "SELECT count(*) FROM startup_attempts WHERE build=2"),
        0
    );
    assert_eq!(ledger(db, "SELECT count(*) FROM activations"), 1);
    assert_eq!(
        ledger(
            db,
            "SELECT count(*) FROM startup_attempts WHERE outcome='healthy'"
        ),
        starts
    );
    assert_eq!(ledger(db, "SELECT count(*) FROM startup_attempts"), starts);
    assert_eq!(ledger(db, "SELECT build FROM current_versions"), 1);
}

fn drag(page: &mut Headless, who: &str, offset: f32) {
    page.drag(
        who,
        Point::new(Points(offset), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
}

fn settle(page: &mut Headless) {
    page.wait(Duration::from_millis(250)).unwrap();
    page.wait_for("Ready").unwrap();
}

pub(super) fn observe(
    d: &Path,
    case: &str,
    db: &Connection,
    t: &TrustInput,
    signer: &SecretKey,
    old: &[u8],
    next: &[u8],
    page: &mut Headless,
    shared: &Arc<Mutex<ViewHost>>,
) {
    page.clear("label:Total").unwrap();
    page.type_text("label:Total", "320").unwrap();
    page.submit("label:Total").unwrap();
    settle(page);
    let typed = draft(db).1;
    assert_eq!(typed["total"], 32000);
    receipt(page, shared, "pawko.split.update", &typed);
    let before_drag = writes(db);
    drag(page, "label:成人A weight", 30.);
    settle(page);
    let before = draft(db);
    assert_ne!(before.1, typed);
    assert_eq!(writes(db), before_drag + 1);
    receipt(page, shared, "pawko.split.update", &before.1);

    {
        let mut view = shared.lock().unwrap();
        let h = &mut view.h;
        let enqueue = issue(h, REVIEW, "draft.enqueue");
        let source = h.execute(|s| s.enqueue(&enqueue, APP, REVIEW)).unwrap();
        draft_preview::dispatch(d, REVIEW, &source, REVIEW, 2);
        let preview = draft_preview::select(d, h, REVIEW, REVIEW, 2).unwrap();
        preview.deliver(h, REVIEW, next, t).unwrap();
    }
    check_candidate(db, 1);
    let original_grants = grants(db);
    assert!(!original_grants.iter().any(|(_, a)| a == "version.enable"));
    let count = writes(db);
    let callbacks = shared.lock().unwrap().calls.len();
    let held = Arc::new(Mutex::new(None));
    let queue = held.clone();
    page.host().handle("pawko.split.update", move |call| {
        assert!(queue.lock().unwrap().replace(call).is_none());
    });
    drag(page, "label:成人B weight", -30.);
    let call = held
        .lock()
        .unwrap()
        .take()
        .expect("real NSH update in flight");
    assert!(!call.sender().is_closed());
    assert_ne!(call.data(), &before.1);
    assert_eq!(page.host().calls_in_flight(), 1);
    assert_eq!(writes(db), count);
    assert_eq!(shared.lock().unwrap().calls.len(), callbacks);
    println!(
        "HOT_PENDING case={case} wall_ns={} callbacks={callbacks} writes={count} in_flight=1 payload={}",
        now_ns(),
        call.data()
    );

    // No live receiver exists. Exercise only N06's existing signed-store writer.
    let revoke_current = case == "hot-current";
    let mut store = verify_store(t);
    let revoked = store
        .verify(if revoke_current { old } else { next }, "")
        .unwrap()
        .sha256;
    let list = revoke(signer, 2, &[], &[revoked.clone()]);
    let received = now_ns();
    assert_eq!(store.update_revocations(list).unwrap(), 2);
    let accepted = now_ns();
    let reopened = verify_store(t);
    assert_eq!(reopened.accepted_build(APP), Some(1));
    let verify_old = reopened.verify(old, "").map(|v| v.app.build);
    let verify_next = reopened.verify(next, "").map(|v| v.app.build);
    let (affected, unaffected) = if revoke_current {
        (&verify_old, &verify_next)
    } else {
        (&verify_next, &verify_old)
    };
    assert!(matches!(affected, Err(Error::Revoked(_))));
    assert_eq!(
        affected.as_ref().unwrap_err().to_string(),
        format!("revoked: package {revoked}")
    );
    assert_eq!(
        *unaffected.as_ref().unwrap(),
        if revoke_current { 2 } else { 1 }
    );
    assert_eq!(grants(db), original_grants);
    assert_eq!(writes(db), count);
    assert_eq!(page.host().calls_in_flight(), 1);
    println!(
        "HOT_STORE case={case} submit_ns={received} accepted_ns={accepted} seq=2 package_id={revoked} old={verify_old:?} candidate={verify_next:?} live_host_notification=absent pending=1 writes={count} screen={:?}",
        page.screen().texts()
    );

    let original = shared.clone();
    page.host().handle("pawko.split.update", move |call| {
        answer(original.clone(), call)
    });
    let dispatch_ns = now_ns();
    assert!(accepted <= dispatch_ns);
    answer(shared.clone(), call);
    settle(page);
    assert_eq!(page.host().calls_in_flight(), 0);
    assert_eq!(shared.lock().unwrap().calls.len(), callbacks + 1);
    assert_eq!(writes(db), count + 1);
    let delayed = draft(db).1;
    assert_ne!(delayed, before.1);
    receipt(page, shared, "pawko.split.update", &delayed);
    println!(
        "HOT_DEFERRED case={case} dispatch_ns={dispatch_ns} writes_delta=1 in_flight=0 screen={:?}",
        page.screen().texts()
    );

    drag(page, "label:儿童 weight", 30.);
    settle(page);
    let final_draft = draft(db);
    assert_eq!(final_draft.0, before.0);
    assert_ne!(final_draft.1, delayed);
    assert_eq!(shared.lock().unwrap().calls.len(), callbacks + 2);
    assert_eq!(writes(db), count + 2);
    receipt(page, shared, "pawko.split.update", &final_draft.1);
    check_candidate(db, 1);
    assert_eq!(grants(db), original_grants);
    println!(
        "HOT_NEW case={case} wall_ns={} writes_delta=1 total_writes={} running_package_revoked={revoke_current} accepted_callback=true screen={:?}",
        now_ns(),
        writes(db),
        page.screen().texts()
    );
    fs::write(
        d.join("hot-expected.json"),
        json!({"draft": final_draft.1, "writes": writes(db)}).to_string(),
    )
    .unwrap();
}

pub(super) fn reopen(d: &Path, case: &str) {
    let db = Connection::open_with_flags(d.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap();
    let expected = jsonfile(&d.join("hot-expected.json"));
    let count = expected["writes"].as_i64().unwrap();
    assert_eq!(draft(&db), (TITLE.to_owned(), expected["draft"].clone()));
    let public = root(d);
    let approved = caps();
    let t = TrustInput {
        directory: &d.join("trust"),
        root: &public,
        approved: &approved,
        runtime: RUNTIME,
    };
    let old = fs::read(d.join("v1.nshpkg")).unwrap();
    let mut h = host(d);
    check_candidate(&db, 1);
    if case == "hot-current" {
        let open = issue(&mut h, "view", "version.open");
        let old_hash = digest(&old);
        let error = h
            .execute(|s| s.reopen_version(&open, APP, &old_hash, &t))
            .unwrap_err();
        assert!(error.starts_with("revoked: package "), "{error}");
        h.recover().unwrap();
        assert!(grants(&db).is_empty());
        let open = issue(&mut h, "view", "version.open");
        let start = issue(&mut h, "view", "version.start");
        let failure = h.execute(|s| s.begin_start(&start, &open, APP, &old_hash, "hot-reopen", &t));
        assert_eq!(failure.err().unwrap(), error);
        check_candidate(&db, 1);
        retention::show(&["旧版已吊销，本机分账页保持停用", "原草稿和本地标题已保留"]);
        println!("HOT_REOPEN case={case} error={error:?} new_starts=0 callbacks=0 writes_delta=0");
    } else {
        let (page, shared) =
            retention::open_page(d, h, (1, &old), &t, "hot-reopen", &expected["draft"]);
        receipt(&page, &shared, "pawko.split.open", &expected["draft"]);
        check_candidate(&db, 2);
        println!("HOT_REOPEN case={case} new_starts=1 callbacks=1 writes_delta=0");
        cycles::stop(page);
    }
    assert_eq!(writes(&db), count);
    assert_eq!(draft(&db), (TITLE.to_owned(), expected["draft"].clone()));
}
