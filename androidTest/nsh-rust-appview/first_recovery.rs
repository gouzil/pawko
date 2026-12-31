//! Test controls for persisted first-install and upgrade interruptions.
use super::*;
use pawko_personal_shared::experimental_activation::{
    ActivationHead, ApprovalInspection, Inspection, RecoveryOutcome, inspect_readonly,
};

struct UnavailableHead;

impl ActivationHead for UnavailableHead {
    fn read(&self, _: &str, _: &str, _: &str) -> Result<(u64, [u8; 32], Vec<u8>), String> {
        Err("test receipt unavailable".into())
    }

    fn read_record(&self, _: &str, _: &str, _: &str, _: &str) -> Result<Vec<u8>, String> {
        Err("test receipt unavailable".into())
    }
}

fn fingerprint(base: &Path) -> String {
    hash(&serde_json::to_vec(&tree_hashes(base)).unwrap())
}

fn audit(base: &Path, head: &HeadFiles, stage: &str, activated: i64, publications: usize) {
    assert_eq!(audits(base), (1, 1, activated, 0, 0));
    assert_eq!(publishes(&head.dir).len(), publications);
    let ready = db(base)
        .query_row("SELECT acknowledged FROM experimental_handoffs WHERE user=?1 AND app=?2 AND request=?3",
                   [USER, APP, BASE_REQ], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(ready, activated);
    log::warn!(
        "N01_RECOVERY_PHASE stage={stage} approvals=1 acknowledged={ready} activations={activated} publications={publications} starts=0 writes=0 state={} run={RUN_ID}",
        fingerprint(base)
    );
}

fn fence(base: &Path, request: &str) -> String {
    db(base)
        .query_row(
            "SELECT state FROM experimental_attempts WHERE user=?1 AND app=?2 AND request=?3",
            [USER, APP, request],
            |r| r.get(0),
        )
        .unwrap()
}

pub(super) fn blocks_open(base: &Path, build: u64) -> bool {
    if build == 1
        && let Some(ack) = upgrade_ack(base)
    {
        log::warn!(
            "N01_UPGRADE_BOOT_BLOCK current=1 acknowledged={ack} state={} run={RUN_ID}",
            fingerprint(base)
        );
        return true;
    }
    let state = fence(base, if build == 1 { BASE_REQ } else { REQ });
    if state == "confirmed" {
        return false;
    }
    assert_eq!(state, "started");
    log::warn!(
        "N01_RECOVERY_BOOT_BLOCK state={} fence=started run={RUN_ID}",
        fingerprint(base)
    );
    true
}

pub(super) fn interrupt(
    h: &mut ExclusiveHost,
    preview: &Ticket,
    enable: &Ticket,
    base: &Path,
    input: &TrustInput,
    head: &HeadFiles,
) {
    interrupt_activation(h, preview, enable, BASE_REQ, input, head);
    assert_eq!(fence(base, BASE_REQ), "started");
    audit(base, head, "activation_reply_lost", 1, 3);
}

pub(super) fn interrupt_activation(
    h: &mut ExclusiveHost,
    preview: &Ticket,
    enable: &Ticket,
    request: &str,
    input: &TrustInput,
    head: &HeadFiles,
) {
    let (package, digest) = match request {
        BASE_REQ => (PACKAGE, EXPECTED_PACKAGE),
        REQ => (offline::TWO, offline::TWO_HASH),
        _ => unreachable!("unexpected activation request"),
    };
    h.preview_experimental(preview, APP, request, package, digest, input, head)
        .unwrap();
    h.prepare_experimental(enable, APP, request, digest, input, head)
        .unwrap();
    // The fixed adapter publishes the confirmed record, then returns Unknown.
    fs::write(head.dir.join("fault-confirm"), "unknown-write").unwrap();
    let error = h
        .activate_experimental(enable, APP, request, digest, input, head)
        .unwrap_err();
    assert_eq!(error, "activation head outcome unknown");
}

fn inspect(
    base: &Path,
    request: &str,
    input: &TrustInput,
    head: &dyn ActivationHead,
) -> Result<Inspection, String> {
    let before = fingerprint(base);
    let result = inspect_readonly(
        &base.join("state.sqlite"),
        USER,
        DEVICE,
        PAGE,
        APP,
        request,
        input,
        head,
    );
    assert_eq!(fingerprint(base), before);
    result
}

fn upgrade_ack(base: &Path) -> Option<i64> {
    db(base)
        .query_row(
            "SELECT acknowledged FROM experimental_handoffs WHERE user=?1 AND app=?2 AND request=?3",
            [USER, APP, REQ],
            |r| r.get(0),
        )
        .optional()
        .unwrap()
}

pub(super) fn upgrade_audit(
    base: &Path,
    input: &TrustInput,
    head: &HeadFiles,
    stage: &str,
    build: u64,
    ack: i64,
) {
    let sql = db(base);
    let current: (u64, Vec<u8>) = sql
        .query_row(
            "SELECT build,package FROM current_versions WHERE user=?1 AND app=?2",
            [USER, APP],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(current.0, build);
    let package = if build == 1 {
        EXPECTED_PACKAGE
    } else {
        offline::TWO_HASH
    };
    assert_eq!(hash(&current.1), package);
    let mut trust = open_store(input.directory, StoreAccess::Existing).unwrap();
    trust.add_root(input.root.clone());
    assert_eq!(trust.accepted_build(APP), Some(build));
    assert_eq!(upgrade_ack(base), Some(ack));
    let activation = |request| {
        sql.query_row(
            "SELECT build,package_digest FROM experimental_activations WHERE user=?1 AND app=?2 AND request=?3",
            [USER, APP, request],
            |r| Ok((r.get::<_, u64>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .unwrap()
    };
    assert_eq!(activation(BASE_REQ), Some((1, EXPECTED_PACKAGE.into())));
    let newer = build == 2;
    assert_eq!(
        activation(REQ),
        newer.then(|| (2, offline::TWO_HASH.into()))
    );
    if stage == "activation_reply_lost" {
        assert_eq!(fence(base, REQ), "started");
    }
    let (requests, candidates, activations, starts, writes) = audits(base);
    assert_eq!((requests, candidates, activations), (2, 2, build as i64));
    assert_eq!(starts, 2);
    let publishes = publishes(&head.dir);
    assert_eq!(publishes.len(), if newer { 6 } else { 4 });
    let approval = publishes[3]["written_digest"].as_str().unwrap();
    let draft: (String, String, String) = sql
        .query_row(
            "SELECT title,source,inputs FROM drafts WHERE user=?1 AND app=?2",
            [USER, APP],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    log::warn!(
        "N01_UPGRADE_PHASE stage={stage} current={build} floor={build} package={package} approval={approval} acknowledged={ack} activations_v1=1 activations_v2={} publications={} starts={starts} writes={writes} draft={} state={} run={RUN_ID}",
        u8::from(newer),
        publishes.len(),
        hash(&serde_json::to_vec(&draft).unwrap()),
        fingerprint(base)
    );
}

fn approved_upgrade(base: &Path, input: &TrustInput, head: &HeadFiles) -> ApprovalInspection {
    let before = fingerprint(base);
    let receipt = inspect_handoff_readonly(
        &base.join("state.sqlite"),
        USER,
        DEVICE,
        PAGE,
        APP,
        REQ,
        offline::TWO_HASH,
        input,
        head,
    )
    .unwrap();
    assert_eq!(fingerprint(base), before);
    assert_eq!(receipt.publication, ApprovalPublication::Accepted);
    assert_eq!((receipt.build, receipt.version), (2, 4));
    assert_eq!(receipt.package_digest, offline::TWO_HASH);
    assert_eq!(publishes(&head.dir)[3]["written_digest"], receipt.digest);
    receipt
}

fn confirmed_upgrade(base: &Path, input: &TrustInput, head: &HeadFiles) -> (String, String) {
    let receipt = inspect(base, REQ, input, head).unwrap();
    let Inspection::Confirmed {
        build: 2,
        version: 6,
        digest,
        pending_digest,
    } = receipt
    else {
        panic!("unexpected upgrade receipt: {receipt:?}");
    };
    let log = publishes(&head.dir);
    assert_eq!(log[5]["written_digest"], digest);
    assert_eq!(log[4]["written_digest"], pending_digest);
    log::warn!(
        "N01_UPGRADE_RECEIPT build=2 version=6 digest={digest} pending={pending_digest} run={RUN_ID}"
    );
    (digest, pending_digest)
}

fn upgrade_control(
    base: &Path,
    action: &str,
    input: &TrustInput,
    head: &HeadFiles,
) -> Option<&'static str> {
    Some(match action {
        "inspect-upgrade-approval" => {
            approved_upgrade(base, input, head);
            upgrade_audit(base, input, head, "approval_readonly", 1, 0);
            "已核对升级批准 · 等待显式确认"
        }
        "probe-old" => {
            let ack = upgrade_ack(base).unwrap();
            let mut h = reopen_host(base);
            let open = ticket(&mut h, BASE_REQ, "version.open");
            let reason = h
                .reopen_experimental(&open, APP, EXPECTED_PACKAGE, input, head)
                .unwrap_err();
            let (stage, expected, build) = if ack == 0 {
                ("old_blocked_approval", "activation outcome unconfirmed", 1)
            } else {
                ("old_blocked_activation", "current attestation mismatch", 2)
            };
            assert_eq!(reason, expected);
            log::warn!("N01_UPGRADE_OLD_OPEN denied={reason:?} run={RUN_ID}");
            upgrade_audit(base, input, head, stage, build, ack);
            "旧版冷开被保护校验拒绝"
        }
        "confirm-upgrade" => {
            let reviewed = approved_upgrade(base, input, head);
            let old_head = tree_hashes(&head.dir);
            let mut h = reopen_host(base);
            let confirm = ticket(&mut h, REQ, "version.confirm_upgrade");
            let queue = ticket(&mut h, REQ, "conversation.queue");
            let generate = ticket(&mut h, REQ, "conversation.generate");
            let open = ticket(&mut h, BASE_REQ, "version.open");
            let preview = ticket(&mut h, REQ, "version.preview");
            let enable = ticket(&mut h, REQ, "version.enable");
            confirm_handoff_experimental(
                &mut h, &confirm, &queue, &generate, &open, &preview, &enable, APP, REQ, &reviewed,
                input, head,
            )
            .unwrap();
            assert_eq!(tree_hashes(&head.dir), old_head);
            upgrade_audit(base, input, head, "approval_confirmed", 1, 1);
            "升级批准已确认 · 新版未启用"
        }
        "enable-upgrade" => {
            assert_eq!(upgrade_ack(base), Some(1));
            let mut h = reopen_host(base);
            let preview = ticket(&mut h, REQ, "version.preview");
            let enable = ticket(&mut h, REQ, "version.enable");
            activate(
                &mut h,
                &preview,
                &enable,
                REQ,
                offline::TWO,
                offline::TWO_HASH,
                input,
                head,
            );
            assert_eq!(fence(base, REQ), "confirmed");
            upgrade_audit(base, input, head, "activation_enabled", 2, 1);
            "新版已启用一次"
        }
        "inspect-upgrade-unknown" => {
            assert_eq!(
                inspect(base, REQ, input, &UnavailableHead).unwrap_err(),
                "protected head unavailable"
            );
            assert_eq!(fence(base, REQ), "started");
            upgrade_audit(base, input, head, "activation_unknown", 2, 1);
            "改版启用结果待核实"
        }
        "inspect-upgrade-activation" => {
            confirmed_upgrade(base, input, head);
            assert_eq!(fence(base, REQ), "started");
            upgrade_audit(base, input, head, "activation_readonly", 2, 1);
            "已核对原升级启用回执 · 等待恢复"
        }
        "recover-upgrade" => {
            let (digest, pending_digest) = confirmed_upgrade(base, input, head);
            let old_head = tree_hashes(&head.dir);
            let mut h = reopen_host(base);
            let enable = ticket(&mut h, REQ, "version.enable");
            assert_eq!(
                h.recover_experimental(&enable, APP, REQ, offline::TWO_HASH, input, head)
                    .unwrap(),
                RecoveryOutcome::Confirmed {
                    version: 6,
                    digest,
                    build: 2,
                    pending_digest,
                    fence_changed: true
                },
            );
            assert_eq!(fence(base, REQ), "confirmed");
            assert_eq!(tree_hashes(&head.dir), old_head);
            upgrade_audit(base, input, head, "activation_recovered", 2, 1);
            "已恢复原新版 · 可以重开"
        }
        _ => return None,
    })
}

pub(super) fn control(
    base: &Path,
    action: &str,
    input: &TrustInput,
    head: &HeadFiles,
) -> Option<&'static str> {
    Some(match action {
        "inspect-approval" => {
            let before = fingerprint(base);
            let receipt = inspect_handoff_readonly(
                &base.join("state.sqlite"),
                USER,
                DEVICE,
                PAGE,
                APP,
                BASE_REQ,
                EXPECTED_PACKAGE,
                input,
                head,
            )
            .unwrap();
            assert_eq!(fingerprint(base), before);
            assert_eq!(receipt.publication, ApprovalPublication::Accepted);
            assert_eq!(receipt.build, 1);
            assert_eq!(receipt.package_digest, EXPECTED_PACKAGE);
            audit(base, head, "approval_accepted", 0, 1);
            "已有批准回执 · 等待显式确认"
        }
        "inspect-unknown" => {
            let error = inspect(base, BASE_REQ, input, &UnavailableHead).unwrap_err();
            assert_eq!(error, "protected head unavailable");
            assert_eq!(fence(base, BASE_REQ), "started");
            audit(base, head, "activation_unknown", 1, 3);
            "启用结果待核实"
        }
        "inspect-activation" => {
            let receipt = inspect(base, BASE_REQ, input, head).unwrap();
            assert!(matches!(
                receipt,
                Inspection::Confirmed {
                    build: 1,
                    version: 3,
                    ..
                }
            ));
            assert_eq!(fence(base, BASE_REQ), "started");
            audit(base, head, "activation_confirmed_readonly", 1, 3);
            "已核对原启用回执 · 等待恢复"
        }
        "recover-activation" => {
            let receipt = inspect(base, BASE_REQ, input, head).unwrap();
            assert!(matches!(
                receipt,
                Inspection::Confirmed {
                    build: 1,
                    version: 3,
                    ..
                }
            ));
            let old_head = tree_hashes(&head.dir);
            let mut h = reopen_host(base);
            let enable = ticket(&mut h, BASE_REQ, "version.enable");
            let recovered = h
                .recover_experimental(&enable, APP, BASE_REQ, EXPECTED_PACKAGE, input, head)
                .unwrap();
            assert!(matches!(
                recovered,
                RecoveryOutcome::Confirmed {
                    build: 1,
                    version: 3,
                    fence_changed: true,
                    ..
                }
            ));
            assert_eq!(fence(base, BASE_REQ), "confirmed");
            assert_eq!(tree_hashes(&head.dir), old_head);
            audit(base, head, "activation_fence_recovered", 1, 3);
            "已恢复原首版 · 可以重开"
        }
        _ => return upgrade_control(base, action, input, head),
    })
}
