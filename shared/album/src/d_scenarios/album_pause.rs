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
