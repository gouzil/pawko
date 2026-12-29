//! Synthetic N07 probe: two real NSH pages plus a cooperating personal host.
use nsh_core::{Point, Points};
use nsh_engine::{Bundle, EngineConfig, HostCall, HostChannel, HostSender};
use nsh_package::{App, Contents, HostProfile, SecretKey, build, certify};
use nsh_testing::{DragOptions, Headless};
use pawko_personal_shared::{
    Service, Ticket,
    conversation::{self, Request},
    exclusive::ExclusiveHost,
    page,
    policy::Scope,
    recovery::TrustInput,
};
use pawko_personal_trust::{StoreAccess, accept, open_store};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
const GOOD: &str = "com.example.n07.healthy";
const BAD: &str = "com.example.n07.limited";
const TASK_APP: &str = "com.example.n07.task";
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn scope(app: &str, view: &str, action: &str) -> Scope {
    Scope {
        user: "alice".into(),
        device: "isolated".into(),
        page: view.into(),
        action: action.into(),
        task: "n07".into(),
        resource: app.into(),
    }
}
fn issue(h: &mut ExclusiveHost, app: &str, view: &str, action: &str) -> Ticket {
    h.execute(|s| {
        let sc = scope(app, view, action);
        s.grant(sc.clone())?;
        s.authorize(sc)
    })
    .unwrap()
}
struct Tickets {
    read: Ticket,
    write: Ticket,
    calc: Ticket,
}
fn issue_view(h: &mut ExclusiveHost, app: &str, view: &str) -> Tickets {
    Tickets {
        read: issue(h, app, view, "draft.read"),
        write: issue(h, app, view, "draft.write"),
        calc: issue(h, app, view, "split.calculate"),
    }
}
struct TaskTickets {
    queue: Ticket,
    version: Ticket,
    generate: Ticket,
    read: Ticket,
}
fn issue_task(h: &mut ExclusiveHost, id: &str) -> TaskTickets {
    let mut make = |action: &str| {
        h.execute(|s| {
            let mut v = scope(TASK_APP, "task-list", action);
            v.task = id.into();
            s.grant(v.clone())?;
            s.authorize(v)
        })
        .unwrap()
    };
    TaskTickets {
        queue: make("conversation.queue"),
        version: make("version.open"),
        generate: make("conversation.generate"),
        read: make("conversation.read"),
    }
}
fn enqueue_task(h: &mut ExclusiveHost, t: &TaskTickets, id: &str, trust: &TrustInput<'_>) {
    let request = Request {
        prompt: "synthetic checklist task".into(),
        base: None,
    };
    assert!(conversation::enqueue(h, &t.queue, &t.version, TASK_APP, id, &request, trust).unwrap());
}
fn run_task(h: &mut ExclusiveHost, t: &TaskTickets, id: &str, trust: &TrustInput<'_>) {
    let mut delivered = 0;
    assert!(
        conversation::claim(h, &t.generate, &t.version, TASK_APP, id, trust, |r| {
            assert_eq!(r.prompt, "synthetic checklist task");
            delivered += 1;
            Ok(())
        })
        .unwrap()
    );
    assert_eq!(delivered, 1);
    assert!(
        !conversation::claim(h, &t.generate, &t.version, TASK_APP, id, trust, |_| panic!(
            "task repeated"
        ))
        .unwrap()
    );
    assert_eq!(
        conversation::open(h, &t.read, TASK_APP, id)
            .unwrap()
            .unwrap()
            .status,
        "chat_claimed"
    );
}
struct Shared {
    h: ExclusiveHost,
    good: Tickets,
    bad: Tickets,
    queue: Ticket,
}
fn channel(
    state: Arc<Mutex<Shared>>,
    good: bool,
    sender: Arc<Mutex<Option<HostSender>>>,
    held: Option<Arc<Mutex<Vec<HostCall>>>>,
) -> HostChannel {
    let channel = HostChannel::new();
    for method in ["pawko.split.open", "pawko.split.update"] {
        let state = state.clone();
        let sender = sender.clone();
        let held = held.clone();
        channel.handle(method, move |call: HostCall| {
            *sender.lock().unwrap() = Some(call.sender());
            if call.name() == "pawko.split.update" {
                if let Some(held) = &held {
                    held.lock().unwrap().push(call);
                    return;
                }
            }
            let bytes = serde_json::to_vec(call.data()).unwrap();
            let mut guard = state.lock().unwrap();
            let Shared {
                h, good: g, bad: b, ..
            } = &mut *guard;
            let (tickets, app) = if good { (g, GOOD) } else { (b, BAD) };
            let ids = vec!["adult1".into(), "adult2".into(), "child".into()];
            match page::dispatch_json(
                h,
                call.name(),
                call.is_post(),
                &tickets.read,
                &tickets.write,
                &tickets.calc,
                app,
                "synthetic",
                "trusted fixture",
                &ids,
                &bytes,
            ) {
                Ok(bytes) => call.resolve(serde_json::from_slice::<Value>(&bytes).unwrap()),
                Err(e) => call.reject(e),
            }
        });
    }
    channel
}
fn bundle(source: &str, caps: &str) -> Bundle {
    Bundle::source(source.into())
        .with_capabilities_json(Some(caps))
        .unwrap()
}
#[test]
#[ignore = "requires a previously built synthetic page"]
fn node_limit_isolates_personal_page() {
    exercise_limit("nodes");
}
#[test]
#[ignore = "requires a previously built synthetic page"]
fn memory_limit_isolates_personal_page() {
    exercise_limit("memory");
}
#[test]
#[ignore = "requires a previously built synthetic page"]
fn call_budget_isolates_personal_page() {
    exercise_limit("call");
}
#[test]
#[ignore = "requires a previously built synthetic page"]
fn forged_budget_error_is_not_a_trusted_signal() {
    exercise_limit("spoof");
}
#[test]
#[ignore = "requires a previously built synthetic page"]
fn trusted_exit_fences_timed_out_page() {
    exercise_limit("exit");
}
fn exercise_limit(mode: &str) {
    let job = env::var("PAWKO_N07_DIR").unwrap();
    let job = Path::new(&job);
    let source = fs::read(job.join("bundle.js")).unwrap();
    assert_eq!(
        digest(&source),
        "6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9"
    );
    let source = String::from_utf8(source).unwrap();
    let caps = fs::read_to_string(job.join("capabilities.json")).unwrap();
    assert_eq!(
        digest(caps.as_bytes()),
        "03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc"
    );
    let install = job.join("install");
    fs::create_dir(&install).unwrap();
    drop(Service::initialize(&install.join("state.sqlite"), "alice", "isolated").unwrap());
    drop(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(install.join("authority.lock"))
            .unwrap(),
    );
    let root = SecretKey::generate().unwrap();
    let release = SecretKey::generate().unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cert = certify(
        &root,
        &release.public(),
        &["com.example.n07.seed".into()],
        now - 60,
        now + 3600,
    );
    let seed = build(
        &Contents::new(
            App {
                id: "com.example.n07.seed".into(),
                name: "synthetic".into(),
                version: "1".into(),
                build: 1,
            },
            "seed",
        ),
        &release,
        &cert,
    )
    .unwrap();
    let trust_dir = install.join("trust");
    let mut store = open_store(&trust_dir, StoreAccess::AuthorizedFirstInitialization).unwrap();
    store.add_root(root.public());
    accept(
        &mut store,
        &seed,
        "",
        "com.example.n07.seed",
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(store);
    let public = root.public();
    let trust = TrustInput {
        directory: &trust_dir,
        root: &public,
        approved: &None,
        runtime: "0.11.1",
    };
    let mut h = ExclusiveHost::acquire(&install, "alice", "isolated").unwrap();
    h.recover().unwrap();
    let good = issue_view(&mut h, GOOD, "good");
    let bad = issue_view(&mut h, BAD, "bad");
    let queue = issue(&mut h, GOOD, "good", "draft.enqueue");
    let input = json!({"total":30000,"ids":["adult1","adult2","child"],"weights":[5,6,7]});
    h.execute(|s| s.save_draft(&good.write, GOOD, "good", "source", &input.to_string()))
        .unwrap();
    h.execute(|s| s.save_draft(&bad.write, BAD, "bad", "source", &input.to_string()))
        .unwrap();
    h.execute(|s| s.enqueue(&queue, GOOD, "task-one").map(|_| ()))
        .unwrap();
    if mode == "exit" {
        rusqlite::Connection::open(install.join("state.sqlite")).unwrap().execute_batch("CREATE TABLE n07_audit (id INTEGER PRIMARY KEY); CREATE TRIGGER n07_count AFTER UPDATE ON drafts BEGIN INSERT INTO n07_audit VALUES (NULL); END;").unwrap();
    }
    let mut first_task = issue_task(&mut h, "checklist-first");
    enqueue_task(&mut h, &first_task, "checklist-first", &trust);
    let state = Arc::new(Mutex::new(Shared {
        h,
        good,
        bad,
        queue,
    }));
    let good_sender = Arc::new(Mutex::new(None));
    let bad_sender = Arc::new(Mutex::new(None));
    let registry = nsh_base::registry();
    let mut cfg = EngineConfig::new(bundle(&source, &caps));
    cfg.ui_sets = vec![registry.clone()];
    cfg.host = channel(state.clone(), true, good_sender.clone(), None);
    let mut healthy = Headless::start(cfg).unwrap();
    healthy.wait_for("Ready").unwrap();
    let target = "function updateWeight(i, value) {";
    let instrumented = match mode {
        "nodes" => source.clone(),
        "memory" => {
            assert_eq!(source.matches(target).count(), 1);
            source.replacen(target, &format!("{target} if (i === 0) {{ const held = []; for (;;) held.push(new Array(100000).fill(1)); }}"), 1)
        }
        "spoof" => {
            assert_eq!(source.matches(target).count(), 1);
            source.replacen(target, &format!("{target} if (i === 0) {{ throw \"the script was interrupted: a call into JS exceeded its budget of 50 ms\\nError: interrupted\"; }}"), 1)
        }
        "exit" => {
            assert_eq!(source.matches(target).count(), 1);
            source.replacen(
                target,
                &format!("{target} if (i === 1) {{ for (;;) {{}} }}"),
                1,
            )
        }
        "call" => {
            assert_eq!(source.matches(target).count(), 1);
            source.replacen(
                target,
                &format!("{target} if (i === 0) {{ for (;;) {{}} }}"),
                1,
            )
        }
        _ => panic!("unknown test mode"),
    };
    let mut cfg = EngineConfig::new(bundle(&instrumented, &caps));
    cfg.ui_sets = vec![registry];
    let held: Arc<Mutex<Vec<HostCall>>> = Arc::new(Mutex::new(Vec::new()));
    cfg.host = channel(
        state.clone(),
        false,
        bad_sender.clone(),
        if mode == "exit" {
            Some(held.clone())
        } else {
            None
        },
    );
    match mode {
        "nodes" => cfg.limits.max_nodes = 5,
        "memory" => {
            cfg.limits.memory_bytes = 16 << 20;
            cfg.limits.call_budget = std::time::Duration::from_secs(5);
        }
        "spoof" => cfg.limits.call_budget = std::time::Duration::from_secs(5),
        "exit" => cfg.limits.call_budget = std::time::Duration::from_millis(50),
        "call" => cfg.limits.call_budget = std::time::Duration::from_millis(50),
        _ => unreachable!(),
    }
    let mut limited = Headless::start(cfg).unwrap();
    let error = if mode == "nodes" {
        limited.first_render().unwrap_err()
    } else {
        limited.wait_for("Ready").unwrap();
        if mode == "exit" {
            limited
                .drag(
                    "label:成人A weight",
                    Point::new(Points(30.), Points(0.)),
                    DragOptions::default(),
                )
                .unwrap();
            assert_eq!(
                held.lock().unwrap().len(),
                1,
                "actual HostCall held before timeout"
            );
        }
        let started = std::time::Instant::now();
        let result = limited.drag(
            if mode == "exit" {
                "label:成人B weight"
            } else {
                "label:成人A weight"
            },
            Point::new(Points(30.), Points(0.)),
            DragOptions::default(),
        );
        if mode == "exit" {
            assert!(started.elapsed() >= std::time::Duration::from_millis(40));
            assert!(started.elapsed() < std::time::Duration::from_secs(5));
        }
        result.unwrap_err()
    };
    match mode {
        "nodes" => assert!(
            error.contains("more than 5 nodes") && error.contains("stopped"),
            "unexpected failure: {error}"
        ),
        "memory" => assert!(
            error.contains("out of memory") && error.contains("16 MB") && error.contains("stopped"),
            "unexpected failure: {error}"
        ),
        "exit" => {}
        "call" | "spoof" => {
            assert!(
                error.contains("a call into JS") && error.contains("budget of 50 ms"),
                "unexpected failure: {error}"
            );
            // NSH interrupts this callback but does not automatically stop the VM.
            limited.wait_for("Ready").unwrap();
            assert!(
                !bad_sender
                    .lock()
                    .unwrap()
                    .as_ref()
                    .expect("limited call sender")
                    .is_closed()
            );
        }
        _ => unreachable!(),
    }
    println!("REAL_LIMIT mode={mode} {error}");
    let mut queued = None;
    if mode == "exit" {
        let mut request = held.lock().unwrap()[0].data().clone();
        request["weights"][1] = json!(7);
        queued = Some(request);
        let mut g = state.lock().unwrap();
        g.h.execute(|s| s.revoke(&scope(BAD, "bad", "draft.write")))
            .unwrap();
        let Shared { h, good, .. } = &mut *g;
        *good = issue_view(h, GOOD, "good");
        first_task = issue_task(h, "checklist-first");
        println!("TRUSTED_EXIT fenced before dropping view");
    }
    drop(limited);
    let sender = bad_sender
        .lock()
        .unwrap()
        .clone()
        .expect("limited page HostCall before quota stop");
    assert!(sender.is_closed());
    assert!(!sender.send("probe", json!(null)).unwrap());
    println!("LIMITED_SENDER captured and closed");
    if mode == "exit" {
        let call = held.lock().unwrap().pop().unwrap();
        let request = queued.as_ref().unwrap();
        let mut g = state.lock().unwrap();
        let Shared { h, bad, .. } = &mut *g;
        let ids = vec!["adult1".into(), "adult2".into(), "child".into()];
        for candidate in [call.data(), request] {
            let result = h
                .execute(|s| {
                    Ok(page::handle(
                        s, &bad.read, &bad.write, &bad.calc, BAD, "bad", "source", &ids, candidate,
                        true,
                    ))
                })
                .unwrap();
            assert!(result.is_err(), "held and queued callbacks must fail");
        }
        call.reject("view stopped");
        let count: i64 = rusqlite::Connection::open(install.join("state.sqlite"))
            .unwrap()
            .query_row("SELECT count(*) FROM n07_audit", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0, "no writes before or after stop");
        println!("TRUSTED_EXIT actual held and synthetic queued calls denied, writes=0");
    }
    // A distinct real NSH engine remains interactive after the first was stopped.
    healthy
        .drag(
            "label:成人A weight",
            Point::new(Points(30.), Points(0.)),
            DragOptions::default(),
        )
        .unwrap();
    healthy.wait_for("Ready").unwrap();
    {
        let mut g = state.lock().unwrap();
        let Shared { h, good, bad, .. } = &mut *g;
        let saved = h
            .execute(|s| s.open_draft(&good.read, GOOD))
            .unwrap()
            .unwrap();
        let value: Value = serde_json::from_str(&saved.2).unwrap();
        assert_ne!(value, input);
        assert_eq!(h.execute(|s| s.pending(&good.read, GOOD)).unwrap().len(), 1);
        run_task(h, &first_task, "checklist-first", &trust);
        assert_eq!(
            h.execute(|s| s.calculate(&good.calc, GOOD, 30000, 0, &[5, 6, 7]))
                .unwrap(),
            vec![8333, 10000, 11667]
        );
        if mode != "exit" {
            h.execute(|s| s.revoke(&scope(BAD, "bad", "draft.write")))
                .unwrap();
        }
        let denied = h
            .execute(|s| {
                Ok(s.save_draft(
                    &bad.write,
                    BAD,
                    "bad",
                    "source",
                    &json!({"forbidden":true}).to_string(),
                ))
            })
            .unwrap();
        assert!(denied.is_err());
        *good = issue_view(h, GOOD, "good");
    }
    healthy
        .drag(
            "label:成人B weight",
            Point::new(Points(30.), Points(0.)),
            DragOptions::default(),
        )
        .unwrap();
    healthy.wait_for("Ready").unwrap();
    {
        let mut g = state.lock().unwrap();
        let Shared {
            h,
            good,
            bad,
            queue,
        } = &mut *g;
        *queue = issue(h, GOOD, "good", "draft.enqueue");
        h.execute(|s| s.enqueue(queue, GOOD, "task-two").map(|_| ()))
            .unwrap();
        let tasks = h.execute(|s| s.pending(&good.read, GOOD)).unwrap();
        assert_eq!(tasks.len(), 2);
        let second_task = issue_task(h, "checklist-second");
        enqueue_task(h, &second_task, "checklist-second", &trust);
        run_task(h, &second_task, "checklist-second", &trust);
        let bad_read = issue(h, BAD, "bad", "draft.read");
        let saved = h
            .execute(|s| s.open_draft(&bad_read, BAD))
            .unwrap()
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(&saved.2).unwrap(), input);
        let denied = h
            .execute(|s| Ok(s.save_draft(&bad.write, BAD, "bad", "source", "{}")))
            .unwrap();
        assert!(denied.is_err());
    }
    drop(healthy);
    let sender = good_sender
        .lock()
        .unwrap()
        .clone()
        .expect("actual healthy HostCall");
    assert!(sender.is_closed());
    assert!(!sender.send("probe", json!(null)).unwrap());
    let mut g = state.lock().unwrap();
    let Shared { h, good, .. } = &mut *g;
    assert_eq!(h.execute(|s| s.pending(&good.read, GOOD)).unwrap().len(), 2);
    if mode == "exit" {
        let fresh = issue_view(h, BAD, "bad");
        let old = std::mem::replace(&mut g.bad, fresh);
        let Shared { h, bad, .. } = &mut *g;
        let ids = vec!["adult1".into(), "adult2".into(), "child".into()];
        let writes_before: i64 = rusqlite::Connection::open(install.join("state.sqlite"))
            .unwrap()
            .query_row("SELECT count(*) FROM n07_audit", [], |r| r.get(0))
            .unwrap();
        let old_result = h
            .execute(|s| {
                Ok(page::handle(
                    s,
                    &old.read,
                    &old.write,
                    &old.calc,
                    BAD,
                    "bad",
                    "source",
                    &ids,
                    queued.as_ref().unwrap(),
                    true,
                ))
            })
            .unwrap();
        assert!(
            old_result.is_err(),
            "old queued request must stay denied after reauthorization"
        );
        let saved = h
            .execute(|s| s.open_draft(&bad.read, BAD))
            .unwrap()
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(&saved.2).unwrap(), input);
        let before: i64 = rusqlite::Connection::open(install.join("state.sqlite"))
            .unwrap()
            .query_row("SELECT count(*) FROM n07_audit", [], |r| r.get(0))
            .unwrap();
        drop(g);
        let mut cfg = EngineConfig::new(bundle(&source, &caps));
        cfg.ui_sets = vec![nsh_base::registry()];
        cfg.host = channel(state.clone(), false, Arc::new(Mutex::new(None)), None);
        let mut reopened = Headless::start(cfg).unwrap();
        reopened.wait_for("Ready").unwrap();
        reopened
            .wait(std::time::Duration::from_millis(250))
            .unwrap();
        let after: i64 = rusqlite::Connection::open(install.join("state.sqlite"))
            .unwrap()
            .query_row("SELECT count(*) FROM n07_audit", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            writes_before, before,
            "old replay must not write after reauthorization"
        );
        assert_eq!(before, after, "reopen must not replay writes");
        println!("TRUSTED_EXIT reopened page, old request denied, no replay");
    }
    println!(
        "N07_LIMIT mode={mode} other real page updated, 2 queued tasks listed, 2 simulated task handoffs once, revoke denied old ticket, sender closed after host drop"
    );
}
