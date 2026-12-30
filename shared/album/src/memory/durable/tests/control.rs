use super::*;

#[cfg(unix)]
mod process;

const INDEXED: Change<'static> = Change::Switch { package: "memory-indexed" };
const ORDERED: Change<'static> = Change::Switch { package: "memory-ordered" };

// Pause the readback after the CAS has durably published but before the
// caller knows the result. Neither barrier holds the policy or store lock.
struct PausedReceipt {
    store: CountingAnchor,
    gate: Option<Gate>,
    published: bool,
}

impl AnchorStore for PausedReceipt {
    fn load(&mut self) -> Result<Option<Anchor>, ()> {
        let receipt = self.store.load();
        if self.published {
            if let Some(gate) = self.gate.take() {
                gate.pause_once();
            }
        }
        receipt
    }

    fn advance(&mut self, expected: Option<&Anchor>, next: &Anchor) -> Commit {
        let result = self.store.advance(expected, next);
        self.published = matches!(result, Commit::Committed);
        result
    }
}

#[derive(Clone, Copy, Debug)]
enum Control {
    Revoke,
    EmergencyStop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Prepared,
    LostReceipt,
    LateReceipt,
}

#[test]
fn revocation_during_migration() {
    for phase in [Phase::Prepared, Phase::LostReceipt, Phase::LateReceipt] {
        interrupt(Control::Revoke, phase);
    }
}

#[test]
fn emergency_stop_during_migration() {
    for phase in [Phase::Prepared, Phase::LostReceipt, Phase::LateReceipt] {
        interrupt(Control::EmergencyStop, phase);
    }
}

// Another task can publish while the old executor is still paused.
fn independent_task(migrate: &Scope) {
    let other = temp_dir("independent-task");
    let mut other_store = SimAnchor {
        state: other.join("anchor/current"),
        floor: other.join("independent/floor"),
        failure: Failure::None,
    };
    let mut other_files = Files(other.join("objects"));
    let mut other_policy = Policy::default();
    let other_scope = Scope { task: "other".into(), ..migrate.clone() };
    other_policy.grant(other_scope.clone());
    let mut other_memory =
        DurableMemory::create(&other_policy, &other_scope, &mut other_files, &mut other_store).unwrap();
    other_memory.commit(&other_policy, &other_scope, "switch", INDEXED, &mut other_files, &mut other_store).unwrap();
    assert_eq!(other_memory.provider(), Some("memory-indexed"));
    std::fs::remove_dir_all(other).unwrap();
}

fn seed(
    policy: &mut Policy,
    migrate: &Scope,
    candidates: &mut impl Candidates,
    anchors: &mut impl AnchorStore,
) -> DurableMemory {
    let mut worker = DurableMemory::create(policy, migrate, candidates, anchors).unwrap();
    for id in ["preference", "private", "hidden", "deleted", "unapproved"] {
        let put = scope("memory.write", id);
        policy.grant(put.clone());
        worker.commit(policy, &put, id, Change::Put { id, value: "confirmed" }, candidates, anchors).unwrap();
    }
    for (grant, change) in [
        (scope("memory.delete", "deleted"), Change::Delete { id: "deleted" }),
        (scope("memory.revoke", "hidden"), Change::Revoke { id: "hidden" }),
    ] {
        policy.grant(grant.clone());
        worker.commit(policy, &grant, &grant.action, change, candidates, anchors).unwrap();
    }
    worker
}

fn barriers(
    mut anchors: CountingAnchor,
    objects: PathBuf,
    counts: Arc<Mutex<Counts>>,
    phase: Phase,
    gate: &Gate,
) -> (PausedCandidates<CountingCandidates>, PausedReceipt) {
    let published = phase != Phase::Prepared;
    if phase == Phase::LostReceipt {
        anchors.inner.failure = Failure::After;
    }
    let receipt = PausedReceipt {
        store: anchors,
        gate: (phase == Phase::LateReceipt).then(|| gate.clone()),
        published: false,
    };
    let prepare_gate = Gate::new();
    if published {
        prepare_gate.release();
    }
    let paused = PausedCandidates {
        inner: CountingCandidates { inner: Files(objects), counts },
        gate: if published { prepare_gate } else { gate.clone() },
        needle: b"memory-indexed",
    };
    (paused, receipt)
}

fn interrupt(control: Control, phase: Phase) {
    let published = phase != Phase::Prepared;
    let dir = temp_dir("control");
    let objects = dir.join("objects");
    let counts = Arc::new(Mutex::new(Counts::default()));
    let mut candidates = CountingCandidates { inner: Files(objects.clone()), counts: counts.clone() };
    let mut anchors = CountingAnchor {
        inner: SimAnchor {
            state: dir.join("anchor/current"),
            floor: dir.join("independent/floor"),
            failure: Failure::None,
        },
        counts: counts.clone(),
    };
    let migrate = scope("memory.migrate", "preferences");
    let read = scope("memory.read", "preference");
    let write = scope("memory.write", "preference");
    let private = scope("memory.read", "private");
    let deleted = scope("memory.read", "deleted");
    let hidden = scope("memory.read", "hidden");
    let mut policy = Policy::default();
    for grant in [&migrate, &read, &write, &private, &deleted, &hidden] {
        policy.grant(grant.clone());
    }
    let mut worker = seed(&mut policy, &migrate, &mut candidates, &mut anchors);
    let mut late = DurableMemory::open(&policy, &migrate, &mut candidates, &mut anchors).unwrap();
    let before = *counts.lock().unwrap();
    let original = anchors.load().unwrap().unwrap();
    let gate = Gate::new();
    let release = ReleaseOnDrop(gate.clone());
    let (mut paused, mut receipt) = barriers(anchors, objects.clone(), counts.clone(), phase, &gate);
    let policy = Mutex::new(policy);
    std::thread::scope(|threads| {
        let handle = threads.spawn(|| {
            let result = worker.commit(&policy, &migrate, "switch", INDEXED, &mut paused, &mut receipt);
            if phase == Phase::LostReceipt {
                assert_eq!(result, Err(Error::Unknown));
                gate.pause_once();
            }
            (result, receipt.store, worker)
        });
        gate.wait_entered();
        let mut live = policy.try_lock().expect("control waited on migration");
        match control {
            Control::Revoke => {
                live.revoke(&migrate);
                live.revoke(&private);
            }
            Control::EmergencyStop => live.revoke_all(),
        }
        assert!(live.authorize(&migrate).is_none());
        assert!(live.authorize(&private).is_none());
        assert_eq!(live.authorize(&read).is_some(), matches!(control, Control::Revoke));
        // An immediate re-grant must not rescue the already prepared worker.
        if !published {
            live.grant(migrate.clone());
        }
        drop(live);
        let observed = *counts.lock().unwrap();
        assert_eq!(observed.prepare - before.prepare, 1);
        assert_eq!(observed.advance - before.advance, usize::from(published));
        independent_task(&migrate);
        drop(release);
        let (result, mut anchors, mut worker) = handle.join().unwrap();
        assert_eq!(result, if published { Err(Error::Unknown) } else { Err(Error::Denied) });
        assert_eq!(worker.provider(), None);
        let state = anchors.load().unwrap().unwrap();
        assert_eq!(state.operations.contains("switch"), published);
        assert_eq!(state.revision, original.revision + u64::from(published));
        if !published {
            assert_eq!(state, original);
        }
        let snapshot = snapshot_dir(&objects);
        let saved_anchor = std::fs::read(&anchors.inner.state).unwrap();
        let saved_floor = std::fs::read(&anchors.inner.floor).unwrap();
        let mut restored = policy.lock().unwrap();
        if published {
            assert!(matches!(
                DurableMemory::open(&restored, &migrate, &mut candidates, &mut anchors),
                Err(Error::Denied)
            ));
        }
        assert_eq!(
            worker.commit(&*restored, &migrate, "switch", INDEXED, &mut candidates, &mut anchors),
            Err(Error::Unknown)
        );
        assert_eq!(worker.published(&restored, "switch", &mut anchors), Err(Error::Unknown));
        assert_eq!(worker.read(&restored, &read, "preference", &mut anchors), Err(Error::Unknown));
        assert_eq!(
            late.commit(&*restored, &migrate, "switch", INDEXED, &mut candidates, &mut anchors),
            if published { Err(Error::Stale) } else { Err(Error::Denied) }
        );
        for grant in [&migrate, &read, &write, &hidden, &deleted] {
            restored.grant(grant.clone());
        }
        assert_eq!(
            late.commit(&*restored, &migrate, "late", INDEXED, &mut candidates, &mut anchors),
            if published { Err(Error::Unknown) } else { Err(Error::Denied) }
        );
        let expected = if published { "memory-indexed" } else { "memory-ordered" };
        for _ in 0..2 {
            let mut reopened = DurableMemory::open(&restored, &migrate, &mut candidates, &mut anchors).unwrap();
            assert_eq!(reopened.published(&restored, "switch", &mut anchors), Ok(published));
            assert_eq!(reopened.provider(), Some(expected));
            assert_eq!(
                reopened.read(&restored, &read, "preference", &mut anchors).unwrap().as_deref(),
                Some("confirmed")
            );
            if published {
                assert_eq!(
                    reopened.commit(&*restored, &migrate, "switch", INDEXED, &mut candidates, &mut anchors),
                    Err(Error::Replay)
                );
            }
        }
        let after = *counts.lock().unwrap();
        assert_eq!((after.prepare, after.advance), (observed.prepare, observed.advance));
        assert_eq!(snapshot_dir(&objects), snapshot);
        assert_eq!(anchors.load().unwrap(), Some(state));
        assert_eq!(std::fs::read(&anchors.inner.state).unwrap(), saved_anchor);
        assert_eq!(std::fs::read(&anchors.inner.floor).unwrap(), saved_floor);
        // Explicit new operation after reconciliation. Never retry the old request.
        let mut fresh = DurableMemory::open(&restored, &migrate, &mut candidates, &mut anchors).unwrap();
        if !published {
            fresh.commit(&*restored, &migrate, "fresh", INDEXED, &mut candidates, &mut anchors).unwrap();
        }
        fresh.commit(&*restored, &migrate, "rollback", ORDERED, &mut candidates, &mut anchors).unwrap();
        let mut checked = DurableMemory::open(&restored, &migrate, &mut candidates, &mut anchors).unwrap();
        assert_eq!(checked.provider(), Some("memory-ordered"));
        assert_eq!(
            checked.commit(&*restored, &migrate, "rollback", ORDERED, &mut candidates, &mut anchors),
            Err(Error::Replay)
        );
        assert_eq!(
            worker.commit(&*restored, &migrate, "late-callback", INDEXED, &mut candidates, &mut anchors),
            Err(Error::Unknown)
        );
        assert_eq!(checked.read(&restored, &read, "preference", &mut anchors).unwrap().as_deref(), Some("confirmed"));
        for grant in [&private, &hidden, &deleted, &scope("memory.read", "unapproved")] {
            assert_eq!(checked.read(&restored, grant, &grant.resource, &mut anchors).unwrap(), None);
        }
        for id in ["hidden", "deleted"] {
            let put = scope("memory.write", id);
            restored.grant(put.clone());
            assert_eq!(
                checked.commit(
                    &*restored,
                    &put,
                    "revive",
                    Change::Put { id, value: "revived" },
                    &mut candidates,
                    &mut anchors
                ),
                Err(Error::Denied)
            );
        }
        let final_counts = *counts.lock().unwrap();
        let expected_publications = if published { 1 } else { 2 };
        assert_eq!(final_counts.prepare - after.prepare, expected_publications);
        assert_eq!(final_counts.advance - after.advance, expected_publications);
        let order = match phase {
            Phase::Prepared => "prepare>control>regrant>release",
            Phase::LostReceipt => "publish>unknown>control>reopen",
            Phase::LateReceipt => "publish>control>late_receipt",
        };
        println!("MEMORY_SWITCH control={control:?} order={order} result={result:?} prepare={} advances={} reconciliation_writes=0 other_task=ok explicit_after_recovery={expected_publications} rollback=ok",
            after.prepare - before.prepare, after.advance - before.advance);
    });
    std::fs::remove_dir_all(dir).unwrap();
}
