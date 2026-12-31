//! Synthetic offline runner. Only the trusted shell exposes lifecycle controls.
use super::*;
#[cfg(not(feature = "travel"))]
use pawko_personal_shared::conversation::{self, BaseVersion, Request};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

pub(super) const REV: &str = "offline-revision";
#[cfg(not(feature = "travel"))]
const TITLE: &str = "家庭旅行本地标题";
#[cfg(not(feature = "n04"))]
pub(super) const TWO: &[u8] = include_bytes!("../v2.nshpkg");
pub(super) const TWO_HASH: &str = env!("PAWKO_N08_V2");

#[cfg(not(feature = "travel"))]
fn revision(h: &mut ExclusiveHost, action: &str) -> Ticket {
    h.execute(|s| {
        let mut p = scope(action);
        p.task = REV.into();
        s.grant(p.clone())?;
        s.authorize(p)
    })
    .unwrap()
}

#[cfg(not(feature = "travel"))]
fn request() -> Request {
    Request {
        prompt: if cfg!(feature="equal") {
            "保留原分账成员、总额、默认权重和现有输入，新增一个滑杆，用户操作时将所有成员的权重设置为相同数值。"
        } else if cfg!(feature="travel") {
            "显式应用儿童半份的比例建议，保留本地输入并将儿童卡片移到成人前。"
        } else { "增加快速调节交互" }.into(),
        base: Some(BaseVersion {
            build: 1,
            package_sha256: EXPECTED_PACKAGE.into(),
        }),
    }
}

fn db(base: &Path) -> Connection {
    Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap()
}

#[cfg(not(feature = "travel"))]
pub fn install_audit(base: &Path) {
    let cx =
        Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_WRITE)
            .unwrap();
    cx.execute_batch(
        "CREATE TABLE fixture_claims(request TEXT NOT NULL);
        CREATE TRIGGER claim_once AFTER UPDATE OF status ON requests
        WHEN NEW.status='chat_claimed' BEGIN
            INSERT INTO fixture_claims VALUES(NEW.request);
        END;",
    )
    .unwrap();
}

#[cfg(not(feature = "travel"))]
fn audit(base: &Path, build: u64, claimed: i64, enabled: i64) {
    let cx = db(base);
    let snapshot: (u64, Vec<u8>, i64, i64) = cx
        .query_row(
            "SELECT build,package,(SELECT count(*) FROM fixture_claims),
        (SELECT count(*) FROM activations WHERE request=?1)
        FROM current_versions WHERE user='synthetic' AND app=?2",
            [REV, APP],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        (snapshot.0, snapshot.2, snapshot.3),
        (build, claimed, enabled)
    );
    assert_eq!(
        digest(&snapshot.1),
        if build == 1 {
            EXPECTED_PACKAGE
        } else {
            TWO_HASH
        }
    );
}

fn cache(h: &mut ExclusiveHost, input: &TrustInput, hash: &str) -> Vec<u8> {
    let version = issue(h, "version.open");
    h.execute(|s| s.reopen_version(&version, APP, hash, input))
        .unwrap()
        .unwrap()
}

// Process restarts are controlled by the driver. Observe durable queue and version state.
pub fn reopen(context: &ComponentContext, base: PathBuf) -> MiniApp {
    assert_eq!(digest(ROOT.as_bytes()), env!("PAWKO_FIXTURE_ROOT"));
    let mut h = ExclusiveHost::acquire(&base, "synthetic", "device").unwrap();
    h.recover().unwrap();
    let trust_dir = base.join("trust");
    let root = nsh_package::PublicKey::from_base64(ROOT.trim()).unwrap();
    let approved = approved();
    let input = TrustInput {
        directory: &trust_dir,
        root: &root,
        approved: &approved,
        #[cfg(not(feature = "n06"))]
        runtime: "0.11.1",
        #[cfg(feature = "n06")]
        runtime: n06::runtime(&base),
    };
    #[cfg(not(feature = "travel"))]
    let status = {
        let read_queue = revision(&mut h, "conversation.read");
        let row = conversation::open(&mut h, &read_queue, APP, REV).unwrap();
        row.map(|record| {
            assert_eq!(record.request, request());
            record.status
        })
    };
    #[cfg(feature = "travel")]
    let status = travel::revision_status(&base);
    let (attempt, build, hash) = match status.as_deref() {
        None => ("cached", 1, EXPECTED_PACKAGE),
        Some("chat_pending" | "pending") => ("pending", 1, EXPECTED_PACKAGE),
        Some("enabled") => ("enabled", 2, TWO_HASH),
        _ => panic!("unknown or claimed work: no automatic replay"),
    };
    let attempt = if cfg!(any(feature = "equal", feature = "travel")) && build == 2 {
        // The same installation opens v2 twice with distinct single-use leases.
        let seen: bool = db(&base).query_row(
            "SELECT EXISTS(SELECT 1 FROM startup_attempts WHERE attempt='enabled' AND build=2 AND user=?1 AND app=?2)",
            ["synthetic", APP], |r| r.get(0)).unwrap();
        if seen {
            if cfg!(feature = "equal") {
                "equal-reopened"
            } else {
                "reopened"
            }
        } else {
            attempt
        }
    } else {
        attempt
    };
    let v2 = build == 2;
    #[cfg(not(feature = "travel"))]
    audit(&base, build, v2 as i64, v2 as i64);
    #[cfg(feature = "travel")]
    travel::revision_audit(&base, v2 as i64, v2 as i64);
    let bytes = cache(&mut h, &input, hash);
    assert_eq!(digest(&bytes), hash);
    if v2 {
        #[cfg(not(feature = "travel"))]
        {
            let generate = revision(&mut h, "conversation.generate");
            let version = revision(&mut h, "version.open");
            assert!(
                !conversation::claim(&mut h, &generate, &version, APP, REV, &input, |_| panic!(
                    "replay"
                ))
                .unwrap()
            );
        }
        let enable = issue(&mut h, "version.enable");
        assert!(
            !h.execute(|s| s.resume_recovery(&enable, APP, REV, hash, &input))
                .unwrap()
        );
        #[cfg(not(feature = "travel"))]
        audit(&base, 2, 1, 1);
    }
    let start = issue(&mut h, "version.start");
    let open = issue(&mut h, "version.open");
    #[cfg(feature = "n06")]
    let startup_attempt = format!(
        "n06-reopen-{}",
        n06::audit_before_reopen(&base, &input)["starts"]
    );
    #[cfg(not(feature = "n06"))]
    let startup_attempt = attempt;
    #[cfg(feature = "n06")]
    let startup_attempt = startup_attempt.as_str();
    let prepared = h
        .execute(|s| s.begin_start(&start, &open, APP, hash, startup_attempt, &input))
        .unwrap();
    assert_eq!(prepared.package, bytes);
    mount_prepared(context, h, start, prepared, trust_dir, build, attempt)
}

pub fn mount_prepared(
    context: &ComponentContext,
    h: ExclusiveHost,
    start: Ticket,
    prepared: pawko_personal_shared::recovery::PreparedStart,
    trust_dir: PathBuf,
    build: u64,
    attempt: &str,
) -> MiniApp {
    let (bundle, state) = prepare_mount(context, h, start, prepared, trust_dir, build, attempt);
    MiniApp::mount(context, bundle, state)
}

pub(super) fn prepare_mount(
    context: &ComponentContext,
    mut h: ExclusiveHost,
    start: Ticket,
    prepared: pawko_personal_shared::recovery::PreparedStart,
    trust_dir: PathBuf,
    build: u64,
    attempt: &str,
) -> (Bundle, Arc<Mutex<State>>) {
    let approved = approved();
    let mut tr = nsh_engine::package::TrustStore::new();
    tr.add_root(nsh_engine::package::PublicKey::from_base64(ROOT.trim()).unwrap());
    let verified = tr.verify(&prepared.package, "").unwrap();
    #[cfg(not(feature = "travel"))]
    assert_eq!(
        verified.source.as_bytes(),
        if build == 1 {
            VERIFIED
        } else {
            include_bytes!("../verified-2.js").as_slice()
        }
    );
    #[cfg(feature = "travel")]
    travel::check_package(
        &verified,
        build,
        if build == 1 {
            EXPECTED_SOURCE
        } else {
            env!("PAWKO_TRAVEL_SOURCE_TWO")
        },
    );
    assert_eq!(verified.app.id, APP);
    assert_eq!(verified.app.build, build);
    #[cfg(any(feature = "equal", feature = "travel"))]
    assert_eq!(verified.app.version, build.to_string());
    #[cfg(not(any(feature = "equal", feature = "travel")))]
    assert_eq!(verified.app.version, "1");
    #[cfg(feature = "n04")]
    let bundle = n04::configure(&verified, &approved.as_ref().unwrap().to_string()).unwrap();
    #[cfg(not(feature = "n04"))]
    let bundle = {
        let mut bundle = Bundle::from_package(&verified).unwrap();
        bundle.policy.granted =
            Some(nsh::Capabilities::from_json(approved.as_ref().unwrap()).unwrap());
        bundle
    };
    #[cfg(feature = "protected-first")]
    let issue = |h: &mut ExclusiveHost, action| first::page_ticket(h, build, action);
    let read = issue(&mut h, "draft.read");
    let write = issue(&mut h, "draft.write");
    let calc = issue(&mut h, "split.calculate");
    let status = issue(&mut h, "version.status");
    assert_eq!(
        h.execute(|s| s.startup_state(&status, APP)).unwrap(),
        Some(StartupState::Unconfirmed)
    );
    let draft = h.execute(|s| s.open_draft(&read, APP)).unwrap();
    #[cfg(not(feature = "travel"))]
    {
        let draft = draft.as_ref().unwrap();
        let weights = serde_json::from_str::<Value>(&draft.2).unwrap()["weights"].clone();
        let (title, expected) = match attempt {
            "cached" => ("Synthetic", json!([6, 10, 10])),
            "pending" => (TITLE, json!([4, 10, 10])),
            "enabled" => (TITLE, json!([3, 10, 10])),
            "equal-reopened" => (TITLE, json!([6, 6, 6])),
            _ => unreachable!(),
        };
        assert_eq!((draft.0.as_str(), weights), (title, expected));
    }
    #[cfg(feature = "travel")]
    {
        #[cfg(not(feature = "protected-first"))]
        let draft = Some(draft.unwrap());
        if let Some(draft) = &draft {
            travel::snapshot(trust_dir.parent().unwrap(), attempt, draft);
        }
    }
    #[cfg(feature = "equal")]
    {
        let draft = draft.as_ref().unwrap();
        let inputs = serde_json::from_str::<Value>(&draft.2).unwrap();
        assert_eq!(inputs["total"], 30000);
        assert_eq!(inputs["ids"], json!(["adult1", "adult2", "child"]));
        log::warn!(
            "N08_MODEL_OPEN build={build} total=30000 weights={} title_ok=1 run={RUN_ID}",
            inputs["weights"]
        );
    }
    log::warn!("N08_CACHE stage={attempt} build={build} digest_ok=1 run={RUN_ID}");
    let state = State {
        h,
        read,
        write,
        calc,
        start,
        status,
        lease: prepared.lease,
        trust_dir,
        active: true,
        healthy: false,
        writes: 0,
        last_inputs: None,
        build,
        outer: context.clone(),
        #[cfg(feature = "n06-hot")]
        hot: n06_hot::Probe::default(),
        #[cfg(feature = "retained-app")]
        removal: retained::Pending::default(),
    };
    (bundle, Arc::new(Mutex::new(state)))
}

pub fn caption(s: &mut State) {
    let State { h, read, .. } = s;
    if let Some((name, _, _)) = h.execute(|v| v.open_draft(read, APP)).unwrap() {
        s.outer.emit("caption", json!(name));
    }
}

#[cfg(not(feature = "travel"))]
pub fn control(s: &mut State, action: &str) {
    if action.is_empty() || !s.healthy || !s.active || s.build != 1 {
        return;
    }
    let root = nsh_package::PublicKey::from_base64(ROOT.trim()).unwrap();
    let approved = approved();
    let input = TrustInput {
        directory: &s.trust_dir,
        root: &root,
        approved: &approved,
        runtime: "0.11.1",
    };
    let base = s.trust_dir.parent().unwrap();
    let State { h, read, write, .. } = s;
    let before = h.execute(|v| v.open_draft(read, APP)).unwrap().unwrap();
    let weights = serde_json::from_str::<Value>(&before.2).unwrap()["weights"].clone();
    assert_eq!(cache(h, &input, EXPECTED_PACKAGE), PACKAGE);
    let req = request();
    match action {
        "rename" => {
            assert_eq!(weights, json!([6, 10, 10]));
            assert!(
                h.execute(|v| Ok(v.rename_draft(write, APP, " ")))
                    .unwrap()
                    .is_err()
            );
            h.execute(|v| v.rename_draft(write, APP, TITLE)).unwrap();
            let after = h.execute(|v| v.open_draft(read, APP)).unwrap().unwrap();
            assert_eq!(after, (TITLE.to_owned(), before.1, before.2));
            assert_eq!(cache(h, &input, EXPECTED_PACKAGE), PACKAGE);
            audit(base, 1, 0, 0);
            caption(s);
            log::warn!("N08_RENAMED unchanged_inputs_source_package claims=0 run={RUN_ID}");
        }
        "queue" => {
            assert_eq!(before.0, TITLE);
            assert_eq!(weights, json!([4, 10, 10]));
            let q = revision(h, "conversation.queue");
            let v = revision(h, "version.open");
            assert!(conversation::enqueue(h, &q, &v, APP, REV, &req, &input).unwrap());
            assert!(!conversation::enqueue(h, &q, &v, APP, REV, &req, &input).unwrap());
            let read_q = revision(h, "conversation.read");
            let pending = conversation::open(h, &read_q, APP, REV).unwrap().unwrap();
            assert_eq!(pending.request, req);
            assert_eq!(pending.status, "chat_pending");
            h.execute(|v| v.revoke(&scope("draft.write"))).unwrap();
            assert!(
                h.execute(|v| Ok(v.rename_draft(write, APP, "denied")))
                    .unwrap()
                    .is_err()
            );
            audit(base, 1, 0, 0);
            log::warn!("N08_PENDING requests=1 claims=0 activations=0 run={RUN_ID}");
        }
        "resume" => {
            assert_eq!(weights, json!([3, 10, 10]));
            let q = revision(h, "conversation.queue");
            let v = revision(h, "version.open");
            assert!(!conversation::enqueue(h, &q, &v, APP, REV, &req, &input).unwrap());
            let g = revision(h, "conversation.generate");
            let mut delivered = 0;
            assert!(
                conversation::claim(h, &g, &v, APP, REV, &input, |job| {
                    assert_eq!(job, &req);
                    delivered += 1;
                    Ok(())
                })
                .unwrap()
            );
            assert!(
                !conversation::claim(h, &g, &v, APP, REV, &input, |_| panic!("duplicate")).unwrap()
            );
            assert_eq!(delivered, 1);
            assert_eq!(digest(TWO), TWO_HASH);
            let p = issue(h, "version.preview");
            h.execute(|v| v.preview_candidate(&p, APP, REV, TWO, TWO_HASH, &input))
                .unwrap();
            assert_eq!(cache(h, &input, EXPECTED_PACKAGE), PACKAGE);
            audit(base, 1, 1, 0);
            log::warn!("N08_MOCK_HANDOFF deliveries=1 activations=0 run={RUN_ID}");
        }
        "enable" => {
            audit(base, 1, 1, 0);
            s.active = false;
            let e = issue(h, "version.enable");
            h.execute(|v| v.prepare_recovery(&e, APP, REV, TWO_HASH, &input))
                .unwrap();
            assert!(
                h.execute(|v| v.resume_recovery(&e, APP, REV, TWO_HASH, &input))
                    .unwrap()
            );
            assert!(
                !h.execute(|v| v.resume_recovery(&e, APP, REV, TWO_HASH, &input))
                    .unwrap()
            );
            audit(base, 2, 1, 1);
            log::warn!("N08_APPROVED claims=1 activations=1 run={RUN_ID}");
        }
        _ => panic!("invalid host control"),
    }
}

#[cfg(feature = "equal")]
pub fn check_receipt(s: &mut State, value: &Value) {
    let inputs = &value["inputs"];
    assert_eq!(inputs["total"], 30000);
    assert_eq!(inputs["ids"], json!(["adult1", "adult2", "child"]));
    assert_eq!(
        value["amounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .sum::<u64>(),
        30000
    );
    let State { h, read, .. } = s;
    if let Some(saved) = h.execute(|v| v.open_draft(read, APP)).unwrap() {
        assert_eq!(serde_json::from_str::<Value>(&saved.2).unwrap(), *inputs);
        if s.build == 2 {
            assert_eq!(saved.0, TITLE);
        }
    }
}
