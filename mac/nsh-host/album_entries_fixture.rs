//! Test build only. Main-thread writer, trusted read-only discovery index and
//! one independently bound metadata slot per discovered task.
//! The keys, approvals and single-writer anchor below are synthetic.
use super::*;
#[path = "upgrade_fixture.rs"]
mod upgrade;
#[path = "album_control_fixture.rs"]
mod album_control;
use upgrade::Provider;
#[path = "mock_auth.rs"]
mod mock_auth;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use mock_auth::{Grant, MockAuth, Response};
use pawko_album::{
    agent::{built_in, Photo, Sort},
    policy::Permit,
    services::{album_exporter, AlbumTicket},
    session::{Authority, Session},
    task::{AlbumTaskHost, ReadPermit as ResultPermit, TaskError},
    vault::NativeAlbumHost,
    WriteOutcome, WritePermit,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ffi::{c_char, CStr},
    fs::{self, DirBuilder, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::PathBuf,
    sync::{Arc, Mutex},
};

const OTHER: &str = "01234567-89ab-cdef-0123-456789abcdee";
const EXTRA: &str = "01234567-89ab-cdef-0123-456789abcdec";
const OP: &str = "fixture-menu-export";
const DISCOVERY_DIR: &str = "pawko-album-discovery";
const MANIFEST: &str = "manifest";
const PHOTOS: [&str; 2] = [
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC",
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC",
];

fn scope(id: &str, action: &str) -> Scope {
    Scope {
        user: "fixture-user".into(),
        device: "fixture-device".into(),
        task: id.into(),
        page: if action == "task.read" {
            "task"
        } else {
            "album"
        }
        .into(),
        action: action.into(),
        resource: if action == "album.read" {
            "fixture-source"
        } else {
            "private-album"
        }
        .into(),
    }
}
fn valid_task_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == b'-'
            } else {
                c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
            }
        })
}
fn derive_key(id: &str, label: &[u8]) -> [u8; 32] {
    // Synthetic test-only derivation; production keys come from platform custody.
    let mut key = [0u8; 32];
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in label.iter().chain(b"\0").chain(id.as_bytes()) {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for (i, chunk) in key.chunks_mut(8).enumerate() {
        let mut x = hash ^ 0x9e37_79b9_7f4a_7c15u64.wrapping_mul(i as u64 + 1);
        x ^= x >> 30;
        x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
        chunk.copy_from_slice(&x.to_be_bytes());
    }
    key[0] |= 0x80;
    key
}
fn body_key(id: &str) -> [u8; 32] {
    derive_key(id, b"pawko-fixture-body")
}
fn metadata_key(id: &str) -> [u8; 32] {
    derive_key(id, b"pawko-fixture-metadata")
}

// A trusted read-only discovery manifest. It names task IDs and metadata
// slots only; each slot remains independently encrypted and checkpointed.
#[derive(Clone)]
struct ManifestTask {
    id: String,
    resource: String,
    metadata: String,
}
fn manifest_task(id: &str) -> ManifestTask {
    ManifestTask {
        id: id.into(),
        resource: "private-album".into(),
        metadata: format!("m02-{id}/index/view_{id}"),
    }
}
fn discovery_dir() -> PathBuf {
    std::env::temp_dir().join(DISCOVERY_DIR)
}
fn manifest_path() -> PathBuf {
    discovery_dir().join(MANIFEST)
}
fn read_manifest() -> Result<(u64, Vec<ManifestTask>), ()> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(manifest_path())
        .map_err(|_| ())?;
    let meta = file.metadata().map_err(|_| ())?;
    if !meta.is_file()
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o077 != 0
        || meta.nlink() != 1
        || meta.len() > 65536
    {
        return Err(());
    }
    let mut raw = Vec::new();
    file.take(65537).read_to_end(&mut raw).map_err(|_| ())?;
    if raw.len() > 65536 {
        return Err(());
    }
    let value: Value = serde_json::from_slice(&raw).map_err(|_| ())?;
    let version = value.get("version").and_then(Value::as_u64).ok_or(())?;
    if version == 0 {
        return Err(());
    }
    let tasks = value.get("tasks").and_then(Value::as_array).ok_or(())?;
    if tasks.len() > 64 {
        return Err(());
    }
    let mut result = Vec::with_capacity(tasks.len());
    for task in tasks {
        let id = task.get("id").and_then(Value::as_str).ok_or(())?.to_owned();
        if !valid_task_id(&id) {
            return Err(());
        }
        let resource = task.get("resource").and_then(Value::as_str).ok_or(())?.to_owned();
        if resource.is_empty() || resource.len() > 256 || resource.contains('\0') {
            return Err(());
        }
        let metadata = task.get("metadata").and_then(Value::as_str).ok_or(())?.to_owned();
        if metadata != format!("m02-{id}/index/view_{id}") {
            return Err(());
        }
        result.push(ManifestTask { id, resource, metadata });
    }
    Ok((version, result))
}
fn write_manifest(version: u64, tasks: &[ManifestTask]) -> Result<(), ()> {
    if version == 0 || tasks.len() > 64 {
        return Err(());
    }
    let dir = discovery_dir();
    if !dir.exists() {
        DirBuilder::new().mode(0o700).create(&dir).map_err(|_| ())?;
    }
    let value = json!({
        "version": version,
        "tasks": tasks.iter().map(|task| json!({
            "id": task.id,
            "resource": task.resource,
            "metadata": task.metadata,
        })).collect::<Vec<_>>(),
    });
    let bytes = serde_json::to_vec(&value).map_err(|_| ())?;
    if bytes.len() > 65536 {
        return Err(());
    }
    let temporary = dir.join(format!(
        "manifest.next.{}",
        crate::NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o400)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&temporary)
        .map_err(|_| ())?;
    file.write_all(&bytes).map_err(|_| ())?;
    file.sync_all().map_err(|_| ())?;
    fs::rename(&temporary, manifest_path()).map_err(|_| ())?;
    File::open(&dir).and_then(|dir| dir.sync_all()).map_err(|_| ())
}

// The driver runs one process at a time. A missing, pending or malformed
// anchor on resume is never repaired from a body or summary.
struct Anchor(PathBuf);
impl HeadReader for Anchor {
    fn load(&self, _: &Scope) -> Result<Option<Head>, ()> {
        let raw = fs::read(&self.0).map_err(|_| ())?;
        if raw.len() != 40 {
            return Err(());
        }
        let version = u64::from_be_bytes(raw[..8].try_into().map_err(|_| ())?);
        if version == 0 {
            return Ok(None);
        }
        let digest = raw[8..].try_into().map_err(|_| ())?;
        Ok(Some(if digest == [0; 32] {
            Head::Pending { version }
        } else {
            Head::Current { version, digest }
        }))
    }
}
impl HeadStore for Anchor {
    fn advance(&self, s: &Scope, expected: Option<&Head>, next: &Head) -> Result<(), ()> {
        if self.load(s)?.as_ref() != expected {
            return Err(());
        }
        let (version, digest) = match next {
            Head::Pending { version } => (*version, [0; 32]),
            Head::Current { version, digest } => (*version, *digest),
        };
        let slot = self.0.with_extension("next");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&slot)
            .map_err(|_| ())?;
        file.write_all(&version.to_be_bytes())
            .and_then(|_| file.write_all(&digest))
            .and_then(|_| file.sync_all())
            .map_err(|_| ())?;
        fs::rename(slot, &self.0).map_err(|_| ())?;
        File::open(self.0.parent().ok_or(())?)
            .and_then(|dir| dir.sync_all())
            .map_err(|_| ())
    }
}
fn directory(id: &str) -> PathBuf {
    std::env::temp_dir().join(format!("m02-{id}"))
}
fn anchor(id: &str) -> Anchor {
    Anchor(directory(id).join("head"))
}
fn version(id: &str) -> Result<u64, ()> {
    match anchor(id).load(&scope(id, "task.read"))? {
        Some(Head::Current { version, .. }) => Ok(version),
        _ => Err(()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hook {
    BumpDiscovery,
    RevokeRead,
    ChangeFirstDuringSecond,
}
struct AuthState {
    locked: bool,
    granted: HashSet<String>,
    grant_generation: u64,
    generations: HashMap<String, u64>,
    session_id: String,
    user: String,
    device: String,
    hook: Option<(usize, Hook)>,
    empty_check_hook: bool,
}
impl Default for AuthState {
    fn default() -> Self {
        Self {
            locked: false,
            granted: HashSet::new(),
            grant_generation: 1,
            generations: HashMap::new(),
            session_id: "fixture-session".into(),
            user: "fixture-user".into(),
            device: "fixture-device".into(),
            hook: None,
            empty_check_hook: false,
        }
    }
}
type Auth = Arc<Mutex<AuthState>>;

fn task_generation(state: &AuthState, id: &str) -> u64 {
    state
        .generations
        .get(id)
        .copied()
        .unwrap_or(state.grant_generation)
}

fn apply_hook(ordinal: usize, scope: &Scope, auth: &Auth) {
    let hook = {
        let Ok(mut state) = auth.lock() else {
            return;
        };
        match state.hook {
            Some((at, hook)) if at == ordinal => {
                state.hook = None;
                hook
            }
            _ => return,
        }
    };
    match hook {
        Hook::BumpDiscovery => {
            if let Ok((version, tasks)) = read_manifest() {
                let _ = write_manifest(version + 1, &tasks);
            }
        }
        Hook::RevokeRead => {
            if let Ok(mut state) = auth.lock() {
                state.granted.remove(&scope.task);
                state.grant_generation += 1;
            }
        }
        Hook::ChangeFirstDuringSecond => {
            if let Ok((_, tasks)) = read_manifest() {
                if let Some(first) = tasks.first() {
                    if let Ok(mut state) = auth.lock() {
                        let base = task_generation(&state, &first.id);
                        state.generations.insert(first.id.clone(), base + 1);
                    }
                }
            }
        }
    }
}

struct DiscoveryHost {
    scope: Scope,
    auth: Auth,
    metadata: PathBuf,
    head: Anchor,
    ordinal: usize,
}
impl DiscoveryHost {
    fn check(&self) -> Result<(), Access> {
        if crate::host_session::active() {
            crate::host_session::gate_discover()?;
        }
        let state = self.auth.lock().map_err(|_| Access::Denied)?;
        if state.locked {
            return Err(Access::Locked);
        }
        if !state.granted.contains(&self.scope.task)
            || state.user != self.scope.user
            || state.device != self.scope.device
        {
            return Err(Access::Denied);
        }
        Ok(())
    }
}
impl Host for DiscoveryHost {
    fn current_scope(&mut self) -> Result<Scope, Access> {
        self.check()?;
        Ok(self.scope.clone())
    }
    fn evidence(&mut self, scope: &Scope) -> Result<Evidence, Access> {
        if scope != &self.scope {
            return Err(Access::Denied);
        }
        self.check()?;
        let head = self.head.load(&self.scope).map_err(|_| Access::Unavailable)?;
        let Head::Current { version, .. } = head.ok_or(Access::Unavailable)? else {
            return Err(Access::Unavailable);
        };
        if crate::host_session::active() {
            return crate::host_session::evidence(scope, version);
        }
        let state = self.auth.lock().map_err(|_| Access::Denied)?;
        if state.locked {
            return Err(Access::Locked);
        }
        if !state.granted.contains(&self.scope.task) {
            return Err(Access::Denied);
        }
        let generation = task_generation(&state, &self.scope.task);
        Ok(Evidence {
            scope: self.scope.clone(),
            session_id: state.session_id.clone(),
            grant_id: format!("fixture-grant-{generation}"),
            grant_source: "fixture-discovery".into(),
            grant_generation: generation,
            expires_at: 20,
            now: 10,
            checkpoint_version: version,
            trusted_version: version,
        })
    }
    fn read(&mut self, permit: ReadPermit<'_>) -> Result<StoredTask, ()> {
        READS.fetch_add(1, Ordering::Relaxed);
        if crate::host_session::active() {
            crate::host_session::gate_discover().map_err(|_| ())?;
        }
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&self.metadata)
            .map_err(|_| ())?;
        let stored = Reader::open(file, metadata_key(&self.scope.task))
            .map_err(|_| ())?
            .read(permit, &self.scope, &self.head)?;
        apply_hook(self.ordinal, &self.scope, &self.auth);
        Ok(stored)
    }
}

struct DiscoverySource {
    auth: Auth,
}
impl DiscoverySource {
    fn new(auth: Auth) -> Self {
        Self { auth }
    }
}
impl Source for DiscoverySource {
    fn discover(&mut self) -> Result<Discovery, Access> {
        if crate::host_session::active() {
            crate::host_session::gate_discover()?;
        }
        let (version, tasks) = read_manifest().map_err(|_| Access::Unavailable)?;
        let state = self.auth.lock().map_err(|_| Access::Denied)?;
        if state.locked {
            return Err(Access::Locked);
        }
        let discovered = tasks
            .into_iter()
            .map(|task| DiscoveredTask {
                authorized: state.granted.contains(&task.id),
                scope: Scope {
                    user: state.user.clone(),
                    device: state.device.clone(),
                    page: "task".into(),
                    action: "task.read".into(),
                    task: task.id,
                    resource: task.resource,
                },
            })
            .collect();
        Ok(Discovery { generation: version, tasks: discovered })
    }
    fn open(&mut self, scope: &Scope) -> Result<Box<dyn Host + Send>, Access> {
        if crate::host_session::active() {
            crate::host_session::gate_discover()?;
        }
        let (_, tasks) = read_manifest().map_err(|_| Access::Unavailable)?;
        let (ordinal, task) = tasks
            .iter()
            .enumerate()
            .find(|(_, task)| task.id == scope.task && task.resource == scope.resource)
            .ok_or(Access::Denied)?;
        {
            let state = self.auth.lock().map_err(|_| Access::Denied)?;
            if state.locked {
                return Err(Access::Locked);
            }
            if !state.granted.contains(&task.id) {
                return Err(Access::Denied);
            }
        }
        let metadata = std::env::temp_dir().join(&task.metadata);
        Ok(Box::new(DiscoveryHost {
            scope: scope.clone(),
            auth: self.auth.clone(),
            metadata,
            head: anchor(&task.id),
            ordinal,
        }))
    }
    fn generation(&mut self) -> Result<u64, Access> {
        if crate::host_session::active() {
            crate::host_session::gate_discover()?;
        }
        let bump = {
            let mut state = self.auth.lock().map_err(|_| Access::Denied)?;
            if state.locked {
                return Err(Access::Locked);
            }
            let bump = state.empty_check_hook;
            state.empty_check_hook = false;
            bump
        };
        if bump {
            if let Ok((version, tasks)) = read_manifest() {
                let _ = write_manifest(version + 1, &tasks);
            }
        }
        let (version, _) = read_manifest().map_err(|_| Access::Unavailable)?;
        Ok(version)
    }
}

struct Probe<'a> {
    inner: NativeAlbumHost<'a>,
    calls: usize,
    reads: usize,
}
impl AlbumTaskHost for Probe<'_> {
    fn checkpoint(&mut self, t: &AlbumTask) -> Result<(), ()> {
        self.inner.checkpoint(t)
    }
    fn recheck(&mut self) -> bool {
        self.inner.recheck()
    }
    fn write_and_readback(&mut self, o: &str, p: WritePermit<'_>) -> Result<String, ()> {
        self.calls += 1;
        let result = self.inner.write_and_readback(o, p)?;
        // Lose only the acknowledgement, after the real vault write and readback.
        let mode = upgrade::phase();
        if matches!(mode.as_str(), "rollback" | "scheduler-switch") {
            if mode == "scheduler-switch" {
                // Retain the actual operation and host digest for delayed delivery, without the export body.
                let path = directory(ID).join("p04-late");
                let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(|_| ())?;
                serde_json::to_writer(&mut f, &(o, &result)).map_err(|_| ())?;
                f.sync_all().map_err(|_| ())?;
                eprintln!("NATIVE_P04_WRITER head={} digest={result} write_readback=1 ack=dropped", version(ID)?);
            }
            return Err(());
        }
        Ok(result)
    }
    fn readback(&mut self, o: &str, p: ResultPermit<'_>) -> Result<Option<String>, ()> {
        self.reads += 1;
        let result = self.inner.readback(o, p);
        if upgrade::phase().starts_with("scheduler-") {
            eprintln!("NATIVE_P04_CHECK matched={} reads={} writes={}", matches!(&result, Ok(Some(_))), self.reads, self.calls);
        }
        result
    }
}

struct Album {
    task: AlbumTask,
    vault: NativeVault,
    policy: Policy,
    provider: Provider,
    preview: Vec<u8>,
    writes: usize,
}
fn photos(data: &[Vec<u8>; 2]) -> [Photo<'_>; 2] {
    [
        Photo {
            data: &data[0],
            captured_at: 0,
        },
        Photo {
            data: &data[1],
            captured_at: 1,
        },
    ]
}
impl Album {
    fn open(id: &str, new: bool) -> Result<Self, ()> {
        let root = directory(id);
        let body = root.join("body");
        let index = root.join("index");
        if new {
            for d in [&root, &body, &index] {
                DirBuilder::new().mode(0o700).create(d).map_err(|_| ())?;
            }
            let mut h = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(root.join("head"))
                .map_err(|_| ())?;
            h.write_all(&[0; 40])
                .and_then(|_| h.sync_all())
                .map_err(|_| ())?;
        }
        let read = scope(id, "task.read");
        let vault = NativeVault::open(
            File::open(&body).map_err(|_| ())?,
            body_key(id),
            read.user.clone(),
            read.device.clone(),
        )
        .map_err(|_| ())?
        .with_task_index(
            File::open(&index).map_err(|_| ())?,
            metadata_key(id),
            read,
            Box::new(anchor(id)),
        )
        .map_err(|_| ())?;
        let mut policy = Policy::default();
        for a in [
            "cover.select",
            "export.confirm",
            "export.write",
            "album.read",
            "session.rebind",
        ] {
            policy.grant(scope(id, a));
        }
        // The cold fixture explicitly supplies denied directory access. Policy is process-local.
        if id == ID && matches!(upgrade::phase().as_str(), "rollback" | "agent-audit" | "scheduler-audit" | "auth-reopen" | "auth-audit") {
            policy.revoke(&scope(ID, "export.write"));
        }
        let provider = Provider::open(id, &policy)?;
        if id == ID && matches!(upgrade::phase().as_str(), "scheduler-offline" | "scheduler-query" | "scheduler-audit") {
            policy.revoke(&scope(id, "album.read"));
        }
        let task = if new {
            let data = PHOTOS.map(|s| STANDARD.decode(s).expect("built-in test PNG"));
            let plan = built_in("original-first", 1)
                .ok_or(())?
                .prepare(
                    &photos(&data),
                    Sort::AgentDefault,
                    &policy,
                    &scope(id, "album.read"),
                )
                .ok_or(())?;
            let state = Snapshot {
                task_id: id.into(),
                owner_id: "fixture-user".into(),
                executing_device: "fixture-device".into(),
                term: 1,
                revision: 1,
                view_id: "view-first".into(),
                status: Status::Review,
                cover: 1,
                count: 2,
                confirmed: false,
                receipt: None,
            };
            AlbumTask::new_planned(
                &policy,
                &scope(id, "export.confirm"),
                state,
                Lease::new(id.into(), "original-first".into(), "round-robin".into())
                    .map_err(|_| ())?,
                2,
                "test-private-index-draft".into(),
                plan,
            )
            .map_err(|_| ())?
        } else {
            let mut t = vault.restore(id).map_err(|_| ())?;
            let mode = upgrade::phase();
            if matches!(mode.as_str(), "agent-audit" | "scheduler-audit" | "auth-audit") {
                if t.snapshot().status != Status::Done || t.snapshot().cover != 2 ||
                    !t.snapshot().confirmed { return Err(()); }
                if mode == "scheduler-audit" {
                    album_control::scheduler_state(&t, "priority", Status::Done)?;
                } else if mode == "auth-audit" {
                    if t.draft() != "test-private-index-draft" || t.progress() != 2
                        || policy.authorize(&scope(ID, "export.write")).is_some() { return Err(()); }
                    policy.revoke(&scope(ID, "album.read"));
                } else if t.lease().agent() != "date-first" { return Err(()); }
                // Reopen needs a fresh view checkpoint even for authenticated receipt delivery.
                t.rebind_view(&policy, &scope(id, "session.rebind"), 1, t.snapshot().revision,
                    if mode == "agent-audit" { "agent-readback" } else { "receipt-readback" }.into(),
                    |t| vault.checkpoint(t).map_err(|_| ())).map_err(|_| ())?;
                return Ok(Self { task: t, vault, policy, provider, preview: vec![], writes: 0 });
            }
            if mode == "auth-reopen" {
                // Inspect the sealed review before rebind or regeneration of its preview.
                let state = t.snapshot();
                if version(id)? != 3 || state.revision != 4 || state.confirmed || state.receipt.is_some()
                    || t.draft() != "test-private-index-draft" || t.progress() != 2
                    || !t.plan().is_some_and(|p| p.order() == [0, 1]) { return Err(()); }
            }
            let pending = matches!(mode.as_str(), "reconcile" | "scheduler-offline" | "scheduler-query");
            let expected = if mode == "voice-cold" { Status::Paused } else { Status::Review };
            if t.snapshot().cover != 2 || (!pending && t.snapshot().status != expected) {
                return Err(());
            }
            t.rebind_view(
                &policy,
                &scope(id, "session.rebind"),
                1,
                t.snapshot().revision,
                if mode == "scheduler-offline" { "offline-check" }
                else if pending { "query-only" } else { "view-reopened" }.into(),
                |t| vault.checkpoint(t).map_err(|_| ()),
            )
            .map_err(|_| ())?;
            t
        };
        let mut a = Self {
            task,
            vault,
            policy,
            provider,
            preview: vec![],
            writes: 0,
        };
        if id == ID && upgrade::phase() == "voice-cold" {
            return Ok(a);
        }
        if id == ID && matches!(upgrade::phase().as_str(), "reconcile" | "scheduler-offline" | "scheduler-query") {
            a.reconcile_pending()?;
        } else if id == ID && upgrade::phase() == "rollback" {
            a.check_preserved()?;
        } else {
            a.preview()?;
        }
        if id == OTHER || id == EXTRA {
            a.confirm().map_err(|_| ())?;
        }
        Ok(a)
    }
    fn preview(&mut self) -> Result<(), ()> {
        let s = self.task.snapshot();
        let data = PHOTOS.map(|s| STANDARD.decode(s).expect("built-in test PNG"));
        self.preview = self
            .task
            .preview(
                &self.policy,
                &scope(&s.task_id, "export.confirm"),
                &scope(&s.task_id, "album.read"),
                s.term,
                s.revision,
                &self.task.lease().token(),
                &photos(&data),
                &album_exporter("画册").ok_or(())?,
                &self.provider.access()?,
                |t| self.vault.checkpoint(t).map_err(|_| ()),
            )
            .map_err(|_| ())?;
        Ok(())
    }
    fn select(&mut self, intent: &str) -> Result<(), ()> {
        let s = self.task.snapshot();
        if intent
            != format!(
                "select|{}|{}|{}|{}|2",
                s.task_id, s.term, s.revision, s.view_id
            )
            || s.cover != 1
        {
            return Err(());
        }
        self.task
            .select_cover(
                &self.policy,
                &scope(ID, "cover.select"),
                s.term,
                s.revision,
                &self.task.lease().token(),
                2,
                &self.provider.access()?,
                |t| self.vault.checkpoint(t).map_err(|_| ()),
            )
            .map_err(|_| ())?;
        self.preview()
    }
    fn confirm(&mut self) -> Result<(), TaskError> {
        let s = self.task.snapshot();
        self.task.confirm(
            &self.policy,
            &scope(&s.task_id, "export.confirm"),
            s.term,
            s.revision,
            &self.task.lease().token(),
            &self.provider.access().map_err(|_| TaskError::Denied)?,
            |t| self.vault.checkpoint(t).map_err(|_| ()),
        )
    }
    fn approve(&mut self, review: &Review) -> Result<bool, ()> {
        let s = self.task.snapshot();
        let write = scope(ID, "export.write");
        // Unlike a page-provided revision, these are captured before the user
        // clicks and must all still authorize this exact review.
        if s != &review.state
            || s.status != Status::Review
            || s.cover != 2
            || !self.policy.current(&review.grant, &write)
            || self.task.lease().check(&review.token).is_err()
        {
            return Ok(false);
        }
        if upgrade::phase() == "scheduler-switch" { self.check_preserved()?; }
        match self.confirm() {
            Err(TaskError::Denied) => return Ok(false),
            Err(_) => return Err(()),
            Ok(()) => {}
        }
        if upgrade::phase() == "scheduler-switch" {
            self.scheduler_selected()?;
        }
        // This test holds the real confirmed dispatch at the executor boundary.
        if matches!(upgrade::phase().as_str(), "voice-cross" | "voice-cold" | "voice-interview" | "agent-switch") {
            return Ok(true);
        }
        self.export(&review.token)
    }
    fn export(&mut self, token: &pawko_album::handoff::Token) -> Result<bool, ()> {
        let write = scope(ID, "export.write");
        let inner = NativeAlbumHost::new(
            &self.vault,
            &self.policy,
            write.clone(),
            &self.task,
            OP.into(),
            std::mem::take(&mut self.preview),
        )
        .map_err(|_| ())?;
        let digest = inner.digest().to_owned();
        let mut host = Probe { inner, calls: 0, reads: 0 };
        let outcome = self.task.execute(
            &self.policy,
            &write,
            1,
            self.task.snapshot().revision,
            token,
            OP,
            &digest,
            &self.provider.access()?,
            &mut host,
        );
        self.writes += host.calls;
        if matches!(upgrade::phase().as_str(), "rollback" | "scheduler-switch") {
            if outcome != WriteOutcome::Unknown || self.writes != 1 {
                return Err(());
            }
            return Ok(false);
        }
        if outcome != WriteOutcome::Written || self.writes != 1 {
            return Err(());
        }
        if upgrade::phase() == "auth-reopen" {
            eprintln!("NATIVE_P07_CONFIRM digest={digest} writes={} readback=1", self.writes);
        }
        Ok(true)
    }
    // Separate from task.read. Only the writer verifies the encrypted HTML.
    fn verify_output(&mut self) -> Result<Value, ()> {
        let auth_scope = scope(ID, "export.reconcile");
        // Separate, simulated delivery approval. The metadata-only driver has no Album at all.
        if self.policy.authorize(&auth_scope).is_none() {
            return Err(());
        }
        let runtime = self.provider.delivery_runtime()?;
        let ticket = runtime
            .activate_recovery("画册", &self.policy, &auth_scope)
            .ok_or(())?;
        let checkpoint = version(ID)?;
        let evidence = if crate::host_session::active() {
            crate::host_session::evidence(&auth_scope, checkpoint).map_err(|_| ())?
        } else {
            fixture_evidence(&auth_scope, checkpoint)
        };
        let mut auth = MockRead(evidence);
        let session = Session::bind(&mut auth, &auth_scope).map_err(|_| ())?;
        let s = self.task.snapshot();
        let digest = &s.receipt.as_ref().ok_or(())?.digest;
        let data = self
            .task
            .deliver_result(
                &self.policy,
                &auth_scope,
                1,
                s.revision,
                &self.task.lease().token(),
                &RuntimeAccess {
                    runtime,
                    ticket: &ticket,
                },
                &session,
                &mut auth,
                |p| self.vault.read_result(ID, OP, digest, p).map_err(|_| ()),
            )
            .map_err(|_| ())?;
        if matches!(upgrade::phase().as_str(), "agent-switch" | "agent-audit") {
            eprintln!("NATIVE_P03_RESULT digest={digest} bytes={}", data.len());
        }
        let html = std::str::from_utf8(&data).map_err(|_| ())?;
        if !html.contains("封面 · 第 2 张")
            || html.matches(PHOTOS[0]).count() != 1
            || html.matches(PHOTOS[1]).count() != 1
            || !matches!((html.find(PHOTOS[1]),html.find(PHOTOS[0])),(Some(a),Some(b)) if a<b)
        {
            return Err(());
        }
        let (_, image) = html.split_once("src=\"data:image/png;base64,").ok_or(())?;
        let (cover, _) = image.split_once('"').ok_or(())?;
        if cover != PHOTOS[1] {
            return Err(());
        }
        if matches!(upgrade::phase().as_str(), "auth-reopen" | "auth-audit") {
            eprintln!("NATIVE_P07_READ digest={digest} bytes={} cover=2", data.len());
        }
        if upgrade::phase().starts_with("scheduler-") {
            eprintln!("NATIVE_P04_RESULT digest={digest} bytes={} deliveries=1 cover=2", data.len());
        }
        Ok(
            json!({"snapshot":s,"preview_data_uri":format!("data:image/png;base64,{}",cover),
                  "result_label":"已回读唯一导出 · 第二张在前"}),
        )
    }
}
// Result delivery is a distinct mock session, not a task.read permit.
struct MockRead(Evidence);
impl Authority for MockRead {
    fn current(&mut self, s: &Scope) -> Option<Evidence> {
        (s == &self.0.scope).then(|| self.0.clone())
    }
}
struct Review {
    state: Snapshot,
    grant: Permit,
    token: pawko_album::handoff::Token,
}
#[derive(Default)]
struct Trial {
    album: Option<Album>,
    auth_service: MockAuth,
    response: Option<Response>,
    delay: bool,
    pending: Option<(u64, Grant)>,
    reviews: std::collections::HashMap<u64, Review>,
    controls: Option<album_control::Run>,
    auth: Auth,
    initialized: bool,
}
thread_local! {static TRIAL:RefCell<Trial>=RefCell::new(Trial::default());}

/// The mock unlock session was locked, revoked or lost its storage: drop the
/// open task, pending approvals and review tickets bound to the old generation.
pub(crate) fn session_invalidated() {
    TRIAL.with(|v| {
        if let Ok(mut trial) = v.try_borrow_mut() {
            trial.album = None;
            trial.reviews.clear();
            trial.pending = None;
            trial.controls = None;
            trial.response = None;
            trial.delay = false;
        }
    });
}

impl Trial {
    fn call(&mut self, op: &str) -> Result<Value, ()> {
        if crate::host_session::active() && !crate::host_session::unlocked() {
            return Err(());
        }
        // Only an explicit first operation in a fresh test process may inject
        // synthetic grants for an existing install. Re-binding the source or
        // operating after setup/revocation must never restore permissions.
        if op == "init-existing" {
            if self.initialized {
                return Err(());
            }
            let (_, tasks) = read_manifest()?;
            let mut state = self.auth.lock().map_err(|_| ())?;
            *state = AuthState::default();
            for task in tasks {
                state.granted.insert(task.id);
            }
            drop(state);
            self.initialized = true;
            return Ok(json!({"ok":true}));
        }
        self.initialized = true;
        match op {
            "setup" => {
                Album::open(OTHER, true)?;
                self.album = Some(Album::open(ID, true)?);
                write_manifest(1, &[manifest_task(OTHER), manifest_task(ID)])?;
                let mut state = self.auth.lock().map_err(|_| ())?;
                *state = AuthState::default();
                state.granted.insert(OTHER.into());
                state.granted.insert(ID.into());
            }
            "resume" => self.album = Some(Album::open(ID, false)?),
            "snapshot-bind" => {
                let source = DiscoverySource::new(self.auth.clone());
                desktop()
                    .lock()
                    .map_err(|_| ())?
                    .bind_source(Box::new(source));
            }
            "invalidate" => {
                self.album = None;
                self.reviews.clear();
                if let Ok(mut state) = self.auth.lock() {
                    state.locked = true;
                }
            }
            "revoke-read" => {
                let mut state = self.auth.lock().map_err(|_| ())?;
                state.granted.remove(ID);
                state.grant_generation += 1;
            }
            "revoke-all-read" => {
                let mut state = self.auth.lock().map_err(|_| ())?;
                state.granted.clear();
                state.grant_generation += 1;
            }
            "renew-read" => {
                let (_, tasks) = read_manifest()?;
                let mut state = self.auth.lock().map_err(|_| ())?;
                state.granted = tasks.into_iter().map(|task| task.id).collect();
                state.generations.clear();
                state.grant_generation += 1;
            }
            "arm-atomic" => {
                let mut state = self.auth.lock().map_err(|_| ())?;
                state.hook = Some((0, Hook::BumpDiscovery));
            }
            "arm-revoke" => {
                let mut state = self.auth.lock().map_err(|_| ())?;
                state.hook = Some((0, Hook::RevokeRead));
            }
            "arm-second" => {
                let mut state = self.auth.lock().map_err(|_| ())?;
                state.hook = Some((1, Hook::ChangeFirstDuringSecond));
            }
            "arm-empty" => {
                let mut state = self.auth.lock().map_err(|_| ())?;
                state.empty_check_hook = true;
            }
            "empty-manifest" => {
                let (version, _) = read_manifest()?;
                write_manifest(version + 1, &[])?;
                return Ok(json!({"discovery": version + 1}));
            }
            "restore-manifest" => {
                let (version, _) = read_manifest()?;
                let tasks = vec![manifest_task(OTHER), manifest_task(ID)];
                write_manifest(version + 1, &tasks)?;
                let mut state = self.auth.lock().map_err(|_| ())?;
                for task in &tasks {
                    state.granted.insert(task.id.clone());
                }
                return Ok(json!({"discovery": version + 1}));
            }
            "add-extra" => {
                let (version, mut tasks) = read_manifest()?;
                if !tasks.iter().any(|task| task.id == EXTRA) {
                    Album::open(EXTRA, true)?;
                    tasks.push(manifest_task(EXTRA));
                    write_manifest(version + 1, &tasks)?;
                    self.auth
                        .lock()
                        .map_err(|_| ())?
                        .granted
                        .insert(EXTRA.into());
                    return Ok(json!({"id": EXTRA, "discovery": version + 1}));
                }
                return Ok(json!({"id": EXTRA, "discovery": version}));
            }
            "remove-extra" => {
                let (version, tasks) = read_manifest()?;
                let tasks: Vec<_> = tasks.into_iter().filter(|task| task.id != EXTRA).collect();
                write_manifest(version + 1, &tasks)?;
                return Ok(json!({"discovery": version + 1}));
            }
            "remove-other" => {
                let (version, tasks) = read_manifest()?;
                let tasks: Vec<_> = tasks.into_iter().filter(|task| task.id != OTHER).collect();
                write_manifest(version + 1, &tasks)?;
                return Ok(json!({"discovery": version + 1}));
            }
            "restore-other" => {
                let (version, mut tasks) = read_manifest()?;
                if !tasks.iter().any(|task| task.id == OTHER) {
                    tasks.insert(0, manifest_task(OTHER));
                }
                write_manifest(version + 1, &tasks)?;
                self.auth
                    .lock()
                    .map_err(|_| ())?
                    .granted
                    .insert(OTHER.into());
                return Ok(json!({"discovery": version + 1}));
            }
            "result-denied" => {
                if self
                    .album
                    .as_mut()
                    .is_some_and(|album| album.verify_output().is_ok())
                {
                    return Err(());
                }
                return Ok(json!({"denied":true}));
            }
            "version" => {
                let discovery = read_manifest().map(|(version, _)| version).unwrap_or(0);
                return Ok(json!({
                    "head": version(ID)?,
                    "other": version(OTHER)?,
                    "writes": self.album.as_ref().map_or(0, |a| a.writes),
                    "discovery": discovery,
                    "reads": READS.load(Ordering::Relaxed),
                }));
            }
            op if op.starts_with("live:") => {
                let album = self.album.as_mut().ok_or(())?;
                return album_control::drive(album, &mut self.controls, &op[5..]);
            }
            op if op.starts_with("voice:") => return crate::interaction_fixture::control(&op[6..]),
            "p06-preserved" => {
                let album = self.album.as_ref().ok_or(())?;
                album.check_preserved()?;
                let snapshot = album.task.snapshot();
                return Ok(json!({
                    "cover": snapshot.cover,
                    "confirmed": snapshot.confirmed,
                    "progress": album.task.progress(),
                    "writes": album.writes,
                }));
            }
            _ => {
                let album = self.album.as_mut().ok_or(())?;
                match op {
                    text if text.starts_with("upgrade-") => return album.upgrade(text),
                    "auth-missing" => self.response = Some(Response::Missing),
                    "auth-timeout" => self.response = Some(Response::Timeout),
                    "auth-denied" => self.response = Some(Response::Denied),
                    "auth-approved" => self.response = Some(Response::Approved),
                    "auth-delay" => self.delay = true,
                    "auth-callback" => {
                        let Some((id, grant)) = self.pending.take() else {
                            return Ok(json!({"accepted":false,"reason":"NoPending"}));
                        };
                        let accepted = grant.current(
                            &album.policy,
                            &scope(ID, "export.write"),
                            &id.to_string(),
                        ) && album.approve(self.reviews.get(&id).ok_or(())?)?;
                        return Ok(json!({"accepted":accepted}));
                    }
                    "auth-review" => {
                        album.check_preserved()?;
                        if album.policy.authorize(&scope(ID, "export.write")).is_some()
                            || album.task.preview_binding().is_none() { return Err(()); }
                        let s = album.task.snapshot();
                        return Ok(json!({
                            "cover": s.cover,
                            "progress": album.task.progress(),
                            "confirmed": s.confirmed,
                            "receipt": s.receipt.is_some(),
                            "writes": album.writes,
                            "reviews": self.reviews.len(),
                            "pending": self.pending.is_some(),
                        }));
                    }
                    "auth-empty" => {
                        for id in [ID, OTHER, EXTRA] {
                            if id == EXTRA && !directory(id).try_exists().map_err(|_| ())? {
                                continue;
                            }
                            for entry in fs::read_dir(directory(id).join("body")).map_err(|_| ())? {
                                let name = entry.map_err(|_| ())?.file_name();
                                if name.as_encoded_bytes().starts_with(b"out_") {
                                    return Err(());
                                }
                            }
                        }
                        return Ok(json!({"empty":true}));
                    }
                    "auth-peer" => {
                        let peer = Album::open(EXTRA, true)?;
                        return Ok(json!({"peer":version(EXTRA)?, "writes":peer.writes}));
                    }
                    "scheduler-handoff" if upgrade::phase() == "scheduler-switch" => {
                        album.scheduler_handoff()?;
                        return Ok(json!({"ok":true}));
                    }
                    "agent-switch" if upgrade::phase() == "agent-switch" => {
                        album.interview_handoff()?;
                        return Ok(json!({"pending":true}));
                    }
                    s if s.starts_with("agent-dispatch:") && upgrade::phase() == "agent-switch" => {
                        let id = s["agent-dispatch:".len()..].parse::<u64>().map_err(|_| ())?;
                        let old = self.reviews.get(&id).ok_or(())?;
                        // Only a confirmed task can exercise the native write host with the stale token.
                        album.reject_dispatch(&old.token)?;
                        let current = album.task.lease().token();
                        if !album.export(&current)? { return Err(()); }
                        return Ok(json!({"writes":album.writes}));
                    }
                    "p04-result" if matches!(upgrade::phase().as_str(), "scheduler-audit" | "scheduler-query") => {
                        album_control::scheduler_state(&album.task, "priority", Status::Done)?;
                        if album.policy.authorize(&scope(ID, "export.write")).is_some() { return Err(()); }
                        if album.policy.authorize(&scope(ID, "album.read")).is_some() ||
                            album.policy.authorize(&scope(ID, "export.reconcile")).is_some() { return Err(()); }
                        eprintln!("NATIVE_P04_AUDIT head={} writes=0 approval=0 source=0", version(ID)?);
                    }
                    "agent-events" if upgrade::phase() == "agent-audit" => {
                        if album.policy.authorize(&scope(ID, "export.write")).is_some() { return Err(()); }
                        if crate::desktop_chat::interview_read() != Some((3, 3, false)) { return Err(()); }
                        return Ok(json!({"events":3}));
                    }
                    "m05-dispatch" if upgrade::phase() == "voice-interview" => {
                        let token = album.task.lease().token();
                        if !album.export(&token)? { return Err(()); }
                        return Ok(json!({"writes":album.writes}));
                    }
                    "prepare-review" => {
                        let s = album.task.snapshot();
                        if s.cover != 2 || s.status != Status::Review {
                            let intent = format!(
                                "select|{}|{}|{}|{}|2",
                                s.task_id, s.term, s.revision, s.view_id
                            );
                            album.select(&intent)?;
                        }
                        return Ok(json!({"snapshot":album.task.snapshot()}));
                    }
                    "bind" => {
                        if album.task.snapshot().cover != 2
                            || album.task.snapshot().status != Status::Review
                        {
                            return Err(());
                        }
                        let Some(grant) = album.policy.authorize(&scope(ID, "export.write")) else {
                            return Ok(json!({"denied":true}));
                        };
                        let review = Review {
                            state: album.task.snapshot().clone(),
                            grant,
                            token: album.task.lease().token(),
                        };
                        // Tickets are process-local; offset by PID so a reopened
                        // process never reuses a retired ticket id.
                        let id = crate::NEXT.fetch_add(1, Ordering::Relaxed)
                            | ((std::process::id() as u64) << 32);
                        self.reviews.insert(id, review);
                        return Ok(json!({"ticket":id}));
                    }
                    "revoke" => album.policy.revoke(&scope(ID, "export.write")),
                    "renew" => {
                        album.policy.grant(scope(ID, "export.write"));
                    }
                    "grant-result" => {
                        album.policy.grant(scope(ID, "export.reconcile"));
                    }
                    "result" => return album.verify_output(),
                    "review" => {
                        if album.task.snapshot().status != Status::Review {
                            return Err(());
                        }
                        let s = album.task.snapshot();
                        return Ok(
                            json!({"snapshot":s,"preview_data_uri":format!("data:image/png;base64,{}",PHOTOS[(s.cover-1) as usize])}),
                        );
                    }
                    text if text.starts_with("select|") => album.select(text)?,
                    text if text.starts_with("approve:") => {
                        let id = text
                            .strip_prefix("approve:")
                            .ok_or(())?
                            .parse::<u64>()
                            .map_err(|_| ())?;
                        if let Some(response) = self.response {
                            let write = scope(ID, "export.write");
                            match self.auth_service.challenge(
                                &album.policy,
                                &write,
                                &id.to_string(),
                                response,
                            ) {
                                Err(reason) => {
                                    return Ok(
                                        json!({"accepted":false,"reason":format!("{reason:?}")}),
                                    )
                                }
                                Ok(grant) if std::mem::take(&mut self.delay) => {
                                    self.pending = Some((id, grant));
                                    return Ok(json!({"pending":true}));
                                }
                                Ok(grant)
                                    if !grant.current(&album.policy, &write, &id.to_string()) =>
                                {
                                    return Err(())
                                }
                                Ok(_) => {}
                            }
                        }
                        let accepted = match self.reviews.get(&id) {
                            Some(review) => album.approve(review)?,
                            None => false,
                        };
                        let unknown = !album.task.session_live() && matches!(
                            album.vault.restore(ID).map_err(|_| ())?.lease().write(),
                            pawko_album::handoff::Write::Submitted { .. }
                        );
                        return Ok(json!({"accepted":accepted,"unknown":unknown}));
                    }
                    _ => return Err(()),
                }
            }
        }
        Ok(json!({"ok":true}))
    }
}
#[no_mangle]
pub unsafe extern "C" fn pawko_test_album_entries(
    op: *const c_char,
    out: *mut u8,
    capacity: usize,
) -> usize {
    if op.is_null() || out.is_null() {
        return 0;
    }
    let Ok(command) = unsafe { CStr::from_ptr(op) }.to_str() else {
        return 0;
    };
    TRIAL.with(|v| {
        let Ok(mut t) = v.try_borrow_mut() else {
            return 0;
        };
        let Ok(result) = t.call(command) else {
            return 0;
        };
        let Ok(bytes) = serde_json::to_vec(&result) else {
            return 0;
        };
        if bytes.len() > capacity {
            return 0;
        }
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
        }
        bytes.len()
    })
}
