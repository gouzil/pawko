use pawko_album::{authorize_write, Error, Receipt, Snapshot, Status};
use pawko_album::policy::{Policy, Scope};

fn sample(action: &str, resource: &str) -> (Scope, Snapshot) {
    (Scope { user:"u".into(), device:"d".into(), page:"album".into(), action:action.into(), task:"t".into(), resource:resource.into() },
     Snapshot { task_id:"t".into(),owner_id:"u".into(),executing_device:"d".into(),term:1,revision:4,view_id:"current".into(),status:Status::Done,cover:1,count:3,confirmed:true,receipt:Some(Receipt{digest:"verified".into()}) })
}

#[test]
fn explicit_grant_recheck_and_state_boundaries() {
    let (scope,state)=sample("export.copy","dir-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    let mut policy=Policy::default();
    assert!(policy.grant(scope.clone()));
    let permit=authorize_write(&policy,&scope,&state).unwrap();
    assert_eq!(permit.recheck(&policy,&state),Ok(()));
    let (other,_)=sample("export.copy","dir-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    assert!(matches!(authorize_write(&policy,&other,&state),Err(Error::NotAuthorized)));
    let mut changed=state.clone();changed.view_id="old".into();
    assert_eq!(permit.recheck(&policy,&changed),Err(Error::Stale));
    changed=state.clone();changed.receipt=None;
    assert!(matches!(authorize_write(&policy,&scope,&changed),Err(Error::NotReviewing)));
    policy.revoke(&scope);
    assert_eq!(permit.recheck(&policy,&state),Err(Error::Revoked));
}

#[test]
fn copy_must_not_accept_internal_resource() {
    let (scope,state)=sample("export.copy","private-album");
    let mut policy=Policy::default();policy.grant(scope.clone());
    assert!(authorize_write(&policy,&scope,&state).is_err(), "internal resource accepted for external copy");
}
