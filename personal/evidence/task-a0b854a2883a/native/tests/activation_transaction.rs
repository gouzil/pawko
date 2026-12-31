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
#[cfg(feature = "experimental")]
use pawko_personal_shared::experimental_activation::RecoveryOutcome;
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

const SIGNED_COUNT: usize = if cfg!(feature = "upgrade") { 4 } else { 3 };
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
        append_accepted_record(&self.dir, raw, version).map_err(|_| ())?;
        Ok(digest_hex)
    }
}
#[cfg(feature = "experimental")]
fn append_accepted_record(dir: &Path, raw: &[u8], version: u64) -> Result<(), String> {
    let value: Value =
        serde_json::from_slice(raw).map_err(|_| "bad accepted record".to_string())?;
    let entry = json!({
        "version": version,
        "digest": hash(raw),
        "phase": value["phase"].as_str().unwrap_or(""),
        "operation": value["operation"].as_str().unwrap_or(""),
    });
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("accepted.log"))
        .map_err(|_| "head history unavailable".to_string())?;
    writeln!(file, "{entry}").map_err(|_| "head history unavailable".to_string())?;
    file.sync_all()
        .map_err(|_| "head history unavailable".to_string())?;
    Ok(())
}

#[cfg(feature = "experimental")]
fn verify_head_proof(
    dir: &Path,
    user: &str,
    device: &str,
    install: &str,
    approved_version: u64,
    approved_digest: &[u8; 32],
    operation: &str,
) -> Result<(), String> {
    let pointer: Value = serde_json::from_slice(
        &fs::read(dir.join("head.json")).map_err(|_| "head proof pointer mismatch")?,
    )
    .map_err(|_| "head proof pointer mismatch")?;
    let version = pointer["version"]
        .as_u64()
        .ok_or("head proof pointer mismatch")?;
    let digest: [u8; 32] = serde_json::from_value(pointer["digest"].clone())
        .map_err(|_| "head proof pointer mismatch")?;
    if version != approved_version || &digest != approved_digest {
        return Err("head proof pointer mismatch".into());
    }
    let approved_hex = hex_bytes(approved_digest);
    let raw = fs::read(dir.join(format!("record-{approved_hex}")))
        .map_err(|_| "head proof history missing")?;
    if hash(&raw) != approved_hex {
        return Err("head proof history mismatch".into());
    }
    let approved: Value =
        serde_json::from_slice(&raw).map_err(|_| "head proof history mismatch")?;
    if approved["version"].as_u64() != Some(approved_version)
        || approved["phase"].as_str() != Some("approved")
        || approved["installation"].as_str() != Some(install)
        || approved["user"].as_str() != Some(user)
        || approved["device"].as_str() != Some(device)
        || approved["operation"].as_str() != Some(operation)
    {
        return Err("head proof history mismatch".into());
    }
    let log = fs::read_to_string(dir.join("accepted.log"))
        .map_err(|_| "head proof history missing")?;
    let mut entries: Vec<(u64, String)> = Vec::new();
    for line in log.lines().filter(|line| !line.trim().is_empty()) {
        let entry: Value =
            serde_json::from_str(line).map_err(|_| "head proof history mismatch")?;
        let entry_version = entry["version"]
            .as_u64()
            .ok_or("head proof history mismatch")?;
        let entry_digest = entry["digest"]
            .as_str()
            .ok_or("head proof history mismatch")?
            .to_owned();
        let entry_phase = entry["phase"]
            .as_str()
            .ok_or("head proof history mismatch")?;
        let entry_operation = entry["operation"]
            .as_str()
            .ok_or("head proof history mismatch")?;
        let record = fs::read(dir.join(format!("record-{entry_digest}")))
            .map_err(|_| "head proof history missing")?;
        if hash(&record) != entry_digest {
            return Err("head proof history mismatch".into());
        }
        let value: Value =
            serde_json::from_slice(&record).map_err(|_| "head proof history mismatch")?;
        if value["version"].as_u64() != Some(entry_version)
            || value["phase"].as_str() != Some(entry_phase)
            || value["operation"].as_str() != Some(entry_operation)
            || value["installation"].as_str() != Some(install)
            || value["user"].as_str() != Some(user)
            || value["device"].as_str() != Some(device)
        {
            return Err("head proof history mismatch".into());
        }
        entries.push((entry_version, entry_digest));
    }
    if entries.is_empty() {
        return Err("head proof history missing".into());
    }
    for (entry_version, entry_digest) in &entries {
        if *entry_version > approved_version
            || (*entry_version == approved_version && entry_digest != &approved_hex)
        {
            return Err("head proof publication accepted".into());
        }
    }
    let last = entries.last().unwrap();
    if last.0 != approved_version || last.1 != approved_hex {
        return Err("head proof history mismatch".into());
    }
    // Any staged or orphan record for this installation beyond the approved
    // predecessor is a publication that may still complete.
    let mut names: Vec<_> = fs::read_dir(dir)
        .map_err(|_| "head proof history missing")?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()
        .map_err(|_| "head proof history missing")?;
    names.sort();
    for path in names {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if !name.starts_with("record-") {
            continue;
        }
        let record = fs::read(&path).map_err(|_| "head proof history missing")?;
        let value: Value =
            serde_json::from_slice(&record).map_err(|_| "head proof history mismatch")?;
        if value["installation"].as_str() != Some(install)
            || value["user"].as_str() != Some(user)
            || value["device"].as_str() != Some(device)
        {
            continue;
        }
        let record_version = value["version"]
            .as_u64()
            .ok_or("head proof history mismatch")?;
        let record_digest = hash(&record);
        if record_version > approved_version
            || (record_version == approved_version && record_digest != approved_hex)
        {
            return Err("head proof publication accepted".into());
        }
    }
    Ok(())
}

#[cfg(feature = "experimental")]
struct HeadProofGuard {
    dir: PathBuf,
    user: String,
    device: String,
    install: String,
    approved_version: u64,
    approved_digest: [u8; 32],
    operation: String,
    _cas: CasLock,
}

#[cfg(feature = "experimental")]
impl pawko_personal_shared::experimental_activation::ActivationHeadProof for HeadProofGuard {
    fn check(&self) -> Result<(), String> {
        verify_head_proof(
            &self.dir,
            &self.user,
            &self.device,
            &self.install,
            self.approved_version,
            &self.approved_digest,
            &self.operation,
        )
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
    #[cfg(feature = "receipts")]
    fn approval_publication(&self, prior: (u64,[u8;32]), approved: &[u8])
        -> Result<pawko_personal_shared::experimental_activation::ApprovalPublication,String> {
        upgrade::receipt::publication(self, prior, approved)
    }
    #[cfg(feature = "upgrade")]
    fn accepted_at(
        &self,
        user: &str,
        device: &str,
        install: &str,
        version: u64,
    ) -> Result<([u8; 32], Vec<u8>), String> {
        let log =
            fs::read_to_string(self.dir.join("accepted.log")).map_err(|_| "missing history")?;
        let mut found = None;
        for line in log.lines() {
            let entry: Value = serde_json::from_str(line).map_err(|_| "invalid history")?;
            if entry["version"] == version {
                if found.is_some() {
                    return Err("ambiguous history".into());
                }
                let bytes = self.read_record(
                    user,
                    device,
                    install,
                    entry["digest"].as_str().ok_or("invalid history")?,
                )?;
                found = Some((digest_bytes(&bytes), bytes));
            }
        }
        found.ok_or_else(|| "missing history".into())
    }
    fn prove_no_accepted_publication<'a>(
        &'a self,
        user: &str,
        device: &str,
        install: &str,
        approved_version: u64,
        approved_digest: &[u8; 32],
        operation: &str,
    ) -> Result<
        Box<dyn pawko_personal_shared::experimental_activation::ActivationHeadProof + 'a>,
        String,
    > {
        if user != self.user || device != self.device || install != self.install {
            return Err("head proof scope mismatch".into());
        }
        let fault_path = self.dir.join("fault-proof");
        if let Ok(fault) = fs::read_to_string(&fault_path) {
            let _ = fs::remove_file(&fault_path);
            if fault.trim() == "unavailable" {
                return Err("head proof unavailable".into());
            }
        }
        let cas = CasLock::acquire(&self.dir).map_err(|_| "head proof unavailable".to_string())?;
        let guard = HeadProofGuard {
            dir: self.dir.clone(),
            user: self.user.clone(),
            device: self.device.clone(),
            install: self.install.clone(),
            approved_version,
            approved_digest: *approved_digest,
            operation: operation.to_owned(),
            _cas: cas,
        };
        pawko_personal_shared::experimental_activation::ActivationHeadProof::check(&guard)?;
        Ok(Box::new(guard))
    }
}
#[cfg(feature = "experimental")]
struct NoProofHead {
    inner: HeadFiles,
}
#[cfg(feature = "experimental")]
impl pawko_personal_shared::experimental_activation::ActivationHead for NoProofHead {
    fn read(
        &self,
        user: &str,
        device: &str,
        install: &str,
    ) -> Result<(u64, [u8; 32], Vec<u8>), String> {
        self.inner.read(user, device, install)
    }
    fn read_record(
        &self,
        user: &str,
        device: &str,
        install: &str,
        digest: &str,
    ) -> Result<Vec<u8>, String> {
        self.inner.read_record(user, device, install, digest)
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
        #[cfg(feature = "receipts")]
        if kind == "other" && fault.as_deref() == Some("unknown-nowrite") {
            // Test-only final negative receipt from the serialized CAS adapter.
            fs::write(self.dir.join("settled.json"), json!({"prior":expected,"proposed":hash(record)}).to_string())
                .map_err(|_| PublishError::Unavailable)?;
        }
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
fn assert_recovered(sc: &Scenario, outcome: &str, change: &str) {
    let out = child_ok("recover", &sc.envs(), "RECOVERED ");
    let head = head_snapshot(&sc.head);
    let marker = snapshot(&sc.install).marker.unwrap();
    assert_eq!(head.phase, "confirmed");
    assert_eq!(head.pending_digest.as_ref(), Some(&marker.1));
    assert_eq!(marker.4, 2);
    let expected = format!(
        "RECOVERED {outcome} version={} digest={} build={} pending_digest={} {change}",
        head.version, head.digest, marker.4, marker.1
    );
    let lines: Vec<_> = out.lines().filter(|line| line.starts_with("RECOVERED ")).collect();
    assert_eq!(lines, [expected.as_str()], "{out}");
    println!("{expected}");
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

#[cfg(feature = "experimental")]
fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let target = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[cfg(feature = "experimental")]
fn audit_rows(install: &Path) -> Vec<Value> {
    let db = open_read_only(&install.join("state.sqlite"));
    if !table_exists(&db, "experimental_fence_audit") {
        return Vec::new();
    }
    let mut stmt = db
        .prepare("SELECT user,app,request,operation,previous_state,approved_version,approved_digest,authorization_action,authorization_page,task,authority_generation FROM experimental_fence_audit ORDER BY id")
        .unwrap();
    stmt.query_map([], |r| {
        Ok(json!({
            "user": r.get::<_, String>(0)?,
            "app": r.get::<_, String>(1)?,
            "request": r.get::<_, String>(2)?,
            "operation": r.get::<_, String>(3)?,
            "previous_state": r.get::<_, String>(4)?,
            "approved_version": r.get::<_, i64>(5)?,
            "approved_digest": r.get::<_, String>(6)?,
            "authorization_action": r.get::<_, String>(7)?,
            "authorization_page": r.get::<_, String>(8)?,
            "task": r.get::<_, String>(9)?,
            "authority_generation": r.get::<_, i64>(10)?,
        }))
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

#[cfg(feature = "experimental")]
fn ordinary_denials(
    sc: &Scenario,
    arts: &Artifacts,
    expected_upgrade: &str,
    expected_reopen: &str,
) {
    let td = sc.install.join("trust");
    let t = TrustInput {
        directory: &td,
        root: &arts.root,
        approved: &arts.approved,
        runtime: "0.11.1",
    };
    let mut h = open_host(&sc.install);
    let p = issue(&mut h, "version.preview", "good", BASE_REQ);
    assert_eq!(
        h.execute(|s| s.preview_candidate(&p, APP, BASE_REQ, &arts.v2, &arts.hash2, &t))
            .unwrap_err(),
        expected_upgrade
    );
    h.recover().unwrap();
    let e = issue(&mut h, "version.enable", "good", BASE_REQ);
    assert_eq!(
        h.execute(|s| s.prepare_recovery(&e, APP, BASE_REQ, &arts.hash2, &t))
            .unwrap_err(),
        expected_upgrade
    );
    h.recover().unwrap();
    let e = issue(&mut h, "version.enable", "good", BASE_REQ);
    assert_eq!(
        h.execute(|s| s.resume_recovery(&e, APP, BASE_REQ, &arts.hash2, &t))
            .unwrap_err(),
        expected_upgrade
    );
    h.recover().unwrap();
    let o = issue(&mut h, "version.open", PAGE, REQ);
    assert_eq!(
        h.execute(|s| s.reopen_version(&o, APP, &arts.hash2, &t))
            .unwrap_err(),
        expected_reopen
    );
    h.recover().unwrap();
    let st = issue(&mut h, "version.start", PAGE, REQ);
    let op = issue(&mut h, "version.open", PAGE, REQ);
    assert_eq!(
        h.execute(|s| s.begin_start(&st, &op, APP, &arts.hash2, "ordinary-start", &t))
            .err()
            .expect("ordinary start unexpectedly succeeded"),
        expected_reopen
    );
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
    assert_eq!(signer_report["packages_signed"], SIGNED_COUNT);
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
        "SIGNER_ISOLATION packages_signed={SIGNED_COUNT} keys_persisted=false signer_pid={} builder_pid={} public_files={}",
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

    #[cfg(feature = "upgrade")]
    upgrade::upgrade_matrix(job, arts);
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
    ordinary_denials(
        &sc,
        arts,
        "confirmed experimental activation requires protected upgrade",
        "confirmed experimental activation requires protected reopen",
    );
    assert_recovered(&sc, "confirmed", "fence_changed=false");
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 3);
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    println!("CONFIRMED_ORDINARY_UPGRADE_STILL_BLOCKED reason=no_independent_head_on_default_path");

    // Protected reopen/start; default reopen/start and ordinary change all deny.
    let out = child_ok("reopen", &sc.envs(), "REOPENED");
    println!("{}", out.lines().find(|l| l.contains("REOPENED")).unwrap());
    let out = child_ok(
        "default_reopen_error",
        &sc.with(
            "PAWKO_ACT_EXPECT_ERROR",
            "confirmed experimental activation requires protected reopen",
        ),
        "REOPEN_ERROR",
    );
    assert!(out.contains("confirmed experimental activation requires protected reopen"));
    let out = child_ok(
        "start_error",
        &sc.with2(
            "PAWKO_ACT_START_KIND",
            "default",
            "PAWKO_ACT_EXPECT_ERROR",
            "confirmed experimental activation requires protected reopen",
        ),
        "START_ERROR",
    );
    assert!(out.contains("attempts=0"));
    let out = child_ok(
        "ordinary_change_error",
        &sc.with(
            "PAWKO_ACT_EXPECT_ORDINARY",
            "confirmed experimental activation requires protected upgrade",
        ),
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
    ordinary_denials(
        &sc,
        arts,
        "protected activation requires recovery",
        "protected reopen required",
    );
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert_eq!(publishes(&sc.head).len(), 2);
    println!("UNCONFIRMED_ORDINARY_UPGRADE_BLOCKED reason=activation_not_confirmed");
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

    // ------------------------- lost receipt: ordinary retry blocks, recovery confirms
    let sc = setup_scenario(job, "lost-receipt-retry", arts);
    let out = run_child("activate_crash_after_commit", &sc.envs());
    assert_eq!(out.status.code(), Some(73), "{}", output_text(&out));
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "explicit confirmation required"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 2, "ordinary retry published confirmation");
    assert_eq!(head_snapshot(&sc.head).version, 2);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert_recovered(&sc, "pending_confirmed", "changed=true");
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 3);
    assert_eq!(log[2]["phase"], "confirmed");
    assert_eq!(log[2]["outcome"], "ok");
    let head_after = head_snapshot(&sc.head);
    assert_eq!(head_after.version, 3);
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    let marker_digest = snap.marker.as_ref().unwrap().1.clone();
    assert_eq!(head_after.pending_digest.as_deref(), Some(marker_digest.as_str()));
    println!("LOST_RECEIPT_RETRY_RECONCILED ordinary_retry_blocked=true recover_confirmed_once=true activation=1");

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
    let out = child_ok(
        "recover_error",
        &sc.with(
            "PAWKO_ACT_EXPECT_ERROR",
            "activation evidence conflict: protected base mismatch",
        ),
        "RECOVER_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), before, "after-accept recovery republished");
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 0);
    assert_eq!(snap.current_build, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert!(audit_rows(&sc.install).is_empty());
    println!("AFTER_ACCEPT_UNKNOWN_BLOCKED no_republish=true no_activation=true attempts=0");
    println!("TRUST_AHEAD_SQLITE_UNCOMMITTED_CONFLICT_BLOCKED recover=conflict clear=denied");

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

    // ---------------------------------------------------------- torn pending record
    let sc = setup_scenario(job, "torn-pending", arts);
    add_fault(&sc.head, "pending", "torn-pending");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "pending head mismatch"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 2);
    assert_eq!(head.phase, "activation_pending");
    assert_eq!(
        head.pending_digest.as_deref(),
        Some(hash(b"torn-pending").as_str())
    );
    let log = publishes(&sc.head);
    assert_eq!(log.len(), 2);
    assert_eq!(log[1]["outcome"], "ok");
    assert_eq!(log[1]["written_digest"], head.digest);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    let text = inspect_scenario(&sc, "error");
    assert!(text.contains("activation evidence unavailable"), "{text}");
    let out = child_ok(
        "recover_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected record invalid"),
        "RECOVER_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    assert!(audit_rows(&sc.install).is_empty());
    println!("TORN_PENDING_DENIED malformed_pending=1 publish=0 activation=0 clear=denied");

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
        let out = child_ok(
            "recover_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", expected),
            "RECOVER_ERROR",
        );
        assert!(out.contains("HOST_BLOCKED"));
        let out = child_ok(
            "clear_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
            "CLEAR_ERROR",
        );
        assert!(out.contains("HOST_BLOCKED"));
        assert!(audit_rows(&sc.install).is_empty());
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

    // ------------------------------------------- recovery: confirmed fence only
    let sc = setup_scenario(job, "recover-confirmed-fence-only", arts);
    add_fault(&sc.head, "confirm", "unknown-write");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(head_snapshot(&sc.head).version, 3);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert_eq!(publishes(&sc.head).len(), 3);
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "explicit confirmation required"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert_eq!(publishes(&sc.head).len(), 3);
    let head_tree = tree_hashes(&sc.head);
    let trust_tree = tree_hashes(&sc.install.join("trust"));
    assert_recovered(&sc, "confirmed", "fence_changed=true");
    let head_after = head_snapshot(&sc.head);
    let snap_after = snapshot(&sc.install);
    let marker_digest = snap_after.marker.as_ref().unwrap().1.clone();
    assert_eq!(head_after.pending_digest.as_deref(), Some(marker_digest.as_str()));
    assert_eq!(publishes(&sc.head).len(), 3);
    assert_eq!(tree_hashes(&sc.head), head_tree);
    assert_eq!(tree_hashes(&sc.install.join("trust")), trust_tree);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    assert_eq!(snap_after.activation_rows, 1);
    assert!(audit_rows(&sc.install).is_empty());
    assert_recovered(&sc, "confirmed", "fence_changed=false");
    assert_eq!(publishes(&sc.head).len(), 3);
    println!("RECOVER_CONFIRMED_FENCE_ONLY publish=0 fence_changed=true idempotent=true");

    // ------------------------- recovery uncommitted approved, clear, then retry
    let sc = setup_scenario(job, "recover-clear-nowrite", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(head_snapshot(&sc.head).version, 1);
    assert_eq!(head_snapshot(&sc.head).phase, "approved");
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    let head_tree = tree_hashes(&sc.head);
    let trust_tree = tree_hashes(&sc.install.join("trust"));
    let out = child_ok(
        "recover_error",
        &sc.with(
            "PAWKO_ACT_EXPECT_ERROR",
            "activation uncommitted: approved head with started fence",
        ),
        "RECOVER_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(tree_hashes(&sc.head), head_tree);
    assert_eq!(tree_hashes(&sc.install.join("trust")), trust_tree);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    println!("RECOVER_UNCOMMITTED_APPROVED_BLOCKED publish=0 fence_unchanged=true");
    let out = child_ok("clear", &sc.envs(), "CLEARED");
    println!("{}", out.lines().find(|l| l.contains("CLEARED")).unwrap());
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(tree_hashes(&sc.head), head_tree);
    assert_eq!(tree_hashes(&sc.install.join("trust")), trust_tree);
    assert_eq!(attempt_state(&sc.install), None);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 0);
    assert_eq!(snap.current_build, 1);
    assert_eq!(snap.request_status, "chat_claimed");
    assert_eq!(snap.intent_rows, 1);
    let audits = audit_rows(&sc.install);
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0]["user"], USER);
    assert_eq!(audits[0]["app"], APP);
    assert_eq!(audits[0]["request"], REQ);
    assert_eq!(audits[0]["operation"], head_snapshot(&sc.head).operation);
    assert_eq!(audits[0]["previous_state"], "started");
    assert_eq!(audits[0]["approved_version"], 1);
    assert_eq!(audits[0]["approved_digest"], head_snapshot(&sc.head).digest);
    assert_eq!(audits[0]["authorization_action"], "version.clear_activation_fence");
    assert_eq!(audits[0]["authorization_page"], PAGE);
    assert_eq!(audits[0]["task"], REQ);
    println!("CLEAR_FENCE_AUDIT_OK rows=1 floor_unchanged=1 head_unchanged=true activation=0");
    let out = child_ok("activate", &sc.envs(), "ACTIVATED changed=true");
    println!("{}", out.lines().find(|l| l.contains("ACTIVATED")).unwrap());
    assert_eq!(publishes(&sc.head).len(), 4);
    assert_eq!(head_snapshot(&sc.head).version, 3);
    assert_eq!(head_snapshot(&sc.head).phase, "confirmed");
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    let snap = snapshot(&sc.install);
    assert_eq!(snap.activation_rows, 1);
    assert_eq!(snap.current_build, 2);
    assert_eq!(snap.request_status, "enabled");
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    assert_eq!(audit_rows(&sc.install).len(), 1);
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        assert!(
            db.execute("UPDATE experimental_fence_audit SET previous_state='tampered'", [])
                .is_err(),
            "audit update succeeded"
        );
        assert!(
            db.execute("DELETE FROM experimental_fence_audit", []).is_err(),
            "audit delete succeeded"
        );
    }
    assert_eq!(audit_rows(&sc.install).len(), 1);
    println!("CLEAR_THEN_NORMAL_RETRY_OK pending_plus_confirm=2 activation=1 floor=2 audit=1 immutable=true");

    // ----------------------------- recovery uncommitted pending (unknown write)
    let sc = setup_scenario(job, "recover-uncommitted-write", arts);
    add_fault(&sc.head, "pending", "unknown-write");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(head_snapshot(&sc.head).version, 2);
    assert_eq!(head_snapshot(&sc.head).phase, "activation_pending");
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    let out = child_ok(
        "recover_error",
        &sc.with(
            "PAWKO_ACT_EXPECT_ERROR",
            "activation uncommitted: pending head without committed activation",
        ),
        "RECOVER_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    println!("RECOVER_UNCOMMITTED_PENDING_BLOCKED publish=0 activation=0 clear=denied");

    // ---------------------------------------------- recovery/clear: missing Head
    let sc = setup_scenario(job, "recover-missing-head", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    fs::remove_file(sc.head.join("head.json")).unwrap();
    let out = child_ok(
        "recover_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected head unavailable"),
        "RECOVER_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "protected head unavailable"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    println!("RECOVER_MISSING_HEAD_DENIED publish=0 fence=started clear=denied");

    // ---------------------- clearing negative proof: rollback + missing history
    let sc = setup_scenario(job, "clear-proof-rollback", arts);
    let approved_pointer = fs::read(sc.head.join("head.json")).unwrap();
    add_fault(&sc.head, "pending", "unknown-write");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(head_snapshot(&sc.head).phase, "activation_pending");
    let pending_digest = publishes(&sc.head)[1]["written_digest"]
        .as_str()
        .unwrap()
        .to_owned();
    // Simulate a pointer rollback that hides the accepted pending record.
    fs::write(sc.head.join("head.json"), &approved_pointer).unwrap();
    let rolled = head_snapshot(&sc.head);
    assert_eq!(rolled.version, 1);
    assert_eq!(rolled.phase, "approved");
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "head proof publication accepted"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(publishes(&sc.head).len(), 2);
    // Remove the accepted pending record so history cannot be verified either.
    fs::remove_file(sc.head.join(format!("record-{pending_digest}"))).unwrap();
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "head proof history missing"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    println!("CLEAR_PROOF_ROLLBACK_HISTORY_DENIED rollback=accepted missing=history fence=started audit=0");

    // ------------------------------------------ clearing negative proof failures
    let sc = setup_scenario(job, "clear-proof-unavailable", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    fs::write(sc.head.join("fault-proof"), b"unavailable").unwrap();
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "head proof unavailable"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(publishes(&sc.head).len(), 2);
    println!("CLEAR_PROOF_UNAVAILABLE_DENIED fence=started audit=0 publish=2");

    let sc = setup_scenario(job, "clear-noproof", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let out = child_ok("clear_noproof", &sc.envs(), "CLEAR_PROOF_DENIED");
    println!("{}", out.lines().find(|l| l.contains("CLEAR_PROOF_DENIED")).unwrap());
    assert!(out.contains("default_deny=true"));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(publishes(&sc.head).len(), 2);

    let sc = setup_scenario(job, "clear-proof-concurrent", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let out = child_ok("clear_hook", &sc.envs(), "CLEAR_PROOF_CONCURRENT_DENIED");
    println!("{}", out.lines().find(|l| l.contains("CLEAR_PROOF_CONCURRENT_DENIED")).unwrap());
    assert!(out.contains("exclusion_held=true"));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(publishes(&sc.head).len(), 2);
    println!("CLEAR_PROOF_CONCURRENT_ROLLBACK fence=started audit=0 publish=2");

    // ------------------------------------------------ audit failure must roll back
    let sc = setup_scenario(job, "clear-audit-failure", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE experimental_fence_audit (id INTEGER PRIMARY KEY AUTOINCREMENT,user TEXT NOT NULL,app TEXT NOT NULL,request TEXT NOT NULL,operation TEXT NOT NULL,previous_state TEXT NOT NULL,approved_version INTEGER NOT NULL,approved_digest TEXT NOT NULL,authorization_action TEXT NOT NULL,authorization_page TEXT NOT NULL,task TEXT NOT NULL,authority_generation INTEGER NOT NULL); CREATE TRIGGER fail_audit BEFORE INSERT ON experimental_fence_audit BEGIN SELECT RAISE(ABORT,'synthetic audit failure'); END;").unwrap();
    }
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "synthetic audit failure"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    println!("CLEAR_AUDIT_FAILURE_ROLLBACK fence_preserved=true audit_rows=0 publish=2");

    let sc = setup_scenario(job, "clear-audit-ignore", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE experimental_fence_audit (id INTEGER PRIMARY KEY AUTOINCREMENT,user TEXT NOT NULL,app TEXT NOT NULL,request TEXT NOT NULL,operation TEXT NOT NULL,previous_state TEXT NOT NULL,approved_version INTEGER NOT NULL,approved_digest TEXT NOT NULL,authorization_action TEXT NOT NULL,authorization_page TEXT NOT NULL,task TEXT NOT NULL,authority_generation INTEGER NOT NULL); CREATE TRIGGER ignore_audit BEFORE INSERT ON experimental_fence_audit BEGIN SELECT RAISE(IGNORE); END;").unwrap();
    }
    let out = child_ok(
        "clear_error",
        &sc.with(
            "PAWKO_ACT_EXPECT_ERROR",
            "activation audit failed: no audit row inserted",
        ),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    println!("CLEAR_AUDIT_IGNORE_ROLLBACK fence_preserved=true audit_rows=0 publish=2");

    // ------------------------------------------------- clearing authorization denials
    let sc = setup_scenario(job, "clear-auth", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    for (mode, marker) in [
        ("recover_wrong_action", "RECOVER_AUTH_DENIED"),
        ("clear_wrong_action", "CLEAR_AUTH_DENIED"),
        ("clear_revoked", "CLEAR_AUTH_DENIED"),
        ("clear_wrong_scope", "CLEAR_SCOPE_DENIED"),
    ] {
        let out = child_ok(mode, &sc.envs(), marker);
        println!("{}", out.lines().find(|l| l.contains(marker)).unwrap());
        assert_eq!(attempt_state(&sc.install).as_deref(), Some("started"));
        assert!(audit_rows(&sc.install).is_empty());
        assert_eq!(publishes(&sc.head).len(), 2);
        assert_eq!(snapshot(&sc.install).activation_rows, 0);
    }
    println!("CLEAR_AUTH_DENIED wrong_action=true revoked=true wrong_scope=true fence=started audit=0");

    // ------------------------- simulated SQLite committed but trust floor behind
    let sc = setup_scenario(job, "trust-behind-sqlite", arts);
    let root_dir = job.join("scenarios/trust-behind-sqlite");
    let trust_dir = sc.install.join("trust");
    let backup = root_dir.join("trust-backup");
    copy_tree(&trust_dir, &backup);
    let out = child_ok("activate", &sc.envs(), "ACTIVATED changed=true");
    println!("{}", out.lines().find(|l| l.contains("ACTIVATED")).unwrap());
    assert_eq!(head_snapshot(&sc.head).phase, "confirmed");
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    fs::rename(&trust_dir, root_dir.join("trust-activated")).unwrap();
    fs::rename(&backup, &trust_dir).unwrap();
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    let head_tree = tree_hashes(&sc.head);
    let trust_tree = tree_hashes(&trust_dir);
    let out = child_ok(
        "recover_error",
        &sc.with(
            "PAWKO_ACT_EXPECT_ERROR",
            "activation evidence conflict: protected activation mismatch",
        ),
        "RECOVER_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 3);
    assert_eq!(tree_hashes(&sc.head), head_tree);
    assert_eq!(tree_hashes(&trust_dir), trust_tree);
    assert_eq!(attempt_state(&sc.install).as_deref(), Some("confirmed"));
    let out = child_ok(
        "clear_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation outcome unconfirmed"),
        "CLEAR_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 3);
    assert!(audit_rows(&sc.install).is_empty());
    assert_eq!(snapshot(&sc.install).activation_rows, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    println!("TRUST_BEHIND_SQLITE_CONFLICT_BLOCKED simulated=true publish=0 trust=1 activation=1 clear=denied");

    // ------------------------------------------- fence tampering blocks recovery/clear
    let sc = setup_scenario(job, "recovery-fence-tamper", arts);
    add_fault(&sc.head, "pending", "unknown-nowrite");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation head outcome unknown"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    let operation = head_snapshot(&sc.head).operation;
    let check_fence_rejected = |expected: &str| {
        let out = child_ok(
            "recover_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", expected),
            "RECOVER_ERROR",
        );
        assert!(out.contains("HOST_BLOCKED"));
        let out = child_ok(
            "clear_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", expected),
            "CLEAR_ERROR",
        );
        assert!(out.contains("HOST_BLOCKED"));
        assert_eq!(publishes(&sc.head).len(), 2);
        assert!(audit_rows(&sc.install).is_empty());
        assert_eq!(snapshot(&sc.install).activation_rows, 0);
        assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    };
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE experimental_attempts SET operation=?4 WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ, "00".repeat(32)],
        )
        .unwrap();
    }
    check_fence_rejected("activation attempt mismatch");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE experimental_attempts SET operation=?4,state='bogus' WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ, operation],
        )
        .unwrap();
    }
    check_fence_rejected("activation attempt mismatch");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE experimental_attempts SET state='confirmed' WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    check_fence_rejected("activation attempt mismatch");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "DELETE FROM experimental_attempts WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    check_fence_rejected("activation attempt missing");
    let out = child_ok(
        "activate_error",
        &sc.with("PAWKO_ACT_EXPECT_ERROR", "activation fence missing"),
        "ACTIVATE_ERROR",
    );
    assert!(out.contains("HOST_BLOCKED"));
    assert_eq!(publishes(&sc.head).len(), 2);
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(1));
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "INSERT INTO experimental_attempts(user,app,request,operation,state) VALUES(?1,?2,?3,?4,'started')",
            params![USER, APP, REQ, operation],
        )
        .unwrap();
    }
    let out = child_ok("clear", &sc.envs(), "CLEARED");
    assert!(out.contains("CLEARED"));
    assert_eq!(attempt_state(&sc.install), None);
    assert_eq!(audit_rows(&sc.install).len(), 1);
    println!("FENCE_TAMPER_RECOVERY_CLEAR_DENIED wrong_op=1 bogus=1 premature_confirmed=1 missing=1 repaired_clear=1");

    // ------------------------------- confirmed state fence tampering blocks reopen/start
    let sc = setup_scenario(job, "confirmed-fence-tamper", arts);
    let out = child_ok("activate", &sc.envs(), "ACTIVATED changed=true");
    println!("{}", out.lines().find(|l| l.contains("ACTIVATED")).unwrap());
    let head = head_snapshot(&sc.head);
    assert_eq!(head.version, 3);
    assert_eq!(head.phase, "confirmed");
    let operation = head.operation;
    let check_confirmed_fence_rejected = |expected: &str| {
        let out = child_ok(
            "reopen_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", expected),
            "REOPEN_ERROR",
        );
        assert!(!out.is_empty());
        let out = child_ok(
            "start_error",
            &sc.with2(
                "PAWKO_ACT_START_KIND",
                "experimental",
                "PAWKO_ACT_EXPECT_ERROR",
                expected,
            ),
            "START_ERROR",
        );
        assert!(out.contains("attempts=0"));
        let out = child_ok(
            "recover_error",
            &sc.with("PAWKO_ACT_EXPECT_ERROR", expected),
            "RECOVER_ERROR",
        );
        assert!(out.contains("HOST_BLOCKED"));
        let text = inspect_scenario(&sc, "error");
        assert!(text.contains(expected), "inspect: {text}");
        assert_eq!(publishes(&sc.head).len(), 3);
        assert_eq!(snapshot(&sc.install).activation_rows, 1);
        assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
        assert!(audit_rows(&sc.install).is_empty());
    };
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE experimental_attempts SET state='bogus' WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    check_confirmed_fence_rejected("activation attempt mismatch");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE experimental_attempts SET state='confirmed',operation=?4 WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ, "00".repeat(32)],
        )
        .unwrap();
    }
    check_confirmed_fence_rejected("activation attempt mismatch");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "DELETE FROM experimental_attempts WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ],
        )
        .unwrap();
    }
    check_confirmed_fence_rejected("activation attempt missing");
    {
        let db = Connection::open(sc.install.join("state.sqlite")).unwrap();
        db.execute(
            "INSERT INTO experimental_attempts(user,app,request,operation,state) VALUES(?1,?2,?3,?4,'confirmed')",
            params![USER, APP, REQ, operation],
        )
        .unwrap();
    }
    let out = child_ok("reopen", &sc.envs(), "REOPENED");
    println!("{}", out.lines().find(|l| l.contains("REOPENED")).unwrap());
    assert_recovered(&sc, "confirmed", "fence_changed=false");
    println!("CONFIRMED_FENCE_TAMPER_REOPEN_START_DENIED bogus=1 wrong_op=1 missing=1 repaired_reopen=1");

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
    println!("SIGNER_REPORT_UNCHANGED packages_signed={SIGNED_COUNT} no_resign=true public_artifacts_same=true");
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
        #[cfg(feature = "receipts")]
        "receipt_publish_exit" => upgrade::receipt::exit_after_cas(),
        #[cfg(feature = "receipts")]
        "receipt_interrupt" => upgrade::receipt::interrupt_after_ack(),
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
        "recover" => child_recover(false),
        #[cfg(feature = "experimental")]
        "recover_error" => child_recover(true),
        #[cfg(feature = "experimental")]
        "recover_wrong_action" => child_recover_wrong_action(),
        #[cfg(feature = "experimental")]
        "clear" => child_clear(false),
        #[cfg(feature = "experimental")]
        "clear_error" => child_clear(true),
        #[cfg(feature = "experimental")]
        "clear_wrong_action" => child_clear_wrong_action(),
        #[cfg(feature = "experimental")]
        "clear_revoked" => child_clear_revoked(),
        #[cfg(feature = "experimental")]
        "clear_wrong_scope" => child_clear_wrong_scope(),
        #[cfg(feature = "experimental")]
        "clear_noproof" => child_clear_noproof(),
        #[cfg(feature = "experimental")]
        "clear_hook" => child_clear_hook(),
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
    #[cfg(feature = "upgrade")]
    let three = make(APP, 3, &format!("{source2}\n// synthetic revision three"));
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
    #[cfg(feature = "upgrade")]
    fs::write(public.join("v3.nshpkg"), &three).unwrap();
    fs::write(public.join("bootstrap.nshpkg"), &bootstrap).unwrap();
    fs::write(public.join("bundle-1.js"), &source1).unwrap();
    fs::write(public.join("bundle-2.js"), &source2).unwrap();
    fs::write(public.join("capabilities.json"), caps.to_string()).unwrap();
    let report = json!({
        "pid": std::process::id(),
        "packages_signed": SIGNED_COUNT,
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
    #[cfg(feature = "upgrade")]
    let report = {
        let mut report = report;
        report["v3_sha256"] = json!(hash(&three));
        report
    };
    fs::write(public.join("signer-report.json"), serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    println!(
        "SIGNER_OK pid={} packages_signed={SIGNED_COUNT} keys_persisted=false v1={} v2={}",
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
    append_accepted_record(&head_dir, &raw, 1).unwrap();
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
fn child_recover(expect_error: bool) {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let e = issue(&mut h, "version.enable", PAGE, REQ);
    let result = h.recover_experimental(&e, APP, REQ, &ctx.arts.hash2, &t, &ctx.head);
    if expect_error {
        let needle = env::var("PAWKO_ACT_EXPECT_ERROR").unwrap();
        let error = result.expect_err("recovery unexpectedly succeeded");
        assert!(error.contains(&needle), "error {error:?} does not contain {needle:?}");
        let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
        assert_eq!(blocked, "host recovery required");
        println!("RECOVER_ERROR {error}");
        println!("HOST_BLOCKED after_error=true");
    } else {
        match result.unwrap() {
            RecoveryOutcome::Confirmed {
                version,
                digest,
                build,
                pending_digest,
                fence_changed,
            } => println!(
                "RECOVERED confirmed version={version} digest={digest} build={build} pending_digest={pending_digest} fence_changed={fence_changed}"
            ),
            RecoveryOutcome::PendingConfirmed {
                version,
                digest,
                build,
                pending_digest,
                changed,
            } => println!(
                "RECOVERED pending_confirmed version={version} digest={digest} build={build} pending_digest={pending_digest} changed={changed}"
            ),
        }
    }
}

#[cfg(feature = "experimental")]
fn child_recover_wrong_action() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let o = issue(&mut h, "version.open", PAGE, REQ);
    let error = h
        .recover_experimental(&o, APP, REQ, &ctx.arts.hash2, &t, &ctx.head)
        .expect_err("wrong action recovered");
    assert!(error.contains("stale or denied"), "{error}");
    let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
    assert_eq!(blocked, "host recovery required");
    println!("RECOVER_AUTH_DENIED action=version.open error={error}");
}

#[cfg(feature = "experimental")]
fn child_clear(expect_error: bool) {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let c = issue(&mut h, "version.clear_activation_fence", PAGE, REQ);
    let result = h.clear_experimental_fence(&c, APP, REQ, &ctx.arts.hash2, &t, &ctx.head);
    if expect_error {
        let needle = env::var("PAWKO_ACT_EXPECT_ERROR").unwrap();
        let error = result.expect_err("clear unexpectedly succeeded");
        assert!(error.contains(&needle), "error {error:?} does not contain {needle:?}");
        let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
        assert_eq!(blocked, "host recovery required");
        println!("CLEAR_ERROR {error}");
        println!("HOST_BLOCKED after_error=true");
    } else {
        result.unwrap();
        println!("CLEARED");
    }
}

#[cfg(feature = "experimental")]
fn child_clear_wrong_action() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let e = issue(&mut h, "version.enable", PAGE, REQ);
    let error = h
        .clear_experimental_fence(&e, APP, REQ, &ctx.arts.hash2, &t, &ctx.head)
        .expect_err("wrong action cleared fence");
    assert!(error.contains("stale or denied"), "{error}");
    let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
    assert_eq!(blocked, "host recovery required");
    println!("CLEAR_AUTH_DENIED action=version.enable error={error}");
}

#[cfg(feature = "experimental")]
fn child_clear_revoked() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let c = issue(&mut h, "version.clear_activation_fence", PAGE, REQ);
    h.execute(|s| s.revoke(&scope("version.clear_activation_fence", PAGE, REQ)))
        .unwrap();
    let error = h
        .clear_experimental_fence(&c, APP, REQ, &ctx.arts.hash2, &t, &ctx.head)
        .expect_err("revoked clear ticket succeeded");
    assert!(error.contains("stale or denied"), "{error}");
    let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
    assert_eq!(blocked, "host recovery required");
    println!("CLEAR_AUTH_DENIED revoked=true error={error}");
}

#[cfg(feature = "experimental")]
fn child_clear_wrong_scope() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let c = issue(&mut h, "version.clear_activation_fence", PAGE, "other-task");
    let error = h
        .clear_experimental_fence(&c, APP, REQ, &ctx.arts.hash2, &t, &ctx.head)
        .expect_err("wrong scope cleared fence");
    assert!(error.contains("clear scope mismatch"), "{error}");
    let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
    assert_eq!(blocked, "host recovery required");
    println!("CLEAR_SCOPE_DENIED error={error}");
}

#[cfg(feature = "experimental")]
fn child_clear_noproof() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let c = issue(&mut h, "version.clear_activation_fence", PAGE, REQ);
    let head = NoProofHead {
        inner: ctx.head.clone(),
    };
    let error = h
        .clear_experimental_fence(&c, APP, REQ, &ctx.arts.hash2, &t, &head)
        .expect_err("head without proof cleared fence");
    assert!(error.contains("head proof unsupported"), "{error}");
    let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
    assert_eq!(blocked, "host recovery required");
    println!("CLEAR_PROOF_DENIED default_deny=true error={error}");
}

#[cfg(feature = "experimental")]
fn child_clear_hook() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let c = issue(&mut h, "version.clear_activation_fence", PAGE, REQ);
    let head_dir = ctx.head.dir.clone();
    let error = h
        .clear_experimental_fence_hook(
            &c,
            APP,
            REQ,
            &ctx.arts.hash2,
            &t,
            &ctx.head,
            || {
                assert!(
                    head_dir.join("cas.lock").exists(),
                    "proof exclusion not held during commit"
                );
                let mut pointer: Value =
                    serde_json::from_slice(&fs::read(head_dir.join("head.json")).unwrap())
                        .unwrap();
                pointer["version"] = json!(pointer["version"].as_u64().unwrap() + 1);
                fs::write(
                    head_dir.join("head.json"),
                    serde_json::to_vec(&pointer).unwrap(),
                )
                .unwrap();
            },
        )
        .expect_err("concurrent Head change cleared fence");
    assert!(error.contains("head proof pointer mismatch"), "{error}");
    let blocked = h.execute(|_| Ok::<(), String>(())).unwrap_err();
    assert_eq!(blocked, "host recovery required");
    println!("CLEAR_PROOF_CONCURRENT_DENIED exclusion_held=true error={error}");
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
    let expected = env::var("PAWKO_ACT_EXPECT_ORDINARY")
        .unwrap_or_else(|_| "protected activation requires recovery".into());
    let p = issue(&mut h, "version.preview", "good", BASE_REQ);
    let error = h
        .execute(|s| s.preview_candidate(&p, APP, BASE_REQ, &ctx.arts.v2, &ctx.arts.hash2, &t))
        .unwrap_err();
    assert_eq!(error, expected);
    h.recover().unwrap();
    let e = issue(&mut h, "version.enable", "good", BASE_REQ);
    let error = h
        .execute(|s| s.resume_recovery(&e, APP, BASE_REQ, &ctx.arts.hash2, &t))
        .unwrap_err();
    assert_eq!(error, expected);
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

#[cfg(feature = "upgrade")]
#[path = "../../../task-e96c89e9d370/upgrade.rs"]
mod upgrade;
