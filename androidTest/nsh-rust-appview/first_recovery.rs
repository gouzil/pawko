//! Test controls for the two persisted first-install interruption points.
use super::*;
use pawko_personal_shared::experimental_activation::{
    ActivationHead, Inspection, RecoveryOutcome, inspect_readonly,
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

fn fence(base: &Path) -> String {
    db(base)
        .query_row(
            "SELECT state FROM experimental_attempts WHERE user=?1 AND app=?2 AND request=?3",
            [USER, APP, BASE_REQ],
            |r| r.get(0),
        )
        .unwrap()
}

pub(super) fn blocks_open(base: &Path) -> bool {
    if fence(base) == "confirmed" {
        return false;
    }
    assert_eq!(fence(base), "started");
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
    h.preview_experimental(
        preview,
        APP,
        BASE_REQ,
        PACKAGE,
        EXPECTED_PACKAGE,
        input,
        head,
    )
    .unwrap();
    h.prepare_experimental(enable, APP, BASE_REQ, EXPECTED_PACKAGE, input, head)
        .unwrap();
    // The fixed adapter publishes the confirmed record, then returns Unknown.
    fs::write(head.dir.join("fault-confirm"), "unknown-write").unwrap();
    let error = h
        .activate_experimental(enable, APP, BASE_REQ, EXPECTED_PACKAGE, input, head)
        .unwrap_err();
    assert_eq!(error, "activation head outcome unknown");
    assert_eq!(fence(base), "started");
    audit(base, head, "activation_reply_lost", 1, 3);
}

fn inspect(
    base: &Path,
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
        BASE_REQ,
        input,
        head,
    );
    assert_eq!(fingerprint(base), before);
    result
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
            let error = inspect(base, input, &UnavailableHead).unwrap_err();
            assert_eq!(error, "protected head unavailable");
            assert_eq!(fence(base), "started");
            audit(base, head, "activation_unknown", 1, 3);
            "启用结果待核实"
        }
        "inspect-activation" => {
            let receipt = inspect(base, input, head).unwrap();
            assert!(matches!(
                receipt,
                Inspection::Confirmed {
                    build: 1,
                    version: 3,
                    ..
                }
            ));
            assert_eq!(fence(base), "started");
            audit(base, head, "activation_confirmed_readonly", 1, 3);
            "已核对原启用回执 · 等待恢复"
        }
        "recover-activation" => {
            let receipt = inspect(base, input, head).unwrap();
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
            assert_eq!(fence(base), "confirmed");
            assert_eq!(tree_hashes(&head.dir), old_head);
            audit(base, head, "activation_fence_recovered", 1, 3);
            "已恢复原首版 · 可以重开"
        }
        _ => return None,
    })
}
