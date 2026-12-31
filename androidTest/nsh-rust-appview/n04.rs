//! Authorization observations in the isolated Android host.
use super::*;
use nsh_package::{App, Contents, HostProfile, SecretKey, TrustStore, build, certify};
use rusqlite::{Connection, OpenFlags};

const EXPANDED_BUILD: u64 = 3;

pub fn configure(
    verified: &nsh_engine::package::VerifiedPackage,
    grants: &str,
) -> Result<Bundle, String> {
    let mut bundle = Bundle::from_package(verified)?;
    bundle.policy.granted = Some(nsh_engine::parse_capabilities(grants)?);
    Ok(bundle)
}

fn audit(db: &Connection) -> (String, i64, i64, i64, i64, i64) {
    db.query_row(
        "SELECT inputs, (SELECT count(*) FROM fixture_draft_writes),
          (SELECT count(*) FROM startup_attempts WHERE user='synthetic' AND app=?1),
          (SELECT count(*) FROM candidates WHERE user='synthetic' AND app=?1 AND build=?2),
          (SELECT count(*) FROM recovery_intents WHERE user='synthetic' AND app=?1 AND build=?2),
          (SELECT count(*) FROM activations WHERE user='synthetic' AND app=?1 AND build=?2)
         FROM drafts WHERE user='synthetic' AND app=?1",
        rusqlite::params![APP, EXPANDED_BUILD],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        },
    )
    .unwrap()
}

pub fn control(s: &mut State, action: &str) {
    if !s.healthy || !s.active || s.build != 1 || !matches!(action, "config" | "preview") {
        return;
    }
    let approved = approved();
    let profile = HostProfile::new("0.11.1");
    let root = nsh_package::PublicKey::from_base64(ROOT.trim()).unwrap();
    let mut trust = TrustStore::new();
    trust.add_root(root);
    let manual =
        pawko_personal_trust::verify(&trust, PACKAGE, "", APP, &profile, &approved).unwrap();
    assert_eq!(manual.app.build, 1);
    assert_eq!(digest(manual.source.as_bytes()), EXPECTED_SOURCE);
    let db = Connection::open_with_flags(
        s.trust_dir.parent().unwrap().join("state.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let before = audit(&db);
    assert_eq!((before.3, before.4, before.5), (0, 0, 0));
    let caption = if action == "config" {
        let mut engine_trust = nsh_engine::package::TrustStore::new();
        engine_trust.add_root(nsh_engine::package::PublicKey::from_base64(ROOT.trim()).unwrap());
        let engine_package = engine_trust.verify(PACKAGE, "").unwrap();
        let error = configure(&engine_package, "{invalid grant").unwrap_err();
        assert!(error.starts_with("capabilities:"), "{error}");
        log::warn!(
            "N04_CONFIG_DENIED error={error:?} target_loads=0 startup_delta=0 draft_delta=0 run={RUN_ID}"
        );
        "授权配置失败，目标页未启动，原草稿保留"
    } else {
        let mut expanded = approved.clone().unwrap();
        expanded["network"]["hosts"] = json!(["example.invalid"]);
        expanded["fs"]["read"] = json!(["/synthetic/ledger"]);
        let signing_root = SecretKey::generate().unwrap();
        let signing_key = SecretKey::generate().unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let cert = certify(
            &signing_root,
            &signing_key.public(),
            &[APP.into()],
            now - 60,
            now + 3600,
        );
        let candidate = build(
            &Contents::new(
                App {
                    id: APP.into(),
                    name: "Synthetic N04".into(),
                    version: EXPANDED_BUILD.to_string(),
                    build: EXPANDED_BUILD,
                },
                manual.source,
            )
            .capabilities(expanded.clone()),
            &signing_key,
            &cert,
        )
        .unwrap();
        let candidate_root = signing_root.public();
        let mut candidate_trust = TrustStore::new();
        candidate_trust.add_root(candidate_root.clone());
        let verified = pawko_personal_trust::verify(
            &candidate_trust,
            &candidate,
            "",
            APP,
            &profile,
            &Some(expanded.clone()),
        )
        .unwrap();
        assert_eq!(verified.app.build, EXPANDED_BUILD);
        assert_eq!(digest(verified.source.as_bytes()), EXPECTED_SOURCE);
        let sha = digest(&candidate);
        log::warn!(
            "N04_SIGNED_EXPANDED build={EXPANDED_BUILD} package={sha} source={EXPECTED_SOURCE} caps={} root={} signed_window_at={now} not_before={} not_after={} run={RUN_ID}",
            digest(expanded.to_string().as_bytes()),
            digest(candidate_root.to_base64().as_bytes()),
            now - 60,
            now + 3600
        );
        let input = TrustInput {
            directory: &s.trust_dir,
            root: &candidate_root,
            approved: &approved,
            runtime: "0.11.1",
        };
        let request = "n04-expanded";
        let enqueue = issue(&mut s.h, "draft.enqueue");
        s.h.execute(|v| v.enqueue(&enqueue, APP, request)).unwrap();
        let preview = issue(&mut s.h, "version.preview");
        assert_eq!(
            s.h.execute(|v| v.preview_candidate(&preview, APP, request, &candidate, &sha, &input))
                .unwrap_err(),
            "capability approval mismatch",
        );
        assert_eq!(
            s.h.execute(|_| Ok(())).unwrap_err(),
            "host recovery required"
        );
        s.active = false;
        log::warn!(
            "N04_PREVIEW_DENIED capability_approval_mismatch user_choice=not_reached candidate=0 intent=0 activation=0 startup_delta=0 draft_delta=0 run={RUN_ID}"
        );
        "联网与账单读取声明被拒绝，候选未启用"
    };
    assert_eq!(audit(&db), before);
    s.outer.emit("caption", json!(caption));
}
