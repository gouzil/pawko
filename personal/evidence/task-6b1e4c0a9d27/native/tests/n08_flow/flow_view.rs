//! Real official NSH Headless view for the continuous N08 acceptance flow.
//! Synthetic keys, packages, draft and inputs only.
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

struct ViewHost {
    h: ExclusiveHost,
    read: Ticket,
    write: Ticket,
    calc: Ticket,
    ids: Vec<String>,
    source: String,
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
        source,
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
        source,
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
    let ch = HostChannel::new();
    let open_state = shared.clone();
    ch.handle("pawko.split.open", move |call| {
        answer(open_state.clone(), call)
    });
    let update_state = shared;
    ch.handle("pawko.split.update", move |call| {
        let update_state = update_state.clone();
        if revoke.swap(false, Ordering::SeqCst) {
            let shared = update_state.clone();
            thread::spawn(move || {
                let inner = shared.clone();
                thread::spawn(move || {
                    let mut s = inner.lock().unwrap();
                    s.h.execute(|s| s.revoke(&scope("view", "draft.write")))
                        .unwrap();
                })
                .join()
                .unwrap();
                answer(shared, call);
            });
        } else {
            answer(update_state, call);
        }
    });
    ch
}

fn saved_inputs(d: &Path, name: &str) -> Value {
    jsonfile(&d.join(format!("{name}.json")))["inputs"].clone()
}

pub(super) fn run(
    d: &Path,
    installation: &Path,
    head: Option<&HeadFiles>,
    number: u64,
    mode: &str,
) {
    let pkg = fs::read(d.join(format!("v{number}.nshpkg"))).unwrap();
    let public = root(d);
    let approved = caps();
    let td = installation.join("trust");
    let t = TrustInput {
        directory: &td,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut h = host(installation);
    let task = if number == 1 { "create" } else { "revision" };
    let st = issue(&mut h, task, "version.start");
    let op = issue(&mut h, task, "version.open");
    let attempt = format!("{mode}-{number}");
    let prepared = if let Some(head) = head {
        h.begin_start_experimental(&st, &op, APP, &digest(&pkg), &attempt, &t, head)
            .unwrap()
    } else {
        h.execute(|s| s.begin_start(&st, &op, APP, &digest(&pkg), &attempt, &t))
            .unwrap()
    };
    assert_eq!(prepared.package, pkg);
    let read = issue(&mut h, task, "draft.read");
    let write = issue(&mut h, task, "draft.write");
    let calc = issue(&mut h, task, "split.calculate");
    let mut tr = open_store(&td, StoreAccess::Existing).unwrap();
    tr.add_root(public.clone());
    let verified =
        pawko_personal_trust::verify(&tr, &pkg, "", APP, &HostProfile::new("0.11.1"), &approved)
            .unwrap();
    assert_eq!(verified.app.build, number);
    let built = fs::read_to_string(d.join(format!("output-{number}/build/bundle.js"))).unwrap();
    assert_eq!(built, verified.source);
    let model = jsonfile(&d.join(if number == 1 {
        "model-create.json"
    } else {
        "model-revision.json"
    }));
    let members = model["plan"]["members"].as_array().unwrap();
    let names: Vec<String> = members
        .iter()
        .map(|m| m["name"].as_str().unwrap().into())
        .collect();
    let ids: Vec<String> = members
        .iter()
        .map(|m| m["id"].as_str().unwrap().into())
        .collect();
    let bundle = Bundle::source(verified.source)
        .with_capabilities_json(Some(&serde_json::to_string(approved.as_ref().unwrap()).unwrap()))
        .unwrap();
    let mut cfg = EngineConfig::new(bundle);
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.limits = nsh_core::js::Limits {
        memory_bytes: 64 << 20,
        max_nodes: 10_000,
        max_op_values: 100_000,
        max_canvas_ops: 10_000,
        ..Default::default()
    };
    let page_source = fs::read_to_string(d.join(format!("source-{number}/App.tsx"))).unwrap();
    let shared = Arc::new(Mutex::new(ViewHost {
        h,
        read,
        write,
        calc,
        ids,
        source: page_source,
        calls: Vec::new(),
    }));
    let revoke = Arc::new(AtomicBool::new(false));
    cfg.host = channel(shared.clone(), revoke.clone());
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("Ready").unwrap();
    {
        let mut state = shared.lock().unwrap();
        state
            .h
            .execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
            .unwrap();
    }
    match mode {
        "create" => {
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
                assert_ne!(format!("{before:?}"), format!("{after:?}"), "graph did not change for {}", names[i]);
            }
            let state = shared.lock().unwrap();
            let last = state.calls.last().unwrap().1.clone();
            assert_eq!(last["inputs"], target);
            let amounts = last["amounts"].as_array().unwrap();
            let sum: u64 = amounts.iter().map(|v| v.as_u64().unwrap()).sum();
            assert_eq!(sum, 30000);
            let texts = app.screen().texts();
            for (i, name) in names.iter().enumerate() {
                let cents = amounts[i].as_u64().unwrap();
                let shown = format!("{name} {}.{:02}", cents / 100, cents % 100);
                assert!(
                    texts.contains(&shown.as_str()),
                    "missing amount {shown}: {texts:?}"
                );
            }
            let calls = state.calls.len();
            println!("LIVE_CREATE_CALLBACKS {calls}");
            fs::write(
                d.join("view-create.json"),
                json!({"inputs":target,"amounts":amounts,"calls":calls,"texts":texts})
                    .to_string(),
            )
            .unwrap();
        }
        "offline" => {
            let prior = saved_inputs(d, "view-create");
            let state = shared.lock().unwrap();
            assert_eq!(state.calls[0].1["inputs"], prior);
            drop(state);
            let before = app
                .screen()
                .layout(&format!("label:{} graph", names[0]))
                .unwrap()
                .unwrap()
                .bounds;
            app.drag(
                &format!("label:{} weight", names[0]),
                Point::new(Points(-30.), Points(0.)),
                DragOptions::default(),
            )
            .unwrap();
            app.wait_for("Ready").unwrap();
            let after = app
                .screen()
                .layout(&format!("label:{} graph", names[0]))
                .unwrap()
                .unwrap()
                .bounds;
            assert_ne!(format!("{before:?}"), format!("{after:?}"));
            let state = shared.lock().unwrap();
            let last = state.calls.last().unwrap().1.clone();
            let mut expected = prior.clone();
            let w = expected["weights"][0].as_i64().unwrap() - 1;
            expected["weights"][0] = json!(w);
            assert_eq!(last["inputs"], expected);
            let amounts = last["amounts"].as_array().unwrap();
            let sum: u64 = amounts.iter().map(|v| v.as_u64().unwrap()).sum();
            assert_eq!(sum, 30000);
            let texts = app.screen().texts();
            for (i, name) in names.iter().enumerate() {
                let cents = amounts[i].as_u64().unwrap();
                let shown = format!("{name} {}.{:02}", cents / 100, cents % 100);
                assert!(texts.contains(&shown.as_str()), "missing {shown}: {texts:?}");
            }
            let calls = state.calls.len();
            println!("LIVE_OFFLINE_CALLBACKS {calls}");
            fs::write(
                d.join("view-offline.json"),
                json!({"inputs":expected,"amounts":amounts,"calls":calls,"texts":texts})
                    .to_string(),
            )
            .unwrap();
        }
        "revision" => {
            let prior = saved_inputs(d, "view-offline");
            {
                let state = shared.lock().unwrap();
                assert_eq!(state.calls[0].1["inputs"], prior);
            }
            revoke.store(true, Ordering::SeqCst);
            app.drag(
                &format!("label:{} weight", names[1]),
                Point::new(Points(30.), Points(0.)),
                DragOptions::default(),
            )
            .unwrap();
            app.wait_for("Update denied").unwrap();
            let state = shared.lock().unwrap();
            let last = state.calls.last().unwrap().1.clone();
            assert_eq!(last["rejected"], true);
            let calls = state.calls.len();
            drop(state);
            let texts = app.screen().texts();
            println!("LIVE_REVISION_REVOKED calls={calls} last={last}");
            fs::write(
                d.join("view-revision.json"),
                json!({"inputs":prior,"rejected":last,"calls":calls,"texts":texts}).to_string(),
            )
            .unwrap();
        }
        "reopen" | "after-failure" => {
            let prior = saved_inputs(d, "view-revision");
            {
                let state = shared.lock().unwrap();
                assert_eq!(state.calls[0].1["inputs"], prior);
                assert_eq!(state.calls.len(), 1);
            }
            if mode == "after-failure" {
                let before = app
                    .screen()
                    .layout(&format!("label:{} graph", names[1]))
                    .unwrap()
                    .unwrap()
                    .bounds;
                app.drag(
                    &format!("label:{} weight", names[1]),
                    Point::new(Points(30.), Points(0.)),
                    DragOptions::default(),
                )
                .unwrap();
                app.wait_for("Ready").unwrap();
                let after = app
                    .screen()
                    .layout(&format!("label:{} graph", names[1]))
                    .unwrap()
                    .unwrap()
                    .bounds;
                assert_ne!(format!("{before:?}"), format!("{after:?}"));
                let state = shared.lock().unwrap();
                let last = state.calls.last().unwrap().1.clone();
                let mut expected = prior.clone();
                expected["weights"][1] = json!(expected["weights"][1].as_i64().unwrap() + 1);
                assert_eq!(last["inputs"], expected);
                let amounts = last["amounts"].as_array().unwrap();
                let sum: u64 = amounts.iter().map(|v| v.as_u64().unwrap()).sum();
                assert_eq!(sum, 30000);
                let calls = state.calls.len();
                drop(state);
                let texts = app.screen().texts();
                println!("LIVE_AFTER_FAILURE_CALLBACKS {calls}");
                fs::write(
                    d.join("view-after-failure.json"),
                    json!({"inputs":expected,"amounts":amounts,"calls":calls,"texts":texts})
                        .to_string(),
                )
                .unwrap();
            } else {
                let state = shared.lock().unwrap();
                let first = state.calls[0].1.clone();
                let calls = state.calls.len();
                drop(state);
                let texts = app.screen().texts();
                println!("LIVE_REOPEN_CALLBACKS {calls} inputs={}", first["inputs"]);
                fs::write(
                    d.join("view-reopen.json"),
                    json!({"inputs":first["inputs"],"amounts":first["amounts"],"calls":calls,"texts":texts})
                        .to_string(),
                )
                .unwrap();
            }
        }
        _ => panic!("unknown view mode {mode}"),
    }
}
