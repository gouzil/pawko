use pawko_album::{decide, Decision, Error, Intent, Snapshot, Status};
use pawko_album::policy::{Policy, Scope};
use std::fs::{self, OpenOptions};
use std::io::Write;

#[test]
fn revoked_preview_does_not_submit_a_test_file() {
    let path = std::env::temp_dir().join(format!("pawko-n05-test-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let target = path.join("export.txt");
    let scope = Scope { user:"test-user".into(), device:"test-device".into(), page:"album".into(), action:"export.confirm".into(), task:"test-task".into(), resource:"test-folder".into() };
    let state = Snapshot { task_id:scope.task.clone(), owner_id:scope.user.clone(), executing_device:scope.device.clone(), revision:4, status:Status::Review, cover:1, count:3, confirmed:false, receipt:None };
    let intent = Intent::ConfirmExport { task_id:scope.task.clone(), expected_revision:4 };
    let mut policy = Policy::default();
    assert!(policy.grant(scope.clone()));
    let previewed = match decide(&policy, &scope, &state, &intent).unwrap() { Decision::Apply(p) => p, _ => panic!() };
    policy.revoke(&scope);
    if previewed.recheck(&policy, &state).is_ok() {
        OpenOptions::new().write(true).create_new(true).open(&target).unwrap().write_all(b"test").unwrap();
    }
    assert!(!target.exists());
    assert!(matches!(decide(&policy, &scope, &state, &intent), Err(Error::NotAuthorized)));
    assert!(matches!(decide(&Policy::default(), &scope, &state, &intent), Err(Error::NotAuthorized)));
    assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
    fs::remove_dir(path).unwrap();
}
