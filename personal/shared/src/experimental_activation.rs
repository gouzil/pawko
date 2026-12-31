//! Experimental only. The host supplies a protected independent Head adapter;
//! all calls must hold the same authenticated installation lock.
use crate::{Ticket, conversation::BaseVersion, recovery::TrustInput};
use nsh_package::{HostProfile, VerifiedPackage};
use pawko_personal_trust::{StoreAccess, open_store};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

pub const DOMAIN: &str = "personal-build.v1";
pub const PHASE_APPROVED: &str = "approved";
pub const PHASE_PENDING: &str = "activation_pending";
pub const PHASE_CONFIRMED: &str = "confirmed";
const RECORD_KEYS: [&str; 18] = [
    "version",
    "domain",
    "installation",
    "user",
    "device",
    "authorization_page",
    "app",
    "request",
    "request_digest",
    "base_digest",
    "base_build",
    "target_build",
    "output_digest",
    "capabilities_digest",
    "package_digest",
    "phase",
    "operation",
    "pending_digest",
];

/// A guard for the negative proof required before clearing a fence. A trusted
/// adapter must hold its publication exclusion until this guard is dropped and
/// `check` must re-verify that no publication beyond the bound approved
/// predecessor has been accepted or can still complete.
pub trait ActivationHeadProof {
    fn check(&self) -> Result<(), String>;
}

/// A negative answer requires a settled CAS at the exact predecessor.
/// Missing history, concurrent publication or an untrusted store must return Err.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalPublication {
    NotAccepted,
    Accepted,
}

/// The independent adapter holds publication exclusion and the authenticated,
/// unexpired approval through SQLite commit. Recheck immediately before commit.
pub trait ApprovalLease {
    fn check(&self) -> Result<(), String>;
}

/// Trusted host-only decision for one exact upgrade. The host authenticates
/// the approver separately from the builder and binds the decision to this
/// confirmed Head and the entire proposed record, including capabilities.
pub trait UpgradeAuthority: ActivationHeadStore {
    fn approved_upgrade(&self, prior: (u64, [u8; 32]), request: &str) -> Result<Vec<u8>, String>;
    /// Independent, current first-install decision for the protected initialization
    /// record at version zero. The adapter must know that this is the only accepted
    /// record and no approval publication from it is outstanding. Missing or
    /// ambiguous history must fail closed. Existing adapters deny by default.
    fn approved_first(&self, _initial: [u8; 32], _request: &str) -> Result<Vec<u8>, String> {
        Err("first install approval unavailable".into())
    }
    fn hold_accepted_approval<'a>(
        &'a self,
        _prior: (u64, [u8; 32]),
        _approved: &[u8],
    ) -> Result<Box<dyn ApprovalLease + 'a>, String> {
        Err("current approval proof unavailable".into())
    }
}

/// A trusted independent Head reader, never a page or builder capability.
/// It exposes only immutable records published under the exact installation slot.
pub trait ActivationHead {
    fn read(
        &self,
        user: &str,
        device: &str,
        installation: &str,
    ) -> Result<(u64, [u8; 32], Vec<u8>), String>;
    fn read_record(
        &self,
        user: &str,
        device: &str,
        installation: &str,
        digest: &str,
    ) -> Result<Vec<u8>, String>;
    /// Read-only, independently settled CAS evidence for this exact staged
    /// decision. Neither an attempt log nor the mutable pointer alone suffices.
    fn approval_publication(
        &self,
        _prior: (u64, [u8; 32]),
        _approved: &[u8],
    ) -> Result<ApprovalPublication, String> {
        Err("approval receipt unavailable".into())
    }
    /// Only the unique CAS-accepted record at this slot/version qualifies.
    /// An immutable staged blob alone is insufficient evidence of publication.
    /// For first installs, version zero is an independently established,
    /// protected initialization record, never an inferred missing Head.
    fn accepted_at(
        &self,
        _user: &str,
        _device: &str,
        _installation: &str,
        _version: u64,
    ) -> Result<([u8; 32], Vec<u8>), String> {
        Err("accepted upgrade history unavailable".into())
    }
    /// Prove that no pending/confirmed publication derived from the exact
    /// approved predecessor/operation was accepted or can still complete.
    /// Default deny: adapters that cannot hold such a proof must not permit
    /// fence clearing.
    fn prove_no_accepted_publication<'a>(
        &'a self,
        user: &str,
        device: &str,
        installation: &str,
        approved_version: u64,
        approved_digest: &[u8; 32],
        operation: &str,
    ) -> Result<Box<dyn ActivationHeadProof + 'a>, String> {
        let _ = (
            user,
            device,
            installation,
            approved_version,
            approved_digest,
            operation,
        );
        Err("head proof unsupported".into())
    }
}

/// Publish capability, deliberately separate from the read capability used by
/// reopen/start. `publish` must stage immutable bytes, CAS the exact prior Head
/// `(version, digest)` to `(version+1, sha256(record))` and keep its result
/// uncertain on any write/read-back doubt. Callers re-read and never treat an
/// error or an unverified Ok as success.
pub trait ActivationHeadStore: ActivationHead {
    fn publish(
        &self,
        user: &str,
        device: &str,
        installation: &str,
        expected: (u64, [u8; 32]),
        record: &[u8],
    ) -> Result<(), PublishError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishError {
    Conflict,
    Unavailable,
    Unknown,
}

impl PublishError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Conflict => "activation head conflict",
            Self::Unavailable => "activation head unavailable",
            Self::Unknown => "activation head outcome unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    raw: Vec<u8>,
    digest: [u8; 32],
    version: u64,
    domain: String,
    installation: String,
    user: String,
    device: String,
    authorization_page: String,
    app: String,
    request: String,
    request_digest: String,
    base: Option<BaseVersion>,
    target_build: u64,
    output_digest: String,
    capabilities_digest: String,
    package_digest: String,
    phase: String,
    operation: String,
    pending_digest: Option<String>,
}

impl Record {
    fn parse(raw: Vec<u8>, digest: [u8; 32]) -> Result<Self, String> {
        if <[u8; 32]>::from(Sha256::digest(&raw)) != digest {
            return Err("protected head mismatch".into());
        }
        let value: Value =
            serde_json::from_slice(&raw).map_err(|_| "protected record invalid")?;
        let object = value.as_object().ok_or("protected record invalid")?;
        if object.len() != RECORD_KEYS.len()
            || RECORD_KEYS.iter().any(|key| !object.contains_key(*key))
        {
            return Err("protected record invalid".into());
        }
        let version = value["version"]
            .as_u64()
            .filter(|version| *version > 0)
            .ok_or("protected record invalid")?;
        let base = match (value.get("base_build"), value.get("base_digest")) {
            (Some(Value::Null), Some(Value::Null)) => None,
            (Some(build), Some(Value::String(digest))) if !digest.is_empty() => Some(BaseVersion {
                build: build.as_u64().filter(|build| *build > 0).ok_or("protected record invalid")?,
                package_sha256: digest.clone(),
            }),
            _ => return Err("protected record invalid".into()),
        };
        let target_build = value["target_build"]
            .as_u64()
            .ok_or("protected record invalid")?;
        let pending_digest = match &value["pending_digest"] {
            Value::Null => None,
            Value::String(digest) if is_hex64(digest) => Some(digest.clone()),
            _ => return Err("protected record invalid".into()),
        };
        Ok(Self {
            raw,
            digest,
            version,
            domain: text(&value, "domain")?.to_owned(),
            installation: text(&value, "installation")?.to_owned(),
            user: text(&value, "user")?.to_owned(),
            device: text(&value, "device")?.to_owned(),
            authorization_page: text(&value, "authorization_page")?.to_owned(),
            app: text(&value, "app")?.to_owned(),
            request: text(&value, "request")?.to_owned(),
            request_digest: text(&value, "request_digest")?.to_owned(),
            base,
            target_build,
            output_digest: text(&value, "output_digest")?.to_owned(),
            capabilities_digest: text(&value, "capabilities_digest")?.to_owned(),
            package_digest: text(&value, "package_digest")?.to_owned(),
            phase: text(&value, "phase")?.to_owned(),
            operation: text(&value, "operation")?.to_owned(),
            pending_digest,
        })
    }
    pub fn version(&self) -> u64 {
        self.version
    }
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn digest_hex(&self) -> String {
        encode_hex(&self.digest)
    }
    pub fn phase(&self) -> &str {
        &self.phase
    }
    pub fn raw(&self) -> &[u8] {
        &self.raw
    }
    pub fn target_build(&self) -> u64 {
        self.target_build
    }
    pub fn pending_digest(&self) -> Option<&str> {
        self.pending_digest.as_deref()
    }
    pub fn operation(&self) -> &str {
        &self.operation
    }
    pub fn package_digest(&self) -> &str {
        &self.package_digest
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryOutcome {
    /// The Head already held a verified confirmed record and committed
    /// evidence matched; only a matching started fence may have been advanced.
    Confirmed {
        version: u64,
        digest: String,
        build: u64,
        pending_digest: String,
        fence_changed: bool,
    },
    /// A verified committed pending state was reconciled through the existing
    /// explicit confirmation path, publishing only the adjacent confirmed record.
    PendingConfirmed {
        version: u64,
        digest: String,
        build: u64,
        pending_digest: String,
        changed: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inspection {
    /// The SQLite activation, trust floor and pending Head record commit-match,
    /// but the confirmation record has not been published.
    PendingCommitted {
        version: u64,
        digest: String,
        build: u64,
        pending_digest: String,
    },
    /// The confirmation record and its exact pending predecessor commit-match.
    Confirmed {
        version: u64,
        digest: String,
        build: u64,
        pending_digest: String,
    },
}

fn hex(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn hash(data: &[u8]) -> String {
    hex(data)
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str, String> {
    v.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| "protected record invalid".into())
}

pub(crate) fn installation(db: &Connection, t: &TrustInput<'_>) -> Result<String, String> {
    let path: String = db
        .query_row("PRAGMA database_list", [], |r| r.get(2))
        .map_err(|_| "installation unavailable")?;
    let parent = Path::new(&path)
        .parent()
        .ok_or("installation unavailable")?
        .canonicalize()
        .map_err(|_| "installation unavailable")?;
    Ok(hash(
        format!("{}\0{}", parent.display(), t.root.to_base64()).as_bytes(),
    ))
}

fn installation_for_path(state_path: &Path, t: &TrustInput<'_>) -> Result<String, String> {
    let canonical = state_path
        .canonicalize()
        .map_err(|_| "installation unavailable")?;
    let parent = canonical
        .parent()
        .ok_or("installation unavailable")?;
    Ok(hash(
        format!("{}\0{}", parent.display(), t.root.to_base64()).as_bytes(),
    ))
}

pub(crate) fn read_head(
    head: &dyn ActivationHead,
    user: &str,
    device: &str,
    installation: &str,
) -> Result<Record, String> {
    let (version, digest, raw) = head
        .read(user, device, installation)
        .map_err(|_| "protected head unavailable".to_string())?;
    if version == 0 || <[u8; 32]>::from(Sha256::digest(&raw)) != digest {
        return Err("protected head mismatch".into());
    }
    let record = Record::parse(raw, digest)?;
    if record.version != version {
        return Err("protected head mismatch".into());
    }
    Ok(record)
}

fn confirm_head_unchanged(
    head: &dyn ActivationHead,
    user: &str,
    device: &str,
    installation: &str,
    record: &Record,
) -> Result<(), String> {
    let again = read_head(head, user, device, installation)?;
    if again.version != record.version
        || again.digest != record.digest
        || again.raw != record.raw
    {
        return Err("protected head changed".into());
    }
    Ok(())
}

struct Binding<'a> {
    installation: &'a str,
    user: &'a str,
    device: &'a str,
    page: Option<&'a str>,
    app: &'a str,
    request: &'a str,
}

fn check_binding(
    record: &Record,
    binding: &Binding<'_>,
    package: &[u8],
    v: &VerifiedPackage,
) -> Result<(), String> {
    if record.domain != DOMAIN
        || record.installation != binding.installation
        || record.user != binding.user
        || record.device != binding.device
        || record.authorization_page.is_empty()
        || binding
            .page
            .is_some_and(|page| record.authorization_page != page)
        || record.app != binding.app
        || record.request != binding.request
        || !is_hex64(&record.request_digest)
        || record.base.as_ref().is_some_and(|base| !is_hex64(&base.package_sha256))
        || !is_hex64(&record.package_digest)
    {
        return Err("protected record scope mismatch".into());
    }
    let operation = hash(
        format!(
            "personal-activation.v1\0{}\0{}\0{}\0{}\0{}\0{}",
            record.installation,
            record.user,
            record.app,
            record.request,
            record.request_digest,
            record.package_digest
        )
        .as_bytes(),
    );
    if record.operation != operation {
        return Err("protected operation mismatch".into());
    }
    if record.package_digest != hash(package)
        || record.target_build == 0
        || record.base.as_ref().is_some_and(|base| record.target_build <= base.build)
        || v.app.build != record.target_build
        || record.output_digest != hash(v.source.as_bytes())
        || record.capabilities_digest
            != hash(
                v.capabilities
                    .as_ref()
                    .ok_or("capabilities missing")?
                    .to_string()
                    .as_bytes(),
            )
    {
        return Err("protected candidate mismatch".into());
    }
    Ok(())
}

fn check_phase_shape(record: &Record, expected: &str) -> Result<(), String> {
    if record.phase != expected {
        return Err("activation outcome unconfirmed".into());
    }
    match expected {
        PHASE_CONFIRMED => {
            if record.pending_digest.is_none() {
                return Err("protected record invalid".into());
            }
        }
        _ => {
            if record.pending_digest.is_some() {
                return Err("protected record invalid".into());
            }
        }
    }
    Ok(())
}

fn request_row(
    db: &Connection,
    user: &str,
    app: &str,
    request: &str,
) -> Result<(String, String, String), String> {
    db.query_row(
        "SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
        params![user, app, request],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .map_err(|_| "request missing".to_string())
}

fn candidate_row(
    db: &Connection,
    user: &str,
    app: &str,
    request: &str,
) -> Result<(Vec<u8>, String, i64), String> {
    db.query_row(
        "SELECT package,identity,build FROM candidates WHERE user=?1 AND app=?2 AND request=?3",
        params![user, app, request],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .map_err(|_| "candidate missing".to_string())
}

fn current_row(
    db: &Connection,
    user: &str,
    app: &str,
) -> Result<(String, Vec<u8>, String, i64), String> {
    db.query_row(
        "SELECT request,package,identity,build FROM current_versions WHERE user=?1 AND app=?2",
        params![user, app],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )
    .map_err(|_| "base unavailable".to_string())
}

fn activation_row(
    db: &Connection,
    user: &str,
    app: &str,
    request: &str,
) -> Result<Option<(String, i64)>, String> {
    db.query_row(
        "SELECT identity,build FROM activations WHERE user=?1 AND app=?2 AND request=?3",
        params![user, app, request],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(|e| e.to_string())
}

type MarkerRow = (String, String, String, String, i64);
fn marker_row(
    db: &Connection,
    user: &str,
    app: &str,
    request: &str,
) -> Result<Option<MarkerRow>, String> {
    if !crate::table_exists(db, "experimental_activations")? {
        return Ok(None);
    }
    db.query_row(
        "SELECT operation,pending_digest,package_digest,identity,build FROM experimental_activations WHERE user=?1 AND app=?2 AND request=?3",
        params![user, app, request],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )
    .optional()
    .map_err(|_| "activation evidence unavailable".to_string())
}

fn any_marker(db: &Connection, user: &str, app: &str) -> Result<bool, String> {
    if !crate::table_exists(db, "experimental_activations")? {
        return Ok(false);
    }
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM experimental_activations WHERE user=?1 AND app=?2)",
        params![user, app],
        |r| r.get(0),
    )
    .map_err(|_| "activation evidence unavailable".to_string())
}

pub(crate) fn other_unresolved(
    db: &Connection,
    user: &str,
    app: &str,
    request: &str,
) -> Result<bool, String> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM requests WHERE user=?1 AND app=?2 AND request<>?3 AND status IN ('chat_pending','chat_claimed','chat_handoff'))",
        params![user, app, request],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

type IntentRow = (String, String, i64, String, Option<String>, Option<i64>);
fn intent_row(db: &Connection, user: &str, app: &str) -> Result<Option<IntentRow>, String> {
    db.query_row(
        "SELECT request,identity,build,digest,previous_identity,previous_build FROM recovery_intents WHERE user=?1 AND app=?2",
        params![user, app],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    )
    .optional()
    .map_err(|e| e.to_string())
}

fn checked_trust(t: &TrustInput<'_>) -> Result<nsh_package::TrustStore, String> {
    let mut trust = open_store(t.directory, StoreAccess::Existing)?;
    trust.add_root(t.root.clone());
    Ok(trust)
}

fn checked_request_base(
    source: &str,
    stored_digest: &str,
    record: &Record,
) -> Result<crate::conversation::Request, String> {
    if hash(source.as_bytes()) != stored_digest || record.request_digest != stored_digest {
        return Err("protected request mismatch".into());
    }
    let request = crate::conversation::decode(source)?;
    if request.base != record.base {
        return Err("protected base mismatch".into());
    }
    Ok(request)
}

fn first_initialization(head: &dyn ActivationHead, binding: &Binding<'_>) -> Result<([u8; 32], Vec<u8>), String> {
    let (digest, raw) = head.accepted_at(binding.user, binding.device, binding.installation, 0)?;
    let value: Value = serde_json::from_slice(&raw).map_err(|_| "invalid first initialization")?;
    if <[u8; 32]>::from(Sha256::digest(&raw)) != digest || value != serde_json::json!({
        "domain": DOMAIN, "version": 0, "phase": "initialized",
        "user": binding.user, "device": binding.device, "installation": binding.installation,
    }) {
        return Err("invalid first initialization".into());
    }
    Ok((digest, raw))
}

fn first_head(head: &dyn ActivationHead, binding: &Binding<'_>) -> Result<[u8; 32], String> {
    let (digest, raw) = first_initialization(head, binding)?;
    if head.read(binding.user, binding.device, binding.installation)? != (0, digest, raw) {
        return Err("first install head already advanced".into());
    }
    Ok(digest)
}

fn check_fresh_installation(
    db: &Connection, user: &str, app: &str, request: &str, staged: bool,
) -> Result<(), String> {
    for table in ["drafts", "current_versions", "activations", "startup_attempts", "startup_owners"] {
        required_table(db, table)?;
        if db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table})"), [], |r| r.get::<_, bool>(0))
            .map_err(|e| e.to_string())? {
            return Err("first install has prior state".into());
        }
    }
    for (table, required) in [
        ("requests", true), ("candidates", true), ("recovery_intents", true),
        ("experimental_handoffs", staged), ("experimental_attempts", false),
        ("experimental_activations", false),
    ] {
        if required {
            required_table(db, table)?;
        } else if !crate::table_exists(db, table)? {
            continue;
        }
        let allow_request = table == "requests" || (staged && table != "experimental_activations");
        if db.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE NOT (?1 AND user=?2 AND app=?3 AND request=?4))"),
            params![allow_request, user, app, request], |r| r.get::<_, bool>(0),
        ).map_err(|e| e.to_string())? {
            return Err("first install has prior or unresolved state".into());
        }
    }
    Ok(())
}

fn check_first_handoff(
    db: &Connection, head: &dyn ActivationHead, record: &Record, acknowledged: bool,
) -> Result<(), String> {
    let binding = Binding {
        installation: &record.installation, user: &record.user, device: &record.device,
        page: None, app: &record.app, request: &record.request,
    };
    let (initial, _) = first_initialization(head, &binding)?;
    let (prior, raw, ack): (Vec<u8>, Vec<u8>, i64) = db.query_row(
        "SELECT prior_digest,approved,acknowledged FROM experimental_handoffs WHERE user=?1 AND app=?2 AND request=?3",
        params![binding.user, binding.app, binding.request], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).map_err(|_| "first install approval receipt missing")?;
    if prior != initial || ack != i64::from(acknowledged) {
        return Err("first install receipt mismatch".into());
    }
    let digest: [u8; 32] = Sha256::digest(&raw).into();
    let approved = Record::parse(raw, digest)?;
    check_phase_shape(&approved, PHASE_APPROVED)?;
    if approved.version != 1 || approved.base.is_some() {
        return Err("invalid first install approval".into());
    }
    let expected = match record.phase() {
        PHASE_APPROVED => approved.raw().to_vec(),
        PHASE_PENDING => pending_record(&approved)?,
        PHASE_CONFIRMED => confirmed_record(&pending_record(&approved)?)?,
        _ => return Err("invalid first install phase".into()),
    };
    if expected != record.raw() {
        return Err("first install approval changed".into());
    }
    if acknowledged && head.accepted_at(binding.user, binding.device, binding.installation, 1)?
        != (digest, approved.raw().to_vec()) {
        return Err("first install accepted approval mismatch".into());
    }
    Ok(())
}

fn store_handoff(
    db: &Connection, approved: &Record, prior: &[u8; 32], package: &[u8], verified: &VerifiedPackage,
) -> Result<(), String> {
    db.execute("INSERT INTO candidates VALUES (?1,?2,?3,?4,?5,?6)",
        params![approved.user, approved.app, approved.request, package, verified.sha256,
            i64::try_from(verified.app.build).map_err(|_| "build overflow")?])
        .map_err(|e| e.to_string())?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS experimental_handoffs (
        user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL,
        prior_digest BLOB NOT NULL, approved BLOB NOT NULL, acknowledged INTEGER NOT NULL CHECK(acknowledged IN (0,1)),
        PRIMARY KEY(user,app,request))").map_err(|e| e.to_string())?;
    db.execute("INSERT INTO experimental_handoffs VALUES (?1,?2,?3,?4,?5,0)",
        params![approved.user, approved.app, approved.request, prior.as_slice(), approved.raw()])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Stage and publish a first-install approval. Even a successful publication
/// must be inspected and explicitly acknowledged before preparation.
pub fn stage_first_experimental(
    host: &mut crate::exclusive::ExclusiveHost,
    queue: &Ticket, generate: &Ticket, open: &Ticket, preview: &Ticket, enable: &Ticket,
    app: &str, request: &str, package: &[u8], attested: &str,
    t: &TrustInput<'_>, head: &dyn UpgradeAuthority,
) -> Result<(), String> {
    use crate::conversation::{check_context, same_view};
    host.execute(|s| {
        let actions = [(queue, "conversation.queue"), (generate, "conversation.generate"),
            (open, "version.open"), (preview, "version.preview"), (enable, "version.enable")];
        for (ticket, action) in actions {
            same_view(enable, ticket)?;
            check_context(s, ticket, action, app, request)?;
        }
        let tx = s.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        for (ticket, _) in actions {
            crate::check_authority(&tx, ticket)?;
        }
        let (source, stored, status) = request_row(&tx, &s.user, app, request)?;
        if status != "chat_claimed" || crate::conversation::decode(&source)?.base.is_some() {
            return Err("first install requires a claimed creation request".into());
        }
        check_fresh_installation(&tx, &s.user, app, request, false)?;
        let install = installation(&tx, t)?;
        let binding = Binding { installation: &install, user: &s.user, device: &s.device,
            page: Some(&enable.scope.page), app, request };
        let initial = first_head(head, &binding)?;
        let trust = checked_trust(t)?;
        if trust.accepted_build(app).is_some() {
            return Err("first install trust floor already exists".into());
        }
        if hash(package) != attested {
            return Err("build attestation mismatch".into());
        }
        let verified = pawko_personal_trust::verify(&trust, package, "", app, &HostProfile::new(t.runtime), t.approved)?;
        let raw = head.approved_first(initial, request)?;
        let digest = Sha256::digest(&raw).into();
        let approved = Record::parse(raw, digest)?;
        check_phase_shape(&approved, PHASE_APPROVED)?;
        if approved.version() != 1 {
            return Err("first install approval version mismatch".into());
        }
        check_binding(&approved, &binding, package, &verified)?;
        checked_request_base(&source, &stored, &approved)?;
        if tx.execute(
            "UPDATE requests SET status='chat_handoff' WHERE user=?1 AND app=?2 AND request=?3 AND status='chat_claimed' AND digest=?4",
            params![binding.user, app, request, stored],
        ).map_err(|e| e.to_string())? != 1 {
            return Err("first install claim changed".into());
        }
        store_handoff(&tx, &approved, &initial, package, &verified)?;
        if first_head(head, &binding)? != initial {
            return Err("first initialization changed".into());
        }
        tx.commit().map_err(|e| e.to_string())?;
        head.publish(binding.user, binding.device, binding.installation, (0, initial), approved.raw())
            .map_err(|e| e.message().to_string())
    })
}

/// Stage only a locally generated, independently approved successor. The
/// durable claim precedes CAS so a lost publication receipt cannot re-stage it.
/// No builder callback, trust acceptance or activation occurs here.
pub fn handoff_experimental(
    host: &mut crate::exclusive::ExclusiveHost,
    queue: &Ticket,
    generate: &Ticket,
    open: &Ticket,
    preview: &Ticket,
    enable: &Ticket,
    app: &str,
    request: &str,
    revision: &crate::conversation::Request,
    package: &[u8],
    attested_sha256: &str,
    t: &TrustInput<'_>,
    head: &dyn UpgradeAuthority,
) -> Result<(), String> {
    use crate::conversation::{check_context, encode, same_view};
    host.execute(|s| {
        for (ticket, action) in [
            (queue, "conversation.queue"),
            (generate, "conversation.generate"),
            (preview, "version.preview"),
            (enable, "version.enable"),
        ] {
            same_view(enable, ticket)?;
            check_context(s, ticket, action, app, request)?;
        }
        // The open ticket belongs to the installed request. All successor
        // tickets must instead name the new request and authorization page.
        check_context(s, open, "version.open", app, &open.scope.task)?;
        let canonical = encode(revision)?;
        let base = revision.base.as_ref().ok_or("upgrade base missing")?;
        let bytes = s.reopen_experimental(open, app, &base.package_sha256, t, head)?
            .ok_or("upgrade base missing")?;
        let tx = s.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let tickets = [queue, generate, open, preview, enable];
        for ticket in tickets {
            crate::check_authority(&tx, ticket)?;
        }
        let (current, _, _, _) = current_row(&tx, &s.user, app)?;
        let trust = checked_trust(t)?;
        let profile = HostProfile::new(t.runtime);
        let old = pawko_personal_trust::verify(&trust, &bytes, "", app, &profile, t.approved)?;
        let prior = verify_confirmed_for_use(&tx, open, app, &current, &bytes, &old, t, head)?;
        check_attempt(&tx, &s.user, app, &current, prior.operation(), false, true)?;
        if hash(package) != attested_sha256 {
            return Err("build attestation mismatch".into());
        }
        let v = pawko_personal_trust::verify(&trust, package, "", app, &profile, t.approved)?;
        let expected = (prior.version(), prior.digest());
        let raw = head.approved_upgrade(expected, request)?;
        let approved_digest = Sha256::digest(&raw).into();
        let approved = Record::parse(raw, approved_digest)?;
        check_phase_shape(&approved, PHASE_APPROVED)?;
        if prior.version().checked_add(1) != Some(approved.version()) {
            return Err("upgrade approval version mismatch".into());
        }
        let binding = Binding {
            installation: &prior.installation,
            user: &s.user,
            device: &s.device,
            page: Some(&enable.scope.page),
            app,
            request,
        };
        check_binding(&approved, &binding, package, &v)?;
        let queued: Option<(String, String, String)> = tx.query_row(
            "SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
            params![s.user, app, request], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ).optional().map_err(|e| e.to_string())?;
        let source = match &queued {
            Some((source, stored, status))
                if status == "chat_claimed" && hash(source.as_bytes()) == *stored
                    && crate::conversation::decode(source)? == *revision => source,
            Some(_) => return Err("upgrade claim mismatch".into()),
            None => &canonical,
        };
        let digest = hash(source.as_bytes());
        checked_request_base(source, &digest, &approved)?;
        if approved.base.as_ref().is_none_or(|base| {
            prior.target_build != base.build || prior.package_digest != base.package_sha256
        }) {
            return Err("upgrade base mismatch".into());
        }
        if queued.is_some() {
            if tx.execute(
                "UPDATE requests SET status='chat_handoff' WHERE user=?1 AND app=?2 AND request=?3 AND digest=?4 AND status='chat_claimed'",
                params![s.user, app, request, digest],
            ).map_err(|e| e.to_string())? != 1 {
                return Err("upgrade claim changed".into());
            }
        } else {
            tx.execute("INSERT INTO requests VALUES (?1,?2,?3,?4,?5,'chat_handoff')",
                params![s.user, app, request, source, digest]).map_err(|e| e.to_string())?;
        }
        // Preserve the exact proposal even when no Head write completes.
        store_handoff(&tx, &approved, &prior.digest(), package, &v)?;
        base_state("chat_handoff", head, &tx, &s.user, app, request, &approved, package, &v, t)?;
        confirm_head_unchanged(head, &s.user, &s.device, &prior.installation, &prior)?;
        tx.commit().map_err(|e| e.to_string())?;
        head.publish(&s.user, &s.device, &prior.installation, expected, approved.raw())
            .map_err(|e| e.message().to_string())?;
        let tx = s.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        for ticket in tickets {
            crate::check_authority(&tx, ticket)?;
        }
        confirm_head_unchanged(head, &s.user, &s.device, &prior.installation, &approved)?;
        acknowledge_handoff(&tx,&approved)?;
        verify_approved(&tx, enable, app, request, package, &v, t, head)?;
        tx.commit().map_err(|e| e.to_string())
    })
}

fn acknowledge_handoff(tx: &Connection, approved: &Record) -> Result<(), String> {
    let scope = params![approved.user, approved.app, approved.request, approved.raw()];
    if tx.execute("UPDATE experimental_handoffs SET acknowledged=1 WHERE user=?1 AND app=?2 AND request=?3 AND approved=?4 AND acknowledged=0",
        scope).map_err(|e|e.to_string())? != 1
        || tx.execute("UPDATE requests SET status='chat_claimed' WHERE user=?1 AND app=?2 AND request=?3 AND digest=?4 AND status='chat_handoff'",
            params![approved.user,approved.app,approved.request,approved.request_digest]).map_err(|e|e.to_string())? != 1 {
        return Err("upgrade claim changed".into());
    }
    Ok(())
}

/// Report publication only. Neither status authorizes activation or retry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalInspection {
    pub publication: ApprovalPublication,
    pub version: u64,
    pub digest: String,
    pub build: u64,
    pub package_digest: String,
    pub operation: String,
}

fn staged_approval(
    db: &Connection,
    binding: &Binding<'_>,
    attested: &str,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
) -> Result<(ApprovalInspection, Record, [u8; 32]), String> {
    let Binding { user, device, installation, app, request, .. } = *binding;
    authority_gate(db, user, device)?;
    required_table(db, "experimental_handoffs")?;
    let (prior, raw): (Vec<u8>, Vec<u8>) = db.query_row(
        "SELECT prior_digest,approved FROM experimental_handoffs WHERE user=?1 AND app=?2 AND request=?3 AND acknowledged=0",
        params![user,app,request], |r| Ok((r.get(0)?,r.get(1)?)),
    ).map_err(|_| "missing staged approval")?;
    let prior: [u8; 32] = prior.try_into().map_err(|_| "invalid prior digest")?;
    let digest = Sha256::digest(&raw).into();
    let record = Record::parse(raw, digest)?;
    check_phase_shape(&record, PHASE_APPROVED)?;
    let first = record.base.is_none();
    if (first && record.version != 1) || (!first && record.version < 4) || record.package_digest != attested {
        return Err("invalid staged approval".into());
    }
    let (package, _, _) = candidate_row(db, user, app, request)?;
    let trust = checked_trust(t)?;
    let verified = pawko_personal_trust::verify(
        &trust,
        &package,
        "",
        app,
        &HostProfile::new(t.runtime),
        t.approved,
    )?;
    check_binding(&record, binding, &package, &verified)?;
    if intent_row(db, user, app)?.is_some()
        || marker_row(db, user, app, request)?.is_some()
        || crate::recovery::attempt_row(db, user, app, request)?.is_some()
    {
        return Err("handoff already attempted".into());
    }
    base_state("chat_handoff", head, db, user, app, request, &record, &package, &verified, t)?;
    let publication = head.approval_publication((record.version - 1, prior), record.raw())?;
    match publication {
        ApprovalPublication::Accepted => {
            let current = read_head(head, user, device, installation)?;
            let (accepted, bytes) = head.accepted_at(user, device, installation, record.version)?;
            if accepted != record.digest() || bytes != record.raw() || current != record {
                return Err("accepted approval mismatch".into());
            }
            confirm_head_unchanged(head, user, device, installation, &current)?;
        }
        ApprovalPublication::NotAccepted if first => {
            if first_head(head, binding)? != prior {
                return Err("unsettled approval".into());
            }
        }
        ApprovalPublication::NotAccepted => {
            let current = read_head(head, user, device, installation)?;
            if current.version != record.version - 1 || current.digest != prior {
                return Err("unsettled approval".into());
            }
            confirm_head_unchanged(head, user, device, installation, &current)?;
        }
    }
    let evidence = ApprovalInspection {
        publication,
        version: record.version,
        digest: record.digest_hex(),
        build: record.target_build,
        package_digest: record.package_digest.clone(),
        operation: record.operation.clone(),
    };
    Ok((evidence, record, prior))
}

/// Reopen without acquiring a session, granting rights or writing a receipt.
/// An error is indeterminate and must never be interpreted as a negative CAS.
pub fn inspect_handoff_readonly(
    state_path: &Path,
    user: &str,
    device: &str,
    page: &str,
    app: &str,
    request: &str,
    attested: &str,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
) -> Result<ApprovalInspection, String> {
    let snapshot = ReadSnapshot::open(state_path)?;
    let tx = snapshot.db.unchecked_transaction().map_err(|e| e.to_string())?;
    let install = installation_for_path(&snapshot.canonical, t)?;
    let binding = Binding { installation: &install, user, device, page: Some(page), app, request };
    let (inspection, _, _) = staged_approval(&tx, &binding, attested, t, head)?;
    snapshot.finish(tx)?;
    Ok(inspection)
}

pub use inspect_handoff_readonly as inspect_upgrade_readonly;

/// Explicitly acknowledge only the exact independently accepted approval.
/// This single transition leaves preparation and activation to their own calls.
pub fn confirm_handoff_experimental(
    host: &mut crate::exclusive::ExclusiveHost,
    confirm: &Ticket,
    queue: &Ticket,
    generate: &Ticket,
    open: &Ticket,
    preview: &Ticket,
    enable: &Ticket,
    app: &str,
    request: &str,
    reviewed: &ApprovalInspection,
    t: &TrustInput<'_>,
    head: &dyn UpgradeAuthority,
) -> Result<(), String> {
    use crate::conversation::{check_context, same_view};
    host.execute(|s| {
        let first = confirm.scope.action == "version.confirm_first";
        let action = if first { "version.confirm_first" } else { "version.confirm_upgrade" };
        for (ticket, action) in [
            (confirm, action),
            (queue, "conversation.queue"),
            (generate, "conversation.generate"),
            (preview, "version.preview"),
            (enable, "version.enable"),
        ] {
            same_view(confirm, ticket)?;
            check_context(s, ticket, action, app, request)?;
        }
        if first {
            same_view(confirm, open)?;
        }
        check_context(s, open, "version.open", app, if first { request } else { &open.scope.task })?;
        let tx =
            s.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .map_err(|e| e.to_string())?;
        let tickets = [confirm, queue, generate, open, preview, enable];
        for ticket in tickets {
            crate::check_authority(&tx, ticket)?;
        }
        let install = installation(&tx, t)?;
        let binding = Binding {
            installation: &install,
            user: &s.user,
            device: &s.device,
            page: Some(&confirm.scope.page),
            app,
            request,
        };
        let (evidence, record, prior) =
            staged_approval(&tx, &binding, &reviewed.package_digest, t, head)?;
        if first != record.base.is_none() || evidence != *reviewed
            || evidence.publication != ApprovalPublication::Accepted {
            return Err("accepted upgrade receipt required".into());
        }
        if !first && current_row(&tx, &s.user, app)?.0 != open.scope.task {
            return Err("prior open scope changed".into());
        }
        // Hold the independent decision and publication exclusion until commit.
        let lease = head.hold_accepted_approval((record.version - 1, prior), record.raw())?;
        lease.check()?;
        let (package, _, _) = candidate_row(&tx, &s.user, app, request)?;
        let trust = checked_trust(t)?;
        let verified = pawko_personal_trust::verify(
            &trust,
            &package,
            "",
            app,
            &HostProfile::new(t.runtime),
            t.approved,
        )?;
        acknowledge_handoff(&tx, &record)?;
        let checked = verify_approved(&tx, enable, app, request, &package, &verified, t, head)?;
        if checked != record {
            return Err("accepted approval changed".into());
        }
        for ticket in tickets {
            crate::check_authority(&tx, ticket)?;
        }
        lease.check()?;
        tx.commit().map_err(|e| e.to_string())
    })
}

/// Pre-commit state: the request is claimed, candidate/intent exist, the base
/// version is current and the trust floor has not yet advanced.
fn base_state(
    expected_status: &str,
    head: &dyn ActivationHead,
    db: &Connection,
    user: &str,
    app: &str,
    request: &str,
    record: &Record,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
) -> Result<(), String> {
    let target_i = i64::try_from(record.target_build).map_err(|_| "protected record invalid")?;
    let (source, stored, status) = request_row(db, user, app, request)?;
    if status == "chat_handoff" && expected_status != "chat_handoff" {
        return Err("upgrade publication unacknowledged".into());
    }
    if status != expected_status {
        return Err("protected request mismatch".into());
    }
    checked_request_base(&source, &stored, record)?;
    let (candidate_package, candidate_id, candidate_build) = candidate_row(db, user, app, request)?;
    if candidate_package != package || candidate_id != v.sha256 || candidate_build != target_i {
        return Err("protected candidate mismatch".into());
    }
    let Some(base) = &record.base else {
        check_fresh_installation(db, user, app, request, true)?;
        check_first_handoff(db, head, record, expected_status == "chat_claimed")?;
        let trust = checked_trust(t)?;
        if trust.accepted_build(app).is_some() {
            return Err("first install trust floor already exists".into());
        }
        pawko_personal_trust::verify(&trust, package, "", app, &HostProfile::new(t.runtime), t.approved)?;
        return Ok(());
    };
    let base_i = i64::try_from(base.build).map_err(|_| "protected record invalid")?;
    let (current_request, current_package, current_id, current_build) = current_row(db, user, app)?;
    if current_build != base_i || hash(&current_package) != base.package_sha256 {
        return Err("protected base mismatch".into());
    }
    if activation_row(db, user, app, request)?.is_some()
        || (record.version <= 2 && any_marker(db, user, app)?)
    {
        return Err("activation evidence unavailable".into());
    }
    if other_unresolved(db, user, app, request)? {
        return Err("other build unresolved".into());
    }
    let trust = checked_trust(t)?;
    if trust.accepted_build(app) != Some(base.build) {
        return Err("protected base mismatch".into());
    }
    let profile = HostProfile::new(t.runtime);
    let base =
        pawko_personal_trust::verify(&trust, &current_package, "", app, &profile, t.approved)?;
    if base.sha256 != current_id || i64::try_from(base.app.build).ok() != Some(base_i) {
        return Err("protected base mismatch".into());
    }
    // Original transactions start at approved v1 / pending v2. A later
    // transaction must prove the exact accepted confirmation before approval.
    if record.version > 2 {
        let distance = if record.phase == PHASE_APPROVED { 1 } else { 2 };
        let version = record.version.checked_sub(distance).ok_or("invalid predecessor")?;
        let (digest, raw) =
            head.accepted_at(user, &record.device, &record.installation, version)?;
        let prior = Record::parse(raw, digest)?;
        if crate::table_exists(db, "experimental_handoffs")? {
            let (stored, approved, ack): (Vec<u8>, Vec<u8>, i64) = db.query_row(
                "SELECT prior_digest,approved,acknowledged FROM experimental_handoffs WHERE user=?1 AND app=?2 AND request=?3",
                params![user,app,request],|r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)),
            ).map_err(|_|"upgrade receipt missing")?;
            if stored != prior.digest() || ack != i64::from(expected_status == "chat_claimed") {
                return Err("handoff predecessor or receipt mismatch".into());
            }
            if record.phase == PHASE_APPROVED {
                if record.raw() != approved {
                    return Err("staged decision changed".into());
                }
            } else {
                let digest = Sha256::digest(&approved).into();
                let approved = Record::parse(approved, digest)?;
                if pending_record(&approved)? != record.raw() {
                    return Err("approval to pending linkage mismatch".into());
                }
            }
        }
        if prior.version != version {
            return Err("upgrade predecessor version mismatch".into());
        }
        let binding = Binding {
            installation: &record.installation,
            user,
            device: &record.device,
            page: None,
            app,
            request: &current_request,
        };
        check_phase_shape(&prior, PHASE_CONFIRMED)?;
        check_binding(&prior, &binding, &current_package, &base)?;
        check_attempt(
            db,
            user,
            app,
            &current_request,
            &prior.operation,
            false,
            true,
        )?;
        let pending = prior
            .pending_digest
            .as_deref()
            .ok_or("missing pending digest")?;
        check_confirmed_pending(
            head,
            user,
            binding.device,
            binding.installation,
            &prior,
            pending,
        )?;
        committed_state(
            db,
            user,
            app,
            &current_request,
            &prior,
            &current_package,
            &base,
            t,
            head,
            pending,
            Some(request),
        )?;
    }
    pawko_personal_trust::verify(&trust, package, "", app, &profile, t.approved)?;
    Ok(())
}

/// Committed state: request enabled, current/candidate/activation/marker rows
/// all agree, the intent is cleared and the trust floor equals the target.
fn committed_state(
    db: &Connection,
    user: &str,
    app: &str,
    request: &str,
    record: &Record,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
    expected_pending_digest: &str,
    successor: Option<&str>,
) -> Result<(), String> {
    let target = record.target_build;
    if record.base.is_none() {
        check_first_handoff(db, head, record, true)?;
    }
    let target_i = i64::try_from(target).map_err(|_| "protected record invalid")?;
    let (source, stored, status) = request_row(db, user, app, request)?;
    if status != "enabled" {
        return Err("protected activation mismatch".into());
    }
    checked_request_base(&source, &stored, record)?;
    let (candidate_package, candidate_id, candidate_build) =
        candidate_row(db, user, app, request)?;
    if candidate_package != package
        || candidate_id != v.sha256
        || candidate_build != target_i
    {
        return Err("protected candidate mismatch".into());
    }
    let (current_request, current_package, current_id, current_build) =
        current_row(db, user, app)?;
    if current_request != request
        || current_package != package
        || current_id != v.sha256
        || current_build != target_i
    {
        return Err("protected activation mismatch".into());
    }
    if activation_row(db, user, app, request)? != Some((v.sha256.clone(), target_i)) {
        return Err("protected activation mismatch".into());
    }
    if marker_row(db, user, app, request)?
        != Some((
            record.operation.clone(),
            expected_pending_digest.to_owned(),
            record.package_digest.clone(),
            v.sha256.clone(),
            target_i,
        ))
    {
        return Err("activation evidence unavailable".into());
    }
    // Only the authenticated successor may occupy the claim and intent
    // while checking the still-current predecessor.
    if other_unresolved(db, user, app, successor.unwrap_or(request))? {
        return Err("other build unresolved".into());
    }
    if intent_row(db, user, app)?.is_some_and(|intent| Some(intent.0.as_str()) != successor) {
        return Err("activation intent remains".into());
    }
    let trust = checked_trust(t)?;
    if trust.accepted_build(app) != Some(target) {
        return Err("protected activation mismatch".into());
    }
    pawko_personal_trust::verify(
        &trust,
        package,
        "",
        app,
        &HostProfile::new(t.runtime),
        t.approved,
    )?;
    Ok(())
}

fn check_confirmed_pending(
    head: &dyn ActivationHead,
    user: &str,
    device: &str,
    installation: &str,
    record: &Record,
    pending_digest: &str,
) -> Result<(), String> {
    let raw = head
        .read_record(user, device, installation, pending_digest)
        .map_err(|_| "pending record unavailable".to_string())?;
    if hash(&raw) != pending_digest {
        return Err("pending record mismatch".into());
    }
    let digest: [u8; 32] = Sha256::digest(&raw).into();
    let pending = Record::parse(raw, digest)?;
    if pending.version == 0
        || pending.phase != PHASE_PENDING
        || pending.pending_digest.is_some()
        || pending.version.checked_add(1) != Some(record.version)
        || pending.domain != record.domain
        || pending.installation != record.installation
        || pending.user != record.user
        || pending.device != record.device
        || pending.authorization_page != record.authorization_page
        || pending.app != record.app
        || pending.request != record.request
        || pending.request_digest != record.request_digest
        || pending.base != record.base
        || pending.target_build != record.target_build
        || pending.output_digest != record.output_digest
        || pending.capabilities_digest != record.capabilities_digest
        || pending.package_digest != record.package_digest
        || pending.operation != record.operation
    {
        return Err("pending record mismatch".into());
    }
    Ok(())
}

/// Verifies an externally approved record against the claimed request,
/// candidate, base version and trust floor before any Head transition.
pub(crate) fn verify_approved(
    db: &Connection,
    ticket: &Ticket,
    app: &str,
    request: &str,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
) -> Result<Record, String> {
    if ticket.scope.task != request || ticket.scope.resource != app {
        return Err("protected request scope mismatch".into());
    }
    let install = installation(db, t)?;
    let record = read_head(head, &ticket.scope.user, &ticket.scope.device, &install)?;
    check_phase_shape(&record, PHASE_APPROVED)?;
    let binding = Binding {
        installation: &install,
        user: &ticket.scope.user,
        device: &ticket.scope.device,
        page: Some(&ticket.scope.page),
        app,
        request,
    };
    check_binding(&record, &binding, package, v)?;
    base_state("chat_claimed", head, db, binding.user, app, request, &record, package, v, t)?;
    confirm_head_unchanged(head, binding.user, binding.device, &install, &record)?;
    Ok(record)
}

/// Verify the Head record shape and binding (installation, user, device,
/// page, app, request, package, output/capabilities, operation) for an expected
/// phase without judging SQLite commit state. Used by controlled recovery to
/// classify uncommitted versus committed evidence from one read snapshot.
pub(crate) fn verify_head_binding(
    db: &Connection,
    ticket: &Ticket,
    app: &str,
    request: &str,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
    expected_phase: &str,
) -> Result<Record, String> {
    if ticket.scope.task != request || ticket.scope.resource != app {
        return Err("protected request scope mismatch".into());
    }
    let install = installation(db, t)?;
    let record = read_head(head, &ticket.scope.user, &ticket.scope.device, &install)?;
    check_phase_shape(&record, expected_phase)?;
    let binding = Binding {
        installation: &install,
        user: &ticket.scope.user,
        device: &ticket.scope.device,
        page: Some(&ticket.scope.page),
        app,
        request,
    };
    check_binding(&record, &binding, package, v)?;
    confirm_head_unchanged(head, &ticket.scope.user, &ticket.scope.device, &install, &record)?;
    Ok(record)
}

/// Verify a pending Head record against the uncommitted base state (claimed
/// request, matching candidate, base version, original trust floor and no
/// activation/marker evidence).
pub(crate) fn verify_uncommitted_pending(
    db: &Connection,
    ticket: &Ticket,
    app: &str,
    request: &str,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
) -> Result<Record, String> {
    let record = verify_head_binding(
        db, ticket, app, request, package, v, t, head, PHASE_PENDING,
    )?;
    let binding = Binding {
        installation: &record.installation,
        user: &record.user,
        device: &record.device,
        page: Some(&ticket.scope.page),
        app,
        request,
    };
    base_state(
        "chat_claimed",
        head,
        db,
        binding.user,
        app,
        request,
        &record,
        package,
        v,
        t,
    )?;
    Ok(record)
}

/// Verifies the host-published pending fence before trusting or writing SQLite.
pub(crate) fn verify_pending_precommit(
    db: &Connection,
    ticket: &Ticket,
    app: &str,
    request: &str,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
) -> Result<Record, String> {
    if ticket.scope.task != request || ticket.scope.resource != app {
        return Err("protected request scope mismatch".into());
    }
    let install = installation(db, t)?;
    let record = read_head(head, &ticket.scope.user, &ticket.scope.device, &install)?;
    check_phase_shape(&record, PHASE_PENDING)?;
    let binding = Binding {
        installation: &install,
        user: &ticket.scope.user,
        device: &ticket.scope.device,
        page: Some(&ticket.scope.page),
        app,
        request,
    };
    check_binding(&record, &binding, package, v)?;
    base_state("chat_claimed", head, db, binding.user, app, request, &record, package, v, t)?;
    confirm_head_unchanged(head, binding.user, binding.device, &install, &record)?;
    Ok(record)
}

/// Verifies a committed activation whose Head still holds only the pending fence.
pub(crate) fn verify_committed_pending(
    db: &Connection,
    ticket: &Ticket,
    app: &str,
    request: &str,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
) -> Result<Record, String> {
    if ticket.scope.task != request || ticket.scope.resource != app {
        return Err("protected request scope mismatch".into());
    }
    let install = installation(db, t)?;
    let record = read_head(head, &ticket.scope.user, &ticket.scope.device, &install)?;
    check_phase_shape(&record, PHASE_PENDING)?;
    let binding = Binding {
        installation: &install,
        user: &ticket.scope.user,
        device: &ticket.scope.device,
        page: Some(&ticket.scope.page),
        app,
        request,
    };
    check_binding(&record, &binding, package, v)?;
    let pending_digest = hash(&record.raw);
    committed_state(
        db,
        binding.user,
        app,
        request,
        &record,
        package,
        v,
        t,
        head,
        &pending_digest,
        None,
    )?;
    confirm_head_unchanged(head, binding.user, binding.device, &install, &record)?;
    Ok(record)
}

/// Fully verifies a confirmed record, including its exact pending predecessor.
pub(crate) fn verify_confirmed(
    db: &Connection,
    ticket: &Ticket,
    app: &str,
    request: &str,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
) -> Result<Record, String> {
    verify_confirmed_inner(db, ticket, app, request, package, v, t, head, false)
}

/// An exactly based, pre-build revision may coexist with use of the confirmed page.
pub(crate) fn verify_confirmed_for_use(
    db: &Connection,
    ticket: &Ticket,
    app: &str,
    request: &str,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
) -> Result<Record, String> {
    verify_confirmed_inner(db, ticket, app, request, package, v, t, head, true)
}

fn verify_confirmed_inner(
    db: &Connection,
    ticket: &Ticket,
    app: &str,
    request: &str,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
    allow_queued_revision: bool,
) -> Result<Record, String> {
    if ticket.scope.task != request || ticket.scope.resource != app {
        return Err("protected request scope mismatch".into());
    }
    let install = installation(db, t)?;
    let record = read_head(head, &ticket.scope.user, &ticket.scope.device, &install)?;
    check_phase_shape(&record, PHASE_CONFIRMED)?;
    let binding = Binding {
        installation: &install,
        user: &ticket.scope.user,
        device: &ticket.scope.device,
        page: Some(&ticket.scope.page),
        app,
        request,
    };
    check_binding(&record, &binding, package, v)?;
    let pending_digest = record
        .pending_digest
        .clone()
        .ok_or("protected record invalid")?;
    check_confirmed_pending(
        head,
        binding.user,
        binding.device,
        &install,
        &record,
        &pending_digest,
    )?;
    let queued = if allow_queued_revision {
        unstaged_revision(db, &record)?
    } else {
        None
    };
    committed_state(
        db,
        binding.user,
        app,
        request,
        &record,
        package,
        v,
        t,
        head,
        &pending_digest,
        queued.as_deref(),
    )?;
    confirm_head_unchanged(head, binding.user, binding.device, &install, &record)?;
    Ok(record)
}

// A queued prompt has no activation authority. A staged or uncertain publication
// must still fence the base page, including when the Head still shows the base.
fn unstaged_revision(db: &Connection, record: &Record) -> Result<Option<String>, String> {
    let Some((id, source, stored)) = db.query_row(
        "SELECT request,source,digest FROM requests r
         WHERE user=?1 AND app=?2 AND status IN ('chat_pending','chat_claimed')
         AND NOT EXISTS (SELECT 1 FROM candidates c WHERE c.user=r.user AND c.app=r.app AND c.request=r.request)
         LIMIT 1",
        params![record.user, record.app],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?)),
    ).optional().map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    if stored != hash(source.as_bytes())
        || crate::conversation::decode(&source)?.base != Some(BaseVersion {
            build: record.target_build,
            package_sha256: record.package_digest.clone(),
        })
        || intent_row(db, &record.user, &record.app)?.is_some()
    {
        return Err("other build unresolved".into());
    }
    for table in ["experimental_handoffs", "experimental_attempts", "experimental_activations"] {
        if crate::table_exists(db, table)?
            && db.query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE user=?1 AND app=?2 AND request=?3)"),
                params![record.user, record.app, id],
                |r| r.get::<_, bool>(0),
            ).map_err(|e| e.to_string())?
        {
            return Err("other build unresolved".into());
        }
    }
    Ok(Some(id))
}

pub(crate) fn pending_record(approved: &Record) -> Result<Vec<u8>, String> {
    check_phase_shape(approved, PHASE_APPROVED)?;
    let mut value: Value =
        serde_json::from_slice(&approved.raw).map_err(|_| "protected record invalid")?;
    let next = approved
        .version
        .checked_add(1)
        .ok_or("protected version overflow")?;
    let object = value.as_object_mut().ok_or("protected record invalid")?;
    object.insert("version".into(), Value::from(next));
    object.insert("phase".into(), Value::from(PHASE_PENDING));
    object.insert("pending_digest".into(), Value::Null);
    serde_json::to_vec(&value).map_err(|_| "protected record invalid".into())
}

pub(crate) fn confirmed_record(pending_raw: &[u8]) -> Result<Vec<u8>, String> {
    let mut value: Value =
        serde_json::from_slice(pending_raw).map_err(|_| "protected record invalid")?;
    let object = value.as_object_mut().ok_or("protected record invalid")?;
    if object.len() != RECORD_KEYS.len()
        || RECORD_KEYS.iter().any(|key| !object.contains_key(*key))
    {
        return Err("protected record invalid".into());
    }
    let version = object
        .get("version")
        .and_then(Value::as_u64)
        .filter(|version| *version > 0)
        .ok_or("protected record invalid")?;
    if text(&value, "phase")? != PHASE_PENDING || !value["pending_digest"].is_null() {
        return Err("protected record invalid".into());
    }
    let next = version
        .checked_add(1)
        .ok_or("protected version overflow")?;
    let pending_digest = hash(pending_raw);
    let object = value.as_object_mut().ok_or("protected record invalid")?;
    object.insert("version".into(), Value::from(next));
    object.insert("phase".into(), Value::from(PHASE_CONFIRMED));
    object.insert("pending_digest".into(), Value::from(pending_digest));
    serde_json::to_vec(&value).map_err(|_| "protected record invalid".into())
}


pub(crate) fn check_attempt(
    db: &Connection,
    user: &str,
    app: &str,
    request: &str,
    operation: &str,
    allow_started: bool,
    allow_confirmed: bool,
) -> Result<String, String> {
    let table: i64 = db
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='experimental_attempts'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if table == 0 {
        return Err("activation attempt missing".into());
    }
    let row: Option<(String, String)> = db
        .query_row(
            "SELECT operation, state FROM experimental_attempts WHERE user=?1 AND app=?2 AND request=?3",
            params![user, app, request],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some((stored_operation, state)) = row else {
        return Err("activation attempt missing".into());
    };
    if stored_operation != operation {
        return Err("activation attempt mismatch".into());
    }
    if !((state == "started" && allow_started) || (state == "confirmed" && allow_confirmed)) {
        return Err("activation attempt mismatch".into());
    }
    Ok(state)
}

fn required_table(db: &Connection, name: &str) -> Result<(), String> {
    if crate::table_exists(db, name)? {
        Ok(())
    } else {
        Err("activation evidence unavailable".into())
    }
}

struct InspectionLock {
    file: File,
    path: PathBuf,
}

impl InspectionLock {
    /// Take only a shared flock on the existing authority lock file. The file
    /// is opened read-only and never created, written or replaced.
    fn acquire(state_path: &Path) -> Result<Self, String> {
        let canonical = state_path
            .canonicalize()
            .map_err(|_| "installation unavailable")?;
        let directory = canonical.parent().ok_or("installation unavailable")?;
        let path = directory.join("authority.lock");
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&path)
            .map_err(|_| "installation lock unavailable".to_string())?;
        let metadata = file.metadata().map_err(|e| e.to_string())?;
        if !metadata.file_type().is_file() || metadata.nlink() != 1 {
            return Err("invalid installation lock".into());
        }
        // SAFETY: valid open read-only descriptor; flock changes only its
        // advisory lock and excludes the host's LOCK_EX while held.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } != 0 {
            return Err("installation busy".into());
        }
        let lock = Self { file, path };
        lock.check()?;
        Ok(lock)
    }
    fn check(&self) -> Result<(), String> {
        let a = self.file.metadata().map_err(|e| e.to_string())?;
        let b = std::fs::symlink_metadata(&self.path).map_err(|e| e.to_string())?;
        if !b.file_type().is_file()
            || b.file_type().is_symlink()
            || a.nlink() != 1
            || b.nlink() != 1
            || (a.dev(), a.ino()) != (b.dev(), b.ino())
        {
            return Err("installation lock replaced".into());
        }
        Ok(())
    }
}

fn authority_gate(db: &Connection, user: &str, device: &str) -> Result<(), String> {
    let (stored_user, stored_device): (String, String) = db
        .query_row("SELECT user,device FROM authority WHERE id=1", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(|_| "installation identity unavailable".to_string())?;
    if stored_user != user || stored_device != device {
        return Err("installation identity mismatch".into());
    }
    let blocked: i64 = db
        .query_row("SELECT blocked FROM authority_gate WHERE id=1", [], |r| {
            r.get(0)
        })
        .map_err(|_| "authority gate unavailable".to_string())?;
    if blocked != 0 {
        return Err("installation authority blocked".into());
    }
    Ok(())
}

struct ReadSnapshot {
    db: Connection,
    canonical: PathBuf,
    lock: InspectionLock,
}

impl ReadSnapshot {
    fn open(state_path: &Path) -> Result<Self, String> {
        let canonical = state_path.canonicalize().map_err(|_| "installation unavailable")?;
        let lock = InspectionLock::acquire(&canonical)?;
        let db =
            Connection::open_with_flags(&canonical, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|_| "installation database unavailable".to_string())?;
        db.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?;
        Ok(Self { db, canonical, lock })
    }

    fn finish(&self, tx: rusqlite::Transaction<'_>) -> Result<(), String> {
        self.lock.check()?;
        tx.commit().map_err(|e| e.to_string())?;
        self.lock.check()
    }
}

/// Independently reopen a committed activation read-only: a shared flock on
/// the existing installation lock, one SQLite read transaction, and no table
/// creation, authority mutation, signing or enabling. It checks installed
/// identity, an unblocked authority gate and the exact Head phase matching all
/// committed evidence.
pub fn inspect_readonly(
    state_path: &Path,
    user: &str,
    device: &str,
    page: &str,
    app: &str,
    request: &str,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
) -> Result<Inspection, String> {
    let snapshot = ReadSnapshot::open(state_path)?;
    let tx = snapshot.db.unchecked_transaction().map_err(|e| e.to_string())?;
    for table in [
        "requests",
        "candidates",
        "current_versions",
        "activations",
        "recovery_intents",
        "experimental_activations",
    ] {
        required_table(&tx, table)?;
    }
    authority_gate(&tx, user, device)?;
    let install = installation_for_path(&snapshot.canonical, t)?;
    let record = read_head(head, user, device, &install)?;
    let (current_request, package, current_id, current_build) =
        current_row(&tx, user, app)?;
    let trust = checked_trust(t)?;
    let v = pawko_personal_trust::verify(
        &trust,
        &package,
        "",
        app,
        &HostProfile::new(t.runtime),
        t.approved,
    )?;
    if current_request != request
        || v.sha256 != current_id
        || i64::try_from(v.app.build).ok() != Some(current_build)
    {
        return Err("protected activation mismatch".into());
    }
    let binding = Binding {
        installation: &install,
        user,
        device,
        page: Some(page),
        app,
        request,
    };
    check_binding(&record, &binding, &package, &v)?;
    let inspection = match record.phase.as_str() {
        PHASE_PENDING => {
            check_phase_shape(&record, PHASE_PENDING)?;
            check_attempt(&tx, user, app, request, &record.operation, true, false)?;
            let pending_digest = hash(&record.raw);
            committed_state(
                &tx,
                user,
                app,
                request,
                &record,
                &package,
                &v,
                t,
                head,
                &pending_digest,
                None,
            )?;
            Inspection::PendingCommitted {
                version: record.version,
                digest: record.digest_hex(),
                build: record.target_build,
                pending_digest,
            }
        }
        PHASE_CONFIRMED => {
            check_phase_shape(&record, PHASE_CONFIRMED)?;
            check_attempt(&tx, user, app, request, &record.operation, true, true)?;
            let pending_digest = record
                .pending_digest
                .clone()
                .ok_or("protected record invalid")?;
            check_confirmed_pending(head, user, device, &install, &record, &pending_digest)?;
            committed_state(
                &tx,
                user,
                app,
                request,
                &record,
                &package,
                &v,
                t,
                head,
                &pending_digest,
                None,
            )?;
            Inspection::Confirmed {
                version: record.version,
                digest: record.digest_hex(),
                build: record.target_build,
                pending_digest,
            }
        }
        _ => return Err("activation not committed".into()),
    };
    confirm_head_unchanged(head, user, device, &install, &record)?;
    snapshot.finish(tx)?;
    Ok(inspection)
}
