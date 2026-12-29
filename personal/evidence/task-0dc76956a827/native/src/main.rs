use nsh_core::{Point, Points};
use nsh_engine::{Bundle, EngineConfig, HostCall, HostChannel};
use nsh_package::{App, Contents, HostProfile, PublicKey, SecretKey, build, certify};
use nsh_testing::{DragOptions, Headless};
use pawko_personal_shared::recovery::{StartupLease, StartupOutcome, TrustInput};
use pawko_personal_shared::{Service, Ticket, exclusive::ExclusiveHost, page, policy::Scope};
use pawko_personal_trust::{StoreAccess, accept, open_store, verify};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{
    fs,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
const APP: &str = "com.example.pawko.planexperiment";
const EXPECTED_SOURCE: &str = "ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa";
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
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn trust_input<'a>(path: &'a Path, root: &'a PublicKey, caps: &'a Option<Value>) -> TrustInput<'a> {
    TrustInput {
        directory: path,
        root,
        approved: caps,
        runtime: "0.11.1",
    }
}
fn setup(path: &Path, pkg: &[u8], root: &PublicKey, caps: &Option<Value>) {
    fs::create_dir(path).unwrap();
    drop(Service::initialize(&path.join("state.sqlite"), "alice", "isolated").unwrap());
    fs::write(path.join("authority.lock"), b"").unwrap();
    // A throwaway unrelated test identity initializes the official store, not the candidate floor.
    let r = SecretKey::generate().unwrap();
    let k = SecretKey::generate().unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cert = certify(
        &r,
        &k.public(),
        &["com.example.bootstrap".into()],
        now - 60,
        now + 3600,
    );
    let seed = build(
        &Contents::new(
            App {
                id: "com.example.bootstrap".into(),
                name: "Synthetic".into(),
                version: "1".into(),
                build: 1,
            },
            "",
        ),
        &k,
        &cert,
    )
    .unwrap();
    let mut tr = open_store(
        &path.join("trust"),
        StoreAccess::AuthorizedFirstInitialization,
    )
    .unwrap();
    tr.add_root(r.public());
    accept(
        &mut tr,
        &seed,
        "",
        "com.example.bootstrap",
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(tr);
    let mut state = session(path);
    let d = serde_json::json!({"total":30000,"ids":["alice","bob","child"],"weights":[10,10,10]});
    state
        .h
        .execute(|s| {
            s.save_draft(
                &state.write,
                APP,
                "Synthetic",
                "approved source",
                &d.to_string(),
            )
        })
        .unwrap();
    let q = issue(&mut state.h, "draft.enqueue");
    state
        .h
        .execute(|s| s.enqueue(&q, APP, "install").map(|_| ()))
        .unwrap();
    let trust_path = path.join("trust");
    let t = trust_input(&trust_path, root, caps);
    let preview = issue(&mut state.h, "version.preview");
    assert!(
        state
            .h
            .execute(|s| s.preview_candidate(&preview, APP, "install", pkg, "wrong", &t))
            .is_err()
    );
    state.h.recover().unwrap();
    let preview = issue(&mut state.h, "version.preview");
    let mut tampered = pkg.to_vec();
    let last = tampered.len() - 1;
    tampered[last] ^= 1;
    assert!(
        state
            .h
            .execute(|s| s.preview_candidate(
                &preview,
                APP,
                "install",
                &tampered,
                &digest(&tampered),
                &t
            ))
            .is_err()
    );
    println!("TAMPERED signed package and wrong attestation rejected");
    state.h.recover().unwrap();
    let preview = issue(&mut state.h, "version.preview");
    state
        .h
        .execute(|s| s.preview_candidate(&preview, APP, "install", pkg, &digest(pkg), &t))
        .unwrap();
    let enable = issue(&mut state.h, "version.enable");
    state
        .h
        .execute(|s| s.prepare_recovery(&enable, APP, "install", &digest(pkg), &t))
        .unwrap();
    assert!(
        state
            .h
            .execute(|s| s.resume_recovery(&enable, APP, "install", &digest(pkg), &t))
            .unwrap()
    );
}
fn start(
    state: &mut State,
    path: &Path,
    pkg: &[u8],
    root: &PublicKey,
    caps: &Option<Value>,
    attempt: &str,
) -> (Bundle, Ticket, StartupLease) {
    let t = trust_input(path, root, caps);
    let st = issue(&mut state.h, "version.start");
    let op = issue(&mut state.h, "version.open");
    let prepared = state
        .h
        .execute(|s| s.begin_start(&st, &op, APP, &digest(pkg), attempt, &t))
        .unwrap();
    assert_eq!(prepared.package, pkg);
    let mut tr = open_store(path, StoreAccess::Existing).unwrap();
    tr.add_root(root.clone());
    let p = verify(
        &tr,
        &prepared.package,
        "",
        APP,
        &HostProfile::new("0.11.1"),
        caps,
    )
    .unwrap();
    let built = fs::read(std::env::var("PAWKO_EXPECTED_BUNDLE").unwrap()).unwrap();
    let require_same = |candidate: &[u8]| -> Result<(), &'static str> {
        if digest(candidate) != EXPECTED_SOURCE || candidate != p.source.as_bytes() {
            return Err("verified source differs from attested build");
        }
        Ok(())
    };
    let mut wrong = built.clone();
    wrong.push(b' ');
    assert!(
        require_same(&wrong).is_err(),
        "altered content must not be executed"
    );
    require_same(&built).unwrap();
    println!("VERIFIED source matches attested build; mismatch rejected");
    let captext = serde_json::to_string(caps.as_ref().unwrap()).unwrap();
    let bundle = Bundle::source(p.source)
        .with_capabilities_json(Some(&captext))
        .unwrap();
    state.read = issue(&mut state.h, "draft.read");
    state.write = issue(&mut state.h, "draft.write");
    state.calc = issue(&mut state.h, "split.calculate");
    (bundle, st, prepared.lease)
}
fn app(bundle: Bundle, state: Arc<Mutex<State>>, gate: Arc<AtomicBool>) -> Headless {
    let mut cfg = EngineConfig::new(bundle);
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.host = channel(state, gate);
    let mut a = Headless::start(cfg).unwrap();
    a.wait_for("Ready").unwrap();
    a
}
fn main() {
    let base = std::env::var("PAWKO_PROBE_DIR").unwrap();
    let base = Path::new(&base);
    let pkg = fs::read(std::env::var("PAWKO_PACKAGE").unwrap()).unwrap();
    let root = PublicKey::from_base64(
        fs::read_to_string(std::env::var("PAWKO_ROOT").unwrap())
            .unwrap()
            .trim(),
    )
    .unwrap();
    let caps: Option<Value> = Some(
        serde_json::from_slice(&fs::read(std::env::var("PAWKO_CAPS").unwrap()).unwrap()).unwrap(),
    );
    let trust_dir = base.join("trust");
    let mode = std::env::var("PAWKO_PROBE_MODE").unwrap_or_default();
    if mode == "reopen" {
        let mut reopened = session(base);
        let enable = issue(&mut reopened.h, "version.enable");
        let t = trust_input(&trust_dir, &root, &caps);
        assert!(
            !reopened
                .h
                .execute(|s| s.resume_recovery(&enable, APP, "install", &digest(&pkg), &t))
                .unwrap()
        );
        let (bundle, st, lease) = start(
            &mut reopened,
            &trust_dir,
            &pkg,
            &root,
            &caps,
            "child-reopen",
        );
        let state = Arc::new(Mutex::new(reopened));
        let view = app(bundle, state.clone(), Arc::new(AtomicBool::new(false)));
        {
            let mut s = state.lock().unwrap();
            assert_eq!(
                s.calls[0].2["inputs"]["weights"],
                serde_json::json!([5, 5, 7])
            );
            s.h.execute(|s| s.finish_start(&st, &lease, StartupOutcome::Healthy, &t))
                .unwrap();
        }
        println!("CHILD REOPEN verified original input and no duplicate activation");
        drop(view);
        return;
    }
    setup(base, &pkg, &root, &caps);
    let mut first = session(base);
    let (bundle, start_ticket, lease) =
        start(&mut first, &trust_dir, &pkg, &root, &caps, "first-view");
    let state = Arc::new(Mutex::new(first));
    let gate = Arc::new(AtomicBool::new(false));
    let mut a = app(bundle, state.clone(), gate.clone());
    if mode == "unconfirmed" {
        println!("CHILD ready then exits without receipt");
        std::process::exit(73);
    }
    {
        let mut s = state.lock().unwrap();
        let t = trust_input(&trust_dir, &root, &caps);
        s.h.execute(|h| h.finish_start(&start_ticket, &lease, StartupOutcome::Healthy, &t))
            .unwrap();
    }
    println!("START health acknowledged after real Ready");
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
    let mut stale = session(base);
    let late = issue(&mut stale.h, "version.start");
    let t = trust_input(&trust_dir, &root, &caps);
    assert!(
        stale
            .h
            .execute(|s| s.finish_start(&late, &lease, StartupOutcome::Healthy, &t))
            .is_err()
    );
    println!("LATE receipt rejected after session changed");
    drop(stale);
    let mut next = session(base);
    let (bundle, st2, lease2) = start(&mut next, &trust_dir, &pkg, &root, &caps, "second-view");
    let state = Arc::new(Mutex::new(next));
    let gate = Arc::new(AtomicBool::new(false));
    let mut a = app(bundle, state.clone(), gate.clone());
    {
        let mut s = state.lock().unwrap();
        let t = trust_input(&trust_dir, &root, &caps);
        s.h.execute(|h| h.finish_start(&st2, &lease2, StartupOutcome::Healthy, &t))
            .unwrap();
    }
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
    drop(h);
    let exe = std::env::current_exe().unwrap();
    let child = std::process::Command::new(&exe)
        .env("PAWKO_PROBE_MODE", "reopen")
        .status()
        .unwrap();
    assert!(child.success());
    let missing = base.parent().unwrap().join("unconfirmed-install");
    let child = std::process::Command::new(&exe)
        .env("PAWKO_PROBE_MODE", "unconfirmed")
        .env("PAWKO_PROBE_DIR", &missing)
        .status()
        .unwrap();
    assert_eq!(child.code(), Some(73));
    let mut absent = ExclusiveHost::acquire(&missing, "alice", "isolated").unwrap();
    absent.recover().unwrap();
    let st = issue(&mut absent, "version.start");
    let op = issue(&mut absent, "version.open");
    let missing_trust = missing.join("trust");
    let t = trust_input(&missing_trust, &root, &caps);
    assert!(
        absent
            .execute(|s| s.begin_start(&st, &op, APP, &digest(&pkg), "must-not-retry", &t))
            .is_err()
    );
    absent.recover().unwrap();
    let late = issue(&mut absent, "version.start");
    assert!(
        absent
            .execute(|s| s.finish_start(&late, &lease, StartupOutcome::Healthy, &t))
            .is_err()
    );
    absent.recover().unwrap();
    let st = issue(&mut absent, "version.start");
    let op = issue(&mut absent, "version.open");
    assert!(
        absent
            .execute(|s| s.begin_start(&st, &op, APP, &digest(&pkg), "still-blocked", &t))
            .is_err()
    );
    println!("UNCONFIRMED restart and stale receipt refused without replay");
}
