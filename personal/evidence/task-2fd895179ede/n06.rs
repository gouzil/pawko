use super::*;
use nsh_package::{Error, revoke};
use rusqlite::OpenFlags;

const REVIEW: &str = "synthetic-n06-upgrade";
const TITLE: &str = "N06 合成自定义标题";
const RUNTIME: &str = "0.11.1";
const OLDER_PROFILE: &str = "0.11.0";

fn runtime_profile(case: &str) -> &'static str {
    if case == "version" {
        OLDER_PROFILE
    } else {
        RUNTIME
    }
}

fn ledger(db: &Connection, sql: &str) -> i64 {
    db.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn draft(db: &Connection) -> (String, Value) {
    db.query_row("SELECT title,inputs FROM drafts", [], |r| {
        let input: String = r.get(1)?;
        Ok((r.get(0)?, serde_json::from_str(&input).unwrap()))
    })
    .unwrap()
}

fn grants(db: &Connection) -> Vec<(String, String)> {
    db.prepare("SELECT task,action FROM authority_grants ORDER BY task,action")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn audit(db: &Connection, old: &[u8], starts: i64, writes: i64) {
    let current: (i64, Vec<u8>) = db
        .query_row("SELECT build,package FROM current_versions", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(current, (1, old.to_vec()));
    assert_eq!(ledger(db, "SELECT count(*) FROM activations"), 1);
    assert_eq!(
        ledger(
            db,
            "SELECT count(*) FROM startup_attempts WHERE build=1 AND outcome='healthy'"
        ),
        starts
    );
    assert_eq!(ledger(db, "SELECT count(*) FROM startup_attempts"), starts);
    for table in [
        "candidates",
        "recovery_intents",
        "activations",
        "startup_attempts",
    ] {
        assert_eq!(
            ledger(db, &format!("SELECT count(*) FROM {table} WHERE build=2")),
            0,
            "{table}"
        );
    }
    assert_eq!(ledger(db, "SELECT count(*) FROM write_audit"), writes);
    assert_eq!(
        db.query_row(
            "SELECT status FROM requests WHERE request=?1",
            [REVIEW],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "pending"
    );
    assert_eq!(draft(db).0, TITLE);
    println!(
        "AUDIT old_build=1 old_healthy_starts={starts} old_activations=1 old_title={TITLE:?} draft_writes={writes} next_candidate=0 next_intent=0 next_activation=0 next_start=0 request=pending"
    );
}

fn receipt(page: &Headless, host: &Arc<Mutex<ViewHost>>, method: &str, input: &Value) {
    let state = host.lock().unwrap();
    let (actual, result) = state.calls.last().unwrap();
    assert_eq!(actual, method);
    assert_eq!(&result["inputs"], input);
    let total = input["total"].as_u64().unwrap();
    let amounts = result["amounts"].as_array().unwrap();
    assert_eq!(amounts.len(), 3);
    assert_eq!(
        amounts.iter().map(|a| a.as_u64().unwrap()).sum::<u64>(),
        total
    );
    let screen = page.screen().texts();
    let labels = ["成人A", "成人B", "儿童"]
        .into_iter()
        .zip(amounts)
        .map(|(name, amount)| {
            let cents = amount.as_u64().unwrap();
            format!("{name} {}.{:02}", cents / 100, cents % 100)
        })
        .collect::<Vec<_>>();
    for label in &labels {
        assert!(screen.contains(&label.as_str()), "{screen:?}");
    }
    println!(
        "CALL method={method} callbacks={} rust={result} rendered={labels:?}",
        state.calls.len()
    );
}

fn verify_store(t: &TrustInput) -> nsh_package::TrustStore {
    let mut store = open_store(t.directory, StoreAccess::Existing).unwrap();
    store.add_root(t.root.clone());
    store
}

fn review(d: &Path, case: &str) {
    let key = SecretKey::generate().unwrap();
    let signer = SecretKey::generate().unwrap();
    let public = signer.public();
    let approved = caps();
    let t = TrustInput {
        directory: &d.join("trust"),
        root: &public,
        approved: &approved,
        runtime: runtime_profile(case),
    };
    fs::write(d.join("root.pub"), public.to_base64()).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cert = certify(&signer, &key.public(), &[APP.into()], now - 60, now + 3600);
    let mut store = open_store(t.directory, StoreAccess::AuthorizedFirstInitialization).unwrap();
    store.add_root(public.clone());
    assert_eq!(
        store
            .update_revocations(revoke(&signer, 1, &[], &[]))
            .unwrap(),
        1
    );

    let mut proofs = Vec::new();
    let mut packages = Vec::new();
    for n in 1..=2 {
        let source = fs::read_to_string(d.join(format!("output-{n}/build/bundle.js"))).unwrap();
        let mut declared = approved.clone().unwrap();
        if case == "expanded" && n == 2 {
            declared["network"]["hosts"] = json!(["example.invalid"]);
        }
        let contents = Contents::new(
            App {
                id: APP.into(),
                name: "Synthetic N06".into(),
                version: n.to_string(),
                build: n,
            },
            &source,
        )
        .capabilities(declared.clone())
        .min_runtime(if n == 1 { t.runtime } else { RUNTIME });
        let bytes = build(&contents, &key, &cert).unwrap();
        let hash = digest(&bytes);
        let bundle = digest(source.as_bytes());
        let package = store.verify(&bytes, "").unwrap();
        assert_eq!(package.app.build, n);
        assert_eq!(package.source, source);
        assert_eq!(package.capabilities, Some(declared));
        println!(
            "PACKAGE_REQUIREMENT build={n} min_runtime={:?} target_profile={} verifier_runtime={RUNTIME}",
            package.requirements.min_runtime, t.runtime
        );
        println!(
            "SIGNED case={case} build={n} package={hash} source={bundle} root={} not_after={}",
            public.id(),
            now + 3600
        );
        proofs.push(
            json!({"app":APP,"version":n.to_string(),"build":n,"bundle":bundle,"package":hash}),
        );
        fs::write(d.join(format!("v{n}.nshpkg")), &bytes).unwrap();
        packages.push(bytes);
    }
    let [old, next] = packages.as_slice() else {
        unreachable!()
    };
    fs::write(
        d.join("builder-receipts.json"),
        serde_json::to_vec(&proofs).unwrap(),
    )
    .unwrap();
    drop(store);

    drop(Service::initialize(&d.join("state.sqlite"), "alice", "test-device").unwrap());
    mark(d, "authority.lock");
    let mut h = host(d);
    let db = Connection::open(d.join("state.sqlite")).unwrap();
    let seed = issue(&mut h, "n06-setup", "draft.write");
    let baseline = input(d);
    h.execute(|s| s.save_draft(&seed, APP, TITLE, "approved test", &baseline.to_string()))
        .unwrap();
    let q = issue(&mut h, "n06-base", "draft.enqueue");
    h.execute(|s| s.enqueue(&q, APP, "n06-base")).unwrap();
    let p = issue(&mut h, "n06-base", "version.preview");
    let e = issue(&mut h, "n06-base", "version.enable");
    let old_hash = digest(old);
    h.execute(|s| s.preview_candidate(&p, APP, "n06-base", old, &old_hash, &t))
        .unwrap();
    h.execute(|s| s.prepare_recovery(&e, APP, "n06-base", &old_hash, &t))
        .unwrap();
    assert!(
        h.execute(|s| s.resume_recovery(&e, APP, "n06-base", &old_hash, &t))
            .unwrap()
    );
    h.recover().unwrap();
    db.execute_batch(
        "CREATE TABLE write_audit (kind TEXT);
         CREATE TRIGGER n06_insert AFTER INSERT ON drafts BEGIN INSERT INTO write_audit VALUES('insert'); END;
         CREATE TRIGGER n06_update AFTER UPDATE ON drafts BEGIN INSERT INTO write_audit VALUES('update'); END;
         CREATE TRIGGER n06_delete AFTER DELETE ON drafts BEGIN INSERT INTO write_audit VALUES('delete'); END;",
    ).unwrap();
    let (mut page, shared) = retention::open_page(d, h, (1, old), &t, "baseline", &baseline);
    receipt(&page, &shared, "pawko.split.open", &baseline);
    assert_eq!(ledger(&db, "SELECT count(*) FROM write_audit"), 0);
    let saved = retention::exercise(&mut page, &shared, 30.);
    receipt(&page, &shared, "pawko.split.update", &saved);
    cycles::stop(page);
    let snapshot = draft(&db);
    assert_eq!(snapshot, (TITLE.into(), saved));
    fs::write(
        d.join("expected.json"),
        serde_json::to_vec(&snapshot.1).unwrap(),
    )
    .unwrap();

    let mut state = shared.lock().unwrap();
    let h = &mut state.h;
    let q = issue(h, REVIEW, "draft.enqueue");
    let source = h.execute(|s| s.enqueue(&q, APP, REVIEW)).unwrap();
    draft_preview::dispatch(d, REVIEW, &source, REVIEW, 2);
    let job = draft_preview::select(d, h, REVIEW, REVIEW, 2).unwrap();
    assert_eq!(job.attestation().unwrap(), digest(next));
    let before = grants(&db);
    assert!(!before.iter().any(|(_, action)| action == "version.enable"));
    audit(&db, old, 1, 1);

    let mut delivered = next.clone();
    let mut store = verify_store(&t);
    if case == "content" {
        *delivered.last_mut().unwrap() ^= 1;
        let err = store.verify(&delivered, "").unwrap_err();
        println!(
            "INDEPENDENT_VERIFY tampered={} error={err}",
            digest(&delivered)
        );
    }
    if matches!(case, "revoked-next" | "revoked-both") {
        let old_id = store.verify(old, "").unwrap().sha256;
        let next_id = store.verify(next, "").unwrap().sha256;
        let mut revoked = vec![next_id.clone()];
        if case == "revoked-both" {
            revoked.push(old_id);
        }
        assert_eq!(
            store
                .update_revocations(revoke(&signer, 2, &[], &revoked))
                .unwrap(),
            2
        );
        assert_eq!(
            verify_store(&t).verify(next, "").unwrap_err().to_string(),
            format!("revoked: package {next_id}")
        );
        println!("REVOCATIONS sequence=2 package_ids={revoked:?}");
    }
    assert_eq!(store.accepted_build(APP), Some(1));
    let rejection = job.deliver(h, REVIEW, &delivered, &t).unwrap_err();
    let (phase, message) = match case {
        "content" => {
            assert_eq!(rejection, "build attestation mismatch");
            ("builder-digest", "候选内容与构建记录不符，更新已拒绝")
        }
        "revoked-next" | "revoked-both" => {
            let denied = if case == "revoked-both" { old } else { next };
            assert!(matches!(store.verify(denied, ""), Err(Error::Revoked(_))));
            assert_eq!(rejection, store.verify(denied, "").unwrap_err().to_string());
            if case == "revoked-both" {
                (
                    "base-reverification",
                    "安装版本已吊销，停止加载，更新未启用",
                )
            } else {
                ("candidate-revocation", "候选已吊销，更新已拒绝")
            }
        }
        "version" => {
            assert_eq!(
                rejection,
                format!(
                    "this host cannot run the package: it needs runtime {RUNTIME} or newer; the host runs {OLDER_PROFILE}"
                )
            );
            (
                "candidate-runtime",
                "候选需要 NSH 0.11.1，目标宿主配置为 0.11.0，更新已拒绝",
            )
        }
        "expanded" => {
            assert_eq!(rejection, "capability approval mismatch");
            (
                "candidate-capabilities",
                "候选新增联网权限未经批准，宿主策略拒绝更新",
            )
        }
        _ => panic!("unrecognized N06 case"),
    };
    let blocked = h.execute(|_| Ok(())).is_err();
    assert_eq!(blocked, case != "content");
    assert_eq!(grants(&db), before);
    assert_eq!(draft(&db), snapshot);
    audit(&db, old, 1, 1);
    println!(
        "REFUSAL phase={phase} reason={rejection:?} host_blocked={blocked} user_choice=not_reached grants_unchanged={} candidate_page_launches=0",
        before.len()
    );
    retention::show(&[message, "候选未启动或启用，原草稿和本地标题已保留"]);
}

fn reopen(d: &Path, case: &str) {
    let db = Connection::open_with_flags(d.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap();
    let mut h = ExclusiveHost::acquire(d, "alice", "test-device").unwrap();
    assert_eq!(h.execute(|_| Ok(())).unwrap_err(), "host recovery required");
    h.recover().unwrap();
    assert!(grants(&db).is_empty());
    let public = root(d);
    let approved = caps();
    let t = TrustInput {
        directory: &d.join("trust"),
        root: &public,
        approved: &approved,
        runtime: runtime_profile(case),
    };
    let old = fs::read(d.join("v1.nshpkg")).unwrap();
    let expected = jsonfile(&d.join("expected.json"));
    audit(&db, &old, 1, 1);
    let r = issue(&mut h, "n06-check", "draft.read");
    let (title, _, raw) = h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap();
    assert_eq!(title, TITLE);
    assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), expected);

    let o = issue(&mut h, "view", "version.open");
    let old_hash = digest(&old);
    let reopened = h.execute(|s| s.reopen_version(&o, APP, &old_hash, &t));
    if case == "revoked-both" {
        let error = reopened.unwrap_err();
        assert!(error.starts_with("revoked: package "), "{error}");
        assert_eq!(h.execute(|_| Ok(())).unwrap_err(), "host recovery required");
        h.recover().unwrap();
        assert!(grants(&db).is_empty());
        let o = issue(&mut h, "view", "version.open");
        let st = issue(&mut h, "view", "version.start");
        assert_eq!(
            h.execute(|s| s.begin_start(&st, &o, APP, &old_hash, "revoked-reopen", &t))
                .err()
                .unwrap(),
            error
        );
        assert_eq!(draft(&db).1, expected);
        audit(&db, &old, 1, 1);
        retention::show(&["旧版已吊销，本机分账页保持停用", "原草稿和本地标题已保留"]);
        println!(
            "REOPEN old_trusted=false reason={error:?} new_old_starts=0 page_callbacks=0 reopen_writes=0"
        );
        return;
    }
    assert_eq!(reopened.unwrap().as_deref(), Some(old.as_slice()));
    assert_eq!(verify_store(&t).accepted_build(APP), Some(1));
    let (mut page, shared) = retention::open_page(d, h, (1, &old), &t, "reopen", &expected);
    receipt(&page, &shared, "pawko.split.open", &expected);
    audit(&db, &old, 2, 1);
    retention::show(&[
        "旧版通过复验，本机分账页已重新打开",
        "原草稿和本地标题已保留",
    ]);
    let changed = retention::exercise(&mut page, &shared, -30.);
    receipt(&page, &shared, "pawko.split.update", &changed);
    assert_eq!(draft(&db).1, changed);
    cycles::stop(page);
    audit(&db, &old, 2, 2);
    println!(
        "REOPEN old_trusted=true new_old_starts=1 restored_grants=0 fresh_simulated_grants=true open_callbacks=1 reopen_writes=0 explicit_drag_callbacks=1 explicit_drag_writes=1"
    );
}

pub(crate) fn run(phase: &str) {
    let d = PathBuf::from(env::var("PAWKO_REPLAY_DIR").unwrap());
    let case = env::var("PAWKO_N06_CASE").unwrap();
    println!(
        "N06 case={case} phase={phase} pid={} install={}",
        std::process::id(),
        d.display()
    );
    match phase {
        "review" => review(&d, &case),
        "reopen" => reopen(&d, &case),
        _ => panic!("unrecognized N06 phase"),
    }
}
