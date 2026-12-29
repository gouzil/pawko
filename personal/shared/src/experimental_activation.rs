//! Experimental only. The host supplies a protected independent Head adapter;
//! all calls must hold the same authenticated installation lock.
use crate::{Ticket, recovery::TrustInput};
use nsh_package::{HostProfile, VerifiedPackage};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// A trusted independent Head reader, never a page or builder capability.
pub trait ActivationHead {
    fn read(
        &self,
        user: &str,
        device: &str,
        installation: &str,
    ) -> Result<(u64, [u8; 32], Vec<u8>), String>;
}
pub(crate) fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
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
    let parent = std::path::Path::new(&path)
        .parent()
        .ok_or("installation unavailable")?
        .canonicalize()
        .map_err(|_| "installation unavailable")?;
    Ok(hash(
        format!("{}\0{}", parent.display(), t.root.to_base64()).as_bytes(),
    ))
}
/// Fully verifies one immutable record against the request, current version,
/// candidate, capabilities and trust while the caller holds the SQL transaction.
pub(crate) fn verify(
    db: &Connection,
    ticket: &Ticket,
    app: &str,
    request: &str,
    package: &[u8],
    v: &VerifiedPackage,
    t: &TrustInput<'_>,
    head: &dyn ActivationHead,
    phase: &str,
) -> Result<(u64, [u8; 32], Vec<u8>), String> {
    if ticket.scope.task != request {
        return Err("protected request scope mismatch".into());
    }
    let install = installation(db, t)?;
    let (version, digest, raw) = head.read(&ticket.scope.user, &ticket.scope.device, &install)?;
    if version == 0 || <[u8; 32]>::from(Sha256::digest(&raw)) != digest {
        return Err("protected head mismatch".into());
    }
    let record: Value = serde_json::from_slice(&raw).map_err(|_| "protected record invalid")?;
    if record.as_object().is_none_or(|o| o.len() != 18)
        || record["version"].as_u64() != Some(version)
        || text(&record, "domain")? != "personal-build.v1"
        || text(&record, "installation")? != install
        || text(&record, "user")? != ticket.scope.user
        || text(&record, "device")? != ticket.scope.device
        || text(&record, "authorization_page")? != ticket.scope.page
        || text(&record, "app")? != app
        || text(&record, "request")? != request
        || text(&record, "phase")? != phase
    {
        return Err("protected record scope mismatch".into());
    }
    let operation = hash(
        format!(
            "personal-activation.v1\0{}\0{}\0{}\0{}\0{}\0{}",
            install,
            ticket.scope.user,
            app,
            request,
            text(&record, "request_digest")?,
            text(&record, "package_digest")?
        )
        .as_bytes(),
    );
    if text(&record, "operation")? != operation {
        return Err("protected operation mismatch".into());
    }
    let pending_digest = record
        .get("pending_digest")
        .ok_or("protected record invalid")?;
    if phase == "confirmed" {
        if pending_digest.as_str().is_none_or(|s| {
            s.len() != 64
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        }) {
            return Err("protected record invalid".into());
        }
    } else if !pending_digest.is_null() {
        return Err("protected record invalid".into());
    }
    let (source, stored, status): (String, String, String) = db
        .query_row(
            "SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
            params![ticket.scope.user, app, request],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| "request missing")?;
    if hash(source.as_bytes()) != stored
        || text(&record, "request_digest")? != stored
        || !matches!(status.as_str(), "chat_claimed" | "enabled")
    {
        return Err("protected request mismatch".into());
    }
    let req = crate::conversation::decode(&source)?;
    let base = record["base_build"]
        .as_u64()
        .ok_or("protected record invalid")?;
    let target = record["target_build"]
        .as_u64()
        .ok_or("protected record invalid")?;
    let base_i = i64::try_from(base).map_err(|_| "protected record invalid")?;
    let target_i = i64::try_from(target).map_err(|_| "protected record invalid")?;
    if req.base.as_ref().is_none_or(|b| {
        b.build != base || b.package_sha256 != text(&record, "base_digest").unwrap_or("")
    }) || target <= base
        || v.app.build != target
        || text(&record, "package_digest")? != hash(package)
        || text(&record, "output_digest")? != hash(v.source.as_bytes())
        || text(&record, "capabilities_digest")?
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
    let other:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM requests WHERE user=?1 AND app=?2 AND request<>?3 AND status IN ('chat_pending','chat_claimed'))",params![ticket.scope.user,app,request],|r|r.get(0)).map_err(|e|e.to_string())?;
    if other {
        return Err("other build unresolved".into());
    }
    let (current, build): (Vec<u8>, i64) = db
        .query_row(
            "SELECT package,build FROM current_versions WHERE user=?1 AND app=?2",
            params![ticket.scope.user, app],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "base unavailable")?;
    let mut trust =
        pawko_personal_trust::open_store(t.directory, pawko_personal_trust::StoreAccess::Existing)?;
    trust.add_root(t.root.clone());
    if build == base_i {
        if hash(&current) != text(&record, "base_digest")?
            || trust.accepted_build(app) != Some(base)
        {
            return Err("protected base mismatch".into());
        }
        pawko_personal_trust::verify(
            &trust,
            &current,
            "",
            app,
            &HostProfile::new(t.runtime),
            t.approved,
        )?;
    } else {
        let activation: Option<i64> = db
            .query_row(
                "SELECT build FROM activations WHERE user=?1 AND app=?2 AND request=?3",
                params![ticket.scope.user, app, request],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if status != "enabled"
            || build != target_i
            || current != package
            || activation != Some(build)
            || trust.accepted_build(app) != Some(target)
        {
            return Err("protected activation mismatch".into());
        }
    }
    if head.read(&ticket.scope.user, &ticket.scope.device, &install)?
        != (version, digest, raw.clone())
    {
        return Err("protected head changed".into());
    }
    Ok((version, digest, raw))
}
pub(crate) fn record_field(raw: &[u8], field: &str) -> Result<String, String> {
    let v: Value = serde_json::from_slice(raw).map_err(|_| "protected record invalid")?;
    Ok(text(&v, field)?.to_owned())
}
