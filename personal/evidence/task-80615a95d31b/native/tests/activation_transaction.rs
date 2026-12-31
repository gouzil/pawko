//! Protected activation transaction evidence. Synthetic keys, file-backed test
//! Head and isolated installations only; never a production signer or anchor.
#![cfg_attr(not(feature = "experimental"), allow(unused_imports, dead_code))]
use nsh_core::{Point, Points};
use nsh_engine::{Bundle, EngineConfig, HostCall, HostChannel};
use nsh_package::{App, Contents, HostProfile, PublicKey, SecretKey, build, certify};
use nsh_testing::{DragOptions, Headless};
use pawko_personal_shared::{
    Service, Ticket,
    conversation::{self, BaseVersion, Request as ConversationRequest},
    exclusive::ExclusiveHost,
    page,
    policy::Scope,
    recovery::{StartupOutcome, TrustInput},
};
use pawko_personal_trust::{StoreAccess, accept, open_store, verify};
use rusqlite::{Connection, OptionalExtension, OpenFlags, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

const APP: &str = "com.example.n07.healthy";
const BOOTSTRAP: &str = "com.example.n08.bootstrap";
const REQ: &str = "offline-revision";
const USER: &str = "alice";
const DEVICE: &str = "isolated";
const PAGE: &str = "build";
const BASE_REQ: &str = "base";
const DEFAULT_FIXTURE: &str = "/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161";

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
fn initial_input() -> String {
    json!({"total":30000,"ids":["adult1","adult2","child"],"weights":[5,6,7]}).to_string()
}
fn fixture_path() -> PathBuf {
    PathBuf::from(env::var("PAWKO_ACT_FIXTURE").unwrap_or_else(|_| DEFAULT_FIXTURE.into()))
}
fn revision_source_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../task-3e584a018c3b/observed/generated-bundle.js")
}
#[cfg(feature = "experimental")]
fn installation_slot(install: &Path, root: &PublicKey) -> String {
    let canonical = install.canonicalize().unwrap();
    hash(format!("{}\0{}", canonical.display(), root.to_base64()).as_bytes())
}
fn job_path() -> PathBuf {
    PathBuf::from(env::var("PAWKO_ACT_JOB").unwrap())
}

// ---------------------------------------------------------------------------
// Test-only independent Head substitute. Not platform-protected or rollback-safe.
// ---------------------------------------------------------------------------

#[cfg(feature = "experimental")]
#[cfg(feature = "experimental")]
struct CasLock {
    path: PathBuf,
}
#[cfg(feature = "experimental")]
impl CasLock {
    fn acquire(dir: &Path) -> Result<Self, ()> {
        let path = dir.join("cas.lock");
        for _ in 0..2000 {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => {
                    file.write_all(b"locked").map_err(|_| ())?;
                    file.sync_all().map_err(|_| ())?;
                    return Ok(Self { path });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(_) => return Err(()),
            }
        }
        Err(())
    }
}
#[cfg(feature = "experimental")]
impl Drop for CasLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[derive(Clone)]
struct HeadFiles {
    dir: PathBuf,
    user: String,
    device: String,
    install: String,
}
#[cfg(feature = "experimental")]
impl HeadFiles {
    fn new(dir: PathBuf, user: String, device: String, install: String) -> Self {
        Self {
            dir,
            user,
            device,
            install,
        }
    }
    fn pointer(&self) -> Result<(u64, [u8; 32]), String> {
        let pointer: Value = serde_json::from_slice(
            &fs::read(self.dir.join("head.json")).map_err(|_| "head unavailable")?,
        )
        .map_err(|_| "bad head")?;
        let version = pointer["version"].as_u64().ok_or("version missing")?;
        let digest: [u8; 32] =
            serde_json::from_value(pointer["digest"].clone()).map_err(|_| "digest missing")?;
        Ok((version, digest))
    }
    fn record_file(&self, digest_hex: &str) -> PathBuf {
        self.dir.join(format!("record-{digest_hex}"))
    }
    fn scope_ok(&self, raw: &[u8]) -> Result<(), String> {
        let v: Value = serde_json::from_slice(raw).map_err(|_| "bad record")?;
        if v["user"] != self.user
            || v["device"] != self.device
            || v["installation"] != self.install
        {
            return Err("scope mismatch".into());
        }
        Ok(())
    }
    fn write_record(&self, raw: &[u8], version: u64) -> Result<String, ()> {
        self.scope_ok(raw).map_err(|_| ())?;
        let digest = digest(raw);
        let digest_hex = hex_bytes(&digest);
        let path = self.record_file(&digest_hex);
        match fs::read(&path) {
            Ok(existing) if existing != raw => return Err(()),
            Ok(_) => {}
            Err(_) => {
                let mut file = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .map_err(|_| ())?;
                file.write_all(raw).map_err(|_| ())?;
                file.sync_all().map_err(|_| ())?;
                fs::File::open(&self.dir)
                    .and_then(|d| d.sync_all())
                    .map_err(|_| ())?;
            }
        }
        let tmp = self.dir.join(format!("head.next-{}", std::process::id()));
        let _ = fs::remove_file(&tmp);
        let pointer = serde_json::to_vec(&json!({"version":version,"digest":digest})).map_err(|_| ())?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|_| ())?;
        file.write_all(&pointer).map_err(|_| ())?;
        file.sync_all().map_err(|_| ())?;
        fs::rename(&tmp, self.dir.join("head.json")).map_err(|_| ())?;
        fs::File::open(&self.dir)
            .and_then(|d| d.sync_all())
            .map_err(|_| ())?;
        Ok(digest_hex)
    }
}
#[cfg(feature = "experimental")]
impl pawko_personal_shared::experimental_activation::ActivationHead for HeadFiles {
    fn read(
        &self,
        user: &str,
        device: &str,
        install: &str,
    ) -> Result<(u64, [u8; 32], Vec<u8>), String> {
        if user != self.user || device != self.device || install != self.install {
            return Err("scope mismatch".into());
        }
        let (version, digest) = self.pointer()?;
        let raw = fs::read(self.record_file(&hex_bytes(&digest))).map_err(|_| "record unavailable")?;
        self.scope_ok(&raw)?;
        Ok((version, digest, raw))
    }
    fn read_record(
        &self,
        user: &str,
        device: &str,
        install: &str,
        digest: &str,
    ) -> Result<Vec<u8>, String> {
        if user != self.user || device != self.device || install != self.install {
            return Err("scope mismatch".into());
        }
        let raw = fs::read(self.record_file(digest)).map_err(|_| "record unavailable")?;
        if hash(&raw) != digest {
            return Err("record mismatch".into());
        }
        self.scope_ok(&raw)?;
        Ok(raw)
    }
}
#[cfg(feature = "experimental")]
impl pawko_personal_shared::experimental_activation::ActivationHeadStore for HeadFiles {
    fn publish(
        &self,
        user: &str,
        device: &str,
        install: &str,
        expected: (u64, [u8; 32]),
        record: &[u8],
    ) -> Result<(), pawko_personal_shared::experimental_activation::PublishError> {
        use pawko_personal_shared::experimental_activation::PublishError;
        if user != self.user || device != self.device || install != self.install {
            return Err(PublishError::Unavailable);
        }
        let value: Value = match serde_json::from_slice(record) {
            Ok(value) => value,
            Err(_) => return Err(PublishError::Unavailable),
        };
        let phase = value["phase"].as_str().unwrap_or("unknown");
        let kind = match phase {
            "activation_pending" => "pending",
            "confirmed" => "confirm",
            _ => "other",
        };
        let fault_path = self.dir.join(format!("fault-{kind}"));
        let fault = fs::read_to_string(&fault_path).ok().map(|s| s.trim().to_owned());
        if fault.is_some() {
            let _ = fs::remove_file(&fault_path);
        }
        let log = |outcome: &str, written: Option<&str>, fault: Option<&str>, expected_version: u64| {
            let line = json!({
                "pid": std::process::id(),
                "phase": phase,
                "kind": kind,
                "expected_version": expected_version,
                "expected_digest": hex_bytes(&expected.1),
                "next_version": expected_version + 1,
                "written_digest": written,
                "outcome": outcome,
                "fault": fault,
            });
            let mut file = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.dir.join("publishes.log"))
                .unwrap();
            writeln!(file, "{}", line).unwrap();
        };
        // Test-only serialization of compare-and-replace; not platform storage.
        let _cas = CasLock::acquire(&self.dir).map_err(|_| PublishError::Unavailable)?;
        let current = self.pointer().ok();
        if current != Some((expected.0, expected.1)) {
            log("cas-mismatch", None, fault.as_deref(), expected.0);
            return Err(PublishError::Conflict);
        }
        let next_version = expected.0 + 1;
        match fault.as_deref() {
            Some("conflict") => {
                let mut competitor = value.clone();
                competitor["request"] = json!(format!("{REQ}-competitor"));
                let raw = serde_json::to_vec(&competitor).map_err(|_| PublishError::Unavailable)?;
                let written = self.write_record(&raw, next_version).map_err(|_| PublishError::Unavailable)?;
                log("conflict", Some(&written), Some("conflict"), expected.0);
                Err(PublishError::Conflict)
            }
            Some("unavailable") => {
                log("unavailable", None, Some("unavailable"), expected.0);
                Err(PublishError::Unavailable)
            }
            Some("unknown-nowrite") => {
                log("unknown", None, Some("unknown-nowrite"), expected.0);
                Err(PublishError::Unknown)
            }
            Some("unknown-write") => {
                let written = self.write_record(record, next_version).map_err(|_| PublishError::Unavailable)?;
                log("unknown", Some(&written), Some("unknown-write"), expected.0);
                Err(PublishError::Unknown)
            }
            Some("torn-confirm") => {
                let mut torn = value.clone();
                torn["pending_digest"] = json!(hash(b"torn-confirmation"));
                let raw = serde_json::to_vec(&torn).map_err(|_| PublishError::Unavailable)?;
                let written = self.write_record(&raw, next_version).map_err(|_| PublishError::Unavailable)?;
                log("ok", Some(&written), Some("torn-confirm"), expected.0);
                Ok(())
            }
            Some("torn-pending") => {
                let mut torn = value.clone();
                torn["pending_digest"] = json!(hash(b"torn-pending"));
                let raw = serde_json::to_vec(&torn).map_err(|_| PublishError::Unavailable)?;
                let written = self.write_record(&raw, next_version).map_err(|_| PublishError::Unavailable)?;
                log("ok", Some(&written), Some("torn-pending"), expected.0);
                Ok(())
            }
            Some(_) => {
                log("unavailable", None, fault.as_deref(), expected.0);
                Err(PublishError::Unavailable)
            }
            None => {
                let written = self.write_record(record, next_version).map_err(|_| PublishError::Unavailable)?;
                log("ok", Some(&written), None, expected.0);
                Ok(())
            }
        }
    }
}

#[cfg(feature = "experimental")]
fn append_log(dir: &Path, entry: &Value) {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("publishes.log"))
        .unwrap();
    writeln!(file, "{entry}").unwrap();
}

struct Artifacts {
    root: PublicKey,
    caps_json: String,
    approved: Option<Value>,
    v1: Vec<u8>,
    v2: Vec<u8>,
    bootstrap: Vec<u8>,
    hash1: String,
    hash2: String,
    source2: String,
}
#[cfg(feature = "experimental")]
fn package_identity(arts: &Artifacts, bytes: &[u8]) -> String {
    let mut tr = nsh_package::TrustStore::new();
    tr.add_root(arts.root.clone());
    verify(
        &tr,
        bytes,
        "",
        APP,
        &HostProfile::new("0.11.1"),
        &arts.approved,
    )
    .unwrap()
    .sha256
}
fn load_artifacts(job: &Path) -> Artifacts {
    let public = job.join("public");
    let root = PublicKey::from_base64(fs::read_to_string(public.join("root.pub")).unwrap().trim())
        .unwrap();
    let caps: Value =
        serde_json::from_slice(&fs::read(public.join("capabilities.json")).unwrap()).unwrap();
    let approved = Some(caps.clone());
    let caps_json = caps.to_string();
    let v1 = fs::read(public.join("v1.nshpkg")).unwrap();
    let v2 = fs::read(public.join("v2.nshpkg")).unwrap();
    let bootstrap = fs::read(public.join("bootstrap.nshpkg")).unwrap();
    let source2 = fs::read_to_string(public.join("bundle-2.js")).unwrap();
    let hash1 = hash(&v1);
    let hash2 = hash(&v2);
    Artifacts {
        root,
        approved,
        caps_json,
        v1,
        v2,
        bootstrap,
        hash1,
        hash2,
        source2,
    }
}

fn scope(action: &str, page: &str, task: &str) -> Scope {
    Scope {
        user: USER.into(),
        device: DEVICE.into(),
        page: page.into(),
        action: action.into(),
        task: task.into(),
        resource: APP.into(),
    }
}
fn issue(h: &mut ExclusiveHost, action: &str, page: &str, task: &str) -> Ticket {
    let p = scope(action, page, task);
    h.execute(|s| {
        s.grant(p.clone())?;
        s.authorize(p)
    })
    .unwrap()
}
fn open_host(install: &Path) -> ExclusiveHost {
    let mut h = ExclusiveHost::acquire(install, USER, DEVICE).unwrap();
    h.recover().unwrap();
    h
}

#[cfg(feature = "experimental")]
// ---------------------------------------------------------------------------
// Read-only snapshots and tree hashing.
// ---------------------------------------------------------------------------

#[cfg(feature = "experimental")]
fn open_read_only(path: &Path) -> Connection {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    db.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
    db
}
#[cfg(feature = "experimental")]
fn table_exists(db: &Connection, name: &str) -> bool {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |r| r.get(0),
    )
    .unwrap()
}
#[cfg(feature = "experimental")]
type MarkerRow = (String, String, String, String, i64);
#[cfg(feature = "experimental")]
#[derive(Debug)]
struct DbSnapshot {
    request_status: String,
    current_request: String,
    current_build: i64,
    current_package: Vec<u8>,
    activation_rows: i64,
    activation_identity: Option<String>,
    marker: Option<MarkerRow>,
    intent_rows: i64,
    startup_attempts: i64,
    healthy_attempts: i64,
    request_count: i64,
}
#[cfg(feature = "experimental")]
fn snapshot(install: &Path) -> DbSnapshot {
    let db = open_read_only(&install.join("state.sqlite"));
    let request_status: String = db
        .query_row(
            "SELECT status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
            |r| r.get(0),
        )
        .optional()
        .unwrap()
        .unwrap_or_default();
    let (current_request, current_package, current_build): (String, Vec<u8>, i64) = db
        .query_row(
            "SELECT request,package,build FROM current_versions WHERE user=?1 AND app=?2",
            params![USER, APP],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let activation_rows: i64 = db
        .query_row(
            "SELECT count(*) FROM activations WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
            |r| r.get(0),
        )
        .unwrap();
    let activation_identity: Option<String> = db
        .query_row(
            "SELECT identity FROM activations WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
            |r| r.get(0),
        )
        .optional()
        .unwrap();
    let marker: Option<MarkerRow> = if table_exists(&db, "experimental_activations") {
        db.query_row(
            "SELECT operation,pending_digest,package_digest,identity,build FROM experimental_activations WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .unwrap()
    } else {
        None
    };
    let intent_rows: i64 = db
        .query_row(
            "SELECT count(*) FROM recovery_intents WHERE user=?1 AND app=?2",
            params![USER, APP],
            |r| r.get(0),
        )
        .unwrap();
    let startup_attempts: i64 = db
        .query_row(
            "SELECT count(*) FROM startup_attempts WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
            |r| r.get(0),
        )
        .unwrap();
    let healthy_attempts: i64 = db
        .query_row(
            "SELECT count(*) FROM startup_attempts WHERE user=?1 AND app=?2 AND request=?3 AND outcome='healthy'",
            params![USER, APP, REQ],
            |r| r.get(0),
        )
        .unwrap();
    let request_count: i64 = db
        .query_row(
            "SELECT count(*) FROM requests WHERE user=?1 AND app=?2",
            params![USER, APP],
            |r| r.get(0),
        )
        .unwrap();
    DbSnapshot {
        request_status,
        current_request,
        current_build,
        current_package,
        activation_rows,
        activation_identity,
        marker,
        intent_rows,
        startup_attempts,
        healthy_attempts,
        request_count,
    }
}
#[cfg(feature = "experimental")]
fn trust_floor(install: &Path, root: &PublicKey) -> Option<u64> {
    let mut tr = open_store(&install.join("trust"), StoreAccess::Existing).unwrap();
    tr.add_root(root.clone());
    tr.accepted_build(APP)
}
#[cfg(feature = "experimental")]
fn attempt_state(install: &Path) -> Option<String> {
    let db = open_read_only(&install.join("state.sqlite"));
    if !table_exists(&db, "experimental_attempts") {
        return None;
    }
    db.query_row(
        "SELECT state FROM experimental_attempts WHERE user=?1 AND app=?2 AND request=?3",
        params![USER, APP, REQ],
        |r| r.get(0),
    )
    .optional()
    .unwrap()
}
#[cfg(feature = "experimental")]
#[derive(Debug)]
struct HeadSnapshot {
    version: u64,
    digest: String,
    phase: String,
    operation: String,
    pending_digest: Option<String>,
}
#[cfg(feature = "experimental")]
fn head_snapshot(head: &Path) -> HeadSnapshot {
    let pointer: Value = serde_json::from_slice(&fs::read(head.join("head.json")).unwrap()).unwrap();
    let version = pointer["version"].as_u64().unwrap();
    let digest: [u8; 32] = serde_json::from_value(pointer["digest"].clone()).unwrap();
    let raw = fs::read(head.join(format!("record-{}", hex_bytes(&digest)))).unwrap();
    assert_eq!(hash(&raw), hex_bytes(&digest));
    let value: Value = serde_json::from_slice(&raw).unwrap();
    HeadSnapshot {
        version,
        digest: hex_bytes(&digest),
        phase: value["phase"].as_str().unwrap().to_owned(),
        operation: value["operation"].as_str().unwrap().to_owned(),
        pending_digest: value["pending_digest"].as_str().map(str::to_owned),
    }
}
#[cfg(feature = "experimental")]
fn publishes(head: &Path) -> Vec<Value> {
    fs::read_to_string(head.join("publishes.log"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}
#[cfg(feature = "experimental")]
fn add_fault(head: &Path, kind: &str, fault: &str) {
    fs::write(head.join(format!("fault-{kind}")), fault).unwrap();
}
#[cfg(feature = "experimental")]
fn tree_hashes(root: &Path) -> Vec<(String, String)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
        let mut entries: Vec<_> = fs::read_dir(dir).unwrap().collect();
        entries.sort_by_key(|e| e.as_ref().unwrap().file_name());
        for entry in entries {
            let entry = entry.unwrap();
            let path = entry.path();
            let rel = path.strip_prefix(base).unwrap().display().to_string();
            if entry.file_type().unwrap().is_dir() {
                out.push((format!("{rel}/"), String::new()));
                walk(base, &path, out);
            } else {
                out.push((rel, hash(&fs::read(&path).unwrap())));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}
#[cfg(feature = "experimental")]
fn make_tree_readonly(roots: &[PathBuf]) -> Vec<(PathBuf, u32)> {
    fn collect(path: &Path, files: &mut Vec<PathBuf>, dirs: &mut Vec<PathBuf>) {
        if path.is_dir() {
            dirs.push(path.to_path_buf());
            for entry in fs::read_dir(path).unwrap() {
                collect(&entry.unwrap().path(), files, dirs);
            }
        } else {
            files.push(path.to_path_buf());
        }
    }
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for root in roots {
        collect(root, &mut files, &mut dirs);
    }
    let saved: Vec<(PathBuf, u32)> = files
        .iter()
        .chain(dirs.iter())
        .map(|path| (path.clone(), fs::metadata(path).unwrap().permissions().mode() & 0o777))
        .collect();
    for path in &files {
        fs::set_permissions(path, fs::Permissions::from_mode(0o444)).unwrap();
    }
    for path in dirs.iter().rev() {
        fs::set_permissions(path, fs::Permissions::from_mode(0o555)).unwrap();
    }
    saved
}
#[cfg(feature = "experimental")]
fn restore_tree_modes(saved: &[(PathBuf, u32)]) {
    for (path, mode) in saved.iter().rev() {
        fs::set_permissions(path, fs::Permissions::from_mode(*mode)).unwrap();
    }
}

// ---------------------------------------------------------------------------
// Child process runner and helpers.
// ---------------------------------------------------------------------------

fn run_child(mode: &str, envs: &[(String, String)]) -> Output {
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["--exact", "activation_transaction", "--nocapture"])
        .env("PAWKO_ACT_CHILD", mode)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().unwrap()
}
fn output_text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}
fn child_ok(mode: &str, envs: &[(String, String)], needle: &str) -> String {
    let out = run_child(mode, envs);
    let text = output_text(&out);
    assert!(out.status.success(), "child {mode} failed: {text}");
    assert!(text.contains(needle), "child {mode} missing {needle}: {text}");
    text
}

#[cfg(feature = "experimental")]
#[derive(Clone)]
struct Scenario {
    install: PathBuf,
    head: PathBuf,
}
#[cfg(feature = "experimental")]
impl Scenario {
    fn envs(&self) -> Vec<(String, String)> {
        vec![
            ("PAWKO_ACT_DIR".into(), self.install.display().to_string()),
            ("PAWKO_ACT_HEAD".into(), self.head.display().to_string()),
        ]
    }
    fn with(&self, key: &str, value: &str) -> Vec<(String, String)> {
        let mut envs = self.envs();
        envs.push((key.into(), value.into()));
        envs
    }
    fn with2(&self, key: &str, value: &str, key2: &str, value2: &str) -> Vec<(String, String)> {
        let mut envs = self.with(key, value);
        envs.push((key2.into(), value2.into()));
        envs
    }
}

#[cfg(feature = "experimental")]
fn inspect_scenario(sc: &Scenario, expect: &str) -> String {
    let before_install = tree_hashes(&sc.install);
    let before_head = tree_hashes(&sc.head);
    let saved = make_tree_readonly(&[sc.install.clone(), sc.head.clone()]);
    let out = run_child("inspect", &sc.with("PAWKO_ACT_EXPECT_INSPECT", expect));
    restore_tree_modes(&saved);
    let text = output_text(&out);
    assert!(out.status.success(), "inspect failed: {text}");
    assert_eq!(
        tree_hashes(&sc.install),
        before_install,
        "inspect changed installation tree"
    );
    assert_eq!(tree_hashes(&sc.head), before_head, "inspect changed Head tree");
    for line in text.lines().filter(|l| l.starts_with("INSPECT_")) {
        println!("{line}");
    }
    text
}

// ---------------------------------------------------------------------------
// Parent orchestration.
// ---------------------------------------------------------------------------

#[test]
fn activation_transaction() {
    if let Ok(mode) = env::var("PAWKO_ACT_CHILD") {
        child(&mode);
        return;
    }
    parent();
}

fn parent() {
    let job = job_path();
    fs::create_dir(&job).unwrap();
    let fixture = fixture_path();
    let revision = revision_source_path();
    assert!(fixture.join("bundle-1.js").exists(), "fixture missing");
    assert!(revision.exists(), "revision source missing");

    // A non-reading sentinel proves builder probes cannot read signer-only paths;
    // real signing keys never leave the signer child's memory.
    let signer_only = job.join("signer-only");
    fs::create_dir_all(&signer_only).unwrap();
    let decoy = signer_only.join("decoy.key");
    fs::write(&decoy, b"synthetic-signer-only-sentinel").unwrap();
    fs::set_permissions(&decoy, fs::Permissions::from_mode(0o000)).unwrap();

    let out = child_ok(
        "builder",
        &[
            ("PAWKO_ACT_FIXTURE".into(), fixture.display().to_string()),
            ("PAWKO_ACT_REVISION_SOURCE".into(), revision.display().to_string()),
        ],
        "BUILDER_OK",
    );
    println!("{}", out.lines().find(|l| l.contains("BUILDER_OK")).unwrap());
    let builder_report: Value =
        serde_json::from_slice(&fs::read(job.join("unsigned/builder-report.json")).unwrap())
            .unwrap();
    assert_eq!(builder_report["signed"], false);
    assert_eq!(builder_report["signer_only_denied"], true);

    let out = child_ok(
        "signer",
        &[("PAWKO_ACT_FIXTURE".into(), fixture.display().to_string())],
        "SIGNER_OK",
    );
    println!("{}", out.lines().find(|l| l.contains("SIGNER_OK")).unwrap());
    let signer_report_bytes = fs::read(job.join("public/signer-report.json")).unwrap();
    let signer_report: Value = serde_json::from_slice(&signer_report_bytes).unwrap();
    assert_eq!(signer_report["packages_signed"], 3);
    assert_eq!(signer_report["keys_persisted"], false);
    assert_eq!(signer_report["builder_pid"], builder_report["pid"]);

    let arts = load_artifacts(&job);
    assert_eq!(signer_report["v1_sha256"], arts.hash1);
    assert_eq!(signer_report["v2_sha256"], arts.hash2);
    assert_eq!(hash(&arts.bootstrap), signer_report["bootstrap_sha256"].as_str().unwrap());
    assert_eq!(
        hash(&arts.v2),
        signer_report["v2_sha256"].as_str().unwrap()
    );
    let mut public_files: Vec<String> = fs::read_dir(job.join("public"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    public_files.sort();
    assert!(
        public_files.iter().all(|name| !name.contains("secret") && !name.ends_with(".key")),
        "private key material leaked to public artifacts: {public_files:?}"
    );
    println!(
        "SIGNER_ISOLATION packages_signed=3 keys_persisted=false signer_pid={} builder_pid={} public_files={}",
        signer_report["pid"],
        builder_report["pid"],
        public_files.join(",")
    );

    #[cfg(not(feature = "experimental"))]
    {
        default_controls(&job, &arts);
        println!("DEFAULT_BUILD_COMPLETE");
    }
    #[cfg(feature = "experimental")]
    experimental_matrix(&job, &arts);
}

#[cfg(feature = "experimental")]
fn setup_scenario(job: &Path, name: &str, arts: &Artifacts) -> Scenario {
    let root_dir = job.join("scenarios").join(name);
    fs::create_dir_all(&root_dir).unwrap();
    let install = root_dir.join("install");
    let head = root_dir.join("head");
    fs::create_dir(&install).unwrap();
    drop(Service::initialize(&install.join("state.sqlite"), USER, DEVICE).unwrap());
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(install.join("authority.lock"))
        .unwrap();
    let td = install.join("trust");
    let mut tr = open_store(&td, StoreAccess::AuthorizedFirstInitialization).unwrap();
    tr.add_root(arts.root.clone());
    accept(
        &mut tr,
        &arts.bootstrap,
        "",
        BOOTSTRAP,
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(tr);
    {
        let td = install.join("trust");
        let t = TrustInput {
            directory: &td,
            root: &arts.root,
            approved: &arts.approved,
            runtime: "0.11.1",
        };
        let mut h = open_host(&install);
        let w = issue(&mut h, "draft.write", "good", BASE_REQ);
        let q = issue(&mut h, "draft.enqueue", "good", BASE_REQ);
        let p = issue(&mut h, "version.preview", "good", BASE_REQ);
        let e = issue(&mut h, "version.enable", "good", BASE_REQ);
        let o = issue(&mut h, "version.open", "good", BASE_REQ);
        h.execute(|s| s.save_draft(&w, APP, "Local title", "synthetic", &initial_input()))
            .unwrap();
        h.execute(|s| s.enqueue(&q, APP, BASE_REQ).map(|_| ()))
            .unwrap();
        h.execute(|s| s.preview_candidate(&p, APP, BASE_REQ, &arts.v1, &arts.hash1, &t))
            .unwrap();
        h.execute(|s| s.prepare_recovery(&e, APP, BASE_REQ, &arts.hash1, &t))
            .unwrap();
        assert!(
            h.execute(|s| s.resume_recovery(&e, APP, BASE_REQ, &arts.hash1, &t))
                .unwrap()
        );
        assert_eq!(
            h.execute(|s| s.reopen_version(&o, APP, &arts.hash1, &t))
                .unwrap()
                .unwrap(),
            arts.v1
        );
        let cq = issue(&mut h, "conversation.queue", PAGE, REQ);
        let cg = issue(&mut h, "conversation.generate", PAGE, REQ);
        let co = issue(&mut h, "version.open", PAGE, REQ);
        let request = ConversationRequest {
            prompt: "synthetic revision".into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: arts.hash1.clone(),
            }),
        };
        assert!(
            conversation::enqueue(&mut h, &cq, &co, APP, REQ, &request, &t).unwrap()
        );
        let claimed = install.join("claimed-marker");
        assert!(
            conversation::claim(&mut h, &cg, &co, APP, REQ, &t, |job| {
                assert_eq!(job.prompt, "synthetic revision");
                fs::write(&claimed, b"claimed once").map_err(|e| e.to_string())
            })
            .unwrap()
        );
        assert_eq!(fs::read(&claimed).unwrap(), b"claimed once");
    }
    let envs = vec![
        ("PAWKO_ACT_DIR".into(), install.display().to_string()),
        ("PAWKO_ACT_HEAD".into(), head.display().to_string()),
    ];
    let out = child_ok("approve", &envs, "APPROVED");
    println!("{}", out.lines().find(|l| l.contains("APPROVED")).unwrap());
    let slot = installation_slot(&install, &arts.root);
    let head_files = HeadFiles::new(head.clone(), USER.into(), DEVICE.into(), slot.clone());
    {
        let td = install.join("trust");
        let t = TrustInput {
            directory: &td,
            root: &arts.root,
            approved: &arts.approved,
            runtime: "0.11.1",
        };
        let mut h = open_host(&install);
        let p = issue(&mut h, "version.preview", PAGE, REQ);
        let e = issue(&mut h, "version.enable", PAGE, REQ);
        h.preview_experimental(&p, APP, REQ, &arts.v2, &arts.hash2, &t, &head_files)
            .unwrap();
        h.prepare_experimental(&e, APP, REQ, &arts.hash2, &t, &head_files)
            .unwrap();
    }
    Scenario { install, head }
}

#[cfg(feature = "experimental")]
fn experimental_matrix(job: &Path, arts: &Artifacts) {
    let initial_signer_report_bytes = fs::read(job.join("public/signer-report.json")).unwrap();
    let initial_signer_report: Value =
        serde_json::from_slice(&initial_signer_report_bytes).unwrap();
    let mut initial_public_files: Vec<String> = fs::read_dir(job.join("public"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    initial_public_files.sort();

    // ------------------------------------------ default conversation APIs closed
    let sc = setup_scenario(job, "default-conversation", arts);
    let out = child_ok(
        "default_conversation_denied",
        &sc.envs(),
        "DEFAULT_CONVERSATION_DENIED",
    );
    println!("{}", out.lines().find(|l| l.contains("DEFAULT_CONVERSATION_DENIED")).unwrap());

    // ------------------------------------------------------------------ happy
    let sc = setup_scenario(job, "happy", arts);
    let out = child_ok("activate", &sc.envs(), "ACTIVATED changed=true");
    println!("{}", out.lines().find(|l| l.contains("ACTIVATED")).unwrap());
    let snap = snapshot(&sc.install);
    let id2 = package_identity(arts, &arts.v2);
    assert_eq!(snap.request_status, "enabled");
    assert_eq!(snap.current_request, REQ);
    assert_eq!(snap.current_build, 2);
    assert_eq!(snap.current_package, arts.v2);
    assert_eq!(snap.activation_rows, 1);
    assert_eq!(snap.activation_identity.as_deref(), Some(id2.as_str()));
    assert_eq!(snap.intent_rows, 0);
    assert_eq!(snap.request_count, 2);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 3);
    assert_eq!(head.phase, "confirmed");
    assert!(head.pending_digest.is_some());
    let marker = snap.marker.as_ref().unwrap();
    assert_eq!(marker.1, head.pending_digest.clone().unwrap());
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 3);
    assert_eq!(log[0]["outcome"], "provision");
    assert_eq!(log[1]["phase"], "activation_pending");
    assert_eq!(log[1]["outcome"], "ok");
    assert_eq!(log[2]["phase"], "confirmed");
    assert_eq!(log[2]["outcome"], "ok");
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    let text = inspect_scenario(&sc, "confirmed");
    assert!(text.contains("INSPECT_CONFIRMED version=3"));
    let out = child_ok("inspect_busy", &sc.envs(), "INSPECT_BUSY_DENIED");
    println!("{}", out.lines().find(|l| l.contains("INSPECT_BUSY_DENIED")).unwrap());
    println!(
        "HAPPY confirmed version=3 pending_publish=1 confirm_publish=1 activation_rows=1 floor=2"
    );

    // Idempotent retries: no extra activation, publish or trust change.
    let out = child_ok("activate", &sc.envs(), "ACTIVATED changed=false");
    println!("{}", out.lines().find(|l| l.contains("ACTIVATED")).unwrap());
    let out = child_ok("confirm", &sc.envs(), "CONFIRMED changed=false");
    println!("{}", out.lines().find(|l| l.contains("CONFIRMED")).unwrap());
    assert_eq!(publishes(&sc.head).len(), 3);
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));

    // Protected reopen/start; default reopen/start and ordinary change all deny.
    let out = child_ok("reopen", &sc.envs(), "REOPENED");
    println!("{}", out.lines().find(|l| l.contains("REOPENED")).unwrap());
    let out = child_ok(
        "default_reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected reopen required"),
        "REOPEN_ERROR",
    );
    assert!(out.contains("protected reopen required"));
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "default",
            "PAWKO_ACT_EXPECT_ERROR",
            "protected reopen required",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    let out = child_ok(
        "ordinary_change_error",
        &sc.envs(),
        "ORDINARY_CHANGE_DENIED",
    );
    println!("{}", out.lines().find(|l| l.contains("ORDINARY_CHANGE_DENIED")).unwrap());

    // Real NSH Headless positive control from a separate process with public
    // artifacts only (no signing key exists after the signer child exited).
    let out = child_ok("page", &sc.envs(), "PAGE_OK");
    println!("{}", out.lines().find(|l| l.contains("PAGE_OK")).unwrap());
    let snap = snapshot(&sc.install);
    assert_eq!(snap.healthy_attempts, 1);
    assert_eq!(snap.current_package, arts.v2);
    assert_eq!(publishes(&sc.head).len(), 3);

    // ------------------------------------------------------ lost receipt: pending
    let sc = setup_scenario(job, "lost-receipt", arts);
    let out = run_child("activate_crash_after_commit", &sc.envs());
    assert_eq!(out.status.code(), Some(73), "{}", output_text(&out));
    let snap = snapshot(&sc.install);
    assert_eq!(snap.request_status, "enabled");
    assert_eq!(snap.current_build, 2);
    assert_eq!(snap.activation_rows, 1);
    assert_eq!(snap.intent_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 2);
    assert_eq!(head.phase, "activation_pending");
    assert_eq!(snap.marker.as_ref().unwrap().1, head.digest);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    let text = inspect_scenario(&sc, "pending");
    assert!(text.contains("INSPECT_PENDING_COMMITTED version=2"));
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
        "REOPEN_ERROR",
    );
    assert!(out.contains("activation outcome unconfirmed"));
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "experimental",
            "PAWKO_ACT_EXPECT_ERROR",
            "activation outcome unconfirmed",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    let out = child_ok(
        "ordinary_change_error",
        &sc.envs(),
        "ORDINARY_CHANGE_DENIED",
    );
    println!(
        "LOST_RECEIPT_ORDINARY_CHANGE_DENIED {}",
        out.lines().find(|l| l.contains("ORDINARY_CHANGE_DENIED")).unwrap()
    );
    // Explicit confirmation in a fresh authorized process publishes only confirmed.
    let out = child_ok("confirm", &sc.envs(), "CONFIRMED changed=true");
    println!("{}", out.lines().find(|l| l.contains("CONFIRMED")).unwrap());
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 3);
    assert_eq!(log[2]["outcome"], "ok");
    assert_eq!(log[2]["phase"], "confirmed");
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 3);
    assert_eq!(head.phase, "confirmed");
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    let text = inspect_scenario(&sc, "confirmed");
    assert!(text.contains("INSPECT_CONFIRMED version=3"));
    let out = child_ok("reopen", &sc.envs(), "REOPENED");
    println!("{}", out.lines().find(|l| l.contains("REOPENED")).unwrap());
    let out = child_ok("confirm", &sc.envs(), "CONFIRMED changed=false");
    println!("{}", out.lines().find(|l| l.contains("CONFIRMED")).unwrap());
    assert_eq!(publishes(&sc.head).len(), 3);
    assert_eq!(snapshot(&sc.install).activation_rows, 1);
    println!("LOST_RECEIPT_PENDING_AND_CONFIRMED_OK readonly_inspect=2 visible");

    // --------------------------------------------- lost receipt: retry activates
    let sc = setup_scenario(job, "lost-receipt-retry", arts);
    let out = run_child("activate_crash_after_commit", &sc.envs());
    assert_eq!(out.status.code(), Some(73), "{}", output_text(&out));
    let out = child_ok("activate", &sc.envs(), "ACTIVATED changed=false");
    println!("{}", out.lines().find(|l| l.contains("ACTIVATED")).unwrap());
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 3);
    assert_eq!(log[2]["phase"], "confirmed");
    assert_eq!(log[2]["outcome"], "ok");
    assert_eq!(head_snapshot(&sc.head).version, 3);
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    println!("LOST_RECEIPT_RETRY_RECONCILED pending_once=true confirm_once=true activation=1");

    // ----------------------------------------- crash after trust accept, pre-commit
    let sc = setup_scenario(job, "after-accept", arts);
    let out = run_child("activate_crash_after_accept", &sc.envs());
    assert_eq!(out.status.code(), Some(72), "{}", output_text(&out));
    let snap = snapshot(&sc.install);
    assert_eq!(snap.request_status, "chat_claimed");
    assert_eq!(snap.current_build, 1);
    assert_eq!(snap.activation_rows, 0);
    assert_eq!(snap.intent_rows, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 2);
    assert_eq!(head.phase, "activation_pending");
    let before = publishes(&sc.head).len();
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("INSPECT_ERROR"));
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let out = child_ok(
        "confirm_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected activation mismatch"),
        "CONFIRM_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "experimental",
            "PAWKO_ACT_EXPECT_ERROR",
            "protected request required",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected request required"),
        "REOPEN_ERROR",
    );
    assert!(!out.is_empty());
    // The retry sees Head pending + base SQLite and must not publish again.
    assert_eq!(publishes(&sc.head).len(), before, "unknown state republished");
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 0);
    assert_eq!(snap.current_build, 1);
    assert_eq!(snap.startup_attempts, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    println!("AFTER_ACCEPT_UNKNOWN_BLOCKED no_republish=true no_activation=true attempts=0");

    // -------------------------------------------------- CAS conflict on pending
    let sc = setup_scenario(job, "cas-pending", arts);
    add_fault(&sc.head, "pending", "conflict");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head conflict"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let snap = snapshot(&sc.install);
    assert_eq!(snap.request_status, "chat_claimed");
    assert_eq!(snap.current_build, 1);
    assert_eq!(snap.activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 2);
    assert_eq!(head.phase, "activation_pending");
    let log = publishes(&sc.head);
    assert_eq!(log[1]["outcome"], "conflict");
    assert_eq!(log[1]["fault"], "conflict");
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("INSPECT_ERROR"));
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected request required"),
        "REOPEN_ERROR",
    );
    assert!(!out.is_empty());
    println!("CAS_PENDING_CONFLICT_DENIED floor=1 activation=0 competing_head=v2");

    // ------------------------------------------------- CAS conflict on confirm
    let sc = setup_scenario(job, "cas-confirm", arts);
    add_fault(&sc.head, "confirm", "conflict");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head conflict"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let snap = snapshot(&sc.install);
    assert_eq!(snap.request_status, "enabled");
    assert_eq!(snap.current_build, 2);
    assert_eq!(snap.activation_rows, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 3);
    assert_eq!(head.phase, "confirmed");
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 3);
    assert_eq!(log[1]["outcome"], "ok");
    assert_eq!(log[2]["outcome"], "conflict");
    let before = log.len();
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("INSPECT_ERROR"));
    let out = child_ok(
        "confirm_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected record scope mismatch"),
        "CONFIRM_ERROR",
    );
    assert!(!out.is_empty());
    assert_eq!(publishes(&sc.head).len(), before);
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected record scope mismatch"),
        "REOPEN_ERROR",
    );
    assert!(!out.is_empty());
    assert_eq!(snapshot(&sc.install).activation_rows, 1);
    println!("CAS_CONFIRM_CONFLICT_DENIED committed_pending=true activation=1 no_confirmed=true");

    // ------------------------------------------- pending publish unknown, written
    let sc = setup_scenario(job, "unknown-pending-write", arts);
    add_fault(&sc.head, "pending", "unknown-write");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 0);
    assert_eq!(snap.current_build, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 2);
    assert_eq!(head.phase, "activation_pending");
    let before = publishes(&sc.head).len();
    assert_eq!(before, 2);
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("INSPECT_ERROR"));
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), before, "unknown pending republished");
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "experimental",
            "PAWKO_ACT_EXPECT_ERROR",
            "protected request required",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    println!("UNKNOWN_PENDING_WRITE_BLOCKED head_pending=true no_republish=true activation=0");

    // ------------------------------------------ pending publish unknown, not written
    let sc = setup_scenario(job, "unknown-pending-nowrite", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(head_snapshot(&sc.head).version, 1);
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    let before = publishes(&sc.head).len();
    assert_eq!(before, 2);
    // Even though the Head still looks approved, the durable started fence
    // blocks a second publication/enable for this unknown outcome.
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome uncertain"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), before, "fenced retry republished");
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("INSPECT_ERROR"));
    println!("UNKNOWN_NOWRITE_FENCED blocked=true no_republish=true no_activation=true fence=started");

    // ----------------------------------- confirmed publish unknown (receipt lost)
    let sc = setup_scenario(job, "unknown-confirm-write", arts);
    add_fault(&sc.head, "confirm", "unknown-write");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 3);
    assert_eq!(head.phase, "confirmed");
    let text = inspect_scenario(&sc, "confirmed");
    assert!(text.contains("INSPECT_CONFIRMED version=3"));
    let before = publishes(&sc.head).len();
    assert_eq!(before, 3);
    let out = child_ok("reopen", &sc.envs(), "REOPENED");
    println!("{}", out.lines().find(|l| l.contains("REOPENED")).unwrap());
    let out = child_ok("confirm", &sc.envs(), "CONFIRMED changed=false");
    assert!(out.contains("changed=false"));
    assert_eq!(publishes(&sc.head).len(), before);
    assert_eq!(snapshot(&sc.install).activation_rows, 1);
    println!("UNKNOWN_CONFIRM_WRITE_READONLY_CONFIRMED publish_once=true activation=1");

    // --------------------------------- confirm publish fails before any write
    let sc = setup_scenario(job, "confirm-unavailable", arts);
    let out = run_child("activate_crash_after_commit", &sc.envs());
    assert_eq!(out.status.code(), Some(73), "{}", output_text(&out));
    add_fault(&sc.head, "confirm", "unavailable");
    let out = child_ok(
        "confirm_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head unavailable"),
        "CONFIRM_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(head_snapshot(&sc.head).version, 2);
    assert_eq!(head_snapshot(&sc.head).phase, "activation_pending");
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    let text = inspect_scenario(&sc, "pending");
    assert!(text.contains("INSPECT_PENDING_COMMITTED version=2"));
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 3);
    assert_eq!(log[2]["outcome"], "unavailable");
    let out = child_ok("confirm", &sc.envs(), "CONFIRMED changed=true");
    println!("{}", out.lines().find(|l| l.contains("CONFIRMED")).unwrap());
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 4);
    assert_eq!(log[3]["phase"], "confirmed");
    assert_eq!(log[3]["outcome"], "ok");
    assert_eq!(head_snapshot(&sc.head).version, 3);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    assert_eq!(snapshot(&sc.install).activation_rows, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    println!("CONFIRM_WRITE_FAILURE_BEFORE_PUBLISH pending_preserved=true retry_confirmed_once=true");

    let sc = setup_scenario(job, "confirm-unknown-nowrite", arts);
    let out = run_child("activate_crash_after_commit", &sc.envs());
    assert_eq!(out.status.code(), Some(73), "{}", output_text(&out));
    add_fault(&sc.head, "confirm", "unknown-nowrite");
    let out = child_ok(
        "confirm_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "CONFIRM_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(head_snapshot(&sc.head).phase, "activation_pending");
    let text = inspect_scenario(&sc, "pending");
    assert!(text.contains("INSPECT_PENDING_COMMITTED version=2"));
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 3);
    assert_eq!(log[2]["outcome"], "unknown");
    let out = child_ok("confirm", &sc.envs(), "CONFIRMED changed=true");
    println!("{}", out.lines().find(|l| l.contains("CONFIRMED")).unwrap());
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 4);
    assert_eq!(log[3]["outcome"], "ok");
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    println!("CONFIRM_UNKNOWN_NOWRITE pending_preserved=true retry_confirmed_once=true");

    // ------------------------------------------------------- torn confirmation
    let sc = setup_scenario(job, "torn-confirm", arts);
    add_fault(&sc.head, "confirm", "torn-confirm");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "confirmation head mismatch"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 3);
    assert_eq!(head.phase, "confirmed");
    assert_eq!(head.pending_digest.as_deref(), Some(hash(b"torn-confirmation").as_str()));
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("INSPECT_ERROR"));
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "pending record unavailable"),
        "REOPEN_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "confirm_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "pending record unavailable"),
        "CONFIRM_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "experimental",
            "PAWKO_ACT_EXPECT_ERROR",
            "pending record unavailable",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    assert_eq!(snapshot(&sc.install).activation_rows, 1);
    println!("TORN_CONFIRMATION_DENIED pending_binding_rejected=true attempts=0 activation=1");

    // ------------------------------- committed pending loses candidate / activation
    let sc = setup_scenario(job, "committed-missing-candidate", arts);
    let _ = child_ok("activate", &sc.envs(), "ACTIVATED changed=true");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "DELETE FROM candidates WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("candidate missing"), "{text}");
    let out = child_ok(
        "confirm_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "candidate missing"),
        "CONFIRM_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "candidate missing"),
        "REOPEN_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "experimental",
            "PAWKO_ACT_EXPECT_ERROR",
            "candidate missing",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    println!("COMMITTED_MISSING_CANDIDATE_DENIED inspect_confirm_reopen_start=rejected attempts=0");

    let sc = setup_scenario(job, "committed-missing-activation", arts);
    let _ = child_ok("activate", &sc.envs(), "ACTIVATED changed=true");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "DELETE FROM activations WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("protected activation mismatch"), "{text}");
    let out = child_ok(
        "confirm_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected activation mismatch"),
        "CONFIRM_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected activation mismatch"),
        "REOPEN_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "experimental",
            "PAWKO_ACT_EXPECT_ERROR",
            "protected activation mismatch",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    println!("COMMITTED_MISSING_ACTIVATION_DENIED inspect_confirm_reopen_start=rejected attempts=0");

    // ------------------------------- pending committed with damaged attempt fence
    let sc = setup_scenario(job, "committed-attempt-tamper", arts);
    let out = run_child("activate_crash_after_commit", &sc.envs());
    assert_eq!(out.status.code(), Some(73), "{}", output_text(&out));
    let operation = head_snapshot(&sc.head).operation;
    let check_attempt_rejected = |expected: &str| {
        let text = inspect_scenario(&sc, "error");
        assert!(text.contains(expected), "inspect: {text}");
        let out = child_ok(
            "confirm_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", expected),
            "CONFIRM_ERROR",
        );
        assert!(!out.is_empty());
        let out = child_ok(
            "activate_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", expected),
            "ACTIVATE_ERROR",
        );
        assert!(out.contains("HOST_BLOCKED"));
        assert_eq!(publishes(&sc.head).len(), 2, "rejected retry republished");
        let snap = snapshot(&sc.install);
        assert_eq!(snap.request_status, "enabled");
        assert_eq!(snap.activation_rows, 1);
        assert_eq!(snap.current_build, 2);
        assert_eq!(snap.startup_attempts, 0);
    };
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE experimental_attempts SET state='confirmed' WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    check_attempt_rejected("activation attempt mismatch");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE experimental_attempts SET state='bogus' WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    check_attempt_rejected("activation attempt mismatch");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE experimental_attempts SET state='started', operation=?4 WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ, "00".repeat(32)],
        )
        .unwrap();
    }
    check_attempt_rejected("activation attempt mismatch");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "DELETE FROM experimental_attempts WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    check_attempt_rejected("activation attempt missing");
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 2);
    assert_eq!(log[1]["phase"], "activation_pending");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "INSERT INTO experimental_attempts(user, app, request, operation, state) VALUES(?1, ?2, ?3, ?4, 'started')",
            params![USER, APP, REQ, operation],
        )
        .unwrap();
    }
    let out = child_ok("confirm", &sc.envs(), "CONFIRMED changed=true");
    println!("{}", out.lines().find(|l| l.contains("CONFIRMED")).unwrap());
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    assert_eq!(publishes(&sc.head).len(), 3);
    let text = inspect_scenario(&sc, "confirmed");
    assert!(text.contains("INSPECT_CONFIRMED"));
    println!("ATTEMPT_FENCE_TAMPER_REJECTED confirmed_before_pending=1 bogus=1 wrong_operation=1 missing=1 republish=0 recovered_confirm=1");

    // ------------------------------------ confirmed record points at wrong predecessor
    let sc = setup_scenario(job, "torn-binding", arts);
    let _ = child_ok("activate", &sc.envs(), "ACTIVATED changed=true");
    let approved_digest = publishes(&sc.head)[0]["written_digest"]
        .as_str()
        .unwrap()
        .to_owned();
    rewrite_head_record(&sc, |v| {
        v["pending_digest"] = json!(approved_digest);
    });
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("pending record mismatch"), "{text}");
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "pending record mismatch"),
        "REOPEN_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "confirm_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "pending record mismatch"),
        "CONFIRM_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "experimental",
            "PAWKO_ACT_EXPECT_ERROR",
            "pending record mismatch",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    println!("TORN_BINDING_DENIED approved_predecessor_rejected=true attempts=0");

    // -------------------------------------------------- missing / mismatch matrix
    // Each case starts from a fresh prepared scenario with zero Head publishes
    // beyond the approved provision; activation must fail before pending publish.
    let cases: Vec<(&str, Box<dyn Fn(&Scenario, &Artifacts)>)> = vec![
        (
            "missing-request",
            Box::new(|sc, _| {
                let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
                db.execute("DELETE FROM requests WHERE user=?1 AND app=?2 AND request=?3", params![USER, APP, REQ]).unwrap();
            }),
        ),
        (
            "missing-candidate",
            Box::new(|sc, _| {
                let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
                db.execute("DELETE FROM candidates WHERE user=?1 AND app=?2 AND request=?3", params![USER, APP, REQ]).unwrap();
            }),
        ),
        (
            "missing-intent",
            Box::new(|sc, _| {
                let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
                db.execute("DELETE FROM recovery_intents WHERE user=?1 AND app=?2", params![USER, APP]).unwrap();
            }),
        ),
        (
            "unclaimed-request",
            Box::new(|sc, _| {
                let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
                db.execute("UPDATE requests SET status='chat_pending' WHERE user=?1 AND app=?2 AND request=?3", params![USER, APP, REQ]).unwrap();
            }),
        ),
        (
            "other-unresolved",
            Box::new(|sc, _| {
                let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
                db.execute("INSERT INTO requests VALUES (?1,?2,'other','source','digest','chat_pending')", params![USER, APP]).unwrap();
            }),
        ),
        (
            "wrong-base-current",
            Box::new(|sc, arts| {
                let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
                db.execute("UPDATE current_versions SET build=3, identity=?1, package=?2 WHERE user=?3 AND app=?4", params![arts.hash2, arts.v2, USER, APP]).unwrap();
            }),
        ),
        (
            "unexpected-floor",
            Box::new(|sc, arts| {
                let mut tr = open_store(&sc.install.join("trust"), StoreAccess::Existing).unwrap();
                tr.add_root(arts.root.clone());
                accept(&mut tr, &arts.v2, "", APP, &HostProfile::new("0.11.1"), &arts.approved).unwrap();
            }),
        ),
        (
            "missing-head",
            Box::new(|sc, _| {
                fs::remove_file(sc.head.join("head.json")).unwrap();
            }),
        ),
        (
            "head-scope-mismatch",
            Box::new(|sc, _| rewrite_head_record(sc, |v| v["authorization_page"] = json!("other"))),
        ),
        (
            "head-operation-mismatch",
            Box::new(|sc, _| rewrite_head_record(sc, |v| v["operation"] = json!("0".repeat(64)))),
        ),
        (
            "head-output-mismatch",
            Box::new(|sc, _| rewrite_head_record(sc, |v| v["output_digest"] = json!("1".repeat(64)))),
        ),
        (
            "head-torn-pending-digest",
            Box::new(|sc, _| rewrite_head_record(sc, |v| v["pending_digest"] = json!("2".repeat(64)))),
        ),
    ];
    let expected = [
        ("missing-request", "request missing"),
        ("missing-candidate", "candidate missing"),
        ("missing-intent", "intent mismatch"),
        ("unclaimed-request", "protected request mismatch"),
        ("other-unresolved", "other build unresolved"),
        ("wrong-base-current", "protected base mismatch"),
        ("unexpected-floor", "protected base mismatch"),
        ("missing-head", "protected head unavailable"),
        ("head-scope-mismatch", "protected record scope mismatch"),
        ("head-operation-mismatch", "protected operation mismatch"),
        ("head-output-mismatch", "protected candidate mismatch"),
        ("head-torn-pending-digest", "protected record invalid"),
    ];
    for ((name, mutate), (_, needle)) in cases.into_iter().zip(expected) {
        let sc = setup_scenario(job, &format!("mismatch-{name}"), arts);
        mutate(&sc, arts);
        let out = child_ok(
            "activate_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", needle),
            "ACTIVATE_ERROR",
        );
        assert!(out.contains("HOST_BLOCKED"), "{name}: {out}");
        let log = publishes(&sc.head);
        assert_eq!(log.len(), 1, "{name}: activation published to Head: {log:?}");
        assert_eq!(log[0]["outcome"], "provision");
        let snap = snapshot(&sc.install);
        assert_eq!(snap.activation_rows, 0, "{name}: activation row written");
        println!("MISMATCH_REJECTED {name} error={needle} publishes=1 activation=0");
    }

    // Wrong attestation and wrong package bytes are rejected before any publish.
    let sc = setup_scenario(job, "mismatch-attestation", arts);
    let out = child_ok(
        "activate_error",
        &sc.with2(
            "PAWKO_ACT_EXPECT_ERROR",
            "candidate attestation mismatch",
            "PAWKO_ACT_ATTESTED",
            &"0".repeat(64),
        ),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 1);
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    println!("MISMATCH_REJECTED wrong-attestation error=candidate attestation mismatch publishes=1 activation=0");

    // Revoked ticket is refused before any publish.
    let sc = setup_scenario(job, "mismatch-revoked", arts);
    let out = child_ok(
        "activate_revoked",
        &sc.envs(),
        "REVOKED_DENIED",
    );
    assert!(out.contains("protected activation") || out.contains("denied") || out.contains("stale"));
    assert_eq!(publishes(&sc.head).len(), 1);
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    println!("MISMATCH_REJECTED revoked-ticket publishes=1 activation=0");

    // --------------------------------------------------- tampered confirmed state
    let sc = setup_scenario(job, "tamper-confirmed", arts);
    let _ = child_ok("activate", &sc.envs(), "ACTIVATED changed=true");
    assert_eq!(head_snapshot(&sc.head).version, 3);
    // Remove the pending record referenced by the confirmed record.
    let pending_digest = head_snapshot(&sc.head).pending_digest.unwrap();
    let pending_path = sc.head.join(format!("record-{pending_digest}"));
    assert!(pending_path.exists());
    let saved = fs::read(&pending_path).unwrap();
    fs::remove_file(&pending_path).unwrap();
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("pending record unavailable"));
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "pending record unavailable"),
        "REOPEN_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "experimental",
            "PAWKO_ACT_EXPECT_ERROR",
            "pending record unavailable",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    fs::write(&pending_path, &saved).unwrap();
    let out = child_ok("reopen", &sc.envs(), "REOPENED");
    println!("{}", out.lines().find(|l| l.contains("REOPENED")).unwrap());
    // Tamper the SQLite operation marker after restoring the pending record.
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE experimental_activations SET pending_digest='wrong' WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("INSPECT_ERROR"));
    let out = child_ok(
        "reopen_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation evidence unavailable"),
        "REOPEN_ERROR",
    );
    assert!(!out.is_empty());
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "experimental",
            "PAWKO_ACT_EXPECT_ERROR",
            "activation evidence unavailable",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute("UPDATE authority_gate SET blocked=1 WHERE id=1", []).unwrap();
    }
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("installation authority blocked"), "{text}");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute("UPDATE authority_gate SET blocked=0 WHERE id=1", []).unwrap();
        db.execute("UPDATE authority SET user='bob' WHERE id=1", []).unwrap();
    }
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("installation identity mismatch"), "{text}");
    println!("TAMPER_CONFIRMED_DENIED missing-pending-record marker-mismatch blocked-gate identity-mismatch rejected attempts=0");

    let final_report_bytes = fs::read(job.join("public/signer-report.json")).unwrap();
    assert_eq!(final_report_bytes, initial_signer_report_bytes);
    let final_report: Value = serde_json::from_slice(&final_report_bytes).unwrap();
    assert_eq!(final_report, initial_signer_report);
    assert_eq!(fs::read(job.join("public/v2.nshpkg")).unwrap(), arts.v2);
    let mut final_files: Vec<String> = fs::read_dir(job.join("public"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    final_files.sort();
    assert_eq!(final_files, initial_public_files);
    println!("SIGNER_REPORT_UNCHANGED packages_signed=3 no_resign=true public_artifacts_same=true");
    println!("EXPERIMENTAL_MATRIX_COMPLETE");
}

#[cfg(feature = "experimental")]
fn rewrite_head_record(sc: &Scenario, mutate: impl FnOnce(&mut Value)) {
    let pointer: Value =
        serde_json::from_slice(&fs::read(sc.head.join("head.json")).unwrap()).unwrap();
    let version = pointer["version"].as_u64().unwrap();
    let digest: [u8; 32] = serde_json::from_value(pointer["digest"].clone()).unwrap();
    let old = fs::read(sc.head.join(format!("record-{}", hex_bytes(&digest)))).unwrap();
    let mut value: Value = serde_json::from_slice(&old).unwrap();
    mutate(&mut value);
    let raw = serde_json::to_vec(&value).unwrap();
    let new_digest = digest_bytes(&raw);
    fs::write(sc.head.join(format!("record-{}", hex_bytes(&new_digest))), &raw).unwrap();
    fs::write(
        sc.head.join("head.json"),
        serde_json::to_vec(&json!({"version":version,"digest":new_digest})).unwrap(),
    )
    .unwrap();
}
#[cfg(feature = "experimental")]
fn digest_bytes(raw: &[u8]) -> [u8; 32] {
    Sha256::digest(raw).into()
}

#[cfg(not(feature = "experimental"))]
fn default_controls(job: &Path, arts: &Artifacts) {
    let root_dir = job.join("default-control");
    fs::create_dir_all(&root_dir).unwrap();
    let install = root_dir.join("install");
    fs::create_dir(&install).unwrap();
    drop(Service::initialize(&install.join("state.sqlite"), USER, DEVICE).unwrap());
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(install.join("authority.lock"))
        .unwrap();
    let td = install.join("trust");
    let mut tr = open_store(&td, StoreAccess::AuthorizedFirstInitialization).unwrap();
    tr.add_root(arts.root.clone());
    accept(&mut tr, &arts.bootstrap, "", BOOTSTRAP, &HostProfile::new("0.11.1"), &None).unwrap();
    drop(tr);
    {
        let td = install.join("trust");
        let t = TrustInput {
            directory: &td,
            root: &arts.root,
            approved: &arts.approved,
            runtime: "0.11.1",
        };
        let mut h = open_host(&install);
        let w = issue(&mut h, "draft.write", "good", BASE_REQ);
        let q = issue(&mut h, "draft.enqueue", "good", BASE_REQ);
        let p = issue(&mut h, "version.preview", "good", BASE_REQ);
        let e = issue(&mut h, "version.enable", "good", BASE_REQ);
        let o = issue(&mut h, "version.open", "good", BASE_REQ);
        h.execute(|s| s.save_draft(&w, APP, "Local title", "synthetic", &initial_input()))
            .unwrap();
        h.execute(|s| s.enqueue(&q, APP, BASE_REQ).map(|_| ())).unwrap();
        h.execute(|s| s.preview_candidate(&p, APP, BASE_REQ, &arts.v1, &arts.hash1, &t))
            .unwrap();
        h.execute(|s| s.prepare_recovery(&e, APP, BASE_REQ, &arts.hash1, &t))
            .unwrap();
        assert!(h.execute(|s| s.resume_recovery(&e, APP, BASE_REQ, &arts.hash1, &t)).unwrap());
        assert_eq!(
            h.execute(|s| s.reopen_version(&o, APP, &arts.hash1, &t))
                .unwrap()
                .unwrap(),
            arts.v1
        );
        let cq = issue(&mut h, "conversation.queue", PAGE, REQ);
        let cg = issue(&mut h, "conversation.generate", PAGE, REQ);
        let co = issue(&mut h, "version.open", PAGE, REQ);
        let request = ConversationRequest {
            prompt: "synthetic revision".into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: arts.hash1.clone(),
            }),
        };
        assert!(conversation::enqueue(&mut h, &cq, &co, APP, REQ, &request, &t).unwrap());
        assert!(
            conversation::claim(&mut h, &cg, &co, APP, REQ, &t, |_| Ok(()))
                .unwrap()
        );
        // Default preview/prepare/resume for a conversation request are closed.
        let p2 = issue(&mut h, "version.preview", PAGE, REQ);
        assert_eq!(
            h.execute(|s| s.preview_candidate(&p2, APP, REQ, &arts.v2, &arts.hash2, &t))
                .unwrap_err(),
            "conversation build authority unavailable"
        );
        h.recover().unwrap();
        let e2 = issue(&mut h, "version.enable", PAGE, REQ);
        assert_eq!(
            h.execute(|s| s.prepare_recovery(&e2, APP, REQ, &arts.hash2, &t))
                .unwrap_err(),
            "conversation build authority unavailable"
        );
        h.recover().unwrap();
        let e3 = issue(&mut h, "version.enable", PAGE, REQ);
        assert_eq!(
            h.execute(|s| s.resume_recovery(&e3, APP, REQ, &arts.hash2, &t))
                .unwrap_err(),
            "conversation build authority unavailable"
        );
    }
    // Synthetic committed experimental rows; default build has no experimental
    // transaction API, so the marker rows are inserted directly as a fixture.
    {
        let mut tr = open_store(&td, StoreAccess::Existing).unwrap();
        tr.add_root(arts.root.clone());
        let v2 = verify(&tr, &arts.v2, "", APP, &HostProfile::new("0.11.1"), &arts.approved).unwrap();
        accept(&mut tr, &arts.v2, "", APP, &HostProfile::new("0.11.1"), &arts.approved).unwrap();
        drop(tr);
        let db = Connection::open(install.join("state.sqlite")).unwrap();
        let tx = db.unchecked_transaction().unwrap();
        tx.execute(
            "UPDATE requests SET status='enabled' WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO candidates VALUES (?1,?2,?3,?4,?5,2)",
            params![USER, APP, REQ, arts.v2, v2.sha256],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO activations VALUES (?1,?2,?3,?4,2)",
            params![USER, APP, REQ, v2.sha256],
        )
        .unwrap();
        tx.execute(
            "UPDATE current_versions SET request=?1,package=?2,identity=?3,build=2 WHERE user=?4 AND app=?5",
            params![REQ, arts.v2, v2.sha256, USER, APP],
        )
        .unwrap();
        tx.execute_batch("CREATE TABLE experimental_activations (user TEXT NOT NULL,app TEXT NOT NULL,request TEXT NOT NULL,operation TEXT NOT NULL,pending_digest TEXT NOT NULL,package_digest TEXT NOT NULL,identity TEXT NOT NULL,build INTEGER NOT NULL,PRIMARY KEY(user,app,request),UNIQUE(user,app,operation))").unwrap();
        tx.execute(
            "INSERT INTO experimental_activations VALUES (?1,?2,?3,'operation',?4,?5,?6,2)",
            params![USER, APP, REQ, hash(b"pending"), arts.hash2, v2.sha256],
        )
        .unwrap();
        tx.commit().unwrap();
    }
    {
        let td = install.join("trust");
        let t = TrustInput {
            directory: &td,
            root: &arts.root,
            approved: &arts.approved,
            runtime: "0.11.1",
        };
        let mut h = open_host(&install);
        let o = issue(&mut h, "version.open", PAGE, REQ);
        assert_eq!(
            h.execute(|s| s.reopen_version(&o, APP, &arts.hash2, &t))
                .unwrap_err(),
            "protected reopen required"
        );
        h.recover().unwrap();
        let o = issue(&mut h, "version.open", PAGE, REQ);
        let st = issue(&mut h, "version.start", PAGE, REQ);
        assert_eq!(
            h.execute(|s| s.begin_start(&st, &o, APP, &arts.hash2, "default", &t))
                .err()
                .expect("default start succeeded"),
            "protected reopen required"
        );
        h.recover().unwrap();
        let p = issue(&mut h, "version.preview", "good", BASE_REQ);
        assert_eq!(
            h.execute(|s| s.preview_candidate(&p, APP, BASE_REQ, &arts.v2, &arts.hash2, &t))
                .unwrap_err(),
            "protected activation requires recovery"
        );
        h.recover().unwrap();
        let e = issue(&mut h, "version.enable", "good", BASE_REQ);
        assert_eq!(
            h.execute(|s| s.resume_recovery(&e, APP, BASE_REQ, &arts.hash2, &t))
                .unwrap_err(),
            "protected activation requires recovery"
        );
    }
    println!(
        "DEFAULT_CONTROLS conversation_preview_prepare_resume=denied marker_reopen_start=denied ordinary_change=denied"
    );
}

// ---------------------------------------------------------------------------
// Child modes.
// ---------------------------------------------------------------------------

fn child(mode: &str) {
    match mode {
        "builder" => child_builder(),
        "signer" => child_signer(),
        #[cfg(feature = "experimental")]
        "approve" => child_approve(),
        #[cfg(feature = "experimental")]
        "activate" => child_activate(false),
        #[cfg(feature = "experimental")]
        "activate_error" => child_activate(true),
        #[cfg(feature = "experimental")]
        "activate_crash_after_accept" => child_crash(true),
        #[cfg(feature = "experimental")]
        "activate_crash_after_commit" => child_crash(false),
        #[cfg(feature = "experimental")]
        "confirm" => child_confirm(false),
        #[cfg(feature = "experimental")]
        "confirm_error" => child_confirm(true),
        #[cfg(feature = "experimental")]
        "reopen" => child_reopen(false),
        #[cfg(feature = "experimental")]
        "reopen_error" => child_reopen(true),
        #[cfg(feature = "experimental")]
        "default_reopen_error" => child_default_reopen(),
        #[cfg(feature = "experimental")]
        "default_conversation_denied" => child_default_conversation(),
        #[cfg(feature = "experimental")]
        "start_error" => child_start_error(),
        #[cfg(feature = "experimental")]
        "ordinary_change_error" => child_ordinary_change(),
        #[cfg(feature = "experimental")]
        "activate_revoked" => child_activate_revoked(),
        #[cfg(feature = "experimental")]
        "page" => child_page(),
        #[cfg(feature = "experimental")]
        "inspect" => child_inspect(),
        #[cfg(feature = "experimental")]
        "inspect_busy" => child_inspect_busy(),
        other => panic!("unknown child mode: {other}"),
    }
}

fn child_builder() {
    let job = job_path();
    let fixture = fixture_path();
    let revision = PathBuf::from(env::var("PAWKO_ACT_REVISION_SOURCE").unwrap());
    let unsigned = job.join("unsigned");
    fs::create_dir_all(&unsigned).unwrap();
    let source = fs::read_to_string(&revision).unwrap();
    let caps_bytes = fs::read(fixture.join("capabilities.json")).unwrap();
    let caps: Value = serde_json::from_slice(&caps_bytes).unwrap();
    fs::write(unsigned.join("bundle.js"), &source).unwrap();
    fs::write(unsigned.join("capabilities.json"), &caps_bytes).unwrap();
    let denied = fs::read(job.join("signer-only/decoy.key")).is_err();
    assert!(denied, "builder could read signer-only sentinel");
    let report = json!({
        "pid": std::process::id(),
        "signed": false,
        "source_sha256": hash(source.as_bytes()),
        "capabilities_sha256": hash(caps.to_string().as_bytes()),
        "signer_only_denied": denied,
    });
    fs::write(
        unsigned.join("builder-report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    println!(
        "BUILDER_OK pid={} signed=false signer_only_denied={denied}",
        std::process::id()
    );
}

fn child_signer() {
    let job = job_path();
    let fixture = fixture_path();
    let unsigned = job.join("unsigned");
    let source1 = fs::read_to_string(fixture.join("bundle-1.js")).unwrap();
    let source2 = fs::read_to_string(unsigned.join("bundle.js")).unwrap();
    let caps: Value =
        serde_json::from_slice(&fs::read(unsigned.join("capabilities.json")).unwrap()).unwrap();
    let builder: Value =
        serde_json::from_slice(&fs::read(unsigned.join("builder-report.json")).unwrap()).unwrap();
    assert_eq!(builder["signed"], false);
    assert_eq!(builder["source_sha256"], hash(source2.as_bytes()));
    assert_eq!(builder["signer_only_denied"], true);
    let root = SecretKey::generate().unwrap();
    let release = SecretKey::generate().unwrap();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let cert = certify(
        &root,
        &release.public(),
        &[APP.into(), BOOTSTRAP.into()],
        now - 60,
        now + 3600,
    );
    let make = |id: &str, n: u64, src: &str| {
        build(
            &Contents::new(
                App {
                    id: id.into(),
                    name: "Synthetic".into(),
                    version: n.to_string(),
                    build: n,
                },
                src,
            )
            .capabilities(caps.clone()),
            &release,
            &cert,
        )
        .unwrap()
    };
    let one = make(APP, 1, &source1);
    let two = make(APP, 2, &source2);
    let bootstrap = build(
        &Contents::new(
            App {
                id: BOOTSTRAP.into(),
                name: "bootstrap".into(),
                version: "1".into(),
                build: 1,
            },
            "seed",
        ),
        &release,
        &cert,
    )
    .unwrap();
    let public = job.join("public");
    fs::create_dir_all(&public).unwrap();
    let root_b64 = root.public().to_base64();
    fs::write(public.join("root.pub"), &root_b64).unwrap();
    fs::write(public.join("v1.nshpkg"), &one).unwrap();
    fs::write(public.join("v2.nshpkg"), &two).unwrap();
    fs::write(public.join("bootstrap.nshpkg"), &bootstrap).unwrap();
    fs::write(public.join("bundle-1.js"), &source1).unwrap();
    fs::write(public.join("bundle-2.js"), &source2).unwrap();
    fs::write(public.join("capabilities.json"), caps.to_string()).unwrap();
    let report = json!({
        "pid": std::process::id(),
        "packages_signed": 3,
        "keys_persisted": false,
        "cert_not_before": now - 60,
        "cert_not_after": now + 3600,
        "root_sha256": hash(root_b64.as_bytes()),
        "v1_sha256": hash(&one),
        "v2_sha256": hash(&two),
        "bootstrap_sha256": hash(&bootstrap),
        "source1_sha256": hash(source1.as_bytes()),
        "source2_sha256": hash(source2.as_bytes()),
        "capabilities_sha256": hash(caps.to_string().as_bytes()),
        "builder_pid": builder["pid"],
    });
    fs::write(public.join("signer-report.json"), serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    println!(
        "SIGNER_OK pid={} packages_signed=3 keys_persisted=false v1={} v2={}",
        std::process::id(),
        hash(&one),
        hash(&two)
    );
}

#[cfg(feature = "experimental")]
struct ChildCtx {
    job: PathBuf,
    install: PathBuf,
    arts: Artifacts,
    head: HeadFiles,
}
#[cfg(feature = "experimental")]
fn child_ctx() -> ChildCtx {
    let job = job_path();
    let arts = load_artifacts(&job);
    let install = PathBuf::from(env::var("PAWKO_ACT_DIR").unwrap());
    let head_dir = PathBuf::from(env::var("PAWKO_ACT_HEAD").unwrap());
    let slot = installation_slot(&install, &arts.root);
    let head = HeadFiles::new(head_dir, USER.into(), DEVICE.into(), slot);
    ChildCtx {
        job,
        install,
        arts,
        head,
    }
}
#[cfg(feature = "experimental")]
fn ctx_trust<'a>(ctx: &'a ChildCtx, td: &'a Path) -> TrustInput<'a> {
    let _ = &ctx.job;
    TrustInput {
        directory: td,
        root: &ctx.arts.root,
        approved: &ctx.arts.approved,
        runtime: "0.11.1",
    }
}

#[cfg(feature = "experimental")]
fn child_approve() {
    let ctx = child_ctx();
    let head_dir = PathBuf::from(env::var("PAWKO_ACT_HEAD").unwrap());
    fs::create_dir_all(&head_dir).unwrap();
    let slot = installation_slot(&ctx.install, &ctx.arts.root);
    let db = open_read_only(&ctx.install.join("state.sqlite"));
    let (source, stored, status): (String, String, String) = db
        .query_row(
            "SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(status, "chat_claimed");
    assert_eq!(hash(source.as_bytes()), stored);
    let request: Value = serde_json::from_str(&source).unwrap();
    assert_eq!(request["kind"], "personal.conversation.v1");
    assert_eq!(request["base"]["build"], 1);
    assert_eq!(request["base"]["sha256"], ctx.arts.hash1);
    let (current_request, current_package, current_identity, current_build): (String, Vec<u8>, String, i64) = db
        .query_row(
            "SELECT request,package,identity,build FROM current_versions WHERE user=?1 AND app=?2",
            params![USER, APP],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(current_request, BASE_REQ);
    assert_eq!(current_build, 1);
    assert_eq!(current_package, ctx.arts.v1);
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut tr = open_store(&td, StoreAccess::Existing).unwrap();
    tr.add_root(ctx.arts.root.clone());
    let v1 = verify(&tr, &ctx.arts.v1, "", APP, &HostProfile::new("0.11.1"), t.approved).unwrap();
    let v2 = verify(&tr, &ctx.arts.v2, "", APP, &HostProfile::new("0.11.1"), t.approved).unwrap();
    assert_eq!(v1.sha256, current_identity);
    let capabilities_digest = hash(
        v2.capabilities
            .as_ref()
            .unwrap()
            .to_string()
            .as_bytes(),
    );
    let operation = hash(
        format!(
            "personal-activation.v1\0{slot}\0{USER}\0{APP}\0{REQ}\0{stored}\0{}",
            ctx.arts.hash2
        )
        .as_bytes(),
    );
    let record = json!({
        "version": 1,
        "domain": "personal-build.v1",
        "installation": slot,
        "user": USER,
        "device": DEVICE,
        "authorization_page": PAGE,
        "app": APP,
        "request": REQ,
        "request_digest": stored,
        "base_digest": ctx.arts.hash1,
        "base_build": 1,
        "target_build": 2,
        "output_digest": hash(v2.source.as_bytes()),
        "capabilities_digest": capabilities_digest,
        "package_digest": ctx.arts.hash2,
        "phase": "approved",
        "operation": operation,
        "pending_digest": Value::Null,
    });
    let raw = serde_json::to_vec(&record).unwrap();
    let digest = digest_bytes(&raw);
    let digest_hex = hex_bytes(&digest);
    fs::write(head_dir.join(format!("record-{digest_hex}")), &raw).unwrap();
    fs::write(
        head_dir.join("head.json"),
        serde_json::to_vec(&json!({"version":1,"digest":digest})).unwrap(),
    )
    .unwrap();
    append_log(
        &head_dir,
        &json!({
            "pid": std::process::id(),
            "phase": "approved",
            "kind": "approved",
            "next_version": 1,
            "written_digest": digest_hex,
            "outcome": "provision",
            "fault": null,
        }),
    );
    let report = json!({
        "pid": std::process::id(),
        "version": 1,
        "digest": digest_hex,
        "operation": operation,
        "base_digest": ctx.arts.hash1,
        "package_digest": ctx.arts.hash2,
        "output_digest": hash(v2.source.as_bytes()),
        "capabilities_digest": hash(v2.capabilities.as_ref().unwrap().to_string().as_bytes()),
    });
    fs::write(head_dir.join("approve-report.json"), serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    println!(
        "APPROVED pid={} version=1 digest={digest_hex} operation={operation}",
        std::process::id()
    );
}

#[cfg(feature = "experimental")]
fn child_activate(expect_error: bool) {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let attested = env::var("PAWKO_ACT_ATTESTED").unwrap_or_else(|_| ctx.arts.hash2.clone());
    let mut h = open_host(&ctx.install);
    let e = issue(&mut h, "version.enable", PAGE, REQ);
    let result = h.activate_experimental(&e, APP, REQ, &attested, &t, &ctx.head);
    if expect_error {
        let needle = env::var("PAWKO_ACT_EXPECT_ERROR").unwrap();
        let error = result.expect_err("activation unexpectedly succeeded");
        assert!(error.contains(&needle), "error {error:?} does not contain {needle:?}");
        let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
        assert_eq!(blocked, "host recovery required");
        println!("ACTIVATE_ERROR {error}");
        println!("HOST_BLOCKED after_error=true");
    } else {
        let changed = result.unwrap();
        println!("ACTIVATED changed={changed}");
    }
}

#[cfg(feature = "experimental")]
fn child_activate_revoked() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let e = issue(&mut h, "version.enable", PAGE, REQ);
    h.execute(|s| s.revoke(&scope("version.enable", PAGE, REQ)))
        .unwrap();
    let error = h
        .activate_experimental(&e, APP, REQ, &ctx.arts.hash2, &t, &ctx.head)
        .expect_err("revoked activation succeeded");
    assert!(
        error.contains("stale or denied") || error.contains("protected activation"),
        "{error}"
    );
    println!("REVOKED_DENIED {error}");
}

#[cfg(feature = "experimental")]
fn child_crash(after_accept: bool) {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let e = issue(&mut h, "version.enable", PAGE, REQ);
    let outcome: Result<bool, String> = if after_accept {
        h.activate_experimental_hook(
            &e,
            APP,
            REQ,
            &ctx.arts.hash2,
            &t,
            &ctx.head,
            || -> () { std::process::exit(72) },
            || {},
        )
    } else {
        h.activate_experimental_hook(
            &e,
            APP,
            REQ,
            &ctx.arts.hash2,
            &t,
            &ctx.head,
            || {},
            || -> () { std::process::exit(73) },
        )
    };
    panic!("crash hook did not fire: {outcome:?}");
}

#[cfg(feature = "experimental")]
fn child_confirm(expect_error: bool) {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let e = issue(&mut h, "version.enable", PAGE, REQ);
    let result = h.confirm_experimental(&e, APP, REQ, &ctx.arts.hash2, &t, &ctx.head);
    if expect_error {
        let needle = env::var("PAWKO_ACT_EXPECT_ERROR").unwrap();
        let error = result.expect_err("confirmation unexpectedly succeeded");
        assert!(error.contains(&needle), "error {error:?} does not contain {needle:?}");
        let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
        assert_eq!(blocked, "host recovery required");
        println!("CONFIRM_ERROR {error}");
        println!("HOST_BLOCKED after_error=true");
    } else {
        println!("CONFIRMED changed={}", result.unwrap());
    }
}

#[cfg(feature = "experimental")]
fn child_reopen(expect_error: bool) {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let o = issue(&mut h, "version.open", PAGE, REQ);
    let result = h.reopen_experimental(&o, APP, &ctx.arts.hash2, &t, &ctx.head);
    if expect_error {
        let needle = env::var("PAWKO_ACT_EXPECT_ERROR").unwrap();
        let error = result.expect_err("reopen unexpectedly succeeded");
        assert!(error.contains(&needle), "error {error:?} does not contain {needle:?}");
        let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
        assert_eq!(blocked, "host recovery required");
        println!("REOPEN_ERROR {error}");
    } else {
        let bytes = result.unwrap().expect("no current version");
        assert_eq!(bytes, ctx.arts.v2);
        println!("REOPENED bytes={}", bytes.len());
    }
}

#[cfg(feature = "experimental")]
fn child_default_reopen() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let needle = env::var("PAWKO_ACT_EXPECT_ERROR").unwrap();
    let mut h = open_host(&ctx.install);
    let o = issue(&mut h, "version.open", PAGE, REQ);
    let result = h.execute(|s| s.reopen_version(&o, APP, &ctx.arts.hash2, &t));
    let error = result.expect_err("default reopen unexpectedly succeeded");
    assert!(error.contains(&needle), "error {error:?} does not contain {needle:?}");
    let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
    assert_eq!(blocked, "host recovery required");
    println!("REOPEN_ERROR {error}");
}

#[cfg(feature = "experimental")]
fn child_default_conversation() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let p = issue(&mut h, "version.preview", PAGE, REQ);
    let error = h
        .execute(|s| s.preview_candidate(&p, APP, REQ, &ctx.arts.v2, &ctx.arts.hash2, &t))
        .unwrap_err();
    assert_eq!(error, "conversation build authority unavailable");
    h.recover().unwrap();
    let e = issue(&mut h, "version.enable", PAGE, REQ);
    let error = h
        .execute(|s| s.prepare_recovery(&e, APP, REQ, &ctx.arts.hash2, &t))
        .unwrap_err();
    assert_eq!(error, "conversation build authority unavailable");
    h.recover().unwrap();
    let e = issue(&mut h, "version.enable", PAGE, REQ);
    let error = h
        .execute(|s| s.resume_recovery(&e, APP, REQ, &ctx.arts.hash2, &t))
        .unwrap_err();
    assert_eq!(error, "conversation build authority unavailable");
    println!("DEFAULT_CONVERSATION_DENIED preview_prepare_resume=conversation build authority unavailable");
}

#[cfg(feature = "experimental")]
fn child_start_error() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let kind = env::var("PAWKO_ACT_START_KIND").unwrap_or_else(|_| "experimental".into());
    let needle = env::var("PAWKO_ACT_EXPECT_ERROR").unwrap();
    let mut h = open_host(&ctx.install);
    let st = issue(&mut h, "version.start", PAGE, REQ);
    let o = issue(&mut h, "version.open", PAGE, REQ);
    let result = if kind == "default" {
        h.execute(|s| s.begin_start(&st, &o, APP, &ctx.arts.hash2, "attempt-1", &t))
            .map(|_| ())
    } else {
        h.begin_start_experimental(&st, &o, APP, &ctx.arts.hash2, "attempt-1", &t, &ctx.head)
            .map(|_| ())
    };
    let error = result.expect_err("start unexpectedly succeeded");
    assert!(error.contains(&needle), "error {error:?} does not contain {needle:?}");
    let db = open_read_only(&ctx.install.join("state.sqlite"));
    let attempts: i64 = db
        .query_row(
            "SELECT count(*) FROM startup_attempts WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(attempts, 0);
    println!("START_ERROR {error} attempts={attempts}");
}

#[cfg(feature = "experimental")]
fn child_ordinary_change() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let p = issue(&mut h, "version.preview", "good", BASE_REQ);
    let error = h
        .execute(|s| s.preview_candidate(&p, APP, BASE_REQ, &ctx.arts.v2, &ctx.arts.hash2, &t))
        .unwrap_err();
    assert_eq!(error, "protected activation requires recovery");
    h.recover().unwrap();
    let e = issue(&mut h, "version.enable", "good", BASE_REQ);
    let error = h
        .execute(|s| s.resume_recovery(&e, APP, BASE_REQ, &ctx.arts.hash2, &t))
        .unwrap_err();
    assert_eq!(error, "protected activation requires recovery");
    println!("ORDINARY_CHANGE_DENIED preview={error} resume=denied");
}

#[cfg(feature = "experimental")]
fn child_inspect() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let expect = env::var("PAWKO_ACT_EXPECT_INSPECT").unwrap();
    let result = pawko_personal_shared::experimental_activation::inspect_readonly(
        &ctx.install.join("state.sqlite"),
        USER,
        DEVICE,
        PAGE,
        APP,
        REQ,
        &t,
        &ctx.head,
    );
    let pointer: Value =
        serde_json::from_slice(&fs::read(ctx.head.dir.join("head.json")).unwrap()).unwrap();
    let pointer_version = pointer["version"].as_u64().unwrap();
    let pointer_digest: [u8; 32] = serde_json::from_value(pointer["digest"].clone()).unwrap();
    let pointer_hex = hex_bytes(&pointer_digest);
    match (expect.as_str(), result) {
        ("confirmed", Ok(pawko_personal_shared::experimental_activation::Inspection::Confirmed { version, digest, build, pending_digest })) => {
            assert_eq!(version, pointer_version);
            assert_eq!(digest, pointer_hex, "inspect digest must equal Head pointer");
            println!("INSPECT_CONFIRMED version={version} digest={digest} build={build} pending_digest={pending_digest} pid={}", std::process::id());
        }
        ("pending", Ok(pawko_personal_shared::experimental_activation::Inspection::PendingCommitted { version, digest, build, pending_digest })) => {
            assert_eq!(version, pointer_version);
            assert_eq!(digest, pointer_hex, "inspect digest must equal Head pointer");
            println!("INSPECT_PENDING_COMMITTED version={version} digest={digest} build={build} pending_digest={pending_digest} pid={}", std::process::id());
        }
        ("error", Err(error)) => {
            println!("INSPECT_ERROR pid={} {error}", std::process::id());
        }
        (want, other) => panic!("inspect expected {want} (Head v{pointer_version} {pointer_hex}), got {other:?}"),
    }
}

#[cfg(feature = "experimental")]
fn child_inspect_busy() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let _host = open_host(&ctx.install);
    let result = pawko_personal_shared::experimental_activation::inspect_readonly(
        &ctx.install.join("state.sqlite"),
        USER,
        DEVICE,
        PAGE,
        APP,
        REQ,
        &t,
        &ctx.head,
    );
    let error = result.expect_err("inspect ran while host held exclusive lock");
    assert!(error.contains("installation busy"), "{error}");
    println!("INSPECT_BUSY_DENIED {error}");
}

#[cfg(feature = "experimental")]
fn child_page() {
    let ctx = child_ctx();
    let signer_only_denied = fs::read(ctx.job.join("signer-only/decoy.key")).is_err();
    assert!(signer_only_denied, "page could read signer-only sentinel");
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let o = issue(&mut h, "version.open", PAGE, REQ);
    let st = issue(&mut h, "version.start", PAGE, REQ);
    let prepared = h
        .begin_start_experimental(&st, &o, APP, &ctx.arts.hash2, "page-attempt", &t, &ctx.head)
        .unwrap();
    assert_eq!(prepared.package, ctx.arts.v2);
    let verified_package = {
        let mut tr = open_store(&td, StoreAccess::Existing).unwrap();
        tr.add_root(ctx.arts.root.clone());
        verify(
            &tr,
            &prepared.package,
            "",
            APP,
            &HostProfile::new("0.11.1"),
            &ctx.arts.approved,
        )
        .unwrap()
    };
    let rendered_source = verified_package.source.clone();
    let rendered_caps = verified_package.capabilities.as_ref().map(|c| c.to_string());
    let read = issue(&mut h, "draft.read", PAGE, REQ);
    let write = issue(&mut h, "draft.write", PAGE, REQ);
    let calc = issue(&mut h, "split.calculate", PAGE, REQ);
    let state = Arc::new(Mutex::new((h, read, write, calc)));
    let channel = HostChannel::new();
    for method in ["pawko.split.open", "pawko.split.update"] {
        let state = state.clone();
        channel.handle(method, move |call: HostCall| {
            let bytes = serde_json::to_vec(call.data()).unwrap();
            let mut guard = state.lock().unwrap();
            let (host, read, write, calc) = &mut *guard;
            let ids = vec!["adult1".into(), "adult2".into(), "child".into()];
            match page::dispatch_json(
                host,
                call.name(),
                call.is_post(),
                read,
                write,
                calc,
                APP,
                "synthetic",
                "source",
                &ids,
                &bytes,
            ) {
                Ok(value) => call.resolve(serde_json::from_slice::<Value>(&value).unwrap()),
                Err(error) => {
                    eprintln!("HOSTCALL_DENIED {error}");
                    call.reject(error)
                }
            }
        });
    }
    let bundle = Bundle::source(rendered_source)
        .with_capabilities_json(rendered_caps.as_deref())
        .unwrap();
    let mut cfg = EngineConfig::new(bundle);
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.host = channel;
    let mut page = Headless::start(cfg).unwrap();
    page.wait_for("Ready").unwrap();
    let input = initial_input();
    {
        let mut guard = state.lock().unwrap();
        let (host, read, _, _) = &mut *guard;
        let saved = host.execute(|s| s.open_draft(read, APP)).unwrap().unwrap();
        assert_eq!(saved.0, "Local title");
        assert_eq!(saved.2, input);
        host.execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
            .unwrap();
    }
    page.drag(
        "label:Equal weights",
        Point::new(Points(30.), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    page.wait_for("Ready").unwrap();
    {
        let mut guard = state.lock().unwrap();
        let (host, read, _, _) = &mut *guard;
        let saved = host.execute(|s| s.open_draft(read, APP)).unwrap().unwrap();
        let value: Value = serde_json::from_str(&saved.2).unwrap();
        assert_eq!(saved.0, "Local title");
        assert_eq!(value["weights"][0], value["weights"][1]);
        assert_eq!(value["weights"][1], value["weights"][2]);
        assert_ne!(saved.2, input);
    }
    let db = open_read_only(&ctx.install.join("state.sqlite"));
    let healthy: i64 = db
        .query_row(
            "SELECT count(*) FROM startup_attempts WHERE user=?1 AND app=?2 AND request=?3 AND outcome='healthy'",
            params![USER, APP, REQ],
            |r| r.get(0),
        )
        .unwrap();
    let current: Vec<u8> = db
        .query_row(
            "SELECT package FROM current_versions WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(healthy, 1);
    assert_eq!(current, ctx.arts.v2);
    println!(
        "PAGE_OK pid={} title=Local_title healthy=1 slider_equal=true signer_only_denied={signer_only_denied} source_from_prepared=true",
        std::process::id()
    );
}
