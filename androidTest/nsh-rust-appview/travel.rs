//! Durable write and verified load observations for the isolated travel fixture.
use super::*;
use offline::REV;
#[cfg(not(any(feature = "n04", feature = "n06")))]
use offline::{TWO, TWO_HASH};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::path::Path;

pub fn install_audit(base: &Path) {
    draft_audit(base);
    let db = Connection::open(base.join("state.sqlite")).unwrap();
    // Match the fixed personal fixture's standalone first-install request, with no seeded draft.
    let source = "isolated signed N02 base fixture";
    assert_eq!(
        db.execute(
            "INSERT INTO requests VALUES (?1,?2,'install',?3,?4,'pending')",
            ["synthetic", APP, source, digest(source.as_bytes()).as_str()],
        )
        .unwrap(),
        1
    );
}

pub fn draft_audit(base: &Path) {
    let db = Connection::open(base.join("state.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE fixture_draft_writes(inputs TEXT NOT NULL);
        CREATE TRIGGER travel_draft_insert AFTER INSERT ON drafts
        BEGIN INSERT INTO fixture_draft_writes VALUES(NEW.inputs); END;
        CREATE TRIGGER travel_draft_update AFTER UPDATE ON drafts
        BEGIN INSERT INTO fixture_draft_writes VALUES(NEW.inputs); END;
        CREATE TRIGGER travel_draft_delete AFTER DELETE ON drafts
        BEGIN INSERT INTO fixture_draft_writes VALUES(OLD.inputs); END;",
    )
    .unwrap();
}

fn writes(base: &Path) -> u64 {
    let db =
        Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    db.query_row("SELECT count(*) FROM fixture_draft_writes", [], |row| {
        row.get(0)
    })
    .unwrap()
}

pub fn check_package(
    package: &nsh_engine::package::VerifiedPackage,
    build: u64,
    expected_source: &str,
) {
    assert_eq!(package.app.id, APP);
    assert_eq!(package.app.build, build);
    assert_eq!(package.app.version, build.to_string());
    assert_eq!(package.capabilities, approved());
    assert_eq!(digest(package.source.as_bytes()), expected_source);
    let code = if package.bytecode().is_some() {
        "signed-bytecode"
    } else {
        "verified-source"
    };
    log::warn!(
        "N01_VERIFIED_BUNDLE build={build} code={code} source={expected_source} run={RUN_ID}"
    );
}

pub fn snapshot(base: &Path, stage: &str, draft: &(String, String, String)) {
    let inputs: Value = serde_json::from_str(&draft.2).unwrap();
    log::warn!(
        "N01_DRAFT stage={stage} rows={} inputs={inputs} run={RUN_ID}",
        writes(base)
    );
}

pub fn receipt(s: &State, update: bool, value: &Value) {
    let inputs = &value["inputs"];
    let total = inputs["total"].as_u64().unwrap();
    let fixed = inputs["fixed"].as_u64().unwrap();
    let amounts = value["amounts"].as_array().unwrap();
    assert_eq!(inputs["ids"], json!(["adult1", "adult2", "child"]));
    assert!(fixed <= total);
    assert_eq!(amounts.len(), 3);
    assert_eq!(
        amounts.iter().map(|n| n.as_u64().unwrap()).sum::<u64>() + fixed,
        total
    );
    let op = if update { "update" } else { "open" };
    log::warn!(
        "N01_RECEIPT build={} op={op} rows={} value={value} run={RUN_ID}",
        s.build,
        writes(s.trust_dir.parent().unwrap())
    );
}

pub fn revision_status(base: &Path) -> Option<String> {
    let db =
        Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    db.query_row(
        "SELECT status FROM requests WHERE user='synthetic' AND app=?1 AND request=?2",
        [APP, REV],
        |row| row.get(0),
    )
    .optional()
    .unwrap()
}

pub fn revision_audit(base: &Path, candidates: i64, activations: i64) {
    let db =
        Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let (candidate_count, activation_count) = db.query_row(
        "SELECT (SELECT count(*) FROM candidates WHERE user='synthetic' AND app=?1 AND request=?2),
         (SELECT count(*) FROM activations WHERE user='synthetic' AND app=?1 AND request=?2)",
        [APP, REV], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
    ).unwrap();
    assert_eq!(
        (candidate_count, activation_count),
        (candidates, activations)
    );
}

#[cfg(not(any(feature = "n04", feature = "n06")))]
pub fn control(s: &mut State, action: &str) {
    if action.is_empty() || !s.healthy || !s.active || s.build != 1 {
        return;
    }
    let base = s.trust_dir.parent().unwrap();
    let root = nsh_package::PublicKey::from_base64(ROOT.trim()).unwrap();
    let approved = approved();
    let input = TrustInput {
        directory: &s.trust_dir,
        root: &root,
        approved: &approved,
        runtime: "0.11.1",
    };
    let before = writes(base);
    let h = &mut s.h;
    match action {
        "queue" => {
            let queue = issue(h, "draft.enqueue");
            h.execute(|v| v.enqueue(&queue, APP, REV)).unwrap();
            assert_eq!(revision_status(base).as_deref(), Some("pending"));
            revision_audit(base, 0, 0);
            log::warn!("N01_PENDING candidates=0 activations=0 run={RUN_ID}");
        }
        "resume" => {
            let preview = issue(h, "version.preview");
            h.execute(|v| v.preview_candidate(&preview, APP, REV, TWO, TWO_HASH, &input))
                .unwrap();
            revision_audit(base, 1, 0);
            let open = issue(h, "version.open");
            assert_eq!(
                h.execute(|v| v.reopen_version(&open, APP, EXPECTED_PACKAGE, &input))
                    .unwrap()
                    .as_deref(),
                Some(PACKAGE)
            );
            log::warn!("N01_PREVIEW prebuilt=1 candidates=1 activations=0 run={RUN_ID}");
        }
        "enable" => {
            revision_audit(base, 1, 0);
            let enable = issue(h, "version.enable");
            h.execute(|v| v.prepare_recovery(&enable, APP, REV, TWO_HASH, &input))
                .unwrap();
            assert!(
                h.execute(|v| v.resume_recovery(&enable, APP, REV, TWO_HASH, &input))
                    .unwrap()
            );
            assert!(
                !h.execute(|v| v.resume_recovery(&enable, APP, REV, TWO_HASH, &input))
                    .unwrap()
            );
            s.active = false;
            revision_audit(base, 1, 1);
            log::warn!("N01_APPROVED candidates=1 activations=1 repeat=0 run={RUN_ID}");
        }
        _ => return,
    }
    assert_eq!(writes(base), before);
}
