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
            s.calls.push((call.name().into(), json!({"rejected":true})));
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
    let read = issue(&mut h, "view", "draft.read");
    let write = issue(&mut h, "view", "draft.write");
    let calc = issue(&mut h, "view", "split.calculate");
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
