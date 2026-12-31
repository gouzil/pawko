//! Synthetic committed SQLite fixture. This does not exercise the activation transaction.
use nsh_core::{Point, Points};
use nsh_engine::{Bundle, EngineConfig, HostCall, HostChannel};
use nsh_package::{App, Contents, HostProfile, SecretKey, build, certify};
use nsh_testing::{DragOptions, Headless};
use pawko_personal_shared::{
    Service, Ticket,
    exclusive::ExclusiveHost,
    page,
    policy::Scope,
    recovery::{StartupOutcome, TrustInput},
};
use pawko_personal_trust::{StoreAccess, accept, open_store, verify};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
const APP: &str = "com.example.n07.healthy";
const REQ: &str = "offline-revision";
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn scope(action: &str, page: &str, task: &str) -> Scope {
    Scope {
        user: "alice".into(),
        device: "isolated".into(),
        page: page.into(),
        action: action.into(),
        task: task.into(),
        resource: APP.into(),
    }
}
fn issue(h: &mut ExclusiveHost, action: &str, page: &str, task: &str) -> Ticket {
    h.execute(|s| {
        let p = scope(action, page, task);
        s.grant(p.clone())?;
        s.authorize(p)
    })
    .unwrap()
}
#[cfg(feature = "experimental")]
struct FileHead(PathBuf);
#[cfg(feature = "experimental")]
impl pawko_personal_shared::experimental_activation::ActivationHead for FileHead {
    fn read(
        &self,
        user: &str,
        device: &str,
        install: &str,
    ) -> Result<(u64, [u8; 32], Vec<u8>), String> {
        let pointer: Value = serde_json::from_slice(
            &fs::read(self.0.join("head.json")).map_err(|_| "head unavailable")?,
        )
        .map_err(|_| "bad head")?;
        let version = pointer["version"].as_u64().ok_or("version missing")?;
        let digest: [u8; 32] =
            serde_json::from_value(pointer["digest"].clone()).map_err(|_| "digest missing")?;
        let raw = fs::read(self.0.join(format!("record-{}", hash(&digest))))
            .map_err(|_| "record unavailable")?;
        let v: Value = serde_json::from_slice(&raw).map_err(|_| "bad record")?;
        if v["user"] != user || v["device"] != device || v["installation"] != install {
            return Err("scope mismatch".into());
        }
        Ok((version, digest, raw))
    }
    fn read_record(
        &self,
        user: &str,
        device: &str,
        install: &str,
        digest: &str,
    ) -> Result<Vec<u8>, String> {
        if digest.len() != 64 {
            return Err("bad digest".into());
        }
        let mut digest_bytes = [0u8; 32];
        for (i, byte) in digest_bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&digest[i * 2..i * 2 + 2], 16).map_err(|_| "bad digest")?;
        }
        let raw = fs::read(self.0.join(format!("record-{}", hash(&digest_bytes))))
            .map_err(|_| "record unavailable")?;
        let v: Value = serde_json::from_slice(&raw).map_err(|_| "bad record")?;
        if hash(&raw) != digest
            || v["user"] != user
            || v["device"] != device
            || v["installation"] != install
        {
            return Err("scope mismatch".into());
        }
        Ok(raw)
    }
}
fn stage_head(dir: &Path, raw: &[u8]) {
    let v: Value = serde_json::from_slice(raw).unwrap();
    let digest: [u8; 32] = Sha256::digest(raw).into();
    fs::write(dir.join(format!("record-{}", hash(&digest))), raw).unwrap();
    fs::write(
        dir.join("head.json"),
        serde_json::to_vec(&json!({"version":v["version"],"digest":digest})).unwrap(),
    )
    .unwrap();
}

fn host(dir: &Path) -> ExclusiveHost {
    let mut h = ExclusiveHost::acquire(dir, "alice", "isolated").unwrap();
    h.recover().unwrap();
    h
}
#[test]
fn committed_fixture_blocks_pending_and_reopens_confirmed() {
    let dir = PathBuf::from(std::env::var("PAWKO_AFF_JOB").unwrap());
    fs::create_dir(&dir).unwrap();
    let install = dir.join("install");
    fs::create_dir(&install).unwrap();
    drop(Service::initialize(&install.join("state.sqlite"), "alice", "isolated").unwrap());
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(install.join("authority.lock"))
        .unwrap();
    let root = SecretKey::generate().unwrap();
    let release = SecretKey::generate().unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    println!(
        "TEST_CERT now={now} not_before={} not_after={}",
        now - 60,
        now + 3600
    );
    let cert = certify(
        &root,
        &release.public(),
        &[APP.into(), "com.example.n08.bootstrap".into()],
        now - 60,
        now + 3600,
    );
    let fixture = Path::new("/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161");
    let source1 = fs::read_to_string(fixture.join("bundle-1.js")).unwrap();
    let source2 = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../task-3e584a018c3b/observed/generated-bundle.js"),
    )
    .unwrap();
    let caps: Value =
        serde_json::from_slice(&fs::read(fixture.join("capabilities.json")).unwrap()).unwrap();
    let make = |n: u64, src: &str| {
        build(
            &Contents::new(
                App {
                    id: APP.into(),
                    name: "Synthetic".into(),
                    version: n.to_string(),
                    build: n,
                },
                src,
            )
            .capabilities(caps.clone()),
            &release,
            &cert,
        )
        .unwrap()
    };
    let one = make(1, &source1);
    let two = make(2, &source2);
    let public = root.public();
    let approved = Some(caps.clone());
    let td = install.join("trust");
    let mut tr = open_store(&td, StoreAccess::AuthorizedFirstInitialization).unwrap();
    tr.add_root(public.clone());
    let bootstrap = build(
        &Contents::new(
            App {
                id: "com.example.n08.bootstrap".into(),
                name: "bootstrap".into(),
                version: "1".into(),
                build: 1,
            },
            "seed",
        ),
        &release,
        &cert,
    )
    .unwrap();
    accept(
        &mut tr,
        &bootstrap,
        "",
        "com.example.n08.bootstrap",
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(tr);
    let t = TrustInput {
        directory: &td,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut h = host(&install);
    let w = issue(&mut h, "draft.write", "good", "base");
    let q = issue(&mut h, "draft.enqueue", "good", "base");
    let p = issue(&mut h, "version.preview", "good", "base");
    let e = issue(&mut h, "version.enable", "good", "base");
    let input =
        json!({"total":30000,"ids":["adult1","adult2","child"],"weights":[5,6,7]}).to_string();
    h.execute(|s| s.save_draft(&w, APP, "Local title", "synthetic", &input))
        .unwrap();
    h.execute(|s| s.enqueue(&q, APP, "base")).unwrap();
    h.execute(|s| s.preview_candidate(&p, APP, "base", &one, &hash(&one), &t))
        .unwrap();
    h.execute(|s| s.prepare_recovery(&e, APP, "base", &hash(&one), &t))
        .unwrap();
    assert!(
        h.execute(|s| s.resume_recovery(&e, APP, "base", &hash(&one), &t))
            .unwrap()
    );
    let o = issue(&mut h, "version.open", "good", "base");
    assert_eq!(
        h.execute(|s| s.reopen_version(&o, APP, &hash(&one), &t))
            .unwrap()
            .unwrap(),
        one
    );
    println!("NORMAL_VERSION_REOPEN verified");
    drop(h);
    let mut tr = open_store(&td, StoreAccess::Existing).unwrap();
    tr.add_root(public.clone());
    let verified = verify(&tr, &two, "", APP, &HostProfile::new("0.11.1"), &approved).unwrap();
    accept(
        &mut tr,
        &two,
        "",
        APP,
        &HostProfile::new("0.11.1"),
        &approved,
    )
    .unwrap();
    drop(tr);
    let original = format!(
        "{{\"base\":{{\"build\":1,\"sha256\":\"{}\"}},\"kind\":\"personal.conversation.v1\",\"prompt\":\"synthetic\"}}",
        hash(&one)
    );
    let request_hash = hash(original.as_bytes());
    let slot = hash(
        format!(
            "{}\0{}",
            install.canonicalize().unwrap().display(),
            public.to_base64()
        )
        .as_bytes(),
    );
    let pkg_hash = hash(&two);
    let operation = hash(
        format!(
            "personal-activation.v1\0{}\0alice\0{}\0{}\0{}\0{}",
            slot, APP, REQ, request_hash, pkg_hash
        )
        .as_bytes(),
    );
    let pending = json!({"version":3,"domain":"personal-build.v1","installation":slot,"user":"alice","device":"isolated","authorization_page":"build","app":APP,"request":REQ,"request_digest":request_hash,"base_digest":hash(&one),"base_build":1,"target_build":2,"output_digest":hash(verified.source.as_bytes()),"capabilities_digest":hash(caps.to_string().as_bytes()),"package_digest":pkg_hash,"phase":"activation_pending","operation":operation,"pending_digest":null});
    let pending_bytes = serde_json::to_vec(&pending).unwrap();
    let mut confirmed = pending.clone();
    confirmed["version"] = json!(4);
    confirmed["phase"] = json!("confirmed");
    confirmed["pending_digest"] = json!(hash(&pending_bytes));
    let mut db = Connection::open(install.join("state.sqlite")).unwrap();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO requests VALUES ('alice',?1,?2,?3,?4,'enabled')",
        params![APP, REQ, original, request_hash],
    )
    .unwrap();
    tx.execute(
        "INSERT INTO candidates VALUES ('alice',?1,?2,?3,?4,2)",
        params![APP, REQ, two, verified.sha256],
    )
    .unwrap();
    tx.execute(
        "INSERT INTO activations VALUES ('alice',?1,?2,?3,2)",
        params![APP, REQ, verified.sha256],
    )
    .unwrap();
    tx.execute("UPDATE current_versions SET request=?1,package=?2,identity=?3,build=2 WHERE user='alice' AND app=?4",params![REQ,two,verified.sha256,APP]).unwrap();
    tx.execute_batch("CREATE TABLE experimental_activations (user TEXT NOT NULL,app TEXT NOT NULL,request TEXT NOT NULL,operation TEXT NOT NULL,pending_digest TEXT NOT NULL,package_digest TEXT NOT NULL,identity TEXT NOT NULL,build INTEGER NOT NULL,PRIMARY KEY(user,app,request),UNIQUE(user,app,operation))").unwrap();
    tx.execute(
        "INSERT INTO experimental_activations VALUES ('alice',?1,?2,?3,?4,?5,?6,2)",
        params![
            APP,
            REQ,
            operation,
            hash(&pending_bytes),
            pkg_hash,
            verified.sha256
        ],
    )
    .unwrap();
    tx.commit().unwrap();
    drop(db);
    let headpath = dir.join("independent-head");
    fs::create_dir(&headpath).unwrap();
    stage_head(&headpath, &pending_bytes);
    let mut h = host(&install);
    let o = issue(&mut h, "version.open", "build", REQ);
    let st = issue(&mut h, "version.start", "build", REQ);
    let err = h
        .execute(|s| Ok(s.reopen_version(&o, APP, &pkg_hash, &t)))
        .unwrap()
        .unwrap_err();
    assert_eq!(err, "protected reopen required");
    let err = h
        .execute(|s| Ok(s.begin_start(&st, &o, APP, &pkg_hash, "ordinary", &t)))
        .unwrap()
        .err()
        .unwrap();
    assert_eq!(err, "protected reopen required");
    let db = Connection::open(install.join("state.sqlite")).unwrap();
    db.execute(
        "UPDATE requests SET source=?1,digest=?2 WHERE user='alice' AND app=?3 AND request=?4",
        params!["ordinary", hash(b"ordinary"), APP, REQ],
    )
    .unwrap();
    drop(db);
    assert_eq!(
        h.execute(|s| Ok(s.reopen_version(&o, APP, &pkg_hash, &t)))
            .unwrap()
            .unwrap_err(),
        "protected reopen required"
    );
    let db = Connection::open(install.join("state.sqlite")).unwrap();
    db.execute(
        "UPDATE requests SET source=?1,digest=?2 WHERE user='alice' AND app=?3 AND request=?4",
        params![original, request_hash, APP, REQ],
    )
    .unwrap();
    drop(db);
    println!("DEFAULT_DENIES_PENDING actual committed fixture and changed request");
    #[cfg(not(feature = "experimental"))]
    {
        stage_head(&headpath, &serde_json::to_vec(&confirmed).unwrap());
        assert_eq!(
            h.execute(|s| Ok(s.reopen_version(&o, APP, &pkg_hash, &t)))
                .unwrap()
                .unwrap_err(),
            "protected reopen required"
        );
        assert!(
            h.execute(|s| Ok(s.begin_start(&st, &o, APP, &pkg_hash, "default-confirmed", &t)))
                .unwrap()
                .is_err()
        );
        println!("DEFAULT_DENIES_CONFIRMED");
    }
    #[cfg(feature = "experimental")]
    {
        let head = FileHead(headpath.clone());
        assert!(
            h.reopen_experimental(&o, APP, &pkg_hash, &t, &head)
                .is_err()
        );
        h.recover().unwrap();
        let o = issue(&mut h, "version.open", "build", REQ);
        let st = issue(&mut h, "version.start", "build", REQ);
        assert!(
            h.begin_start_experimental(&st, &o, APP, &pkg_hash, "pending", &t, &head)
                .is_err()
        );
        h.recover().unwrap();
        println!("EXPERIMENT_DENIES_PENDING no page started");
        stage_head(&headpath, &serde_json::to_vec(&confirmed).unwrap());
        let o = issue(&mut h, "version.open", "build", REQ);
        let st = issue(&mut h, "version.start", "build", REQ);
        assert_eq!(
            h.execute(|s| Ok(s.reopen_version(&o, APP, &pkg_hash, &t)))
                .unwrap()
                .unwrap_err(),
            "protected reopen required"
        );
        assert!(
            h.execute(|s| Ok(s.begin_start(&st, &o, APP, &pkg_hash, "default-confirmed", &t)))
                .unwrap()
                .is_err()
        );
        let mut mismatch = confirmed.clone();
        mismatch["output_digest"] = json!("wrong");
        stage_head(&headpath, &serde_json::to_vec(&mismatch).unwrap());
        assert!(
            h.reopen_experimental(&o, APP, &pkg_hash, &t, &head)
                .is_err()
        );
        h.recover().unwrap();
        let o = issue(&mut h, "version.open", "build", REQ);
        let st = issue(&mut h, "version.start", "build", REQ);
        assert!(
            h.begin_start_experimental(&st, &o, APP, &pkg_hash, "mismatch", &t, &head)
                .is_err()
        );
        h.recover().unwrap();
        stage_head(&headpath, &serde_json::to_vec(&confirmed).unwrap());
        let o = issue(&mut h, "version.open", "build", REQ);
        assert!(
            h.reopen_experimental(&o, APP, "wrong-digest", &t, &head)
                .is_err()
        );
        h.recover().unwrap();
        let o = issue(&mut h, "version.open", "build", REQ);
        let missing = FileHead(dir.join("missing-head"));
        assert!(
            h.reopen_experimental(&o, APP, &pkg_hash, &t, &missing)
                .is_err()
        );
        h.recover().unwrap();
        let db = Connection::open(install.join("state.sqlite")).unwrap();
        db.execute("UPDATE experimental_activations SET pending_digest='wrong' WHERE user='alice' AND app=?1 AND request=?2",params![APP,REQ]).unwrap();
        drop(db);
        let o = issue(&mut h, "version.open", "build", REQ);
        assert!(
            h.reopen_experimental(&o, APP, &pkg_hash, &t, &head)
                .is_err()
        );
        h.recover().unwrap();
        let db = Connection::open(install.join("state.sqlite")).unwrap();
        db.execute("UPDATE experimental_activations SET pending_digest=?1 WHERE user='alice' AND app=?2 AND request=?3",params![hash(&pending_bytes),APP,REQ]).unwrap();
        drop(db);
        let o = issue(&mut h, "version.open", "build", REQ);
        h.execute(|s| s.revoke(&scope("version.open", "build", REQ)))
            .unwrap();
        assert!(
            h.reopen_experimental(&o, APP, &pkg_hash, &t, &head)
                .is_err()
        );
        h.recover().unwrap();
        let o = issue(&mut h, "version.open", "build", REQ);
        let st = issue(&mut h, "version.start", "build", REQ);
        let db = Connection::open(install.join("state.sqlite")).unwrap();
        let attempts: i64 = db.query_row("SELECT count(*) FROM startup_attempts WHERE user='alice' AND app=?1 AND request=?2", params![APP,REQ], |r| r.get(0)).unwrap();
        assert_eq!(attempts, 0);
        drop(db);
        println!(
            "CONFIRMED_DEFAULT_DENIED missing/mismatched head, operation marker, package and revoked ticket denied; failed starts=0"
        );
        assert_eq!(
            h.reopen_experimental(&o, APP, &pkg_hash, &t, &head)
                .unwrap()
                .unwrap(),
            two
        );
        let prepared = h
            .begin_start_experimental(&st, &o, APP, &pkg_hash, "confirmed", &t, &head)
            .unwrap();
        let read = issue(&mut h, "draft.read", "build", REQ);
        let write = issue(&mut h, "draft.write", "build", REQ);
        let calc = issue(&mut h, "split.calculate", "build", REQ);
        let state = Arc::new(Mutex::new((h, read, write, calc)));
        let channel = HostChannel::new();
        for method in ["pawko.split.open", "pawko.split.update"] {
            let state = state.clone();
            channel.handle(method, move |call: HostCall| {
                let bytes = serde_json::to_vec(call.data()).unwrap();
                let mut g = state.lock().unwrap();
                let (host, read, write, calc) = &mut *g;
                let ids = vec!["adult1".into(), "adult2".into(), "child".into()];
                match page::dispatch_json(
                    host,
                    call.name(),
                    call.is_post(),
                    read,
                    write,
                    calc,
                    APP,
                    "synthetic",
                    "source",
                    &ids,
                    &bytes,
                ) {
                    Ok(v) => call.resolve(serde_json::from_slice::<Value>(&v).unwrap()),
                    Err(e) => {
                        eprintln!("HOSTCALL_DENIED {e}");
                        call.reject(e)
                    }
                }
            });
        }
        let bundle = Bundle::source(verified.source.clone())
            .with_capabilities_json(Some(&caps.to_string()))
            .unwrap();
        let mut cfg = EngineConfig::new(bundle);
        cfg.ui_sets = vec![nsh_base::registry()];
        cfg.host = channel;
        let mut page = Headless::start(cfg).unwrap();
        page.wait_for("Ready").unwrap();
        {
            let mut g = state.lock().unwrap();
            let (host, read, _, _) = &mut *g;
            let saved = host.execute(|s| s.open_draft(read, APP)).unwrap().unwrap();
            assert_eq!(saved.0, "Local title");
            assert_eq!(saved.2, input);
            host.execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
                .unwrap();
        }
        page.drag(
            "label:Equal weights",
            Point::new(Points(30.), Points(0.)),
            DragOptions::default(),
        )
        .unwrap();
        page.wait_for("Ready").unwrap();
        {
            let mut g = state.lock().unwrap();
            let (host, read, _, _) = &mut *g;
            let saved = host.execute(|s| s.open_draft(read, APP)).unwrap().unwrap();
            let v: Value = serde_json::from_str(&saved.2).unwrap();
            assert_eq!(saved.0, "Local title");
            assert_eq!(v["weights"][0], v["weights"][1]);
            assert_eq!(v["weights"][1], v["weights"][2]);
            assert_ne!(saved.2, input);
        }
        let db = Connection::open(install.join("state.sqlite")).unwrap();
        let attempts: i64 = db.query_row("SELECT count(*) FROM startup_attempts WHERE user='alice' AND app=?1 AND request=?2 AND outcome='healthy'", params![APP,REQ], |r| r.get(0)).unwrap();
        let current: Vec<u8> = db
            .query_row(
                "SELECT package FROM current_versions WHERE user='alice' AND app=?1 AND request=?2",
                params![APP, REQ],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(attempts, 1);
        assert_eq!(current, two);
        println!(
            "CONFIRMED_REAL_NSH title and input restored; Equal weights slider operated; healthy startup=1"
        );
    }
}
