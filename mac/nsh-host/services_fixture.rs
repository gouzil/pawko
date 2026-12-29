//! Test build only. Trusted service catalog, host observation and dependency
//! lifecycle over the shared `discovery`/`services`/`lifecycle` contract.
//! Catalog reads never spawn, grant, install or load anything; only the explicit
//! test observation operation starts a supervised local process.
use super::*;
use pawko_album::{
    discovery::{discover, RemoteReport, Selection},
    lifecycle::{AlbumLifecycle, RemoteDependency, RemoteObservation, State as LifecycleState},
    policy::{Policy, Scope},
    services::{
        built_in_album_declarations, inspect, Availability, Capability, Declaration, Location,
        Registry, Service,
    },
};
use std::{
    collections::HashSet,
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
        if !rows.iter().any(|(id, _)| id == &self.view) { self.view = rows[0].0.clone(); }
        self.last_generation = generation;
        self.last_ids = rows.iter().map(|(id, _)| id.clone()).collect();
        let view_label = rows.iter().find(|(id, _)| id == &self.view).and_then(|(_, value)| value.get("label")).and_then(Value::as_str).unwrap_or("").to_string();
        let entries: Vec<Value> = rows.into_iter().map(|(_, value)| value).collect();
        json!({
            "state": "present",
            "generation": generation.to_string(),
            "view": self.view,
            "view_label": view_label,
            "observation_mode": self.observation_label(),
            "entries": entries,
            "lifecycle": self.lifecycle_json(),
            "stats": self.stats(),
        })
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
                && value.get("stats").and_then(Value::as_object).is_some()
        }
        Some("unavailable") | Some("locked") | Some("denied") => value.get("generation").and_then(Value::as_str).is_some(),
        _ => false,
    }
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
    let Ok(caps) = nsh_engine::parse_capabilities(r#"{"host":["services.snapshot","services.view"]}"#) else { return 0; };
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
