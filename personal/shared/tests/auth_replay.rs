#[path = "support/auth_anchor.rs"]
mod auth_anchor;
use auth_anchor::FileAnchor;
use pawko_personal_shared::{
    Service,
    auth_replay::{AnchorState, PriorRequest, ReplayAnchor},
    policy::Scope,
};
use std::{
    fs,
    path::Path,
    sync::{Arc, Barrier},
    thread,
};
fn scope(action: &str) -> Scope {
    Scope {
        user: "alice".into(),
        device: "device".into(),
        page: "test".into(),
        action: action.into(),
        task: "auth".into(),
        resource: "app".into(),
    }
}
fn grant(s: &mut Service, action: &str) -> pawko_personal_shared::Ticket {
    let v = scope(action);
    s.grant(v.clone()).unwrap();
    s.authorize(v).unwrap()
}
fn root(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pawko-anchor-{label}-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("protected")).unwrap();
    dir
}
fn make(path: &Path) -> Service {
    Service::initialize(&path.join("state.sqlite"), "alice", "device").unwrap()
}
struct Fail {
    anchor: FileAnchor,
    after: bool,
}
impl ReplayAnchor for Fail {
    fn read(&mut self) -> Result<AnchorState, String> {
        self.anchor.read()
    }
    fn advance(&mut self, expected: &AnchorState, next: &AnchorState) -> Result<(), String> {
        if self.after {
            self.anchor.advance(expected, next)?;
        }
        Err("injected anchor failure".into())
    }
}
#[test]
fn migration_preserves_history_and_rejects_whole_database_rollback() {
    let dir = root("migration");
    let mut s = make(&dir);
    let write = grant(&mut s, "draft.write");
    s.save_draft(&write, "app", "synthetic", "source", r#"{"amount":30000}"#)
        .unwrap();
    let read = grant(&mut s, "draft.read");
    let db = rusqlite::Connection::open(dir.join("state.sqlite")).unwrap();
    db.execute("DROP TABLE auth_requests", []).unwrap();
    drop(db);
    let legacy = AnchorState::Legacy(vec![PriorRequest {
        user: "alice".into(),
        app: "app".into(),
        request: "old-request".into(),
    }]);
    let mut anchor = FileAnchor::new(&dir.join("protected/anchor.json"));
    anchor.seed(&legacy);
    let mt = grant(&mut s, "auth.migrate");
    let ct = grant(&mut s, "auth.claim");
    assert!(
        s.claim_auth_request(&ct, "app", "old-request", &mut anchor)
            .is_err()
    );
    let mut failure = Fail {
        anchor: anchor.clone(),
        after: false,
    };
    assert!(s.migrate_auth_replay(&mt, "app", &mut failure).is_err());
    let db = rusqlite::Connection::open(dir.join("state.sqlite")).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='auth_requests'",
            [],
            |r| r.get::<_, u64>(0)
        )
        .unwrap(),
        0
    );
    drop(db);
    assert_eq!(anchor.read().unwrap(), legacy);
    s.migrate_auth_replay(&mt, "app", &mut anchor).unwrap();
    assert_eq!(
        s.open_draft(&read, "app").unwrap().unwrap().2,
        r#"{"amount":30000}"#
    );
    assert!(
        !s.claim_auth_request(&ct, "app", "old-request", &mut anchor)
            .unwrap()
    );
    assert!(
        s.claim_auth_request(&ct, "app", "first-new", &mut anchor)
            .unwrap()
    );
    drop(s);
    fs::copy(dir.join("state.sqlite"), dir.join("old-snapshot.sqlite")).unwrap();
    let mut s = Service::open(&dir.join("state.sqlite"), "alice", "device").unwrap();
    let ct = grant(&mut s, "auth.claim");
    assert!(
        s.claim_auth_request(&ct, "app", "second-new", &mut anchor)
            .unwrap()
    );
    drop(s);
    fs::copy(dir.join("old-snapshot.sqlite"), dir.join("state.sqlite")).unwrap();
    let mut s = Service::open(&dir.join("state.sqlite"), "alice", "device").unwrap();
    let ct = grant(&mut s, "auth.claim");
    assert_eq!(
        s.claim_auth_request(&ct, "app", "second-new", &mut anchor)
            .unwrap_err(),
        "auth replay anchor mismatch"
    );
    assert_eq!(
        s.claim_auth_request(&ct, "app", "old-request", &mut anchor)
            .unwrap_err(),
        "auth replay anchor mismatch"
    );
    let mt = grant(&mut s, "auth.migrate");
    assert_eq!(
        s.migrate_auth_replay(&mt, "app", &mut anchor).unwrap_err(),
        "auth migration not authorized"
    );
    drop(s);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn unknown_anchor_write_leaves_legacy_migration_blocked() {
    let dir = root("unknown");
    let mut s = make(&dir);
    let db = rusqlite::Connection::open(dir.join("state.sqlite")).unwrap();
    db.execute("DROP TABLE auth_requests", []).unwrap();
    drop(db);
    let mut anchor = FileAnchor::new(&dir.join("protected/anchor.json"));
    anchor.seed(&AnchorState::Legacy(vec![]));
    let mt = grant(&mut s, "auth.migrate");
    let ct = grant(&mut s, "auth.claim");
    let mut failure = Fail {
        anchor: anchor.clone(),
        after: true,
    };
    assert!(s.migrate_auth_replay(&mt, "app", &mut failure).is_err());
    assert!(matches!(anchor.read().unwrap(), AnchorState::Active(_)));
    assert!(
        s.claim_auth_request(&ct, "app", "must-not-run", &mut anchor)
            .is_err()
    );
    assert!(s.migrate_auth_replay(&mt, "app", &mut anchor).is_err());
    drop(s);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn concurrent_claims_are_atomic_and_missing_state_fails_closed() {
    let dir = root("concurrent");
    let path = dir.join("state.sqlite");
    let mut a = make(&dir);
    let mut anchor = FileAnchor::new(&dir.join("protected/anchor.json"));
    anchor.seed(&AnchorState::Legacy(vec![]));
    let mt = grant(&mut a, "auth.migrate");
    a.migrate_auth_replay(&mt, "app", &mut anchor).unwrap();
    let mut b = Service::open(&path, "alice", "device").unwrap();
    let ta = grant(&mut a, "auth.claim");
    let tb = grant(&mut b, "auth.claim");
    assert!(a.claim_auth_request(&ta, "app", "", &mut anchor).is_err());
    assert!(
        a.claim_auth_request(&ta, "app", "../bad", &mut anchor)
            .is_err()
    );
    let barrier = Arc::new(Barrier::new(2));
    let join = |mut s: Service, t, gate: Arc<Barrier>, mut anchor: FileAnchor| {
        thread::spawn(move || {
            gate.wait();
            s.claim_auth_request(&t, "app", "race", &mut anchor)
                .unwrap()
        })
    };
    let x = join(a, ta, barrier.clone(), anchor.clone());
    let y = join(b, tb, barrier, anchor.clone());
    let mut results = [x.join().unwrap(), y.join().unwrap()];
    results.sort();
    assert_eq!(results, [false, true]);
    let db = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM auth_requests", [], |r| r
            .get::<_, u64>(0))
            .unwrap(),
        1
    );
    db.execute_batch("CREATE TRIGGER refuse_auth BEFORE INSERT ON auth_requests WHEN NEW.request='refused' BEGIN SELECT RAISE(ABORT, 'injected'); END;").unwrap();
    let mut s = Service::open(&path, "alice", "device").unwrap();
    let t = grant(&mut s, "auth.claim");
    let before = anchor.read().unwrap();
    assert_eq!(
        s.claim_auth_request(&t, "app", "refused", &mut anchor)
            .unwrap_err(),
        "auth replay state unavailable"
    );
    assert_eq!(anchor.read().unwrap(), before);
    s.revoke(&scope("auth.claim")).unwrap();
    assert!(
        s.claim_auth_request(&t, "app", "revoked", &mut anchor)
            .is_err()
    );
    drop(s);
    db.execute("DROP TABLE auth_requests", []).unwrap();
    drop(db);
    let mut s = Service::open(&path, "alice", "device").unwrap();
    let t = grant(&mut s, "auth.claim");
    assert_eq!(
        s.claim_auth_request(&t, "app", "new", &mut anchor)
            .unwrap_err(),
        "auth replay state unavailable"
    );
    let migration = grant(&mut s, "auth.migrate");
    assert_eq!(
        s.migrate_auth_replay(&migration, "app", &mut anchor)
            .unwrap_err(),
        "auth migration not authorized"
    );
    drop(s);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn existing_ledger_and_protected_history_are_both_preserved() {
    let dir = root("existing");
    let mut s = make(&dir);
    let db = rusqlite::Connection::open(dir.join("state.sqlite")).unwrap();
    db.execute(
        "INSERT INTO auth_requests VALUES ('alice','app','existing-row')",
        [],
    )
    .unwrap();
    drop(db);
    let mut anchor = FileAnchor::new(&dir.join("protected/anchor.json"));
    anchor.seed(&AnchorState::Legacy(vec![PriorRequest {
        user: "alice".into(),
        app: "app".into(),
        request: "protected-old".into(),
    }]));
    let mt = grant(&mut s, "auth.migrate");
    let ct = grant(&mut s, "auth.claim");
    s.migrate_auth_replay(&mt, "app", &mut anchor).unwrap();
    assert!(
        !s.claim_auth_request(&ct, "app", "existing-row", &mut anchor)
            .unwrap()
    );
    assert!(
        !s.claim_auth_request(&ct, "app", "protected-old", &mut anchor)
            .unwrap()
    );
    assert!(
        s.claim_auth_request(&ct, "app", "fresh", &mut anchor)
            .unwrap()
    );
    drop(s);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn uncertain_anchor_advance_during_claim_blocks_later_attempts() {
    let dir = root("claim-unknown");
    let mut s = make(&dir);
    let mut anchor = FileAnchor::new(&dir.join("protected/anchor.json"));
    anchor.seed(&AnchorState::Legacy(vec![]));
    let mt = grant(&mut s, "auth.migrate");
    let ct = grant(&mut s, "auth.claim");
    s.migrate_auth_replay(&mt, "app", &mut anchor).unwrap();
    let mut failure = Fail {
        anchor: anchor.clone(),
        after: true,
    };
    assert!(
        s.claim_auth_request(&ct, "app", "uncertain", &mut failure)
            .is_err()
    );
    assert_eq!(
        s.claim_auth_request(&ct, "app", "uncertain", &mut anchor)
            .unwrap_err(),
        "auth replay anchor mismatch"
    );
    assert_eq!(
        s.claim_auth_request(&ct, "app", "different", &mut anchor)
            .unwrap_err(),
        "auth replay anchor mismatch"
    );
    drop(s);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn missing_or_invalid_protected_history_never_initializes_ledger() {
    let dir = root("missing-history");
    let mut s = make(&dir);
    let db = rusqlite::Connection::open(dir.join("state.sqlite")).unwrap();
    db.execute("DROP TABLE auth_requests", []).unwrap();
    let mut anchor = FileAnchor::new(&dir.join("protected/anchor.json"));
    let mt = grant(&mut s, "auth.migrate");
    let ct = grant(&mut s, "auth.claim");
    assert!(s.migrate_auth_replay(&mt, "app", &mut anchor).is_err());
    assert!(
        s.claim_auth_request(&ct, "app", "new", &mut anchor)
            .is_err()
    );
    let invalid = AnchorState::Legacy(vec![PriorRequest {
        user: "alice".into(),
        app: "app".into(),
        request: "../invalid".into(),
    }]);
    anchor.seed(&invalid);
    assert_eq!(
        s.migrate_auth_replay(&mt, "app", &mut anchor).unwrap_err(),
        "invalid protected auth history"
    );
    assert_eq!(anchor.read().unwrap(), invalid);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='auth_requests'",
            [],
            |r| r.get::<_, u64>(0)
        )
        .unwrap(),
        0
    );
    drop(db);
    drop(s);
    fs::remove_dir_all(dir).unwrap();
}
