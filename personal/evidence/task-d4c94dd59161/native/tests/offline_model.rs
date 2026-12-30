//! Synthetic-only real local model and signed NSH HostChannel integration.
use nsh_package::{App, Contents, HostProfile, PublicKey, SecretKey, build, certify};
use pawko_personal_shared::{
    Service, Ticket,
    conversation::{self, BaseVersion, Request},
    exclusive::ExclusiveHost,
    policy::Scope,
    recovery::TrustInput,
};
use pawko_personal_trust::{StoreAccess, accept, open_store};
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
const APP: &str = "com.example.chat-split";
#[path = "offline_model/draft_preview.rs"]
mod draft_preview;
#[path = "offline_model/view.rs"]
mod view;
const CREATE: &str =
    "创建旅行分账页，总额300元，两名成人和一名儿童，各人初始均分，可独立调整并显示图形。";
const REVISE: &str = "保留参与者和已有输入，改版让新安装时儿童按成人半份，并修改标题。";
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn caps() -> Option<Value> {
    Some(
        json!({"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false}),
    )
}
fn scope(id: &str, action: &str) -> Scope {
    Scope {
        user: "alice".into(),
        device: "test-device".into(),
        page: "main-conversation".into(),
        action: action.into(),
        task: id.into(),
        resource: APP.into(),
    }
}
fn issue(h: &mut ExclusiveHost, id: &str, action: &str) -> Ticket {
    let p = scope(id, action);
    h.execute(|s| {
        s.grant(p.clone())?;
        s.authorize(p)
    })
    .unwrap()
}
fn root(d: &Path) -> PublicKey {
    PublicKey::from_base64(fs::read_to_string(d.join("root.pub")).unwrap().trim()).unwrap()
}
fn host(d: &Path) -> ExclusiveHost {
    let mut h = ExclusiveHost::acquire(d, "alice", "test-device").unwrap();
    h.recover().unwrap();
    h
}
fn jsonfile(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
fn mark(d: &Path, name: &str) {
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(d.join(name))
        .unwrap();
    f.write_all(b"1").unwrap();
}
fn input(d: &Path) -> Value {
    let model = jsonfile(&d.join("model-create.json"));
    let ids: Vec<String> = model["plan"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().into())
        .collect();
    let initial = model["plan"]["members"][0]["weight"].as_u64().unwrap();
    let weights = if [5, 6, 7].contains(&initial) {
        [2, 3, 4]
    } else {
        [5, 6, 7]
    };
    json!({"total":30000,"ids":ids,"weights":weights})
}
fn launch_model(d: &Path, phase: &str, job: &Request, base: Option<Value>) -> Result<(), String> {
    let markname = format!("{phase}-claim");
    let mut counter = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(d.join(markname))
        .map_err(|e| e.to_string())?;
    counter.write_all(b"1").map_err(|e| e.to_string())?;
    let worker =
        PathBuf::from(env::var("PAWKO_PERSONAL_ROOT").map_err(|_| "personal root missing")?)
            .join("offline_real_worker.py");
    let output = d.join(format!("model-{phase}.json"));
    let mut child = Command::new("/usr/bin/python3")
        .arg(worker)
        .args([
            "--server",
            &env::var("PAWKO_OFFLINE_SERVER").map_err(|_| "server missing")?,
            "--model",
            &env::var("PAWKO_OFFLINE_MODEL").map_err(|_| "model missing")?,
            "--output",
            output.to_str().ok_or("path")?,
        ])
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let b = job
        .base
        .as_ref()
        .map(|x| json!({"build":x.build,"sha256":x.package_sha256}));
    child
        .stdin
        .take()
        .ok_or("stdin")?
        .write_all(
            json!({"prompt":job.prompt,"base":b,"approved_base":base})
                .to_string()
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("model generation rejected; evidence retained".into());
    }
    Ok(())
}
fn child(d: &Path, phase: &str) {
    let public = root(d);
    let approved = caps();
    let t = TrustInput {
        directory: &d.join("trust"),
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut h = host(d);
    match phase {
        "create" => {
            let q = issue(&mut h, "create", "conversation.queue");
            let v = issue(&mut h, "create", "version.open");
            let g = issue(&mut h, "create", "conversation.generate");
            let req = Request {
                prompt: CREATE.into(),
                base: None,
            };
            assert!(conversation::enqueue(&mut h, &q, &v, APP, "create", &req, &t).unwrap());
            assert!(
                conversation::claim(&mut h, &g, &v, APP, "create", &t, |r| launch_model(
                    d, "create", r, None
                ))
                .unwrap()
            );
            assert!(
                !conversation::claim(&mut h, &g, &v, APP, "create", &t, |_| panic!(
                    "duplicate creation"
                ))
                .unwrap()
            );
        }
        "queue" => {
            let one = fs::read(d.join("v1.nshpkg")).unwrap();
            let hash = digest(&one);
            let p = issue(&mut h, "create", "version.preview");
            let v = issue(&mut h, "create", "version.open");
            let e = issue(&mut h, "create", "version.enable");
            h.execute(|s| s.preview_candidate(&p, APP, "create", &one, &hash, &t))
                .unwrap();
            assert!(
                h.execute(|s| s.reopen_version(&v, APP, "", &t))
                    .unwrap()
                    .is_none()
            );
            h.execute(|s| s.prepare_recovery(&e, APP, "create", &hash, &t))
                .unwrap();
            assert!(
                h.execute(|s| s.resume_recovery(&e, APP, "create", &hash, &t))
                    .unwrap()
            );
            mark(d, "create-activation");
            drop(h);
            view::run(d, d, 1, "create");
            let mut h = host(d);
            let r = issue(&mut h, "input", "draft.read");
            assert_eq!(
                serde_json::from_str::<Value>(
                    &h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap().2
                )
                .unwrap(),
                input(d)
            );
            let q = issue(&mut h, "revision", "conversation.queue");
            let v = issue(&mut h, "revision", "version.open");
            let r = issue(&mut h, "revision", "conversation.read");
            let request = Request {
                prompt: REVISE.into(),
                base: Some(BaseVersion {
                    build: 1,
                    package_sha256: hash,
                }),
            };
            assert!(conversation::enqueue(&mut h, &q, &v, APP, "revision", &request, &t).unwrap());
            assert_eq!(
                conversation::open(&mut h, &r, APP, "revision")
                    .unwrap()
                    .unwrap()
                    .status,
                "chat_pending"
            );
            // A revoked generation ticket must not reach the model.
            let g = issue(&mut h, "revision", "conversation.generate");
            h.execute(|s| s.revoke(&scope("revision", "conversation.generate")))
                .unwrap();
            assert!(
                conversation::claim(&mut h, &g, &v, APP, "revision", &t, |_| panic!(
                    "revoked call"
                ))
                .is_err()
            );
            h.recover().unwrap();
            let q = issue(&mut h, "uncertain", "conversation.queue");
            let v = issue(&mut h, "uncertain", "version.open");
            let g = issue(&mut h, "uncertain", "conversation.generate");
            let unknown = Request {
                prompt: "合成请求：修改标题".into(),
                base: request.base.clone(),
            };
            assert!(conversation::enqueue(&mut h, &q, &v, APP, "uncertain", &unknown, &t).unwrap());
            assert!(
                conversation::claim(&mut h, &g, &v, APP, "uncertain", &t, |_| Err(
                    "synthetic unknown handoff".into()
                ))
                .is_err()
            );
            h.recover().unwrap();
            let g = issue(&mut h, "uncertain", "conversation.generate");
            let v = issue(&mut h, "uncertain", "version.open");
            let r = issue(&mut h, "uncertain", "conversation.read");
            assert_eq!(
                conversation::open(&mut h, &r, APP, "uncertain")
                    .unwrap()
                    .unwrap()
                    .status,
                "chat_claimed"
            );
            assert!(
                !conversation::claim(&mut h, &g, &v, APP, "uncertain", &t, |_| panic!(
                    "unknown result retried"
                ))
                .unwrap()
            );
        }
        "revision" => {
            let r = issue(&mut h, "revision", "conversation.read");
            let v = issue(&mut h, "revision", "version.open");
            let g = issue(&mut h, "revision", "conversation.generate");
            let dr = issue(&mut h, "input", "draft.read");
            let rec = conversation::open(&mut h, &r, APP, "revision")
                .unwrap()
                .unwrap();
            assert_eq!(rec.request.prompt, REVISE);
            assert_eq!(rec.status, "chat_pending");
            assert_eq!(
                serde_json::from_str::<Value>(
                    &h.execute(|s| s.open_draft(&dr, APP)).unwrap().unwrap().2
                )
                .unwrap(),
                input(d)
            );
            let original = jsonfile(&d.join("model-create.json"));
            let link = jsonfile(&d.join("plan-link.json"));
            let raw = &original["raw_plan"];
            let raw_hash = digest(raw.to_string().as_bytes());
            assert_eq!(link["plan_sha256"], raw_hash);
            assert_eq!(
                link["package_sha256"],
                rec.request.base.as_ref().unwrap().package_sha256
            );
            assert!(
                conversation::claim(&mut h, &g, &v, APP, "revision", &t, |job| launch_model(
                    d,
                    "revision",
                    job,
                    Some(raw.clone())
                ))
                .unwrap()
            );
            assert!(
                !conversation::claim(&mut h, &g, &v, APP, "revision", &t, |_| panic!(
                    "duplicate revision model"
                ))
                .unwrap()
            );
        }
        "approve" => {
            let one = fs::read(d.join("v1.nshpkg")).unwrap();
            let two = fs::read(d.join("v2.nshpkg")).unwrap();
            let h1 = digest(&one);
            let h2 = digest(&two);
            let p = issue(&mut h, "revision", "version.preview");
            assert!(
                h.execute(|s| s.preview_candidate(&p, APP, "revision", &two, &"0".repeat(64), &t))
                    .is_err()
            );
            h.recover().unwrap();
            let p = issue(&mut h, "revision", "version.preview");
            let v = issue(&mut h, "revision", "version.open");
            let r = issue(&mut h, "input", "draft.read");
            assert_eq!(
                h.execute(|s| s.reopen_version(&v, APP, &h1, &t)).unwrap(),
                Some(one)
            );
            assert_eq!(
                serde_json::from_str::<Value>(
                    &h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap().2
                )
                .unwrap(),
                input(d)
            );
            h.execute(|s| s.preview_candidate(&p, APP, "revision", &two, &h2, &t))
                .unwrap();
            mark(d, "revision-candidate");
            assert!(
                h.execute(|s| s.reopen_version(&v, APP, &h1, &t))
                    .unwrap()
                    .is_some()
            );
            let e = issue(&mut h, "revision", "version.enable");
            h.execute(|s| s.prepare_recovery(&e, APP, "revision", &h2, &t))
                .unwrap();
            assert!(
                h.execute(|s| s.resume_recovery(&e, APP, "revision", &h2, &t))
                    .unwrap()
            );
            mark(d, "revision-activation");
            drop(h);
            view::run(d, d, 2, "revision");
        }
        "fresh" => {
            let fresh = d.join("fresh-install");
            fs::create_dir(&fresh).unwrap();
            let mut tr = open_store(
                &fresh.join("trust"),
                StoreAccess::AuthorizedFirstInitialization,
            )
            .unwrap();
            tr.add_root(public.clone());
            let other = fs::read(d.join("bootstrap.nshpkg")).unwrap();
            accept(
                &mut tr,
                &other,
                "",
                "com.example.other",
                &HostProfile::new("0.11.1"),
                &None,
            )
            .unwrap();
            drop(tr);
            drop(Service::initialize(&fresh.join("state.sqlite"), "alice", "test-device").unwrap());
            drop(
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(fresh.join("authority.lock"))
                    .unwrap(),
            );
            let mut h = host(&fresh);
            let trust_dir = fresh.join("trust");
            let t = TrustInput {
                directory: &trust_dir,
                root: &public,
                approved: &approved,
                runtime: "0.11.1",
            };
            let q = issue(&mut h, "fresh", "conversation.queue");
            let v = issue(&mut h, "fresh", "version.open");
            assert!(
                conversation::enqueue(
                    &mut h,
                    &q,
                    &v,
                    APP,
                    "fresh",
                    &Request {
                        prompt: "synthetic fresh installation".into(),
                        base: None
                    },
                    &t
                )
                .unwrap()
            );
            let pkg = fs::read(d.join("v2.nshpkg")).unwrap();
            let digest = digest(&pkg);
            let p = issue(&mut h, "fresh", "version.preview");
            h.execute(|s| s.preview_candidate(&p, APP, "fresh", &pkg, &digest, &t))
                .unwrap();
            let e = issue(&mut h, "fresh", "version.enable");
            h.execute(|s| s.prepare_recovery(&e, APP, "fresh", &digest, &t))
                .unwrap();
            assert!(
                h.execute(|s| s.resume_recovery(&e, APP, "fresh", &digest, &t))
                    .unwrap()
            );
            drop(h);
            view::run(d, &fresh, 2, "fresh");
        }
        "inspect" => {
            let status = issue(&mut h, "view", "version.status");
            assert_eq!(
                h.execute(|s| s.startup_state(&status, APP)).unwrap(),
                Some(pawko_personal_shared::recovery::StartupState::Unconfirmed)
            );
            let read = issue(&mut h, "input", "draft.read");
            let stored = h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap();
            assert_eq!(serde_json::from_str::<Value>(&stored.2).unwrap(), input(d));
            let mut trust = open_store(&d.join("trust"), StoreAccess::Existing).unwrap();
            trust.add_root(public.clone());
            assert_eq!(trust.accepted_build(APP), Some(2));
            let db = Connection::open(d.join("state.sqlite")).unwrap();
            let n: i64 = db
                .query_row(
                    "SELECT count(*) FROM activations WHERE app=?1 AND request='revision'",
                    [APP],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1);
            println!("LIVE_UNCONFIRMED_DATA_FLOOR_ACTIVATION_PRESERVED");
        }
        "unconfirmed" => {
            drop(h);
            view::run(d, d, 2, "unconfirmed");
            panic!("unconfirmed view returned");
        }
        "reopen" => {
            let two = fs::read(d.join("v2.nshpkg")).unwrap();
            let hash = digest(&two);
            let v = issue(&mut h, "revision", "version.open");
            let g = issue(&mut h, "revision", "conversation.generate");
            let e = issue(&mut h, "revision", "version.enable");
            let r = issue(&mut h, "input", "draft.read");
            assert_eq!(
                h.execute(|s| s.reopen_version(&v, APP, &hash, &t)).unwrap(),
                Some(two)
            );
            assert_eq!(
                serde_json::from_str::<Value>(
                    &h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap().2
                )
                .unwrap(),
                input(d)
            );
            assert!(
                !conversation::claim(&mut h, &g, &v, APP, "revision", &t, |_| panic!(
                    "duplicate model"
                ))
                .unwrap()
            );
            assert!(
                !h.execute(|s| s.resume_recovery(&e, APP, "revision", &hash, &t))
                    .unwrap()
            );
            let db = Connection::open(d.join("state.sqlite")).unwrap();
            let n: i64 = db
                .query_row(
                    "SELECT count(*) FROM activations WHERE app=?1 AND request='revision'",
                    [APP],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1);
            for (table, request) in [
                ("candidates", "create"),
                ("candidates", "revision"),
                ("activations", "create"),
            ] {
                let sql = format!("SELECT count(*) FROM {table} WHERE app=?1 AND request=?2");
                let count: i64 = db
                    .query_row(&sql, [APP, request], |row| row.get(0))
                    .unwrap();
                assert_eq!(count, 1);
            }
            for name in [
                "create-claim",
                "revision-claim",
                "create-activation",
                "revision-candidate",
                "revision-activation",
            ] {
                assert_eq!(fs::read(d.join(name)).unwrap(), b"1");
            }
            drop(db);
            drop(h);
            view::run(d, d, 2, "reopen");
        }
        _ => panic!("unexpected phase"),
    }
}
fn phase_status(d: &Path, phase: &str) -> std::process::ExitStatus {
    let exe = env::current_exe().unwrap();
    let page_phase = matches!(
        phase,
        "queue" | "approve" | "reopen" | "fresh" | "unconfirmed" | "inspect"
    );
    let mut cmd = if page_phase {
        let path = d.canonicalize().unwrap();
        let mut exceptions = String::new();
        for p in path.ancestors().chain(exe.ancestors()) {
            if p.starts_with("/Users/gouzi") {
                exceptions.push_str(&format!(
                    "(require-not (literal {}))",
                    serde_json::to_string(p.to_str().unwrap()).unwrap()
                ));
            }
        }
        let profile = format!(
            "(version 1)(allow default)(deny network* (remote ip))(deny process-exec (require-not (literal {})))(deny file-read* (require-all (subpath \"/Users/gouzi\") {} (require-not (subpath {}))))(deny file-write* (require-not (subpath {})))",
            serde_json::to_string(exe.to_str().unwrap()).unwrap(),
            exceptions,
            serde_json::to_string(path.to_str().unwrap()).unwrap(),
            serde_json::to_string(path.to_str().unwrap()).unwrap()
        );
        let mut c = Command::new("/usr/bin/sandbox-exec");
        c.args(["-p", &profile]).arg(&exe);
        c
    } else {
        Command::new(&exe)
    };
    cmd.args([
        "--ignored",
        "--exact",
        "offline_generation_recovery",
        "--test-threads=1",
        "--nocapture",
    ])
    .env("PAWKO_OFFLINE_PHASE", phase)
    .env("PAWKO_OFFLINE_DIR", d)
    .status()
    .unwrap()
}
fn run_phase(d: &Path, phase: &str) {
    let status = phase_status(d, phase);
    assert!(
        status.success(),
        "phase {phase} failed; evidence retained at {}",
        d.display()
    );
}
fn candidate(
    d: &Path,
    phase: &str,
    number: u64,
    key: &SecretKey,
    cert: &nsh_package::Certificate,
    public: &PublicKey,
) -> Vec<u8> {
    let model = jsonfile(&d.join(format!("model-{phase}.json")));
    assert_eq!(model["accepted"], true);
    let source = d.join(format!("source-{number}"));
    let output = d.join(format!("output-{number}"));
    fs::create_dir(&output).unwrap();
    fs::set_permissions(&output, fs::Permissions::from_mode(0o777)).unwrap();
    let compiler = PathBuf::from(env::var("PAWKO_PERSONAL_ROOT").expect("personal root"))
        .join("compile_chat_plan.py");
    let mut py = Command::new("/usr/bin/python3")
        .arg(compiler)
        .args([
            "--output",
            source.to_str().unwrap(),
            "--app",
            APP,
            "--build",
            &number.to_string(),
        ])
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    py.stdin
        .take()
        .unwrap()
        .write_all(model["plan"].to_string().as_bytes())
        .unwrap();
    assert!(py.wait().unwrap().success());
    let binds = [
        format!("type=bind,src={},dst=/input,readonly", source.display()),
        format!("type=bind,src={},dst=/output", output.display()),
    ];
    let status=Command::new("/Users/gouzi/.local/bin/docker").args(["run","--rm","--pull=never","--network","none","--read-only","--cap-drop","ALL","--security-opt","no-new-privileges","--pids-limit","64","--memory","1g","--cpus","2","--user","65534:65534","--tmpfs","/tmp:rw,nosuid,nodev,size=256m","--mount","type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly","--mount","type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly","--mount",&binds[0],"--mount",&binds[1],"--env","HOME=/tmp","--env","XDG_CACHE_HOME=/tmp/cache","--env","NSH_TSC=/compiler/package/lib/tsc","bbf0c3acf77c","/bin/sh","-c","cp -R /input /tmp/app && /tool/bin/nsh check /tmp/app --offline && /tool/bin/nsh build /tmp/app --offline -o /output/build"]).status().unwrap();
    assert!(status.success());
    let source = fs::read_to_string(output.join("build/bundle.js")).unwrap();
    let actual: Value =
        serde_json::from_slice(&fs::read(output.join("build/capabilities.json")).unwrap()).unwrap();
    assert_eq!(Some(actual.clone()), caps());
    let bytes = build(
        &Contents::new(
            App {
                id: APP.into(),
                name: "Synthetic offline revision".into(),
                version: "1".into(),
                build: number,
            },
            source.clone(),
        )
        .capabilities(actual),
        key,
        cert,
    )
    .unwrap();
    let mut trust = open_store(&d.join("trust"), StoreAccess::Existing).unwrap();
    trust.add_root(public.clone());
    let verified = pawko_personal_trust::verify(
        &trust,
        &bytes,
        "",
        APP,
        &HostProfile::new("0.11.1"),
        &caps(),
    )
    .unwrap();
    assert_eq!(verified.app.build, number);
    assert_eq!(verified.source, source);
    fs::write(d.join(format!("v{number}.nshpkg")), &bytes).unwrap();
    bytes
}
#[test]
#[ignore = "requires authorized local model and isolated official NSH tools"]
fn offline_generation_recovery() {
    let d =
        PathBuf::from(env::var("PAWKO_OFFLINE_DIR").expect("new isolated output path required"));
    if let Ok(phase) = env::var("PAWKO_OFFLINE_PHASE") {
        child(&d, &phase);
        return;
    }
    fs::create_dir(&d).expect("output directory must not exist");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o700)).unwrap();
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
    let other = build(
        &Contents::new(
            App {
                id: "com.example.other".into(),
                name: "synthetic setup".into(),
                version: "1".into(),
                build: 1,
            },
            "setup",
        ),
        &release,
        &cert,
    )
    .unwrap();
    let mut store =
        open_store(&d.join("trust"), StoreAccess::AuthorizedFirstInitialization).unwrap();
    store.add_root(root.public());
    accept(
        &mut store,
        &other,
        "",
        "com.example.other",
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(store);
    fs::write(d.join("bootstrap.nshpkg"), &other).unwrap();
    fs::write(d.join("root.pub"), root.public().to_base64()).unwrap();
    drop(Service::initialize(&d.join("state.sqlite"), "alice", "test-device").unwrap());
    drop(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(d.join("authority.lock"))
            .unwrap(),
    );
    run_phase(&d, "create");
    let one = candidate(&d, "create", 1, &release, &cert, &root.public());
    let first = jsonfile(&d.join("model-create.json"));
    fs::write(d.join("plan-link.json"),json!({"package_sha256":digest(&one),"plan_sha256":digest(first["raw_plan"].to_string().as_bytes())}).to_string()).unwrap();
    run_phase(&d, "queue");
    run_phase(&d, "revision");
    let two = candidate(&d, "revision", 2, &release, &cert, &root.public());
    run_phase(&d, "approve");
    run_phase(&d, "reopen");
    run_phase(&d, "fresh");
    let child = phase_status(&d, "unconfirmed");
    assert_eq!(child.code(), Some(73));
    let public = root.public();
    let approved = caps();
    let trust_dir = d.join("trust");
    let t = TrustInput {
        directory: &trust_dir,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut h = host(&d);
    let st = issue(&mut h, "view", "version.start");
    let op = issue(&mut h, "view", "version.open");
    assert!(
        h.execute(|s| s.begin_start(&st, &op, APP, &digest(&two), "no-replay", &t))
            .is_err()
    );
    drop(h);
    println!("LIVE_UNCONFIRMED_REPLAY_REFUSED");
    run_phase(&d, "inspect");
    let m1 = jsonfile(&d.join("model-create.json"));
    let m2 = jsonfile(&d.join("model-revision.json"));
    let db = Connection::open(d.join("state.sqlite")).unwrap();
    let count = |table: &str, request: &str| -> i64 {
        let sql = format!("SELECT count(*) FROM {table} WHERE app=?1 AND request=?2");
        db.query_row(&sql, [APP, request], |r| r.get(0)).unwrap()
    };
    let create_calls = m1["attempts"].as_array().unwrap().len();
    let revision_calls = m2["attempts"].as_array().unwrap().len();
    let summary = json!({"create_claims":String::from_utf8(fs::read(d.join("create-claim")).unwrap()).unwrap().parse::<u32>().unwrap(),"create_model_calls":create_calls,"create_corrections":create_calls-1,"create_candidates":count("candidates","create"),"create_activations":count("activations","create"),"revision_claims":String::from_utf8(fs::read(d.join("revision-claim")).unwrap()).unwrap().parse::<u32>().unwrap(),"revision_model_calls":revision_calls,"revision_corrections":revision_calls-1,"revision_candidates":count("candidates","revision"),"revision_activations":count("activations","revision"),"revision_input":input(&d),"build1_sha256":digest(&one),"build2_sha256":digest(&two),"root_sha256":digest(&fs::read(d.join("root.pub")).unwrap()),"unknown_retry_calls":0,"revoked_calls":0});
    fs::write(
        d.join("summary.json"),
        serde_json::to_vec_pretty(&summary).unwrap(),
    )
    .unwrap();
    println!("OFFLINE_SUMMARY {summary}");
}

#[test]
#[ignore = "requires the two previously built synthetic bundles"]
fn signed_pages_without_model() {
    let d = PathBuf::from(env::var("PAWKO_REPLAY_DIR").unwrap());
    let retention = env::var("PAWKO_RETENTION_PHASE").ok();
    #[cfg(feature = "app-lifecycle")]
    if let Ok(mode @ ("install" | "install-failure" | "wrong-package")) =
        env::var("PAWKO_APP_REMOVAL").as_deref()
    {
        view::retention::app_uninstall_case::reinstall(&d, mode);
        return;
    }
    #[cfg(feature = "app-lifecycle")]
    if env::var("PAWKO_APP_LIFECYCLE").as_deref() == Ok("enable") {
        view::retention::app_lifecycle_case::enable(&d);
        return;
    }
    if let Ok(phase) = env::var("PAWKO_QUEUE_PHASE") {
        view::retention::queue_review::run(&d, &phase);
        return;
    }
    if let Some(phase @ ("reopen" | "reopen-check")) = retention.as_deref() {
        view::retention::reopen(&d, phase == "reopen-check");
        return;
    }
    if env::var("PAWKO_BUILD_GUARD").as_deref() == Ok("check") {
        view::unknown_build_guard(&d);
        return;
    }
    if let Ok(phase) = env::var("PAWKO_CROSS_PHASE") {
        if phase != "failed" {
            view::cross_process_phase(&d, &phase);
            return;
        }
    }
    let key = SecretKey::generate().unwrap();
    let root = SecretKey::generate().unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cert = certify(
        &root,
        &key.public(),
        &[
            APP.into(),
            "com.example.other".into(),
            "com.example.other-page".into(),
        ],
        now - 60,
        now + 3600,
    );
    if retention.as_deref() == Some("deny") {
        println!("P09_CERT not_before={} not_after={}", now - 60, now + 3600);
    }
    let seed = build(
        &Contents::new(
            App {
                id: "com.example.other".into(),
                name: "seed".into(),
                version: "1".into(),
                build: 1,
            },
            "seed",
        ),
        &key,
        &cert,
    )
    .unwrap();
    let mut store =
        open_store(&d.join("trust"), StoreAccess::AuthorizedFirstInitialization).unwrap();
    store.add_root(root.public());
    accept(
        &mut store,
        &seed,
        "",
        "com.example.other",
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(store);
    fs::write(d.join("root.pub"), root.public().to_base64()).unwrap();
    drop(Service::initialize(&d.join("state.sqlite"), "alice", "test-device").unwrap());
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(d.join("authority.lock"))
        .unwrap();
    let approved = caps();
    let public = root.public();
    let trust_dir = d.join("trust");
    let t = TrustInput {
        directory: &trust_dir,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let expected = [
        "6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9",
        "4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc",
    ];
    let mut packages = Vec::new();
    let queue = env::var("PAWKO_QUEUE_FIXTURE").as_deref() == Ok("1") && retention.as_deref() == Some("deny");
    let mut receipts = Vec::new();
    let builds = if queue { 4 } else { 2 };
    for n in 1..=builds {
        let fixture = n.min(2);
        let source = fs::read(d.join(format!("output-{fixture}/build/bundle.js"))).unwrap();
        assert_eq!(digest(&source), expected[fixture - 1]);
        let mut declared = approved.clone().unwrap();
        if retention.as_deref() == Some("deny") && n == 2 {
            declared["network"]["hosts"] = json!(["example.invalid"]);
        }
        let contents = Contents::new(
            App {
                id: APP.into(),
                name: "synthetic".into(),
                version: "1".into(),
                build: n as u64,
            },
            String::from_utf8(source).unwrap(),
        )
        .capabilities(declared);
        let pkg = build(&contents, &key, &cert).unwrap();
        if retention.as_deref() == Some("deny") {
            // Trusted fixture signer records its immutable output before delivery to the replay directory.
            receipts.push(json!({"app": APP, "version": "1", "build": n, "bundle": expected[fixture - 1],
                                 "package": digest(&pkg)}));
        }
        fs::write(d.join(format!("v{n}.nshpkg")), &pkg).unwrap();
        packages.push(pkg);
    }
    if !receipts.is_empty() {
        serde_json::to_writer(fs::File::create_new(d.join("builder-receipts.json")).unwrap(), &receipts)
            .unwrap();
    }
    #[cfg(feature = "app-lifecycle")]
    if env::var("PAWKO_APP_LIFECYCLE").as_deref() == Ok("revoked") {
        let mut verifier = nsh_package::TrustStore::new();
        verifier.add_root(root.public());
        let identity = verifier.verify(&packages[0], "").unwrap().sha256;
        let list = nsh_package::revoke(&root, 2, &[], &[identity]);
        fs::write(d.join("lifecycle-revocations.json"), list.to_json()).unwrap();
    }
    if env::var("PAWKO_FAILURE_RECOVER").as_deref() == Ok("1") {
        println!(
            "TEST_CERT now={now} not_before={} not_after={}",
            now - 60,
            now + 3600
        );
        for (app, build_number, source_number) in [(APP, 3, 2), ("com.example.other-page", 1, 1)] {
            let source =
                fs::read_to_string(d.join(format!("output-{source_number}/build/bundle.js")))
                    .unwrap();
            let contents = Contents::new(
                App {
                    id: app.into(),
                    name: "synthetic".into(),
                    version: "1".into(),
                    build: build_number,
                },
                source,
            )
            .capabilities(approved.clone().unwrap());
            let package = build(&contents, &key, &cert).unwrap();
            if env::var("PAWKO_CROSS_PHASE").as_deref() == Ok("failed") {
                fs::write(
                    d.join(format!("phase-{app}-{build_number}.nshpkg")),
                    &package,
                )
                .unwrap();
            }
            packages.push(package);
        }
    }
    let members = jsonfile(&d.join("model-create.json"))["plan"]["members"]
        .as_array()
        .unwrap()
        .clone();
    let defaults = json!({"total":30000,"ids":members.iter().map(|m|m["id"].as_str().unwrap()).collect::<Vec<_>>(),"weights":members.iter().map(|m|m["weight"].as_u64().unwrap()).collect::<Vec<_>>()});
    let mut h = host(&d);
    let w = issue(&mut h, "setup", "draft.write");
    h.execute(|s| {
        s.save_draft(
            &w,
            APP,
            "synthetic",
            "trusted fixture",
            &defaults.to_string(),
        )
    })
    .unwrap();
    drop(h);
    for (n, pkg) in packages.iter().enumerate() {
        let mut h = host(&d);
        let req = format!("replay-{}", n + 1);
        let q = issue(&mut h, &req, "draft.enqueue");
        h.execute(|s| s.enqueue(&q, APP, &req).map(|_| ())).unwrap();
        let p = issue(&mut h, &req, "version.preview");
        let e = issue(&mut h, &req, "version.enable");
        h.execute(|s| s.preview_candidate(&p, APP, &req, pkg, &digest(pkg), &t))
            .unwrap();
        h.execute(|s| s.prepare_recovery(&e, APP, &req, &digest(pkg), &t))
            .unwrap();
        assert!(
            h.execute(|s| s.resume_recovery(&e, APP, &req, &digest(pkg), &t))
                .unwrap()
        );
        if retention.as_deref() == Some("deny") {
            assert_eq!(n, 0);
            view::retention::deny(&d, h, &packages, &t);
            return;
        }
        drop(h);
        view::run(
            &d,
            &d,
            (n + 1) as u64,
            if n == 0 { "create" } else { "revision" },
        );
        if n == 0 {
            if env::var("PAWKO_BUILD_GUARD").as_deref() == Ok("seed") {
                let mut h = host(&d);
                let w = issue(&mut h, "rename", "draft.write");
                h.execute(|s| s.rename_draft(&w, APP, "合成的本地标题"))
                    .unwrap();
                let q = issue(&mut h, "unknown-build", "conversation.queue");
                let v = issue(&mut h, "unknown-build", "version.open");
                let g = issue(&mut h, "unknown-build", "conversation.generate");
                let request = Request {
                    prompt: "合成改版请求".into(),
                    base: Some(BaseVersion {
                        build: 1,
                        package_sha256: digest(&packages[0]),
                    }),
                };
                assert!(
                    conversation::enqueue(&mut h, &q, &v, APP, "unknown-build", &request, &t)
                        .unwrap()
                );
                assert!(
                    conversation::claim(&mut h, &g, &v, APP, "unknown-build", &t, |_| Ok(()))
                        .unwrap()
                );
                assert!(
                    !conversation::claim(&mut h, &g, &v, APP, "unknown-build", &t, |_| panic!(
                        "duplicate claim"
                    ))
                    .unwrap()
                );
                println!(
                    "GUARD_SEED pid={} claimed=1; no build receipt or approval",
                    std::process::id()
                );
                return;
            }
            if let Ok(mode) = env::var("PAWKO_CROSS_MODE") {
                assert!(mode == "upgrade" || mode == "upgrade-revoke");
                view::across_upgrade(&d, &packages, mode == "upgrade-revoke");
                return;
            }
        }
    }
    let mut h = host(&d);
    let r = issue(&mut h, "inspection", "draft.read");
    let actual: Value =
        serde_json::from_str(&h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap().2).unwrap();
    assert_eq!(actual, input(&d));
    let store = open_store(&trust_dir, StoreAccess::Existing).unwrap();
    assert_eq!(store.accepted_build(APP), Some(2));
    assert!(store.verify(&packages[0], "").is_err());
    let db = Connection::open_with_flags(
        d.join("state.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM activations WHERE user='alice' AND app=?1",
            [APP],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 2);
    println!(
        "SIGNED_PAGES two verified versions, saved input, revoked callback, floor 2 and one activation per version"
    );
}
