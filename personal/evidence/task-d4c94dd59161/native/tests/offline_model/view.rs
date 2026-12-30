//! Synthetic integration: official Headless, real HostChannel and ExclusiveHost.
use super::*;
use nsh_core::{Point, Points};
use nsh_engine::{Bundle, EngineConfig, HostCall, HostChannel};
use nsh_testing::{DragOptions, Headless};
use pawko_personal_shared::{page, recovery::StartupOutcome};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;

#[path = "cycles.rs"]
mod cycles;
#[path = "retention.rs"]
pub(super) mod retention;

struct ViewHost {
    h: ExclusiveHost,
    read: Ticket,
    write: Ticket,
    calc: Ticket,
    ids: Vec<String>,
    calls: Vec<(String, Value)>,
}
fn answer(shared: Arc<Mutex<ViewHost>>, call: HostCall) {
    let mut s = shared.lock().unwrap();
    let bytes = serde_json::to_vec(call.data()).unwrap();
    let ViewHost {
        h,
        read,
        write,
        calc,
        ids,
        ..
    } = &mut *s;
    let result = page::dispatch_json(
        h,
        call.name(),
        call.is_post(),
        read,
        write,
        calc,
        APP,
        "synthetic",
        "approved test",
        ids,
        &bytes,
    );
    match result {
        Ok(data) => {
            let result: Value = serde_json::from_slice(&data).unwrap();
            s.calls.push((call.name().into(), result.clone()));
            call.resolve(result)
        }
        Err(e) => {
            s.calls
                .push((call.name().into(), json!({"rejected":true,"error":e})));
            call.reject(e)
        }
    }
}
fn channel(shared: Arc<Mutex<ViewHost>>, revoke: Arc<AtomicBool>) -> HostChannel {
    let channel = HostChannel::new();
    for name in ["pawko.split.open", "pawko.split.update"] {
        let shared = shared.clone();
        let revoke = revoke.clone();
        channel.handle(name, move |call| {
            if call.name() == "pawko.split.update" && revoke.swap(false, Ordering::SeqCst) {
                let shared = shared.clone();
                thread::spawn(move || {
                    let other = shared.clone();
                    thread::spawn(move || {
                        let mut h = other.lock().unwrap();
                        h.h.execute(|s| s.revoke(&scope("view", "draft.write")))
                            .unwrap();
                    })
                    .join()
                    .unwrap();
                    answer(shared, call);
                });
            } else {
                answer(shared.clone(), call)
            }
        });
    }
    channel
}

pub(super) fn run(d: &Path, installation: &Path, number: u64, mode: &str) {
    let pkg = fs::read(d.join(format!("v{number}.nshpkg"))).unwrap();
    let public = root(d);
    let approved = caps();
    let trust_dir = installation.join("trust");
    let t = TrustInput {
        directory: &trust_dir,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut h = host(installation);
    let st = issue(&mut h, "view", "version.start");
    let op = issue(&mut h, "view", "version.open");
    let prepared = h
        .execute(|s| {
            s.begin_start(
                &st,
                &op,
                APP,
                &digest(&pkg),
                &format!("{mode}-{number}"),
                &t,
            )
        })
        .unwrap();
    assert_eq!(prepared.package, pkg);
    let read = issue(&mut h, "view", "draft.read");
    let write = issue(&mut h, "view", "draft.write");
    let calc = issue(&mut h, "view", "split.calculate");
    let mut trust = open_store(&trust_dir, StoreAccess::Existing).unwrap();
    trust.add_root(public);
    let verified = pawko_personal_trust::verify(
        &trust,
        &prepared.package,
        "",
        APP,
        &HostProfile::new("0.11.1"),
        &approved,
    )
    .unwrap();
    let built = fs::read(d.join(format!("output-{number}/build/bundle.js"))).unwrap();
    assert_eq!(verified.source.as_bytes(), built);
    let model = jsonfile(&d.join(format!(
        "model-{}.json",
        if number == 1 { "create" } else { "revision" }
    )));
    let members = model["plan"]["members"].as_array().unwrap();
    let ids: Vec<String> = members
        .iter()
        .map(|m| m["id"].as_str().unwrap().into())
        .collect();
    let names: Vec<String> = members
        .iter()
        .map(|m| m["name"].as_str().unwrap().into())
        .collect();
    let captext = serde_json::to_string(approved.as_ref().unwrap()).unwrap();
    let bundle = Bundle::source(verified.source)
        .with_capabilities_json(Some(&captext))
        .unwrap();
    let shared = Arc::new(Mutex::new(ViewHost {
        h,
        read,
        write,
        calc,
        ids,
        calls: vec![],
    }));
    let revoke = Arc::new(AtomicBool::new(false));
    let mut cfg = EngineConfig::new(bundle);
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.limits = nsh_core::js::Limits {
        memory_bytes: 64 << 20,
        max_nodes: 10_000,
        max_op_values: 100_000,
        max_canvas_ops: 10_000,
        ..Default::default()
    };
    cfg.host = channel(shared.clone(), revoke.clone());
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("Ready").unwrap();
    if mode == "unconfirmed" {
        println!("LIVE_UNCONFIRMED_READY");
        std::process::exit(73);
    }
    {
        let mut state = shared.lock().unwrap();
        state
            .h
            .execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
            .unwrap();
    }
    if mode == "create" {
        let target = input(d);
        for i in 0..3 {
            let initial = members[i]["weight"].as_i64().unwrap();
            let desired = target["weights"][i].as_i64().unwrap();
            let x = ((desired - initial) * 30) as f32;
            let label = format!("label:{} graph", names[i]);
            let before = app.screen().layout(&label).unwrap().unwrap().bounds;
            app.drag(
                &format!("label:{} weight", names[i]),
                Point::new(Points(x), Points(0.)),
                DragOptions::default(),
            )
            .unwrap();
            app.wait_for("Ready").unwrap();
            let after = app.screen().layout(&label).unwrap().unwrap().bounds;
            assert_ne!(format!("{before:?}"), format!("{after:?}"));
            let state = shared.lock().unwrap();
            let last = &state.calls.last().unwrap().1;
            let amounts = last["amounts"].as_array().unwrap();
            assert_eq!(
                amounts.iter().map(|v| v.as_u64().unwrap()).sum::<u64>(),
                30000
            );
            let texts = app.screen().texts();
            for (name, cents) in names
                .iter()
                .zip(amounts.iter().map(|v| v.as_u64().unwrap()))
            {
                let text = format!("{} {}.{:02}", name, cents / 100, cents % 100);
                assert!(
                    texts.contains(&text.as_str()),
                    "missing rendered {text}: {texts:?}"
                );
            }
            println!(
                "LIVE_DRAG {} weights={:?} amounts={:?} graph={before:?}->{after:?} rendered={texts:?}",
                i, last["inputs"]["weights"], last["amounts"]
            );
        }
        let state = shared.lock().unwrap();
        assert_eq!(state.calls.last().unwrap().1["inputs"], input(d));
        println!("LIVE_CREATE_CALLBACKS {}", state.calls.len());
    } else if mode == "revision" || mode == "reopen" {
        {
            let state = shared.lock().unwrap();
            assert_eq!(state.calls[0].1["inputs"], input(d));
            println!("LIVE_{mode} {:?}", state.calls[0].1);
        }
        if mode == "revision" {
            revoke.store(true, Ordering::SeqCst);
            app.drag(
                &format!("label:{} weight", names[0]),
                Point::new(Points(80.), Points(0.)),
                DragOptions::default(),
            )
            .unwrap();
            app.wait_for("Update denied").unwrap();
            let state = shared.lock().unwrap();
            assert_eq!(state.calls.last().unwrap().1["rejected"], true);
            println!("LIVE_REVOKED_INFLIGHT");
        }
    } else if mode == "fresh" {
        let state = shared.lock().unwrap();
        let expected: Vec<u64> = members
            .iter()
            .map(|m| m["weight"].as_u64().unwrap())
            .collect();
        assert_eq!(state.calls[0].1["inputs"]["weights"], json!(expected));
        let amounts: Vec<u64> = members
            .iter()
            .map(|m| {
                let label = format!(
                    "{} {}",
                    m["id"].as_str().unwrap(),
                    m["name"].as_str().unwrap()
                )
                .to_lowercase();
                if ["child", "儿童", "孩子", "小孩"]
                    .iter()
                    .any(|x| label.contains(x))
                {
                    6000
                } else {
                    12000
                }
            })
            .collect();
        assert_eq!(state.calls[0].1["amounts"], json!(amounts));
        println!("LIVE_FRESH {:?}", state.calls[0].1);
    } else {
        panic!("unknown mode")
    }
}

// A real old HostCall is held in the host across the version commit.
pub(super) fn across_upgrade(d: &Path, packages: &[Vec<u8>], revoke: bool) {
    let public = root(d);
    let approved = caps();
    let trust_dir = d.join("trust");
    let t = TrustInput {
        directory: &trust_dir,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let verified_bundle = |number: usize| {
        let mut tr = open_store(&trust_dir, StoreAccess::Existing).unwrap();
        tr.add_root(public.clone());
        let p = pawko_personal_trust::verify(
            &tr,
            &packages[number - 1],
            "",
            APP,
            &HostProfile::new("0.11.1"),
            &approved,
        )
        .unwrap();
        assert_eq!(
            p.source.as_bytes(),
            fs::read(d.join(format!("output-{number}/build/bundle.js"))).unwrap()
        );
        Bundle::source(p.source)
            .with_capabilities_json(Some(&approved.as_ref().unwrap().to_string()))
            .unwrap()
    };
    let recovery_probe = std::env::var("PAWKO_FAILURE_RECOVER").as_deref() == Ok("1");
    if recovery_probe {
        let mut h = host(d);
        let write = issue(&mut h, "rename", "draft.write");
        h.execute(|s| s.rename_draft(&write, APP, "合成的本地标题"))
            .unwrap();
    }
    let db = Connection::open(d.join("state.sqlite")).unwrap();
    db.execute_batch(&format!("CREATE TABLE write_audit (id INTEGER PRIMARY KEY); CREATE TRIGGER count_draft_writes AFTER UPDATE ON drafts WHEN NEW.app='{APP}' BEGIN INSERT INTO write_audit VALUES (NULL); END;")).unwrap();
    drop(db);
    let count = || -> i64 {
        Connection::open_with_flags(
            d.join("state.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap()
        .query_row("SELECT count(*) FROM write_audit", [], |r| r.get(0))
        .unwrap()
    };
    let mut h = host(d);
    let st = issue(&mut h, "view", "version.start");
    let op = issue(&mut h, "view", "version.open");
    let prepared = h
        .execute(|s| s.begin_start(&st, &op, APP, &digest(&packages[0]), "old-inflight", &t))
        .unwrap();
    let r = issue(&mut h, "view", "draft.read");
    let w = issue(&mut h, "view", "draft.write");
    let c = issue(&mut h, "view", "split.calculate");
    let ids: Vec<String> = input(d)["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().into())
        .collect();
    let state = Arc::new(Mutex::new(ViewHost {
        h,
        read: r,
        write: w,
        calc: c,
        ids,
        calls: vec![],
    }));
    let held: Arc<Mutex<Vec<HostCall>>> = Arc::new(Mutex::new(Vec::new()));
    let old_channel = HostChannel::new();
    let open_state = state.clone();
    old_channel.handle("pawko.split.open", move |call| {
        answer(open_state.clone(), call)
    });
    let held_calls = held.clone();
    old_channel.handle("pawko.split.update", move |call| {
        held_calls.lock().unwrap().push(call)
    });
    let mut cfg = EngineConfig::new(verified_bundle(1));
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.host = old_channel.clone();
    let mut old = Headless::start(cfg).unwrap();
    old.wait_for("Ready").unwrap();
    {
        let mut s = state.lock().unwrap();
        s.h.execute(|h| h.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
            .unwrap();
        let q = issue(&mut s.h, "upgrade", "draft.enqueue");
        s.h.execute(|h| h.enqueue(&q, APP, "cross-upgrade").map(|_| ()))
            .unwrap();
        let p = issue(&mut s.h, "upgrade", "version.preview");
        s.h.execute(|h| {
            h.preview_candidate(
                &p,
                APP,
                "cross-upgrade",
                &packages[1],
                &digest(&packages[1]),
                &t,
            )
        })
        .unwrap();
        let e = issue(&mut s.h, "upgrade", "version.enable");
        s.h.execute(|h| h.prepare_recovery(&e, APP, "cross-upgrade", &digest(&packages[1]), &t))
            .unwrap();
    }
    old.drag(
        "label:成人A weight",
        Point::new(Points(30.), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    assert_eq!(
        held.lock().unwrap().len(),
        1,
        "actual HostCall must be in flight"
    );
    let mut queued = held.lock().unwrap()[0].data().clone();
    queued["weights"][1] = json!(7);
    // Another edit is pending inside the old page while its first call is unresolved.
    let before = old
        .screen()
        .accessibility(Some("label:成人B weight"))
        .unwrap()
        .unwrap()
        .value;
    old.drag(
        "label:成人B weight",
        Point::new(Points(30.), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    assert_eq!(held.lock().unwrap().len(), 1);
    let after = old
        .screen()
        .accessibility(Some("label:成人B weight"))
        .unwrap()
        .unwrap()
        .value;
    assert_eq!(before.as_deref(), Some("6"));
    assert_eq!(after.as_deref(), Some("7"));
    println!("PENDING_SLIDER before={before:?} after={after:?}");
    {
        let mut s = state.lock().unwrap();
        let e = issue(&mut s.h, "upgrade", "version.enable");
        assert!(
            s.h.execute(|h| h.resume_recovery(&e, APP, "cross-upgrade", &digest(&packages[1]), &t))
                .unwrap()
        );
        if revoke {
            s.h.execute(|h| h.revoke(&scope("view", "draft.write")))
                .unwrap();
        }
        let ViewHost {
            h,
            read,
            write,
            calc,
            ids,
            ..
        } = &mut *s;
        for _ in 0..2 {
            let result = h
                .execute(|h| {
                    Ok(page::handle(
                        h, read, write, calc, APP, "old", "old", ids, &queued, true,
                    ))
                })
                .unwrap();
            let error = result.unwrap_err();
            assert_eq!(
                error,
                if revoke {
                    "stale or denied"
                } else {
                    "view version changed"
                }
            );
        }
        let direct = h
            .execute(|h| Ok(h.save_draft(write, APP, "old", "old", &queued.to_string())))
            .unwrap();
        let error = direct.unwrap_err();
        assert_eq!(
            error,
            if revoke {
                "stale or denied"
            } else {
                "view version changed"
            }
        );
    }
    assert_eq!(count(), 0, "old queued and direct requests wrote nothing");
    let call = held.lock().unwrap().pop().unwrap();
    let sender = call.sender();
    assert_eq!(old_channel.calls_in_flight(), 1);
    let before_handlers = format!("{old_channel:?}");
    assert!(
        before_handlers.contains("pawko.split.open")
            && before_handlers.contains("pawko.split.update")
    );
    old_channel.remove_handler("pawko.split.open");
    old_channel.remove_handler("pawko.split.update");
    let after_handlers = format!("{old_channel:?}");
    assert!(after_handlers.contains("handlers: []"));
    println!("UPGRADE_HANDLERS before={before_handlers} after={after_handlers}");
    answer(state.clone(), call);
    old.wait_for("Update denied").unwrap();
    old.wait(std::time::Duration::from_millis(250)).unwrap();
    let rejected = state.lock().unwrap().calls.last().unwrap().1.clone();
    assert_eq!(rejected["rejected"], true);
    assert_eq!(
        rejected["error"],
        if revoke {
            "stale or denied"
        } else {
            "view version changed"
        }
    );
    assert_eq!(
        held.lock().unwrap().len(),
        0,
        "pending old page edit must not replay"
    );
    assert_eq!(count(), 0, "late real HostCall wrote nothing");
    {
        let mut s = state.lock().unwrap();
        assert!(s.h.execute(|_| Ok(())).is_err());
        s.h.recover().unwrap();
        let ViewHost { h, write, .. } = &mut *s;
        assert!(
            h.execute(|h| Ok(h.save_draft(write, APP, "old", "old", &queued.to_string())))
                .unwrap()
                .is_err()
        );
    }
    assert_eq!(count(), 0, "old entry after recovery wrote nothing");
    drop(old);
    assert!(sender.is_closed());
    assert!(!sender.send("probe", json!(null)).unwrap());
    println!("UPGRADE_SENDER closed=true");
    drop(state);
    if std::env::var("PAWKO_START_FAILURE").as_deref() == Ok("1") {
        let mut h = host(d);
        let st = issue(&mut h, "candidate", "version.start");
        let op = issue(&mut h, "candidate", "version.open");
        let prepared = h
            .execute(|s| {
                s.begin_start(
                    &st,
                    &op,
                    APP,
                    &digest(&packages[1]),
                    "candidate-failure",
                    &t,
                )
            })
            .unwrap();
        let mut other_setup = None;
        if recovery_probe {
            const OTHER: &str = "com.example.other-page";
            let issue_other = |h: &mut ExclusiveHost, action: &str| {
                let mut sc = scope("other-view", action);
                sc.resource = OTHER.into();
                h.execute(|s| {
                    s.grant(sc.clone())?;
                    s.authorize(sc)
                })
                .unwrap()
            };
            let w = issue_other(&mut h, "draft.write");
            h.execute(|s| s.save_draft(&w, OTHER, "other", "synthetic", &input(d).to_string()))
                .unwrap();
            let q = issue_other(&mut h, "draft.enqueue");
            h.execute(|s| s.enqueue(&q, OTHER, "other-enable").map(|_| ()))
                .unwrap();
            let p = issue_other(&mut h, "version.preview");
            h.execute(|s| {
                s.preview_candidate(
                    &p,
                    OTHER,
                    "other-enable",
                    &packages[3],
                    &digest(&packages[3]),
                    &t,
                )
            })
            .unwrap();
            let e = issue_other(&mut h, "version.enable");
            h.execute(|s| s.prepare_recovery(&e, OTHER, "other-enable", &digest(&packages[3]), &t))
                .unwrap();
            assert!(
                h.execute(|s| s.resume_recovery(
                    &e,
                    OTHER,
                    "other-enable",
                    &digest(&packages[3]),
                    &t
                ))
                .unwrap()
            );
            let st = issue_other(&mut h, "version.start");
            let op = issue_other(&mut h, "version.open");
            let prepared = h
                .execute(|s| {
                    s.begin_start(&st, &op, OTHER, &digest(&packages[3]), "other-start", &t)
                })
                .unwrap();
            let mut tr = open_store(&trust_dir, StoreAccess::Existing).unwrap();
            tr.add_root(public.clone());
            let verified = pawko_personal_trust::verify(
                &tr,
                &prepared.package,
                "",
                OTHER,
                &HostProfile::new("0.11.1"),
                &approved,
            )
            .unwrap();
            let tickets = [
                issue_other(&mut h, "draft.read"),
                issue_other(&mut h, "draft.write"),
                issue_other(&mut h, "split.calculate"),
            ];
            other_setup = Some((
                verified.source,
                st,
                prepared.lease,
                Arc::new(Mutex::new(tickets)),
            ));
        }
        let read = issue(&mut h, "candidate", "draft.read");
        let write = issue(&mut h, "candidate", "draft.write");
        let calc = issue(&mut h, "candidate", "split.calculate");
        let ids: Vec<String> = input(d)["ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().into())
            .collect();
        let state = Arc::new(Mutex::new(ViewHost {
            h,
            read,
            write,
            calc,
            ids,
            calls: vec![],
        }));
        let mut other_page = None;
        let mut other_tickets = None;
        if let Some((source, start, lease, tickets)) = other_setup {
            let other_channel = HostChannel::new();
            for name in ["pawko.split.open", "pawko.split.update"] {
                let shared = state.clone();
                let tickets = tickets.clone();
                other_channel.handle(name, move |call: HostCall| {
                    let mut s = shared.lock().unwrap();
                    let ts = tickets.lock().unwrap();
                    let bytes = serde_json::to_vec(call.data()).unwrap();
                    let result = page::dispatch_json(
                        &mut s.h,
                        call.name(),
                        call.is_post(),
                        &ts[0],
                        &ts[1],
                        &ts[2],
                        "com.example.other-page",
                        "other",
                        "synthetic",
                        &["adult1".into(), "adult2".into(), "child".into()],
                        &bytes,
                    );
                    match result {
                        Ok(data) => call.resolve(serde_json::from_slice(&data).unwrap()),
                        Err(e) => call.reject(e),
                    }
                });
            }
            let mut cfg = EngineConfig::new(
                Bundle::source(source)
                    .with_capabilities_json(Some(&approved.as_ref().unwrap().to_string()))
                    .unwrap(),
            );
            cfg.ui_sets = vec![nsh_base::registry()];
            cfg.host = other_channel;
            let mut page = Headless::start(cfg).unwrap();
            page.wait_for("Ready").unwrap();
            state
                .lock()
                .unwrap()
                .h
                .execute(|s| s.finish_start(&start, &lease, StartupOutcome::Healthy, &t))
                .unwrap();
            other_page = Some(page);
            other_tickets = Some(tickets);
        }
        let held: Arc<Mutex<Vec<HostCall>>> = Arc::new(Mutex::new(Vec::new()));
        let chan = HostChannel::new();
        for name in ["pawko.split.open", "pawko.split.update"] {
            let pending = held.clone();
            chan.handle(name, move |call| pending.lock().unwrap().push(call));
        }
        let mut cfg = EngineConfig::new(verified_bundle(2));
        cfg.ui_sets = vec![nsh_base::registry()];
        cfg.limits.max_nodes = 1;
        cfg.host = chan.clone();
        let mut candidate = Headless::start(cfg).unwrap();
        let failure = candidate.first_render().unwrap_err();
        println!(
            "START_FAILURE real_node_limit={failure} held={}",
            held.lock().unwrap().len()
        );
        let call = held
            .lock()
            .unwrap()
            .pop()
            .expect("real pending candidate HostCall");
        let sender = call.sender();
        {
            let mut s = state.lock().unwrap();
            s.h.execute(|h| h.finish_start(&st, &prepared.lease, StartupOutcome::Failed, &t))
                .unwrap();
            s.h.execute(|h| h.revoke(&scope("candidate", "draft.write")))
                .unwrap();
        }
        if recovery_probe {
            let mut s = state.lock().unwrap();
            let mut refreshed = Vec::new();
            for action in ["draft.read", "draft.write", "split.calculate"] {
                let mut sc = scope("other-view", action);
                sc.resource = "com.example.other-page".into();
                refreshed.push(s.h.execute(|h| h.authorize(sc)).unwrap());
            }
            *other_tickets.as_ref().unwrap().lock().unwrap() = refreshed.try_into().ok().unwrap();
            drop(s);
            let other = other_page.as_mut().unwrap();
            other
                .drag(
                    "label:成人A weight",
                    Point::new(Points(30.), Points(0.)),
                    DragOptions::default(),
                )
                .unwrap();
            other.wait_for("Ready").unwrap();
            let other_input: String = Connection::open(d.join("state.sqlite"))
                .unwrap()
                .query_row(
                    "SELECT inputs FROM drafts WHERE user='alice' AND app='com.example.other-page'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_ne!(
                serde_json::from_str::<Value>(&other_input).unwrap(),
                input(d)
            );
            assert_eq!(count(), 0);
            println!(
                "OTHER_PAGE actual drag succeeded in same installation after candidate failure and revocation, before host-wide recovery"
            );
        }
        let before = format!("{chan:?}");
        chan.remove_handler("pawko.split.open");
        chan.remove_handler("pawko.split.update");
        let after = format!("{chan:?}");
        assert!(before.contains("pawko.split.open") && before.contains("pawko.split.update"));
        assert!(after.contains("handlers: []"));
        if std::env::var("PAWKO_CROSS_PHASE").as_deref() == Ok("failed") {
            let mut s = state.lock().unwrap();
            let ViewHost {
                h,
                read,
                write,
                calc,
                ids,
                ..
            } = &mut *s;
            assert!(
                h.execute(|h| Ok(page::handle(
                    h, read, write, calc, APP, "late", "late", ids, &queued, true
                )))
                .unwrap()
                .is_err()
            );
            assert!(
                h.execute(|h| Ok(h.save_draft(write, APP, "late", "late", &queued.to_string())))
                    .unwrap()
                    .is_err()
            );
            fs::write(d.join("queued.json"), serde_json::to_vec(&queued).unwrap()).unwrap();
        }
        drop(candidate);
        assert!(sender.is_closed());
        assert!(!sender.send("late", json!(null)).unwrap());
        answer(state.clone(), call);
        assert_eq!(
            state.lock().unwrap().calls.last().unwrap().1["rejected"],
            true
        );
        assert_eq!(count(), 0);
        if std::env::var("PAWKO_CROSS_PHASE").as_deref() == Ok("failed") {
            println!(
                "CROSS_PHASE failed pid={} candidate failed and revoked, old queued/direct denied, real pending open rejected; other page continued",
                std::process::id()
            );
            return;
        }
        let mut s = state.lock().unwrap();
        s.h.recover().unwrap();
        if recovery_probe {
            let n: i64 = Connection::open(d.join("state.sqlite"))
                .unwrap()
                .query_row(
                    "SELECT count(*) FROM authority_grants WHERE resource='com.example.other-page'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 0);
            println!("HOST_RECOVERY all grants cleared; other page needs renewed authorization");
        }
        let ViewHost {
            h,
            read,
            write,
            calc,
            ids,
            ..
        } = &mut *s;
        assert!(
            h.execute(|h| Ok(page::handle(
                h, read, write, calc, APP, "late", "late", ids, &queued, true
            )))
            .unwrap()
            .is_err()
        );
        assert!(
            h.execute(|h| Ok(h.save_draft(write, APP, "late", "late", &input(d).to_string())))
                .unwrap()
                .is_err()
        );
        assert!(
            h.execute(|h| Ok(h.authorize(scope("candidate", "draft.write"))))
                .unwrap()
                .is_err()
        );
        assert_eq!(count(), 0);
        let saved: String = Connection::open(d.join("state.sqlite"))
            .unwrap()
            .query_row(
                "SELECT inputs FROM drafts WHERE user='alice' AND app=?1",
                [APP],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(&saved).unwrap(), input(d));
        let new_open = issue(&mut s.h, "inspection", "version.open");
        let blocked =
            s.h.execute(|h| Ok(h.reopen_version(&new_open, APP, &digest(&packages[1]), &t)))
                .unwrap();
        assert!(blocked.unwrap_err().contains("startup failed"));
        let mut tr = open_store(&trust_dir, StoreAccess::Existing).unwrap();
        tr.add_root(public.clone());
        assert_eq!(tr.accepted_build(APP), Some(2));
        assert!(tr.verify(&packages[0], "").is_err());
        assert_eq!(input(d)["weights"], json!([5, 6, 7]));
        println!(
            "START_FAILURE handlers={before} -> {after}; sender closed; old build denied; floor=2; input retained; writes=0"
        );
        if !recovery_probe {
            return;
        }
        drop(s);
        let mut s = state.lock().unwrap();
        let q = issue(&mut s.h, "recovery", "draft.enqueue");
        s.h.execute(|h| h.enqueue(&q, APP, "recovery-build-3").map(|_| ()))
            .unwrap();
        let mut tr = open_store(&trust_dir, StoreAccess::Existing).unwrap();
        tr.add_root(public.clone());
        let third = pawko_personal_trust::verify(
            &tr,
            &packages[2],
            "",
            APP,
            &HostProfile::new("0.11.1"),
            &approved,
        )
        .unwrap();
        assert_eq!(third.app.build, 3);
        let second = pawko_personal_trust::verify(
            &tr,
            &packages[1],
            "",
            APP,
            &HostProfile::new("0.11.1"),
            &approved,
        )
        .unwrap();
        assert_eq!(third.capabilities, second.capabilities);
        let mut wrong = approved.clone().unwrap();
        wrong["network"]["hosts"] = json!(["unapproved.invalid"]);
        assert!(
            pawko_personal_trust::verify(
                &tr,
                &packages[2],
                "",
                APP,
                &HostProfile::new("0.11.1"),
                &Some(wrong)
            )
            .is_err()
        );
        let source = third.source;
        let p = issue(&mut s.h, "recovery", "version.preview");
        s.h.execute(|h| {
            h.preview_candidate(
                &p,
                APP,
                "recovery-build-3",
                &packages[2],
                &digest(&packages[2]),
                &t,
            )
        })
        .unwrap();
        let enable = issue(&mut s.h, "recovery", "version.enable");
        s.h.execute(|h| {
            h.prepare_recovery(&enable, APP, "recovery-build-3", &digest(&packages[2]), &t)
        })
        .unwrap();
        assert!(
            s.h.execute(|h| h.resume_recovery(
                &enable,
                APP,
                "recovery-build-3",
                &digest(&packages[2]),
                &t
            ))
            .unwrap()
        );
        assert!(
            !s.h.execute(|h| h.resume_recovery(
                &enable,
                APP,
                "recovery-build-3",
                &digest(&packages[2]),
                &t
            ))
            .unwrap()
        );
        assert!(
            s.h.execute(|h| Ok(h.authorize(scope("candidate", "draft.write"))))
                .unwrap()
                .is_err()
        );
        let ViewHost {
            h,
            read,
            write,
            calc,
            ids,
            ..
        } = &mut *s;
        assert!(
            h.execute(|h| Ok(page::handle(
                h, read, write, calc, APP, "late", "late", ids, &queued, true
            )))
            .unwrap()
            .is_err()
        );
        assert_eq!(count(), 0);
        let st = issue(h, "new-view", "version.start");
        let op = issue(h, "new-view", "version.open");
        let prepared = h
            .execute(|h| h.begin_start(&st, &op, APP, &digest(&packages[2]), "build3-start", &t))
            .unwrap();
        *read = issue(h, "new-view", "draft.read");
        let old_write = std::mem::replace(write, issue(h, "new-view", "draft.write"));
        *calc = issue(h, "new-view", "split.calculate");
        drop(s);
        let mut cfg = EngineConfig::new(
            Bundle::source(source.clone())
                .with_capabilities_json(Some(&approved.as_ref().unwrap().to_string()))
                .unwrap(),
        );
        cfg.ui_sets = vec![nsh_base::registry()];
        cfg.host = channel(state.clone(), Arc::new(AtomicBool::new(false)));
        let mut recovered = Headless::start(cfg).unwrap();
        recovered.wait_for("Ready").unwrap();
        {
            let mut s = state.lock().unwrap();
            assert_eq!(s.calls.last().unwrap().1["inputs"], input(d));
            let title: String = Connection::open(d.join("state.sqlite"))
                .unwrap()
                .query_row(
                    "SELECT title FROM drafts WHERE user='alice' AND app=?1",
                    [APP],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(title, "合成的本地标题");
            s.h.execute(|h| h.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
                .unwrap();
        }
        recovered
            .drag(
                "label:成人A weight",
                Point::new(Points(30.), Points(0.)),
                DragOptions::default(),
            )
            .unwrap();
        recovered.wait_for("Ready").unwrap();
        recovered
            .wait(std::time::Duration::from_millis(250))
            .unwrap();
        assert_eq!(count(), 1);
        assert_eq!(
            state
                .lock()
                .unwrap()
                .calls
                .iter()
                .filter(|(name, result)| name == "pawko.split.update"
                    && result.get("rejected").is_none())
                .count(),
            1
        );
        let updated: String = Connection::open(d.join("state.sqlite"))
            .unwrap()
            .query_row(
                "SELECT inputs FROM drafts WHERE user='alice' AND app=?1",
                [APP],
                |r| r.get(0),
            )
            .unwrap();
        assert_ne!(serde_json::from_str::<Value>(&updated).unwrap(), input(d));
        let title: String = Connection::open(d.join("state.sqlite"))
            .unwrap()
            .query_row(
                "SELECT title FROM drafts WHERE user='alice' AND app=?1",
                [APP],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(title, "合成的本地标题");
        drop(recovered);
        drop(other_page);
        drop(other_tickets);
        drop(state);
        let mut h = host(d);
        let op = issue(&mut h, "reopened", "version.open");
        let package = h
            .execute(|h| h.reopen_version(&op, APP, &digest(&packages[2]), &t))
            .unwrap()
            .unwrap();
        assert_eq!(package, packages[2]);
        assert!(
            h.execute(|h| Ok(h.authorize(scope("candidate", "draft.write"))))
                .unwrap()
                .is_err()
        );
        assert!(
            h.execute(|h| Ok(h.save_draft(&old_write, APP, "late", "late", &queued.to_string())))
                .unwrap()
                .is_err()
        );
        let r = issue(&mut h, "reopened", "draft.read");
        let reopened = h.execute(|h| h.open_draft(&r, APP)).unwrap().unwrap();
        assert_eq!(reopened.0, "合成的本地标题");
        assert_eq!(reopened.2, updated);
        assert_eq!(count(), 1);
        let st = issue(&mut h, "reopened", "version.start");
        let op = issue(&mut h, "reopened", "version.open");
        let prepared = h
            .execute(|h| h.begin_start(&st, &op, APP, &digest(&packages[2]), "build3-reopened", &t))
            .unwrap();
        let r = issue(&mut h, "reopened", "draft.read");
        let write = issue(&mut h, "reopened", "draft.write");
        let calc = issue(&mut h, "reopened", "split.calculate");
        let ids = input(d)["ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().into())
            .collect();
        let reopened_state = Arc::new(Mutex::new(ViewHost {
            h,
            read: r,
            write,
            calc,
            ids,
            calls: vec![],
        }));
        let mut cfg = EngineConfig::new(
            Bundle::source(source)
                .with_capabilities_json(Some(&approved.as_ref().unwrap().to_string()))
                .unwrap(),
        );
        cfg.ui_sets = vec![nsh_base::registry()];
        cfg.host = channel(reopened_state.clone(), Arc::new(AtomicBool::new(false)));
        let mut reopened_page = Headless::start(cfg).unwrap();
        reopened_page.wait_for("Ready").unwrap();
        reopened_page
            .wait(std::time::Duration::from_millis(250))
            .unwrap();
        {
            let mut s = reopened_state.lock().unwrap();
            assert_eq!(s.calls.len(), 1);
            assert_eq!(s.calls[0].0, "pawko.split.open");
            assert_eq!(
                s.calls[0].1["inputs"],
                serde_json::from_str::<Value>(&updated).unwrap()
            );
            s.h.execute(|h| h.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
                .unwrap();
        }
        assert_eq!(count(), 1);
        let db = Connection::open(d.join("state.sqlite")).unwrap();
        let activations: i64 = db.query_row("SELECT count(*) FROM activations WHERE user='alice' AND app=?1 AND request='recovery-build-3'", [APP], |r| r.get(0)).unwrap();
        assert_eq!(activations, 1);
        let mut tr = open_store(&trust_dir, StoreAccess::Existing).unwrap();
        tr.add_root(public.clone());
        assert_eq!(tr.accepted_build(APP), Some(3));
        assert!(tr.verify(&packages[0], "").is_err());
        assert!(tr.verify(&packages[1], "").is_err());
        println!(
            "HIGHER_RECOVERY independent verification, approval, build=3, old denied, title/input retained, one write, reopened without replay"
        );
        return;
    }
    let mut h = host(d);
    let st = issue(&mut h, "view", "version.start");
    let op = issue(&mut h, "view", "version.open");
    let prepared = h
        .execute(|s| {
            s.begin_start(
                &st,
                &op,
                APP,
                &digest(&packages[1]),
                "new-after-upgrade",
                &t,
            )
        })
        .unwrap();
    let r = issue(&mut h, "view", "draft.read");
    let w = issue(&mut h, "view", "draft.write");
    let c = issue(&mut h, "view", "split.calculate");
    let ids: Vec<String> = input(d)["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().into())
        .collect();
    let state = Arc::new(Mutex::new(ViewHost {
        h,
        read: r,
        write: w,
        calc: c,
        ids,
        calls: vec![],
    }));
    let mut cfg = EngineConfig::new(verified_bundle(2));
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.host = channel(state.clone(), Arc::new(AtomicBool::new(false)));
    let mut new = Headless::start(cfg).unwrap();
    new.wait_for("Ready").unwrap();
    {
        let mut s = state.lock().unwrap();
        assert_eq!(s.calls[0].1["inputs"], input(d));
        s.h.execute(|h| h.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
            .unwrap();
    }
    new.drag(
        "label:成人A weight",
        Point::new(Points(30.), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    new.wait_for("Ready").unwrap();
    new.wait(std::time::Duration::from_millis(250)).unwrap();
    let s = state.lock().unwrap();
    let updates = s
        .calls
        .iter()
        .filter(|(name, _)| name == "pawko.split.update")
        .count();
    assert_eq!(
        count(),
        1,
        "new view must write exactly once; calls={updates}"
    );
    assert_eq!(updates, 1);
    assert_eq!(
        s.calls
            .iter()
            .filter(|(name, _)| name == "pawko.split.open")
            .count(),
        1
    );
    let db = Connection::open_with_flags(
        d.join("state.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let activations: i64 = db
        .query_row(
            "SELECT count(*) FROM activations WHERE user='alice' AND app=?1",
            [APP],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(activations, 2);
    assert_ne!(s.calls.last().unwrap().1["inputs"], input(d));
    let saved: String = Connection::open_with_flags(
        d.join("state.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap()
    .query_row(
        "SELECT inputs FROM drafts WHERE user='alice' AND app=?1",
        [APP],
        |r| r.get(0),
    )
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&saved).unwrap(),
        s.calls.last().unwrap().1["inputs"]
    );
    println!(
        "CROSS_UPGRADE revoke={revoke} real old HostCall rejected, queued edit cancelled, replay/direct denied, zero old writes, new real callback wrote once"
    );
}

pub(super) fn cross_process_phase(d: &Path, phase: &str) {
    println!("CROSS_PHASE {phase} pid={}", std::process::id());
    let public = root(d);
    let approved = caps();
    let trust_dir = d.join("trust");
    let t = TrustInput {
        directory: &trust_dir,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let packages: Vec<Vec<u8>> = [
        "v1.nshpkg",
        "v2.nshpkg",
        "phase-com.example.chat-split-3.nshpkg",
    ]
    .iter()
    .map(|n| fs::read(d.join(n)).unwrap())
    .collect();
    let db = Connection::open(d.join("state.sqlite")).unwrap();
    let count = || -> i64 {
        Connection::open(d.join("state.sqlite"))
            .unwrap()
            .query_row("SELECT count(*) FROM write_audit", [], |r| r.get(0))
            .unwrap()
    };
    let (title, saved): (String, String) = db
        .query_row(
            "SELECT title,inputs FROM drafts WHERE user='alice' AND app=?1",
            [APP],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(title, "合成的本地标题");
    let before_grants: i64 = db
        .query_row(
            "SELECT count(*) FROM authority_grants WHERE resource='com.example.other-page'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut tr = open_store(&trust_dir, StoreAccess::Existing).unwrap();
    tr.add_root(public.clone());
    let expected_floor = if phase == "recover" { 2 } else { 3 };
    assert_eq!(tr.accepted_build(APP), Some(expected_floor));
    assert!(tr.verify(&packages[0], "").is_err());
    if phase == "reopen" {
        assert!(tr.verify(&packages[1], "").is_err());
    }
    let current_status: String = db.query_row("SELECT r.status FROM requests r JOIN current_versions c ON c.user=r.user AND c.app=r.app AND c.request=r.request WHERE r.user='alice' AND r.app=?1", [APP], |r| r.get(0)).unwrap();
    assert_eq!(
        current_status,
        if phase == "recover" {
            "startup_failed"
        } else {
            "enabled"
        }
    );
    if phase == "recover" {
        assert!(before_grants > 0);
        assert_eq!(serde_json::from_str::<Value>(&saved).unwrap(), input(d));
        assert_eq!(count(), 0);
    }
    drop(db);
    let mut h = ExclusiveHost::acquire(d, "alice", "test-device").unwrap();
    assert!(h.execute(|_| Ok(())).is_err());
    h.recover().unwrap();
    let other_grants: i64 = Connection::open(d.join("state.sqlite"))
        .unwrap()
        .query_row(
            "SELECT count(*) FROM authority_grants WHERE resource='com.example.other-page'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(other_grants, 0);
    println!(
        "CROSS_TAKEOVER phase={phase} floor={expected_floor} status={current_status} other_grants_before={before_grants} after_recover={other_grants}"
    );
    let queued = jsonfile(&d.join("queued.json"));
    assert!(queued.is_object());
    assert!(
        h.execute(|s| Ok(s.authorize(scope("candidate", "draft.write"))))
            .unwrap()
            .is_err()
    );
    let source = if phase == "recover" {
        let op = issue(&mut h, "inspection", "version.open");
        let err = h
            .execute(|s| Ok(s.reopen_version(&op, APP, &digest(&packages[1]), &t)))
            .unwrap()
            .unwrap_err();
        assert!(err.contains("startup failed"));
        let third = pawko_personal_trust::verify(
            &tr,
            &packages[2],
            "",
            APP,
            &HostProfile::new("0.11.1"),
            &approved,
        )
        .unwrap();
        let second = pawko_personal_trust::verify(
            &tr,
            &packages[1],
            "",
            APP,
            &HostProfile::new("0.11.1"),
            &approved,
        )
        .unwrap();
        assert_eq!(third.capabilities, second.capabilities);
        let mut wrong = approved.clone().unwrap();
        wrong["network"]["hosts"] = json!(["unapproved.invalid"]);
        assert!(
            pawko_personal_trust::verify(
                &tr,
                &packages[2],
                "",
                APP,
                &HostProfile::new("0.11.1"),
                &Some(wrong)
            )
            .is_err()
        );
        let q = issue(&mut h, "recovery", "draft.enqueue");
        h.execute(|s| s.enqueue(&q, APP, "cross-process-build-3").map(|_| ()))
            .unwrap();
        let preview = issue(&mut h, "recovery", "version.preview");
        h.execute(|s| {
            s.preview_candidate(
                &preview,
                APP,
                "cross-process-build-3",
                &packages[2],
                &digest(&packages[2]),
                &t,
            )
        })
        .unwrap();
        let enable = issue(&mut h, "recovery", "version.enable");
        h.execute(|s| {
            s.prepare_recovery(
                &enable,
                APP,
                "cross-process-build-3",
                &digest(&packages[2]),
                &t,
            )
        })
        .unwrap();
        assert!(
            h.execute(|s| s.resume_recovery(
                &enable,
                APP,
                "cross-process-build-3",
                &digest(&packages[2]),
                &t
            ))
            .unwrap()
        );
        assert!(
            !h.execute(|s| s.resume_recovery(
                &enable,
                APP,
                "cross-process-build-3",
                &digest(&packages[2]),
                &t
            ))
            .unwrap()
        );
        third.source
    } else {
        assert_eq!(phase, "reopen");
        assert_eq!(count(), 1);
        assert_eq!(
            saved,
            fs::read_to_string(d.join("updated-input.json")).unwrap()
        );
        pawko_personal_trust::verify(
            &tr,
            &packages[2],
            "",
            APP,
            &HostProfile::new("0.11.1"),
            &approved,
        )
        .unwrap()
        .source
    };
    let other_pkg = fs::read(d.join("phase-com.example.other-page-1.nshpkg")).unwrap();
    let other_source = pawko_personal_trust::verify(
        &tr,
        &other_pkg,
        "",
        "com.example.other-page",
        &HostProfile::new("0.11.1"),
        &approved,
    )
    .unwrap()
    .source;
    let other_issue = |h: &mut ExclusiveHost, action: &str| {
        let mut sc = scope("other-view", action);
        sc.resource = "com.example.other-page".into();
        h.execute(|s| {
            s.grant(sc.clone())?;
            s.authorize(sc)
        })
        .unwrap()
    };
    let other_start = other_issue(&mut h, "version.start");
    let other_open = other_issue(&mut h, "version.open");
    let other_prepared = h
        .execute(|s| {
            s.begin_start(
                &other_start,
                &other_open,
                "com.example.other-page",
                &digest(&other_pkg),
                &format!("other-{phase}"),
                &t,
            )
        })
        .unwrap();
    let other_tickets = [
        other_issue(&mut h, "draft.read"),
        other_issue(&mut h, "draft.write"),
        other_issue(&mut h, "split.calculate"),
    ];
    println!("OTHER_REAUTHORIZE phase={phase} explicit simulated approval of other app scopes");
    let st = issue(&mut h, "cross-page", "version.start");
    let op = issue(&mut h, "cross-page", "version.open");
    let prepared = h
        .execute(|s| {
            s.begin_start(
                &st,
                &op,
                APP,
                &digest(&packages[2]),
                &format!("cross-{phase}"),
                &t,
            )
        })
        .unwrap();
    let read = issue(&mut h, "cross-page", "draft.read");
    let write = issue(&mut h, "cross-page", "draft.write");
    let calc = issue(&mut h, "cross-page", "split.calculate");
    let ids = input(d)["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().into())
        .collect();
    let shared = Arc::new(Mutex::new(ViewHost {
        h,
        read,
        write,
        calc,
        ids,
        calls: vec![],
    }));
    let mut cfg = EngineConfig::new(
        Bundle::source(source.clone())
            .with_capabilities_json(Some(&approved.as_ref().unwrap().to_string()))
            .unwrap(),
    );
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.host = channel(shared.clone(), Arc::new(AtomicBool::new(false)));
    let mut page = Headless::start(cfg).unwrap();
    page.wait_for("Ready").unwrap();
    {
        let mut s = shared.lock().unwrap();
        assert_eq!(
            s.calls[0].1["inputs"],
            serde_json::from_str::<Value>(&saved).unwrap()
        );
        s.h.execute(|h| h.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
            .unwrap();
    }
    let other_channel = HostChannel::new();
    let other_tickets = Arc::new(Mutex::new(other_tickets));
    for name in ["pawko.split.open", "pawko.split.update"] {
        let shared = shared.clone();
        let tickets = other_tickets.clone();
        other_channel.handle(name, move |call: HostCall| {
            let mut s = shared.lock().unwrap();
            let ts = tickets.lock().unwrap();
            let bytes = serde_json::to_vec(call.data()).unwrap();
            match page::dispatch_json(
                &mut s.h,
                call.name(),
                call.is_post(),
                &ts[0],
                &ts[1],
                &ts[2],
                "com.example.other-page",
                "other",
                "synthetic",
                &["adult1".into(), "adult2".into(), "child".into()],
                &bytes,
            ) {
                Ok(data) => call.resolve(serde_json::from_slice(&data).unwrap()),
                Err(e) => call.reject(e),
            }
        });
    }
    let mut other_cfg = EngineConfig::new(
        Bundle::source(other_source)
            .with_capabilities_json(Some(&approved.as_ref().unwrap().to_string()))
            .unwrap(),
    );
    other_cfg.ui_sets = vec![nsh_base::registry()];
    other_cfg.host = other_channel;
    let mut other_page = Headless::start(other_cfg).unwrap();
    other_page.wait_for("Ready").unwrap();
    shared
        .lock()
        .unwrap()
        .h
        .execute(|s| {
            s.finish_start(
                &other_start,
                &other_prepared.lease,
                StartupOutcome::Healthy,
                &t,
            )
        })
        .unwrap();
    let before_other: String = Connection::open(d.join("state.sqlite"))
        .unwrap()
        .query_row(
            "SELECT inputs FROM drafts WHERE user='alice' AND app='com.example.other-page'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    other_page
        .drag(
            "label:成人A weight",
            Point::new(Points(30.), Points(0.)),
            DragOptions::default(),
        )
        .unwrap();
    other_page.wait_for("Ready").unwrap();
    let after_other: String = Connection::open(d.join("state.sqlite"))
        .unwrap()
        .query_row(
            "SELECT inputs FROM drafts WHERE user='alice' AND app='com.example.other-page'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_ne!(before_other, after_other);
    println!("OTHER_PAGE phase={phase} reauthorized, real page accepted new drag");
    if phase == "recover" {
        page.drag(
            "label:成人A weight",
            Point::new(Points(30.), Points(0.)),
            DragOptions::default(),
        )
        .unwrap();
        page.wait_for("Ready").unwrap();
        page.wait(std::time::Duration::from_millis(250)).unwrap();
        assert_eq!(count(), 1);
        assert_eq!(
            shared
                .lock()
                .unwrap()
                .calls
                .iter()
                .filter(|(n, result)| n == "pawko.split.update" && result.get("rejected").is_none())
                .count(),
            1
        );
        let updated: String = Connection::open(d.join("state.sqlite"))
            .unwrap()
            .query_row(
                "SELECT inputs FROM drafts WHERE user='alice' AND app=?1",
                [APP],
                |r| r.get(0),
            )
            .unwrap();
        assert_ne!(updated, saved);
        fs::write(d.join("updated-input.json"), &updated).unwrap();
        println!(
            "CROSS_RECOVER build3 approved once, valid certificate, same capabilities, one real update; other reauthorized"
        );
    } else {
        page.wait(std::time::Duration::from_millis(250)).unwrap();
        assert_eq!(count(), 1);
        assert_eq!(shared.lock().unwrap().calls.len(), 1);
        let activation_count: i64 = Connection::open(d.join("state.sqlite")).unwrap().query_row("SELECT count(*) FROM activations WHERE user='alice' AND app=?1 AND request='cross-process-build-3'", [APP], |r| r.get(0)).unwrap();
        assert_eq!(activation_count, 1);
        println!(
            "CROSS_REOPEN actual page opened once; no replay; floor=3; old grants denied; title/input retained"
        );
        if env::var("PAWKO_CLEANUP_CYCLES").as_deref() == Ok("1") {
            cycles::stop(page);
            cycles::repeat(d, &t, &packages[2], &source, shared, &mut other_page, other_tickets);
            cycles::stop(other_page);
        }
    }
}

pub(super) fn unknown_build_guard(d: &Path) {
    let public = root(d);
    let approved = caps();
    let trust_dir = d.join("trust");
    let t = TrustInput {
        directory: &trust_dir,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let v1 = fs::read(d.join("v1.nshpkg")).unwrap();
    let v2 = fs::read(d.join("v2.nshpkg")).unwrap();
    let mut h = host(d);
    let p = issue(&mut h, "unknown-build", "version.preview");
    let e = issue(&mut h, "unknown-build", "version.enable");
    let q = issue(&mut h, "unknown-build", "conversation.queue");
    let v = issue(&mut h, "unknown-build", "version.open");
    let g = issue(&mut h, "unknown-build", "conversation.generate");
    let request = Request {
        prompt: "合成改版请求".into(),
        base: Some(BaseVersion {
            build: 1,
            package_sha256: digest(&v1),
        }),
    };
    assert!(!conversation::enqueue(&mut h, &q, &v, APP, "unknown-build", &request, &t).unwrap());
    assert!(
        !conversation::claim(&mut h, &g, &v, APP, "unknown-build", &t, |_| panic!(
            "duplicate claim"
        ))
        .unwrap()
    );
    let outcome = h
        .execute(|s| Ok(s.preview_candidate(&p, APP, "unknown-build", &v2, &digest(&v2), &t)))
        .unwrap();
    assert_eq!(
        outcome.unwrap_err(),
        "conversation build authority unavailable"
    );
    for op in ["prepare", "resume"] {
        let err = h
            .execute(|s| {
                Ok(if op == "prepare" {
                    s.prepare_recovery(&e, APP, "unknown-build", &digest(&v2), &t)
                        .map(|_| false)
                } else {
                    s.resume_recovery(&e, APP, "unknown-build", &digest(&v2), &t)
                })
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(err, "conversation build authority unavailable");
    }
    let alternate_q = issue(&mut h, "alternate", "draft.enqueue");
    h.execute(|s| s.enqueue(&alternate_q, APP, "alternate").map(|_| ()))
        .unwrap();
    let alternate_p = issue(&mut h, "alternate", "version.preview");
    let alternate_e = issue(&mut h, "alternate", "version.enable");
    assert_eq!(
        h.execute(|s| Ok(s.preview_candidate(
            &alternate_p,
            APP,
            "alternate",
            &v2,
            &digest(&v2),
            &t
        )))
        .unwrap()
        .unwrap_err(),
        "conversation build authority unavailable"
    );
    for op in ["prepare", "resume"] {
        let err = h
            .execute(|s| {
                Ok(if op == "prepare" {
                    s.prepare_recovery(&alternate_e, APP, "alternate", &digest(&v2), &t)
                        .map(|_| false)
                } else {
                    s.resume_recovery(&alternate_e, APP, "alternate", &digest(&v2), &t)
                })
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(err, "conversation build authority unavailable");
    }
    let db = Connection::open(d.join("state.sqlite")).unwrap();
    let (source, original_digest): (String, String) = db.query_row("SELECT source,digest FROM requests WHERE user='alice' AND app=?1 AND request='unknown-build'", [APP], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    db.execute("UPDATE requests SET digest='corrupted' WHERE user='alice' AND app=?1 AND request='unknown-build'", [APP]).unwrap();
    assert_eq!(
        h.execute(|s| Ok(s.preview_candidate(&p, APP, "unknown-build", &v2, &digest(&v2), &t)))
            .unwrap()
            .unwrap_err(),
        "queued request corrupt"
    );
    for op in ["prepare", "resume"] {
        let err = h
            .execute(|s| {
                Ok(if op == "prepare" {
                    s.prepare_recovery(&e, APP, "unknown-build", &digest(&v2), &t)
                        .map(|_| false)
                } else {
                    s.resume_recovery(&e, APP, "unknown-build", &digest(&v2), &t)
                })
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(err, "queued request corrupt");
    }
    db.execute(
        "UPDATE requests SET digest=?2 WHERE user='alice' AND app=?1 AND request='unknown-build'",
        [APP, original_digest.as_str()],
    )
    .unwrap();
    db.execute(
        "DELETE FROM requests WHERE user='alice' AND app=?1 AND request='unknown-build'",
        [APP],
    )
    .unwrap();
    assert_eq!(
        h.execute(|s| Ok(s.preview_candidate(&p, APP, "unknown-build", &v2, &digest(&v2), &t)))
            .unwrap()
            .unwrap_err(),
        "request missing"
    );
    for op in ["prepare", "resume"] {
        let err = h
            .execute(|s| {
                Ok(if op == "prepare" {
                    s.prepare_recovery(&e, APP, "unknown-build", &digest(&v2), &t)
                        .map(|_| false)
                } else {
                    s.resume_recovery(&e, APP, "unknown-build", &digest(&v2), &t)
                })
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(err, "request missing");
    }
    db.execute(
        "INSERT INTO requests VALUES ('alice',?1,'unknown-build',?2,?3,'chat_claimed')",
        rusqlite::params![APP, source, original_digest],
    )
    .unwrap();
    let mut tr = open_store(&trust_dir, StoreAccess::Existing).unwrap();
    tr.add_root(public.clone());
    let verified =
        pawko_personal_trust::verify(&tr, &v2, "", APP, &HostProfile::new("0.11.1"), &approved)
            .unwrap();
    db.execute(
        "INSERT INTO candidates VALUES ('alice',?1,'unknown-build',?2,?3,?4)",
        rusqlite::params![APP, &v2, verified.sha256, verified.app.build as i64],
    )
    .unwrap();
    db.execute(
        "INSERT INTO recovery_intents VALUES ('alice',?1,'unknown-build',?2,?3,?4,NULL,NULL)",
        rusqlite::params![APP, verified.sha256, verified.app.build as i64, digest(&v2)],
    )
    .unwrap();
    for op in ["prepare", "resume"] {
        let err = h
            .execute(|s| {
                Ok(if op == "prepare" {
                    s.prepare_recovery(&e, APP, "unknown-build", &digest(&v2), &t)
                        .map(|_| false)
                } else {
                    s.resume_recovery(&e, APP, "unknown-build", &digest(&v2), &t)
                })
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(err, "conversation build authority unavailable");
    }
    db.execute(
        "DELETE FROM recovery_intents WHERE user='alice' AND app=?1 AND request='unknown-build'",
        [APP],
    )
    .unwrap();
    db.execute(
        "DELETE FROM candidates WHERE user='alice' AND app=?1 AND request='unknown-build'",
        [APP],
    )
    .unwrap();
    let (title, inputs): (String, String) = db
        .query_row(
            "SELECT title,inputs FROM drafts WHERE user='alice' AND app=?1",
            [APP],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(title, "合成的本地标题");
    assert_eq!(serde_json::from_str::<Value>(&inputs).unwrap(), input(d));
    let n: i64 = db.query_row("SELECT count(*) FROM activations WHERE user='alice' AND app=?1 AND request='unknown-build'", [APP], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
    drop(db);
    drop(h);
    run(d, d, 1, "reopen");
    println!(
        "GUARD_CHECK pid={} signed candidate and alternate request denied at preview/prepare/resume even with injected intent; corrupt/missing denied; no duplicate claim or activation; old page/input/title intact",
        std::process::id()
    );
}
