//! Same task, package, layout and API. Only the staged build emits per-source digests.
use super::*;
use crate::{
    services::{AlbumBinding, RuntimeAccess, CANDIDATE},
    task::{AlbumTask, TaskError},
    WriteOutcome,
};

fn access(host: &AlbumSupervisor) -> RuntimeAccess<'_> {
    assert!(!host.blocked());
    RuntimeAccess { runtime: &host.runtime, ticket: host.ticket.as_ref().unwrap() }
}

fn unchanged(task: &AlbumTask, original: &AlbumTask) {
    let a = task.snapshot();
    let b = original.snapshot();
    assert_eq!(a.task_id, b.task_id);
    assert_eq!((a.cover, task.progress()), (2, 2));
    assert_eq!(task.draft(), original.draft());
    assert!(!task.draft().is_empty());
    assert_eq!(task.plan(), original.plan());
    assert_eq!(task.resource(), original.resource());
    assert_eq!(task.lease(), original.lease());
    assert_eq!(a.status, Status::Review);
    assert!(!a.confirmed && a.receipt.is_none());
}

#[test]
fn p09_same_album_upgrade_and_explicit_recovery() {
    let room = Sandbox::new();
    let folder = room.0.join("business");
    let mut store = FileStore(room.0.clone());
    let mut policy = Policy::default();
    let read = album::permission("album.read");
    let confirm = album::permission("export.confirm");
    let write = album::permission("export.write");
    let view = album::permission("session.rebind");
    for grant in [&read, &view, &confirm, &write] {
        assert!(policy.grant(grant.clone()));
    }
    let mut host =
        AlbumSupervisor::new(&policy, read.clone(), album::PACKAGE, room.worker(), &mut store).ok().unwrap();
    preview(host.child.as_mut().unwrap(), b'a', "figure");
    album::review(&folder, false);
    let vault = album::storage(&folder);
    let save = |t: &AlbumTask| vault.checkpoint(t).map_err(|_| ());
    let mut task = vault.restore(album::TASK).unwrap();
    let token =
        task.rebind_view(&policy, &view, 1, task.snapshot().revision, "upgrade-review".into(), save).unwrap();
    let old_html = album::render_review(&vault, &mut task, &policy, &access(&host));
    let original = task.clone();
    let baseline = vault.restore(album::TASK).unwrap();
    assert_eq!(original.preview_binding(), baseline.preview_binding());
    unchanged(&baseline, &original);
    let live = host.ticket.as_ref().unwrap();
    assert!(host.runtime.listen(live, &policy, 9));
    let v1 = host.runtime.effective(live, &policy).unwrap().clone();
    let v2 = AlbumBinding { package_version: CANDIDATE.into(), ..v1.clone() };
    let network = v2.extra_scope(&read).unwrap();
    assert!(network.action.starts_with("network."));
    let requested = [read.action.clone(), network.action.clone()];
    let saved = protected_files(&folder);
    let before = host.state().clone();
    assert_eq!(host.upgrade_condition(&policy, &v2), UpgradeCondition::Denied);
    let mut bogus = v2.clone();
    bogus.interface_version += 1;
    assert_eq!(host.upgrade_condition(&policy, &bogus), UpgradeCondition::Denied);
    let mut events = 0;
    let mut launches = 0;
    assert_eq!(v1.package_version, "1.0.0");
    assert!(policy.authorize(&network).is_none());
    assert!(!crate::services::upgrade_permissions_allowed(&requested[..1], &requested, &[]));
    assert_eq!(
        host.start_binding(&policy, v2.clone(), &mut store, |_| panic!("unapproved initializer")),
        Recovery::Blocked
    );
    assert_eq!(
        host.render(&policy, &[SAMPLE], 1).unwrap(),
        crate::render::render_album(&[SAMPLE], 1, &v1).unwrap()
    );
    assert!(host.runtime.dispatch(host.ticket.as_ref().unwrap(), &policy, 9, || events += 1));
    assert_eq!(protected_files(&folder), saved);
    eprintln!(
        "P09 denied running={} candidate={} starts={launches} old_events={events} write_calls=0",
        v1.package_version, v2.package_version
    );

    assert!(policy.grant(network.clone()));
    assert!(crate::services::upgrade_permissions_allowed(&requested[..1], &requested, &requested[1..]));
    assert_eq!(host.upgrade_condition(&policy, &v2), UpgradeCondition::StopRequired);
    eprintln!("P09 grant=task_bound live=stop_required");
    assert_eq!(
        host.start_binding(&policy, v2.clone(), &mut store, |_| panic!("live replacement")),
        Recovery::Blocked
    );
    assert_eq!(host.state(), &before);
    // Keep the actual handle to exercise stale callbacks after stop. No duplicate ticket.
    let old = host.ticket.take().unwrap();
    let child = host.begin_disable(album::PACKAGE, &mut store).unwrap();
    assert!(!host.runtime.dispatch(&old, &policy, 9, || events += 1));
    assert_eq!(host.start_binding(&policy, v2.clone(), &mut store, |_| panic!("unreaped")), Recovery::Blocked);
    stop(child);
    host.acknowledge_stopped(&mut store).unwrap();
    host.enable(album::PACKAGE, &mut store).unwrap();
    policy.revoke(&network);
    let wrong_task = Scope { task: "unrelated".into(), ..network.clone() };
    policy.grant(wrong_task.clone());
    assert_eq!(
        host.start_binding(&policy, v2.clone(), &mut store, |_| panic!("consent expired")),
        Recovery::Blocked
    );
    policy.revoke(&wrong_task);
    assert!(host.blocked() && store.load().unwrap().unwrap().blocked());
    assert!(host.ticket.is_none());
    host.acknowledge_stopped(&mut store).unwrap();
    eprintln!("P09 expired_consent=blocked unrelated_grant=denied grant_recheck=required");
    assert!(policy.grant(network.clone()));
    let failed_check = |binding: &AlbumBinding| {
        assert_eq!(binding, &v2);
        assert_eq!(crate::render::render_album(&[SAMPLE], 2, binding), Err(RenderError::InvalidCover));
        InitOutcome::Failed
    };
    assert_eq!(host.upgrade_condition(&policy, &v2), UpgradeCondition::Ready);
    assert_eq!(
        host.start_binding(&policy, bogus, &mut store, |_| panic!("unsupported interface")),
        Recovery::Blocked
    );
    let mut ready = |binding: &AlbumBinding| {
        assert_eq!(binding, &v2);
        let html = crate::render::render_album(&[SAMPLE], 1, binding).unwrap();
        assert!(std::str::from_utf8(&html).unwrap().contains("photo-1 content="));
        launches += 1;
        InitOutcome::Ready(None)
    };
    assert_eq!(
        host.start_binding(&policy, v2.clone(), &mut store, &mut ready),
        Recovery::Recovered(album::PACKAGE.into())
    );
    let effective = host.runtime.effective(host.ticket.as_ref().unwrap(), &policy).unwrap();
    assert_eq!(effective, &v2);

    assert_eq!(protected_files(&folder), saved);
    let fresh = host.ticket.as_ref().unwrap();
    assert!(!host.runtime.dispatch(fresh, &policy, 9, || events += 1));
    assert!(host.runtime.listen(fresh, &policy, 9));
    assert!(!host.runtime.listen(fresh, &policy, 9));
    assert!(!host.runtime.dispatch(&old, &policy, 9, || events += 1));
    assert!(host.runtime.dispatch(fresh, &policy, 9, || events += 1));
    assert_eq!(events, 2);
    assert_eq!(
        task.confirm(&policy, &confirm, 1, task.snapshot().revision, &token, &access(&host), |_| panic!(
            "old preview accepted"
        )),
        Err(TaskError::Denied)
    );
    let html = album::render_review(&vault, &mut task, &policy, &access(&host));
    assert_ne!(old_html, html);
    unchanged(&vault.restore(album::TASK).unwrap(), &original);
    let expired = host.ticket.take().unwrap();
    policy.revoke(&network);
    policy.grant(network.clone());
    assert!(!host.runtime.current(&expired, &policy));
    assert!(!host.runtime.dispatch(&expired, &policy, 9, || events += 1));
    host.disable(album::PACKAGE, &mut store).unwrap();
    host.enable(album::PACKAGE, &mut store).unwrap();
    assert_eq!(
        host.start_binding(&policy, v2.clone(), &mut store, ready),
        Recovery::Recovered(album::PACKAGE.into())
    );
    assert_eq!(
        task.confirm(&policy, &confirm, 1, task.snapshot().revision, &token, &access(&host), |_| panic!(
            "old generation"
        )),
        Err(TaskError::Denied)
    );
    assert_eq!(launches, 2);
    let checked = album::render_review(&vault, &mut task, &policy, &access(&host));
    assert_eq!(checked, html);
    unchanged(&vault.restore(album::TASK).unwrap(), &original);
    let digest = task.bound_preview_digest().unwrap().to_owned();
    task.confirm(&policy, &confirm, 1, task.snapshot().revision, &token, &access(&host), save).unwrap();
    assert_eq!(protected_files(&folder).iter().filter(|(name, _)| name.starts_with("out_")).count(), 0);
    let mut writer = album::writer(&vault, &policy, &task, checked);

    let revision = task.snapshot().revision;
    for ticket in [&old, &expired] {
        let stale = RuntimeAccess { runtime: &host.runtime, ticket };
        assert_eq!(
            task.execute(&policy, &write, 1, revision, &token, album::OPERATION, &digest, &stale, &mut writer),
            WriteOutcome::Denied
        );
    }
    assert_eq!(writer.calls, 0);
    assert_eq!(protected_files(&folder).iter().filter(|(name, _)| name.starts_with("out_")).count(), 0);
    assert_eq!(
        task.execute(&policy, &write, 1, revision, &token, album::OPERATION, &digest, &access(&host), &mut writer),
        WriteOutcome::Unknown
    );
    assert_eq!(writer.calls, 1);
    let pending = protected_files(&folder);
    assert_eq!(pending.iter().filter(|(name, _)| name.starts_with("out_")).count(), 1);
    assert!(!task.session_live());
    assert!(matches!(vault.restore(album::TASK).unwrap().lease().write(), Write::Submitted { .. }));
    eprintln!("P09 candidate_starts={launches} successful_callbacks={events} stale_write=denied writes={} receipt=unknown",writer.calls);
    drop(writer);

    host.disable(album::PACKAGE, &mut store).unwrap();
    host.enable(album::PACKAGE, &mut store).unwrap();
    let mut failures = 0;
    assert_eq!(
        host.start_binding(&policy, v2.clone(), &mut store, |binding| {
            failures += 1;
            failed_check(binding)
        }),
        Recovery::Blocked
    );
    assert_eq!(store.load().unwrap().unwrap().faults().get(album::PACKAGE), Some(&Fault::RestartFailed));
    drop(host);
    let mut host = AlbumSupervisor::restore(read.clone(), &mut store).unwrap();
    assert!(host.blocked() && host.quarantined(album::PACKAGE));
    assert_eq!(host.upgrade_condition(&policy, &v2), UpgradeCondition::Blocked);
    host.acknowledge_stopped(&mut store).unwrap();
    assert_eq!(
        host.start(&policy, album::PACKAGE, &mut store, |_| panic!("implicit rollback")),
        Recovery::Blocked
    );
    host.enable(album::PACKAGE, &mut store).unwrap();
    policy.revoke(&network);
    assert_eq!(host.upgrade_condition(&policy, &v2), UpgradeCondition::Denied);
    let mut starts = 0;
    assert_eq!(
        host.start(&policy, album::PACKAGE, &mut store, |_| {
            starts += 1;
            let mut child = room.worker();
            preview(&mut child, b'a', "figure");
            InitOutcome::Ready(Some(child))
        }),
        Recovery::Recovered(album::PACKAGE.into())
    );
    let current = host.ticket.as_ref().unwrap();
    assert_eq!(host.runtime.effective(current, &policy), Some(&v1));
    assert_eq!(
        host.render(&policy, &[SAMPLE], 1).unwrap(),
        crate::render::render_album(&[SAMPLE], 1, &v1).unwrap()
    );
    assert!(host.runtime.listen(current, &policy, 9));
    assert!(host.runtime.dispatch(current, &policy, 9, || events += 1));
    for stale in [&old, &expired] {
        assert!(!host.runtime.dispatch(stale, &policy, 9, || events += 1));
        assert!(!host.runtime.current(stale, &policy));
    }
    assert_eq!((events, starts, launches, failures), (3, 1, 2, 1));
    assert!(policy.authorize(&network).is_none());
    for grant in [&read, &view, &confirm, &write] {
        assert!(policy.authorize(grant).is_some());
    }
    assert_eq!(protected_files(&folder), pending);
    assert!(matches!(vault.restore(album::TASK).unwrap().lease().write(), Write::Submitted { .. }));
    let mut reopened = vault.restore(album::TASK).unwrap();
    assert_eq!(reopened.snapshot().cover, 2);
    assert_eq!(reopened.draft(), original.draft());
    assert_eq!(reopened.plan(), original.plan());
    assert_eq!(reopened.resource(), original.resource());
    assert_eq!(reopened.progress(), original.progress());
    let op = reopened.lease().write().clone();
    let new_token = reopened
        .rebind_view(&policy, &view, 1, reopened.snapshot().revision, "rollback-check".into(), save)
        .unwrap();
    assert_eq!(reopened.lease().write(), &op);
    assert!(reopened.lease().check(&token).is_err());
    struct ReadOnly;
    impl crate::task::AlbumTaskHost for ReadOnly {
        fn checkpoint(&mut self, _: &AlbumTask) -> Result<(), ()> {
            panic!("retry checkpoint")
        }
        fn recheck(&mut self) -> bool {
            true
        }
        fn write_and_readback(&mut self, _: &str, _: crate::WritePermit<'_>) -> Result<String, ()> {
            panic!("retry export")
        }
        fn readback(&mut self, _: &str, _: crate::task::ReadPermit<'_>) -> Result<Option<String>, ()> {
            panic!("unexpected read")
        }
    }
    let mut no_retry = ReadOnly;
    for ticket in [&old, &expired, current] {
        let ctx = RuntimeAccess { runtime: &host.runtime, ticket };
        assert_eq!(
            reopened.execute(
                &policy,
                &write,
                1,
                reopened.snapshot().revision,
                &new_token,
                album::OPERATION,
                &digest,
                &ctx,
                &mut no_retry
            ),
            WriteOutcome::Denied
        );
    }
    assert!(matches!(vault.restore(album::TASK).unwrap().lease().write(), Write::Submitted { .. }));
    stop(host.begin_disable(album::PACKAGE, &mut store).unwrap());
    drop(vault);
    assert_intact(&folder, true);
    let ciphertext = protected_files(&folder).into_iter().find(|(name, _)| name.starts_with("out_")).unwrap();
    for _ in 0..2 {
        let trace = run_to_exit(&mut room.worker(), b'q', 0);
        assert!(trace.contains(&format!("explicit_verification=Some({digest:?})")));
        assert!(trace.contains("delivery_reads=1 write_calls=0 cover=2"));
        assert_eq!(
            protected_files(&folder).into_iter().filter(|(name, _)| name.starts_with("out_")).collect::<Vec<_>>(),
            [ciphertext.clone()]
        );
    }
    eprintln!("P09 callbacks={events} task_preserved=1 network_grants_after_rollback=0 init_failed={failures} fallback_version={} explicit_starts={starts} pending_retry_writes=0",v1.package_version);
}
