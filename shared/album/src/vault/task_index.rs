//! Experimental, one complete metadata slot per authorized task and resource.
//! Host code serializes checkpoints, session changes and delivery under its task lock.
use super::{invalid, task_name, AlbumTask, NativeVault, Zeroizing};
use crate::{
    policy::Scope,
    task_view::{ReadPermit, StoredSummary, StoredTask, Summary},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
};

const LIMIT: u64 = 8192;

/// The host protects this state independently of both encrypted directories.
/// Pending is a durable fence, including when publication returns an unknown outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    Pending { version: u64 },
    Current { version: u64, digest: [u8; 32] },
}

/// Only a trusted, independently provisioned store may prove first creation.
/// Missing protection, rollback or uncertainty must return Err, never Ok(None).
pub trait HeadReader {
    fn load(&self, scope: &Scope) -> Result<Option<Head>, ()>;
}
pub trait HeadStore: HeadReader {
    /// Authenticated, durable compare-and-swap under the same native task lock.
    fn advance(&self, scope: &Scope, expected: Option<&Head>, next: &Head) -> Result<(), ()>;
}

/// Trusted host boundary for an immutable record staged outside the album.
/// This operation only publishes a version and digest in an independent slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishError {
    /// Another protected head was observed before any write was attempted.
    Conflict,
    /// Cannot establish protected history, format or a valid next version.
    Unavailable,
    /// CAS or its acknowledgement is ambiguous. Reconcile before any retry.
    Unknown,
}

/// Keep the installation lock from the authenticated load through publication and delivery.
/// Use page `protected-record`, action `record.head`, task = stable domain, resource = installation slot.
/// The host stages the immutable candidate first, binds all scope fields and next version into the digest,
/// and must namespace the CAS slot separately from task, conversation and replay heads.
/// A raw CAS error cannot prove a conflict, even if a subsequent read shows the old head.
pub fn publish_record(
    store: &dyn HeadStore,
    scope: &Scope,
    expected: Option<&Head>,
    digest: [u8; 32],
) -> Result<Head, PublishError> {
    use PublishError::*;
    if scope.action != "record.head" || scope.page != "protected-record" ||
       [&scope.user, &scope.device, &scope.task, &scope.resource].iter()
           .any(|s| s.is_empty() || s.len() > 256 || s.contains('\0')) {
        return Err(Unavailable);
    }
    let current = store.load(scope).map_err(|_| Unavailable)?;
    if matches!(expected, Some(Head::Pending { .. })) {return Err(Unknown);}
    let version = match current.as_ref() {
        None if expected.is_none() => 1,
        None | Some(Head::Current { version: 0, .. }) => return Err(Unavailable),
        Some(Head::Pending { .. }) => return Err(Unknown),
        Some(actual @ Head::Current { version, .. }) => {
            if Some(actual) != expected {return Err(Conflict);}
            version.checked_add(1).ok_or(Unavailable)?
        }
    };
    let next = Head::Current { version, digest };
    store.advance(scope, expected, &next).map_err(|_| Unknown)?;
    if store.load(scope).map_err(|_| Unknown)?.as_ref() != Some(&next) { return Err(Unknown); }
    Ok(next)
}

#[cfg(test)]
mod record_tests;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Slot {
    owner: String,
    device: String,
    task: String,
    resource: String,
    version: u64,
    entry: Entry,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "state", deny_unknown_fields)]
enum Entry {
    Absent,
    Present { summary: Summary, body_digest: [u8; 32] },
}

fn valid_scope(scope: &Scope) -> bool {
    scope.page == "task" && scope.action == "task.read"
        && [&scope.user, &scope.device, &scope.task, &scope.resource].iter()
            .all(|s| !s.is_empty() && s.len() <= 256 && !s.contains('\0'))
        && task_name("view", &scope.task).is_ok()
}

impl Slot {
    fn bound(&self, scope: &Scope, version: u64) -> bool {
        self.owner == scope.user && self.device == scope.device && self.task == scope.task
            && self.resource == scope.resource && self.version == version && version > 0
    }
}

fn current(head: &dyn HeadReader, scope: &Scope) -> io::Result<Head> {
    match head.load(scope) {
        Ok(Some(h @ Head::Current { version: 1.., .. })) => Ok(h),
        _ => Err(invalid()),
    }
}

fn decode(key: &[u8], scope: &Scope, head: &Head, bytes: &[u8]) -> io::Result<Slot> {
    let Head::Current { version, digest } = head else { return Err(invalid()) };
    if bytes.len() > LIMIT as usize || Sha256::digest(bytes).as_slice() != digest {
        return Err(invalid());
    }
    let name = task_name("view", &scope.task)?;
    let aad = NativeVault::associated_data(&scope.user, &scope.device, &name);
    let plain = Zeroizing::new(NativeVault::decrypt(key, &aad, bytes)?);
    let slot: Slot = serde_json::from_slice(&plain).map_err(|_| invalid())?;
    if !slot.bound(scope, *version) { return Err(invalid()); }
    Ok(slot)
}

/// A read-only file capability and a metadata-only key. No task directory or body key.
pub struct Reader {
    file: File,
    key: Zeroizing<[u8; 32]>,
}

impl Reader {
    /// The trusted host opens the exact view file read-only, without following symlinks.
    pub fn open(file: File, key: [u8; 32]) -> io::Result<Self> {
        let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };
        if flags < 0 || flags & libc::O_ACCMODE != libc::O_RDONLY { return Err(invalid()); }
        Ok(Self { file, key: Zeroizing::new(key) })
    }

    /// Call synchronously inside task_view::Host::read. Consume the descriptor once.
    pub fn read(self, permit: ReadPermit<'_>, scope: &Scope, head: &dyn HeadReader) -> Result<StoredTask, ()> {
        if !valid_scope(scope) { return Err(()); }
        let anchor = current(head, scope).map_err(|_| ())?;
        let Head::Current { version, .. } = anchor else { return Err(()) };
        if !permit.matches(scope, version) { return Err(()); }
        let m = self.file.metadata().map_err(|_| ())?;
        if !m.is_file() || m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o077 != 0
            || m.nlink() != 1 || m.len() > LIMIT { return Err(()); }
        let mut bytes = Vec::new();
        self.file.take(LIMIT + 1).read_to_end(&mut bytes).map_err(|_| ())?;
        let slot = decode(self.key.as_ref(), scope, &anchor, &bytes).map_err(|_| ())?;
        if current(head, scope).map_err(|_| ())? != anchor { return Err(()); }
        let task = match slot.entry {
            Entry::Absent => None,
            Entry::Present { summary, .. } => Some(StoredSummary {
                owner: slot.owner, device: slot.device, resource: slot.resource, summary,
            }),
        };
        Ok(StoredTask { checkpoint_version: version, task })
    }
}

pub(super) struct Writer {
    metadata: NativeVault,
    scope: Scope,
    head: Box<dyn HeadStore>,
}

impl NativeVault {
    /// Trusted host only. Bind a dedicated metadata directory and independent key
    /// before any checkpoint for this exact task. All writers must use the binding.
    pub fn with_task_index(mut self, dir: File, key: [u8; 32], scope: Scope, head: Box<dyn HeadStore>) -> io::Result<Self> {
        if self.index.is_some() || !valid_scope(&scope) || self.owner != scope.user
            || self.device != scope.device || self.key.as_ref() == &key { return Err(invalid()); }
        let metadata = NativeVault::open(dir, key, self.owner.clone(), self.device.clone())?;
        let writer = Writer { metadata, scope, head };
        writer.validate_source(&self)?;
        self.index = Some(Box::new(writer));
        Ok(self)
    }

    /// Only a trusted pristine task slot may be initialized as authenticated absence.
    pub fn initialize_empty_index(&self) -> io::Result<()> {
        let writer = self.index.as_ref().ok_or_else(invalid)?;
        if !self.current() || writer.validate_source(self)?.is_some() { return Err(invalid()); }
        writer.publish(None, Entry::Absent, || Ok(()))
    }
}

impl Writer {
    fn validate_source(&self, vault: &NativeVault) -> io::Result<Option<Head>> {
        if !self.metadata.current() || !vault.current() { return Err(invalid()); }
        let scope = &self.scope;
        let name = task_name("view", &scope.task)?;
        let body_name = task_name("task", &scope.task)?;
        let absent = |result: io::Result<Vec<u8>>| matches!(result, Err(e) if e.kind() == io::ErrorKind::NotFound);
        let Some(head) = self.head.load(scope).map_err(|_| invalid())? else {
            if absent(self.metadata.read(&name)) && absent(vault.read(&body_name)) { return Ok(None); }
            return Err(invalid());
        };
        let slot = decode(self.metadata.key.as_ref(), scope, &head, &self.metadata.read(&name)?)?;
        match slot.entry {
            Entry::Absent if absent(vault.read(&body_name)) => {},
            Entry::Present { body_digest, .. } if Sha256::digest(vault.read(&body_name)?).as_slice() == body_digest => {},
            _ => return Err(invalid()),
        }
        Ok(Some(head))
    }
    fn publish(&self, old: Option<&Head>, entry: Entry, persist: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let version = match old {
            None => 1,
            Some(Head::Current { version, .. }) => version.checked_add(1).ok_or_else(invalid)?,
            _ => return Err(invalid()),
        };
        let s = &self.scope;
        let slot = Slot { owner: s.user.clone(), device: s.device.clone(), task: s.task.clone(), resource: s.resource.clone(), version, entry };
        let name = task_name("view", &s.task)?;
        let plain = Zeroizing::new(serde_json::to_vec(&slot).map_err(|_| invalid())?);
        let data = self.metadata.seal(&name, &plain)?;
        if data.len() > LIMIT as usize { return Err(invalid()); }
        let pending = Head::Pending { version };
        self.head.advance(s, old, &pending).map_err(|_| invalid())?;
        if self.head.load(s).map_err(|_| invalid())? != Some(pending.clone()) { return Err(invalid()); }
        persist()?;
        self.metadata.replace(&name, &data)?;
        let done = Head::Current { version, digest: Sha256::digest(&data).into() };
        self.head.advance(s, Some(&pending), &done).map_err(|_| invalid())?;
        if current(self.head.as_ref(), s)? != done { return Err(invalid()); }
        Ok(())
    }
    pub(super) fn commit(&self, vault: &NativeVault, task: &AlbumTask, data: &[u8], persist: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let s = task.snapshot();
        if s.task_id != self.scope.task || task.resource() != self.scope.resource || task.lease().task() != s.task_id
            || s.term == 0 || s.count == 0 || s.count > 60 || s.cover == 0 || s.cover > s.count || task.progress() > s.count
            || s.revision > 9_007_199_254_740_991 { return Err(invalid()); }
        let old = self.validate_source(vault)?;
        let summary = Summary {task_id:s.task_id.clone(),term:s.term,revision:s.revision,status:s.status.clone(),
            progress:task.progress(),cover:s.cover,count:s.count};
        self.publish(old.as_ref(), Entry::Present { summary, body_digest: Sha256::digest(data).into() }, persist)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        handoff::Lease,
        policy::Policy,
        session::Evidence,
        task_view::{Access, Host, ResultView, View},
        Snapshot, Status,
    };
    use std::{cell::{Cell, RefCell}, fs, os::unix::fs::PermissionsExt, path::PathBuf, rc::Rc};

    const ID: &str = "01234567-89ab-cdef-0123-456789abcdef";
    const META: [u8; 32] = [91; 32];

    #[derive(Clone, Default)]
    struct TestHead {
        value: Rc<RefCell<Option<Head>>>,
        fail_publish: Rc<Cell<bool>>,
        offline: Rc<Cell<bool>>,
    }
    impl HeadReader for TestHead {
        fn load(&self, _: &Scope) -> Result<Option<Head>, ()> {
            if self.offline.get() { Err(()) } else { Ok(self.value.borrow().clone()) }
        }
    }
    impl HeadStore for TestHead {
        fn advance(&self, _: &Scope, expected: Option<&Head>, next: &Head) -> Result<(), ()> {
            let mut value = self.value.borrow_mut();
            if value.as_ref() != expected || (self.fail_publish.get() && matches!(next, Head::Current { .. })) {
                return Err(());
            }
            *value = Some(next.clone());
            Ok(())
        }
    }

    struct Fixture {
        root: PathBuf,
        scope: Scope,
        head: TestHead,
        key: [u8; 32],
        opens: usize,
        gate: Option<Access>,
    }
    impl Drop for Fixture {
        fn drop(&mut self) { fs::remove_dir_all(&self.root).unwrap(); }
    }
    impl Fixture {
        fn new() -> (Policy, Self) {
            let mut bytes = [0u8; 16];
            getrandom::fill(&mut bytes).unwrap();
            let root = std::env::temp_dir().join(format!("pawko-task-index-{:x}", u128::from_be_bytes(bytes)));
            fs::create_dir(&root).unwrap();
            for dir in ["body", "metadata"] {
                let path = root.join(dir);
                fs::create_dir(&path).unwrap();
                fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
            }
            let scope = Scope { user: "user".into(), device: "device".into(), page: "task".into(),
                action: "task.read".into(), task: ID.into(), resource: "private-album".into() };
            let mut policy = Policy::default();
            policy.grant(scope.clone());
            (policy, Self { root, scope, head: TestHead::default(), key: META, opens: 0, gate: None })
        }
        fn index(&self) -> PathBuf { self.root.join("metadata").join(format!("view_{ID}")) }
        fn vault(&self) -> io::Result<NativeVault> {
            NativeVault::open(File::open(self.root.join("body"))?, [32; 32], "user".into(), "device".into())?
                .with_task_index(File::open(self.root.join("metadata"))?, META, self.scope.clone(), Box::new(self.head.clone()))
        }
        fn task(&self, policy: &mut Policy) -> AlbumTask {
            let mut confirm = self.scope.clone();
            confirm.page = "album".into();
            confirm.action = "export.confirm".into();
            policy.grant(confirm.clone());
            let snapshot = Snapshot { task_id: ID.into(), owner_id: "user".into(), executing_device: "device".into(),
                term: 1, revision: 1, view_id: "fixture".into(), status: Status::Review, cover: 2, count: 2,
                confirmed: false, receipt: None };
            let lease = Lease::new(ID.into(), "original-first".into(), "round-robin".into()).unwrap();
            AlbumTask::new(policy, &confirm, snapshot, lease, 2, "DO-NOT-PROJECT-THIS-DRAFT".into()).unwrap()
        }
        fn view(&mut self, policy: &Policy) -> ResultView {
            match View::bind(policy, self) { Ok(view) => view.read(policy, self), Err(e) => e.into() }
        }
    }
    impl Host for Fixture {
        fn current_scope(&mut self) -> Result<Scope, Access> {
            self.gate.map_or_else(|| Ok(self.scope.clone()), Err)
        }
        fn evidence(&mut self, scope: &Scope) -> Result<Evidence, Access> {
            let Head::Current { version, .. } = current(&self.head, scope).map_err(|_| Access::Unavailable)? else { return Err(Access::Unavailable) };
            Ok(Evidence { scope: scope.clone(), session_id: "test-only".into(), grant_id: "fixture".into(),
                grant_source: "mock".into(), grant_generation: 1, expires_at: 20, now: 10,
                checkpoint_version: version, trusted_version: version })
        }
        fn read(&mut self, permit: ReadPermit<'_>) -> Result<StoredTask, ()> {
            self.opens += 1;
            let file = File::open(self.index()).map_err(|_| ())?;
            Reader::open(file, self.key).map_err(|_| ())?.read(permit, &self.scope, &self.head)
        }
    }

    #[test]
    fn three_entries_share_only_metadata_across_reopen_and_update() {
        let (mut policy, mut host) = Fixture::new();
        let vault = host.vault().unwrap();
        assert_eq!(host.view(&policy), ResultView::Unavailable);
        vault.initialize_empty_index().unwrap();
        assert_eq!(host.view(&policy), ResultView::Empty);
        let old = View::bind(&policy, &mut host).unwrap();
        let mut task = host.task(&mut policy);
        vault.checkpoint(&task).unwrap();
        assert!(!matches!(old.read(&policy, &mut host), ResultView::Empty | ResultView::Present(_)));
        let index = fs::read(host.index()).unwrap();
        let writer = vault.index.as_ref().unwrap();
        let metadata = writer.metadata.unseal(&task_name("view", ID).unwrap(), &index).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&metadata).unwrap();
        assert_eq!(value["entry"]["summary"]["cover"], 2);
        assert!(!String::from_utf8(metadata).unwrap().contains("DO-NOT-PROJECT-THIS-DRAFT"));
        let expected = ResultView::Present(Summary {task_id: ID.into(), term: 1, revision: 1,
            status: Status::Review, progress: 2, cover: 2, count: 2});
        for _ in 0..3 { assert_eq!(host.view(&policy), expected); }
        let mut read = host.scope.clone();
        read.page = "album".into(); read.action = "album.read".into();
        policy.grant(read.clone());
        let mut runtime = crate::services::AlbumRuntime::new().unwrap();
        let ticket = runtime.activate("画册", &policy, &read).unwrap();
        let mut confirm = read.clone(); confirm.action = "export.confirm".into();
        let access = crate::services::RuntimeAccess { runtime: &runtime, ticket: &ticket };
        task.confirm(&policy, &confirm, 1, 1, &task.lease().token(), &access,
            |next| vault.checkpoint(next).map_err(|_| ())).unwrap();
        drop(vault);
        let reopened = host.vault().unwrap();
        drop(reopened);
        let body = host.root.join("body").join(format!("task_{ID}"));
        fs::rename(&body, host.root.join("body-unavailable")).unwrap();
        let result = host.view(&policy);
        assert!(matches!(result, ResultView::Present(Summary { status: Status::Running, revision: 2, cover: 2, progress: 2, .. })));
        let before = fs::read(host.index()).unwrap();
        let old = View::bind(&policy, &mut host).unwrap();let opens = host.opens;
        host.gate=Some(Access::Locked);
        assert_eq!(old.read(&policy,&mut host),ResultView::Locked);
        host.gate=None;
        host.scope.user="other".into();
        assert_eq!(old.read(&policy,&mut host),ResultView::Denied);
        host.scope.user="user".into();
        policy.revoke(&host.scope);
        assert_eq!(old.read(&policy, &mut host), ResultView::Denied);
        assert_eq!(host.opens, opens);
        assert_eq!(fs::read(host.index()).unwrap(), before);
        assert!(!body.exists());
    }

    #[test]
    fn task_resource_and_independent_identity_must_match() {
        let (mut policy, mut host) = Fixture::new();
        let vault = host.vault().unwrap();
        let task = host.task(&mut policy);
        vault.checkpoint(&task).unwrap();
        let saved = host.scope.clone();
        for field in ["user","resource","device","task"] {
            let mut other = saved.clone();
            match field {
                "user" => other.user = "wrong-user".into(),
                "device" => other.device = "wrong-device".into(),
                "task" => other.task = "01234567-89ab-cdef-0123-456789abcdee".into(),
                _ => other.resource = "other".into(),
            }
            policy.grant(other.clone());
            host.scope = other;
            assert_eq!(host.view(&policy), ResultView::Unavailable);
        }
        host.scope = saved;
        assert!(matches!(host.view(&policy), ResultView::Present(_)));
        let body = host.root.join("body").join(format!("task_{ID}"));
        let bytes = fs::read(&body).unwrap();
        fs::write(&body, b"damaged").unwrap();
        assert!(vault.checkpoint(&task).is_err());
        assert_eq!(fs::read(&body).unwrap(), b"damaged");
        fs::write(&body, bytes).unwrap();
    }

    #[test]
    fn stale_missing_tampered_and_interrupted_indices_never_prove_absence() {
        let (mut policy, mut host) = Fixture::new();
        let vault = host.vault().unwrap();
        vault.initialize_empty_index().unwrap();
        let empty = fs::read(host.index()).unwrap();
        let task = host.task(&mut policy);
        vault.checkpoint(&task).unwrap();
        let valid = fs::read(host.index()).unwrap();
        let original = host.head.value.borrow().clone();
        fs::write(host.index(), &empty).unwrap();
        assert_eq!(host.view(&policy), ResultView::Unavailable);
        let mut corrupt = valid.clone(); *corrupt.last_mut().unwrap() ^= 1;
        fs::write(host.index(), &corrupt).unwrap();
        assert_eq!(host.view(&policy), ResultView::Unavailable);
        fs::remove_file(host.index()).unwrap();
        assert_eq!(host.view(&policy), ResultView::Unavailable);
        assert!(vault.initialize_empty_index().is_err());
        fs::write(host.index(), &valid).unwrap();
        fs::set_permissions(host.index(), fs::Permissions::from_mode(0o600)).unwrap();
        host.key = [10; 32];assert_eq!(host.view(&policy), ResultView::Unavailable);host.key = META;
        host.head.offline.set(true);assert_eq!(host.view(&policy), ResultView::Unavailable);host.head.offline.set(false);
        assert!(Reader::open(File::options().read(true).write(true).open(host.index()).unwrap(), META).is_err());
        assert_eq!(*host.head.value.borrow(), original);
        host.head.fail_publish.set(true);
        assert!(vault.checkpoint(&task).is_err());
        assert!(matches!(*host.head.value.borrow(), Some(Head::Pending { .. })));
        assert_eq!(host.view(&policy), ResultView::Unavailable);
        drop(vault);
        assert!(host.vault().is_err());
        fs::write(host.index(), valid).unwrap();
        assert_eq!(host.view(&policy), ResultView::Unavailable);
    }
}
