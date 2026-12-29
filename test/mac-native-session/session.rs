#[path = "policy.rs"] mod policy;
#[path = "session.rs"] mod session;
use policy::Scope;
use session::{Authority, Denied, Evidence, Session};
use std::{fs, path::Path, sync::Mutex};

struct TestAuthority(Option<Evidence>);
impl Authority for TestAuthority {
    fn current(&mut self, _: &Scope) -> Option<Evidence> { self.0.clone() }
}

fn simulated_request(lock: &Mutex<(TestAuthority, usize, usize)>, session: &Session, scope: &Scope, dir: &Path) -> Result<(), Denied> {
    let mut state = lock.lock().unwrap();
    session.recheck(&mut state.0, scope)?;
    let bytes = fs::read(dir.join("input")).unwrap(); state.1 += 1;
    fs::write(dir.join("output"), bytes).unwrap(); state.2 += 1;
    Ok(())
}

#[test]
fn stale_callbacks_never_reach_isolated_io() {
    let scope = Scope { user: "synthetic-user".into(), device: "synthetic-mac".into(), page: "album".into(), action: "export.write".into(), task: "synthetic-task".into(), resource: "synthetic-resource".into() };
    let evidence = Evidence { scope: scope.clone(), session_id: "test-session".into(), grant_id: "test-grant".into(), grant_source: "test-only".into(), grant_generation: 1, expires_at: 20, now: 10, checkpoint_version: 2, trusted_version: 2 };
    let dir = std::path::PathBuf::from(std::env::var_os("PAWKO_SESSION_FIXTURE").unwrap());
    fs::write(dir.join("input"), b"synthetic").unwrap();
    let lock = Mutex::new((TestAuthority(None), 0usize, 0usize));
    let mut state = lock.lock().unwrap();
    assert!(matches!(Session::bind(&mut state.0, &scope), Err(Denied::Unavailable)));
    state.0.0 = Some(evidence.clone());
    let old = Session::bind(&mut state.0, &scope).unwrap();
    state.0.0 = None; drop(state);
    assert_eq!(simulated_request(&lock, &old, &scope, &dir), Err(Denied::Unavailable));
    lock.lock().unwrap().0.0 = Some(Evidence { grant_generation: 2, ..evidence.clone() });
    assert_eq!(simulated_request(&lock, &old, &scope, &dir), Err(Denied::Stale));
    { let state = lock.lock().unwrap(); assert_eq!((state.1, state.2), (0, 0)); }
    assert!(!dir.join("output").exists());
    let fresh = Session::bind(&mut lock.lock().unwrap().0, &scope).unwrap();
    assert_eq!(simulated_request(&lock, &fresh, &scope, &dir), Ok(()));
    assert_eq!(fs::read(dir.join("output")).unwrap(), b"synthetic");
    lock.lock().unwrap().0.0 = Some(Evidence { grant_generation: 2, now: 20, ..evidence.clone() });
    assert_eq!(simulated_request(&lock, &fresh, &scope, &dir), Err(Denied::Expired));
    lock.lock().unwrap().0.0 = Some(Evidence { grant_generation: 2, trusted_version: 3, ..evidence.clone() });
    assert_eq!(simulated_request(&lock, &fresh, &scope, &dir), Err(Denied::Stale));
    let mut other = scope.clone(); other.user = "other-test-user".into();
    lock.lock().unwrap().0.0 = Some(Evidence { grant_generation: 2, ..evidence });
    assert_eq!(simulated_request(&lock, &fresh, &other, &dir), Err(Denied::Scope));
    let state = lock.lock().unwrap();
    assert_eq!((state.1, state.2), (1, 1));
    assert_eq!(fs::read(dir.join("output")).unwrap(), b"synthetic");
}
