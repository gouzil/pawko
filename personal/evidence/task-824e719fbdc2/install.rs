use super::*;
use pawko_personal_shared::experimental_activation::{
    ApprovalPublication, DOMAIN, Inspection, RecoveryOutcome, confirm_handoff_experimental,
    handoff_experimental, inspect_handoff_readonly, inspect_readonly, stage_first_experimental,
};
use std::time::Instant;

fn creation() -> ConversationRequest {
    ConversationRequest {
        prompt: live::CREATE.into(),
        base: None,
    }
}

fn revision(digest: &str) -> ConversationRequest {
    ConversationRequest {
        prompt: live::REVISE.into(),
        base: Some(BaseVersion {
            build: 1,
            package_sha256: digest.into(),
        }),
    }
}

pub(super) fn read_page_revision(path: &Path) -> Vec<u8> {
    match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && matches!(
                    env::var("PAWKO_ACT_CHILD").as_deref(),
                    Ok("n02-base" | "n01-reopen")
                ) =>
        {
            Vec::new()
        }
        Err(e) => panic!("read signed revision: {e}"),
    }
}

fn setup(job: &Path, name: &str, root: &SecretKey) -> Scenario {
    let dir = job.join(name);
    fs::create_dir(&dir).unwrap();
    let sc = Scenario {
        install: dir.join("install"),
        head: dir.join("head"),
    };
    fs::create_dir(&sc.install).unwrap();
    drop(Service::initialize(&sc.install.join("state.sqlite"), USER, DEVICE).unwrap());
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(sc.install.join("authority.lock"))
        .unwrap();
    let mut trust = open_store(
        &sc.install.join("trust"),
        StoreAccess::AuthorizedFirstInitialization,
    )
    .unwrap();
    trust.add_root(root.public());
    assert_eq!(
        trust
            .update_revocations(nsh_package::revoke(root, 1, &[], &[]))
            .unwrap(),
        1
    );
    assert_eq!(trust.accepted_build(APP), None);
    n02::stage_base(&sc.install); // The protected fixture wires this to audit triggers only.
    sc
}

fn claim(
    sc: &Scenario,
    root: &PublicKey,
    deliver: impl FnOnce(&ConversationRequest) -> Result<(), String>,
) {
    let mut host = open_host(&sc.install);
    let trust = TrustInput {
        directory: &sc.install.join("trust"),
        root,
        approved: &None,
        runtime: "0.11.1",
    };
    let queue = issue(&mut host, "conversation.queue", PAGE, BASE_REQ);
    let generate = issue(&mut host, "conversation.generate", PAGE, BASE_REQ);
    let open = issue(&mut host, "version.open", PAGE, BASE_REQ);
    let request = creation();
    let start = Instant::now();
    assert!(
        conversation::enqueue(&mut host, &queue, &open, APP, BASE_REQ, &request, &trust).unwrap()
    );
    assert!(
        !conversation::enqueue(&mut host, &queue, &open, APP, BASE_REQ, &request, &trust).unwrap()
    );
    println!(
        "FIRST_QUEUE request={BASE_REQ} queued=1 duplicate=0 wall_ms={}",
        start.elapsed().as_millis()
    );
    assert!(
        conversation::claim(
            &mut host,
            &generate,
            &open,
            APP,
            BASE_REQ,
            &trust,
            |claimed| {
                assert_eq!(claimed, &request);
                deliver(claimed)
            }
        )
        .unwrap()
    );
    assert!(
        !conversation::claim(
            &mut host,
            &generate,
            &open,
            APP,
            BASE_REQ,
            &trust,
            |_| panic!("duplicate dispatch")
        )
        .unwrap()
    );
}

fn count(path: &Path, table: &str) -> i64 {
    let db = open_read_only(path);
    if !table_exists(&db, table) {
        return 0;
    }
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

pub(super) fn run() {
    let job = job_path();
    fs::create_dir(&job).unwrap();
    let public_dir = job.join("public");
    fs::create_dir(&public_dir).unwrap();
    let root = SecretKey::generate().unwrap();
    let release = SecretKey::generate().unwrap();
    let public = root.public();
    fs::write(public_dir.join("root.pub"), public.to_base64()).unwrap();
    let sc = setup(&job, "created", &root);
    let db = sc.install.join("state.sqlite");
    live::phase("install-init", &sc, "N01_INITIALIZED");
    let mut plan = None;
    claim(&sc, &public, |request| {
        plan = Some(live::generate(&job, "create", request, None)?);
        Ok(())
    });
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cert = certify(
        &root,
        &release.public(),
        &[APP.into()],
        now - 60,
        now + 3600,
    );
    live::sign_candidate(&job, "create", 1, &release, &cert, &public);
    println!(
        "FIRST_CERT not_before={} not_after={} keys_persisted=0",
        now - 60,
        now + 3600
    );

    for (name, mode) in [
        ("missing-init", "install-missing-init"),
        ("no-approval", "install-unapproved"),
        ("declined", "install-declined"),
        ("not-written", "install-not-written"),
    ] {
        let control = setup(&job, name, &root);
        if name != "missing-init" {
            live::phase("install-init", &control, "N01_INITIALIZED");
        }
        claim(&control, &public, |_| Ok(())); // Controls reuse the signed build, not a model run.
        if name == "declined" {
            live::phase("install-decline", &control, "N01_DECISION");
        }
        if name == "not-written" {
            live::phase("install-approve", &control, "N01_DECISION");
            add_fault(&control.head, "other", "unknown-nowrite");
        }
        live::phase(mode, &control, "N01_STAGE");
        if name == "not-written" {
            live::phase(
                "install-check-not-written",
                &control,
                "publication=NotAccepted",
            );
            live::phase(
                "install-confirm-not-written",
                &control,
                "accepted upgrade receipt required",
            );
            fs::remove_file(control.head.join("settled.json")).unwrap();
            live::phase(
                "install-check-unsettled",
                &control,
                "receipt material missing",
            );
            live::phase("install-repeat-stage", &control, "N01_STAGE");
            assert_eq!(publishes(&control.head).len(), 1);
        } else {
            assert!(publishes(&control.head).is_empty());
            assert_eq!(
                count(&control.install.join("state.sqlite"), "candidates"),
                0
            );
        }
        assert_eq!(
            count(&control.install.join("state.sqlite"), "activations"),
            0
        );
    }

    live::phase("install-approve", &sc, "N01_DECISION");
    add_fault(&sc.head, "other", "unknown-write");
    live::phase("install-stage", &sc, "activation head outcome unknown");
    assert_eq!(count(&db, "activations"), 0);
    live::phase("install-check-approval", &sc, "publication=Accepted");
    live::phase("install-repeat-stage", &sc, "N01_STAGE");
    live::phase(
        "install-prepare-before-ack",
        &sc,
        "upgrade publication unacknowledged",
    );
    assert_eq!(publishes(&sc.head).len(), 1);
    assert_eq!(count(&db, "activations"), 0);
    live::phase("install-confirm-approval", &sc, "N01_ACK");
    live::phase("install-prepare", &sc, "N01_PREVIEW_PREPARE");

    add_fault(&sc.head, "confirm", "unknown-write");
    live::phase("install-activate", &sc, "activation head outcome unknown");
    assert_eq!(count(&db, "activations"), 1);
    live::phase("install-check-activation", &sc, "N01_ACTIVATION_RECEIPT");
    live::phase("install-recover", &sc, "N01_RECOVER");
    live::phase("install-repeat-activate", &sc, "changed=false");
    assert_eq!(publishes(&sc.head).len(), 3);
    assert_eq!(count(&db, "activations"), 1);

    live::phase("n02-base", &sc, "N02_BASE_OK");
    let writes = count(&db, "draft_audit");
    assert!(writes > 0);
    live::phase("n01-reopen", &sc, "N01_REOPEN_OK");
    assert_eq!(count(&db, "draft_audit"), writes);

    let v1 = fs::read(public_dir.join("v1.nshpkg")).unwrap();
    let base_digest = hash(&v1);
    live::phase("install-check-base", &sc, "N01_PROTECTED_BASE");
    live::generate(&job, "revision", &revision(&base_digest), plan.as_ref()).unwrap();
    live::sign_candidate(&job, "revision", 2, &release, &cert, &public);
    live::phase("install-approve-revision", &sc, "N01_DECISION");
    live::phase("install-stage-revision", &sc, "N01_UPGRADE_HANDOFF");
    live::phase("install-prepare-revision", &sc, "N01_PREVIEW_PREPARE");
    live::phase("activate", &sc, "ACTIVATED changed=true");
    assert_eq!(count(&db, "draft_audit"), writes);
    live::phase("n02-revision", &sc, "N02_REVISION_OK");
    live::phase("n02-reopen", &sc, "N02_REOPEN_OK");
    assert_eq!(count(&db, "draft_audit"), writes + 2);
    assert_eq!(count(&db, "activations"), 2);
    assert_eq!(publishes(&sc.head).len(), 6);
    println!(
        "PROTECTED_FIRST_COMPLETE requests=2 first_dispatch=1 approvals=2 activations=2 first_reopen_writes=0 revision_reopen_writes=0"
    );
}

fn decision(
    head: &HeadFiles,
    db: &Connection,
    trust: &TrustInput<'_>,
    package: &[u8],
    app_request: &str,
    base: Option<&[u8]>,
    approved: bool,
) {
    let previous = head.pointer().unwrap();
    let stored =
        if let Some(base) = base {
            assert_eq!(previous.0, 3);
            let request = revision(&hash(base));
            hash(
                json!({
                    "base":{"build":1,"sha256":hash(base)},
                    "kind":"personal.conversation.v1", "prompt":request.prompt,
                })
                .to_string()
                .as_bytes(),
            )
        } else {
            assert_eq!(previous.0, 0);
            let (source, digest, status): (String, String, String) = db.query_row(
            "SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, app_request], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)),
        ).unwrap();
            let request: Value = serde_json::from_str(&source).unwrap();
            assert_eq!(
                request,
                json!({"base":null,"kind":"personal.conversation.v1","prompt":live::CREATE})
            );
            assert_eq!(status, "chat_claimed");
            assert_eq!(hash(source.as_bytes()), digest);
            digest
        };
    let mut store = open_store(trust.directory, StoreAccess::Existing).unwrap();
    store.add_root(trust.root.clone());
    let verified = verify(
        &store,
        package,
        "",
        APP,
        &HostProfile::new(trust.runtime),
        trust.approved,
    )
    .unwrap();
    let package_digest = hash(package);
    let record = json!({
        "version":previous.0+1, "domain":DOMAIN, "installation":head.install,
        "user":USER, "device":DEVICE, "authorization_page":PAGE, "app":APP,
        "request":app_request, "request_digest":stored,
        "base_build":base.map(|_| 1), "base_digest":base.map(hash),
        "target_build":verified.app.build, "output_digest":hash(verified.source.as_bytes()),
        "capabilities_digest":hash(verified.capabilities.as_ref().unwrap().to_string().as_bytes()),
        "package_digest":package_digest, "phase":"approved", "pending_digest":null,
        "operation":hash(format!("personal-activation.v1\0{}\0{USER}\0{APP}\0{app_request}\0{stored}\0{package_digest}",head.install).as_bytes()),
    });
    let decision = json!({"prior":previous,"approved":approved,"record":record});
    fs::write(head.dir.join("decision.json"), decision.to_string()).unwrap();
    if approved {
        upgrade::receipt::grant(head, &decision);
    }
    println!(
        "N01_DECISION pid={} request={app_request} approved={approved} package={package_digest}",
        std::process::id()
    );
}

pub(super) fn child(mode: &str) {
    let job = job_path();
    let public = job.join("public");
    let root = PublicKey::from_base64(fs::read_to_string(public.join("root.pub")).unwrap().trim())
        .unwrap();
    let install = PathBuf::from(env::var_os("PAWKO_ACT_DIR").unwrap());
    let state = install.join("state.sqlite");
    let dir = PathBuf::from(env::var_os("PAWKO_ACT_HEAD").unwrap());
    let head = HeadFiles::new(
        dir,
        USER.into(),
        DEVICE.into(),
        installation_slot(&install, &root),
    );
    if mode == "install-init" {
        assert_eq!(count(&state, "requests"), 0);
        assert_eq!(count(&state, "drafts"), 0);
        assert_eq!(count(&state, "current_versions"), 0);
        assert_eq!(trust_floor(&install, &root), None);
        fs::create_dir(&head.dir).unwrap();
        let initial = json!({"domain":DOMAIN,"version":0,"phase":"initialized",
            "installation":head.install,"user":USER,"device":DEVICE});
        head.write_record(&serde_json::to_vec(&initial).unwrap(), 0)
            .unwrap();
        println!(
            "N01_INITIALIZED pid={} head=0 installed=0",
            std::process::id()
        );
        return;
    }
    let caps =
        Some(serde_json::from_slice(&fs::read(public.join("capabilities.json")).unwrap()).unwrap());
    let trust = TrustInput {
        directory: &install.join("trust"),
        root: &root,
        approved: &caps,
        runtime: "0.11.1",
    };
    let base = fs::read(public.join("v1.nshpkg")).unwrap();
    let next = matches!(
        mode,
        "install-approve-revision" | "install-stage-revision" | "install-prepare-revision"
    );
    let package = if next {
        fs::read(public.join("v2.nshpkg")).unwrap()
    } else {
        base.clone()
    };
    let app_request = if next { REQ } else { BASE_REQ };
    let digest = hash(&package);
    if matches!(
        mode,
        "install-approve" | "install-decline" | "install-approve-revision"
    ) {
        let db = open_read_only(&state);
        decision(
            &head,
            &db,
            &trust,
            &package,
            app_request,
            next.then_some(base.as_slice()),
            mode != "install-decline",
        );
        return;
    }
    let inspect_approval = || {
        inspect_handoff_readonly(
            &state, USER, DEVICE, PAGE, APP, BASE_REQ, &digest, &trust, &head,
        )
    };
    if mode.starts_with("install-check-") && mode != "install-check-base" {
        let before = (tree_hashes(&install), tree_hashes(&head.dir));
        match mode {
            "install-check-approval" | "install-check-not-written" => {
                let receipt = inspect_approval().unwrap();
                let expected = if mode == "install-check-approval" {
                    ApprovalPublication::Accepted
                } else {
                    ApprovalPublication::NotAccepted
                };
                assert_eq!(receipt.publication, expected);
                println!(
                    "N01_APPROVAL_RECEIPT pid={} publication={expected:?} digest={}",
                    std::process::id(),
                    receipt.digest
                );
            }
            "install-check-unsettled" => {
                let error = inspect_approval().unwrap_err();
                assert_eq!(error, "receipt material missing");
                println!("N01_APPROVAL_RECEIPT pid={} {error}", std::process::id());
            }
            "install-check-activation" => {
                let result =
                    inspect_readonly(&state, USER, DEVICE, PAGE, APP, BASE_REQ, &trust, &head)
                        .unwrap();
                assert!(matches!(result, Inspection::Confirmed { build: 1, .. }));
                println!(
                    "N01_ACTIVATION_RECEIPT pid={} {result:?}",
                    std::process::id()
                );
            }
            _ => panic!("unexpected inspection mode {mode}"),
        }
        assert_eq!((tree_hashes(&install), tree_hashes(&head.dir)), before);
        return;
    }
    let receipt = matches!(
        mode,
        "install-confirm-approval" | "install-confirm-not-written"
    )
    .then(|| inspect_approval().unwrap());
    let mut host = open_host(&install);
    let open = issue(&mut host, "version.open", PAGE, BASE_REQ);
    let preview = issue(&mut host, "version.preview", PAGE, app_request);
    let enable = issue(&mut host, "version.enable", PAGE, app_request);
    match mode {
        "install-confirm-approval" | "install-confirm-not-written" => {
            let confirm = issue(&mut host, "version.confirm_first", PAGE, BASE_REQ);
            let queue = issue(&mut host, "conversation.queue", PAGE, BASE_REQ);
            let generate = issue(&mut host, "conversation.generate", PAGE, BASE_REQ);
            let reviewed = receipt.unwrap();
            let outcome = confirm_handoff_experimental(
                &mut host, &confirm, &queue, &generate, &open, &preview, &enable, APP, BASE_REQ,
                &reviewed, &trust, &head,
            );
            if mode == "install-confirm-not-written" {
                let error = outcome.unwrap_err();
                assert_eq!(error, "accepted upgrade receipt required");
                println!("N01_ACK pid={} {error}", std::process::id());
            } else {
                outcome.unwrap();
                let error = confirm_handoff_experimental(
                    &mut host, &confirm, &queue, &generate, &open, &preview, &enable, APP,
                    BASE_REQ, &reviewed, &trust, &head,
                )
                .unwrap_err();
                assert_eq!(error, "missing staged approval");
                println!(
                    "N01_ACK pid={} acknowledged=1 repeat=denied",
                    std::process::id()
                );
            }
        }
        "install-prepare-before-ack" => {
            let error = host
                .prepare_experimental(&enable, APP, BASE_REQ, &digest, &trust, &head)
                .unwrap_err();
            assert_eq!(error, "upgrade publication unacknowledged");
            println!("N01_PREPARE pid={} {error}", std::process::id());
        }
        "install-prepare" | "install-prepare-revision" => {
            host.preview_experimental(&preview, APP, app_request, &package, &digest, &trust, &head)
                .unwrap();
            host.prepare_experimental(&enable, APP, app_request, &digest, &trust, &head)
                .unwrap();
            println!(
                "N01_PREVIEW_PREPARE pid={} request={app_request}",
                std::process::id()
            );
        }
        "install-activate" => {
            let error = host
                .activate_experimental(&enable, APP, BASE_REQ, &digest, &trust, &head)
                .unwrap_err();
            assert_eq!(error, "activation head outcome unknown");
            println!("N01_ACTIVATE pid={} {error}", std::process::id());
        }
        "install-recover" => {
            let result = host
                .recover_experimental(&enable, APP, BASE_REQ, &digest, &trust, &head)
                .unwrap();
            assert!(matches!(
                result,
                RecoveryOutcome::Confirmed {
                    build: 1,
                    fence_changed: true,
                    ..
                }
            ));
            println!("N01_RECOVER pid={} {result:?}", std::process::id());
        }
        "install-repeat-activate" => {
            assert!(
                !host
                    .activate_experimental(&enable, APP, BASE_REQ, &digest, &trust, &head)
                    .unwrap()
            );
            println!("N01_ACTIVATE pid={} changed=false", std::process::id());
        }
        "install-check-base" => {
            let queue = issue(&mut host, "conversation.queue", PAGE, "new-first");
            let new_open = issue(&mut host, "version.open", PAGE, "new-first");
            assert!(
                conversation::enqueue(
                    &mut host,
                    &queue,
                    &new_open,
                    APP,
                    "new-first",
                    &creation(),
                    &trust
                )
                .is_err()
            );
            host.recover().unwrap();
            let open = issue(&mut host, "version.open", PAGE, BASE_REQ);
            assert_eq!(
                host.reopen_experimental(&open, APP, &digest, &trust, &head)
                    .unwrap()
                    .unwrap(),
                base
            );
            println!(
                "N01_PROTECTED_BASE pid={} rebuild_as_first=denied build=1",
                std::process::id()
            );
        }
        "install-stage-revision" => {
            let queue = issue(&mut host, "conversation.queue", PAGE, REQ);
            let generate = issue(&mut host, "conversation.generate", PAGE, REQ);
            handoff_experimental(
                &mut host,
                &queue,
                &generate,
                &open,
                &preview,
                &enable,
                APP,
                REQ,
                &revision(&hash(&base)),
                &package,
                &digest,
                &trust,
                &head,
            )
            .unwrap();
            println!("N01_UPGRADE_HANDOFF pid={} target=2", std::process::id());
        }
        _ => {
            let queue = issue(&mut host, "conversation.queue", PAGE, BASE_REQ);
            let generate = issue(&mut host, "conversation.generate", PAGE, BASE_REQ);
            let error = stage_first_experimental(
                &mut host, &queue, &generate, &open, &preview, &enable, APP, BASE_REQ, &package,
                &digest, &trust, &head,
            )
            .unwrap_err();
            let expected = match mode {
                "install-missing-init" => "missing history",
                "install-unapproved" => "first decision unavailable",
                "install-declined" => "first install not approved",
                "install-stage" | "install-not-written" => "activation head outcome unknown",
                "install-repeat-stage" => "first install requires a claimed creation request",
                _ => panic!("unexpected stage mode {mode}"),
            };
            assert_eq!(error, expected);
            println!(
                "N01_STAGE pid={} mode={mode} error={error}",
                std::process::id()
            );
        }
    }
}
