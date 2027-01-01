//! Isolated in-process album builds. Only the liveness sentinel is a child.
use super::*;
use crate::services_fixture::{p10_spawn_live, FileStore};
use pawko_album::{
    handoff::Write,
    services::{built_in_album_declarations, upgrade_permissions_allowed, Registry},
    supervisor::{
        staged_album, AlbumSupervisor, Fault, InitOutcome, IsolationStore, Recovery, UpgradeCondition,
    },
};

const PACKAGE: &str = "画册";

pub(super) fn phase() -> String {
    std::env::var("PAWKO_M02_PHASE").unwrap_or_default()
}

fn store() -> FileStore {
    FileStore { dir: directory(ID) }
}

pub(super) enum Provider {
    Direct(AlbumRuntime, AlbumTicket),
    Supervised(AlbumSupervisor, Registry),
}

impl Provider {
    pub(super) fn open(id: &str, policy: &Policy) -> Result<Self, ()> {
        let read = scope(id, "album.read");
        if id == ID && phase() == "upgrade" {
            let host = AlbumSupervisor::new(policy, read, PACKAGE, p10_spawn_live()?, &mut store()).map_err(
                |mut child| {
                    let _ = child.kill();
                    let _ = child.wait();
                },
            )?;
            let mut registry = Registry::default();
            registry.register(declaration()?).map_err(|_| ())?;
            return Ok(Self::Supervised(host, registry));
        }
        if id == ID && phase() == "rollback" {
            let host = AlbumSupervisor::restore(read, &mut store())?;
            if !host.blocked() || host.state().faults().get(PACKAGE) != Some(&Fault::RestartFailed) {
                return Err(());
            }
            return Ok(Self::Supervised(host, Registry::default()));
        }
        let mut runtime = AlbumRuntime::new().ok_or(())?;
        let ticket = runtime.activate(PACKAGE, policy, &read).ok_or(())?;
        Ok(Self::Direct(runtime, ticket))
    }

    pub(super) fn delivery_runtime(&mut self) -> Result<&mut AlbumRuntime, ()> {
        match self {
            Self::Direct(runtime, _) => Ok(runtime),
            Self::Supervised(..) => Err(()),
        }
    }

    pub(super) fn access(&self) -> Result<RuntimeAccess<'_>, ()> {
        match self {
            Self::Direct(runtime, ticket) => Ok(RuntimeAccess { runtime, ticket }),
            Self::Supervised(host, _) => host.fixture_access(),
        }
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        if let Self::Supervised(host, _) = self {
            if let Some(mut child) = host
                .begin_disable(PACKAGE, &mut store())
                .ok()
                .or_else(|| host.take_blocked_child())
            {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

fn declaration() -> Result<pawko_album::services::Service, ()> {
    built_in_album_declarations()
        .into_iter()
        .map(|d| d.service)
        .find(|service| service.package == PACKAGE)
        .ok_or(())
}

#[track_caller]
fn check(value: bool) -> Result<(), ()> {
    if !value {
        eprintln!("P09 check failed at {}", std::panic::Location::caller());
        return Err(());
    }
    Ok(())
}

fn listener(host: &mut AlbumSupervisor, policy: &Policy) -> Result<(), ()> {
    let (runtime, slot) = host.fixture_runtime();
    let ticket = slot.as_ref().ok_or(())?;
    let mut count = 0;
    check(!runtime.dispatch(ticket, policy, 9, || count += 1))?;
    check(runtime.listen(ticket, policy, 9) && !runtime.listen(ticket, policy, 9))?;
    check(runtime.dispatch(ticket, policy, 9, || count += 1) && count == 1)
}

impl Album {
    pub(super) fn check_preserved(&self) -> Result<(), ()> {
        let state = self.task.snapshot();
        check(
            state.status == Status::Review
                && !state.confirmed
                && state.receipt.is_none()
                && state.cover == 2
                && self.task.progress() == 2
                && self.task.draft() == "test-private-index-draft"
                && self.task.plan().is_some_and(|plan| plan.order() == [0, 1])
                && matches!(self.task.lease().write(), Write::Ready)
                && self.writes == 0,
        )
    }

    pub(super) fn upgrade(&mut self, op: &str) -> Result<Value, ()> {
        self.check_preserved()?;
        let Provider::Supervised(host, registry) = &mut self.provider else {
            return Err(());
        };
        let mut disk = store();
        let next = staged_album();
        let extra = host.staged_scope();
        let policy = &mut self.policy;
        let state = self.task.snapshot();
        match op {
            "upgrade-preview" => {
                check(host.upgrade_condition(policy, &next) == UpgradeCondition::Denied)?;
                let original = album_exporter(PACKAGE).ok_or(())?;
                return Ok(
                    json!({"action":extra.action, "version":next.package_version, "original":original.package_version}),
                );
            }
            "upgrade-deny" => {
                check(!upgrade_permissions_allowed(&[], &[extra.action.clone()], &[]))?;
                check(host.start_staged(policy, &mut disk, |_| unreachable!()) == Recovery::Blocked)?;
                let access = host.fixture_access()?;
                check(access.runtime.effective(access.ticket, policy) == album_exporter(PACKAGE).as_ref())?;
                listener(host, policy)?;
                let pictures = PHOTOS.map(|s| STANDARD.decode(s).unwrap());
                check(host.render(policy, &[&pictures[0], &pictures[1]], 2).is_ok())?;
                check(policy.authorize(&extra).is_none())?;
            }
            "upgrade-reinstall" => {
                let service = declaration()?;
                let bindings = HashMap::from([(service.capability.clone(), PACKAGE.into())]);
                check(
                    registry
                        .resolve(&service.capability, &bindings)
                        .map_err(|_| ())?
                        .len()
                        == 1,
                )?;
                let old = retire(host, policy, &mut disk)?;
                check(registry.unregister(PACKAGE, &service.capability))?;
                check(registry.resolve(&service.capability, &bindings).is_err())?;
                check(host.quarantined(PACKAGE) && policy.authorize(&extra).is_none())?;
                registry.register(service.clone()).map_err(|_| ())?;
                check(registry.register(service.clone()).is_err())?;
                let providers = registry.resolve(&service.capability, &bindings).map_err(|_| ())?;
                check(providers.len() == 1)?;
                let package = providers[0].package.as_str();
                host.enable(package, &mut disk)?;
                let child = p10_spawn_live()?;
                check(
                    host.start(policy, package, &mut disk, |_| InitOutcome::Ready(Some(child)))
                        == Recovery::Recovered(PACKAGE.into()),
                )?;
                listener(host, policy)?;
                delayed(host, &old, policy)?;
                check(policy.authorize(&extra).is_none())?;
            }
            "upgrade-stop" => {
                let required = [extra.action.clone()];
                check(upgrade_permissions_allowed(&[], &required, &required) && policy.grant(extra.clone()))?;
                check(host.upgrade_condition(policy, &next) == UpgradeCondition::StopRequired)?;
                check(host.start_staged(policy, &mut disk, |_| unreachable!()) == Recovery::Blocked)?;
                let old = retire(host, policy, &mut disk)?;
                host.enable(PACKAGE, &mut disk)?;
                check(host.upgrade_condition(policy, &next) == UpgradeCondition::Ready)?;
                let pictures = PHOTOS.map(|s| STANDARD.decode(s).unwrap());
                let mut attempts = 0;
                let result = host.start_staged(policy, &mut disk, |binding| {
                    attempts += 1;
                    assert!(disk_blocked());
                    let staged =
                        pawko_album::render::render_album(&[&pictures[0], &pictures[1]], 2, binding).unwrap();
                    assert!(String::from_utf8_lossy(&staged).contains("photo-1 content="));
                    // Simulated initializer fault after the real staged renderer self-check.
                    InitOutcome::Failed
                });
                check(result == Recovery::Blocked && attempts == 1)?;
                check(disk.load()?.ok_or(())?.faults().get(PACKAGE) == Some(&Fault::RestartFailed))?;
                check(host.start(policy, PACKAGE, &mut disk, |_| unreachable!()) == Recovery::Blocked)?;
                delayed(host, &old, policy)?;
                policy.revoke(&extra);
                check(policy.authorize(&extra).is_none())?;
            }
            "upgrade-rollback" => {
                check(host.blocked() && host.quarantined(PACKAGE))?;
                check(host.start(policy, PACKAGE, &mut disk, |_| unreachable!()) == Recovery::Blocked)?;
                host.acknowledge_stopped(&mut disk)?;
                check(host.start(policy, PACKAGE, &mut disk, |_| unreachable!()) == Recovery::Blocked)?;
                host.enable(PACKAGE, &mut disk)?;
                check(policy.authorize(&extra).is_none() && policy.authorize(&scope(ID, "export.write")).is_none())?;
                registry.register(declaration()?).map_err(|_| ())?;
                check(
                    host.start(policy, PACKAGE, &mut disk, |_| InitOutcome::Ready(None))
                        == Recovery::Recovered(PACKAGE.into()),
                )?;
                listener(host, policy)?;
                let access = host.fixture_access()?;
                check(access.runtime.effective(access.ticket, policy) == album_exporter(PACKAGE).as_ref())?;
                // Rebinding the view alone cannot authorize an old preview.
                check(
                    self.task
                        .confirm(
                            policy,
                            &scope(ID, "export.confirm"),
                            state.term,
                            state.revision,
                            &self.task.lease().token(),
                            &access,
                            |_| panic!("stale preview"),
                        )
                        .is_err(),
                )?;
                check(policy.grant(scope(ID, "export.write")))?;
                self.preview()?;
            }
            _ => return Err(()),
        }
        self.check_preserved()?;
        Ok(json!({"ok":true}))
    }

    pub(super) fn reconcile_pending(&mut self) -> Result<(), ()> {
        let s = self.task.snapshot().clone();
        check(
            s.confirmed
                && s.cover == 2
                && s.receipt.is_none()
                && self.task.progress() == 2
                && self.task.draft() == "test-private-index-draft",
        )?;
        let pending = self.task.lease().write().clone();
        let Write::Submitted {
            operation, digest, ..
        } = &pending
        else {
            return Err(());
        };
        check(operation == OP)?;
        let phase = phase();
        let offline = phase == "scheduler-offline";
        let switched = offline || phase == "scheduler-query";
        if switched {
            album_control::scheduler_state(&self.task, "priority", Status::Running)?;
            check(self.policy.authorize(&scope(ID, "album.read")).is_none()
                && self.policy.authorize(&scope(OTHER, "export.write")).is_none())?;
        }
        let token = self.task.lease().token();
        let write = scope(ID, "export.write");
        let access = self.provider.access()?;
        let recovery = scope(ID, "export.reconcile");
        let mut runtime = AlbumRuntime::new().ok_or(())?;
        check(
            runtime
                .activate_recovery(PACKAGE, &self.policy, &recovery)
                .is_none(),
        )?;
        self.policy.grant(recovery.clone());
        let ticket = runtime
            .activate_recovery(PACKAGE, &self.policy, &recovery)
            .ok_or(())?;
        let query = RuntimeAccess {
            runtime: &runtime,
            ticket: &ticket,
        };
        let snapshot = self.task.clone();
        let inner = NativeAlbumHost::recover(
            &self.vault,
            &self.policy,
            write.clone(),
            &snapshot,
            OP.into(),
            &query,
        )
        .map_err(|_| ())?;
        let mut probe = Probe { inner, calls: 0, reads: 0 };
        if switched {
            check(self.policy.authorize(&write).is_some()
                && self.policy.authorize(&scope(ID, "network.connect")).is_none()
                && self.task.lease().check_dispatch(&token, operation).is_err()
                && version(ID)? == if offline { 8 } else { 9 })?;
        }
        check(
            self.task.execute(
                &self.policy,
                &write,
                1,
                s.revision,
                &token,
                OP,
                digest,
                &access,
                &mut probe,
            ) == WriteOutcome::Denied,
        )?;
        check(probe.calls == 0 && probe.reads == 0)?;
        let outcome = self.task.reconcile(&self.policy, &write, s.term, s.revision, &token, &query, &mut probe);
        check(probe.calls == 0 && probe.reads == 1)?;
        if offline {
            check(outcome == WriteOutcome::Unknown && self.task.snapshot() == &s
                && self.task.lease().write() == &pending && version(ID)? == 8)?;
            self.policy.revoke(&recovery);
            self.policy.revoke(&write);
            eprintln!("NATIVE_P04_OFFLINE head=8 checks=1 matches=0 writes=0 receipt=none");
            return Ok(());
        }
        check(outcome == WriteOutcome::Written)?;
        let verified = self.task.snapshot().clone();
        check(
            self.task.reconcile(
                &self.policy,
                &write,
                1,
                verified.revision,
                &token,
                &query,
                &mut probe,
            ) == WriteOutcome::Denied,
        )?;
        check(
            probe.calls == 0
                && verified.status == Status::Done
                && verified.receipt.as_ref().ok_or(())?.digest == *digest,
        )?;
        if switched {
            album_control::scheduler_state(&self.task, "priority", Status::Done)?;
            check(probe.reads == 1 && self.writes == 0 && version(ID)? == 10
                && self.task.lease().clone().verified(&token, OP, digest.clone())
                    == Err(pawko_album::handoff::Error::Complete))?;
            self.policy.revoke(&write);
            eprintln!("NATIVE_P04_MATCH head=10 checks=1 matches=1 duplicate=denied writes=0");
        }
        self.policy.revoke(&recovery);
        Ok(())
    }
}

fn retire(host: &mut AlbumSupervisor, policy: &Policy, disk: &mut FileStore) -> Result<AlbumTicket, ()> {
    let old = host.fixture_runtime().1.take().ok_or(())?;
    check(host.fixture_runtime().0.current(&old, policy))?;
    let mut child = host.begin_disable(PACKAGE, disk)?;
    child.kill().map_err(|_| ())?;
    child.wait().map_err(|_| ())?;
    delayed(host, &old, policy)?;
    check(host.blocked() && disk.load()?.ok_or(())?.blocked())?;
    host.acknowledge_stopped(disk)?;
    Ok(old)
}

fn delayed(host: &mut AlbumSupervisor, old: &AlbumTicket, policy: &Policy) -> Result<(), ()> {
    let (runtime, _) = host.fixture_runtime();
    check(!runtime.current(old, policy) && !runtime.dispatch(old, policy, 9, || unreachable!()))
}

fn disk_blocked() -> bool {
    store().load().ok().flatten().is_some_and(|state| state.blocked())
}
