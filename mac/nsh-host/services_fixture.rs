//! Test build only. Trusted service catalog, host observation and dependency
//! lifecycle over the shared `discovery`/`services`/`lifecycle` contract.
//! Catalog reads never spawn, grant, install or load anything; only the explicit
//! test observation operation starts a supervised local process.
use super::*;
use pawko_album::{
    discovery::{discover, RemoteReport, Selection},
    handoff::{Error as LeaseError, Lease, Write as LeaseWrite},
    lifecycle::{AlbumLifecycle, RemoteDependency, RemoteObservation, State as LifecycleState},
    policy::{Policy, Scope},
    services::{
        built_in_album_declarations, inspect, AlbumRuntime, AlbumTicket, Availability, Capability,
        Declaration, Location, Registry, Service,
    },
    supervisor::{AlbumSupervisor, Fault, InitOutcome, IsolationState, IsolationStore, Recovery},
};
use std::{
    collections::HashSet,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    ptr,
    sync::OnceLock,
};

fn album_cap() -> Capability { Capability { name: "album.export".into(), version: 1 } }
fn auth_cap() -> Capability { Capability { name: "album.auth".into(), version: 1 } }
fn notes_cap() -> Capability { Capability { name: "album.notes".into(), version: 1 } }
fn cycle_cap() -> Capability { Capability { name: "album.cycle".into(), version: 1 } }

#[derive(Clone, PartialEq, Eq)]
enum Observed { Unobserved, Absent, Provider(String) }
struct Supervised { child: Child, package: String }

struct Catalog {
    local: Vec<Declaration>,
    remote: Vec<RemoteReport>,
    selection: Option<Selection>,
    selection_map: HashMap<Capability, String>,
    observation: Observed,
    observation_mode: &'static str,
    supervisor: Option<Supervised>,
    epoch: u64,
    publish: u64,
    view: String,
    last_generation: u64,
    last_ids: Vec<String>,
    hook_change: bool,
    reads: u64,
    spawns: u64,
    stops: u64,
    dep_registered: bool,
    optional_registered: bool,
    // P02: dependency lifecycle over real `Registry`/`AlbumLifecycle` calls.
    policy: Policy,
    scope: Scope,
    main_registry: Registry,
    main_bindings: HashMap<Capability, String>,
    main_active: HashSet<Capability>,
    main: AlbumLifecycle,
    compact: AlbumLifecycle,
    cycle: AlbumLifecycle,
    remote_registry: Registry,
    remote_bindings: HashMap<Capability, String>,
    remote_active: HashSet<Capability>,
    remote_lifecycle: AlbumLifecycle,
    p10: Option<P10>,
}
impl Drop for Catalog {
    fn drop(&mut self) {
        if let Some(mut supervised) = self.supervisor.take() {
            let _ = supervised.child.kill();
            let _ = supervised.child.wait();
        }
    }
}

fn decl_eq(left: &Declaration, right: &Declaration) -> bool {
    left.service.package == right.service.package
        && left.service.capability == right.service.capability
        && left.service.required == right.service.required
        && left.service.optional == right.service.optional
        && left.package_version == right.package_version
        && left.source == right.source
        && left.location == right.location
        && left.enabled == right.enabled
        && left.compatible == right.compatible
}
fn deps(list: &[Capability]) -> Value {
    Value::Array(list.iter().map(|cap| json!({"name": cap.name, "version": cap.version})).collect())
}
fn availability_key(value: &Availability) -> &'static str {
    match value {
        Availability::Available => "available",
        Availability::Disabled => "disabled",
        Availability::Incompatible => "incompatible",
        Availability::Remote => "remote",
    }
}
fn life_label(state: &LifecycleState) -> (&'static str, String) {
    match state {
        LifecycleState::Inactive => ("inactive", "未启动".into()),
        LifecycleState::WaitingLocal(cap) => ("waiting_local", format!("等待本机依赖 {}@{}", cap.name, cap.version)),
        LifecycleState::Cycle(cap) => ("cycle", format!("依赖成环 {}@{}", cap.name, cap.version)),
        LifecycleState::WaitingRemote(dep) => {
            let observed = match &dep.observed {
                RemoteObservation::Unknown => "unknown",
                RemoteObservation::Offline => "offline",
                RemoteObservation::Online => "online",
            };
            ("waiting_remote", format!("等待远端依赖 {}:{}@{}（{}）", dep.device, dep.capability.name, dep.capability.version, observed))
        }
        LifecycleState::Denied => ("denied", "已拒绝".into()),
        LifecycleState::Running => ("running", "运行中".into()),
    }
}
fn life_item(id: &str, package: &str, state: &LifecycleState, starts: u64) -> Value {
    let (key, label) = life_label(state);
    json!({"id": id, "package": package, "state": key, "state_label": label, "starts": starts})
}

// P10: persistent fault isolation, real supervised child crash and recovery.
// Built over the shared `supervisor`/`handoff`/`services` contract. The store
// directory is private under the isolated test TMPDIR and persists across
// fresh processes; personal data files are never modified by isolation logic.
const P10_PERSONAL: &str = "{\"note\":\"合成个人数据\",\"version\":1}\n";
const P10_PEER: &str = "{\"note\":\"无关任务合成数据\",\"version\":1}\n";
const P10_PNG: &[u8] = b"\x89PNG\r\n\x1a\nfixture";
const P10_OPERATION: &str = "export";

fn p10_dir() -> PathBuf { std::env::temp_dir().join("pawko-service-p10") }
fn p10_digest() -> String { "a".repeat(43) }
fn p10_fault_label(fault: &Fault) -> (&'static str, &'static str) {
    match fault {
        Fault::ProcessExited => ("process_exited", "进程退出"),
        Fault::RestartFailed => ("restart_failed", "重启失败"),
        Fault::InitUncertain => ("init_uncertain", "初始化不确定"),
        Fault::WaitUncertain => ("wait_uncertain", "等待不确定"),
        Fault::DisabledByUser => ("disabled_by_user", "用户停用"),
    }
}
fn p10_layout(html: &[u8]) -> &'static str {
    let text = String::from_utf8_lossy(html);
    if text.contains("<figcaption>") { "画册" } else if text.contains("<small>") { "紧凑" } else { "未知" }
}
fn p10_ensure_dir(path: &Path) -> Result<(), ()> {
    use std::os::unix::fs::MetadataExt;
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.file_type().is_dir() || meta.mode() & 0o777 != 0o700 { return Err(()); }
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut builder = std::fs::DirBuilder::new();
            builder.mode(0o700);
            builder.create(path).map_err(|_| ())
        }
        Err(_) => Err(()),
    }
}
fn p10_atomic_write(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), ()> {
    use std::io::Write;
    let tmp = dir.join(format!("{}.tmp", name));
    let _ = std::fs::remove_file(&tmp);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp).map_err(|_| ())?;
    file.write_all(bytes).map_err(|_| ())?;
    file.sync_all().map_err(|_| ())?;
    std::fs::rename(&tmp, dir.join(name)).map_err(|_| ())?;
    std::fs::File::open(dir).and_then(|handle| handle.sync_all()).map_err(|_| ())
}
fn p10_spawn_crash(flag: &Path, code: &Path) -> Result<Child, ()> {
    let script = "n=0; while [ ! -f \"$1\" ] && [ \"$n\" -lt 200 ]; do sleep 0.05; n=$((n+1)); done; printf 73 > \"$2\"; exit 73";
    Command::new("/bin/sh").arg("-c").arg(script).arg("sh").arg(flag).arg(code)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| ())
}
pub(crate) fn p10_spawn_live() -> Result<Child, ()> {
    Command::new("/bin/sleep").arg("30").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| ())
}

pub(crate) struct FileStore { pub(crate) dir: PathBuf }
impl IsolationStore for FileStore {
    fn load(&mut self) -> Result<Option<IsolationState>, ()> {
        match std::fs::read(self.dir.join("state.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| ()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(()),
        }
    }
    fn save(&mut self, state: &IsolationState) -> Result<(), ()> {
        let bytes = serde_json::to_vec(state).map_err(|_| ())?;
        p10_atomic_write(&self.dir, "state.json", &bytes)
    }
}

#[derive(Default)]
struct P10Meta { starts: u64, fallbacks: u64, restores: u64, spawns: u64, stops: u64, crash_seq: u32, last_exit: Option<i32> }
fn p10_load_meta(dir: &Path) -> P10Meta {
    let mut meta = P10Meta::default();
    if let Ok(bytes) = std::fs::read(dir.join("meta.json")) {
        if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
            meta.starts = value.get("starts").and_then(Value::as_u64).unwrap_or(0);
            meta.fallbacks = value.get("fallbacks").and_then(Value::as_u64).unwrap_or(0);
            meta.restores = value.get("restores").and_then(Value::as_u64).unwrap_or(0);
            meta.spawns = value.get("spawns").and_then(Value::as_u64).unwrap_or(0);
            meta.stops = value.get("stops").and_then(Value::as_u64).unwrap_or(0);
            meta.crash_seq = value.get("crash_seq").and_then(Value::as_u64).unwrap_or(0) as u32;
            meta.last_exit = value.get("exit").and_then(Value::as_i64).map(|code| code as i32);
        }
    }
    meta
}
fn p10_save_meta(dir: &Path, meta: &P10Meta) -> Result<(), ()> {
    let value = json!({
        "starts": meta.starts, "fallbacks": meta.fallbacks, "restores": meta.restores,
        "spawns": meta.spawns, "stops": meta.stops, "crash_seq": meta.crash_seq, "exit": meta.last_exit,
    });
    p10_atomic_write(dir, "meta.json", &serde_json::to_vec(&value).map_err(|_| ())?)
}

struct P10 {
    dir: PathBuf,
    store: FileStore,
    policy: Policy,
    scope: Scope,
    supervisor: Option<AlbumSupervisor>,
    lease: Lease,
    lease_token: String,
    lease_resubmit: String,
    peer_runtime: AlbumRuntime,
    peer_ticket: Option<AlbumTicket>,
    service_runtime: AlbumRuntime,
    service_ticket: Option<AlbumTicket>,
    stale_ticket: Option<AlbumTicket>,
    listener_id: u64,
    callbacks_before: u64,
    callbacks_after: u64,
    ticket_before: bool,
    ticket_after: bool,
    callback_before: bool,
    callback_after: bool,
    last_recovery: String,
    last_attempts: Vec<String>,
    gate: String,
    meta: P10Meta,
}
impl Drop for P10 {
    fn drop(&mut self) {
        if let Some(supervisor) = self.supervisor.as_mut() {
            if let Some(mut child) = supervisor.take_blocked_child() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}
impl P10 {
    fn scopes() -> (Scope, Scope) {
        let scope = Scope { user: "fixture-user".into(), device: "fixture-device".into(), page: "album".into(), action: "album.read".into(), task: "p10-task".into(), resource: "synthetic-album".into() };
        let peer_scope = Scope { task: "p10-peer".into(), resource: "synthetic-album-peer".into(), ..scope.clone() };
        (scope, peer_scope)
    }
    fn setup() -> Result<Self, ()> {
        let dir = p10_dir();
        p10_ensure_dir(&dir)?;
        if dir.join("state.json").exists() { return Err(()); }
        p10_atomic_write(&dir, "personal.json", P10_PERSONAL.as_bytes())?;
        p10_atomic_write(&dir, "peer.json", P10_PEER.as_bytes())?;
        let (scope, peer_scope) = Self::scopes();
        let mut policy = Policy::default();
        if !policy.grant(scope.clone()) || !policy.grant(peer_scope.clone()) { return Err(()); }
        let flag = dir.join("crash-1.flag");
        let code = dir.join("crash-1.txt");
        let child = p10_spawn_crash(&flag, &code)?;
        let mut store = FileStore { dir: dir.clone() };
        let supervisor = match AlbumSupervisor::new(&policy, scope.clone(), "画册", child, &mut store) {
            Ok(supervisor) => supervisor,
            Err(mut child) => { let _ = child.kill(); let _ = child.wait(); return Err(()); }
        };
        let mut service_runtime = AlbumRuntime::new().ok_or(())?;
        let service_ticket = service_runtime.activate("画册", &policy, &scope).ok_or(())?;
        let listener_id = 77;
        if !service_runtime.listen(&service_ticket, &policy, listener_id) { return Err(()); }
        let mut called = false;
        if !service_runtime.dispatch(&service_ticket, &policy, listener_id, || { called = true; }) || !called { return Err(()); }
        let ticket_before = service_runtime.current(&service_ticket, &policy);
        if !ticket_before || service_runtime.render(&service_ticket, &policy, &[P10_PNG], 1).is_err() { return Err(()); }
        let mut peer_runtime = AlbumRuntime::new().ok_or(())?;
        let peer_ticket = peer_runtime.activate("画册", &policy, &peer_scope).ok_or(())?;
        if peer_runtime.render(&peer_ticket, &policy, &[P10_PNG], 1).is_err() { return Err(()); }
        let mut lease = Lease::new("p10-task".into(), "画册".into(), "round-robin".into()).map_err(|_| ())?;
        let token = lease.token();
        lease.submit(&token, P10_OPERATION.into(), p10_digest()).map_err(|_| ())?;
        p10_atomic_write(&dir, "task-lease.json", serde_json::to_string(&lease).map_err(|_| ())?.as_bytes())?;
        let meta = P10Meta { starts: 1, fallbacks: 0, restores: 0, spawns: 1, stops: 0, crash_seq: 1, last_exit: None };
        p10_save_meta(&dir, &meta)?;
        Ok(Self {
            dir, store, policy, scope, supervisor: Some(supervisor), lease,
            lease_token: "有效".into(), lease_resubmit: "未测试".into(),
            peer_runtime, peer_ticket: Some(peer_ticket), service_runtime, service_ticket: Some(service_ticket), stale_ticket: None,
            listener_id, callbacks_before: 1, callbacks_after: 1,
            ticket_before: true, ticket_after: true, callback_before: true, callback_after: true,
            last_recovery: "运行中".into(), last_attempts: Vec::new(), gate: "无".into(), meta,
        })
    }
    fn restore() -> Result<Self, ()> {
        let dir = p10_dir();
        p10_ensure_dir(&dir)?;
        let (scope, peer_scope) = Self::scopes();
        let mut policy = Policy::default();
        if !policy.grant(peer_scope.clone()) { return Err(()); }
        let mut store = FileStore { dir: dir.clone() };
        let supervisor = AlbumSupervisor::restore(scope.clone(), &mut store)?;
        let lease_bytes = std::fs::read(dir.join("task-lease.json")).map_err(|_| ())?;
        let mut lease: Lease = serde_json::from_slice(&lease_bytes).map_err(|_| ())?;
        if !matches!(lease.write(), LeaseWrite::Submitted { .. }) { return Err(()); }
        let old_token = lease.token();
        lease.switch_agent("画册-restarted".into()).map_err(|_| ())?;
        let new_token = lease.token();
        if lease.submit(&old_token, P10_OPERATION.into(), p10_digest()) != Err(LeaseError::Stale) { return Err(()); }
        if lease.submit(&new_token, P10_OPERATION.into(), p10_digest()) != Err(LeaseError::Pending) { return Err(()); }
        if !matches!(lease.write(), LeaseWrite::Submitted { .. }) { return Err(()); }
        p10_atomic_write(&dir, "task-lease.json", serde_json::to_string(&lease).map_err(|_| ())?.as_bytes())?;
        let mut peer_runtime = AlbumRuntime::new().ok_or(())?;
        let peer_ticket = peer_runtime.activate("画册", &policy, &peer_scope).ok_or(())?;
        if peer_runtime.render(&peer_ticket, &policy, &[P10_PNG], 1).is_err() { return Err(()); }
        let service_runtime = AlbumRuntime::new().ok_or(())?;
        let mut meta = p10_load_meta(&dir);
        meta.restores += 1;
        p10_save_meta(&dir, &meta)?;
        Ok(Self {
            dir, store, policy, scope, supervisor: Some(supervisor), lease,
            lease_token: "Stale（已拒绝）".into(), lease_resubmit: "Pending（不重派）".into(),
            peer_runtime, peer_ticket: Some(peer_ticket), service_runtime, service_ticket: None, stale_ticket: None,
            listener_id: 77, callbacks_before: 0, callbacks_after: 0,
            ticket_before: false, ticket_after: false, callback_before: false, callback_after: false,
            last_recovery: "重开待确认".into(), last_attempts: Vec::new(), gate: "需确认旧进程已停止".into(), meta,
        })
    }
    fn effective(&self) -> &'static str {
        match self.supervisor.as_ref().map(|supervisor| supervisor.render(&self.policy, &[P10_PNG], 1)) {
            Some(Ok(html)) => p10_layout(&html),
            _ => "无",
        }
    }
    fn personal_label(&self) -> &'static str {
        if std::fs::read(self.dir.join("personal.json")).ok().as_deref() == Some(P10_PERSONAL.as_bytes()) { "完整" } else { "已变更" }
    }
    fn peer_label(&self) -> &'static str {
        match &self.peer_ticket {
            Some(ticket) if self.peer_runtime.render(ticket, &self.policy, &[P10_PNG], 1).is_ok() => "运行中",
            _ => "已停止",
        }
    }
    fn isolation_json(&self) -> Result<Value, ()> {
        let supervisor = self.supervisor.as_ref().ok_or(())?;
        let state = supervisor.state();
        let mut faults = Vec::new();
        let mut labels = Vec::new();
        for (package, fault) in state.faults() {
            let (kind, label) = p10_fault_label(fault);
            faults.push(json!({"package": package, "kind": kind, "label": label}));
            labels.push(format!("{}：{}（已隔离）", package, label));
        }
        let decisions_label = if labels.is_empty() { "无".to_string() } else { labels.join("；") };
        let effective = self.effective();
        let observation = if effective == "无" { "宿主健康检查" } else { "受监管本机进程" };
        let pending_label = match self.lease.write() {
            LeaseWrite::Submitted { .. } => "已提交待确认（未重派）",
            LeaseWrite::Ready => "就绪",
            LeaseWrite::Verified { .. } => "已核验",
        };
        let service_ticket_label = if !self.ticket_before { "未激活" } else if self.ticket_after { "有效" } else { "已失效" };
        let old_callback_label = if !self.callback_before { "未注册" } else if self.callback_after { "已接受" } else { "已拒绝" };
        let attempts_label = if self.last_attempts.is_empty() { "无".to_string() } else { self.last_attempts.join("、") };
        Ok(json!({
            "selected": state.selected(),
            "effective": effective,
            "blocked": supervisor.blocked(),
            "gate_label": self.gate,
            "revision": state.revision(),
            "faults": faults,
            "decisions_label": decisions_label,
            "observation": observation,
            "recovery_label": self.last_recovery,
            "attempts_label": attempts_label,
            "exit_label": self.meta.last_exit.map(|code| code.to_string()).unwrap_or_else(|| "无".to_string()),
            "pending_task": "p10-task",
            "pending_label": pending_label,
            "lease_token_label": self.lease_token,
            "lease_resubmit_label": self.lease_resubmit,
            "service_ticket_label": service_ticket_label,
            "old_callback_label": old_callback_label,
            "callback_count": self.callbacks_after,
            "peer_label": self.peer_label(),
            "personal_label": self.personal_label(),
            "authorized": self.policy.authorize(&self.scope).is_some(),
            "starts": self.meta.starts,
            "fallbacks": self.meta.fallbacks,
            "restores": self.meta.restores,
            "spawns": self.meta.spawns,
            "stops": self.meta.stops,
        }))
    }
    fn crash_child(&mut self) -> Result<(), ()> {
        let name = format!("crash-{}.flag", self.meta.crash_seq);
        p10_atomic_write(&self.dir, &name, b"go")
    }
    fn invalidate_service_ticket(&mut self) -> Result<(), ()> {
        if let Some(ticket) = self.service_ticket.take() {
            self.service_runtime.disable();
            let current = self.service_runtime.current(&ticket, &self.policy);
            let rendered = self.service_runtime.render(&ticket, &self.policy, &[P10_PNG], 1).is_ok();
            let mut called = false;
            let dispatched = self.service_runtime.dispatch(&ticket, &self.policy, self.listener_id, || { called = true; });
            if current || rendered || dispatched || called { return Err(()); }
            self.ticket_after = false;
            self.callback_after = false;
            self.stale_ticket = Some(ticket);
        }
        Ok(())
    }
    fn activate_new_service_ticket(&mut self) -> Result<(), ()> {
        let old = self.stale_ticket.take().or_else(|| self.service_ticket.take());
        let new_ticket = self.service_runtime.activate("画册", &self.policy, &self.scope).ok_or(())?;
        if let Some(old) = old {
            let current = self.service_runtime.current(&old, &self.policy);
            let rendered = self.service_runtime.render(&old, &self.policy, &[P10_PNG], 1).is_ok();
            let mut called = false;
            let dispatched = self.service_runtime.dispatch(&old, &self.policy, self.listener_id, || { called = true; });
            if current || rendered || dispatched || called { return Err(()); }
            self.ticket_after = false;
            self.callback_after = false;
        } else {
            if !self.service_runtime.listen(&new_ticket, &self.policy, self.listener_id) { return Err(()); }
            let mut called = false;
            if !self.service_runtime.dispatch(&new_ticket, &self.policy, self.listener_id, || { called = true; }) || !called { return Err(()); }
            self.callbacks_before += 1;
            self.callbacks_after += 1;
            self.ticket_before = true;
            self.ticket_after = true;
            self.callback_before = true;
            self.callback_after = true;
        }
        if self.service_runtime.render(&new_ticket, &self.policy, &[P10_PNG], 1).is_err() { return Err(()); }
        self.service_ticket = Some(new_ticket);
        Ok(())
    }
    fn poll(&mut self) -> Result<(), ()> {
        let mut attempts: Vec<String> = Vec::new();
        let mut spawned = 0u64;
        let outcome = {
            let supervisor = self.supervisor.as_mut().ok_or(())?;
            supervisor.poll_and_recover(&self.policy, &mut self.store, |name| {
                attempts.push(name.to_string());
                if name == "画册" { InitOutcome::Failed }
                else if name == "紧凑" {
                    match p10_spawn_live() { Ok(child) => { spawned += 1; InitOutcome::Ready(Some(child)) }, Err(_) => InitOutcome::Failed }
                } else { InitOutcome::Failed }
            })
        };
        if attempts.is_empty() { return Ok(()); }
        self.meta.spawns += spawned;
        self.last_attempts = attempts;
        self.last_recovery = match &outcome {
            Recovery::Recovered(name) => {
                self.meta.starts += 1;
                if name != "画册" { self.meta.fallbacks += 1; format!("已回退到 {}", name) } else { format!("已恢复到 {}", name) }
            }
            _ => "已阻断（无回退）".to_string(),
        };
        self.gate = if matches!(outcome, Recovery::Recovered(_)) { "无".into() } else { "隔离中（无回退）".into() };
        self.invalidate_service_ticket()?;
        let code_name = format!("crash-{}.txt", self.meta.crash_seq);
        if let Ok(bytes) = std::fs::read(self.dir.join(&code_name)) {
            if String::from_utf8_lossy(&bytes).trim() == "73" { self.meta.last_exit = Some(73); }
        }
        let token = self.lease.token();
        if self.lease.submit(&token, P10_OPERATION.into(), p10_digest()) != Err(LeaseError::Pending) { return Err(()); }
        if !matches!(self.lease.write(), LeaseWrite::Submitted { .. }) { return Err(()); }
        self.lease_resubmit = "Pending（不重派）".into();
        p10_save_meta(&self.dir, &self.meta)
    }
    fn disable_compact(&mut self) -> Result<(), ()> {
        let mut child = {
            let supervisor = self.supervisor.as_mut().ok_or(())?;
            supervisor.begin_disable("紧凑", &mut self.store).map_err(|_| ())?
        };
        let _ = child.kill();
        let _ = child.wait();
        self.meta.stops += 1;
        {
            let supervisor = self.supervisor.as_mut().ok_or(())?;
            supervisor.acknowledge_stopped(&mut self.store).map_err(|_| ())?;
        }
        self.last_recovery = "已停用 紧凑".into();
        self.last_attempts.clear();
        self.gate = "无".into();
        p10_save_meta(&self.dir, &self.meta)
    }
    fn ack(&mut self) -> Result<(), ()> {
        {
            let supervisor = self.supervisor.as_mut().ok_or(())?;
            supervisor.acknowledge_stopped(&mut self.store).map_err(|_| ())?;
        }
        self.last_recovery = "已确认旧进程停止".into();
        self.last_attempts.clear();
        self.gate = "无".into();
        Ok(())
    }
    fn enable(&mut self, package: &str) -> Result<(), ()> {
        let supervisor = self.supervisor.as_mut().ok_or(())?;
        supervisor.enable(package, &mut self.store).map_err(|_| ())?;
        self.gate = "无".into();
        Ok(())
    }
    fn grant(&mut self) -> Result<(), ()> {
        if self.policy.authorize(&self.scope).is_none() {
            if !self.policy.grant(self.scope.clone()) { return Err(()); }
            let ticket = self.service_runtime.activate("画册", &self.policy, &self.scope).ok_or(())?;
            if !self.service_runtime.listen(&ticket, &self.policy, self.listener_id) { return Err(()); }
            let mut called = false;
            if !self.service_runtime.dispatch(&ticket, &self.policy, self.listener_id, || { called = true; }) || !called { return Err(()); }
            self.callbacks_before += 1;
            self.callbacks_after += 1;
            self.ticket_before = self.service_runtime.current(&ticket, &self.policy);
            self.ticket_after = self.ticket_before;
            self.callback_before = true;
            self.callback_after = true;
            if !self.ticket_before || self.service_runtime.render(&ticket, &self.policy, &[P10_PNG], 1).is_err() { return Err(()); }
            self.service_ticket = Some(ticket);
        }
        self.gate = "无".into();
        Ok(())
    }
    fn revoke(&mut self) -> Result<(), ()> {
        self.policy.revoke(&self.scope);
        self.gate = "需授权".into();
        Ok(())
    }
    fn start(&mut self, fail: bool) -> Result<(), ()> {
        let next_seq = self.meta.crash_seq + 1;
        let dir = self.dir.clone();
        let mut spawned = false;
        let mut init_called = false;
        let (pre_blocked, pre_quarantined, pre_authorized) = {
            let supervisor = self.supervisor.as_ref().ok_or(())?;
            (supervisor.blocked(), supervisor.quarantined("画册"), self.policy.authorize(&self.scope).is_some())
        };
        let outcome = {
            let supervisor = self.supervisor.as_mut().ok_or(())?;
            supervisor.start(&self.policy, "画册", &mut self.store, |name| {
                init_called = true;
                if fail || name != "画册" { return InitOutcome::Failed; }
                let flag = dir.join(format!("crash-{}.flag", next_seq));
                let code = dir.join(format!("crash-{}.txt", next_seq));
                match p10_spawn_crash(&flag, &code) { Ok(child) => { spawned = true; InitOutcome::Ready(Some(child)) }, Err(_) => InitOutcome::Failed }
            })
        };
        self.last_attempts = if init_called { vec!["画册".to_string()] } else { Vec::new() };
        if init_called {
            if let Recovery::Recovered(name) = &outcome {
                self.meta.starts += 1;
                if spawned { self.meta.spawns += 1; self.meta.crash_seq = next_seq; }
                self.last_recovery = format!("已恢复到 {}", name);
                self.gate = "无".into();
                self.activate_new_service_ticket()?;
            } else {
                self.last_recovery = "已阻断（无回退）".into();
                self.gate = "隔离中（无回退）".into();
                self.invalidate_service_ticket()?;
            }
        } else {
            self.last_recovery = "启动被阻断".into();
            self.gate = if pre_blocked { "需确认旧进程已停止".into() }
                else if pre_quarantined { "需显式启用".into() }
                else if !pre_authorized { "需授权".into() }
                else { "已阻断".into() };
        }
        p10_save_meta(&self.dir, &self.meta)
    }
}

impl Catalog {
    fn new() -> Option<Self> {
        let album = album_cap();
        let auth = auth_cap();
        let notes = notes_cap();
        let cycle = cycle_cap();
        let builtins = built_in_album_declarations();
        if builtins.len() != 2 || builtins[0].service.package != "画册" || builtins[1].service.package != "紧凑" {
            return None;
        }
        // Local profiles: an enabled selected built-in with declared dependencies,
        // and a user-disabled built-in. Remote profiles live on distinct devices
        // and are never local installations.
        let mut album_decl = builtins[0].clone();
        album_decl.service.required = vec![auth.clone()];
        album_decl.service.optional = vec![notes.clone()];
        let mut compact_decl = builtins[1].clone();
        compact_decl.enabled = false;
        let local = vec![album_decl.clone(), compact_decl];
        let mut remote_album = album_decl.clone();
        remote_album.location = Location::Remote("remote-mac".into());
        let mut remote_compact = builtins[1].clone();
        remote_compact.compatible = false;
        remote_compact.location = Location::Remote("legacy-platform".into());
        let remote = vec![
            RemoteReport {
                device: "remote-mac".into(),
                services: vec![remote_album],
                observed: HashMap::from([(album.clone(), "画册".to_string())]),
            },
            RemoteReport {
                device: "legacy-platform".into(),
                services: vec![remote_compact],
                observed: HashMap::new(),
            },
        ];
        let selection = Some(Selection { capability: album.clone(), package: "画册".into(), location: Location::Local });
        let selection_map = HashMap::from([(album.clone(), "画册".to_string())]);

        // P02 fixtures. `policy` holds one synthetic album.read scope grant for
        // the lifecycle demo; catalog reads never touch or extend it.
        let scope = Scope {
            user: "fixture-user".into(),
            device: "fixture-device".into(),
            page: "album".into(),
            action: "album.read".into(),
            task: "services-fixture".into(),
            resource: "synthetic-album".into(),
        };
        let mut policy = Policy::default();
        if !policy.grant(scope.clone()) { return None; }

        let mut main_registry = Registry::default();
        main_registry.register(Service { package: "画册".into(), capability: album.clone(), required: vec![auth.clone()], optional: vec![notes.clone()] }).ok()?;
        main_registry.register(Service { package: "notes-provider".into(), capability: notes.clone(), required: vec![], optional: vec![] }).ok()?;
        let main_bindings = HashMap::from([
            (album.clone(), "画册".to_string()),
            (auth.clone(), "auth-provider".to_string()),
            (notes.clone(), "notes-provider".to_string()),
        ]);
        let main_active = HashSet::new();
        let mut main = AlbumLifecycle::new("画册", album.clone(), vec![])?;
        main.refresh(&main_registry, &main_bindings, &main_active, &policy, &scope);

        let mut compact_registry = Registry::default();
        compact_registry.register(Service { package: "紧凑".into(), capability: album.clone(), required: vec![], optional: vec![] }).ok()?;
        let compact_bindings = HashMap::from([(album.clone(), "紧凑".to_string())]);
        let compact_active = HashSet::new();
        let mut compact = AlbumLifecycle::new("紧凑", album.clone(), vec![])?;
        compact.refresh(&compact_registry, &compact_bindings, &compact_active, &policy, &scope);

        let mut cycle_registry = Registry::default();
        cycle_registry.register(Service { package: "画册".into(), capability: album.clone(), required: vec![cycle.clone()], optional: vec![] }).ok()?;
        cycle_registry.register(Service { package: "cycle-provider".into(), capability: cycle.clone(), required: vec![album.clone()], optional: vec![] }).ok()?;
        let cycle_bindings = HashMap::from([
            (album.clone(), "画册".to_string()),
            (cycle.clone(), "cycle-provider".to_string()),
        ]);
        let cycle_active = HashSet::new();
        let mut cycle_life = AlbumLifecycle::new("画册", album.clone(), vec![])?;
        cycle_life.refresh(&cycle_registry, &cycle_bindings, &cycle_active, &policy, &scope);

        let mut remote_registry = Registry::default();
        remote_registry.register(Service { package: "紧凑".into(), capability: album.clone(), required: vec![], optional: vec![] }).ok()?;
        let remote_bindings = HashMap::from([(album.clone(), "紧凑".to_string())]);
        let remote_active = HashSet::new();
        let mut remote_lifecycle = AlbumLifecycle::new(
            "紧凑",
            album.clone(),
            vec![RemoteDependency { device: "remote-mac".into(), capability: album.clone(), observed: RemoteObservation::Unknown }],
        )?;
        remote_lifecycle.refresh(&remote_registry, &remote_bindings, &remote_active, &policy, &scope);

        Some(Self {
            local,
            remote,
            selection,
            selection_map,
            observation: Observed::Unobserved,
            observation_mode: "unobserved",
            supervisor: None,
            epoch: 1,
            publish: 0,
            view: String::new(),
            last_generation: 0,
            last_ids: Vec::new(),
            hook_change: false,
            reads: 0,
            spawns: 0,
            stops: 0,
            dep_registered: false,
            optional_registered: true,
            policy,
            scope,
            main_registry,
            main_bindings,
            main_active,
            main,
            compact,
            cycle: cycle_life,
            remote_registry,
            remote_bindings,
            remote_active,
            remote_lifecycle,
            p10: None,
        })
    }
    fn local_observed(&self) -> HashMap<Capability, String> {
        let album = album_cap();
        match &self.observation {
            Observed::Unobserved => HashMap::new(),
            Observed::Absent => HashMap::from([(album, String::new())]),
            Observed::Provider(package) => HashMap::from([(album, package.clone())]),
        }
    }
    fn stats(&self) -> Value {
        json!({
            "spawns": self.spawns,
            "stops": self.stops,
            "grants": 0,
            "installs": 0,
            "dynamic_loads": 0,
            "reads": self.reads,
            "lifecycle_grants": 1,
        })
    }
    fn observation_label(&self) -> &'static str {
        match self.observation_mode {
            "unobserved" => "未观测",
            "health-check" => "宿主健康检查",
            _ => "受监管本机进程",
        }
    }
    fn poll_supervisor(&mut self) {
        let exited = match self.supervisor.as_mut() {
            Some(supervised) => match supervised.child.try_wait() {
                Ok(None) => false,
                Ok(Some(_)) | Err(_) => true,
            },
            None => return,
        };
        if exited {
            self.supervisor = None;
            self.observation = Observed::Absent;
            self.observation_mode = "health-check";
            self.epoch = self.epoch.saturating_add(1);
        }
    }
    fn shift_observation(&mut self) {
        // Deterministic mid-read observation change used by the rejection test.
        if let Some(mut supervised) = self.supervisor.take() {
            let _ = supervised.child.kill();
            let _ = supervised.child.wait();
            self.stops += 1;
            self.observation = Observed::Absent;
        } else {
            self.observation = match &self.observation {
                Observed::Unobserved => Observed::Absent,
                Observed::Absent => Observed::Provider("画册".into()),
                Observed::Provider(_) => Observed::Absent,
            };
        }
        self.observation_mode = "health-check";
        self.epoch = self.epoch.saturating_add(1);
    }
    fn build_entries(&self) -> Result<Vec<(String, Value)>, ()> {
        let observed = self.local_observed();
        let discovered = discover(&self.local, &observed, &self.remote, self.selection.as_ref()).map_err(|_| ())?;
        let mut all: Vec<Declaration> = self.local.clone();
        for report in &self.remote { all.extend(report.services.iter().cloned()); }
        let statuses = inspect(&all, &self.selection_map, &observed);
        if statuses.len() != all.len() || discovered.len() != all.len() { return Err(()); }
        let mut rows: Vec<(String, Value)> = Vec::with_capacity(discovered.len());
        for (index, entry) in discovered.iter().enumerate() {
            let status = &statuses[index];
            if !decl_eq(&entry.declaration, &status.declaration) || !decl_eq(&entry.declaration, &all[index]) { return Err(()); }
            let local = matches!(entry.declaration.location, Location::Local);
            if entry.installed_locally != local { return Err(()); }
            // Location-aware selection/actual comes from `discover`; `inspect`
            // supplies availability and must agree for local entries.
            if local && status.effective != entry.actual { return Err(()); }
            let (device, location_kind, location) = match &entry.declaration.location {
                Location::Local => (String::new(), "local", "本机".to_string()),
                Location::Remote(device) if !device.is_empty() => (device.clone(), "remote", format!("远端 {}", device)),
                _ => return Err(()),
            };
            let id = if local {
                format!("local:{}", entry.declaration.service.package)
            } else {
                format!("remote:{}:{}", device, entry.declaration.service.package)
            };
            if rows.iter().any(|(existing, _)| existing == &id) { return Err(()); }
            let label = if local {
                format!("{}（本机）", entry.declaration.service.package)
            } else {
                format!("{}（远端 {}）", entry.declaration.service.package, device)
            };
            let (status_key, status_label) = match &status.availability {
                Availability::Disabled => ("disabled", "已停用"),
                Availability::Incompatible => ("incompatible", "平台不兼容"),
                Availability::Remote => ("remote_only", "仅远端可用"),
                Availability::Available => match (entry.selected, entry.actual) {
                    (true, None) => ("unobserved", "未观测"),
                    (true, Some(false)) => ("selected_not_running", "已选未运行"),
                    (true, Some(true)) => ("observed_effective", "已观测生效"),
                    (false, None) => ("unobserved", "未观测"),
                    (false, Some(true)) => ("observed_effective", "已观测生效"),
                    (false, Some(false)) => ("observed_ineffective", "已观测未生效"),
                },
            };
            let observation = if local {
                match entry.actual {
                    None => "未观测",
                    Some(true) => "受监管本机进程",
                    Some(false) => "受监管进程未生效",
                }
            } else {
                match entry.actual {
                    None => "远端未观测",
                    Some(true) => "远端主机报告已生效",
                    Some(false) => "远端主机报告未生效",
                }
            };
            let value = json!({
                "id": id.clone(),
                "label": label,
                "package": entry.declaration.service.package.clone(),
                "capability": entry.declaration.service.capability.name.clone(),
                "interface": entry.declaration.service.capability.version,
                "package_version": entry.declaration.package_version.clone(),
                "source": entry.declaration.source.clone(),
                "location": location,
                "location_kind": location_kind,
                "device": device,
                "installed_locally": entry.installed_locally,
                "enabled": entry.declaration.enabled,
                "compatible": entry.declaration.compatible,
                "availability": availability_key(&status.availability),
                "required": deps(&entry.declaration.service.required),
                "optional": deps(&entry.declaration.service.optional),
                "selected": entry.selected,
                "actual": entry.actual,
                "status": status_key,
                "status_label": status_label,
                "observation": observation,
            });
            rows.push((id, value));
        }
        Ok(rows)
    }
    fn lifecycle_json(&self) -> Value {
        Value::Array(vec![
            life_item("画册依赖", "画册", self.main.state(), self.main.starts()),
            life_item("紧凑独立", "紧凑", self.compact.state(), self.compact.starts()),
            life_item("画册循环", "画册", self.cycle.state(), self.cycle.starts()),
            life_item("紧凑远端", "紧凑", self.remote_lifecycle.state(), self.remote_lifecycle.starts()),
        ])
    }
    fn snapshot_value(&mut self) -> Value {
        self.poll_supervisor();
        self.reads = self.reads.saturating_add(1);
        self.publish = self.publish.saturating_add(1);
        let generation = self.publish;
        let epoch = self.epoch;
        let built = self.build_entries();
        // A deterministic test hook changes observation after the pass begins
        // and before publication, so the whole snapshot must be rejected.
        if self.hook_change {
            self.hook_change = false;
            self.shift_observation();
        }
        let unavailable = |catalog: &Self| json!({
            "state": "unavailable",
            "generation": generation.to_string(),
            "stats": catalog.stats(),
        });
        if self.epoch != epoch { self.last_generation = generation; self.last_ids.clear(); return unavailable(self); }
        let rows = match built { Ok(rows) if !rows.is_empty() => rows, _ => { self.last_generation = generation; self.last_ids.clear(); return unavailable(self); } };
        let isolation = if self.p10.is_some() {
            match self.p10.as_ref().and_then(|p10| p10.isolation_json().ok()) {
                Some(value) => Some(value),
                None => { self.last_generation = generation; self.last_ids.clear(); return unavailable(self); }
            }
        } else { None };
        if !rows.iter().any(|(id, _)| id == &self.view) { self.view = rows[0].0.clone(); }
        self.last_generation = generation;
        self.last_ids = rows.iter().map(|(id, _)| id.clone()).collect();
        let view_label = rows.iter().find(|(id, _)| id == &self.view).and_then(|(_, value)| value.get("label")).and_then(Value::as_str).unwrap_or("").to_string();
        let entries: Vec<Value> = rows.into_iter().map(|(_, value)| value).collect();
        let mut snapshot = json!({
            "state": "present",
            "generation": generation.to_string(),
            "view": self.view,
            "view_label": view_label,
            "observation_mode": self.observation_label(),
            "entries": entries,
            "lifecycle": self.lifecycle_json(),
            "stats": self.stats(),
        });
        if let Some(isolation) = isolation { snapshot["isolation"] = isolation; }
        snapshot
    }
    fn refresh_main(&mut self) {
        let _ = self.main.refresh(&self.main_registry, &self.main_bindings, &self.main_active, &self.policy, &self.scope);
    }
    fn op(&mut self, op: &str) -> Result<Value, ()> {
        if let Some(package) = op.strip_prefix("observe-start:") {
            if package != "画册" && package != "紧凑" { return Err(()); }
            if let Some(mut prior) = self.supervisor.take() {
                let _ = prior.child.kill();
                let _ = prior.child.wait();
                self.stops += 1;
            }
            // A real supervised local process, child of this host. Only this
            // explicit operation starts it; reads and view switches never do.
            let child = Command::new("/bin/sleep").arg("30").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| ())?;
            self.spawns += 1;
            self.supervisor = Some(Supervised { child, package: package.to_string() });
            self.observation = Observed::Provider(package.to_string());
            self.observation_mode = "supervised-process";
            self.epoch = self.epoch.saturating_add(1);
            return Ok(self.stats());
        }
        match op {
            "reset" => { *self = Catalog::new().ok_or(())?; },
            "observe-stop" => {
                if let Some(mut supervised) = self.supervisor.take() {
                    let _ = supervised.child.kill();
                    let _ = supervised.child.wait();
                    self.stops += 1;
                }
                self.observation = Observed::Absent;
                self.observation_mode = "health-check";
                self.epoch = self.epoch.saturating_add(1);
            }
            "observe-probe" => {
                self.poll_supervisor();
                let (next, mode) = match &self.supervisor {
                    Some(supervised) => (Observed::Provider(supervised.package.clone()), "supervised-process"),
                    None => (Observed::Absent, "health-check"),
                };
                if self.observation != next || self.observation_mode != mode {
                    self.observation = next;
                    self.observation_mode = mode;
                    self.epoch = self.epoch.saturating_add(1);
                }
            }
            "observe-unobserved" => {
                if let Some(mut supervised) = self.supervisor.take() {
                    let _ = supervised.child.kill();
                    let _ = supervised.child.wait();
                    self.stops += 1;
                }
                self.observation = Observed::Unobserved;
                self.observation_mode = "unobserved";
                self.epoch = self.epoch.saturating_add(1);
            }
            "disable-builtin" => { self.local[0].enabled = false; self.epoch = self.epoch.saturating_add(1); }
            "restore-builtin" => { self.local[0].enabled = true; self.epoch = self.epoch.saturating_add(1); }
            "arm-change-during-read" => { self.hook_change = true; }
            "dep-register" => {
                if self.dep_registered { return Err(()); }
                self.main_registry.register(Service { package: "auth-provider".into(), capability: auth_cap(), required: vec![], optional: vec![] }).map_err(|_| ())?;
                self.dep_registered = true;
                self.refresh_main();
            }
            "dep-active" => {
                if !self.dep_registered { return Err(()); }
                self.main_active.insert(auth_cap());
                self.refresh_main();
            }
            "dep-refresh" => { self.refresh_main(); self.refresh_main(); }
            "dep-optional-remove" => {
                if !self.optional_registered || !self.main_registry.unregister("notes-provider", &notes_cap()) { return Err(()); }
                self.optional_registered = false;
                self.refresh_main();
            }
            "dep-optional-add" => {
                if self.optional_registered { return Err(()); }
                self.main_registry.register(Service { package: "notes-provider".into(), capability: notes_cap(), required: vec![], optional: vec![] }).map_err(|_| ())?;
                self.optional_registered = true;
                self.refresh_main();
            }
            "dep-remote-online" => {
                if !self.remote_lifecycle.observe_remote("remote-mac", &album_cap(), RemoteObservation::Online) { return Err(()); }
                let _ = self.remote_lifecycle.refresh(&self.remote_registry, &self.remote_bindings, &self.remote_active, &self.policy, &self.scope);
            }
            "shutdown" => {
                if let Some(mut supervised) = self.supervisor.take() {
                    let _ = supervised.child.kill();
                    let _ = supervised.child.wait();
                    self.stops += 1;
                }
            }
            "fault-setup" => {
                if self.p10.is_some() { return Err(()); }
                self.p10 = Some(P10::setup()?);
                self.epoch = self.epoch.saturating_add(1);
                return self.p10.as_ref().ok_or(())?.isolation_json();
            }
            "fault-restore" => {
                if self.p10.is_some() { return Err(()); }
                self.p10 = Some(P10::restore()?);
                self.epoch = self.epoch.saturating_add(1);
                return self.p10.as_ref().ok_or(())?.isolation_json();
            }
            "fault-crash-child" | "fault-poll" | "fault-disable-compact" | "fault-ack" | "fault-enable:画册" | "fault-start" | "fault-start-fail" | "fault-grant" | "fault-revoke" => {
                self.epoch = self.epoch.saturating_add(1);
                let p10 = self.p10.as_mut().ok_or(())?;
                match op {
                    "fault-crash-child" => p10.crash_child()?,
                    "fault-poll" => p10.poll()?,
                    "fault-disable-compact" => p10.disable_compact()?,
                    "fault-ack" => p10.ack()?,
                    "fault-enable:画册" => p10.enable("画册")?,
                    "fault-start" => p10.start(false)?,
                    "fault-start-fail" => p10.start(true)?,
                    "fault-grant" => p10.grant()?,
                    "fault-revoke" => p10.revoke()?,
                    _ => return Err(()),
                }
                return p10.isolation_json();
            }
            "stats" => return Ok(self.stats()),
            _ => {
                if let Some(package) = op.strip_prefix("select:") {
                    if package != "画册" && package != "紧凑" { return Err(()); }
                    self.selection = Some(Selection { capability: album_cap(), package: package.to_string(), location: Location::Local });
                    self.selection_map = HashMap::from([(album_cap(), package.to_string())]);
                    self.epoch = self.epoch.saturating_add(1);
                } else { return Err(()); }
            }
        }
        Ok(self.stats())
    }
}

static SERVICES: OnceLock<Mutex<Option<Catalog>>> = OnceLock::new();
fn services() -> &'static Mutex<Option<Catalog>> {
    SERVICES.get_or_init(|| Mutex::new(None))
}
fn write_json(value: &Value, out: *mut u8, capacity: usize) -> usize {
    let Ok(bytes) = serde_json::to_vec(value) else { return 0; };
    if bytes.len() > capacity { return 0; }
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()); }
    bytes.len()
}
fn view_entry(generation: &str, id: &str) -> Option<Value> {
    let mut guard = services().lock().ok()?;
    let catalog = guard.as_mut()?;
    if id.is_empty() || generation.parse::<u64>().ok() != Some(catalog.last_generation) { return None; }
    if !catalog.last_ids.iter().any(|existing| existing == id) { return None; }
    catalog.view = id.to_string();
    Some(catalog.snapshot_value())
}
fn control_entry(generation: &str, action: &str) -> Option<Value> {
    if !matches!(action, "fault-ack" | "fault-enable:画册" | "fault-start") { return None; }
    let mut guard = services().lock().ok()?;
    let catalog = guard.as_mut()?;
    if generation.parse::<u64>().ok() != Some(catalog.last_generation) { return None; }
    {
        let p10 = catalog.p10.as_mut()?;
        match action {
            "fault-ack" => p10.ack().ok()?,
            "fault-enable:画册" => p10.enable("画册").ok()?,
            "fault-start" => p10.start(false).ok()?,
            _ => return None,
        }
    }
    catalog.epoch = catalog.epoch.saturating_add(1);
    Some(catalog.snapshot_value())
}

#[no_mangle]
pub unsafe extern "C" fn pawko_services_read(out: *mut u8, capacity: usize) -> usize {
    if out.is_null() || capacity == 0 { return 0; }
    let value = services().lock().ok().and_then(|mut guard| {
        if guard.is_none() { *guard = Catalog::new(); }
        guard.as_mut().map(|catalog| catalog.snapshot_value())
    });
    value.map(|value| write_json(&value, out, capacity)).unwrap_or(0)
}
#[no_mangle]
pub unsafe extern "C" fn pawko_services_test(op: *const c_char, out: *mut u8, capacity: usize) -> usize {
    if op.is_null() || out.is_null() { return 0; }
    let Ok(command) = unsafe { CStr::from_ptr(op) }.to_str() else { return 0; };
    let value = services().lock().ok().and_then(|mut guard| {
        if guard.is_none() { *guard = Catalog::new(); }
        guard.as_mut().and_then(|catalog| catalog.op(command).ok())
    });
    value.map(|value| write_json(&value, out, capacity)).unwrap_or(0)
}
#[no_mangle]
pub extern "C" fn pawko_services_invalidate() {
    if let Ok(mut guard) = services().lock() { *guard = None; }
    SERVICE_VIEWS.with(|views| {
        for view in views.borrow().values() {
            if let Ok(mut current) = view.state.value.lock() { *current = json!({"state": "unavailable"}); }
        }
    });
}

struct UiState { value: Mutex<Value>, seen: AtomicBool }
struct UiView { app: Rc<AppView>, state: Arc<UiState> }
thread_local! { static SERVICE_VIEWS: RefCell<HashMap<u64, UiView>> = RefCell::new(HashMap::new()); }
fn valid_snapshot(value: &Value) -> bool {
    let state = value.get("state").and_then(Value::as_str);
    match state {
        Some("present") => {
            value.get("generation").and_then(Value::as_str).is_some()
                && value.get("view").and_then(Value::as_str).is_some()
                && value.get("view_label").and_then(Value::as_str).is_some()
                && value.get("observation_mode").and_then(Value::as_str).is_some()
                && value.get("entries").and_then(Value::as_array).is_some_and(|entries| entries.len() <= 64 && entries.iter().all(valid_entry))
                && value.get("lifecycle").and_then(Value::as_array).is_some_and(|items| items.len() <= 16 && items.iter().all(|item| item.get("id").and_then(Value::as_str).is_some() && item.get("state_label").and_then(Value::as_str).is_some() && item.get("starts").and_then(Value::as_u64).is_some()))
                && value.get("isolation").map_or(true, valid_isolation)
                && value.get("stats").and_then(Value::as_object).is_some()
        }
        Some("unavailable") | Some("locked") | Some("denied") => value.get("generation").and_then(Value::as_str).is_some(),
        _ => false,
    }
}
fn valid_isolation(value: &Value) -> bool {
    let string = |key: &str, max: usize| value.get(key).and_then(Value::as_str).is_some_and(|text| text.len() <= max);
    let boolean = |key: &str| value.get(key).and_then(Value::as_bool).is_some();
    let integer = |key: &str| value.get(key).and_then(Value::as_u64).is_some();
    string("selected", 128) && string("effective", 128) && string("gate_label", 128) && string("decisions_label", 512)
        && string("observation", 64) && string("recovery_label", 128) && string("attempts_label", 256) && string("exit_label", 16)
        && string("pending_task", 128) && string("pending_label", 128) && string("lease_token_label", 128)
        && string("lease_resubmit_label", 128) && string("service_ticket_label", 64) && string("old_callback_label", 64)
        && string("peer_label", 64) && string("personal_label", 64)
        && boolean("blocked") && boolean("authorized")
        && integer("revision") && integer("callback_count") && integer("starts") && integer("fallbacks") && integer("restores") && integer("spawns") && integer("stops")
        && value.get("faults").and_then(Value::as_array).is_some_and(|faults| faults.len() <= 16 && faults.iter().all(|fault| {
            fault.get("package").and_then(Value::as_str).is_some_and(|text| text.len() <= 128)
                && fault.get("kind").and_then(Value::as_str).is_some_and(|text| text.len() <= 64)
                && fault.get("label").and_then(Value::as_str).is_some_and(|text| text.len() <= 64)
        }))
}
fn valid_entry(entry: &Value) -> bool {
    let string = |key: &str, max: usize| entry.get(key).and_then(Value::as_str).is_some_and(|text| text.len() <= max);
    let boolean = |key: &str| entry.get(key).and_then(Value::as_bool).is_some();
    let integer = |key: &str| entry.get(key).and_then(Value::as_u64).is_some();
    string("id", 256) && string("label", 512) && string("package", 128) && string("capability", 128) && string("package_version", 64)
        && string("source", 64) && string("location", 256) && string("status_label", 64) && string("observation", 64)
        && entry.get("actual").is_some_and(|value| value.is_null() || value.is_boolean())
        && boolean("installed_locally") && boolean("selected") && boolean("enabled") && boolean("compatible") && integer("interface")
        && entry.get("required").and_then(Value::as_array).is_some_and(|list| list.len() <= 32)
        && entry.get("optional").and_then(Value::as_array).is_some_and(|list| list.len() <= 32)
}

#[no_mangle]
pub unsafe extern "C" fn pawko_services_create(parent: *mut c_void) -> u64 {
    if parent.is_null() { return 0; }
    let Some(mtm) = MainThreadMarker::new() else { return 0; };
    let Ok(caps) = nsh_engine::parse_capabilities(r#"{"host":["services.snapshot","services.view","services.control"]}"#) else { return 0; };
    let mut bundle = Bundle::source(include_str!(env!("PAWKO_NSH_SERVICES_JS")).to_owned());
    bundle.policy.declared = Some(caps.clone());
    bundle.policy.granted = Some(caps);
    set_ui_sets(vec![nsh_base::registry()]);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let Some(data_dir) = private_view_dir("service", id) else { return 0; };
    let app = AppView::new(mtm, AppOptions {
        data_dir: Some(data_dir),
        cache: nsh_engine::CacheOptions::off(),
        limits: Limits { memory_bytes: 64 << 20, stack_bytes: 2 << 20, max_nodes: 10000, max_op_values: 200000, max_canvas_ops: 10000, ..Limits::default() },
        app_id: "local.pawko.services".into(),
        ..AppOptions::default()
    });
    let state = Arc::new(UiState { value: Mutex::new(Value::Null), seen: AtomicBool::new(false) });
    let host = app.host();
    let copy = state.clone();
    host.handle("services.snapshot", move |call| {
        copy.seen.store(true, Ordering::Release);
        call.resolve(copy.value.lock().map(|value| value.clone()).unwrap_or(Value::Null));
    });
    let copy = state.clone();
    host.handle("services.view", move |call| {
        let data = call.data();
        let generation = data.get("generation").and_then(Value::as_str).unwrap_or("");
        let id = data.get("id").and_then(Value::as_str).unwrap_or("");
        match view_entry(generation, id) {
            Some(snapshot) => {
                if let Ok(mut current) = copy.value.lock() { *current = snapshot.clone(); }
                call.resolve(snapshot);
            }
            None => call.reject("服务清单已变化"),
        }
    });
    let copy = state.clone();
    host.handle("services.control", move |call| {
        let data = call.data();
        let generation = data.get("generation").and_then(Value::as_str).unwrap_or("");
        let action = data.get("action").and_then(Value::as_str).unwrap_or("");
        match control_entry(generation, action) {
            Some(snapshot) => {
                if let Ok(mut current) = copy.value.lock() { *current = snapshot.clone(); }
                call.resolve(snapshot);
            }
            None => call.reject("故障操作已失效"),
        }
    });
    let parent = unsafe { &*(parent as *const NSView) };
    let child = app.view();
    child.setFrame(parent.bounds());
    child.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
    parent.addSubview(&child);
    app.load(bundle.into());
    SERVICE_VIEWS.with(|views| { views.borrow_mut().insert(id, UiView { app, state }); });
    id
}
#[no_mangle]
pub unsafe extern "C" fn pawko_services_update(id: u64, data: *const c_char) -> bool {
    if data.is_null() { return false; }
    let Ok(text) = unsafe { CStr::from_ptr(data) }.to_str() else { return false; };
    let Ok(value) = serde_json::from_str::<Value>(text) else { return false; };
    if !valid_snapshot(&value) { return false; }
    SERVICE_VIEWS.with(|views| {
        let views = views.borrow();
        let Some(view) = views.get(&id) else { return false; };
        let Ok(mut current) = view.state.value.lock() else { return false; };
        *current = value;
        view.app.host().send("services.changed", json!(null)).is_ok()
    })
}
#[no_mangle]
pub extern "C" fn pawko_services_seen(id: u64) -> bool {
    SERVICE_VIEWS.with(|views| views.borrow().get(&id).is_some_and(|view| view.state.seen.load(Ordering::Acquire)))
}
#[no_mangle]
pub extern "C" fn pawko_services_destroy(id: u64) {
    SERVICE_VIEWS.with(|views| {
        if let Some(view) = views.borrow_mut().remove(&id) {
            view.app.stop();
            view.app.view().removeFromSuperview();
        }
    });
}
