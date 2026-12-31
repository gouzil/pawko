//! File-backed synthetic Head adapter copied verbatim from task-a0b854a2883a (lines 75-613); test-only, not a production signer/anchor.
#![allow(dead_code)]
use super::*;
use pawko_personal_shared::experimental_activation::{
    ActivationHead, ApprovalLease, ApprovalPublication, DOMAIN,
};
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn digest_bytes(bytes: &[u8]) -> [u8; 32] {
    digest(bytes)
}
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
pub(crate) struct HeadFiles {
    dir: PathBuf,
    user: String,
    device: String,
    install: String,
}
#[cfg(feature = "experimental")]
impl HeadFiles {
    pub(crate) fn new(dir: PathBuf, user: String, device: String, install: String) -> Self {
        Self {
            dir,
            user,
            device,
            install,
        }
    }
    pub(crate) fn initialize(&self) {
        fs::create_dir(&self.dir).unwrap();
        self.write_record(
            &serde_json::to_vec(&json!({
                "domain": DOMAIN, "version": 0, "phase": "initialized",
                "user": self.user, "device": self.device, "installation": self.install,
            })).unwrap(),
            0,
        ).unwrap();
    }

    fn accepted_decision(
        &self, prior: (u64, [u8; 32]), approved: &[u8],
    ) -> Result<(), String> {
        let next = prior.0.checked_add(1).ok_or("approval version overflow")?;
        let accepted = self.accepted_at(&self.user, &self.device, &self.install, next)?;
        if self.pointer()? != (next, accepted.0)
            || self.accepted_at(&self.user, &self.device, &self.install, prior.0)?.0 != prior.1
            || accepted.1 != approved
        {
            return Err("accepted approval mismatch".into());
        }
        Ok(())
    }

    fn decision(&self, prior: (u64, [u8; 32]), request: &str) -> Result<Vec<u8>, String> {
        let approval: Value = serde_json::from_slice(
            &fs::read(self.dir.join("decision.json")).map_err(|_| "approval unavailable")?,
        ).map_err(|_| "bad approval")?;
        if approval["prior"] != json!(prior)
            || approval["approved"] != true
            || approval["request"] != request
        {
            return Err("approval scope mismatch".into());
        }
        serde_json::to_vec(&approval["record"]).map_err(|_| "bad approval".into())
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
pub(crate) fn append_accepted_record(dir: &Path, raw: &[u8], version: u64) -> Result<(), String> {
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
    fn approval_publication(
        &self, prior: (u64, [u8; 32]), approved: &[u8],
    ) -> Result<ApprovalPublication, String> {
        self.accepted_decision(prior, approved)?;
        Ok(ApprovalPublication::Accepted)
    }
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
pub(crate) fn append_log(dir: &Path, entry: &Value) {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("publishes.log"))
        .unwrap();
    writeln!(file, "{entry}").unwrap();
}

impl pawko_personal_shared::experimental_activation::UpgradeAuthority for HeadFiles {
    fn approved_upgrade(&self, prior: (u64, [u8; 32]), request: &str) -> Result<Vec<u8>, String> {
        if self.pointer()? != prior {
            return Err("approval scope mismatch".into());
        }
        self.decision(prior, request)
    }

    fn approved_first(&self, initial: [u8; 32], request: &str) -> Result<Vec<u8>, String> {
        let _cas = CasLock::acquire(&self.dir).map_err(|_| "approval unavailable")?;
        let prior = (0, initial);
        if self.pointer()? != prior
            || fs::read_to_string(self.dir.join("accepted.log")).map_err(|_| "missing history")?
                .lines().count() != 1
            || fs::read_dir(&self.dir).map_err(|_| "missing history")?
                .collect::<Result<Vec<_>, _>>().map_err(|_| "missing history")?
                .iter().filter(|entry| entry.file_name().to_string_lossy().starts_with("record-"))
                .count() != 1
        {
            return Err("first initialization unsettled".into());
        }
        self.decision(prior, request)
    }

    fn hold_accepted_approval<'a>(
        &'a self, prior: (u64, [u8; 32]), approved: &[u8],
    ) -> Result<Box<dyn ApprovalLease + 'a>, String> {
        let lease = AcceptedApproval {
            head: self,
            prior,
            approved: approved.to_vec(),
            _cas: CasLock::acquire(&self.dir).map_err(|_| "approval unavailable")?,
        };
        lease.check()?;
        Ok(Box::new(lease))
    }
}

struct AcceptedApproval<'a> {
    head: &'a HeadFiles,
    prior: (u64, [u8; 32]),
    approved: Vec<u8>,
    _cas: CasLock,
}

impl ApprovalLease for AcceptedApproval<'_> {
    fn check(&self) -> Result<(), String> {
        self.head.accepted_decision(self.prior, &self.approved)?;
        let record: Value = serde_json::from_slice(&self.approved).map_err(|_| "bad approval")?;
        let request = record["request"].as_str().ok_or("bad approval")?;
        if self.head.decision(self.prior, request)? != self.approved {
            return Err("approval changed".into());
        }
        Ok(())
    }
}
