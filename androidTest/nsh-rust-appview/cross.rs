//! Same-process fixture. Hold a real HostCall across a test-approved activation.
use super::*;
use nsh_engine::HostCall;
use pawko_personal_shared::recovery::StartupOutcome;
use rusqlite::{Connection, OpenFlags};
use std::sync::atomic::{AtomicBool, Ordering};

const V2: &[u8] = include_bytes!("../v2.nshpkg");
const SOURCE: &[u8] = include_bytes!("../verified-2.js");
#[cfg(feature = "fresh-cross")]
const HASH: &str = env!("PAWKO_INFLIGHT_V2");
#[cfg(not(feature = "fresh-cross"))]
const HASH: &str = "0641842e9c794cdbdf2426fd5733efa22a2c7436b813f0d6279e4d2494166cf2";
const SOURCE_HASH: &str = "4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc";
const MODE: &str = env!("PAWKO_CROSS_MODE");
static RETIRED: AtomicBool = AtomicBool::new(false);

fn db(base: &std::path::Path) -> Connection {
    Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap()
}

pub fn install_audit(base: &std::path::Path) {
    let cx =
        Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_WRITE)
            .unwrap();
    cx.execute_batch("
        CREATE TABLE fixture_writes(build INTEGER NOT NULL);
        CREATE TRIGGER audit_insert AFTER INSERT ON drafts BEGIN
            INSERT INTO fixture_writes SELECT build FROM current_versions WHERE user=NEW.user AND app=NEW.app;
        END;
        CREATE TRIGGER audit_update AFTER UPDATE ON drafts BEGIN
            INSERT INTO fixture_writes SELECT build FROM current_versions WHERE user=NEW.user AND app=NEW.app;
        END;
        CREATE TRIGGER audit_delete AFTER DELETE ON drafts BEGIN
            INSERT INTO fixture_writes VALUES(-1);
        END;").unwrap();
}

pub fn audit(base: &std::path::Path, build: i64, expected: &[i64], weights: Value) {
    let cx = db(base);
    let current: i64 = cx
        .query_row(
            "SELECT build FROM current_versions WHERE user=?1 AND app=?2",
            ["synthetic", APP],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(current, build);
    let log = cx
        .prepare("SELECT build FROM fixture_writes ORDER BY rowid")
        .unwrap()
        .query_map([], |row| row.get::<_, i64>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(log, expected);
    let saved: String = cx
        .query_row(
            "SELECT inputs FROM drafts WHERE user=?1 AND app=?2",
            ["synthetic", APP],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&saved).unwrap(),
        json!({"total":30000,"ids":["adult1","adult2","child"],"weights":weights})
    );
}

fn check_v2() {
    assert_eq!(digest(V2), HASH);
    assert_eq!(digest(SOURCE), SOURCE_HASH);
    let mut trust = nsh_package::TrustStore::new();
    trust.add_root(nsh_package::PublicKey::from_base64(ROOT.trim()).unwrap());
    let v = pawko_personal_trust::verify(
        &trust,
        V2,
        "",
        APP,
        &nsh_package::HostProfile::new("0.11.1"),
        &approved(),
    )
    .unwrap();
    assert_eq!(v.app.build, 2);
    assert_eq!(v.source.as_bytes(), SOURCE);
}

pub struct Barrier {
    held: Option<HostCall>,
    updates: usize,
    phase: u64,
}

impl Barrier {
    pub fn new() -> Self {
        Self {
            held: None,
            updates: 0,
            phase: 0,
        }
    }
    pub fn intercept(&mut self, call: HostCall) -> Option<HostCall> {
        self.updates += 1;
        if self.updates == 1 {
            return Some(call);
        }
        if self.updates == 2 && self.phase == 0 {
            assert_eq!(call.data()["weights"], json!([3, 10, 10]));
            self.held = Some(call);
            log::warn!("CROSS_1_REAL_UPDATE_HELD weights=[3,10,10] run={RUN_ID}");
        } else {
            log::error!("CROSS_UNEXPECTED_OLD_REQUEST run={RUN_ID}");
            call.reject("retired view");
        }
        None
    }
}

pub fn advance(s: &mut State, next: u64) {
    if next == 0 || next == s.barrier.phase {
        return;
    }
    assert_eq!(s.barrier.phase + 1, next);
    assert_eq!(s.barrier.updates, 2);
    let base = s.trust_dir.parent().unwrap();
    let root = nsh_package::PublicKey::from_base64(ROOT.trim()).unwrap();
    let caps = approved();
    let t = TrustInput {
        directory: &s.trust_dir,
        root: &root,
        approved: &caps,
        runtime: "0.11.1",
    };
    match next {
        1 => {
            assert!(s.active && s.healthy && s.barrier.held.is_some());
            audit(base, 1, &[1], json!([6, 10, 10]));
            check_v2();
            let h = &mut s.h;
            let q = issue(h, "draft.enqueue");
            h.execute(|service| service.enqueue(&q, APP, "cross").map(|_| ()))
                .unwrap();
            let preview = issue(h, "version.preview");
            h.execute(|service| service.preview_candidate(&preview, APP, "cross", V2, HASH, &t))
                .unwrap();
            let enable = issue(h, "version.enable");
            h.execute(|service| service.prepare_recovery(&enable, APP, "cross", HASH, &t))
                .unwrap();
            assert!(
                h.execute(|service| service.resume_recovery(&enable, APP, "cross", HASH, &t))
                    .unwrap()
            );
            s.active = false;
            s.healthy = false;
            let stale = h
                .execute(|service| {
                    Ok(service.finish_start(&s.start, &s.lease, StartupOutcome::Healthy, &t))
                })
                .unwrap();
            assert_eq!(stale.unwrap_err(), "stale startup receipt");
            if MODE == "upgrade-revoke" {
                h.execute(|service| service.revoke(&scope("draft.write")))
                    .unwrap();
            }
            audit(base, 2, &[1], json!([6, 10, 10]));
            assert!(s.barrier.held.is_some());
            log::warn!("CROSS_2_V2_COMMITTED_OLD_CALL_PENDING mode={MODE} run={RUN_ID}");
        }
        2 => {
            assert!(!s.active && !s.healthy);
            let call = s.barrier.held.take().unwrap();
            let data = serde_json::to_vec(call.data()).unwrap();
            let ids = ["adult1".into(), "adult2".into(), "child".into()];
            let err = page::dispatch_json(
                &mut s.h,
                call.name(),
                call.is_post(),
                &s.read,
                &s.write,
                &s.calc,
                APP,
                "Synthetic",
                "test-only",
                &ids,
                &data,
            )
            .unwrap_err();
            let expected = if MODE == "upgrade-revoke" {
                "stale or denied"
            } else {
                "view version changed"
            };
            assert_eq!(err, expected);
            assert!(s.h.execute(|_| Ok(())).is_err());
            audit(base, 2, &[1], json!([6, 10, 10]));
            call.reject(err);
            log::warn!("CROSS_3_REAL_OLD_CALL_DENIED reason={expected} late_writes=0 run={RUN_ID}");
            // A duplicate receipt control, never presented as an in-flight platform draw.
            s.h.recover().unwrap();
            let stale =
                s.h.execute(|service| {
                    Ok(service.finish_start(&s.start, &s.lease, StartupOutcome::Healthy, &t))
                })
                .unwrap();
            assert!(stale.is_err());
            let status = issue(&mut s.h, "version.status");
            assert_eq!(
                s.h.execute(|service| service.startup_state(&status, APP))
                    .unwrap(),
                Some(StartupState::Eligible)
            );
            let starts: i64 = db(base)
                .query_row(
                    "SELECT count(*) FROM startup_attempts WHERE build=2",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(starts, 0);
            log::warn!("CROSS_4_DUPLICATE_OLD_LEASE_DENIED_V2_ATTEMPTS_ZERO run={RUN_ID}");
        }
        _ => panic!("unexpected fixture phase"),
    }
    s.barrier.phase = next;
}

pub fn retire(state: &mut State) {
    let gate = &state.barrier;
    assert_eq!(gate.phase, 2);
    assert_eq!(gate.updates, 2);
    assert!(gate.held.is_none());
    audit(
        state.trust_dir.parent().unwrap(),
        2,
        &[1],
        json!([6, 10, 10]),
    );
    RETIRED.store(true, Ordering::Release);
    log::warn!("CROSS_5_OLD_COMPONENT_DESTROYED_NO_REPLAY run={RUN_ID}");
}

pub fn next(context: &ComponentContext) -> MiniApp {
    assert!(RETIRED.swap(false, Ordering::AcqRel));
    check_v2();
    let base = storage_dir(context);
    audit(&base, 2, &[1], json!([6, 10, 10]));
    let mut h = ExclusiveHost::acquire(&base, "synthetic", "device").unwrap();
    h.recover().unwrap();
    let trust_dir = base.join("trust");
    let root = nsh_package::PublicKey::from_base64(ROOT.trim()).unwrap();
    let approved = approved();
    let input = TrustInput {
        directory: &trust_dir,
        root: &root,
        approved: &approved,
        runtime: "0.11.1",
    };
    let start = issue(&mut h, "version.start");
    let open = issue(&mut h, "version.open");
    let prepared = h
        .execute(|service| service.begin_start(&start, &open, APP, HASH, "cross-v2", &input))
        .unwrap();
    assert_eq!(prepared.package, V2);
    let mut engine_trust = nsh_engine::package::TrustStore::new();
    engine_trust.add_root(nsh_engine::package::PublicKey::from_base64(ROOT.trim()).unwrap());
    let engine_package = engine_trust.verify(&prepared.package, "").unwrap();
    assert_eq!(engine_package.source.as_bytes(), SOURCE);
    let mut bundle = Bundle::from_package(&engine_package).unwrap();
    bundle.policy.granted = Some(nsh::Capabilities::from_json(approved.as_ref().unwrap()).unwrap());
    let read = issue(&mut h, "draft.read");
    let write = issue(&mut h, "draft.write");
    let calc = issue(&mut h, "split.calculate");
    let status = issue(&mut h, "version.status");
    assert_eq!(
        h.execute(|s| s.startup_state(&status, APP)).unwrap(),
        Some(StartupState::Unconfirmed)
    );
    log::warn!("CROSS_6_NEW_SESSION_PENDING run={RUN_ID}");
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
        build: 2,
        barrier: Barrier::new(),
    };
    MiniApp::mount(context, bundle, Arc::new(Mutex::new(state)))
}
