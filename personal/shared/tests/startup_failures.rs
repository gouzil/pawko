//! Synthetic host lifecycle tests: no generated code is executed here.
use nsh_package::{build, certify, App, Contents, HostProfile, PublicKey, SecretKey};
use pawko_personal_shared::{
    exclusive::ExclusiveHost,
    policy::Scope,
    recovery::{PreparedStart, StartupOutcome, StartupState, TrustInput},
    Service, Ticket,
};
use pawko_personal_trust::{accept, open_store, StoreAccess};
use rusqlite::Connection;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
const APP: &str = "com.example.startup-recovery";
const INPUT: &str = r#"{"total":30001,"ids":["adult1","adult2","child"],"weights":[5,6,7]}"#;
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn scope(action: &str) -> Scope {
    Scope {
        user: "alice".into(),
        device: "test-device".into(),
        page: "test-page".into(),
        action: action.into(),
        task: "test-task".into(),
        resource: APP.into(),
    }
}
fn issue(h: &mut ExclusiveHost, action: &str) -> Ticket {
    let p = scope(action);
    h.execute(|s| {
        s.grant(p.clone())?;
        s.authorize(p)
    })
    .unwrap()
}
fn host(d: &Path) -> ExclusiveHost {
    let mut h = ExclusiveHost::acquire(d, "alice", "test-device").unwrap();
    h.recover().unwrap();
    h
}
fn public(d: &Path) -> PublicKey {
    PublicKey::from_base64(fs::read_to_string(d.join("root.pub")).unwrap().trim()).unwrap()
}
fn approved() -> Option<Value> {
    Some(
        serde_json::from_slice(&fs::read(env::var("PAWKO_SAFE_CAPABILITIES").unwrap()).unwrap())
            .unwrap(),
    )
}
fn input(h: &mut ExclusiveHost) -> String {
    let r = issue(h, "draft.read");
    h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap().2
}
fn activate(h: &mut ExclusiveHost, req: &str, pkg: &[u8], t: &TrustInput<'_>) -> bool {
    let q = issue(h, "draft.enqueue");
    h.execute(|s| s.enqueue(&q, APP, req).map(|_| ())).unwrap();
    let p = issue(h, "version.preview");
    h.execute(|s| s.preview_candidate(&p, APP, req, pkg, &hash(pkg), t))
        .unwrap();
    let e = issue(h, "version.enable");
    h.execute(|s| s.prepare_recovery(&e, APP, req, &hash(pkg), t))
        .unwrap();
    h.execute(|s| s.resume_recovery(&e, APP, req, &hash(pkg), t))
        .unwrap()
}
fn child(d: &Path, mode: &str) {
    let root = public(d);
    let a = approved();
    let t = TrustInput {
        directory: &d.join("trust"),
        root: &root,
        approved: &a,
        runtime: "0.11.1",
    };
    let mut h = host(d);
    let st = issue(&mut h, "version.start");
    let op = issue(&mut h, "version.open");
    let two = fs::read(d.join("v2.nshpkg")).unwrap();
    let result = h.execute(|s| s.begin_start(&st, &op, APP, &hash(&two), "attempt-v2", &t));
    if mode == "marker_fail" {
        assert!(result.is_err());
        assert!(!d.join("delivered").exists());
        return;
    }
    let prepared = result.unwrap();
    assert_eq!(prepared.package, two);
    // This marks handoff to a synthetic launcher. No NSH code is run here.
    fs::write(d.join("delivered"), b"1").unwrap();
    if mode == "unconfirmed" {
        std::process::exit(73);
    }
    let done = h.execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Failed, &t));
    if mode == "write_failure" {
        assert!(done.is_err());
        std::process::exit(74);
    }
    done.unwrap();
}
fn setup(
    d: &Path,
    source: &str,
    caps: &Value,
) -> (
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    SecretKey,
    nsh_package::Certificate,
    PublicKey,
) {
    fs::create_dir(d).unwrap();
    let root = SecretKey::generate().unwrap();
    let release = SecretKey::generate().unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cert = certify(
        &root,
        &release.public(),
        &[APP.into(), "com.example.other".into()],
        now - 60,
        now + 3600,
    );
    let make = |build_no| {
        build(
            &Contents::new(
                App {
                    id: APP.into(),
                    name: "Synthetic recovery".into(),
                    version: "1".into(),
                    build: build_no,
                },
                source,
            )
            .capabilities(caps.clone()),
            &release,
            &cert,
        )
        .unwrap()
    };
    let one = make(1);
    let two = make(2);
    let three = make(3);
    let other = build(
        &Contents::new(
            App {
                id: "com.example.other".into(),
                name: "Synthetic setup".into(),
                version: "1".into(),
                build: 1,
            },
            "setup",
        ),
        &release,
        &cert,
    )
    .unwrap();
    let mut trust =
        open_store(&d.join("trust"), StoreAccess::AuthorizedFirstInitialization).unwrap();
    trust.add_root(root.public());
    accept(
        &mut trust,
        &other,
        "",
        "com.example.other",
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(trust);
    fs::write(d.join("root.pub"), root.public().to_base64()).unwrap();
    for (n, b) in [(1, &one), (2, &two), (3, &three)] {
        fs::write(d.join(format!("v{n}.nshpkg")), b).unwrap();
    }
    drop(Service::initialize(&d.join("state.sqlite"), "alice", "test-device").unwrap());
    drop(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(d.join("authority.lock"))
            .unwrap(),
    );
    let pubkey = root.public();
    (one, two, three, release, cert, pubkey)
}
fn deny_added_permissions(
    d: &Path,
    h: &mut ExclusiveHost,
    one: &[u8],
    source: &str,
    caps: &Value,
    key: &SecretKey,
    cert: &nsh_package::Certificate,
    t: &TrustInput<'_>,
) {
    let w = issue(h, "draft.write");
    h.execute(|s| s.save_draft(&w, APP, "synthetic", "stable fixture", INPUT))
        .unwrap();
    assert!(activate(h, "baseline", one, t));
    for (kind, request) in [("network", "deny-network"), ("ledger", "deny-ledger")] {
        let mut added = caps.clone();
        if kind == "network" {
            added["network"]["hosts"] = json!(["example.invalid"]);
        } else {
            added["fs"]["read"] = json!(["/synthetic/ledger"]);
        }
        let candidate = build(
            &Contents::new(
                App {
                    id: APP.into(),
                    name: "Denied candidate".into(),
                    version: "1".into(),
                    build: 2,
                },
                source,
            )
            .capabilities(added),
            key,
            cert,
        )
        .unwrap();
        let q = issue(h, "draft.enqueue");
        h.execute(|s| s.enqueue(&q, APP, request).map(|_| ()))
            .unwrap();
        let p = issue(h, "version.preview");
        let error = h
            .execute(|s| s.preview_candidate(&p, APP, request, &candidate, &hash(&candidate), t))
            .unwrap_err();
        assert!(error.contains("capability approval mismatch"), "{error}");
        h.recover().unwrap();
        let o = issue(h, "version.open");
        assert_eq!(
            h.execute(|s| s.reopen_version(&o, APP, &hash(one), t))
                .unwrap(),
            Some(one.to_vec())
        );
        assert_eq!(input(h), INPUT);
        let db = Connection::open(d.join("state.sqlite")).unwrap();
        let count: i64 = db
            .query_row(
                "SELECT count(*) FROM candidates WHERE request=?1",
                [request],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }
}
fn scenario(base: &Path, mode: &str, source: &str, caps: &Value) -> Value {
    let d = base.join(mode);
    let (one, two, three, key, cert, pubkey) = setup(&d, source, caps);
    let approval = Some(caps.clone());
    let t = TrustInput {
        directory: &d.join("trust"),
        root: &pubkey,
        approved: &approval,
        runtime: "0.11.1",
    };
    let mut h = host(&d);
    deny_added_permissions(&d, &mut h, &one, source, caps, &key, &cert, &t);
    assert!(activate(&mut h, "upgrade", &two, &t));
    let o = issue(&mut h, "version.open");
    assert_eq!(
        h.execute(|s| s.reopen_version(&o, APP, &hash(&two), &t))
            .unwrap(),
        Some(two.clone())
    );
    // Negative control: an unrecorded simulated failure is invisible to the old verification-only path.
    assert!(h
        .execute(|s| s.reopen_version(&o, APP, &hash(&two), &t))
        .unwrap()
        .is_some());
    let _ = issue(&mut h, "ledger.read");
    h.execute(|s| s.revoke(&scope("ledger.read"))).unwrap();
    h.recover().unwrap();
    let mut old_lease = None;
    if mode == "late" {
        let st = issue(&mut h, "version.start");
        let op = issue(&mut h, "version.open");
        let prepared = h
            .execute(|s| s.begin_start(&st, &op, APP, &hash(&two), "attempt-v2", &t))
            .unwrap();
        h.execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Failed, &t))
            .unwrap();
        old_lease = Some(prepared.lease);
        drop(h);
    } else {
        drop(h);
        if mode == "write_failure" {
            let db = Connection::open(d.join("state.sqlite")).unwrap();
            db.execute_batch("CREATE TRIGGER injected_fault BEFORE UPDATE OF outcome ON startup_attempts WHEN NEW.outcome='startup_failed' BEGIN SELECT RAISE(ABORT,'synthetic fault'); END;").unwrap();
        }
        if mode == "marker_fail" {
            let db = Connection::open(d.join("state.sqlite")).unwrap();
            db.execute_batch("CREATE TRIGGER injected_marker BEFORE INSERT ON startup_attempts BEGIN SELECT RAISE(ABORT,'synthetic marker fault'); END;").unwrap();
        }
        let status = Command::new(env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "startup_failures_and_recovery",
                "--test-threads=1",
            ])
            .env("PAWKO_STARTUP_CHILD", mode)
            .env("PAWKO_STARTUP_CHILD_DIR", &d)
            .status()
            .unwrap();
        if mode == "unconfirmed" {
            assert_eq!(status.code(), Some(73));
        } else if mode == "write_failure" {
            assert_eq!(status.code(), Some(74));
        } else {
            assert!(status.success());
        }
    }
    let mut h = host(&d);
    let status = issue(&mut h, "version.status");
    let expected = match mode {
        "marker_fail" => StartupState::Eligible,
        "unconfirmed" | "write_failure" => StartupState::Unconfirmed,
        _ => StartupState::Failed,
    };
    assert_eq!(
        h.execute(|s| s.startup_state(&status, APP)).unwrap(),
        Some(expected)
    );
    assert_eq!(
        d.join("delivered").exists(),
        mode != "marker_fail" && mode != "late"
    );
    let mut tr = open_store(&d.join("trust"), StoreAccess::Existing).unwrap();
    tr.add_root(pubkey.clone());
    assert_eq!(tr.accepted_build(APP), Some(2));
    assert!(tr.verify(&one, "").is_err());
    drop(tr);
    if mode != "marker_fail" {
        for _ in 0..2 {
            let open = issue(&mut h, "version.open");
            let error = h
                .execute(|s| s.reopen_version(&open, APP, &hash(&two), &t))
                .unwrap_err();
            assert!(error.contains(if expected == StartupState::Failed {
                "startup failed"
            } else {
                "unconfirmed"
            }));
            h.recover().unwrap();
        }
        let start = issue(&mut h, "version.start");
        let open = issue(&mut h, "version.open");
        assert!(h
            .execute(|s| s.begin_start(&start, &open, APP, &hash(&two), "repeat-attempt", &t))
            .is_err());
        h.recover().unwrap();
    }
    if mode == "marker_fail" {
        assert_eq!(input(&mut h), INPUT);
    } else {
        assert!(h.execute(|s| s.authorize(scope("draft.read"))).is_err());
        h.recover().unwrap();
        let db = Connection::open_with_flags(d.join("state.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let saved: String = db.query_row("SELECT inputs FROM drafts WHERE user=?1 AND app=?2", ["alice", APP], |r| r.get(0)).unwrap();
        assert_eq!(saved, INPUT);
    }
    assert!(h.execute(|s| s.authorize(scope("ledger.read"))).is_err());
    h.recover().unwrap();
    if mode == "marker_fail" {
        return json!({"state":"eligible but platform reconciliation required","delivered":false,"official_floor":2,"input_preserved":true});
    }
    assert!(activate(&mut h, "repair", &three, &t));
    let st = issue(&mut h, "version.start");
    let op = issue(&mut h, "version.open");
    let PreparedStart { package, lease } = h
        .execute(|s| s.begin_start(&st, &op, APP, &hash(&three), "repair-attempt", &t))
        .unwrap();
    assert_eq!(package, three);
    // The fixture was tested headlessly before this harness; this is a synthetic host success receipt.
    h.execute(|s| s.finish_start(&st, &lease, StartupOutcome::Healthy, &t))
        .unwrap();
    if let Some(old) = old_lease {
        assert!(h
            .execute(|s| s.finish_start(&st, &old, StartupOutcome::Failed, &t))
            .is_err());
        h.recover().unwrap();
    }
    let op = issue(&mut h, "version.open");
    assert_eq!(
        h.execute(|s| s.reopen_version(&op, APP, &hash(&three), &t))
            .unwrap(),
        Some(three.clone())
    );
    assert_eq!(input(&mut h), INPUT);
    let e = issue(&mut h, "version.enable");
    assert!(!h
        .execute(|s| s.resume_recovery(&e, APP, "repair", &hash(&three), &t))
        .unwrap());
    let db = Connection::open(d.join("state.sqlite")).unwrap();
    let n: i64 = db
        .query_row(
            "SELECT count(*) FROM activations WHERE user='alice' AND app=?1 AND request='repair'",
            [APP],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
    json!({"state_after_restart":format!("{expected:?}"),"old_floor":2,"repair_floor":3,"input_preserved":true,"ledger_regrant":false,"repair_activations":n,"old_package_reopened":false,"late_receipt_tested":mode=="late"})
}
#[test]
#[ignore = "requires prechecked offline NSH test fixture"]
fn startup_failures_and_recovery() {
    if let Ok(mode) = env::var("PAWKO_STARTUP_CHILD") {
        child(
            Path::new(&env::var("PAWKO_STARTUP_CHILD_DIR").unwrap()),
            &mode,
        );
        return;
    }
    let base = PathBuf::from(env::var("PAWKO_STARTUP_DIR").expect("new output required"));
    fs::create_dir(&base).unwrap();
    let source = fs::read_to_string(env::var("PAWKO_SAFE_BUNDLE").unwrap()).unwrap();
    let cap: Value =
        serde_json::from_slice(&fs::read(env::var("PAWKO_SAFE_CAPABILITIES").unwrap()).unwrap())
            .unwrap();
    let results: Vec<_> = [
        "failed",
        "unconfirmed",
        "write_failure",
        "marker_fail",
        "late",
    ]
    .iter()
    .map(|m| json!({"scenario":m,"result":scenario(&base,m,&source,&cap)}))
    .collect();
    fs::write(
        base.join("summary.json"),
        serde_json::to_vec_pretty(&results).unwrap(),
    )
    .unwrap();
    println!("STARTUP_RESULTS {}", json!(results));
}
