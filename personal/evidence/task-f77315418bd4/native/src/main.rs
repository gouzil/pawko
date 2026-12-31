use nsh_core::{Point, Points};
use nsh_engine::{EngineConfig, HostCall, HostChannel};
use nsh_testing::{DragOptions, Headless};
use pawko_personal_shared::{Service, Ticket, exclusive::ExclusiveHost, page, policy::Scope};
use serde_json::Value;
use std::{
    fs,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
const APP: &str = "com.example.test";
struct State {
    h: ExclusiveHost,
    read: Ticket,
    write: Ticket,
    calc: Ticket,
    calls: Vec<(String, Value, Value)>,
}
fn scope(action: &str) -> Scope {
    Scope {
        user: "alice".into(),
        device: "isolated".into(),
        page: "split".into(),
        action: action.into(),
        task: "test".into(),
        resource: APP.into(),
    }
}
fn issue(h: &mut ExclusiveHost, action: &str) -> Ticket {
    h.execute(|s| {
        let v = scope(action);
        s.grant(v.clone())?;
        s.authorize(v)
    })
    .unwrap()
}
fn session(path: &Path) -> State {
    let mut h = ExclusiveHost::acquire(path, "alice", "isolated").unwrap();
    h.recover().unwrap();
    let read = issue(&mut h, "draft.read");
    let write = issue(&mut h, "draft.write");
    let calc = issue(&mut h, "split.calculate");
    State {
        h,
        read,
        write,
        calc,
        calls: vec![],
    }
}
fn answer(state: Arc<Mutex<State>>, call: HostCall) {
    let mut s = state.lock().unwrap();
    let input = call.data().clone();
    let raw = serde_json::to_vec(&input).unwrap();
    let State {
        h,
        read,
        write,
        calc,
        ..
    } = &mut *s;
    let ids = ["alice".into(), "bob".into(), "child".into()];
    let result = page::dispatch_json(
        h,
        call.name(),
        call.is_post(),
        read,
        write,
        calc,
        APP,
        "Synthetic",
        "trusted test",
        &ids,
        &raw,
    );
    match result {
        Ok(b) => {
            let response: Value = serde_json::from_slice(&b).unwrap();
            s.calls
                .push((call.name().to_owned(), input, response.clone()));
            call.resolve(response)
        }
        Err(e) => {
            s.calls.push((
                call.name().to_owned(),
                input,
                serde_json::json!({"rejected":true}),
            ));
            call.reject(e)
        }
    }
}
fn channel(state: Arc<Mutex<State>>, revoke_inflight: Arc<AtomicBool>) -> HostChannel {
    let c = HostChannel::new();
    for name in ["pawko.split.open", "pawko.split.update"] {
        let s = state.clone();
        let gate = revoke_inflight.clone();
        c.handle(name, move |call| {
            if call.name() == "pawko.split.update" && gate.swap(false, Ordering::SeqCst) {
                let s = s.clone();
                thread::spawn(move || {
                    let other = s.clone();
                    thread::spawn(move || {
                        let mut state = other.lock().unwrap();
                        state
                            .h
                            .execute(|s| s.revoke(&scope("draft.write")))
                            .unwrap();
                    })
                    .join()
                    .unwrap();
                    answer(s, call);
                });
            } else {
                answer(s.clone(), call)
            }
        });
    }
    c
}
fn app(src: &Path, state: Arc<Mutex<State>>, gate: Arc<AtomicBool>) -> Headless {
    let sets = vec![nsh_base::registry()];
    let bundle = nsh_testing::compile_tsx(src, &sets).unwrap();
    let mut cfg = EngineConfig::new(bundle);
    cfg.ui_sets = sets;
    cfg.host = channel(state, gate);
    let mut a = Headless::start(cfg).unwrap();
    a.wait_for("Ready").unwrap();
    a
}
fn main() {
    let base = std::env::var("PAWKO_PROBE_DIR").unwrap();
    let base = Path::new(&base);
    fs::create_dir(base).unwrap();
    drop(Service::initialize(&base.join("state.sqlite"), "alice", "isolated").unwrap());
    fs::write(base.join("authority.lock"), b"").unwrap();
    let src = std::env::var("PAWKO_PAGE_SOURCE").unwrap();
    let state = Arc::new(Mutex::new(session(base)));
    let gate = Arc::new(AtomicBool::new(false));
    let mut a = app(Path::new(&src), state.clone(), gate.clone());
    let before = a
        .screen()
        .layout("label:Alice graph")
        .unwrap()
        .unwrap()
        .bounds;
    for (name, x, expected) in [
        ("Alice", -150., [6000, 12000, 12000]),
        ("Bob", -150., [7500, 7500, 15000]),
        ("Child", -80., [8824, 8823, 12353]),
    ] {
        let label = format!("label:{name} graph");
        let prior = a.screen().layout(&label).unwrap().unwrap().bounds;
        a.drag(
            &format!("label:{name} weight"),
            Point::new(Points(x), Points(0.)),
            DragOptions::default(),
        )
        .unwrap();
        a.wait_for("Ready").unwrap();
        let next = a.screen().layout(&label).unwrap().unwrap().bounds;
        assert_ne!(format!("{prior:?}"), format!("{next:?}"));
        let texts = a.screen().texts();
        for (person, cents) in ["Alice", "Bob", "Child"].iter().zip(expected) {
            let label = format!("{person} {}.{:02}", cents / 100, cents % 100);
            assert!(
                texts.contains(&label.as_str()),
                "missing rendered {label}: {texts:?}"
            );
        }
        let s = state.lock().unwrap();
        let amounts = s.calls.last().unwrap().2["amounts"].as_array().unwrap();
        assert_eq!(
            amounts.iter().map(|v| v.as_u64().unwrap()).sum::<u64>(),
            30000
        );
        assert_eq!(
            amounts
                .iter()
                .map(|v| v.as_u64().unwrap())
                .collect::<Vec<_>>(),
            expected
        );
        println!("AFTER {name} {texts:?}; GRAPH {prior:?} -> {next:?}");
    }
    let after = a
        .screen()
        .layout("label:Alice graph")
        .unwrap()
        .unwrap()
        .bounds;
    println!("GRAPH before={before:?} after={after:?}");
    assert_ne!(format!("{before:?}"), format!("{after:?}"));
    let saved = {
        let s = state.lock().unwrap();
        println!(
            "CALLS count={} updates={}",
            s.calls.len(),
            s.calls
                .iter()
                .filter(|c| c.0 == "pawko.split.update")
                .count()
        );
        assert!(s.calls.len() >= 4);
        let v = s.calls.last().unwrap().2.clone();
        assert_eq!(
            v["amounts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap())
                .sum::<u64>(),
            30000
        );
        v
    };
    drop(a);
    drop(state);
    let state = Arc::new(Mutex::new(session(base)));
    let gate = Arc::new(AtomicBool::new(false));
    let mut a = app(Path::new(&src), state.clone(), gate.clone());
    {
        let s = state.lock().unwrap();
        assert_eq!(s.calls[0].2["inputs"], saved["inputs"]);
        println!("REOPEN {:?}", s.calls[0].2);
    }
    gate.store(true, Ordering::SeqCst);
    a.drag(
        "label:Alice weight",
        Point::new(Points(80.), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    a.wait_for("Update denied").unwrap();
    {
        let s = state.lock().unwrap();
        assert_eq!(s.calls.last().unwrap().2["rejected"], true);
        println!("INFLIGHT callback held then other thread revoked; rejected");
    }
    drop(a);
    drop(state);
    let mut h = session(base);
    let expected = saved["inputs"].clone();
    let stored =
        h.h.execute(|s| s.open_draft(&h.read, APP))
            .unwrap()
            .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&stored.2).unwrap(), expected);
    println!("REVOKED input unchanged");
}
