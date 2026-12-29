//! Read-only task projection. The platform provider remains locked until it can
//! authenticate an unlocked session, consent and a protected metadata index.
use std::{
    collections::{HashMap, HashSet},
    ptr,
    sync::{Mutex, OnceLock},
};
use pawko_album::{
    policy::{Policy, Scope},
    session::Evidence,
    task_view::{Access, Host, ReadPermit, ResultView, StoredTask, View},
};
use serde_json::{json, Value};

/// A trusted native discovery source. Production remains locked; isolated hosts
/// supply synthetic grants and read-only metadata bindings.
pub struct Discovery {
    pub generation: u64,
    pub tasks: Vec<Scope>,
}
pub trait Source: Send {
    fn discover(&mut self) -> Result<Discovery, Access>;
    fn open(&mut self, scope: &Scope) -> Result<Box<dyn Host + Send>, Access>;
    fn generation(&mut self) -> Result<u64, Access>;
}

struct NativeSource;
impl Source for NativeSource {
    fn discover(&mut self) -> Result<Discovery, Access> {
        Err(Access::Locked)
    }
    fn open(&mut self, _: &Scope) -> Result<Box<dyn Host + Send>, Access> {
        Err(Access::Locked)
    }
    fn generation(&mut self) -> Result<u64, Access> {
        Err(Access::Locked)
    }
}

struct TaskEntry {
    scope: Scope,
    host: Box<dyn Host + Send>,
}

struct HostRef<'a>(&'a mut (dyn Host + Send));
impl Host for HostRef<'_> {
    fn current_scope(&mut self) -> Result<Scope, Access> {
        self.0.current_scope()
    }
    fn evidence(&mut self, scope: &Scope) -> Result<Evidence, Access> {
        self.0.evidence(scope)
    }
    fn read(&mut self, permit: ReadPermit<'_>) -> Result<StoredTask, ()> {
        self.0.read(permit)
    }
}

struct Desktop {
    policy: Policy,
    source: Box<dyn Source + Send>,
    tasks: Vec<TaskEntry>,
    known: HashSet<Scope>,
}

fn access_state(access: Access) -> &'static str {
    match access {
        Access::Locked => "locked",
        Access::Denied => "denied",
        Access::Unavailable => "unavailable",
    }
}
fn result_state(result: &ResultView) -> &'static str {
    match result {
        ResultView::Locked => "locked",
        ResultView::Denied => "denied",
        ResultView::Unavailable => "unavailable",
        ResultView::Empty => "empty",
        ResultView::Present(_) => "present",
    }
}
fn snapshot_generation(discovery: u64, tasks: &[Value]) -> String {
    // Decimal, bounded generation; changes whenever the discovery epoch or any
    // projected task summary changes. Never exposes task content or a path.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut feed = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    feed(&discovery.to_be_bytes());
    for task in tasks {
        if let Ok(bytes) = serde_json::to_vec(task) {
            feed(&bytes);
        }
    }
    if hash == 0 {
        "1".into()
    } else {
        hash.to_string()
    }
}

impl Desktop {
    fn new() -> Self {
        Self {
            policy: Policy::default(),
            source: Box::new(NativeSource),
            tasks: Vec::new(),
            known: HashSet::new(),
        }
    }
    fn bind_source(&mut self, source: Box<dyn Source + Send>) {
        self.policy = Policy::default();
        self.source = source;
        self.tasks.clear();
        self.known.clear();
    }
    fn fail(&mut self, state: &str) -> Value {
        // A failed or non-present snapshot never retains old permits or views.
        self.policy = Policy::default();
        self.tasks.clear();
        self.known.clear();
        json!({"state": state})
    }
    fn read(&mut self) -> Value {
        // The caller serializes discovery, lock, revocation, storage and
        // presentation on the native UI thread.
        let discovery = match self.source.discover() {
            Ok(discovery) => discovery,
            Err(access) => return self.fail(access_state(access)),
        };
        if discovery.tasks.len() > 64 {
            return self.fail("unavailable");
        }
        let mut unique = HashSet::new();
        if !discovery.tasks.iter().all(|scope| unique.insert(scope.clone())) {
            return self.fail("unavailable");
        }
        let current: HashSet<Scope> = discovery.tasks.iter().cloned().collect();
        for removed in self.known.iter().filter(|scope| !current.contains(*scope)) {
            self.policy.revoke(removed);
        }
        let mut existing: HashMap<Scope, TaskEntry> =
            self.tasks.drain(..).map(|entry| (entry.scope.clone(), entry)).collect();
        let mut tasks = Vec::with_capacity(discovery.tasks.len());
        for scope in &discovery.tasks {
            if !self.known.contains(scope) {
                self.policy.grant(scope.clone());
            }
            let entry = match existing.remove(scope) {
                Some(entry) => entry,
                None => match self.source.open(scope) {
                    Ok(host) => TaskEntry { scope: scope.clone(), host },
                    Err(access) => return self.fail(access_state(access)),
                },
            };
            tasks.push(entry);
        }
        self.known = current;
        if tasks.is_empty() {
            self.policy = Policy::default();
            self.known.clear();
            return json!({"state": "empty", "generation": snapshot_generation(discovery.generation, &[])});
        }
        // Capture every task's authenticated epoch before reading any task.
        let mut versions = Vec::with_capacity(tasks.len());
        for task in &mut tasks {
            match task.host.evidence(&task.scope) {
                Ok(evidence)
                    if evidence.scope == task.scope
                        && evidence.checkpoint_version > 0
                        && evidence.checkpoint_version == evidence.trusted_version =>
                {
                    versions.push((
                        evidence.checkpoint_version,
                        evidence.grant_generation,
                        evidence.session_id,
                    ));
                }
                Ok(_) => return self.fail("unavailable"),
                Err(access) => return self.fail(access_state(access)),
            }
        }
        let mut present = Vec::new();
        for task in &mut tasks {
            // Bind a fresh short-lived view from the current trusted grant and
            // evidence. A legitimate checkpoint update is not a stale callback;
            // revocation during the read still fails closed in View::read.
            let view = {
                let mut host = HostRef(task.host.as_mut());
                match View::bind(&self.policy, &mut host) {
                    Ok(view) => view,
                    Err(access) => return self.fail(access_state(access)),
                }
            };
            let result = {
                let mut host = HostRef(task.host.as_mut());
                view.read(&self.policy, &mut host)
            };
            match result {
                ResultView::Present(summary) => {
                    present.push(json!({
                        "id": summary.task_id,
                        "term": summary.term,
                        "revision": summary.revision,
                        "status": summary.status,
                        "progress": summary.progress,
                        "cover": summary.cover,
                        "count": summary.count,
                    }));
                }
                ResultView::Empty => {}
                other => return self.fail(result_state(&other)),
            }
        }
        // A multi-task snapshot is atomic only if discovery and every task's
        // authenticated epoch stayed unchanged across the complete pass.
        match self.source.generation() {
            Ok(generation) if generation == discovery.generation => {}
            Ok(_) => return self.fail("unavailable"),
            Err(access) => return self.fail(access_state(access)),
        }
        for (index, task) in tasks.iter_mut().enumerate() {
            match task.host.evidence(&task.scope) {
                Ok(evidence)
                    if evidence.scope == task.scope
                        && evidence.checkpoint_version == versions[index].0
                        && evidence.grant_generation == versions[index].1
                        && evidence.session_id == versions[index].2 => {}
                Ok(_) => return self.fail("unavailable"),
                Err(access) => return self.fail(access_state(access)),
            }
        }
        if present.is_empty() {
            self.policy = Policy::default();
            self.known.clear();
            return json!({"state": "empty", "generation": snapshot_generation(discovery.generation, &[])});
        }
        let generation = snapshot_generation(discovery.generation, &present);
        self.tasks = tasks;
        json!({"state": "present", "generation": generation, "tasks": present})
    }
}

static DESKTOP: OnceLock<Mutex<Desktop>> = OnceLock::new();
fn desktop() -> &'static Mutex<Desktop> {
    DESKTOP.get_or_init(|| Mutex::new(Desktop::new()))
}
/// Synchronous, bounded JSON copied to a caller buffer; no pointer is retained.
#[no_mangle]
pub unsafe extern "C" fn pawko_desktop_task_read(out: *mut u8, capacity: usize) -> usize {
    if out.is_null() || capacity == 0 {
        return 0;
    }
    let value = desktop()
        .lock()
        .map(|mut desktop| desktop.read())
        .unwrap_or_else(|_| json!({"state": "unavailable"}));
    let Ok(bytes) = serde_json::to_vec(&value) else {
        return 0;
    };
    if bytes.len() > capacity {
        return 0;
    }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
    }
    bytes.len()
}
#[no_mangle]
pub extern "C" fn pawko_desktop_task_invalidate() {
    crate::desktop_chat::invalidate();
    if let Ok(mut desktop) = desktop().lock() {
        desktop.bind_source(Box::new(NativeSource));
    }
}

#[cfg(feature = "desktop-view-test")]
#[path = "desktop_fixture.rs"]
mod fixture;
