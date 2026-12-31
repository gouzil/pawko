use super::*;

#[path = "view_revocation.rs"]
mod view_revocation;

const BEFORE: (u64, Option<u64>, [u64; 3], [u64; 3]) =
    (30000, Some(0), [10, 10, 6], [11539, 11538, 6923]);
const AFTER: (u64, Option<u64>, [u64; 3], [u64; 3]) =
    (30000, Some(0), [9, 9, 6], [11250, 11250, 7500]);
const STOPPED: &str = "分账页已停用";

fn stored(db: &Connection) -> (String, String, i64) {
    db.query_row(
        "SELECT title, inputs, (SELECT count(*) FROM draft_audit) FROM drafts",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .unwrap()
}

fn status() -> Result<Headless, String> {
    let bundle = Bundle::source(r#"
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
    "#.to_owned());
    let mut screen =
        Headless::start(EngineConfig::new(bundle)).map_err(|error| error.to_string())?;
    screen.wait_for(STOPPED)?;
    Ok(screen)
}

fn drag(app: &mut Headless, label: &str) {
    app.drag(
        label,
        Point::new(Points(-30.), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
}

pub(super) fn observe(
    mode: &str,
    ctx: &ChildCtx,
    trust: &TrustInput<'_>,
    db: &Connection,
    app: &mut Headless,
    calls: &Calls,
    state: &Arc<Mutex<(ExclusiveHost, Ticket, Ticket, Ticket)>>,
    identity: &str,
) {
    let (title, inputs, count) = stored(db);
    if mode == "v2-reopen" {
        assert_eq!(count, 12);
        view_receipt(
            app,
            calls,
            db,
            "revision_old_revoked_reopen",
            "pawko.split.open",
            AFTER,
        );
        assert_eq!(calls.lock().unwrap().len(), 1);
        println!("REVISION_REOPEN_OK build=2 writes_delta=0 title={title:?} draft={inputs}");
        return;
    }
    assert_eq!(count, 10);
    view_receipt(
        app,
        calls,
        db,
        "revision_before_revocation",
        "pawko.split.open",
        BEFORE,
    );
    let target = env::var("PAWKO_REVOCATION_TARGET").unwrap();
    let channel = app.host().clone();
    let mut held_call = None;
    if target == "current" {
        let held = Arc::new(Mutex::new(None));
        let queue = held.clone();
        channel.handle("pawko.split.update", move |call| {
            assert!(queue.lock().unwrap().replace(call).is_none());
        });
        drag(app, ADULT);
        let call = held.lock().unwrap().take().expect("real v2 update pending");
        assert!(!call.sender().is_closed());
        assert_eq!(channel.calls_in_flight(), 1);
        assert_eq!(calls.lock().unwrap().len(), 1);
        assert_eq!(writes(db), count);
        assert_ne!(
            call.data(),
            &serde_json::from_str::<Value>(&inputs).unwrap()
        );
        println!(
            "REVISION_PENDING build=2 in_flight=1 writes={count} payload={}",
            call.data()
        );
        held_call = Some(call);
    }

    let list = nsh_package::Revocations::from_json(
        &fs::read_to_string(ctx.job.join("public/v2-revocations.json")).unwrap(),
    )
    .unwrap();
    let (_, keys, revoked) = list.contents().unwrap();
    assert!(keys.is_empty());
    assert_eq!(revoked.len(), 1);
    let accepted = state
        .lock()
        .unwrap()
        .0
        .apply_package_revocations(trust, list)
        .unwrap();
    assert_eq!(accepted.sequence, 2);
    assert_eq!(accepted.stops(identity), target == "current");
    view_revocation::stop_revoked_split_view(&accepted, identity, &channel, || {
        *app = status()?;
        Ok(())
    })
    .unwrap();
    let mut store = open_store(trust.directory, StoreAccess::Existing).unwrap();
    store.add_root(trust.root.clone());
    assert_eq!(store.accepted_build(APP), Some(2));
    let old = store.verify(&ctx.arts.v1, "").map(|v| v.app.build);
    let current = store.verify(&ctx.arts.v2, "").map(|v| v.app.build);
    if target == "old" {
        assert!(matches!(old, Err(nsh_package::Error::Revoked(_))));
        assert_eq!(current.as_ref().unwrap(), &2);
    } else {
        assert!(matches!(old, Err(nsh_package::Error::Rollback { .. })));
        assert!(matches!(current, Err(nsh_package::Error::Revoked(_))));
    }
    println!(
        "REVISION_HOT_APPLIED target={target} sequence=2 revoked={revoked:?} old={old:?} current={current:?} floor=2 screen={:?}",
        app.screen().texts()
    );

    if let Some(call) = held_call {
        app.wait_for(STOPPED).unwrap();
        assert!(call.sender().is_closed());
        assert!(format!("{channel:?}").contains("handlers: []"));
        assert!(
            app.drag(
                ADULT,
                Point::new(Points(-30.), Points(0.)),
                DragOptions::default()
            )
            .is_err()
        );
        let payload = serde_json::to_vec(call.data()).unwrap();
        let mut view = state.lock().unwrap();
        let (h, read, write, calc) = &mut *view;
        let ids = ["adult1", "adult2", "child"].map(String::from);
        let mut dispatch = || {
            page::dispatch_json(
                h,
                "pawko.split.update",
                false,
                read,
                write,
                calc,
                APP,
                "N02",
                "approved synthetic",
                &ids,
                &payload,
            )
        };
        let error = dispatch().unwrap_err();
        assert_eq!(error, "page package revoked");
        call.reject(error);
        assert_eq!(dispatch().unwrap_err(), "page package revoked");
        assert_eq!(channel.calls_in_flight(), 0);
        assert_eq!(calls.lock().unwrap().len(), 1);
        assert_eq!(stored(db), (title, inputs.clone(), count));
        println!(
            "REVISION_STOPPED build=2 pending_denied=1 new_drag_blocked=1 late_denied=1 writes_delta=0 draft={inputs}"
        );
    } else {
        for (label, expected, step) in [
            (ADULT, (30000, Some(0), [9, 10, 6], [10800, 12000, 7200]), 1),
            ("label:成人B weight", AFTER, 2),
        ] {
            drag(app, label);
            settle(app);
            view_receipt(
                app,
                calls,
                db,
                "revision_old_revoked_drag",
                "pawko.split.update",
                expected,
            );
            assert_eq!(writes(db), count + step);
            assert_eq!(calls.lock().unwrap().len(), 1 + step as usize);
        }
        let after = stored(db);
        assert_eq!(after.0, title);
        println!(
            "REVISION_CONTINUED build=2 drags=2 writes_delta=2 draft={}",
            after.1
        );
    }
}

pub(super) fn denied(
    ctx: &ChildCtx,
    host: &mut ExclusiveHost,
    trust: &TrustInput<'_>,
    db: &Connection,
    initial: Option<String>,
    count: i64,
) {
    let before = stored(db);
    for (build, digest, expected) in [
        (2, &ctx.arts.hash2, "revoked: package "),
        (1, &ctx.arts.hash1, "current attestation mismatch"),
    ] {
        let open = issue(host, "version.open", PAGE, REQ);
        let error = host
            .reopen_experimental(&open, APP, digest, trust, &ctx.head)
            .unwrap_err();
        assert!(error.starts_with(expected), "{error}");
        host.recover().unwrap();
        let open = issue(host, "version.open", PAGE, REQ);
        let start = issue(host, "version.start", PAGE, REQ);
        let error = host
            .begin_start_experimental(&start, &open, APP, digest, "v2-denied", trust, &ctx.head)
            .err()
            .unwrap();
        assert!(error.starts_with(expected), "{error}");
        host.recover().unwrap();
        println!("REVISION_START_DENIED requested_build={build} error={error:?}");
    }
    assert_eq!((draft(db), writes(db)), (initial, count));
    assert_eq!(stored(db), before);
    let mut screen = status().unwrap();
    screen.wait_for(STOPPED).unwrap();
    println!(
        "REVISION_REOPEN_DENIED current_build=2 writes_delta=0 new_starts=0 draft={} screen={:?}",
        before.1,
        screen.screen().texts()
    );
}
