//! Test-only personal host composition using the fixed shared mock-auth source.
use crate::{
    mock_auth::{Grant, MockAuth, Refusal, Response},
    policy::{Policy, Scope},
};
use pawko_personal_shared::{Service, Ticket, exclusive::ExclusiveHost, page, policy};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
};

const APP: &str = "com.example.personal-p07";
fn personal_scope(action: &str) -> policy::Scope {
    policy::Scope {
        user: "user".into(),
        device: "device".into(),
        page: "personal".into(),
        action: action.into(),
        task: "travel".into(),
        resource: APP.into(),
    }
}
fn ticket(h: &mut ExclusiveHost, action: &str) -> Ticket {
    let scope = personal_scope(action);
    h.execute(|s| {
        s.grant(scope.clone())?;
        s.authorize(scope)
    })
    .unwrap()
}
fn output_count(dir: &Path) -> usize {
    fs::read_dir(dir).unwrap().count()
}
fn restricted_write(
    grant: &Grant,
    policy: &Policy,
    scope: &Scope,
    id: &str,
    dir: &Path,
) -> Result<(), Refusal> {
    if !grant.current(policy, scope, id) {
        return Err(Refusal::Directory);
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.join("synthetic-output"))
        .unwrap();
    file.write_all(b"synthetic").unwrap();
    Ok(())
}
fn submit(
    result: Result<Grant, Refusal>,
    policy: &Policy,
    scope: &Scope,
    id: &str,
    dir: &Path,
) -> Result<(), Refusal> {
    restricted_write(&result?, policy, scope, id, dir)
}
fn unrelated(h: &mut ExclusiveHost, read: &Ticket, write: &Ticket, calc: &Ticket, n: u64) {
    let ids = vec!["adult".into(), "child".into()];
    let payload = json!({"total":30000,"ids":ids,"weights":[n,1]});
    let result = page::dispatch(
        h,
        "pawko.split.update",
        read,
        write,
        calc,
        APP,
        "test",
        "synthetic",
        &ids,
        &payload,
    )
    .unwrap();
    assert_eq!(result["inputs"], payload);
    assert_eq!(
        result["amounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .sum::<u64>(),
        30000
    );
}
#[test]
fn personal_p07_mock_auth_and_unrelated_page() {
    let base = std::env::temp_dir().join(format!("personal-p07-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    fs::set_permissions(&base, fs::Permissions::from_mode(0o700)).unwrap();
    let restricted = base.join("restricted");
    fs::create_dir(&restricted).unwrap();
    drop(Service::initialize(&base.join("state.sqlite"), "user", "device").unwrap());
    drop(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(base.join("authority.lock"))
            .unwrap(),
    );
    let mut host = ExclusiveHost::acquire(&base, "user", "device").unwrap();
    host.recover().unwrap();
    let read = ticket(&mut host, "draft.read");
    let write = ticket(&mut host, "draft.write");
    let calc = ticket(&mut host, "split.calculate");
    let directory = Scope {
        user: "user".into(),
        device: "device".into(),
        page: "album".into(),
        action: "export.write".into(),
        task: "album-task".into(),
        resource: "private-album".into(),
    };
    let mut other = directory.clone();
    other.action = "album.read".into();
    other.resource = "other-source".into();
    other.task = "other-task".into();
    let mut policy = Policy::default();
    assert!(policy.grant(directory.clone()));
    assert!(policy.grant(other.clone()));
    let other_permit = policy.authorize(&other).unwrap();
    let mut auth = MockAuth::default();
    let mut attempts = 0;
    for (id, response, refusal) in [
        ("missing", Response::Missing, Refusal::Missing),
        ("timeout", Response::Timeout, Refusal::Timeout),
        ("denied", Response::Denied, Refusal::Denied),
    ] {
        attempts += 1;
        assert_eq!(
            submit(
                auth.challenge(&policy, &directory, id, response),
                &policy,
                &directory,
                id,
                &restricted
            ),
            Err(refusal)
        );
        assert_eq!(output_count(&restricted), 0);
        assert!(policy.current(&other_permit, &other));
        unrelated(&mut host, &read, &write, &calc, attempts + 1);
    }
    let old = auth
        .challenge(&policy, &directory, "old-approved", Response::Approved)
        .unwrap();
    assert!(old.current(&policy, &directory, "old-approved"));
    policy.revoke(&directory);
    assert!(!old.current(&policy, &directory, "old-approved"));
    assert_eq!(
        restricted_write(&old, &policy, &directory, "old-approved", &restricted),
        Err(Refusal::Directory)
    );
    assert_eq!(
        submit(
            auth.challenge(&policy, &directory, "directory-revoked", Response::Approved),
            &policy,
            &directory,
            "directory-revoked",
            &restricted
        ),
        Err(Refusal::Directory)
    );
    assert_eq!(output_count(&restricted), 0);
    assert!(policy.current(&other_permit, &other));
    unrelated(&mut host, &read, &write, &calc, 5);
    assert!(policy.grant(directory.clone()));
    assert!(!old.current(&policy, &directory, "old-approved"));
    for id in [
        "missing",
        "timeout",
        "denied",
        "old-approved",
        "directory-revoked",
    ] {
        assert_eq!(
            submit(
                auth.challenge(&policy, &directory, id, Response::Approved),
                &policy,
                &directory,
                id,
                &restricted
            ),
            Err(Refusal::Replay)
        );
    }
    assert_eq!(
        output_count(&restricted),
        0,
        "regrant must not replay old operations"
    );
    let fresh = auth
        .challenge(&policy, &directory, "fresh", Response::Approved)
        .unwrap();
    assert!(fresh.current(&policy, &directory, "fresh"));
    let file = restricted.join("synthetic-output");
    restricted_write(&fresh, &policy, &directory, "fresh", &restricted).unwrap();
    assert_eq!(output_count(&restricted), 1);
    assert_eq!(fs::read(&file).unwrap(), b"synthetic");
    assert_eq!(
        auth.challenge(&policy, &directory, "fresh", Response::Approved)
            .err(),
        Some(Refusal::Replay)
    );
    assert!(policy.current(&other_permit, &other));
    unrelated(&mut host, &read, &write, &calc, 6);
    let saved: Value = serde_json::from_str(
        &host
            .execute(|s| s.open_draft(&read, APP))
            .unwrap()
            .unwrap()
            .2,
    )
    .unwrap();
    assert_eq!(saved["weights"], json!([6, 1]));
    policy.revoke_all();
    assert!(!fresh.current(&policy, &directory, "fresh"));
    assert!(!policy.current(&other_permit, &other));
    drop(host);
    fs::remove_dir_all(base).unwrap();
    println!(
        "P07_PERSONAL 4 denied, 0 restricted writes, personal page active, old grants and 5 requests stale, fresh=1, revoke_all stops shared grants"
    );
}
