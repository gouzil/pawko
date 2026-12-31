//! Reuse the approved build after the three-process startup failure replay.
use super::*;

const OTHER: &str = "com.example.other-page";
const OPEN: &str = "pawko.split.open";
const UPDATE: &str = "pawko.split.update";

pub(super) fn stop(page: Headless) {
    let channel = page.host().clone();
    assert!(format!("{channel:?}").contains(r#"handlers: ["pawko.split.open", "pawko.split.update"]"#));
    println!("BOUND before={channel:?}");
    for pass in 1..=2 {
        channel.remove_handler(OPEN);
        channel.remove_handler(UPDATE);
        let state = format!("{channel:?}");
        assert!(state.contains("handlers: []") && state.contains("attached: true"));
        println!(
            "REMOVE pass={pass} in_flight={} {state}",
            channel.calls_in_flight()
        );
    }
    drop(page);
    assert!(format!("{channel:?}").contains("handlers: []"));
}

fn drag(page: &mut Headless, distance: f32) {
    page.drag(
        "label:成人A weight",
        Point::new(Points(distance), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
}

pub(super) fn repeat(
    d: &Path,
    trust: &TrustInput,
    package: &[u8],
    source: &str,
    shared: Arc<Mutex<ViewHost>>,
    other_page: &mut Headless,
    other_tickets: Arc<Mutex<[Ticket; 3]>>,
) {
    let db =
        Connection::open_with_flags(d.join("state.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let writes = || {
        db.query_row("SELECT count(*) FROM write_audit", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    let inputs = |app: &str| {
        db.query_row(
            "SELECT inputs FROM drafts WHERE user='alice' AND app=?1",
            [app],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    let grants = |app: &str| {
        db.query_row(
            "SELECT count(*) FROM authority_grants WHERE resource=?1",
            [app],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    let mut late: Option<(HostCall, HostChannel)> = None;
    let refresh_other = |h: &mut ExclusiveHost, regrant: bool| {
        ["draft.read", "draft.write", "split.calculate"].map(|action| {
            let mut sc = scope("other-view", action);
            sc.resource = OTHER.into();
            h.execute(|s| {
                if regrant {
                    s.grant(sc.clone())?;
                }
                s.authorize(sc)
            })
            .unwrap()
        })
    };
    for round in 1..=3 {
        let previous = inputs(APP);
        let before = writes();
        let (start, prepared, old) = {
            let mut state = shared.lock().unwrap();
            let h = &mut state.h;
            let start = issue(h, "cross-page", "version.start");
            let open = issue(h, "cross-page", "version.open");
            let prepared = h
                .execute(|s| {
                    s.begin_start(
                        &start,
                        &open,
                        APP,
                        &digest(package),
                        &format!("cycle-{round}"),
                        trust,
                    )
                })
                .unwrap();
            assert_eq!(prepared.package, package);
            let ViewHost {
                h,
                read,
                write,
                calc,
                calls,
                ..
            } = &mut *state;
            let old = [
                std::mem::replace(read, issue(h, "cross-page", "draft.read")),
                std::mem::replace(write, issue(h, "cross-page", "draft.write")),
                std::mem::replace(calc, issue(h, "cross-page", "split.calculate")),
            ];
            calls.clear();
            (start, prepared, old)
        };
        let channel = HostChannel::new();
        let held = Arc::new(Mutex::new(None));
        let hold_next = Arc::new(AtomicBool::new(false));
        for name in [OPEN, UPDATE] {
            let state = shared.clone();
            let pending = held.clone();
            let hold = hold_next.clone();
            channel.handle(name, move |call| {
                if call.name() == UPDATE && hold.swap(false, Ordering::SeqCst) {
                    assert!(pending.lock().unwrap().replace(call).is_none());
                } else {
                    answer(state.clone(), call);
                }
            });
        }
        let mut cfg = EngineConfig::new(
            Bundle::source(source.to_owned())
                .with_capabilities_json(Some(&trust.approved.as_ref().unwrap().to_string()))
                .unwrap(),
        );
        cfg.ui_sets = vec![nsh_base::registry()];
        cfg.host = channel.clone();
        let mut page = Headless::start(cfg).unwrap();
        page.wait_for("Ready").unwrap();
        {
            let mut state = shared.lock().unwrap();
            assert_eq!(state.calls.len(), 1);
            assert_eq!(state.calls[0].0, OPEN);
            assert_eq!(
                state.calls[0].1["inputs"],
                serde_json::from_str::<Value>(&previous).unwrap()
            );
            state
                .h
                .execute(|s| s.finish_start(&start, &prepared.lease, StartupOutcome::Healthy, trust))
                .unwrap();
        }
        assert_eq!(writes(), before);
        drag(&mut page, if round == 2 { -30. } else { 30. });
        page.wait_for("Ready").unwrap();
        page.wait(std::time::Duration::from_millis(250)).unwrap();
        let updated = inputs(APP);
        assert_ne!(updated, previous);
        assert_eq!(writes(), before + 1);
        assert_eq!(channel.calls_answered(), 2);
        assert_eq!(channel.calls_in_flight(), 0);
        {
            let state = shared.lock().unwrap();
            assert_eq!(state.calls.len(), 2);
            assert_eq!(state.calls[1].0, UPDATE);
            assert_eq!(
                state.calls[1].1["inputs"],
                serde_json::from_str::<Value>(&updated).unwrap()
            );
        }
        println!("CYCLE {round} open=1 update=1 audited_delta=1 saved_input=true {channel:?}");

        if let Some((call, retired)) = late.take() {
            assert!(call.sender().is_closed());
            assert_eq!(call.name(), UPDATE);
            assert_eq!(retired.calls_in_flight(), 1);
            assert_ne!(call.data(), &serde_json::from_str::<Value>(&updated).unwrap());
            reject_late(&shared, call, old);
            assert_eq!(retired.calls_in_flight(), 0);
            assert_eq!(retired.calls_answered(), 3);
            assert!(format!("{retired:?}").contains("handlers: []"));
            assert_eq!(channel.calls_answered(), 2);
            assert_eq!(writes(), before + 1);
            assert_eq!(inputs(APP), updated);
            let mut state = shared.lock().unwrap();
            let h = &mut state.h;
            let mut other = other_tickets.lock().unwrap();
            assert_eq!(
                h.execute(|s| s.open_draft(&other[0], OTHER)).unwrap_err(),
                "host recovery required"
            );
            assert!(grants(OTHER) > 0);
            h.recover().unwrap();
            assert_eq!((grants(APP), grants(OTHER)), (0, 0));
            assert!(
                h.execute(|s| Ok(s.authorize(scope("cross-page", "draft.write"))))
                    .unwrap()
                    .is_err()
            );
            *other = refresh_other(h, true);
            assert_eq!(grants(OTHER), 3);
            println!(
                "GLOBAL {round} late_rejected=true old_writes=0 retired_in_flight=0 other_blocked=true recovered_grants=0 explicit_other_grant=3"
            );
        }
        if round == 3 {
            stop(page);
            break;
        }
        // After a global recovery the active view needs new tickets before another call.
        if round == 2 {
            let mut state = shared.lock().unwrap();
            state.read = issue(&mut state.h, "cross-page", "draft.read");
            state.write = issue(&mut state.h, "cross-page", "draft.write");
            state.calc = issue(&mut state.h, "cross-page", "split.calculate");
        }
        hold_next.store(true, Ordering::SeqCst);
        // A different member makes a stale overwrite visible even with slider rounding.
        page.drag(
            "label:成人B weight",
            Point::new(Points(-30.), Points(0.)),
            DragOptions::default(),
        )
        .unwrap();
        assert_eq!(channel.calls_in_flight(), 1);
        let call = held.lock().unwrap().take().unwrap();
        assert_ne!(call.data(), &serde_json::from_str::<Value>(&updated).unwrap());
        let sender = call.sender();
        assert!(!sender.is_closed());
        let other_before = grants(OTHER);
        {
            let mut state = shared.lock().unwrap();
            let h = &mut state.h;
            let write = scope("cross-page", "draft.write");
            h.execute(|s| s.revoke(&write)).unwrap();
            assert!(h.execute(|s| Ok(s.authorize(write.clone()))).unwrap().is_err());
            assert!(other_before > 0);
            assert_eq!(grants(OTHER), other_before);
            let mut other = other_tickets.lock().unwrap();
            assert!(
                h.execute(|s| Ok(s.open_draft(&other[0], OTHER)))
                    .unwrap()
                    .is_err()
            );
            *other = refresh_other(h, false);
        }
        stop(page);
        assert!(sender.is_closed() && !sender.send("probe", json!(null)).unwrap());
        assert_eq!(channel.calls_in_flight(), 1);
        assert_eq!(writes(), before + 1);
        let prior = inputs(OTHER);
        drag(other_page, if round == 1 { -30. } else { 30. });
        other_page.wait_for("Ready").unwrap();
        assert_ne!(inputs(OTHER), prior);
        println!(
            "STOP {round} old_sender_closed=true pending=1 writes=0 other_grants={other_before} stale_other_denied=true refreshed_other_drag=true"
        );
        late = Some((call, channel));
    }
    let prior = inputs(OTHER);
    drag(other_page, -30.);
    other_page.wait_for("Ready").unwrap();
    assert_ne!(inputs(OTHER), prior);
    assert_eq!(writes(), 4);
    assert!(late.is_none());
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM activations WHERE app=?1 AND request='cross-process-build-3'",
            [APP],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    println!(
        "CYCLES_OK repeated_stops=2 fresh_pages=3 other_after_explicit_grant=true total_build3_writes=4 build3_activations=1"
    );
}

fn reject_late(shared: &Arc<Mutex<ViewHost>>, call: HostCall, old: [Ticket; 3]) {
    let mut state = shared.lock().unwrap();
    let ViewHost { h, ids, .. } = &mut *state;
    let error = page::dispatch_json(
        h,
        call.name(),
        call.is_post(),
        &old[0],
        &old[1],
        &old[2],
        APP,
        "synthetic",
        "approved test",
        ids,
        &serde_json::to_vec(call.data()).unwrap(),
    )
    .unwrap_err();
    assert_eq!(error, "stale or denied");
    call.reject(error);
}
