//! Isolated test host: durable personal replay fence in front of the shared test mock.
use crate::{
    mock_auth::{Grant, MockAuth, Refusal, Response},
    policy::{Policy, Scope},
};
use pawko_personal_shared::{Service, Ticket, exclusive::ExclusiveHost, policy};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    process::Command,
};
const APP: &str = "com.example.personal-p07";
const TEST: &str = "personal_p07_durable::p07_durable_across_processes";
const OLD: &[&str] = &[
    "missing",
    "timeout",
    "denied",
    "old-approved",
    "directory-revoked",
    "uncertain",
];
fn personal_scope() -> policy::Scope {
    policy::Scope {
        user: "user".into(),
        device: "device".into(),
        page: "personal".into(),
        action: "auth.claim".into(),
        task: "album-auth".into(),
        resource: APP.into(),
    }
}
fn scope() -> Scope {
    Scope {
        user: "user".into(),
        device: "device".into(),
        page: "album".into(),
        action: "export.write".into(),
        task: "album-task".into(),
        resource: "private-album".into(),
    }
}
fn host(path: &Path) -> (ExclusiveHost, Ticket) {
    let mut h = ExclusiveHost::acquire(path, "user", "device").unwrap();
    h.recover().unwrap();
    let t = h
        .execute(|s| {
            let v = personal_scope();
            s.grant(v.clone())?;
            s.authorize(v)
        })
        .unwrap();
    (h, t)
}
fn claim(h: &mut ExclusiveHost, t: &Ticket, id: &str) -> bool {
    h.execute(|s| s.claim_auth_request(t, APP, id)).unwrap()
}
fn challenge(
    h: &mut ExclusiveHost,
    t: &Ticket,
    auth: &mut MockAuth,
    policy: &Policy,
    scope: &Scope,
    id: &str,
    response: Response,
) -> Result<Grant, Refusal> {
    if !claim(h, t, id) {
        return Err(Refusal::Replay);
    }
    auth.challenge(policy, scope, id, response)
}
fn write(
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
fn files(path: &Path) -> usize {
    fs::read_dir(path.join("restricted")).unwrap().count()
}
fn child(path: &Path, mode: &str) {
    let (mut h, t) = host(path);
    let scope = scope();
    let mut policy = Policy::default();
    policy.grant(scope.clone());
    let mut auth = MockAuth::default();
    match mode {
        "crash" => {
            assert!(claim(&mut h, &t, "uncertain"));
            std::process::exit(73)
        }
        "replay" => {
            for id in OLD {
                assert_eq!(
                    challenge(
                        &mut h,
                        &t,
                        &mut auth,
                        &policy,
                        &scope,
                        id,
                        Response::Approved
                    )
                    .err(),
                    Some(Refusal::Replay)
                );
            }
            assert_eq!(files(path), 0);
        }
        "fresh" => {
            let g = challenge(
                &mut h,
                &t,
                &mut auth,
                &policy,
                &scope,
                "fresh",
                Response::Approved,
            )
            .unwrap();
            write(&g, &policy, &scope, "fresh", &path.join("restricted")).unwrap();
            assert_eq!(files(path), 1);
            assert_eq!(
                challenge(
                    &mut h,
                    &t,
                    &mut auth,
                    &policy,
                    &scope,
                    "fresh",
                    Response::Approved
                )
                .err(),
                Some(Refusal::Replay)
            );
        }
        "after" => {
            for id in OLD.iter().copied().chain(["fresh"]) {
                assert_eq!(
                    challenge(
                        &mut h,
                        &t,
                        &mut auth,
                        &policy,
                        &scope,
                        id,
                        Response::Approved
                    )
                    .err(),
                    Some(Refusal::Replay)
                );
            }
            assert_eq!(files(path), 1);
            assert_eq!(
                fs::read(path.join("restricted/synthetic-output")).unwrap(),
                b"synthetic"
            );
        }
        _ => panic!("unknown mode"),
    }
}
#[test]
fn p07_durable_across_processes() {
    if let Ok(mode) = env::var("PAWKO_P07_CHILD_MODE") {
        child(Path::new(&env::var("PAWKO_P07_DIR").unwrap()), &mode);
        return;
    }
    let path = env::temp_dir().join(format!("pawko-p07-durable-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    fs::create_dir(path.join("restricted")).unwrap();
    drop(Service::initialize(&path.join("state.sqlite"), "user", "device").unwrap());
    drop(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path.join("authority.lock"))
            .unwrap(),
    );
    let (mut h, t) = host(&path);
    let scope = scope();
    let mut policy = Policy::default();
    policy.grant(scope.clone());
    let mut auth = MockAuth::default();
    for (id, response, expected) in [
        ("missing", Response::Missing, Refusal::Missing),
        ("timeout", Response::Timeout, Refusal::Timeout),
        ("denied", Response::Denied, Refusal::Denied),
    ] {
        assert_eq!(
            challenge(&mut h, &t, &mut auth, &policy, &scope, id, response).err(),
            Some(expected)
        );
        assert_eq!(files(&path), 0);
    }
    let old = challenge(
        &mut h,
        &t,
        &mut auth,
        &policy,
        &scope,
        "old-approved",
        Response::Approved,
    )
    .unwrap();
    assert!(old.current(&policy, &scope, "old-approved"));
    policy.revoke(&scope);
    assert!(!old.current(&policy, &scope, "old-approved"));
    assert_eq!(
        write(
            &old,
            &policy,
            &scope,
            "old-approved",
            &path.join("restricted")
        ),
        Err(Refusal::Directory)
    );
    assert_eq!(
        challenge(
            &mut h,
            &t,
            &mut auth,
            &policy,
            &scope,
            "directory-revoked",
            Response::Approved
        )
        .err(),
        Some(Refusal::Directory)
    );
    assert_eq!(files(&path), 0);
    policy.grant(scope.clone());
    assert!(!old.current(&policy, &scope, "old-approved"));
    let mut restarted_policy = Policy::default();
    restarted_policy.grant(scope.clone());
    assert!(!old.current(&restarted_policy, &scope, "old-approved"));
    for id in &OLD[..5] {
        assert_eq!(
            challenge(
                &mut h,
                &t,
                &mut auth,
                &policy,
                &scope,
                id,
                Response::Approved
            )
            .err(),
            Some(Refusal::Replay)
        );
    }
    assert_eq!(files(&path), 0);
    drop(h);
    for (mode, code) in [("crash", 73), ("replay", 0), ("fresh", 0), ("after", 0)] {
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", TEST, "--nocapture"])
            .env("PAWKO_P07_CHILD_MODE", mode)
            .env("PAWKO_P07_DIR", &path)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(code), "{mode}");
    }
    assert_eq!(files(&path), 1);
    fs::remove_dir_all(path).unwrap();
    println!(
        "P07_DURABLE missing/timeout/denied/revoked/uncertain survived process exits; old grants stale; fresh write exactly once"
    );
}
