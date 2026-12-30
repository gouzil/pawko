use super::*;
use pawko_personal_shared::experimental_activation::UpgradeAuthority;

pub(super) const REQUEST: &str = "recover-after-revoke";

pub(super) fn request(base: &[u8]) -> ConversationRequest {
    ConversationRequest {
        prompt: "恢复使用本地旅行分账页，保留现有总额、车费和比例。".into(),
        base: Some(BaseVersion {
            build: 2,
            package_sha256: hash(base),
        }),
    }
}

fn stored(path: &Path) -> (String, String, String, i64) {
    open_read_only(path)
        .query_row(
            "SELECT title,source,inputs,(SELECT count(*) FROM draft_audit) FROM drafts",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap()
}

fn counts(db: &Path) -> Vec<i64> {
    [
        "requests",
        "current_versions",
        "candidates",
        "experimental_handoffs",
        "recovery_intents",
        "activations",
        "startup_attempts",
        "draft_audit",
    ]
    .into_iter()
    .map(|table| count(db, table))
    .collect()
}

pub(super) fn run(
    sc: &Scenario,
    release: &SecretKey,
    cert: &nsh_package::Certificate,
    root: &PublicKey,
) {
    let job = job_path();
    let state = sc.install.join("state.sqlite");
    let draft = stored(&state);
    let original_counts = counts(&state);
    assert_eq!(original_counts, [2, 1, 2, 2, 0, 2, 4, 10]);
    assert_eq!(
        serde_json::from_str::<Value>(&draft.2).unwrap(),
        json!({
            "total":30000,"fixed":0,"ids":["adult1","adult2","child"],"weights":[10,10,6]
        })
    );
    let trust = tree_hashes(&sc.install.join("trust"));
    let publications = publishes(&sc.head);
    let history = fs::read(sc.head.join("accepted.log")).unwrap();
    let pointer = fs::read(sc.head.join("head.json")).unwrap();
    live::phase("install-successor-inspect", sc, "RECOVERY_CONTROL_DONE");

    // The existing activation fixture signs build 3 from v2 plus this marker.
    let successor = job.join("built-successor/build");
    fs::create_dir_all(&successor).unwrap();
    let source = fs::read_to_string(job.join("public/bundle-2.js")).unwrap();
    fs::write(
        successor.join("bundle.js"),
        format!("{source}\n// synthetic revision three"),
    )
    .unwrap();
    fs::copy(
        job.join("public/capabilities.json"),
        successor.join("capabilities.json"),
    )
    .unwrap();
    live::sign_candidate(&job, "successor", 3, release, cert, root);
    live::phase(
        "install-successor-noapproval",
        sc,
        "SUCCESSOR_HANDOFF_BLOCKED",
    );
    live::phase(
        "install-successor-approve",
        sc,
        "SUCCESSOR_INDEPENDENT_APPROVAL",
    );
    live::phase(
        "install-successor-approved",
        sc,
        "SUCCESSOR_HANDOFF_BLOCKED",
    );
    assert_eq!(counts(&state), original_counts);
    assert_eq!(stored(&state), draft);
    assert_eq!(tree_hashes(&sc.install.join("trust")), trust);
    assert_eq!(publishes(&sc.head), publications);
    assert_eq!(fs::read(sc.head.join("accepted.log")).unwrap(), history);
    assert_eq!(fs::read(sc.head.join("head.json")).unwrap(), pointer);
    let (build, package): (i64, Vec<u8>) = open_read_only(&state)
        .query_row("SELECT build,package FROM current_versions", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(
        (build, package),
        (2, fs::read(job.join("public/v2.nshpkg")).unwrap())
    );
    println!(
        "SUCCESSOR_BOUNDARY_DONE current=2 floor=2 requests=2 candidates=2 handoffs=2 intents=0 activations=2 starts=4 writes=10 head_unchanged=true trust_unchanged=true draft={}",
        draft.2
    );
}

pub(super) fn child(mode: &str, job: &Path, install: &Path, head: &HeadFiles, root: &PublicKey) {
    let public = job.join("public");
    let state = install.join("state.sqlite");
    let approved =
        Some(serde_json::from_slice(&fs::read(public.join("capabilities.json")).unwrap()).unwrap());
    let trust = TrustInput {
        directory: &install.join("trust"),
        root,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut store = open_store(trust.directory, StoreAccess::Existing).unwrap();
    store.add_root(root.clone());
    let first = fs::read(public.join("v1.nshpkg")).unwrap();
    let second = fs::read(public.join("v2.nshpkg")).unwrap();
    let digest = hash(&second);
    let head_pointer = head.pointer().unwrap();
    assert_eq!(head_pointer.0, 6);
    assert_eq!(store.accepted_build(APP), Some(2));
    let revoked = store.verify(&second, "").unwrap_err().to_string();
    assert!(revoked.starts_with("revoked: package "));
    assert!(matches!(
        store.verify(&first, ""),
        Err(nsh_package::Error::Rollback {
            build: 1,
            accepted: 2,
            ..
        })
    ));
    if mode == "install-successor-inspect" {
        let mut h = ExclusiveHost::acquire(install, USER, DEVICE).unwrap();
        assert_eq!(h.execute(|_| Ok(())).unwrap_err(), "host recovery required");
        h.recover().unwrap();
        let grants: i64 = open_read_only(&state)
            .query_row("SELECT count(*) FROM authority_grants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(grants, 0);
        let read = issue(&mut h, "draft.read", "host-inspection", REQ);
        let draft = h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap();
        assert_eq!(draft.2, stored(&state).2);
        let enable = issue(&mut h, "version.enable", PAGE, REQ);
        let receipt = h
            .recover_experimental(&enable, APP, REQ, &digest, &trust, head)
            .unwrap_err();
        assert_eq!(receipt, revoked);
        println!(
            "RECOVERY_CONTROL_DONE pid={} host_recover=ok remaining_grants={grants} local_draft_read=ok experimental_recover={receipt:?} head=6 floor=2",
            std::process::id()
        );
        return;
    }

    let bytes = fs::read(public.join("v3.nshpkg")).unwrap();
    let target = verify(
        &store,
        &bytes,
        "",
        APP,
        &HostProfile::new(trust.runtime),
        trust.approved,
    )
    .unwrap();
    let attested = hash(&bytes);
    assert_eq!(target.app.build, 3);
    assert_eq!(
        target.source.as_bytes(),
        fs::read(public.join("bundle-3.js")).unwrap()
    );
    if mode == "install-successor-approve" {
        decision(
            head,
            &open_read_only(&state),
            &trust,
            &bytes,
            REQUEST,
            Some(&second),
            true,
        );
        println!(
            "SUCCESSOR_INDEPENDENT_APPROVAL pid={} version=7 build=3 published=false package={attested}",
            std::process::id()
        );
        return;
    }
    let approved_record = head.approved_upgrade(head_pointer, REQUEST);
    if mode == "install-successor-approved" {
        let record: Value = serde_json::from_slice(&approved_record.unwrap()).unwrap();
        assert_eq!(record["request"], REQUEST);
        assert_eq!(record["package_digest"], attested);
        assert_eq!(record["base_digest"], digest);
        assert_eq!(record["version"], 7);
    } else {
        assert_eq!(approved_record.unwrap_err(), "upgrade not approved");
    }
    let next = request(&second);
    let mut host = open_host(install);
    let queue = issue(&mut host, "conversation.queue", PAGE, REQUEST);
    let generate = issue(&mut host, "conversation.generate", PAGE, REQUEST);
    let open = issue(&mut host, "version.open", PAGE, REQ);
    let preview = issue(&mut host, "version.preview", PAGE, REQUEST);
    let enable = issue(&mut host, "version.enable", PAGE, REQUEST);
    let error = handoff_experimental(
        &mut host, &queue, &generate, &open, &preview, &enable, APP, REQUEST, &next, &bytes,
        &attested, &trust, head,
    )
    .unwrap_err();
    assert_eq!(error, revoked);
    drop(host);
    let inspection = inspect_handoff_readonly(
        &state, USER, DEVICE, PAGE, APP, REQUEST, &attested, &trust, head,
    )
    .unwrap_err();
    assert_eq!(inspection, "missing staged approval");
    println!(
        "SUCCESSOR_HANDOFF_BLOCKED pid={} mode={mode} build=3 candidate_verify=ok error={error:?} inspect={inspection:?} host_approval_confirmed=0 new_activations=0",
        std::process::id()
    );
}
