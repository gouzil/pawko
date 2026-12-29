use pawko_personal_shared::{Service, policy::Scope};
use std::{
    fs,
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
#[test]
fn requests_are_atomic_and_missing_state_fails_closed() {
    let dir = std::env::temp_dir().join(format!("pawko-auth-atomic-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("state.sqlite");
    let mut a = Service::initialize(&path, "alice", "device").unwrap();
    let mut b = Service::open(&path, "alice", "device").unwrap();
    let scope = scope("auth.claim");
    a.grant(scope.clone()).unwrap();
    b.grant(scope.clone()).unwrap();
    let ta = a.authorize(scope.clone()).unwrap();
    let tb = b.authorize(scope.clone()).unwrap();
    assert!(a.claim_auth_request(&ta, "app", "").is_err());
    assert!(a.claim_auth_request(&ta, "app", "../bad").is_err());
    let barrier = Arc::new(Barrier::new(2));
    let join = |mut s: Service, t, gate: Arc<Barrier>| {
        thread::spawn(move || {
            gate.wait();
            s.claim_auth_request(&t, "app", "racing-request").unwrap()
        })
    };
    let x = join(a, ta, barrier.clone());
    let y = join(b, tb, barrier);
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
    s.grant(scope.clone()).unwrap();
    let t = s.authorize(scope.clone()).unwrap();
    assert_eq!(
        s.claim_auth_request(&t, "app", "refused").unwrap_err(),
        "auth replay state unavailable"
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM auth_requests", [], |r| r
            .get::<_, u64>(0))
            .unwrap(),
        1
    );
    s.revoke(&scope).unwrap();
    assert!(s.claim_auth_request(&t, "app", "revoked").is_err());
    drop(s);
    db.execute("DROP TABLE auth_requests", []).unwrap();
    drop(db);
    let mut s = Service::open(&path, "alice", "device").unwrap();
    s.grant(scope.clone()).unwrap();
    let t = s.authorize(scope).unwrap();
    assert_eq!(
        s.claim_auth_request(&t, "app", "new").unwrap_err(),
        "auth replay state unavailable"
    );
    drop(s);
    fs::remove_dir_all(dir).unwrap();
}
