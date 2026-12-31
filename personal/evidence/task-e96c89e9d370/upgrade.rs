use super::*;
use pawko_personal_shared::experimental_activation::{
    Inspection, UpgradeAuthority, handoff_experimental, inspect_readonly,
};

const NEXT: &str = "revision-three";

impl UpgradeAuthority for HeadFiles {
    fn approved_upgrade(&self, prior: (u64, [u8; 32]), request: &str) -> Result<Vec<u8>, String> {
        if request != NEXT || self.pointer()? != prior {
            return Err("approval scope mismatch".into());
        }
        let approval: Value = serde_json::from_slice(
            &fs::read(self.dir.join("decision.json")).map_err(|_| "upgrade not approved")?,
        )
        .map_err(|_| "bad decision")?;
        if approval["prior"] != json!(prior) || approval["approved"] != true {
            return Err("upgrade not approved".into());
        }
        serde_json::to_vec(&approval["record"]).map_err(|e| e.to_string())
    }
    #[cfg(feature = "receipts")]
    fn hold_accepted_approval<'a>(&'a self, prior: (u64,[u8;32]), approved: &[u8])
        -> Result<Box<dyn pawko_personal_shared::experimental_activation::ApprovalLease+'a>,String> {
        receipt::hold(self,prior,approved)
    }
}

fn successor(arts: &Artifacts) -> ConversationRequest {
    ConversationRequest {
        prompt: "add a local summary".into(),
        base: Some(BaseVersion {
            build: 2,
            package_sha256: arts.hash2.clone(),
        }),
    }
}

fn trial(job: &Path, arts: &Artifacts, mode: &str) {
    let sc = setup_scenario(job, &format!("upgrade-{mode}"), arts);
    #[cfg(feature = "receipts")]
    let receipt_mode = mode.strip_prefix("receipt-");
    #[cfg(feature = "receipts")]
    let mode = match receipt_mode {
        Some("absent" | "unsettled") => "interrupted",
        Some(_) => "lost_approval",
        None => mode,
    };
    if mode == "floor" {
        copy_tree(&sc.install.join("trust"), &sc.head.join("previous-trust"));
    }
    if matches!(mode, "pending" | "started") {
        let fault = if mode == "pending" {
            "unknown-nowrite"
        } else {
            "unknown-write"
        };
        add_fault(&sc.head, "confirm", fault);
        child_ok(
            "activate_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", "unknown"),
            "ACTIVATE_ERROR",
        );
    } else {
        child_ok("activate", &sc.envs(), "ACTIVATED changed=true");
    }
    if mode == "floor" {
        let td = sc.install.join("trust");
        fs::rename(&td, sc.head.join("active-trust")).unwrap();
        fs::rename(sc.head.join("previous-trust"), &td).unwrap();
        assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    }
    let slot = installation_slot(&sc.install, &arts.root);
    let head = HeadFiles::new(sc.head.clone(), USER.into(), DEVICE.into(), slot.clone());
    let td = sc.install.join("trust");
    let t = TrustInput {
        directory: &td,
        root: &arts.root,
        approved: &arts.approved,
        runtime: "0.11.1",
    };
    let mut h = open_host(&sc.install);
    let revision = successor(arts);
    // Independent approval fixture commits the canonical bytes used by the queue.
    let source = json!({"base":{"build":2,"sha256":arts.hash2},"kind":"personal.conversation.v1","prompt":revision.prompt}).to_string();
    let stored = hash(source.as_bytes());
    let mut package = fs::read(job.join("public/v3.nshpkg")).unwrap();
    let attestation = hash(&package);
    let report: Value =
        serde_json::from_slice(&fs::read(job.join("public/signer-report.json")).unwrap()).unwrap();
    assert_eq!(report["v3_sha256"], attestation);
    let mut store = open_store(&td, StoreAccess::Existing).unwrap();
    store.add_root(arts.root.clone());
    let verified = verify(
        &store,
        &package,
        "",
        APP,
        &HostProfile::new(t.runtime),
        t.approved,
    )
    .unwrap();
    drop(store);
    let capabilities_digest = hash(
        verified
            .capabilities
            .as_ref()
            .unwrap()
            .to_string()
            .as_bytes(),
    );
    let operation = hash(
        format!(
            "personal-activation.v1\0{slot}\0{USER}\0{APP}\0{NEXT}\0{stored}\0{}",
            attestation
        )
        .as_bytes(),
    );
    let record = json!({
        "version": 4,
        "domain": "personal-build.v1",
        "installation": slot,
        "user": USER,
        "device": DEVICE,
        "authorization_page": PAGE,
        "app": APP,
        "request": NEXT,
        "request_digest": stored,
        "base_digest": arts.hash2,
        "base_build": 2,
        "target_build": 3,
        "output_digest": hash(verified.source.as_bytes()),
        "capabilities_digest": capabilities_digest,
        "package_digest": attestation,
        "phase": "approved",
        "operation": operation,
        "pending_digest": Value::Null,
    });
    let before = head.pointer().unwrap();
    let mut decision = json!({"prior":before,"record":record,"approved":true});
    match mode {
        "replay" => decision["record"]["version"] = json!(1),
        "decline" => decision["approved"] = json!(false),
        "capabilities" => {
            let mut requested = verified.capabilities.clone().unwrap();
            requested["network"]["hosts"] = json!(["denied.invalid"]);
            decision["record"]["capabilities_digest"] =
                json!(hash(requested.to_string().as_bytes()));
        }
        "corrupt" => {
            let last = package.len() - 1;
            package[last] ^= 1;
        }
        "wrong_base" => decision["record"]["base_digest"] = json!(arts.hash1),
        "marker" => {
            let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
            db.execute(
                "UPDATE experimental_activations SET pending_digest='bad'",
                [],
            )
            .unwrap();
        }
        _ => {}
    }
    if !matches!(mode, "offline" | "reconnect") {
        fs::write(sc.head.join("decision.json"), decision.to_string()).unwrap();
    }
    #[cfg(feature = "receipts")]
    if receipt_mode.is_some() {
        receipt::grant(&head, &decision);
    }
    let stale_callback = if mode == "happy" {
        let o = issue(&mut h, "version.open", PAGE, REQ);
        let st = issue(&mut h, "version.start", PAGE, REQ);
        let prepared = h
            .begin_start_experimental(&st, &o, APP, &arts.hash2, "synthetic-healthy", &t, &head)
            .unwrap();
        h.execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
            .unwrap();
        Some((st, prepared.lease))
    } else {
        None
    };
    let read = issue(&mut h, "draft.read", PAGE, REQ);
    let old = issue(&mut h, "draft.write", PAGE, REQ);
    h.execute(|s| s.rename_draft(&old, APP, "Offline title"))
        .unwrap();
    let draft = h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap();
    assert_eq!(draft.0, "Offline title");
    let open = issue(&mut h, "version.open", PAGE, REQ);
    let q = issue(&mut h, "conversation.queue", PAGE, NEXT);
    let g = issue(&mut h, "conversation.generate", PAGE, NEXT);
    let mut pv = issue(&mut h, "version.preview", PAGE, NEXT);
    let mut en = issue(&mut h, "version.enable", PAGE, NEXT);
    if matches!(mode, "offline" | "reconnect") {
        assert!(!sc.head.join("decision.json").exists());
        let old_bytes = h
            .reopen_experimental(&open, APP, &arts.hash2, &t, &head)
            .unwrap()
            .unwrap();
        assert_eq!(old_bytes, arts.v2);
    }
    if mode == "revoked" {
        h.execute(|s| s.revoke(&scope("version.enable", PAGE, NEXT)))
            .unwrap();
    }
    if mode == "lost_approval" {
        add_fault(&sc.head, "other", "unknown-write");
    }
    if mode == "interrupted" {
        add_fault(&sc.head, "other", "unknown-nowrite");
    }
    #[cfg(feature = "receipts")]
    if receipt_mode==Some("publish_exit") {
        drop(h);
        let out=run_child("receipt_publish_exit",&sc.envs());
        assert_eq!(out.status.code(),Some(85),"{}",output_text(&out));
        println!("RECEIPT_CHILD interrupted_after_approval=true code=85");
        receipt::reopen_case("publish_exit",&sc,arts,&head,&t,&draft,&package);
        return;
    }
    let stage = handoff_experimental(
        &mut h,
        &q,
        &g,
        &open,
        &pv,
        &en,
        APP,
        NEXT,
        &revision,
        &package,
        &hash(&package),
        &t,
        &head,
    );
    #[cfg(feature = "receipts")]
    if let Some(case) = receipt_mode {
        assert!(stage.unwrap_err().contains("unknown"));
        drop(h);
        receipt::reopen_case(case, &sc, arts, &head, &t, &draft, &package);
        return;
    }
    let stage = if mode == "reconnect" {
        assert_eq!(stage.unwrap_err(), "upgrade not approved");
        assert_eq!(head.pointer().unwrap(), before);
        assert_eq!(snapshot(&sc.install).current_package, arts.v2);
        drop(h);
        h = open_host(&sc.install);
        let read = issue(&mut h, "draft.read", PAGE, REQ);
        assert_eq!(
            h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap(),
            draft
        );
        fs::write(sc.head.join("decision.json"), decision.to_string()).unwrap();
        let open = issue(&mut h, "version.open", PAGE, REQ);
        let q = issue(&mut h, "conversation.queue", PAGE, NEXT);
        let g = issue(&mut h, "conversation.generate", PAGE, NEXT);
        en = issue(&mut h, "version.enable", PAGE, NEXT);
        pv = issue(&mut h, "version.preview", PAGE, NEXT);
        handoff_experimental(
            &mut h,
            &q,
            &g,
            &open,
            &pv,
            &en,
            APP,
            NEXT,
            &revision,
            &package,
            &hash(&package),
            &t,
            &head,
        )
    } else {
        stage
    };
    if !matches!(
        mode,
        "happy"
            | "reconnect"
            | "lost_confirmation"
            | "lost_pending"
            | "history"
            | "pending_commit"
            | "revoked_late"
    ) {
        let error = stage.unwrap_err();
        let reason = match mode {
            "offline" | "decline" => "upgrade not approved",
            "wrong_base" => "base mismatch",
            "capabilities" => "candidate mismatch",
            "corrupt" => "signature",
            "replay" => "approval version mismatch",
            "revoked" => "stale or denied",
            "pending" => "unconfirmed",
            "started" => "attempt mismatch",
            "marker" => "activation evidence",
            "floor" => "trust mismatch",
            "lost_approval" | "interrupted" => "unknown",
            _ => panic!("unexpected denial {mode}: {error}"),
        };
        assert!(error.contains(reason), "{mode}: {error}");
        assert_eq!(snapshot(&sc.install).current_package, arts.v2);
        assert_eq!(
            trust_floor(&sc.install, &arts.root),
            Some(if mode == "floor" { 1 } else { 2 })
        );
        if !matches!(mode, "lost_approval" | "interrupted") {
            assert_eq!(head.pointer().unwrap(), before);
            drop(h);
            if !matches!(mode, "pending" | "marker" | "floor" | "started") {
                child_ok("reopen", &sc.envs(), "REOPENED");
            } else {
                let evidence = inspect_readonly(
                    &sc.install.join("state.sqlite"),
                    USER,
                    DEVICE,
                    PAGE,
                    APP,
                    REQ,
                    &t,
                    &head,
                );
                if mode == "pending" {
                    assert!(matches!(
                        evidence,
                        Ok(Inspection::PendingCommitted {
                            build: 2,
                            version: 2,
                            ..
                        })
                    ));
                } else if mode == "started" {
                    assert!(matches!(
                        evidence,
                        Ok(Inspection::Confirmed {
                            build: 2,
                            version: 3,
                            ..
                        })
                    ));
                } else {
                    assert!(evidence.is_err());
                }
            }
        } else {
            assert_eq!(
                head.pointer().unwrap().0,
                if mode == "interrupted" { 3 } else { 4 }
            );
            drop(h);
            assert!(
                inspect_readonly(
                    &sc.install.join("state.sqlite"),
                    USER,
                    DEVICE,
                    PAGE,
                    APP,
                    NEXT,
                    &t,
                    &head
                )
                .is_err()
            );
        }
        let mut fresh = open_host(&sc.install);
        if matches!(mode, "lost_approval" | "interrupted") {
            let e = issue(&mut fresh, "version.enable", PAGE, NEXT);
            let denied = fresh
                .prepare_experimental(&e, APP, NEXT, &attestation, &t, &head)
                .unwrap_err();
            if mode == "lost_approval" {
                assert_eq!(denied, "upgrade publication unacknowledged");
            }
            fresh.recover().unwrap();
            assert_eq!(
                head.pointer().unwrap().0,
                if mode == "interrupted" { 3 } else { 4 }
            );
            let db = open_read_only(&sc.install.join("state.sqlite"));
            let status: String = db
                .query_row(
                    "SELECT status FROM requests WHERE request=?1",
                    [NEXT],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(status, "chat_handoff");
            assert_eq!(publishes(&sc.head).len(), 4);
        }
        let rd = issue(&mut fresh, "draft.read", PAGE, REQ);
        assert_eq!(
            fresh.execute(|s| s.open_draft(&rd, APP)).unwrap().unwrap(),
            draft
        );
        println!("UPGRADE_DENIED {mode} reason={error} old=2 draft=preserved");
        return;
    }
    stage.unwrap();
    assert_eq!(head.pointer().unwrap().0, 4);
    assert_eq!(snapshot(&sc.install).current_package, arts.v2);
    h.preview_experimental(&pv, APP, NEXT, &package, &attestation, &t, &head)
        .unwrap();
    if mode == "history" {
        fs::remove_file(sc.head.join("accepted.log")).unwrap();
        assert!(
            h.prepare_experimental(&en, APP, NEXT, &attestation, &t, &head)
                .unwrap_err()
                .contains("history")
        );
        println!("UPGRADE_HISTORY_MISSING_BLOCKED old=2");
        return;
    }
    h.prepare_experimental(&en, APP, NEXT, &attestation, &t, &head)
        .unwrap();
    if mode == "revoked_late" {
        h.execute(|s| s.revoke(&scope("version.enable", PAGE, NEXT)))
            .unwrap();
        assert!(
            h.activate_experimental(&en, APP, NEXT, &attestation, &t, &head)
                .unwrap_err()
                .contains("denied")
        );
        assert_eq!(head.pointer().unwrap().0, 4);
        assert_eq!(snapshot(&sc.install).current_package, arts.v2);
        assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
        println!("UPGRADE_REVOKED_AFTER_PREPARE blocked=true old=2");
        return;
    }
    if mode == "pending_commit" {
        add_fault(&sc.head, "confirm", "unknown-nowrite");
    }
    if mode == "lost_pending" {
        add_fault(&sc.head, "pending", "unknown-write");
    }
    if mode == "lost_confirmation" {
        add_fault(&sc.head, "confirm", "unknown-write");
    }
    let result = h.activate_experimental(&en, APP, NEXT, &attestation, &t, &head);
    if let Some((ticket, lease)) = stale_callback {
        assert!(result.unwrap());
        let (write, callback) = h
            .execute(|s| {
                Ok((
                    s.rename_draft(&old, APP, "late write"),
                    s.finish_start(&ticket, &lease, StartupOutcome::Failed, &t),
                ))
            })
            .unwrap();
        assert_eq!(write.unwrap_err(), "view version changed");
        assert_eq!(callback.unwrap_err(), "stale startup receipt");
        println!("UPGRADE_LATE_CALLBACK_DENIED stale_start=true");
    } else if mode == "reconnect" {
        assert!(result.unwrap());
    } else {
        assert!(result.unwrap_err().contains("unknown"));
    }
    drop(h);
    let log = publishes(&sc.head);
    let before_inspect = tree_hashes(&sc.head);
    let check = inspect_readonly(
        &sc.install.join("state.sqlite"),
        USER,
        DEVICE,
        PAGE,
        APP,
        NEXT,
        &t,
        &head,
    );
    assert_eq!(before_inspect, tree_hashes(&sc.head));
    let mut fresh = open_host(&sc.install);
    let e = issue(&mut fresh, "version.enable", PAGE, NEXT);
    if mode == "lost_pending" {
        assert!(check.is_err());
        assert_eq!(snapshot(&sc.install).current_package, arts.v2);
        assert!(
            fresh
                .activate_experimental(&e, APP, NEXT, &attestation, &t, &head)
                .is_err()
        );
        assert_eq!(publishes(&sc.head), log);
        println!("UPGRADE_PENDING_LOST blocked=true old=2 no_retry=true");
        return;
    }
    if mode == "pending_commit" {
        let Inspection::PendingCommitted {
            version,
            digest,
            build,
            pending_digest,
        } = check.unwrap()
        else {
            panic!("expected pending commit")
        };
        assert_eq!((version, build, &digest), (5, 3, &pending_digest));
        assert!(
            fresh
                .activate_experimental(&e, APP, NEXT, &attestation, &t, &head)
                .is_err()
        );
        assert_eq!(publishes(&sc.head), log);
        fresh.recover().unwrap();
        let e = issue(&mut fresh, "version.enable", PAGE, NEXT);
        let receipt = fresh
            .recover_experimental(&e, APP, NEXT, &attestation, &t, &head)
            .unwrap();
        assert_eq!(
            receipt,
            RecoveryOutcome::PendingConfirmed {
                version: 6,
                digest: head_snapshot(&sc.head).digest,
                build: 3,
                pending_digest,
                changed: true,
            }
        );
    } else {
        let current = head_snapshot(&sc.head);
        assert_eq!(
            check.unwrap(),
            Inspection::Confirmed {
                version: 6,
                build: 3,
                digest: current.digest,
                pending_digest: current.pending_digest.unwrap(),
            }
        );
    }
    if mode == "lost_confirmation" {
        assert!(
            fresh
                .activate_experimental(&e, APP, NEXT, &attestation, &t, &head)
                .is_err()
        );
        fresh.recover().unwrap();
        let e = issue(&mut fresh, "version.enable", PAGE, NEXT);
        let current = head_snapshot(&sc.head);
        assert_eq!(
            fresh
                .recover_experimental(&e, APP, NEXT, &attestation, &t, &head)
                .unwrap(),
            RecoveryOutcome::Confirmed {
                version: 6,
                digest: current.digest,
                build: 3,
                pending_digest: current.pending_digest.unwrap(),
                fence_changed: true
            }
        );
    }
    let o = issue(&mut fresh, "version.open", PAGE, NEXT);
    assert_eq!(
        fresh
            .reopen_experimental(&o, APP, &attestation, &t, &head)
            .unwrap()
            .unwrap(),
        package
    );
    let r = issue(&mut fresh, "draft.read", PAGE, NEXT);
    assert_eq!(
        fresh.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap(),
        draft
    );
    let e = issue(&mut fresh, "version.enable", PAGE, NEXT);
    assert!(
        !fresh
            .activate_experimental(&e, APP, NEXT, &attestation, &t, &head)
            .unwrap()
    );
    let after = publishes(&sc.head);
    assert!(after.starts_with(&log));
    assert_eq!(after.len(), if mode == "pending_commit" { 7 } else { 6 });
    if mode == "pending_commit" {
        assert_eq!(after[5]["outcome"], "unknown");
        assert!(after[5]["written_digest"].is_null());
    }
    let history = fs::read_to_string(sc.head.join("accepted.log")).unwrap();
    let accepted: Vec<Value> = history
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(accepted.len(), 6);
    for (index, entry) in accepted.iter().enumerate() {
        assert_eq!(entry["version"], index + 1);
    }
    assert_eq!(accepted[3]["phase"], "approved");
    assert_eq!(accepted[4]["phase"], "activation_pending");
    assert_eq!(accepted[5]["phase"], "confirmed");
    assert_eq!(accepted[5]["digest"], head_snapshot(&sc.head).digest);
    assert_eq!(log.len(), 6);
    assert_eq!(after[3]["phase"], "approved");
    assert_eq!(after[4]["phase"], "activation_pending");
    assert_eq!(after[5]["phase"], "confirmed");
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(3));
    let db = open_read_only(&sc.install.join("state.sqlite"));
    let count: i64 = db.query_row("SELECT count(*) FROM experimental_activations WHERE user=?1 AND app=?2 AND request IN (?3,?4)",params![USER,APP,REQ,NEXT],|r|r.get(0)).unwrap();
    assert_eq!(count, 2);
    println!(
        "UPGRADE_OK {mode} build=3 head=6 attempts={} accepted=6 activations=2 replay=false draft=preserved",
        after.len()
    );
}

pub(super) fn upgrade_matrix(job: &Path, arts: &Artifacts) {
    let pid = std::process::id().to_string();
    let images = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-p", &pid, "-a", "-d", "txt", "-Fn"])
        .output()
        .unwrap();
    assert!(images.status.success());
    let text = String::from_utf8(images.stdout).unwrap();
    assert!(text.contains("activation_transaction"));
    for name in ["libjvm", "libjli", "libjava", "libjni"] {
        assert!(!text.to_ascii_lowercase().contains(name));
    }
    println!(
        "UPGRADE_PROCESS pid={pid} loaded_text={} jvm_images=0",
        text.lines().filter(|l| l.starts_with('n')).count()
    );
    fs::write(job.join("process-images.txt"), text).unwrap();
    #[cfg(feature = "receipts")]
    for case in [
        "accepted",
        "absent",
        "unsettled",
        "missing",
        "conflict",
        "moved",
        "bad_package",
        "wrong_scope",
        "tampered",
        "expired",
        "denied",
        "missing_grant",
        "revoked",
        "wrong_action",
        "stale_review",
        "wrong_page",
        "wrong_task",
        "late",
        "rollback",
        "crash",
        "candidate",
        "other_operation",
        "legacy",
        "deadline_missing",
        "publish_exit",
        "mid_revoke",
        "old_token",
        "corrupt_status",
    ] {
        trial(job, arts, &format!("receipt-{case}"));
    }
    for mode in [
        "offline",
        "reconnect",
        "decline",
        "wrong_base",
        "capabilities",
        "corrupt",
        "replay",
        "revoked",
        "pending",
        "started",
        "marker",
        "floor",
        "lost_approval",
        "interrupted",
        "revoked_late",
        "pending_commit",
        "history",
        "lost_pending",
        "lost_confirmation",
        "happy",
    ] {
        trial(job, arts, mode);
    }
}

#[cfg(feature = "receipts")]
#[path = "../task-0b7ffcbd7bd7/receipt.rs"]
pub(super) mod receipt;
