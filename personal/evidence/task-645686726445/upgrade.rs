    let first = fs::read(public_dir.join("v1.nshpkg")).unwrap();
    let base_digest = hash(&first);
    let prior: Value = serde_json::from_slice(&fs::read(job.join("model-create.json")).unwrap()).unwrap();
    let readonly = open_read_only(&db);
    let draft_before: String = readonly.query_row("SELECT inputs FROM drafts", [], |row| row.get(0)).unwrap();
    let writes_before = count(&db, "draft_audit");
    assert_eq!(writes_before, 8);
    live::phase("install-check-base", &sc, "N01_PROTECTED_BASE");
    live::generate(&job, "revision", &revision(&base_digest), Some(&prior["raw_plan"])).unwrap();
    live::sign_candidate(&job, "revision", 2, &release, &cert, &public);
    live::phase("install-approve-revision", &sc, "N01_DECISION");
    live::phase("install-stage-revision", &sc, "N01_UPGRADE_HANDOFF");
    live::phase("install-prepare-revision", &sc, "N01_PREVIEW_PREPARE");
    live::phase("activate", &sc, "ACTIVATED changed=true");
    let after: String = readonly.query_row("SELECT inputs FROM drafts", [], |row| row.get(0)).unwrap();
    assert_eq!(after, draft_before);
    assert_eq!(count(&db, "draft_audit"), writes_before);
    assert_eq!(count(&db, "activations"), 2);
    let initial_head = publishes(&sc.head);
    assert_eq!(initial_head.len(), 7); // First activation includes its unknown confirmation attempt.
    live::phase("n02-revision", &sc, "N02_REVISION_OK");
    assert_eq!(count(&db, "draft_audit"), 10);

    let target = env::var("PAWKO_REVOCATION_TARGET").unwrap();
    let index = match target.as_str() { "old" => 1, "current" => 2, _ => panic!("unknown revocation target") };
    let target_package = fs::read(public_dir.join(format!("v{index}.nshpkg"))).unwrap();
    let mut verifier = nsh_package::TrustStore::new();
    verifier.add_root(public);
    let identity = verifier.verify(&target_package, "").unwrap().sha256;
    let list = nsh_package::revoke(&root, 2, &[], &[identity]);
    fs::write(public_dir.join("v2-revocations.json"), list.to_json()).unwrap();
    live::phase("v2-hot", &sc, "REVISION_HOT_APPLIED");
    if target == "old" {
        live::phase("v2-reopen", &sc, "REVISION_REOPEN_OK");
        assert_eq!(count(&db, "draft_audit"), 12);
        assert_eq!(count(&db, "startup_attempts"), 5);
    } else {
        live::phase("v2-denied", &sc, "REVISION_REOPEN_DENIED");
        assert_eq!(count(&db, "draft_audit"), 10);
        assert_eq!(count(&db, "startup_attempts"), 4);
    }
    assert_eq!(count(&db, "activations"), 2);
    assert_eq!(publishes(&sc.head), initial_head);
    let installed: (i64, Vec<u8>) = readonly.query_row("SELECT build, package FROM current_versions", [], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
    assert_eq!(installed, (2, fs::read(public_dir.join("v2.nshpkg")).unwrap()));
    println!("REVISION_HOT_DONE target={target} current_build=2 activations=2 head_unchanged=true total_writes={}", count(&db, "draft_audit"));
