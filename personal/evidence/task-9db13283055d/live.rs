use super::*;
use std::time::Instant;

pub(super) const CREATE: &str = "创建旅行分账页，默认 300 元。成员依次为 adult1 成人A、adult2 成人B、child 儿童，三个初始权重都是 10，各自可拖动且有金额图。布局从上到下为总额、成人A、成人B、儿童。";
pub(super) const REVISE: &str = "改版旅行分账页，保留总额 300 元。members 是数据顺序，必须原样保持 adult1、adult2、child，成人权重仍为 10，child 权重改为 5（成人半份）。只在 layout 数组调整显示顺序：总额、child、adult1、adult2。修改标题，保留每个成员的金额图；总额节点不画图。";

pub(super) fn read_revision(path: &Path) -> Vec<u8> {
    match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && env::var("PAWKO_ACT_CHILD").is_ok_and(|mode| {
                    matches!(
                        mode.as_str(),
                        "live-base-preview" | "live-base-enable" | "n02-base"
                    )
                }) =>
        {
            Vec::new()
        }
        Err(error) => panic!("read signed revision fixture {path:?}: {error}"),
    }
}

pub(super) fn phase(mode: &str, sc: &Scenario, marker: &str) {
    let start = Instant::now();
    let out = Command::new("/usr/bin/sandbox-exec")
        .args(["-f", &env::var("PAWKO_LIVE_PAGE_SANDBOX").unwrap()])
        .arg(env::current_exe().unwrap())
        .args(["--exact", "activation_transaction", "--nocapture"])
        .env("HOME", "/nonexistent")
        .env("PATH", "/usr/bin:/bin")
        .env("PAWKO_ACT_CHILD", mode)
        .envs(sc.envs())
        .output()
        .unwrap();
    let text = output_text(&out);
    print!("{text}");
    assert!(
        out.status.success() && text.contains(marker),
        "{mode} failed"
    );
    println!("PHASE stage={mode} wall_ms={}", start.elapsed().as_millis());
}

pub(super) fn generate(
    job: &Path,
    turn: &str,
    request: &ConversationRequest,
    prior: Option<&Value>,
) -> Result<Value, String> {
    let body = json!({
        "prompt": request.prompt,
        "base": request.base.as_ref().map(|base| json!({"build":base.build,"sha256":base.package_sha256})),
        "approved_base": prior
    });
    let start = Instant::now();
    let mut child = Command::new("/usr/bin/python3")
        .arg("-B")
        .arg(env::var("PAWKO_LIVE_GENERATOR").unwrap())
        .arg(job)
        .arg(turn)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let sent = serde_json::to_writer(child.stdin.take().unwrap(), &body);
    let status = child.wait().map_err(|e| e.to_string())?;
    sent.map_err(|e| e.to_string())?;
    println!(
        "GENERATOR turn={turn} status={status} wall_ms={}",
        start.elapsed().as_millis()
    );
    if !status.success() {
        return Err(format!("{turn} model or offline build failed: {status}"));
    }
    let fixed = fs::read(job.join(format!("model-{turn}.json"))).map_err(|e| e.to_string())?;
    let record: Value = serde_json::from_slice(&fixed).map_err(|e| e.to_string())?;
    if record["accepted"] != true {
        return Err("no validated plan".into());
    }
    let attempts = record["attempts"].as_array().ok_or("missing attempts")?;
    let raw = attempts
        .last()
        .and_then(|last| last["raw"].as_str())
        .ok_or("missing model response")?;
    println!(
        "MODEL_RESULT turn={turn} requests={} corrections={} raw_sha256={} evidence_sha256={}",
        attempts.len(),
        attempts.len() - 1,
        hash(raw.as_bytes()),
        hash(&fixed)
    );
    Ok(record["raw_plan"].clone())
}

pub(super) fn sign_candidate(
    job: &Path,
    turn: &str,
    number: u64,
    key: &SecretKey,
    cert: &nsh_package::Certificate,
    root: &PublicKey,
) {
    let started = Instant::now();
    let dir = job.join(format!("built-{turn}/build"));
    let source = fs::read_to_string(dir.join("bundle.js")).unwrap();
    let caps: Value =
        serde_json::from_slice(&fs::read(dir.join("capabilities.json")).unwrap()).unwrap();
    assert_eq!(
        caps["host"],
        json!(["pawko.split.open", "pawko.split.update"])
    );
    let public = job.join("public");
    let cap_file = public.join("capabilities.json");
    if number == 1 {
        fs::write(cap_file, caps.to_string()).unwrap();
    } else {
        assert_eq!(fs::read_to_string(cap_file).unwrap(), caps.to_string());
    }
    let candidate = build(
        &Contents::new(
            App {
                id: APP.into(),
                name: "Synthetic".into(),
                version: number.to_string(),
                build: number,
            },
            &source,
        )
        .capabilities(caps.clone()),
        key,
        cert,
    )
    .unwrap();
    let mut trust = nsh_package::TrustStore::new();
    trust.add_root(root.clone());
    let verified = verify(
        &trust,
        &candidate,
        "",
        APP,
        &HostProfile::new("0.11.1"),
        &Some(caps),
    )
    .unwrap();
    assert_eq!(verified.source, source);
    fs::write(public.join(format!("v{number}.nshpkg")), &candidate).unwrap();
    fs::write(public.join(format!("bundle-{number}.js")), &source).unwrap();
    println!(
        "CANDIDATE turn={turn} build={number} pid={} package_sha256={} source_sha256={} sign_verify_ms={}",
        std::process::id(),
        hash(&candidate),
        hash(source.as_bytes()),
        started.elapsed().as_millis()
    );
}

pub(super) fn base_review(mode: &str) {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let trust = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    if mode == "live-base-preview" {
        let preview = issue(&mut h, "version.preview", PAGE, BASE_REQ);
        h.execute(|s| {
            s.preview_candidate(
                &preview,
                APP,
                BASE_REQ,
                &ctx.arts.v1,
                &ctx.arts.hash1,
                &trust,
            )
        })
        .unwrap();
        println!(
            "LIVE_CREATE_PREVIEW pid={} package={}",
            std::process::id(),
            ctx.arts.hash1
        );
    } else {
        let enable = issue(&mut h, "version.enable", PAGE, BASE_REQ);
        h.execute(|s| s.prepare_recovery(&enable, APP, BASE_REQ, &ctx.arts.hash1, &trust))
            .unwrap();
        assert!(
            h.execute(|s| s.resume_recovery(&enable, APP, BASE_REQ, &ctx.arts.hash1, &trust))
                .unwrap()
        );
        assert!(
            !h.execute(|s| s.resume_recovery(&enable, APP, BASE_REQ, &ctx.arts.hash1, &trust))
                .unwrap()
        );
        println!(
            "LIVE_CREATE_APPROVED pid={} enabled=1 repeat=0 package={}",
            std::process::id(),
            ctx.arts.hash1
        );
    }
}

fn count(db: &Connection, table: &str, request: &str) -> i64 {
    db.query_row(
        &format!("SELECT count(*) FROM {table} WHERE user=?1 AND app=?2 AND request=?3"),
        params![USER, APP, request],
        |r| r.get(0),
    )
    .unwrap()
}

fn draft_snapshot(db: &Connection) -> (String, i64) {
    let inputs = db
        .query_row(
            "SELECT inputs FROM drafts WHERE user=?1 AND app=?2",
            params![USER, APP],
            |r| r.get(0),
        )
        .unwrap();
    (
        inputs,
        db.query_row("SELECT count(*) FROM draft_audit", [], |r| r.get(0))
            .unwrap(),
    )
}

pub(super) fn run() {
    let job = job_path();
    fs::create_dir(&job).unwrap();
    let public = job.join("public");
    fs::create_dir(&public).unwrap();
    let sc = Scenario {
        install: job.join("install"),
        head: job.join("head"),
    };
    fs::create_dir(&sc.install).unwrap();
    drop(Service::initialize(&sc.install.join("state.sqlite"), USER, DEVICE).unwrap());
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(sc.install.join("authority.lock"))
        .unwrap();
    n02::stage_base(&sc.install);
    let db = open_read_only(&sc.install.join("state.sqlite"));
    assert_eq!(
        db.query_row("SELECT count(*) FROM drafts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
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
        &[APP.into(), BOOTSTRAP.into()],
        now - 60,
        now + 3600,
    );
    let bootstrap = build(
        &Contents::new(
            App {
                id: BOOTSTRAP.into(),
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
    let public_root = root.public();
    fs::write(public.join("root.pub"), public_root.to_base64()).unwrap();
    fs::write(public.join("bootstrap.nshpkg"), &bootstrap).unwrap();
    let td = sc.install.join("trust");
    let mut trust = open_store(&td, StoreAccess::AuthorizedFirstInitialization).unwrap();
    trust.add_root(public_root.clone());
    accept(
        &mut trust,
        &bootstrap,
        "",
        BOOTSTRAP,
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(trust);
    println!(
        "INSTALL new=true drafts=0 pid={} root_sha256={} not_before={} not_after={}",
        std::process::id(),
        hash(public_root.to_base64().as_bytes()),
        now - 60,
        now + 3600
    );

    // First activation still uses the existing standalone fixture approval path.
    let mut h = open_host(&sc.install);
    let read = issue(&mut h, "draft.read", PAGE, BASE_REQ);
    let pending = h.execute(|s| s.pending(&read, APP)).unwrap();
    assert_eq!(
        pending,
        vec![(BASE_REQ.into(), CREATE.into(), hash(CREATE.as_bytes()))]
    );
    let prior = generate(
        &job,
        "create",
        &ConversationRequest {
            prompt: CREATE.into(),
            base: None,
        },
        None,
    )
    .unwrap();
    drop(h);
    sign_candidate(&job, "create", 1, &release, &cert, &public_root);
    phase("live-base-preview", &sc, "LIVE_CREATE_PREVIEW");
    assert_eq!(count(&db, "candidates", BASE_REQ), 1);
    assert_eq!(count(&db, "activations", BASE_REQ), 0);
    phase("live-base-enable", &sc, "LIVE_CREATE_APPROVED");
    phase("n02-base", &sc, "N02_BASE_OK");
    let before = draft_snapshot(&db);
    let saved: Value = serde_json::from_str(&before.0).unwrap();
    assert_eq!(
        (saved["total"].as_u64(), saved["fixed"].as_u64()),
        (Some(30000), Some(0))
    );
    assert!(before.1 > 0);

    let caps: Value =
        serde_json::from_slice(&fs::read(public.join("capabilities.json")).unwrap()).unwrap();
    let trust = TrustInput {
        directory: &td,
        root: &public_root,
        approved: &Some(caps),
        runtime: "0.11.1",
    };
    let base_hash = hash(&fs::read(public.join("v1.nshpkg")).unwrap());
    let mut h = open_host(&sc.install);
    let queue = issue(&mut h, "conversation.queue", PAGE, REQ);
    let generate_ticket = issue(&mut h, "conversation.generate", PAGE, REQ);
    let open = issue(&mut h, "version.open", PAGE, REQ);
    let request = ConversationRequest {
        prompt: REVISE.into(),
        base: Some(BaseVersion {
            build: 1,
            package_sha256: base_hash,
        }),
    };
    assert!(conversation::enqueue(&mut h, &queue, &open, APP, REQ, &request, &trust).unwrap());
    assert!(
        conversation::claim(
            &mut h,
            &generate_ticket,
            &open,
            APP,
            REQ,
            &trust,
            |claimed| {
                assert_eq!(*claimed, request);
                generate(&job, "revision", claimed, Some(&prior)).map(|_| ())
            }
        )
        .unwrap()
    );
    assert!(
        !conversation::claim(
            &mut h,
            &generate_ticket,
            &open,
            APP,
            REQ,
            &trust,
            |_| panic!("unexpected duplicate model call")
        )
        .unwrap()
    );
    drop(h);
    assert_eq!(draft_snapshot(&db), before);
    println!(
        "REVISION_CLAIMED base_build=1 model_dispatches=1 duplicate_dispatches=0 draft_unchanged=true"
    );
    sign_candidate(&job, "revision", 2, &release, &cert, &public_root);
    phase("approve", &sc, "APPROVED");
    let arts = load_artifacts(&job);
    let slot = installation_slot(&sc.install, &public_root);
    let head = HeadFiles::new(sc.head.clone(), USER.into(), DEVICE.into(), slot);
    let started = Instant::now();
    let mut h = open_host(&sc.install);
    let preview = issue(&mut h, "version.preview", PAGE, REQ);
    let enable = issue(&mut h, "version.enable", PAGE, REQ);
    h.preview_experimental(&preview, APP, REQ, &arts.v2, &arts.hash2, &trust, &head)
        .unwrap();
    h.prepare_experimental(&enable, APP, REQ, &arts.hash2, &trust, &head)
        .unwrap();
    drop(h);
    println!(
        "PHASE stage=revision-preview-prepare wall_ms={}",
        started.elapsed().as_millis()
    );
    assert_eq!(count(&db, "candidates", REQ), 1);
    assert_eq!(count(&db, "activations", REQ), 0);
    phase("activate", &sc, "ACTIVATED changed=true");
    assert_eq!(draft_snapshot(&db), before);
    phase("n02-revision", &sc, "N02_REVISION_OK");
    let after = draft_snapshot(&db);
    phase("n02-reopen", &sc, "N02_REOPEN_OK");
    assert_eq!(draft_snapshot(&db), after);
    assert_eq!(after.1 - before.1, 2);
    for request in [BASE_REQ, REQ] {
        assert_eq!(count(&db, "candidates", request), 1);
        assert_eq!(count(&db, "activations", request), 1);
    }
    assert_eq!(snapshot(&sc.install).healthy_attempts, 2);
    println!(
        "LIVE_COMPLETE base_candidates=1 revision_candidates=1 base_activations=1 revision_activations=1 reopen_writes=0"
    );
}
