use super::*;
use crate::{scheduler::Candidate, task::TaskControl::*};

#[test]
fn album_pause_fences_dispatch_until_executor_ack_and_user_resume() {
    let (mut task, _photos, preview, mut policy, confirm, _, write, runtime, ticket, token) =
        album_session("甲", "甲Mac", "pause-album", 2, 2, "画册");
    let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
    let mut host = MemoryHost::new("pause-album", preview.clone());
    let mut list = Checklist::new("甲", "甲Mac", "independent", "旅行清单", checklist_items(5)).unwrap();
    let mut playback = Playback::default();
    let round = playback.begin_round().unwrap();
    let mut scheduler = crate::scheduler::built_in("round-robin", 1).unwrap();
    let rev = task.snapshot().revision;
    task.confirm(&policy, &confirm, 1, rev, &token, &access, |_| Ok(())).unwrap();
    let expected = task.preview_binding().cloned();
    let [pause, ack, resume] = controls(&mut policy, &write);
    let mut current = token.clone();
    assert_eq!(scheduler.choose(&[Candidate { task: &task, priority: 1 }]), Some(0));
    for (command, grant, status) in [
        (RequestPause, &pause, Status::PausePending),
        (ConfirmPause, &ack, Status::Paused),
        (Resume, &resume, Status::Running),
    ] {
        let rev = task.snapshot().revision;
        current = task
            .control(&policy, grant, 1, rev, &current, command, &access, |next| {
                assert_eq!(next.snapshot().status, status);
                assert_eq!(next.snapshot().revision, rev + 1);
                Ok(())
            })
            .unwrap();
        assert_eq!(task.snapshot().status, status);
        assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
        assert_eq!(task.preview_binding(), expected.as_ref());
        assert_eq!((task.snapshot().cover, task.progress(), task.draft()), (2, 2, "合成旅行草稿"));
        assert_eq!(task.resource(), write.resource);
        list.step().unwrap();
        if status == Status::Paused {
            crate::voice_service::tests::continue_synthetic_voice();
            playback.interrupt().unwrap();
            assert!(!playback.say(round, "迟到"));
            let fresh = playback.begin_round().unwrap();
            assert!(playback.say(fresh, "语音已继续"));
            assert_eq!(task.snapshot().status, Status::Paused);
        }
        if status != Status::Running {
            assert_eq!(
                task.reopen_review(&policy, &confirm, 1, rev + 1, &current, &access, |_| panic!()),
                Err(TaskError::Denied)
            );
            assert!(task
                .switch_scheduler(&policy, &write, 1, rev + 1, "priority".into(), 1, |_| panic!())
                .is_err());
        }
        let selected = scheduler.choose(&[Candidate { task: &task, priority: 1 }]);
        assert_eq!(selected, (status == Status::Running).then_some(0));
        assert_eq!(
            task.execute(&policy, &write, 1, rev + 1, &token, "late", &digest(&preview), &access, &mut host),
            WriteOutcome::Denied
        );
        assert_eq!(host.writes, 0);
    }
    let rev = task.snapshot().revision;
    assert_ne!(current, token);
    assert_eq!(
        task.control(&policy, &ack, 1, rev, &current, ConfirmPause, &access, |_| panic!()),
        Err(TaskError::Denied)
    );
    assert_eq!(
        task.control(&policy, &resume, 1, rev, &current, Resume, &access, |_| panic!()),
        Err(TaskError::Denied)
    );
    let mut second_cycle = task.clone();
    second_cycle.control(&policy, &pause, 1, rev, &current, RequestPause, &access, |_| Ok(())).unwrap();
    assert_eq!(
        second_cycle.control(&policy, &ack, 1, rev + 1, &token, ConfirmPause, &access, |_| panic!()),
        Err(TaskError::Stale)
    );
    assert_eq!(second_cycle.snapshot().status, Status::PausePending);
    assert_eq!(
        task.execute(&policy, &write, 1, rev, &current, "export", &digest(&preview), &access, &mut host),
        WriteOutcome::Written
    );
    assert_eq!(task.snapshot().status, Status::Done);
    assert_eq!(host.output.as_ref(), Some(&preview));
    assert_eq!(
        task.execute(&policy, &write, 1, rev + 1, &current, "again", &digest(&preview), &access, &mut host),
        WriteOutcome::Denied
    );
    assert_eq!(host.writes, 1);
    assert_eq!(list.progress(), 3);
    assert_eq!(
        task.control(&policy, &pause, 1, rev + 1, &current, RequestPause, &access, |_| panic!()),
        Err(TaskError::Denied)
    );
    println!("ALBUM_CONTROL pending>paused>running>done paused_writes=0 explicit_writes=1 cover=2 list=3");
}

fn controls(policy: &mut Policy, write: &Scope) -> [Scope; 3] {
    ["task.pause", "task.pause.ack", "task.resume"].map(|id| {
        let grant = Scope { action: id.into(), ..write.clone() };
        assert!(policy.grant(grant.clone()));
        grant
    })
}

#[test]
fn album_pause_rejects_wrong_identity_stale_receipts_and_revoked_scopes() {
    let (mut task, _, _, mut policy, confirm, read, write, runtime, ticket, token) =
        album_session(OWNER, MAC, TASK, 2, 2, "画册");
    let [pause, ack, resume] = controls(&mut policy, &write);
    let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
    let initial = task.snapshot().revision;
    let mut wrong = pause.clone();
    wrong.task = "other".into();
    assert!(policy.grant(wrong.clone()));
    let foreign =
        Lease::new("other".into(), task.lease().agent().into(), task.lease().scheduler().into()).unwrap().token();
    macro_rules! reject {
        ($scope:expr,$term:expr,$rev:expr,$token:expr,$command:expr,$error:expr) => {
            assert_eq!(
                task.control(&policy, $scope, $term, $rev, $token, $command, &access, |_| panic!(
                    "denied checkpoint"
                )),
                Err($error)
            );
        };
    }
    reject!(&pause, 1, initial, &token, RequestPause, TaskError::Denied);
    task.confirm(&policy, &confirm, 1, initial, &token, &access, |_| Ok(())).unwrap();
    let rev = initial + 1;
    reject!(&wrong, 1, rev, &token, RequestPause, TaskError::Denied);
    reject!(&pause, 2, rev, &token, RequestPause, TaskError::Stale);
    reject!(&pause, 1, rev, &foreign, RequestPause, TaskError::Stale);
    reject!(&ack, 1, rev, &token, ConfirmPause, TaskError::Denied);
    policy.revoke(&pause);
    reject!(&pause, 1, rev, &token, RequestPause, TaskError::Denied);
    policy.grant(pause.clone());
    task.control(&policy, &pause, 1, rev, &token, RequestPause, &access, |_| Ok(())).unwrap();
    let pending = rev + 1;
    reject!(&pause, 1, pending, &token, RequestPause, TaskError::Denied);
    reject!(&resume, 1, pending, &token, Resume, TaskError::Denied);
    reject!(&ack, 1, rev, &token, ConfirmPause, TaskError::Stale);
    reject!(&ack, 1, pending, &foreign, ConfirmPause, TaskError::Stale);
    reject!(&pause, 1, pending, &token, ConfirmPause, TaskError::Denied);
    policy.revoke(&ack);
    reject!(&ack, 1, pending, &token, ConfirmPause, TaskError::Denied);
    assert_eq!(task.snapshot().status, Status::PausePending);
    policy.grant(ack.clone());
    task.control(&policy, &ack, 1, pending, &token, ConfirmPause, &access, |_| Ok(())).unwrap();
    let paused = pending + 1;
    reject!(&ack, 1, paused, &token, ConfirmPause, TaskError::Denied);
    reject!(&resume, 1, pending, &token, Resume, TaskError::Stale);
    reject!(&resume, 1, paused, &foreign, Resume, TaskError::Stale);
    for grant in [&write, &resume] {
        policy.revoke(grant);
        reject!(&resume, 1, paused, &token, Resume, TaskError::Denied);
        policy.grant(grant.clone());
    }
    policy.revoke(&read);
    policy.grant(read);
    reject!(&resume, 1, paused, &token, Resume, TaskError::Denied);
    assert_eq!(task.snapshot().status, Status::Paused);
    assert_eq!(task.snapshot().revision, paused);
    println!("ALBUM_CONTROL stale=denied foreign=denied revoked=denied regrant_old_access=denied pending_without_ack=pending");
}

#[test]
fn album_pause_checkpoint_failure_blocks_dispatch_and_recovery_keeps_the_saved_phase() {
    let room = Room::new("pause");
    DirBuilder::new().mode(0o700).create(room.path().join("vault")).unwrap();
    let scopes = album_scopes(OWNER, MAC, TASK);
    let (mut task, photos, bytes, mut policy, confirm, read, write, runtime, ticket, token) =
        album_session(OWNER, MAC, TASK, 2, 2, "画册");
    policy.grant(scopes.session.clone());
    let [pause, ack, resume] = controls(&mut policy, &write);
    let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
    let vault = open_vault(room.path(), [37; 32], OWNER, MAC);
    let saved = |next: &AlbumTask| vault.checkpoint(next).map_err(|_| ());
    task.confirm(&policy, &confirm, 1, 2, &token, &access, saved).unwrap();
    let mut blocked = task.clone();
    assert_eq!(
        blocked.control(&policy, &pause, 1, 3, &token, RequestPause, &access, |_| Err(())),
        Err(TaskError::CheckpointFailed)
    );
    assert!(!blocked.session_live());
    assert_eq!(
        blocked.execute(&policy, &write, 1, 3, &token, "blocked", &digest(&bytes), &access, &mut NoWriteHost),
        WriteOutcome::Denied
    );
    task.control(&policy, &pause, 1, 3, &token, RequestPause, &access, saved).unwrap();
    let binding = task.preview_binding().cloned();
    drop(vault);
    let vault = open_vault(room.path(), [37; 32], OWNER, MAC);
    let mut task = vault.restore(TASK).unwrap();
    assert_eq!(task.snapshot().status, Status::PausePending);
    assert_eq!(
        task.control(&policy, &ack, 1, 4, &token, ConfirmPause, &access, |_| panic!()),
        Err(TaskError::Blocked)
    );
    let fresh = rebind(&vault, &policy, &mut task, "request-restored", &scopes.session);
    assert_eq!(
        task.control(&policy, &ack, 1, 5, &token, ConfirmPause, &access, |_| panic!()),
        Err(TaskError::Stale)
    );
    assert_eq!(
        task.control(&policy, &resume, 1, 5, &fresh, Resume, &access, |_| panic!()),
        Err(TaskError::Denied)
    );
    assert_eq!(
        task.execute(&policy, &write, 1, 5, &fresh, "blocked", &digest(&bytes), &access, &mut NoWriteHost),
        WriteOutcome::Denied
    );
    assert_eq!(
        task.control(&policy, &ack, 1, 5, &fresh, ConfirmPause, &access, |next| {
            vault.checkpoint(next).unwrap();
            Err(())
        }),
        Err(TaskError::CheckpointFailed)
    );
    assert!(!task.session_live());
    drop(vault);
    let vault = open_vault(room.path(), [37; 32], OWNER, MAC);
    let mut task = vault.restore(TASK).unwrap();
    assert_eq!(task.snapshot().status, Status::Paused);
    let next = rebind(&vault, &policy, &mut task, "paused-restored", &scopes.session);
    assert_eq!(task.snapshot().status, Status::Paused);
    assert_eq!(task.preview_binding(), binding.as_ref());
    assert!(task.snapshot().confirmed);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(output_count(room.path()), 0);
    let saved = |next: &AlbumTask| vault.checkpoint(next).map_err(|_| ());
    assert_eq!(task.control(&policy, &resume, 1, 7, &fresh, Resume, &access, |_| panic!()), Err(TaskError::Stale));
    let resumed = task.control(&policy, &resume, 1, 7, &next, Resume, &access, saved).unwrap();
    assert_eq!(
        task.control(&policy, &resume, 1, 8, &resumed, Resume, &access, |_| panic!()),
        Err(TaskError::Denied)
    );
    assert_eq!(
        task.execute(&policy, &write, 1, 8, &resumed, "blocked", &digest(&bytes), &access, &mut NoWriteHost),
        WriteOutcome::Denied
    );
    task.reopen_review(&policy, &confirm, 1, 8, &resumed, &access, saved).unwrap();
    let binding = album_exporter("画册").unwrap();
    let reviewed = task
        .preview(&policy, &confirm, &read, 1, 9, &resumed, &photos_refs(&photos), &binding, &access, saved)
        .unwrap();
    assert_eq!(reviewed, bytes);
    task.confirm(&policy, &confirm, 1, 10, &resumed, &access, saved).unwrap();
    let mut host = NativeAlbumHost::new(&vault, &policy, write.clone(), &task, "one".into(), reviewed).unwrap();
    assert_eq!(
        task.execute(&policy, &write, 1, 11, &resumed, "one", &digest(&bytes), &access, &mut host),
        WriteOutcome::Written
    );
    assert_eq!(
        task.control(&policy, &pause, 1, 12, &resumed, RequestPause, &access, |_| panic!()),
        Err(TaskError::Denied)
    );
    assert_eq!(
        task.execute(&policy, &write, 1, 12, &resumed, "twice", &digest(&bytes), &access, &mut NoWriteHost),
        WriteOutcome::Denied
    );
    let stored = vault.restore(TASK).unwrap();
    assert_eq!(stored.snapshot().status, Status::Done);
    assert_eq!(stored.snapshot().receipt.as_ref().unwrap().digest, digest(&bytes));
    assert_eq!(output_count(room.path()), 1);
    println!("ALBUM_CONTROL reopened=pending+paused stale_owner=denied reapproval=identical verified_outputs=1 failed_checkpoints=2");
}

#[test]
fn album_pause_legacy_running_checkpoint_requires_a_new_view() {
    let mut task: AlbumTask =
        serde_json::from_str(include_str!("../../tests/fixtures/album-running.json")).unwrap();
    assert_eq!(task.snapshot().status, Status::Running);
    assert_eq!(task.snapshot().cover, 2);
    assert!(task.snapshot().confirmed);
    let mut policy = Policy::default();
    let write = album_scopes("user", "device", "album").write;
    let session = Scope { action: "session.rebind".into(), ..write.clone() };
    let read = Scope { action: "album.read".into(), ..write.clone() };
    for g in [&session, &read, &write] {
        policy.grant(g.clone());
    }
    let [pause, ack, resume] = controls(&mut policy, &write);
    let mut runtime = AlbumRuntime::new().unwrap();
    let ticket = runtime.activate("画册", &policy, &read).unwrap();
    let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
    let old = task.lease().token();
    assert_eq!(
        task.control(&policy, &pause, 1, 4, &old, RequestPause, &access, |_| panic!()),
        Err(TaskError::Blocked)
    );
    let token = task.rebind_view(&policy, &session, 1, 4, "view-legacy".into(), |_| Ok(())).unwrap();
    task.control(&policy, &pause, 1, 5, &token, RequestPause, &access, |_| Ok(())).unwrap();
    task.control(&policy, &ack, 1, 6, &token, ConfirmPause, &access, |_| Ok(())).unwrap();
    let next = task.control(&policy, &resume, 1, 7, &token, Resume, &access, |_| Ok(())).unwrap();
    assert_ne!(token, next);
    assert_eq!(task.draft(), "draft");
    assert!(task.preview_binding().is_none());
    assert_eq!(task.snapshot().revision, 8);
    let mut invalid = serde_json::to_value(&task).unwrap();
    invalid["snapshot"]["status"] = json!("paused");
    invalid["snapshot"]["confirmed"] = json!(false);
    let mut incomplete: AlbumTask = serde_json::from_value(invalid).unwrap();
    assert_eq!(
        incomplete.rebind_view(&policy, &session, 1, 8, "reject".into(), |_| panic!()),
        Err(TaskError::Denied)
    );
    println!("ALBUM_CONTROL legacy=9992965 rebound=1 pause_resume=ok synthetic_unbound_only=1");
}

pub(super) fn reject_unknown_controls(
    task: &mut AlbumTask,
    policy: &mut Policy,
    write: &Scope,
    token: &Token,
    access: &RuntimeAccess<'_>,
) {
    let [pause, ack, resume] = controls(policy, write);
    let revision = task.snapshot().revision;
    for (scope, command) in [(&pause, RequestPause), (&ack, ConfirmPause), (&resume, Resume)] {
        assert_eq!(
            task.control(policy, scope, 1, revision, token, command, access, |_| panic!()),
            Err(TaskError::Denied)
        );
    }
    assert!(matches!(task.lease().write(), crate::handoff::Write::Submitted { .. }));
    assert_eq!(task.snapshot().revision, revision);
}

const COMBINED_KEY: [u8; 32] = [0x6b; 32];
const COMBINED_OPERATION: &str = "album-combined-cover2-export";

struct CountingHost<'a> {
    inner: NativeAlbumHost<'a>,
    readbacks: u32,
    writes: u32,
}
impl AlbumTaskHost for CountingHost<'_> {
    fn checkpoint(&mut self, task: &AlbumTask) -> Result<(), ()> {
        self.inner.checkpoint(task)
    }
    fn recheck(&mut self) -> bool {
        self.inner.recheck()
    }
    fn write_and_readback(&mut self, operation: &str, permit: WritePermit<'_>) -> Result<String, ()> {
        self.writes += 1;
        self.inner.write_and_readback(operation, permit)
    }
    fn readback(&mut self, operation: &str, permit: TaskReadPermit<'_>) -> Result<Option<String>, ()> {
        self.readbacks += 1;
        self.inner.readback(operation, permit)
    }
}

pub(super) fn worker_combined(root: &Path, action: &str) {
    match action {
        "pending-reopen" => {
            let vault = open_vault(root, COMBINED_KEY, OWNER, MAC);
            let mut task = vault.restore(TASK).unwrap();
            let scopes = album_scopes(OWNER, MAC, TASK);
            let mut policy = policy_all(&scopes);
            let [_, ack, resume] = controls(&mut policy, &scopes.write);
            assert_eq!(task.snapshot().status, Status::PausePending);
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.resource(), "private-album");
            assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
            assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "round-robin");
            assert!(!task.session_live());
            let old = task.lease().token();
            let expected = task.bound_preview_digest().unwrap().to_owned();
            let revision = task.snapshot().revision;
            let view = format!("view-combined-pending-{}", std::process::id());
            let current = rebind(&vault, &policy, &mut task, &view, &scopes.session);
            assert_ne!(current, old);
            assert_eq!(task.snapshot().status, Status::PausePending);
            assert_eq!(task.snapshot().revision, revision + 1);
            assert!(task.session_live());
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.resource(), "private-album");
            assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "round-robin");
            assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
            let mut runtime = AlbumRuntime::new().unwrap();
            let ticket = runtime.activate("画册", &policy, &scopes.read).unwrap();
            let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
            let rev = task.snapshot().revision;
            assert_eq!(task.switch_agent(&policy, &scopes.confirm, 1, rev, "original-first".into(), 1, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.switch_scheduler(&policy, &scopes.write, 1, rev, "priority".into(), 1, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.reopen_review(&policy, &scopes.confirm, 1, rev, &current, &access, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.control(&policy, &resume, 1, rev, &current, Resume, &access, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.control(&policy, &ack, 1, rev, &old, ConfirmPause, &access, |_| panic!()), Err(TaskError::Stale));
            let mut host = NoWriteHost;
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &current, COMBINED_OPERATION, &expected, &access, &mut host), WriteOutcome::Denied);
            assert_eq!(task.snapshot().status, Status::PausePending);
            assert_eq!(output_count(root), 0);
            let next = task.control(&policy, &ack, 1, rev, &current, ConfirmPause, &access, |t| vault.checkpoint(t).map_err(|_| ())).unwrap();
            assert_eq!(next, current);
            assert_eq!(task.snapshot().status, Status::Paused);
            assert_eq!(task.snapshot().revision, rev + 1);
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.resource(), "private-album");
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "round-robin");
            assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
            assert_eq!(output_count(root), 0);
            emit(&[
                ("state", "paused"),
                ("rebind", "1"),
                ("cover", "2"),
                ("progress", "3"),
                ("draft_kept", "1"),
                ("preview_kept", "1"),
                ("confirmed", "1"),
                ("agent", "date-first"),
                ("scheduler", "round-robin"),
                ("agent_switch", "denied"),
                ("scheduler_switch", "denied"),
                ("reopen_review", "denied"),
                ("resume_before_ack", "denied"),
                ("old_token", "stale"),
                ("blind_execute", "denied"),
                ("ack", "ok"),
                ("outputs", "0"),
            ]);
        }
        "paused-reopen" => {
            let vault = open_vault(root, COMBINED_KEY, OWNER, MAC);
            let mut task = vault.restore(TASK).unwrap();
            let scopes = album_scopes(OWNER, MAC, TASK);
            let mut policy = policy_all(&scopes);
            let [pause, ack, resume] = controls(&mut policy, &scopes.write);
            assert_eq!(task.snapshot().status, Status::Paused);
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.resource(), "private-album");
            assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
            assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "round-robin");
            assert!(!task.session_live());
            let old = task.lease().token();
            let expected = task.bound_preview_digest().unwrap().to_owned();
            let revision = task.snapshot().revision;
            let mut runtime = AlbumRuntime::new().unwrap();
            let ticket = runtime.activate("画册", &policy, &scopes.read).unwrap();
            let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
            let view = format!("view-combined-paused-{}", std::process::id());
            let current = rebind(&vault, &policy, &mut task, &view, &scopes.session);
            assert_ne!(current, old);
            assert_eq!(task.snapshot().status, Status::Paused);
            assert_eq!(task.snapshot().revision, revision + 1);
            assert!(task.session_live());
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.resource(), "private-album");
            assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "round-robin");
            assert_eq!(task.agent_version(), Some(1));
            assert_eq!(task.scheduler_version(), Some(1));
            assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
            let rev = task.snapshot().revision;
            assert_eq!(task.switch_agent(&policy, &scopes.confirm, 1, rev, "original-first".into(), 1, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.switch_scheduler(&policy, &scopes.write, 1, rev, "priority".into(), 1, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.reopen_review(&policy, &scopes.confirm, 1, rev, &current, &access, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.control(&policy, &pause, 1, rev, &current, RequestPause, &access, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.control(&policy, &ack, 1, rev, &current, ConfirmPause, &access, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.control(&policy, &resume, 1, rev, &old, Resume, &access, |_| panic!()), Err(TaskError::Stale));
            assert_eq!(task.control(&policy, &pause, 1, rev, &current, Resume, &access, |_| panic!()), Err(TaskError::Denied));
            let mut host = NoWriteHost;
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &current, COMBINED_OPERATION, &expected, &access, &mut host), WriteOutcome::Denied);
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &old, COMBINED_OPERATION, &expected, &access, &mut host), WriteOutcome::Denied);
            assert_eq!(task.snapshot().status, Status::Paused);
            assert_eq!(output_count(root), 0);
            let resumed = task.control(&policy, &resume, 1, rev, &current, Resume, &access, |t| vault.checkpoint(t).map_err(|_| ())).unwrap();
            assert_ne!(resumed, current);
            assert_eq!(task.snapshot().status, Status::Running);
            assert_eq!(task.snapshot().revision, rev + 1);
            assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "round-robin");
            assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
            let rev = task.snapshot().revision;
            assert_eq!(task.control(&policy, &resume, 1, rev, &current, Resume, &access, |_| panic!()), Err(TaskError::Stale));
            assert_eq!(task.control(&policy, &resume, 1, rev, &resumed, Resume, &access, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.switch_agent(&policy, &scopes.confirm, 1, rev, "original-first".into(), 1, |_| panic!()), Err(TaskError::Denied));
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &resumed, COMBINED_OPERATION, &expected, &access, &mut host), WriteOutcome::Denied);
            assert_eq!(task.snapshot().status, Status::Running);
            let switched = task.switch_scheduler(&policy, &scopes.write, 1, rev, "priority".into(), 1, |t| vault.checkpoint(t).map_err(|_| ())).unwrap();
            assert_ne!(switched, resumed);
            assert_eq!(task.snapshot().status, Status::Running);
            assert_eq!(task.snapshot().revision, rev + 1);
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "priority");
            assert_eq!(task.scheduler_version(), Some(1));
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
            let rev = task.snapshot().revision;
            assert_eq!(task.control(&policy, &pause, 1, rev, &resumed, RequestPause, &access, |_| panic!()), Err(TaskError::Stale));
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &resumed, COMBINED_OPERATION, &expected, &access, &mut host), WriteOutcome::Denied);
            task.reopen_review(&policy, &scopes.confirm, 1, rev, &switched, &access, |t| vault.checkpoint(t).map_err(|_| ())).unwrap();
            assert_eq!(task.snapshot().status, Status::Review);
            assert!(!task.snapshot().confirmed);
            assert!(task.snapshot().receipt.is_none());
            assert!(task.preview_binding().is_none());
            assert!(task.bound_preview_digest().is_none());
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "priority");
            assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
            let rev = task.snapshot().revision;
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &switched, COMBINED_OPERATION, &expected, &access, &mut host), WriteOutcome::Denied);
            let photos = synthetic_images(3);
            let refs = photos_refs(&photos);
            let exporter = album_exporter("画册").unwrap();
            let preview = task.preview(&policy, &scopes.confirm, &scopes.read, 1, rev, &switched, &refs, &exporter, &access, |t| vault.checkpoint(t).map_err(|_| ())).unwrap();
            let html = std::str::from_utf8(&preview).unwrap();
            assert!(html.contains("封面 · 第 2 张"));
            assert!(!html.contains("封面 · 第 1 张"));
            assert_eq!(digest(&preview), expected);
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            let rev = task.snapshot().revision;
            task.confirm(&policy, &scopes.confirm, 1, rev, &switched, &access, |t| vault.checkpoint(t).map_err(|_| ())).unwrap();
            assert_eq!(task.snapshot().status, Status::Running);
            assert!(task.snapshot().confirmed);
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "priority");
            let rev = task.snapshot().revision;
            let mut lost = LostHost {
                inner: NativeAlbumHost::new(&vault, &policy, scopes.write.clone(), &task, COMBINED_OPERATION.into(), preview.clone()).unwrap(),
                writes: 0,
            };
            let outcome = task.execute(&policy, &scopes.write, 1, rev, &switched, COMBINED_OPERATION, &expected, &access, &mut lost);
            assert_eq!(outcome, WriteOutcome::Unknown);
            assert_eq!(lost.writes, 1);
            assert_eq!(output_count(root), 1);
            assert_eq!(task.snapshot().status, Status::Running);
            assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
            assert_eq!(task.lease().check(&switched), Err(crate::handoff::Error::Blocked));
            assert!(!task.session_live());
            drop(lost);
            let restored = vault.restore(TASK).unwrap();
            assert_eq!(restored.snapshot().status, Status::Running);
            assert_eq!(restored.snapshot().revision, 16);
            assert_eq!(restored.snapshot().cover, 2);
            assert_eq!(restored.progress(), 3);
            assert_eq!(restored.draft(), "合成旅行草稿");
            assert!(restored.snapshot().confirmed && restored.snapshot().receipt.is_none());
            assert_eq!(restored.bound_preview_digest(), Some(expected.as_str()));
            assert!(matches!(restored.lease().write(), crate::handoff::Write::Submitted { operation, digest, .. } if operation == COMBINED_OPERATION && digest == &expected));
            assert!(!restored.session_live());
            emit(&[
                ("state", "submitted"),
                ("writes", "1"),
                ("outputs", "1"),
                ("cover", "2"),
                ("digest", &expected),
                ("preview_digest_match", "1"),
                ("agent", "date-first"),
                ("scheduler", "priority"),
                ("resume", "explicit"),
                ("scheduler_switch", "ok"),
                ("reconfirm", "ok"),
            ]);
        }
        "reconcile" => {
            let vault = open_vault(root, COMBINED_KEY, OWNER, MAC);
            let mut task = vault.restore(TASK).unwrap();
            let scopes = album_scopes(OWNER, MAC, TASK);
            let mut policy = policy_all(&scopes);
            let [pause, ack, resume] = controls(&mut policy, &scopes.write);
            assert_eq!(task.snapshot().status, Status::Running);
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.resource(), "private-album");
            assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "priority");
            let expected = match task.lease().write() {
                crate::handoff::Write::Submitted { operation, digest, .. } => {
                    assert_eq!(operation, COMBINED_OPERATION);
                    digest.clone()
                }
                _ => panic!("expected submitted write"),
            };
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(output_count(root), 1);
            assert!(!task.session_live());
            let old = task.lease().token();
            let revision = task.snapshot().revision;
            let view = format!("view-combined-reconcile-{}", std::process::id());
            let current = rebind(&vault, &policy, &mut task, &view, &scopes.session);
            assert_ne!(current, old);
            assert_eq!(task.snapshot().status, Status::Running);
            assert_eq!(task.snapshot().revision, revision + 1);
            assert!(task.session_live());
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "priority");
            assert_eq!(task.lease().check_dispatch(&current, COMBINED_OPERATION), Err(crate::handoff::Error::Stale));
            assert_eq!(task.lease().check_dispatch(&old, COMBINED_OPERATION), Err(crate::handoff::Error::Stale));
            assert_eq!(task.lease().clone().submit(&current, COMBINED_OPERATION.into(), expected.clone()), Err(crate::handoff::Error::Pending));
            assert_eq!(task.lease().clone().verified(&old, COMBINED_OPERATION, expected.clone()), Err(crate::handoff::Error::Stale));
            let mut runtime = AlbumRuntime::new().unwrap();
            let ticket = runtime.activate("画册", &policy, &scopes.read).unwrap();
            let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
            let mut recovery = AlbumRuntime::new().unwrap();
            let recovery_ticket = recovery.activate_recovery("画册", &policy, &scopes.reconcile).unwrap();
            let recovery_access = RuntimeAccess { runtime: &recovery, ticket: &recovery_ticket };
            let rev = task.snapshot().revision;
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &current, COMBINED_OPERATION, &expected, &access, &mut NoWriteHost), WriteOutcome::Denied);
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &old, COMBINED_OPERATION, &expected, &access, &mut NoWriteHost), WriteOutcome::Denied);
            assert_eq!(task.snapshot().status, Status::Running);
            assert_eq!(task.snapshot().revision, rev);
            assert_eq!(output_count(root), 1);
            let mut host = CountingHost {
                inner: NativeAlbumHost::recover(&vault, &policy, scopes.write.clone(), &task, COMBINED_OPERATION.into(), &recovery_access).unwrap(),
                readbacks: 0,
                writes: 0,
            };
            let outcome = task.reconcile(&policy, &scopes.write, 1, rev, &current, &recovery_access, &mut host);
            let host_digest = host.inner.digest().to_owned();
            assert_eq!(outcome, WriteOutcome::Written);
            assert_eq!(host.writes, 0);
            assert_eq!(host.readbacks, 1);
            assert_eq!(host_digest, expected);
            let done = task.snapshot().revision;
            assert_eq!(done, rev + 1);
            assert_eq!(task.snapshot().status, Status::Done);
            assert_eq!(task.snapshot().receipt.as_ref().map(|receipt| receipt.digest.as_str()), Some(expected.as_str()));
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.resource(), "private-album");
            assert!(matches!(task.lease().write(), crate::handoff::Write::Verified { operation, digest } if operation == COMBINED_OPERATION && digest == &expected));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "priority");
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(output_count(root), 1);
            assert_eq!(task.reconcile(&policy, &scopes.write, 1, done, &current, &recovery_access, &mut host), WriteOutcome::Denied);
            assert_eq!(host.writes, 0);
            assert_eq!(host.readbacks, 1);
            assert_eq!(task.execute(&policy, &scopes.write, 1, done, &current, COMBINED_OPERATION, &expected, &access, &mut NoWriteHost), WriteOutcome::Denied);
            assert_eq!(task.execute(&policy, &scopes.write, 1, done, &current, COMBINED_OPERATION, &expected, &recovery_access, &mut NoWriteHost), WriteOutcome::Denied);
            assert_eq!(task.lease().clone().submit(&current, COMBINED_OPERATION.into(), expected.clone()), Err(crate::handoff::Error::Complete));
            assert_eq!(task.lease().clone().verified(&current, COMBINED_OPERATION, expected.clone()), Err(crate::handoff::Error::Complete));
            assert!(matches!(task.lease().write(), crate::handoff::Write::Verified { .. }));
            for (scope, command) in [(&pause, RequestPause), (&ack, ConfirmPause), (&resume, Resume)] {
                assert_eq!(task.control(&policy, scope, 1, done, &current, command, &access, |_| panic!()), Err(TaskError::Denied));
            }
            assert_eq!(task.snapshot().status, Status::Done);
            assert_eq!(task.snapshot().revision, done);
            assert_eq!(output_count(root), 1);
            emit(&[
                ("result", "written"),
                ("writes", "0"),
                ("readbacks", "1"),
                ("state", "done"),
                ("digest_match", "1"),
                ("outputs", "1"),
                ("cover", "2"),
                ("duplicate_reconcile", "denied"),
                ("late_execute", "denied"),
                ("late_receipt", "complete"),
                ("control_after_done", "denied"),
            ]);
        }
        "done-reopen" => {
            let vault = open_vault(root, COMBINED_KEY, OWNER, MAC);
            let mut task = vault.restore(TASK).unwrap();
            let scopes = album_scopes(OWNER, MAC, TASK);
            let mut policy = policy_all(&scopes);
            let [pause, ack, resume] = controls(&mut policy, &scopes.write);
            assert_eq!(task.snapshot().status, Status::Done);
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.resource(), "private-album");
            assert!(task.snapshot().confirmed);
            let expected = task.snapshot().receipt.as_ref().unwrap().digest.clone();
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "priority");
            assert!(matches!(task.lease().write(), crate::handoff::Write::Verified { operation, digest } if operation == COMBINED_OPERATION && digest == &expected));
            assert_eq!(output_count(root), 1);
            assert!(!task.session_live());
            let old = task.lease().token();
            let revision = task.snapshot().revision;
            let view = format!("view-combined-done-{}", std::process::id());
            let current = rebind(&vault, &policy, &mut task, &view, &scopes.session);
            assert_ne!(current, old);
            assert_eq!(task.snapshot().status, Status::Done);
            assert_eq!(task.snapshot().revision, revision + 1);
            assert!(task.session_live());
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.resource(), "private-album");
            assert_eq!(task.snapshot().receipt.as_ref().map(|receipt| receipt.digest.as_str()), Some(expected.as_str()));
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(task.lease().agent(), "date-first");
            assert_eq!(task.lease().scheduler(), "priority");
            assert!(matches!(task.lease().write(), crate::handoff::Write::Verified { operation, digest } if operation == COMBINED_OPERATION && digest == &expected));
            assert_eq!(output_count(root), 1);
            let rev = task.snapshot().revision;
            assert_eq!(task.rebind_view(&policy, &scopes.session, 1, rev, format!("view-combined-done2-{}", std::process::id()), |_| panic!()), Err(TaskError::Denied));
            let mut runtime = AlbumRuntime::new().unwrap();
            let ticket = runtime.activate("画册", &policy, &scopes.read).unwrap();
            let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
            let mut recovery = AlbumRuntime::new().unwrap();
            let recovery_ticket = recovery.activate_recovery("画册", &policy, &scopes.reconcile).unwrap();
            let recovery_access = RuntimeAccess { runtime: &recovery, ticket: &recovery_ticket };
            let mut host = NoWriteHost;
            assert_eq!(task.reconcile(&policy, &scopes.write, 1, rev, &current, &recovery_access, &mut host), WriteOutcome::Denied);
            assert_eq!(task.reconcile(&policy, &scopes.write, 1, rev, &old, &recovery_access, &mut host), WriteOutcome::Denied);
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &current, COMBINED_OPERATION, &expected, &access, &mut host), WriteOutcome::Denied);
            assert_eq!(task.execute(&policy, &scopes.write, 1, rev, &current, COMBINED_OPERATION, &expected, &recovery_access, &mut host), WriteOutcome::Denied);
            assert_eq!(task.lease().clone().submit(&current, COMBINED_OPERATION.into(), expected.clone()), Err(crate::handoff::Error::Complete));
            assert_eq!(task.lease().clone().verified(&current, COMBINED_OPERATION, expected.clone()), Err(crate::handoff::Error::Complete));
            assert!(matches!(task.lease().write(), crate::handoff::Write::Verified { .. }));
            for (scope, command) in [(&pause, RequestPause), (&ack, ConfirmPause), (&resume, Resume)] {
                assert_eq!(task.control(&policy, scope, 1, rev, &current, command, &access, |_| panic!()), Err(TaskError::Denied));
            }
            assert_eq!(task.snapshot().status, Status::Done);
            assert_eq!(task.snapshot().revision, rev);
            assert_eq!(task.snapshot().receipt.as_ref().map(|receipt| receipt.digest.as_str()), Some(expected.as_str()));
            assert_eq!(task.snapshot().cover, 2);
            assert_eq!(task.progress(), 3);
            assert_eq!(task.draft(), "合成旅行草稿");
            assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
            assert_eq!(output_count(root), 1);
            emit(&[
                ("state", "done"),
                ("rebind", "1"),
                ("duplicate_reconcile", "denied"),
                ("late_execute", "denied"),
                ("late_receipt", "rejected"),
                ("control_after_done", "denied"),
                ("outputs", "1"),
                ("digest_match", "1"),
                ("cover", "2"),
            ]);
        }
        other => panic!("unknown album-combined action {other}"),
    }
}

#[test]
fn album_pause_cover_two_switches_interview_checklist_and_lost_receipt_restart() {
    let room = Room::new("album-combined");
    let root = room.path();
    DirBuilder::new().mode(0o700).create(root.join("vault")).unwrap();
    let scopes = album_scopes(OWNER, MAC, TASK);
    let (mut task, photos, preview1, mut policy, confirm, read, write, runtime, ticket, token) =
        album_session(OWNER, MAC, TASK, 3, 1, "画册");
    let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
    assert!(policy.grant(scopes.cover.clone()));
    assert!(policy.grant(scopes.session.clone()));
    let [pause, ack, resume] = controls(&mut policy, &write);
    let mut scheduler = crate::scheduler::built_in("round-robin", 1).unwrap();
    let text1 = std::str::from_utf8(&preview1).unwrap();
    assert!(text1.contains("封面 · 第 1 张"));
    assert!(!text1.contains("封面 · 第 2 张"));
    assert_eq!(task.snapshot().status, Status::Review);
    assert_eq!(task.snapshot().revision, 2);
    assert_eq!(task.snapshot().cover, 1);
    assert_eq!(task.snapshot().count, 3);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.resource(), "private-album");
    assert!(!task.snapshot().confirmed);
    assert!(task.snapshot().receipt.is_none());
    assert_eq!(task.lease().agent(), "original-first");
    assert_eq!(task.lease().scheduler(), "round-robin");
    let digest1 = task.bound_preview_digest().unwrap().to_owned();
    assert_eq!(digest1, digest(&preview1));
    // Second cover drops the bound preview; confirmation is refused until a fresh preview exists.
    let rev = task.snapshot().revision;
    task.select_cover(&policy, &scopes.cover, 1, rev, &token, 2, &access, |_| Ok(())).unwrap();
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.snapshot().revision, rev + 1);
    assert!(task.preview_binding().is_none());
    assert!(task.bound_preview_digest().is_none());
    assert_eq!(task.snapshot().count, 3);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.resource(), "private-album");
    assert!(!task.snapshot().confirmed);
    assert!(task.snapshot().receipt.is_none());
    assert_eq!(task.snapshot().status, Status::Review);
    assert_eq!(task.lease().agent(), "original-first");
    assert_eq!(task.lease().scheduler(), "round-robin");
    assert_eq!(task.confirm(&policy, &confirm, 1, rev + 1, &token, &access, |_| Ok(())), Err(TaskError::Denied));
    assert_eq!(task.snapshot().status, Status::Review);
    assert_eq!(task.snapshot().revision, rev + 1);
    let rev = task.snapshot().revision;
    let refs = photos_refs(&photos);
    let binding = album_exporter("画册").unwrap();
    let preview2 = task.preview(&policy, &confirm, &read, 1, rev, &token, &refs, &binding, &access, |_| Ok(())).unwrap();
    let text2 = std::str::from_utf8(&preview2).unwrap();
    assert!(text2.contains("封面 · 第 2 张"));
    assert!(!text2.contains("封面 · 第 1 张"));
    assert_ne!(digest(&preview2), digest1);
    let expected = digest(&preview2);
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert_eq!(task.snapshot().revision, rev + 1);
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.snapshot().status, Status::Review);
    assert!(!task.snapshot().confirmed);
    // First switch: built-in agent in review; the old token is stale and a fresh confirmation is required.
    let rev = task.snapshot().revision;
    let agent_token = task.switch_agent(&policy, &confirm, 1, rev, "date-first".into(), 1, |_| Ok(())).unwrap();
    assert_ne!(agent_token, token);
    assert_eq!(task.lease().agent(), "date-first");
    assert_eq!(task.agent_version(), Some(1));
    assert_eq!(task.lease().scheduler(), "round-robin");
    assert_eq!(task.scheduler_version(), Some(1));
    assert_eq!(task.snapshot().revision, rev + 1);
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.resource(), "private-album");
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert!(!task.snapshot().confirmed);
    assert_eq!(task.snapshot().status, Status::Review);
    let rev = task.snapshot().revision;
    assert_eq!(task.confirm(&policy, &confirm, 1, rev, &token, &access, |_| Ok(())), Err(TaskError::Stale));
    task.confirm(&policy, &confirm, 1, rev, &agent_token, &access, |_| Ok(())).unwrap();
    assert_eq!(task.snapshot().status, Status::Running);
    assert!(task.snapshot().confirmed);
    assert!(task.snapshot().receipt.is_none());
    assert_eq!(task.snapshot().revision, rev + 1);
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert_eq!(scheduler.choose(&[Candidate { task: &task, priority: 1 }]), Some(0));
    let mut host = MemoryHost::new(TASK, preview2.clone());
    let rev = task.snapshot().revision;
    let current = task.control(&policy, &pause, 1, rev, &agent_token, RequestPause, &access, |_| Ok(())).unwrap();
    assert_eq!(current, agent_token);
    assert_eq!(task.snapshot().status, Status::PausePending);
    assert_eq!(task.snapshot().revision, rev + 1);
    assert!(task.snapshot().confirmed);
    assert!(task.snapshot().receipt.is_none());
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.resource(), "private-album");
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert_eq!(task.lease().agent(), "date-first");
    assert_eq!(task.lease().scheduler(), "round-robin");
    assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
    assert_eq!(scheduler.choose(&[Candidate { task: &task, priority: 1 }]), None);
    let rev = task.snapshot().revision;
    assert_eq!(task.switch_agent(&policy, &confirm, 1, rev, "original-first".into(), 1, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.switch_scheduler(&policy, &write, 1, rev, "priority".into(), 1, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.reopen_review(&policy, &confirm, 1, rev, &current, &access, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.execute(&policy, &write, 1, rev, &current, COMBINED_OPERATION, &expected, &access, &mut host), WriteOutcome::Denied);
    assert_eq!(host.writes, 0);
    assert_eq!(output_count(root), 0);
    assert_eq!(task.control(&policy, &ack, 1, rev, &token, ConfirmPause, &access, |_| panic!()), Err(TaskError::Stale));
    assert_eq!(task.control(&policy, &pause, 1, rev, &current, ConfirmPause, &access, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.snapshot().status, Status::PausePending);
    assert_eq!(task.snapshot().revision, rev);
    {
        let vault = open_vault(root, COMBINED_KEY, OWNER, MAC);
        vault.checkpoint(&task).unwrap();
    }
    let (_pid, code, log) = run_child("album-combined", root, &[("D_SCENARIO_ACTION", "pending-reopen")]);
    assert_eq!(code, 0, "{log}");
    let pending = worker_fields(&log);
    for (key, value) in [
        ("state", "paused"),
        ("rebind", "1"),
        ("cover", "2"),
        ("progress", "3"),
        ("draft_kept", "1"),
        ("preview_kept", "1"),
        ("confirmed", "1"),
        ("agent", "date-first"),
        ("scheduler", "round-robin"),
        ("agent_switch", "denied"),
        ("scheduler_switch", "denied"),
        ("reopen_review", "denied"),
        ("resume_before_ack", "denied"),
        ("old_token", "stale"),
        ("blind_execute", "denied"),
        ("ack", "ok"),
        ("outputs", "0"),
    ] {
        assert_eq!(pending.get(key).map(String::as_str), Some(value), "pending-reopen {key}");
    }
    assert_eq!(output_count(root), 0);
    // Restart into the paused phase; a fresh view is required before any action.
    let mut task = {
        let vault = open_vault(root, COMBINED_KEY, OWNER, MAC);
        let mut task = vault.restore(TASK).unwrap();
        assert_eq!(task.snapshot().status, Status::Paused);
        assert_eq!(task.snapshot().revision, 9);
        assert_eq!(task.snapshot().cover, 2);
        assert_eq!(task.progress(), 3);
        assert_eq!(task.draft(), "合成旅行草稿");
        assert_eq!(task.resource(), "private-album");
        assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
        assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
        assert_eq!(task.lease().agent(), "date-first");
        assert_eq!(task.lease().scheduler(), "round-robin");
        assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
        assert!(!task.session_live());
        let view = format!("view-combined-parent-paused-{}", std::process::id());
        let current = rebind(&vault, &policy, &mut task, &view, &scopes.session);
        assert!(task.session_live());
        assert_eq!(task.snapshot().status, Status::Paused);
        assert_eq!(task.snapshot().revision, 10);
        assert_eq!(task.snapshot().cover, 2);
        assert_eq!(task.progress(), 3);
        assert_eq!(task.draft(), "合成旅行草稿");
        assert_eq!(task.resource(), "private-album");
        assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
        assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
        assert_eq!(task.lease().agent(), "date-first");
        assert_eq!(task.lease().scheduler(), "round-robin");
        assert!(matches!(task.lease().write(), crate::handoff::Write::Ready));
        assert_eq!(task.lease().token(), current);
        task
    };
    let paused_current = task.lease().token();
    assert_eq!(output_count(root), 0);
    // While paused: no switch, no review reopening, no export and no resume through the wrong scope.
    let rev = task.snapshot().revision;
    assert_eq!(task.switch_agent(&policy, &confirm, 1, rev, "original-first".into(), 1, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.switch_scheduler(&policy, &write, 1, rev, "priority".into(), 1, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.reopen_review(&policy, &confirm, 1, rev, &paused_current, &access, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.control(&policy, &pause, 1, rev, &paused_current, RequestPause, &access, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.control(&policy, &ack, 1, rev, &paused_current, ConfirmPause, &access, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.control(&policy, &pause, 1, rev, &paused_current, Resume, &access, |_| panic!()), Err(TaskError::Denied));
    assert_eq!(task.control(&policy, &resume, 1, rev, &agent_token, Resume, &access, |_| panic!()), Err(TaskError::Stale));
    assert_eq!(task.execute(&policy, &write, 1, rev, &paused_current, COMBINED_OPERATION, &expected, &access, &mut host), WriteOutcome::Denied);
    assert_eq!(host.writes, 0);
    assert_eq!(task.snapshot().status, Status::Paused);
    assert_eq!(task.snapshot().revision, rev);
    assert_eq!(output_count(root), 0);
    // Synthetic speech continues and interrupts independently; the paused album stays paused.
    let mut playback = Playback::default();
    let old_round = playback.begin_round().unwrap();
    crate::voice_service::tests::continue_synthetic_voice();
    playback.interrupt().unwrap();
    assert!(!playback.say(old_round, "旧音"));
    let new_round = playback.begin_round().unwrap();
    assert!(playback.say(new_round, "暂停期间新答"));
    assert_eq!(task.snapshot().status, Status::Paused);
    assert_eq!(task.snapshot().revision, rev);
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert_eq!(output_count(root), 0);
    // Independent checklist keeps stepping while the album is paused.
    let mut list = Checklist::new(OWNER, MAC, "independent", "旅行清单", checklist_items(5)).unwrap();
    assert_eq!(list.step().unwrap().number, 1);
    assert_eq!(list.step().unwrap().number, 2);
    assert_eq!(list.step().unwrap().number, 3);
    assert_eq!(list.progress(), 3);
    assert_eq!(task.snapshot().status, Status::Paused);
    assert_eq!(task.snapshot().revision, rev);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert_eq!(output_count(root), 0);
    // Ordered interview transcript accepts new segments and duplicate retries while paused.
    let (iw, ir) = crate::interview::fixtures::scopes();
    assert!(policy.grant(iw.clone()));
    assert!(policy.grant(ir.clone()));
    let transcript_path = root.join("interview.json");
    let interview = crate::interview::Interview::open(&policy, iw.clone(), Box::new(crate::interview::fixtures::FileStore { path: transcript_path.clone() })).unwrap();
    assert_eq!(interview.append(&policy, "i1", "host", 1, "访谈第一段").unwrap(), crate::interview::Append::Committed(1));
    assert_eq!(interview.append(&policy, "i2", "host", 2, "访谈第二段").unwrap(), crate::interview::Append::Committed(2));
    assert_eq!(interview.append(&policy, "i3", "guest", 1, "访客第一段").unwrap(), crate::interview::Append::Committed(3));
    assert_eq!(interview.append(&policy, "i4", "guest", 2, "访客第二段").unwrap(), crate::interview::Append::Committed(4));
    assert_eq!(interview.append(&policy, "i5", "host", 3, "暂停期间回答").unwrap(), crate::interview::Append::Committed(5));
    assert_eq!(interview.append(&policy, "i5", "host", 3, "暂停期间回答").unwrap(), crate::interview::Append::Duplicate(5));
    assert_eq!(interview.append(&policy, "i5", "host", 3, "被改写"), Err(crate::interview::Error::Conflict));
    let transcript = interview.transcript(&policy, &ir).unwrap();
    assert_eq!(transcript.events().len(), 5);
    assert_eq!(transcript.revision(), 5);
    assert_eq!(transcript.phase(), crate::interview::Phase::Accepting);
    assert_eq!(transcript.events().last().unwrap().text, "暂停期间回答");
    drop(interview);
    assert_eq!(task.snapshot().status, Status::Paused);
    assert_eq!(task.snapshot().revision, rev);
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert_eq!(output_count(root), 0);
    let probes = [
        Scope { action: "export.write".into(), ..iw.clone() },
        Scope { action: "task.resume".into(), ..iw.clone() },
        Scope { page: "interview".into(), action: "transcript.write".into(), ..write.clone() },
        Scope { action: "export.write".into(), ..read.clone() },
        Scope { action: "task.pause".into(), ..read.clone() },
        Scope { action: "task.resume".into(), ..read.clone() },
        Scope { action: "export.reconcile".into(), ..read.clone() },
        Scope { user: "other".into(), ..write.clone() },
        Scope { task: "other".into(), ..write.clone() },
        Scope { resource: "other".into(), ..write.clone() },
    ];
    for probe in &probes {
        assert!(policy.authorize(probe).is_none(), "unexpected grant for {probe:?}");
    }
    // Second switch, explicit resume and fresh confirmation happen in a restarted child process.
    let (_pid, code, log) = run_child("album-combined", root, &[("D_SCENARIO_ACTION", "paused-reopen")]);
    assert_eq!(code, 0, "{log}");
    let resumed = worker_fields(&log);
    for (key, value) in [
        ("state", "submitted"),
        ("writes", "1"),
        ("outputs", "1"),
        ("cover", "2"),
        ("digest", expected.as_str()),
        ("preview_digest_match", "1"),
        ("agent", "date-first"),
        ("scheduler", "priority"),
        ("resume", "explicit"),
        ("scheduler_switch", "ok"),
        ("reconfirm", "ok"),
    ] {
        assert_eq!(resumed.get(key).map(String::as_str), Some(value), "paused-reopen {key}");
    }
    let output = output_file(root);
    let identity = (output.metadata().unwrap().ino(), output.metadata().unwrap().len(), fs::read(&output).unwrap());
    assert_eq!(output_count(root), 1);
    assert!(identity.2.len() > preview2.len());
    let task = {
        let vault = open_vault(root, COMBINED_KEY, OWNER, MAC);
        vault.restore(TASK).unwrap()
    };
    assert_eq!(task.snapshot().status, Status::Running);
    assert_eq!(task.snapshot().revision, 16);
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.resource(), "private-album");
    assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert_eq!(task.lease().agent(), "date-first");
    assert_eq!(task.lease().scheduler(), "priority");
    assert!(matches!(task.lease().write(), crate::handoff::Write::Submitted { operation, digest, .. } if operation == COMBINED_OPERATION && digest == &expected));
    assert!(!task.session_live());
    // Third restart: reconcile the pending write read-only, never resend it.
    let (_pid, code, log) = run_child("album-combined", root, &[("D_SCENARIO_ACTION", "reconcile")]);
    assert_eq!(code, 0, "{log}");
    let reconciled = worker_fields(&log);
    for (key, value) in [
        ("result", "written"),
        ("writes", "0"),
        ("readbacks", "1"),
        ("state", "done"),
        ("digest_match", "1"),
        ("outputs", "1"),
        ("cover", "2"),
        ("duplicate_reconcile", "denied"),
        ("late_execute", "denied"),
        ("late_receipt", "complete"),
        ("control_after_done", "denied"),
    ] {
        assert_eq!(reconciled.get(key).map(String::as_str), Some(value), "reconcile {key}");
    }
    assert_eq!(output_count(root), 1);
    let out = output_file(root);
    assert_eq!((out.metadata().unwrap().ino(), out.metadata().unwrap().len(), fs::read(&out).unwrap()), identity);
    let task = {
        let vault = open_vault(root, COMBINED_KEY, OWNER, MAC);
        vault.restore(TASK).unwrap()
    };
    assert_eq!(task.snapshot().status, Status::Done);
    assert_eq!(task.snapshot().revision, 18);
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.resource(), "private-album");
    assert!(task.snapshot().confirmed);
    assert_eq!(task.snapshot().receipt.as_ref().map(|receipt| receipt.digest.as_str()), Some(expected.as_str()));
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert_eq!(task.lease().agent(), "date-first");
    assert_eq!(task.lease().scheduler(), "priority");
    assert!(matches!(task.lease().write(), crate::handoff::Write::Verified { operation, digest } if operation == COMBINED_OPERATION && digest == &expected));
    assert!(!task.session_live());
    // Final restart: the completed task is readable but rejects duplicates, late writes and controls.
    let (_pid, code, log) = run_child("album-combined", root, &[("D_SCENARIO_ACTION", "done-reopen")]);
    assert_eq!(code, 0, "{log}");
    let done = worker_fields(&log);
    for (key, value) in [
        ("state", "done"),
        ("rebind", "1"),
        ("duplicate_reconcile", "denied"),
        ("late_execute", "denied"),
        ("late_receipt", "rejected"),
        ("control_after_done", "denied"),
        ("outputs", "1"),
        ("digest_match", "1"),
        ("cover", "2"),
    ] {
        assert_eq!(done.get(key).map(String::as_str), Some(value), "done-reopen {key}");
    }
    assert_eq!(output_count(root), 1);
    let out = output_file(root);
    assert_eq!((out.metadata().unwrap().ino(), out.metadata().unwrap().len(), fs::read(&out).unwrap()), identity);
    let task = {
        let vault = open_vault(root, COMBINED_KEY, OWNER, MAC);
        vault.restore(TASK).unwrap()
    };
    assert_eq!(task.snapshot().status, Status::Done);
    assert_eq!(task.snapshot().revision, 19);
    assert_eq!(task.snapshot().cover, 2);
    assert_eq!(task.progress(), 3);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert_eq!(task.resource(), "private-album");
    assert!(task.snapshot().confirmed);
    assert_eq!(task.snapshot().receipt.as_ref().map(|receipt| receipt.digest.as_str()), Some(expected.as_str()));
    assert_eq!(task.bound_preview_digest(), Some(expected.as_str()));
    assert!(matches!(task.lease().write(), crate::handoff::Write::Verified { operation, digest } if operation == COMBINED_OPERATION && digest == &expected));
    let reopened = crate::interview::Interview::open(&policy, iw.clone(), Box::new(crate::interview::fixtures::FileStore { path: transcript_path.clone() })).unwrap();
    let transcript = reopened.transcript(&policy, &ir).unwrap();
    assert_eq!(transcript.events().len(), 5);
    assert_eq!(transcript.revision(), 5);
    assert_eq!(transcript.events().last().unwrap().text, "暂停期间回答");
    drop(reopened);
    println!("ALBUM_COMBINED pending_reopen=1 paused_reopen=1 cover=2 progress=3 draft=kept interview=5 checklist=3 lost_receipt=1 reconcile_writes=0 done_reopen=1 outputs=1 digest={expected}");
}
