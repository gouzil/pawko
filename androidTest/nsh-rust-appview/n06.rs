//! Isolated N06 review and cold reopen using the signed fixture and existing host gates.
use super::*;
use nsh_package::{Error, PublicKey, Revocations, TrustStore};
use offline::{TWO, TWO_HASH};
use rusqlite::{Connection, OpenFlags};
use std::{fs, path::Path};

const EXPANDED: &[u8] = include_bytes!("../expanded.nshpkg");
const NEXT: &str = include_str!("../revoke-next.json");
const BOTH: &str = include_str!("../revoke-both.json");
const RUNTIME: &str = "0.11.1";
const OLDER: &str = "0.11.0";

fn case(base: &Path) -> String {
    match fs::read_to_string(base.join("n06-case")) {
        Ok(case) => case,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => panic!("read N06 case: {error}"),
    }
}

pub fn runtime(base: &Path) -> &'static str {
    if case(base) == "version" {
        OLDER
    } else {
        RUNTIME
    }
}

pub fn both_staged(base: &Path) -> bool {
    matches!(case(base).as_str(), "both" | "hot-current")
}

pub fn audit(base: &Path) -> Value {
    audit_candidate(base, false)
}

pub(super) fn audit_before_reopen(base: &Path, input: &TrustInput) -> Value {
    let hot = case(base) == "hot-next";
    if hot {
        assert!(matches!(
            trust(input).verify(TWO, ""),
            Err(Error::Revoked(_))
        ));
        log::warn!(
            "N06_HOT_CANDIDATE_COLD revocation_persisted=1 candidate_enabled=0 run={RUN_ID}"
        );
    }
    audit_candidate(base, hot)
}

pub(super) fn audit_candidate(base: &Path, previewed: bool) -> Value {
    let db =
        Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let (title, inputs, writes, starts, package): (String, String, i64, i64, Vec<u8>) = db
        .query_row(
            "SELECT title, inputs, (SELECT count(*) FROM fixture_draft_writes),
                (SELECT count(*) FROM startup_attempts WHERE outcome='healthy'),
                (SELECT package FROM current_versions WHERE user='synthetic' AND app=?1 AND build=1)
             FROM drafts WHERE user='synthetic' AND app=?1",
            [APP],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    assert_eq!(package, PACKAGE);
    for table in [
        "candidates",
        "recovery_intents",
        "activations",
        "startup_attempts",
    ] {
        let predicted = match table {
            "recovery_intents" => 0,
            "startup_attempts" => starts,
            "candidates" => 1 + i64::from(previewed),
            _ => 1,
        };
        let count: i64 = db
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, predicted, "{table}");
        let candidate_count: i64 = db
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE build=2"),
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            candidate_count,
            i64::from(table == "candidates" && previewed),
            "{table}"
        );
    }
    let inputs: Value = serde_json::from_str(&inputs).unwrap();
    json!({"title":title,"inputs":inputs,"writes":writes,"starts":starts})
}

pub(super) fn trust(t: &TrustInput) -> TrustStore {
    trust_for_build(t, 1)
}

pub(super) fn trust_for_build(t: &TrustInput, build: u64) -> TrustStore {
    let mut store = open_store(t.directory, StoreAccess::Existing).unwrap();
    store.add_root(t.root.clone());
    assert_eq!(store.accepted_build(APP), Some(build));
    store
}

fn apply_revocations(t: &TrustInput, text: &str, sequence: u64) {
    let mut store = trust(t);
    let update = store.update_revocations(Revocations::from_json(text).unwrap());
    match update {
        Ok(value) => assert_eq!(value, sequence),
        Err(Error::StaleRevocations { got, have }) if got == sequence && have == sequence => {}
        Err(error) => panic!("N06 revocation update: {error}"),
    }
    assert!(matches!(trust(t).verify(TWO, ""), Err(Error::Revoked(_))));
    log::warn!("N06_REVOCATIONS accepted_sequence={sequence} persisted=1 run={RUN_ID}");
}

pub fn control(s: &mut State, action: &str) {
    if !s.active
        || !s.healthy
        || s.build != 1
        || !matches!(action, "content" | "version" | "expanded" | "next" | "both")
    {
        return;
    }
    let base = s.trust_dir.parent().unwrap();
    let before = audit(base);
    if action == "both" {
        fs::write(base.join("n06-cold-snapshot"), before.to_string()).unwrap();
        fs::write(base.join("n06-case"), action).unwrap();
        s.active = false;
        s.outer.emit("caption", json!("双吊销待冷启动核对"));
        log::warn!("N06_BOTH_STAGED changes_to_running_trust=0 snapshot={before} run={RUN_ID}");
        return;
    }
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    let approved = approved();
    let profile = if action == "version" { OLDER } else { RUNTIME };
    let input = TrustInput {
        directory: &s.trust_dir,
        root: &root,
        approved: &approved,
        runtime: profile,
    };
    let open = issue(&mut s.h, "version.open");
    assert_eq!(
        s.h.execute(|v| v.reopen_version(&open, APP, EXPECTED_PACKAGE, &input))
            .unwrap()
            .as_deref(),
        Some(PACKAGE),
    );
    let enqueue = issue(&mut s.h, "draft.enqueue");
    let request = format!("n06-{action}");
    s.h.execute(|v| v.enqueue(&enqueue, APP, &request)).unwrap();
    assert_eq!(digest(TWO), TWO_HASH);
    let (phase, error, message) = if action == "content" {
        let mut delivered = TWO.to_vec();
        *delivered.last_mut().unwrap() ^= 1;
        let delivered_hash = digest(&delivered);
        assert_ne!(delivered_hash, TWO_HASH);
        let error = trust(&input).verify(&delivered, "").unwrap_err();
        log::warn!(
            "N06_TAMPER_VERIFY expected={TWO_HASH} observed={delivered_hash} sdk_error={error:?} run={RUN_ID}"
        );
        let preview = issue(&mut s.h, "version.preview");
        let error = s
            .h
            .execute(|v| v.preview_candidate(&preview, APP, &request, &delivered, TWO_HASH, &input))
            .unwrap_err();
        assert_eq!(error, "build attestation mismatch");
        assert_eq!(
            s.h.execute(|_| Ok(())).unwrap_err(),
            "host recovery required"
        );
        s.active = false;
        (
            "builder-digest",
            error,
            "候选内容与构建记录不符，更新已拒绝",
        )
    } else {
        let (candidate, hash, phase, message) = match action {
            "version" => (
                TWO,
                TWO_HASH,
                "candidate-runtime",
                "候选需要 NSH 0.11.1，目标配置为 0.11.0",
            ),
            "expanded" => (
                EXPANDED,
                env!("PAWKO_N06_EXPANDED"),
                "candidate-capabilities",
                "候选新增联网权限未经批准，更新已拒绝",
            ),
            "next" => {
                apply_revocations(&input, NEXT, 2);
                (
                    TWO,
                    TWO_HASH,
                    "candidate-revocation",
                    "候选已吊销，更新已拒绝",
                )
            }
            _ => unreachable!(),
        };
        assert_eq!(digest(candidate), hash);
        let preview = issue(&mut s.h, "version.preview");
        let error =
            s.h.execute(|v| v.preview_candidate(&preview, APP, &request, candidate, hash, &input))
                .unwrap_err();
        match action {
            "version" => assert!(
                error.contains("needs runtime 0.11.1") && error.contains("runs 0.11.0"),
                "{error}"
            ),
            "expanded" => assert_eq!(error, "capability approval mismatch"),
            "next" => assert_eq!(
                error,
                trust(&input).verify(TWO, "").unwrap_err().to_string()
            ),
            _ => unreachable!(),
        }
        assert_eq!(
            s.h.execute(|_| Ok(())).unwrap_err(),
            "host recovery required"
        );
        s.active = false;
        (phase, error, message)
    };
    assert_eq!(audit(base), before);
    fs::write(base.join("n06-case"), action).unwrap();
    log::warn!(
        "N06_REFUSAL case={action} phase={phase} profile={profile} error={error:?} user_choice=not_reached candidate=0 intent=0 enabled=0 start=0 draft_delta=0 run={RUN_ID}"
    );
    s.outer.emit("caption", json!(message));
}

pub fn blocked_reopen(context: &ComponentContext, base: PathBuf) -> MiniApp {
    let hot = case(&base) == "hot-current";
    let snapshot: Value =
        serde_json::from_slice(&fs::read(base.join("n06-cold-snapshot")).unwrap()).unwrap();
    assert_eq!(audit_candidate(&base, hot), snapshot);
    let trust_dir = base.join("trust");
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    let approved = approved();
    let input = TrustInput {
        directory: &trust_dir,
        root: &root,
        approved: &approved,
        runtime: RUNTIME,
    };
    let mut h = ExclusiveHost::acquire(&base, "synthetic", "device").unwrap();
    h.recover().unwrap();
    if hot {
        assert_eq!(trust(&input).verify(TWO, "").unwrap().app.build, 2);
    } else {
        apply_revocations(&input, BOTH, 3);
    }
    let error = trust(&input).verify(PACKAGE, "").unwrap_err();
    assert!(matches!(error, Error::Revoked(_)));
    let error = error.to_string();
    let read = issue(&mut h, "draft.read");
    let (title, _, inputs) = h.execute(|v| v.open_draft(&read, APP)).unwrap().unwrap();
    assert_eq!(json!(title), snapshot["title"]);
    assert_eq!(
        serde_json::from_str::<Value>(&inputs).unwrap(),
        snapshot["inputs"]
    );
    let open = issue(&mut h, "version.open");
    assert_eq!(
        h.execute(|v| v.reopen_version(&open, APP, EXPECTED_PACKAGE, &input))
            .unwrap_err(),
        error
    );
    h.recover().unwrap();
    let open = issue(&mut h, "version.open");
    let start = issue(&mut h, "version.start");
    assert_eq!(
        h.execute(|v| v.begin_start(&start, &open, APP, EXPECTED_PACKAGE, "n06-both", &input))
            .err(),
        Some(error.clone()),
    );
    assert_eq!(audit_candidate(&base, hot), snapshot);
    if hot {
        log::warn!(
            "N06_HOT_COLD current_revoked=1 candidate_revoked=0 candidate_enabled=0 startup_delta=0 draft_delta=0 snapshot={snapshot} run={RUN_ID}"
        );
    }
    log::warn!(
        "N06_BOTH_DENIED phase=base-reverification error={error:?} candidate={} enabled=0 old_start_delta=0 callback_delta=0 draft_delta=0 snapshot={snapshot} run={RUN_ID}",
        i64::from(hot)
    );
    let app = context
        .with_env(|env| {
            AppView::new(
                env,
                context.android_context().as_obj(),
                SurfaceOptions::default(),
            )
        })
        .unwrap();
    MiniApp {
        app,
        state: None,
        _health: None,
        #[cfg(feature = "protected-first")]
        first_context: None,
        blocked_context: Some(context.clone()),
        #[cfg(feature = "retained-app")]
        retained: retained::Controller::new(context),
    }
}
