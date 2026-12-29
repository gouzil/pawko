use pawko_album::{policy::Scope, session::{Authority, Denied, Evidence, Session}};
use std::sync::Mutex;
struct Synthetic(Option<Evidence>);
impl Authority for Synthetic { fn current(&mut self, _: &Scope) -> Option<Evidence> { self.0.clone() } }
#[test]
fn denied_before_any_source_read_or_write() {
    let scope = Scope { user:"synthetic".into(), device:"device".into(), page:"album".into(), action:"album.read".into(), task:"task".into(), resource:"source".into() };
    let valid = Evidence { scope:scope.clone(), session_id:"test".into(), grant_id:"test".into(), grant_source:"test".into(), grant_generation:1, expires_at:20, now:10, checkpoint_version:2, trusted_version:2 };
    let task = Mutex::new(());
    let _guard = task.lock().unwrap();
    let mut auth = Synthetic(None);
    assert!(matches!(Session::bind(&mut auth, &scope), Err(Denied::Unavailable)));
    auth.0 = Some(valid.clone());
    let bound = Session::bind(&mut auth, &scope).unwrap();
    let mut reads=0; let mut writes=0;
    let mut test = |auth: &mut Synthetic, expected: Denied| {
        let check = bound.recheck(auth, &scope);
        if check.is_ok() { reads+=1; writes+=1; }
        assert_eq!(check, Err(expected));
    };
    auth.0=None; test(&mut auth,Denied::Unavailable);
    auth.0=Some(Evidence { grant_generation:2, ..valid.clone() }); test(&mut auth,Denied::Stale);
    auth.0=Some(Evidence { grant_generation:0, ..valid.clone() }); test(&mut auth,Denied::Expired);
    auth.0=Some(Evidence { grant_id:String::new(), ..valid.clone() }); test(&mut auth,Denied::Expired);
    auth.0=Some(Evidence { session_id:String::new(), ..valid.clone() }); test(&mut auth,Denied::Expired);
    auth.0=Some(Evidence { now:20, ..valid.clone() }); test(&mut auth,Denied::Expired);
    auth.0=Some(Evidence { trusted_version:0, ..valid.clone() }); test(&mut auth,Denied::Stale);
    auth.0=Some(Evidence { checkpoint_version:1, ..valid.clone() }); test(&mut auth,Denied::Stale);
    let mut wrong=scope.clone(); wrong.resource="other".into();
    auth.0=Some(Evidence { scope:wrong, ..valid.clone() }); test(&mut auth,Denied::Scope);
    auth.0=Some(Evidence { checkpoint_version:3, trusted_version:3, ..valid.clone() }); test(&mut auth,Denied::Stale);
    assert_eq!((reads,writes),(0,0));
    auth.0=Some(Evidence { grant_generation:2, ..valid.clone() });
    let rebound=Session::bind(&mut auth,&scope).unwrap();
    assert_eq!(rebound.recheck(&mut auth,&scope),Ok(()));
}
