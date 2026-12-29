//! Only current_exe children owned by this test receive commands. No process lookup or signals.
mod upgrade;
use super::*;
use crate::{handoff::Write, vault::p08::supervised as album, Status};
use std::{
    fs::{self, DirBuilder},
    io::{BufRead, BufReader, Read, Write as _},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const ROOM: &str = "P10_SYNTHETIC_ALBUM";
const PARENT: &str = "P10_OWNED_PARENT";
const SMALL: &str = "紧凑";
const SAMPLE: &[u8] = b"\x89PNG\r\n\x1a\nsynthetic-startup";

struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).unwrap();
        let id = u128::from_le_bytes(bytes);
        let dir = std::env::temp_dir().join(format!("album-p10-{}-{id:032x}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&dir).unwrap();
        DirBuilder::new().mode(0o700).create(dir.join("business")).unwrap();
        Self(dir)
    }
    fn worker(&self) -> Child {
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "supervisor::tests::business::owned_album_worker",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(ROOM, &self.0)
            .env(PARENT, std::process::id().to_string())
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn read_scope() -> Scope {
    Scope {
        user: "fixture-user".into(),
        device: album::DEVICE.into(),
        page: "album".into(),
        action: "album.read".into(),
        task: album::TASK.into(),
        resource: "received-selection".into(),
    }
}

#[test]
fn owned_album_worker() {
    let Some(root) = std::env::var_os(ROOM) else {
        return;
    };
    let root = PathBuf::from(root);
    // SAFETY: getppid has no arguments or memory preconditions.
    let parent = unsafe { libc::getppid() } as u32;
    assert_eq!(std::env::var(PARENT).unwrap(), parent.to_string());
    assert_eq!(root.parent(), Some(std::env::temp_dir().as_path()));
    let prefix = format!("album-p10-{parent}-");
    let nonce = root.file_name().unwrap().to_str().unwrap().strip_prefix(&prefix).unwrap();
    assert_eq!(nonce.len(), 32);
    assert!(nonce.bytes().all(|c| c.is_ascii_hexdigit()));
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    assert_eq!(root.metadata().unwrap().mode() & 0o777, 0o700);
    let mut input = std::io::stdin().lock().bytes().map(|b| b.unwrap());
    match input.next().unwrap() {
        command @ (b'r' | b'w') => {
            let path = root.join("business");
            assert!(fs::symlink_metadata(&path).unwrap().is_dir());
            assert!(fs::read_dir(&path).unwrap().next().is_none());
            album::run(&path, command == b'w')
        }
        b'q' => {
            let v = album::storage(&root.join("business"));
            let verified = album::verify(&v);
            eprintln!("P10 pid={} explicit_verification={verified:?}", std::process::id());
        }
        mode => {
            let provider = match mode {
                b'a' | b'f' => album::PACKAGE,
                b'b' | b'g' => SMALL,
                _ => panic!("bad self-test command"),
            };
            let mut policy = Policy::default();
            let mut runtime = AlbumRuntime::new().unwrap();
            let scope = scope("health-only");
            policy.grant(scope.clone());
            let ticket = runtime.activate(provider, &policy, &scope).unwrap();
            if matches!(mode, b'f' | b'g') {
                assert_eq!(runtime.render(&ticket, &policy, &[SAMPLE], 2), Err(RenderError::InvalidCover));
                eprintln!(
                    "P10 pid={} package={provider} injected_boot_invalid_cover=2",
                    std::process::id()
                );
                std::process::exit(75);
            }
            // Independent synthetic work only. No task id, storage grant or source request.
            loop {
                let html = runtime.render(&ticket, &policy, &[SAMPLE], 1).unwrap();
                let html = std::str::from_utf8(&html).unwrap();
                let kind = if html.contains("<figure>") {
                    "figure"
                } else if html.contains("<small>") {
                    "small"
                } else {
                    panic!("bad album")
                };
                eprintln!(
                    "P10 pid={} package={provider} rendered={kind} bytes={}",
                    std::process::id(),
                    html.len()
                );
                match input.next() {
                    Some(b'p') => continue,
                    None => break,
                    _ => panic!("unexpected health command"),
                }
            }
        }
    }
}

fn preview(child: &mut Child, command: u8, kind: &str) {
    child.stdin.as_mut().unwrap().write_all(&[command]).unwrap();
    let mut log = String::new();
    BufReader::new(child.stderr.as_mut().unwrap()).read_line(&mut log).unwrap();
    assert!(
        log.starts_with(&format!("P10 pid={} ", child.id()))
            && log.contains(&format!("rendered={kind} bytes=")),
        "{log}"
    );
    assert!(child.try_wait().unwrap().is_none());
    eprint!("{log}");
}

fn stop(mut child: Child) {
    drop(child.stdin.take());
    let status = child.wait().unwrap();
    assert!(status.success());
    eprintln!("P10 reaped={} status=0", child.id());
}

fn run_to_exit(child: &mut Child, command: u8, code: i32) -> String {
    let pid = child.id();
    child.stdin.take().unwrap().write_all(&[command]).unwrap();
    let mut trace = String::new();
    child.stderr.take().unwrap().read_to_string(&mut trace).unwrap();
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(code), "{trace}");
    assert!(trace.contains(&format!("P10 pid={pid} ")), "{trace}");
    eprint!("{trace}");
    eprintln!("P10 reaped={pid} exit={code}");
    trace
}

// Failed is safe to report only after the failed startup child has been reaped.
fn startup_failure(room: &Sandbox, provider: &str) -> InitOutcome {
    let mode = if provider == album::PACKAGE {
        b'f'
    } else {
        assert_eq!(provider, SMALL);
        b'g'
    };
    let log = run_to_exit(&mut room.worker(), mode, 75);
    assert!(log.contains(&format!("package={provider} injected_boot_invalid_cover=2")));
    InitOutcome::Failed
}

fn assert_intact(dir: &Path, approved: bool) {
    let v = album::storage(dir);
    let task = v.restore(album::TASK).unwrap();
    let snapshot = task.snapshot();
    assert_eq!(snapshot.confirmed, approved);
    assert_eq!(snapshot.cover, 2);
    assert_eq!(task.progress(), 2);
    assert!(!task.session_live());
    assert!(snapshot.receipt.is_none());
    let mut lease = task.lease().clone();
    if approved {
        let Write::Submitted { operation, digest, .. } = lease.write().clone() else {
            panic!("submission missing")
        };
        assert_eq!(operation, album::OPERATION);
        assert_eq!(Some(digest.as_str()), task.bound_preview_digest());
        assert_eq!(lease.submit(&lease.token(), operation, digest), Err(Error::Pending));
    } else {
        assert_eq!(snapshot.status, Status::Review);
        assert!(matches!(lease.write(), Write::Ready));
    }
    for name in ["round-robin", "priority"] {
        let mut scheduler = crate::scheduler::built_in(name, 1).unwrap();
        assert_eq!(scheduler.choose(&[crate::scheduler::Candidate { task: &task, priority: 1 }]), None);
    }
}

fn protected_files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for item in fs::read_dir(dir).unwrap() {
        let entry = item.unwrap();
        if entry.file_type().unwrap().is_file() {
            files.push((entry.file_name().into_string().unwrap(), fs::read(entry.path()).unwrap()));
        }
    }
    files.sort();
    files
}

#[test]
fn supervised_review_and_lost_receipt_survive_real_builtin_exit() {
    for approved in [false, true] {
        let room = Sandbox::new();
        let folder = room.0.join("business");
        let mut store = FileStore(room.0.clone());
        let mut peer_store = MemoryStore::default();
        let primary = read_scope();
        let peer_scope = scope("independent-task");
        let mut policy = Policy::default();
        policy.grant(primary.clone());
        policy.grant(peer_scope.clone());
        let mut peer =
            AlbumSupervisor::new(&policy, peer_scope, album::PACKAGE, room.worker(), &mut peer_store)
                .ok()
                .unwrap();
        preview(peer.child.as_mut().unwrap(), b'a', "figure");
        let mut host =
            AlbumSupervisor::new(&policy, primary.clone(), album::PACKAGE, room.worker(), &mut store)
                .ok()
                .unwrap();
        assert_eq!(host.poll_and_recover(&policy, &mut store, |_| panic!("live child")), Recovery::Running);
        // Retain the old non-cloneable handle to exercise callbacks across fencing.
        let previous = host.ticket.take().unwrap();
        assert!(host.runtime.listen(&previous, &policy, 10));
        let original = host.child.as_mut().unwrap();
        let pid = original.id();
        let log = if approved { run_to_exit(original, b'w', 73) } else { run_to_exit(original, b'r', 74) };
        assert!(log.contains(&format!("P10 pid={pid} built_in={} task={}", album::PACKAGE, album::TASK)));
        assert!(log.contains("review=1 cover=2 progress=2 digest="));
        assert_eq!(log.matches("write_calls=1 receipt=lost").count(), usize::from(approved));
        assert_intact(&folder, approved);
        let before = protected_files(&folder);
        assert_eq!(
            before.iter().filter(|(name, _)| name.starts_with("out_")).count(),
            usize::from(approved)
        );
        assert!(host.runtime.current(&previous, &policy));
        let mut providers = Vec::new();
        let outcome = host.poll_and_recover(&policy, &mut store, |name| {
            let saved = FileStore(room.0.clone()).load().unwrap().unwrap();
            assert!(saved.blocked());
            let reason = if providers.is_empty() { Fault::ProcessExited } else { Fault::RestartFailed };
            assert_eq!(saved.faults().get(album::PACKAGE), Some(&reason));
            eprintln!(
                "P10 before_init={name} previous={reason:?} fence_rev={} blocked=true",
                saved.revision()
            );
            providers.push(name.to_string());
            if name == album::PACKAGE {
                startup_failure(&room, name)
            } else {
                let mut fallback = room.worker();
                preview(&mut fallback, b'b', "small");
                InitOutcome::Ready(Some(fallback))
            }
        });
        assert_eq!(outcome, Recovery::Recovered(SMALL.into()));
        assert_eq!(providers, [album::PACKAGE, SMALL]);
        assert!(!host.runtime.current(&previous, &policy));
        assert!(!host.runtime.dispatch(&previous, &policy, 10, || panic!("stale listener")));
        assert_eq!(host.runtime.render(&previous, &policy, &[SAMPLE], 1), Err(RenderError::NotAuthorized));
        assert_eq!(host.state().faults().get(album::PACKAGE), Some(&Fault::RestartFailed));
        assert_eq!(host.selected(), album::PACKAGE);
        eprintln!(
            "P10 persisted={} fallback={SMALL} stale_callbacks=denied stale_render=denied",
            serde_json::to_string(host.state()).unwrap()
        );
        assert_eq!(host.active.as_deref(), Some(SMALL));
        assert!(String::from_utf8(host.render(&policy, &[SAMPLE], 1).unwrap())
            .unwrap()
            .contains("<small>"));
        assert_eq!(
            peer.poll_and_recover(&policy, &mut peer_store, |_| panic!("peer restarted")),
            Recovery::Running
        );
        assert!(String::from_utf8(peer.render(&policy, &[SAMPLE], 1).unwrap())
            .unwrap()
            .contains("<figure>"));
        preview(peer.child.as_mut().unwrap(), b'p', "figure");
        let unrelated = peer.begin_disable(album::PACKAGE, &mut peer_store).unwrap();
        stop(unrelated);
        peer.acknowledge_stopped(&mut peer_store).unwrap();
        for (action, resource) in [
            ("export.write", "private-album"),
            ("export.confirm", "private-album"),
            ("export.reconcile", "private-album"),
            ("album.read", "excluded.png"),
            ("network.upload", "private-album"),
        ] {
            let extra = Scope { action: action.into(), resource: resource.into(), ..primary.clone() };
            assert!(policy.authorize(&extra).is_none());
        }
        assert_intact(&folder, approved);
        assert_eq!(protected_files(&folder), before);
        preview(host.child.as_mut().unwrap(), b'p', "small");
        let fallback = host.begin_disable(SMALL, &mut store).unwrap();
        stop(fallback);
        host.acknowledge_stopped(&mut store).unwrap();
        let state = host.state().clone();
        eprintln!("P10 reopening state={}", serde_json::to_string(&state).unwrap());
        drop(host);
        let mut reopened =
            AlbumSupervisor::restore(primary.clone(), &mut FileStore(room.0.clone())).unwrap();
        assert_eq!(reopened.state(), &state);
        assert!(reopened.blocked());
        assert!(reopened.enable(album::PACKAGE, &mut store).is_err());
        reopened.acknowledge_stopped(&mut store).unwrap();
        assert_eq!(
            reopened.start(&policy, album::PACKAGE, &mut store, |_| panic!("automatic start")),
            Recovery::Blocked
        );
        reopened.enable(album::PACKAGE, &mut store).unwrap();
        assert!(reopened.render(&policy, &[SAMPLE], 1).is_err());
        assert!(reopened.quarantined(SMALL));
        assert_eq!(
            reopened.start(&policy, album::PACKAGE, &mut store, |_| {
                let mut fresh = room.worker();
                preview(&mut fresh, b'a', "figure");
                InitOutcome::Ready(Some(fresh))
            }),
            Recovery::Recovered(album::PACKAGE.into())
        );
        assert!(String::from_utf8(reopened.render(&policy, &[SAMPLE], 1).unwrap())
            .unwrap()
            .contains("<figure>"));
        assert!(!reopened.runtime.current(&previous, &policy));
        policy.revoke(&primary);
        assert!(reopened.render(&policy, &[SAMPLE], 1).is_err());
        stop(reopened.begin_disable(album::PACKAGE, &mut store).unwrap());
        reopened.acknowledge_stopped(&mut store).unwrap();
        assert_eq!(protected_files(&folder), before);
        assert_intact(&folder, approved);
        eprintln!("P10 encrypted_records_unchanged={} durable_outputs={} scheduler_candidates=0 confirmed={approved}",before.len(),usize::from(approved));
        eprintln!("P10 reopen revision={} fenced=true peer_ok=true recovery_preview_only=true permissions_added=0 task_changed=false",state.revision);
        if approved {
            // Separate synthetic recovery session. No export is dispatched on provider activation.
            eprintln!("P10 explicit_synthetic_reconcile_only=true");
            let output = folder.join(format!("out_{}", album::TASK));
            let offline = room.0.join("missing");
            fs::rename(&output, &offline).unwrap();
            let unknown = run_to_exit(&mut room.worker(), b'q', 0);
            assert!(unknown.contains("explicit_verification=None"));
            assert!(unknown.contains("reconcile_reads=1 delivery_reads=0 write_calls=0"));
            assert!(!output.exists());
            assert_intact(&folder, true);
            fs::rename(offline, &output).unwrap();
            for required in [1, 0] {
                let read = run_to_exit(&mut room.worker(), b'q', 0);
                assert!(read.contains(&format!(
                    "reconcile_reads={required} delivery_reads=1 write_calls=0 cover=2"
                )));
                assert!(read.contains("explicit_verification=Some("));
            }
            assert_eq!(
                fs::read(output).unwrap(),
                before.iter().find(|(name, _)| name.starts_with("out_")).unwrap().1
            );
        }
    }
}

#[test]
fn both_launch_checks_fail_and_no_automatic_retry_or_grant_restoration() {
    let room = Sandbox::new();
    let mut store = FileStore(room.0.clone());
    let read = read_scope();
    let mut policy = Policy::default();
    policy.grant(read.clone());
    let mut supervisor =
        AlbumSupervisor::new(&policy, read.clone(), album::PACKAGE, room.worker(), &mut store)
            .ok()
            .unwrap();
    let child = supervisor.child.as_mut().unwrap();
    assert!(run_to_exit(child, b'r', 74).contains("review=1 cover=2"));
    let original = protected_files(&room.0.join("business"));
    let mut attempts = Vec::new();
    assert_eq!(
        supervisor.poll_and_recover(&policy, &mut store, |provider| {
            attempts.push(provider.to_string());
            startup_failure(&room, provider)
        }),
        Recovery::Blocked
    );
    assert_eq!(attempts, [album::PACKAGE, SMALL]);
    assert!(
        supervisor.blocked() && supervisor.quarantined(album::PACKAGE) && supervisor.quarantined(SMALL)
    );
    assert!(supervisor.render(&policy, &[SAMPLE], 1).is_err());
    assert_eq!(
        supervisor.poll_and_recover(&policy, &mut store, |_| panic!("blind retry")),
        Recovery::Blocked
    );
    let failed_state = supervisor.state().clone();
    eprintln!("P10 exhausted={}", serde_json::to_string(&failed_state).unwrap());
    drop(supervisor);
    let mut reopened = AlbumSupervisor::restore(read.clone(), &mut store).unwrap();
    assert_eq!(reopened.state(), &failed_state);
    assert!(reopened.blocked());
    reopened.acknowledge_stopped(&mut store).unwrap();
    assert_eq!(
        reopened.start(&policy, SMALL, &mut store, |_| panic!("disabled fallback")),
        Recovery::Blocked
    );
    policy.revoke(&read);
    reopened.enable(SMALL, &mut store).unwrap();
    assert_eq!(reopened.start(&policy, SMALL, &mut store, |_| panic!("revoked launch")), Recovery::Blocked);
    assert!(reopened.blocked());
    assert!(policy.authorize(&read).is_none());
    assert_eq!(protected_files(&room.0.join("business")), original);
    eprintln!("P10 attempts={attempts:?} both_failed=true reauthorized=false old_task_replayed=false");
}
