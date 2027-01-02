//! Synthetic-only index writer and read-only task host, excluded from release.
use super::*;
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};
use pawko_album::{
    handoff::Lease,
    services::{AlbumRuntime, RuntimeAccess},
    task::AlbumTask,
    vault::{
        task_index::{Head, HeadReader, HeadStore, Reader},
        NativeVault,
    },
    Snapshot, Status,
};
const ID: &str = "01234567-89ab-cdef-0123-456789abcdef";
const METADATA_KEY: [u8; 32] = [91; 32];
static READS: AtomicUsize = AtomicUsize::new(0);
#[derive(Clone, Default)]
struct TestHead(Arc<Mutex<Option<Head>>>);
impl HeadReader for TestHead {
    fn load(&self, _: &Scope) -> Result<Option<Head>, ()> {
        Ok(self.0.lock().map_err(|_| ())?.clone())
    }
}
impl HeadStore for TestHead {
    fn advance(&self, _: &Scope, expected: Option<&Head>, next: &Head) -> Result<(), ()> {
        let mut value = self.0.lock().map_err(|_| ())?;
        if value.as_ref() != expected {
            return Err(());
        }
        *value = Some(next.clone());
        Ok(())
    }
}
struct CaseHost {
    scope: Scope,
    evidence: Evidence,
    head: Box<dyn HeadReader + Send>,
    index: PathBuf,
    case: u32,
}
impl Host for CaseHost {
    fn current_scope(&mut self) -> Result<Scope, Access> {
        if crate::host_session::active() {
            crate::host_session::gate_discover()?;
        }
        if self.case == 0 {
            Err(Access::Locked)
        } else {
            Ok(self.scope.clone())
        }
    }
    fn evidence(&mut self, scope: &Scope) -> Result<Evidence, Access> {
        if crate::host_session::active() {
            if scope != &self.scope {
                return Err(Access::Denied);
            }
            return crate::host_session::evidence(scope, self.evidence.checkpoint_version);
        }
        Ok(self.evidence.clone())
    }
    fn read(&mut self, permit: ReadPermit<'_>) -> Result<StoredTask, ()> {
        READS.fetch_add(1, Ordering::Relaxed);
        if crate::host_session::active() {
            crate::host_session::gate_discover().map_err(|_| ())?;
        }
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&self.index)
            .map_err(|_| ())?;
        let stored = Reader::open(file, METADATA_KEY)
            .map_err(|_| ())?
            .read(permit, &self.scope, self.head.as_ref())?;
        match self.case {
            5 => self.case = 0,
            6 => self.scope.user = "other-fixture".into(),
            7 => self.evidence.grant_generation += 1,
            _ => {}
        }
        Ok(stored)
    }
}
struct CaseSource {
    scope: Scope,
    evidence: Evidence,
    head: TestHead,
    index: PathBuf,
    case: u32,
}
impl Source for CaseSource {
    fn discover(&mut self) -> Result<Discovery, Access> {
        if crate::host_session::active() {
            crate::host_session::gate_discover()?;
        }
        match self.case {
            0 => Err(Access::Locked),
            _ => Ok(Discovery {
                generation: 1,
                tasks: vec![DiscoveredTask {
                    scope: self.scope.clone(),
                    authorized: self.case != 1,
                }],
            }),
        }
    }
    fn open(&mut self, scope: &Scope) -> Result<Box<dyn Host + Send>, Access> {
        if crate::host_session::active() {
            crate::host_session::gate_discover()?;
        }
        if scope != &self.scope {
            return Err(Access::Denied);
        }
        Ok(Box::new(CaseHost {
            scope: self.scope.clone(),
            evidence: self.evidence.clone(),
            head: Box::new(self.head.clone()),
            index: self.index.clone(),
            case: self.case,
        }))
    }
    fn generation(&mut self) -> Result<u64, Access> {
        if crate::host_session::active() {
            crate::host_session::gate_discover()?;
        }
        Ok(1)
    }
}
fn fixture(scope: &Scope, case: u32) -> Result<(TestHead, PathBuf, u64), ()> {
    let root =
        crate::private_view_dir("task-index", crate::NEXT.fetch_add(1, Ordering::Relaxed)).ok_or(())?;
    let body = root.join("body");
    let metadata = root.join("metadata");
    for path in [&body, &metadata] {
        DirBuilder::new().mode(0o700).create(path).map_err(|_| ())?;
    }
    let head = TestHead::default();
    let vault = NativeVault::open(
        File::open(&body).map_err(|_| ())?,
        [32; 32],
        scope.user.clone(),
        scope.device.clone(),
    )
    .map_err(|_| ())?
    .with_task_index(
        File::open(&metadata).map_err(|_| ())?,
        METADATA_KEY,
        scope.clone(),
        Box::new(head.clone()),
    )
    .map_err(|_| ())?;
    if case == 3 {
        vault.initialize_empty_index().map_err(|_| ())?;
    } else {
        let mut policy = Policy::default();
        let mut confirm = scope.clone();
        confirm.page = "album".into();
        confirm.action = "export.confirm".into();
        policy.grant(confirm.clone());
        let snapshot = Snapshot {
            task_id: ID.into(),
            owner_id: scope.user.clone(),
            executing_device: scope.device.clone(),
            term: 1,
            revision: 4,
            view_id: "fixture-view".into(),
            status: Status::Review,
            cover: 2,
            count: 2,
            confirmed: false,
            receipt: None,
        };
        let lease = Lease::new(ID.into(), "original-first".into(), "round-robin".into())
            .map_err(|_| ())?;
        let mut task = AlbumTask::new(
            &policy,
            &confirm,
            snapshot,
            lease,
            2,
            "test-private-index-draft".into(),
        )
        .map_err(|_| ())?;
        if case == 8 {
            let mut read = confirm.clone();
            read.action = "album.read".into();
            policy.grant(read.clone());
            let mut runtime = AlbumRuntime::new().ok_or(())?;
            let ticket = runtime.activate("画册", &policy, &read).ok_or(())?;
            task.confirm(
                &policy,
                &confirm,
                1,
                4,
                &task.lease().token(),
                &RuntimeAccess { runtime: &runtime, ticket: &ticket },
                |t| vault.checkpoint(t).map_err(|_| ()),
            )
            .map_err(|_| ())?;
        } else {
            vault.checkpoint(&task).map_err(|_| ())?;
        }
    }
    drop(vault);
    // Remove the synthetic body: the read host has only the metadata path and key.
    if case != 3 {
        fs::remove_file(body.join(format!("task_{ID}"))).map_err(|_| ())?;
    }
    let index = metadata.join(format!("view_{ID}"));
    if case == 2 {
        fs::remove_file(&index).map_err(|_| ())?;
    }
    if case == 9 {
        let mut f = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&index)
            .map_err(|_| ())?;
        f.write_all(b"damaged").map_err(|_| ())?;
        f.sync_all().map_err(|_| ())?;
    }
    let current = head.load(scope)?.ok_or(())?;
    let (version, digest) = match current {
        Head::Current { version, digest } => (version, digest),
        _ => return Err(()),
    };
    if case == 10 {
        *head.0.lock().map_err(|_| ())? = Some(Head::Current { version: version + 1, digest });
    }
    if case == 11 {
        *head.0.lock().map_err(|_| ())? = Some(Head::Pending { version });
    }
    Ok((head, index, if case == 10 { version + 1 } else { version }))
}
#[no_mangle]
pub extern "C" fn pawko_desktop_test_case(case: u32) -> bool {
    if case > 11 {
        return false;
    }
    let Ok(mut desktop) = desktop().lock() else {
        return false;
    };
    let scope = Scope {
        user: "fixture-user".into(),
        device: "fixture-device".into(),
        page: "task".into(),
        action: "task.read".into(),
        task: ID.into(),
        resource: "fixture-resource".into(),
    };
    let Ok((head, index, version)) = fixture(&scope, case) else {
        return false;
    };
    let evidence = fixture_evidence(&scope, version);
    desktop.bind_source(Box::new(CaseSource { scope, evidence, head, index, case }));
    READS.store(0, Ordering::Relaxed);
    true
}
#[no_mangle]
pub extern "C" fn pawko_desktop_test_reads() -> usize {
    READS.load(Ordering::Relaxed)
}

fn fixture_evidence(scope: &Scope, version: u64) -> Evidence {
    Evidence {
        scope: scope.clone(),
        session_id: "fixture-session".into(),
        grant_id: "fixture-grant".into(),
        grant_source: "fixture-only".into(),
        grant_generation: 1,
        expires_at: 20,
        now: 10,
        checkpoint_version: version,
        trusted_version: version,
    }
}

/// Drop the open album task, pending approvals and review tickets when the
/// mock unlock session is locked or revoked.
pub(crate) fn invalidate_session() {
    album_entries::session_invalidated();
}

#[path = "album_entries_fixture.rs"]
mod album_entries;
