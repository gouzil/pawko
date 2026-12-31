use super::*;
use pawko_personal_shared::{
    experimental_activation::{ActivationHead, UpgradeAuthority},
    recovery::StartupState,
};

pub(crate) const REQUEST: &str = "startup-successor";

pub(super) fn request(base: &[u8]) -> ConversationRequest {
    ConversationRequest {
        prompt: "升级本地旅行分账页，保留总额、车费和比例。".into(),
        base: Some(BaseVersion {
            build: 2,
            package_sha256: hash(base),
        }),
    }
}

fn draft(db: &Path) -> (String, String, String, i64) {
    open_read_only(db)
        .query_row(
            "SELECT title,source,inputs,(SELECT count(*) FROM draft_audit) FROM drafts",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap()
}

fn counts(db: &Path) -> [i64; 6] {
    [
        "requests",
        "candidates",
        "experimental_handoffs",
        "recovery_intents",
        "activations",
        "startup_attempts",
    ]
    .map(|table| count(db, table))
}

fn case() -> String {
    let case = env::var("PAWKO_STARTUP_CASE").unwrap();
    assert!(matches!(case.as_str(), "healthy" | "failed"));
    case
}

pub(super) fn run(
    sc: &Scenario,
    release: &SecretKey,
    cert: &nsh_package::Certificate,
    root: &PublicKey,
) {
    let case = case();
    let failed = case == "failed";
    let job = job_path();
    let db = sc.install.join("state.sqlite");
    let saved = draft(&db);
    assert_eq!(saved.3, 10);
    assert_eq!(
        serde_json::from_str::<Value>(&saved.2).unwrap(),
        json!({"total":30000,"fixed":0,"ids":["adult1","adult2","child"],"weights":[10,10,6]})
    );
    let accepted = fs::read(sc.head.join("accepted.log")).unwrap();
    let published = publishes(&sc.head);
    let trust = tree_hashes(&sc.install.join("trust"));
    if failed {
        live::phase("v2-startup-failure", sc, "V2_STARTUP_FAILURE");
    }
    live::phase("install-successor-inspect", sc, "V2_BASE_STATE");
    let prior_counts = [2, 2, 2, 0, 2, if failed { 4 } else { 3 }];
    assert_eq!(counts(&db), prior_counts);
    assert_eq!(draft(&db), saved);
    assert_eq!(tree_hashes(&sc.install.join("trust")), trust);

    // Reuse the existing synthetic build 3 signing payload.
    let source = job.join("built-successor/build");
    fs::create_dir_all(&source).unwrap();
    fs::write(
        source.join("bundle.js"),
        format!(
            "{}\n// synthetic revision three",
            fs::read_to_string(job.join("public/bundle-2.js")).unwrap()
        ),
    )
    .unwrap();
    fs::copy(
        job.join("public/capabilities.json"),
        source.join("capabilities.json"),
    )
    .unwrap();
    live::sign_candidate(&job, "successor", 3, release, cert, root);

    live::phase(
        "install-successor-noapproval",
        sc,
        "SUCCESSOR_HANDOFF_DENIED",
    );
    assert_eq!(counts(&db), prior_counts);
    assert_eq!(publishes(&sc.head), published);
    live::phase("install-successor-approve", sc, "N01_DECISION");
    assert_eq!(counts(&db), prior_counts);
    assert_eq!(publishes(&sc.head), published);
    let handoff_marker = if failed {
        "SUCCESSOR_HANDOFF_DENIED"
    } else {
        "SUCCESSOR_STAGED"
    };
    live::phase("install-successor-approved", sc, handoff_marker);
    assert_eq!(draft(&db), saved);
    let build = if failed {
        assert_eq!(counts(&db), prior_counts);
        assert_eq!(publishes(&sc.head), published);
        assert_eq!(fs::read(sc.head.join("accepted.log")).unwrap(), accepted);
        assert_eq!(tree_hashes(&sc.install.join("trust")), trust);
        2
    } else {
        assert_eq!(counts(&db), [3, 3, 3, 0, 2, 3]);
        assert_eq!(publishes(&sc.head).len(), published.len() + 1);
        live::phase(
            "install-successor-activate",
            sc,
            "V3_ACTIVATION changed=true",
        );
        let confirmation = publishes(&sc.head);
        assert_eq!(confirmation.len(), published.len() + 3);
        live::phase(
            "install-successor-repeat",
            sc,
            "V3_ACTIVATION changed=false",
        );
        assert_eq!(publishes(&sc.head), confirmation);
        assert_eq!(draft(&db), saved);
        assert_eq!(counts(&db), [3, 3, 3, 0, 3, 3]);
        live::phase("v3-open", sc, "V3_PAGE_OK");
        let dragged = draft(&db);
        assert_eq!(
            (&dragged.0, &dragged.1, dragged.3),
            (&saved.0, &saved.1, 11)
        );
        live::phase("v3-reopen", sc, "V3_PAGE_OK");
        assert_eq!(draft(&db), dragged);
        assert_eq!(counts(&db), [3, 3, 3, 0, 3, 5]);
        3
    };
    let (current, package): (u64, Vec<u8>) = open_read_only(&db)
        .query_row("SELECT build,package FROM current_versions", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(
        (current, package),
        (
            build,
            fs::read(job.join(format!("public/v{build}.nshpkg"))).unwrap()
        )
    );
    assert_eq!(trust_floor(&sc.install, root), Some(build));
    let (_, _, input, writes) = draft(&db);
    let head = HeadFiles::new(
        sc.head.clone(),
        USER.into(),
        DEVICE.into(),
        installation_slot(&sc.install, root),
    );
    assert_eq!(head.pointer().unwrap().0, 3 * build);
    println!(
        "STARTUP_SUCCESSOR_DONE case={case} current={build} floor={build} counts={:?} writes={writes} draft={input}",
        counts(&db)
    );
}

pub(super) fn child(mode: &str, job: &Path, install: &Path, head: &HeadFiles, root: &PublicKey) {
    let public = job.join("public");
    let db = install.join("state.sqlite");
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
    let failed = case() == "failed";
    let before = head.pointer().unwrap();
    let mut host = open_host(install);
    let base = fs::read(public.join("v2.nshpkg")).unwrap();
    if mode == "install-successor-inspect" {
        let status = issue(&mut host, "version.status", PAGE, REQ);
        let actual = host.execute(|s| s.startup_state(&status, APP)).unwrap();
        let expected = if failed {
            StartupState::Failed
        } else {
            StartupState::Eligible
        };
        assert_eq!(actual, Some(expected));
        let base_verified = verify(
            &store,
            &base,
            "",
            APP,
            &HostProfile::new(trust.runtime),
            trust.approved,
        )
        .unwrap();
        assert_eq!(
            (base_verified.app.build, store.accepted_build(APP), before.0),
            (2, Some(2), 6)
        );
        let open = issue(&mut host, "version.open", PAGE, REQ);
        let result = host.reopen_experimental(&open, APP, &hash(&base), &trust, head);
        let reopen = if failed {
            let error = result.unwrap_err();
            assert_eq!(error, "startup failed; version disabled");
            error
        } else {
            assert_eq!(result.unwrap().unwrap(), base);
            "ok".into()
        };
        println!(
            "V2_BASE_STATE pid={} startup={actual:?} verify=ok head=6 floor=2 reopen={reopen:?}",
            std::process::id()
        );
        return;
    }

    let package = fs::read(public.join("v3.nshpkg")).unwrap();
    let digest = hash(&package);
    let v = verify(
        &store,
        &package,
        "",
        APP,
        &HostProfile::new(trust.runtime),
        trust.approved,
    )
    .unwrap();
    assert_eq!(v.app.build, 3);
    assert_eq!(
        v.source.as_bytes(),
        fs::read(public.join("bundle-3.js")).unwrap()
    );
    let enable = issue(&mut host, "version.enable", PAGE, REQUEST);
    if matches!(
        mode,
        "install-successor-activate" | "install-successor-repeat"
    ) {
        if mode == "install-successor-activate" {
            let preview = issue(&mut host, "version.preview", PAGE, REQUEST);
            host.preview_experimental(&preview, APP, REQUEST, &package, &digest, &trust, head)
                .unwrap();
            host.prepare_experimental(&enable, APP, REQUEST, &digest, &trust, head)
                .unwrap();
        }
        let changed = host
            .activate_experimental(&enable, APP, REQUEST, &digest, &trust, head)
            .unwrap();
        assert_eq!(changed, mode == "install-successor-activate");
        println!("V3_ACTIVATION changed={changed} pid={}", std::process::id());
        return;
    }
    assert_eq!(before.0, 6);
    if mode == "install-successor-approve" {
        decision(
            head,
            &open_read_only(&db),
            &trust,
            &package,
            REQUEST,
            Some(&base),
            true,
        );
        return;
    }
    let has_approval = mode == "install-successor-approved";
    let approved_record = head.approved_upgrade(before, REQUEST);
    if has_approval {
        let record: Value = serde_json::from_slice(&approved_record.unwrap()).unwrap();
        assert_eq!(record["request"], REQUEST);
        assert_eq!(record["package_digest"], digest);
        assert_eq!(record["base_digest"], hash(&base));
        assert_eq!(record["version"], 7);
    } else {
        assert_eq!(approved_record.unwrap_err(), "upgrade not approved");
    }
    let queue = issue(&mut host, "conversation.queue", PAGE, REQUEST);
    let generate = issue(&mut host, "conversation.generate", PAGE, REQUEST);
    let open = issue(&mut host, "version.open", PAGE, REQ);
    let preview = issue(&mut host, "version.preview", PAGE, REQUEST);
    let result = handoff_experimental(
        &mut host,
        &queue,
        &generate,
        &open,
        &preview,
        &enable,
        APP,
        REQUEST,
        &request(&base),
        &package,
        &digest,
        &trust,
        head,
    );
    drop(host);
    let receipt =
        inspect_handoff_readonly(&db, USER, DEVICE, PAGE, APP, REQUEST, &digest, &trust, head);
    if failed || !has_approval {
        let error = result.unwrap_err();
        let expected = if failed {
            "startup failed; version disabled"
        } else {
            "upgrade not approved"
        };
        assert_eq!(error, expected);
        let receipt = receipt.unwrap_err();
        assert_eq!(receipt, "missing staged approval");
        assert_eq!(head.pointer().unwrap(), before);
        println!(
            "SUCCESSOR_HANDOFF_DENIED pid={} case={} approved={has_approval} candidate_verify=ok error={error:?} receipt={receipt:?} new_activations=0",
            std::process::id(),
            case()
        );
    } else {
        result.unwrap();
        // A synchronous handoff has already acknowledged the approval.
        assert_eq!(receipt.unwrap_err(), "missing staged approval");
        let (acknowledged, raw): (i64, Vec<u8>) = open_read_only(&db)
            .query_row("SELECT acknowledged,approved FROM experimental_handoffs WHERE user=?1 AND app=?2 AND request=?3",
                params![USER, APP, REQUEST], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        let (accepted, record) = head.accepted_at(USER, DEVICE, &head.install, 7).unwrap();
        assert_eq!(acknowledged, 1);
        assert_eq!(raw, record);
        assert_eq!(head.pointer().unwrap(), (7, accepted));
        assert_eq!(
            serde_json::from_slice::<Value>(&record).unwrap()["package_digest"],
            digest
        );
        assert_eq!(count(&db, "activations"), 2);
        println!(
            "SUCCESSOR_STAGED pid={} approval_head=7 acknowledged=1 package={digest} new_activations=0",
            std::process::id()
        );
    }
}
