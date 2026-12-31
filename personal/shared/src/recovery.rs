//! Experimental serialized recovery. Platform protection and authenticated
//! session/authorization remain host responsibilities; this does not load views.
use crate::{Service, Ticket, check_authority};
use nsh_package::{HostProfile, PublicKey};
use pawko_personal_trust::{StoreAccess, accept, open_store, verify};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct TrustInput<'a> {
    pub directory: &'a Path,
    pub root: &'a PublicKey,
    pub approved: &'a Option<Value>,
    pub runtime: &'a str,
}

/// A host-owned one-shot receipt; it is not a user, device, or OS authorization.
#[derive(Clone, Debug)]
pub struct StartupLease {
    user: String,
    device: String,
    page: String,
    task: String,
    app: String,
    request: String,
    attempt: String,
    build: i64,
    digest: String,
    instance: u64,
    session: u64,
    generation: i64,
}
pub struct PreparedStart {
    pub package: Vec<u8>,
    pub lease: StartupLease,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupOutcome {
    Healthy,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupState {
    Eligible,
    Unconfirmed,
    Failed,
    LegacyUntracked,
}
pub(crate) fn trust(t: &TrustInput<'_>) -> Result<nsh_package::TrustStore, String> {
    let mut x = open_store(t.directory, StoreAccess::Existing)?;
    x.add_root(t.root.clone());
    Ok(x)
}
pub(crate) fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn schema(db: &rusqlite::Connection) -> Result<(), String> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS candidates (user TEXT NOT NULL,app TEXT NOT NULL,request TEXT NOT NULL,package BLOB NOT NULL,identity TEXT NOT NULL,build INTEGER NOT NULL,PRIMARY KEY(user,app,request)); CREATE TABLE IF NOT EXISTS current_versions (user TEXT NOT NULL,app TEXT NOT NULL,request TEXT NOT NULL,package BLOB NOT NULL,identity TEXT NOT NULL,build INTEGER NOT NULL,PRIMARY KEY(user,app)); CREATE TABLE IF NOT EXISTS activations (user TEXT NOT NULL,app TEXT NOT NULL,request TEXT NOT NULL,identity TEXT NOT NULL,build INTEGER NOT NULL,PRIMARY KEY(user,app,request)); CREATE TABLE IF NOT EXISTS recovery_intents (user TEXT NOT NULL,app TEXT NOT NULL,request TEXT NOT NULL,identity TEXT NOT NULL,build INTEGER NOT NULL,digest TEXT NOT NULL,previous_identity TEXT,previous_build INTEGER,PRIMARY KEY(user,app)); CREATE TABLE IF NOT EXISTS startup_attempts (user TEXT NOT NULL,app TEXT NOT NULL,attempt TEXT NOT NULL,request TEXT NOT NULL,build INTEGER NOT NULL,digest TEXT NOT NULL,outcome TEXT NOT NULL,PRIMARY KEY(user,app,attempt)); CREATE TABLE IF NOT EXISTS startup_owners (user TEXT NOT NULL,app TEXT NOT NULL,attempt TEXT NOT NULL,instance TEXT NOT NULL,session TEXT NOT NULL,generation INTEGER NOT NULL,page TEXT NOT NULL,task TEXT NOT NULL,PRIMARY KEY(user,app,attempt));").map_err(|e|e.to_string())
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ExperimentalEvidence {
    None,
    Confirmed,
    Unconfirmed,
}
// Default paths have no independent Head capability. They can distinguish a
// durable confirmed fence/marker from unconfirmed evidence, but must not trust
// local SQLite alone as proof of Head confirmation, so both remain blocked
// with distinct reasons until an explicit protected path is used.
fn experimental_evidence(
    db: &rusqlite::Connection,
    user: &str,
    app: &str,
) -> Result<ExperimentalEvidence, String> {
    let marker = if crate::table_exists(db, "experimental_activations")? {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM experimental_activations WHERE user=?1 AND app=?2)",
            params![user, app],
            |r| r.get::<_, bool>(0),
        )
        .map_err(|_| "activation evidence unavailable".to_string())?
    } else {
        false
    };
    let attempts = crate::table_exists(db, "experimental_attempts")?;
    let any_attempt = if attempts {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM experimental_attempts WHERE user=?1 AND app=?2)",
            params![user, app],
            |r| r.get::<_, bool>(0),
        )
        .map_err(|_| "activation evidence unavailable".to_string())?
    } else {
        false
    };
    let confirmed = if marker && attempts {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM experimental_activations m JOIN experimental_attempts a ON a.user=m.user AND a.app=m.app AND a.request=m.request AND a.operation=m.operation AND a.state='confirmed' WHERE m.user=?1 AND m.app=?2) AND NOT EXISTS(SELECT 1 FROM experimental_attempts a WHERE a.user=?1 AND a.app=?2 AND a.state<>'confirmed')",
            params![user, app],
            |r| r.get::<_, bool>(0),
        )
        .map_err(|_| "activation evidence unavailable".to_string())?
    } else {
        false
    };
    if confirmed {
        Ok(ExperimentalEvidence::Confirmed)
    } else if marker || any_attempt {
        Ok(ExperimentalEvidence::Unconfirmed)
    } else {
        Ok(ExperimentalEvidence::None)
    }
}
// A pending conversation blocks version changes for its app until a trusted
// build result and explicit approval can be checked at each recovery boundary.
pub(crate) fn require_nonconversation_request(
    db: &rusqlite::Connection,
    user: &str,
    app: &str,
    request: &str,
) -> Result<(), String> {
    let (source, digest, status): (String, String, String) = db
        .query_row(
            "SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
            params![user, app, request],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| "request missing")?;
    if hash(source.as_bytes()) != digest {
        return Err("queued request corrupt".into());
    }
    let conversation = status.starts_with("chat_")
        || serde_json::from_str::<Value>(&source)
            .ok()
            .and_then(|v| v.get("kind").and_then(Value::as_str).map(str::to_owned))
            .as_deref()
            == Some("personal.conversation.v1");
    let unresolved: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM requests WHERE user=?1 AND app=?2 AND status IN ('chat_pending','chat_claimed','chat_handoff'))",
        params![user, app], |r| r.get(0),
    ).map_err(|e| e.to_string())?;
    if conversation || unresolved {
        return Err("conversation build authority unavailable".into());
    }
    // Default recovery never consults the independent Head, so even a durable
    // confirmed fence/marker is not accepted as independent evidence here.
    match experimental_evidence(db, user, app)? {
        ExperimentalEvidence::Confirmed => {
            return Err("confirmed experimental activation requires protected upgrade".into())
        }
        ExperimentalEvidence::Unconfirmed => {
            return Err("protected activation requires recovery".into())
        }
        ExperimentalEvidence::None => {}
    }
    Ok(())
}
#[cfg(feature = "experimental-build-activation")]
pub(crate) type ExperimentalHead<'a> = Option<&'a dyn crate::experimental_activation::ActivationHead>;
#[cfg(not(feature = "experimental-build-activation"))]
pub(crate) type ExperimentalHead<'a> = Option<&'a ()>;
type Current = Option<(String, i64)>;
fn current(db: &rusqlite::Connection, user: &str, app: &str) -> Result<Current, String> {
    db.query_row(
        "SELECT identity,build FROM current_versions WHERE user=?1 AND app=?2",
        params![user, app],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(|e| e.to_string())
}
impl Service {
    pub(crate) fn apply_package_revocations(
        &self,
        t: &TrustInput<'_>,
        list: nsh_package::Revocations,
    ) -> Result<(u64, Vec<(String, Option<String>)>), String> {
        let sequence = trust(t)?.update_revocations(list).map_err(|e| e.to_string())?;
        let store = trust(t)?;
        let mut stopped = Vec::new();
        if crate::table_exists(&self.db, "current_versions")? {
            let mut query = self.db.prepare(
                "SELECT app, package FROM current_versions WHERE user=?1",
            ).map_err(|e| e.to_string())?;
            let installed = query.query_map([&self.user], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
            }).map_err(|e| e.to_string())?;
            for row in installed {
                let (app, package) = row.map_err(|e| e.to_string())?;
                match store.verify(&package, "") {
                    Ok(_) => (),
                    Err(nsh_package::Error::Revoked(_)) => {
                        let (_, identity, _, attempt) = crate::current_version(&self.db, &self.user, &app)?
                            .ok_or("current version missing")?;
                        stopped.push((identity, attempt));
                    }
                    Err(error) => return Err(error.to_string()),
                }
            }
        }
        Ok((sequence, stopped))
    }

    /// Stores an immutable, verified candidate for an existing queued draft.
    /// `attested_sha256` is independently supplied by the trusted build authority.
    pub fn preview_candidate(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        package: &[u8],
        attested_sha256: &str,
        t: &TrustInput<'_>,
    ) -> Result<(), String> {
        self.check(ticket, "version.preview", app)?;
        if hash(package) != attested_sha256 {
            return Err("build attestation mismatch".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        schema(&tx)?;
        require_nonconversation_request(&tx, &self.user, app, request)?;
        let trust = trust(t)?;
        let v = verify(
            &trust,
            package,
            "",
            app,
            &HostProfile::new(t.runtime),
            t.approved,
        )?;
        let build = i64::try_from(v.app.build).map_err(|_| "build overflow")?;
        let prior:Option<(String,i64,Vec<u8>)>=tx.query_row("SELECT identity,build,package FROM candidates WHERE user=?1 AND app=?2 AND request=?3",params![self.user,app,request],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e|e.to_string())?;
        if prior
            .as_ref()
            .is_some_and(|(id, b, p)| id != &v.sha256 || *b != build || p != package)
        {
            return Err("candidate conflict".into());
        }
        tx.execute(
            "INSERT OR IGNORE INTO candidates VALUES (?1,?2,?3,?4,?5,?6)",
            params![self.user, app, request, package, v.sha256, build],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }
    /// Durably records exact candidate and previous version before advancing trust.
    pub fn prepare_recovery(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
    ) -> Result<(), String> {
        self.check(ticket, "version.enable", app)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        schema(&tx)?;
        require_nonconversation_request(&tx, &self.user, app, request)?;
        let (bytes,id,build):(Vec<u8>,String,i64)=tx.query_row("SELECT package,identity,build FROM candidates WHERE user=?1 AND app=?2 AND request=?3",params![self.user,app,request],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"candidate missing")?;
        if hash(&bytes) != attested_sha256 {
            return Err("candidate attestation mismatch".into());
        }
        let tr = trust(t)?;
        let v = verify(
            &tr,
            &bytes,
            "",
            app,
            &HostProfile::new(t.runtime),
            t.approved,
        )?;
        if v.sha256 != id || i64::try_from(v.app.build).ok() != Some(build) {
            return Err("candidate mismatch".into());
        }
        let prev = current(&tx, &self.user, app)?;
        let done: Option<(String, i64)> = tx
            .query_row(
                "SELECT identity,build FROM activations WHERE user=?1 AND app=?2 AND request=?3",
                params![self.user, app, request],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(done) = done {
            if done != (id.clone(), build)
                || prev != Some(done)
                || tr.accepted_build(app) != Some(build as u64)
            {
                return Err("activation mismatch".into());
            }
            return Ok(());
        }
        if let Some((_, b)) = &prev {
            if build < *b {
                return Err("rollback".into());
            }
        }
        let floor = tr.accepted_build(app).unwrap_or(0);
        if let Some((_, b)) = &prev {
            if floor < *b as u64 {
                return Err("trust floor behind database".into());
            }
        }
        let existing:Option<(String,String,i64,String,Option<String>,Option<i64>)>=tx.query_row("SELECT request,identity,build,digest,previous_identity,previous_build FROM recovery_intents WHERE user=?1 AND app=?2",params![self.user,app],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(|e|e.to_string())?;
        let desired = (
            request.to_owned(),
            id.clone(),
            build,
            attested_sha256.to_owned(),
            prev.as_ref().map(|p| p.0.clone()),
            prev.as_ref().map(|p| p.1),
        );
        if let Some(old) = existing {
            if old != desired {
                return Err("different pending intent".into());
            }
        } else {
            if floor > prev.as_ref().map(|p| p.1 as u64).unwrap_or(0) {
                return Err("unexplained trust floor".into());
            }
            tx.execute(
                "INSERT INTO recovery_intents VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    self.user,
                    app,
                    request,
                    id,
                    build,
                    attested_sha256,
                    desired.4,
                    desired.5
                ],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }
    /// Reverify a current package; reject while its official floor has advanced.
    pub fn reopen_version(
        &mut self,
        ticket: &Ticket,
        app: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
    ) -> Result<Option<Vec<u8>>, String> {
        self.reopen_inner(ticket, app, attested_sha256, t, None, false)
    }
    #[cfg(feature = "experimental-build-activation")]
    pub(crate) fn reopen_experimental(
        &mut self,
        ticket: &Ticket,
        app: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<Option<Vec<u8>>, String> {
        self.reopen_inner(ticket, app, attested_sha256, t, Some(head), false)
    }
    #[cfg(feature = "experimental-build-activation")]
    pub(crate) fn reenable_app(
        &mut self,
        ticket: &Ticket,
        app: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: ExperimentalHead<'_>,
    ) -> Result<(), String> {
        self.reopen_inner(ticket, app, attested_sha256, t, head, true)?
            .ok_or_else(|| "application not installed".into())
            .map(|_| ())
    }
    pub(crate) fn reopen_inner(
        &mut self,
        ticket: &Ticket,
        app: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: ExperimentalHead<'_>,
        reenable: bool,
    ) -> Result<Option<Vec<u8>>, String> {
        self.check(ticket, if reenable { "app.reenable" } else { "version.open" }, app)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        schema(&tx)?;
        let row: Option<(Vec<u8>, String, i64, String)> = tx
            .query_row(
                "SELECT package,identity,build,request FROM current_versions WHERE user=?1 AND app=?2",
                params![self.user, app],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let tr = trust(t)?;
        let result = if let Some((bytes, id, build, request)) = row {
            // For versions installed by this recovery path, a start must never be
            // retried while its receipt is missing or its failure is recorded.
            let tracked:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM activations WHERE user=?1 AND app=?2 AND request=?3 AND identity=?4 AND build=?5)",params![self.user,app,request,id,build],|r|r.get(0)).map_err(|e|e.to_string())?;
            if reenable && !tracked {
                return Err("version requires explicit migration".into());
            }
            if head.is_none() {
                match experimental_evidence(&tx, &self.user, app)? {
                    ExperimentalEvidence::Confirmed => {
                        return Err(
                            "confirmed experimental activation requires protected reopen".into(),
                        )
                    }
                    ExperimentalEvidence::Unconfirmed => {
                        return Err("protected reopen required".into())
                    }
                    ExperimentalEvidence::None => {}
                }
            }
            let source: Option<(String, String)> = tx
                .query_row(
                    "SELECT source,digest FROM requests WHERE user=?1 AND app=?2 AND request=?3",
                    params![self.user, app, request],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(|_| "version request unavailable")?;
            if tracked && source.is_none() {
                return Err("version request unavailable".into());
            }
            if let Some((source, source_digest)) = source {
                if hash(source.as_bytes()) != source_digest {
                    return Err("version request corrupt".into());
                }
                let conversation = serde_json::from_str::<Value>(&source)
                    .ok()
                    .and_then(|v| v.get("kind").and_then(Value::as_str).map(str::to_owned))
                    .as_deref()
                    == Some("personal.conversation.v1");
                if conversation && head.is_none() {
                    return Err("protected reopen required".into());
                }
                if head.is_some() && !conversation {
                    return Err("protected request required".into());
                }
            } else if head.is_some() {
                return Err("protected request required".into());
            }
            if tracked {
                let status: Option<String> = tx
                    .query_row(
                        "SELECT status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
                        params![self.user, app, request],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(|e| e.to_string())?;
                match status.as_deref() {
                    Some("enabled") => {}
                    Some("startup_pending") => return Err("startup result unconfirmed".into()),
                    Some("startup_failed") => return Err("startup failed; version disabled".into()),
                    _ => return Err("version state unavailable".into()),
                }
            }
            if hash(&bytes) != attested_sha256 {
                return Err("current attestation mismatch".into());
            }
            let v = verify(
                &tr,
                &bytes,
                "",
                app,
                &HostProfile::new(t.runtime),
                t.approved,
            )?;
            if v.sha256 != id
                || i64::try_from(v.app.build).ok() != Some(build)
                || tr.accepted_build(app) != Some(build as u64)
            {
                return Err("current trust mismatch".into());
            }
            #[cfg(feature = "experimental-build-activation")]
            if let Some(head) = head {
                let record = crate::experimental_activation::verify_confirmed_for_use(
                    &tx, ticket, app, &request, &bytes, &v, t, head,
                )?;
                // The older aff0 fixture predates the attempt fence; all new
                // transactions require an exact matching fence row.
                if crate::table_exists(&tx, "experimental_attempts")? {
                    crate::experimental_activation::check_attempt(
                        &tx,
                        &self.user,
                        app,
                        &request,
                        record.operation(),
                        true,
                        true,
                    )?;
                }
            }
            Some(bytes)
        } else {
            None
        };
        if reenable && result.is_some() && crate::app_lifecycle::state(&tx, &self.user, app)?.1 {
            tx.execute(
                "UPDATE app_lifecycle SET disabled=0 WHERE user=?1 AND app=?2 AND disabled=1",
                params![self.user, app],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(result)
    }
    /// Write a durable pending marker before returning any package to a launcher.
    /// The platform must route every execution through this gate, protect the DB,
    /// serialize the OS/session checks, and reject an unknown outcome on restart.
    pub fn begin_start(
        &mut self,
        start: &Ticket,
        open: &Ticket,
        app: &str,
        digest: &str,
        attempt: &str,
        t: &TrustInput<'_>,
    ) -> Result<PreparedStart, String> {
        self.begin_start_inner(start, open, app, digest, attempt, t, None)
    }
    #[cfg(feature = "experimental-build-activation")]
    pub(crate) fn begin_start_experimental(
        &mut self,
        start: &Ticket,
        open: &Ticket,
        app: &str,
        digest: &str,
        attempt: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<PreparedStart, String> {
        self.begin_start_inner(start, open, app, digest, attempt, t, Some(head))
    }
    fn begin_start_inner(
        &mut self,
        start: &Ticket,
        open: &Ticket,
        app: &str,
        digest: &str,
        attempt: &str,
        t: &TrustInput<'_>,
        head: ExperimentalHead<'_>,
    ) -> Result<PreparedStart, String> {
        self.check(start, "version.start", app)?;
        self.check(open, "version.open", app)?;
        if start.scope.page != open.scope.page || start.scope.task != open.scope.task {
            return Err("start scope mismatch".into());
        }
        if attempt.is_empty()
            || attempt.len() > 128
            || !attempt
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return Err("invalid start attempt".into());
        }
        let package = self
            .reopen_inner(open, app, digest, t, head, false)?
            .ok_or("no current version")?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, start)?;
        check_authority(&tx, open)?;
        schema(&tx)?;
        let (request,build,identity,stored):(String,i64,String,Vec<u8>)=tx.query_row("SELECT request,build,identity,package FROM current_versions WHERE user=?1 AND app=?2",params![self.user,app],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|_|"current version missing")?;
        if stored != package || hash(&stored) != digest {
            return Err("current version changed".into());
        }
        #[cfg(feature = "experimental-build-activation")]
        if let Some(head) = head {
            let tr = trust(t)?;
            let v = verify(
                &tr,
                &stored,
                "",
                app,
                &HostProfile::new(t.runtime),
                t.approved,
            )?;
            if v.sha256 != identity
                || i64::try_from(v.app.build).ok() != Some(build)
                || tr.accepted_build(app) != u64::try_from(build).ok()
            {
                return Err("current trust mismatch".into());
            }
            let record = crate::experimental_activation::verify_confirmed_for_use(
                &tx, open, app, &request, &stored, &v, t, head,
            )?;
            if crate::table_exists(&tx, "experimental_attempts")? {
                crate::experimental_activation::check_attempt(
                    &tx,
                    &self.user,
                    app,
                    &request,
                    record.operation(),
                    true,
                    true,
                )?;
            }
        }
        let tracked:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM activations WHERE user=?1 AND app=?2 AND request=?3 AND identity=?4 AND build=?5)",params![self.user,app,request,identity,build],|r|r.get(0)).map_err(|e|e.to_string())?;
        if !tracked {
            return Err("version requires explicit migration".into());
        }
        if tx.execute("UPDATE requests SET status='startup_pending' WHERE user=?1 AND app=?2 AND request=?3 AND status='enabled'",params![self.user,app,request]).map_err(|e|e.to_string())?!=1 {return Err("version not eligible to start".into());}
        tx.execute(
            "INSERT INTO startup_attempts VALUES (?1,?2,?3,?4,?5,?6,'pending')",
            params![self.user, app, attempt, request, build, digest],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO startup_owners VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                self.user,
                app,
                attempt,
                start.instance.to_string(),
                start.session.to_string(),
                start.generation,
                start.scope.page,
                start.scope.task
            ],
        )
        .map_err(|e| e.to_string())?;
        let lease = StartupLease {
            user: self.user.clone(),
            device: self.device.clone(),
            page: start.scope.page.clone(),
            task: start.scope.task.clone(),
            app: app.into(),
            request,
            attempt: attempt.into(),
            build,
            digest: digest.into(),
            instance: start.instance,
            session: start.session,
            generation: start.generation,
        };
        tx.commit().map_err(|e| e.to_string())?;
        Ok(PreparedStart { package, lease })
    }
    /// Resolve exactly the pending attempt; late, revoked, and duplicate receipts fail.
    pub fn finish_start(
        &mut self,
        start: &Ticket,
        lease: &StartupLease,
        outcome: StartupOutcome,
        t: &TrustInput<'_>,
    ) -> Result<(), String> {
        self.check(start, "version.start", &lease.app)?;
        if self.user != lease.user
            || self.device != lease.device
            || start.scope.page != lease.page
            || start.scope.task != lease.task
            || start.instance != lease.instance
            || start.session != lease.session
            || start.generation != lease.generation
        {
            return Err("stale startup receipt".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, start)?;
        schema(&tx)?;
        let (request,build,identity,package):(String,i64,String,Vec<u8>)=tx.query_row("SELECT request,build,identity,package FROM current_versions WHERE user=?1 AND app=?2",params![self.user,lease.app],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|_|"current version missing")?;
        if request != lease.request || build != lease.build || hash(&package) != lease.digest {
            return Err("stale startup receipt".into());
        }
        let tr = trust(t)?;
        let verified = verify(
            &tr,
            &package,
            "",
            &lease.app,
            &HostProfile::new(t.runtime),
            t.approved,
        )?;
        if verified.sha256 != identity
            || i64::try_from(verified.app.build).ok() != Some(build)
            || tr.accepted_build(&lease.app) != Some(build as u64)
        {
            return Err("current trust mismatch".into());
        }
        let (status, detail) = match outcome {
            StartupOutcome::Healthy => ("enabled", "healthy"),
            StartupOutcome::Failed => ("startup_failed", "startup_failed"),
        };
        if tx.execute("UPDATE startup_attempts SET outcome=?1 WHERE user=?2 AND app=?3 AND attempt=?4 AND request=?5 AND build=?6 AND digest=?7 AND outcome='pending'",params![detail,self.user,lease.app,lease.attempt,lease.request,lease.build,lease.digest]).map_err(|e|e.to_string())?!=1 {return Err("stale startup receipt".into());}
        if tx.execute("UPDATE requests SET status=?1 WHERE user=?2 AND app=?3 AND request=?4 AND status='startup_pending'",params![status,self.user,lease.app,lease.request]).map_err(|e|e.to_string())?!=1 {return Err("startup state changed".into());}
        tx.commit().map_err(|e| e.to_string())
    }
    /// Status is separate from package access so a disabled module can explain why.
    pub fn startup_state(
        &self,
        status: &Ticket,
        app: &str,
    ) -> Result<Option<StartupState>, String> {
        self.check(status, "version.status", app)?;
        let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
        check_authority(&tx, status)?;
        let row: Option<(String, String, i64)> = tx
            .query_row(
                "SELECT request,identity,build FROM current_versions WHERE user=?1 AND app=?2",
                params![self.user, app],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let result = if let Some((request, identity, build)) = row {
            let tracked:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM activations WHERE user=?1 AND app=?2 AND request=?3 AND identity=?4 AND build=?5)",params![self.user,app,request,identity,build],|r|r.get(0)).map_err(|e|e.to_string())?;
            if !tracked {
                Some(StartupState::LegacyUntracked)
            } else {
                let value: Option<String> = tx
                    .query_row(
                        "SELECT status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
                        params![self.user, app, request],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(|e| e.to_string())?;
                Some(match value.as_deref() {
                    Some("enabled") => StartupState::Eligible,
                    Some("startup_pending") => StartupState::Unconfirmed,
                    Some("startup_failed") => StartupState::Failed,
                    _ => return Err("version state unavailable".into()),
                })
            }
        } else {
            None
        };
        tx.commit().map_err(|e| e.to_string())?;
        Ok(result)
    }
    pub fn resume_recovery(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
    ) -> Result<bool, String> {
        self.resume_inner(ticket, app, request, attested_sha256, t, || {})
    }
    #[cfg(feature = "recovery-test-hooks")]
    pub fn resume_test_hook(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        hook: impl FnOnce(),
    ) -> Result<bool, String> {
        self.resume_inner(ticket, app, request, attested_sha256, t, hook)
    }
    fn resume_inner(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        hook: impl FnOnce(),
    ) -> Result<bool, String> {
        self.check(ticket, "version.enable", app)?;
        #[cfg(test)]
        crate::test_pause("version.enable");
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        schema(&tx)?;
        require_nonconversation_request(&tx, &self.user, app, request)?;
        let prior: Option<(String, i64)> = tx
            .query_row(
                "SELECT identity,build FROM activations WHERE user=?1 AND app=?2 AND request=?3",
                params![self.user, app, request],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let (bytes,id,build):(Vec<u8>,String,i64)=tx.query_row("SELECT package,identity,build FROM candidates WHERE user=?1 AND app=?2 AND request=?3",params![self.user,app,request],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"candidate missing")?;
        if hash(&bytes) != attested_sha256 {
            return Err("candidate attestation mismatch".into());
        }
        let mut tr = trust(t)?;
        let profile = HostProfile::new(t.runtime);
        let v = verify(&tr, &bytes, "", app, &profile, t.approved)?;
        if v.sha256 != id || i64::try_from(v.app.build).ok() != Some(build) {
            return Err("candidate mismatch".into());
        }
        let cur = current(&tx, &self.user, app)?;
        if let Some(old) = prior {
            if old != (id.clone(), build)
                || cur != Some(old)
                || tr.accepted_build(app) != Some(build as u64)
            {
                return Err("activation mismatch".into());
            }
            return Ok(false);
        }
        let intent:Option<(String,String,i64,String,Option<String>,Option<i64>)>=tx.query_row("SELECT request,identity,build,digest,previous_identity,previous_build FROM recovery_intents WHERE user=?1 AND app=?2",params![self.user,app],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(|e|e.to_string())?;
        let expected = (
            request.to_owned(),
            id.clone(),
            build,
            attested_sha256.to_owned(),
            cur.as_ref().map(|p| p.0.clone()),
            cur.as_ref().map(|p| p.1),
        );
        if intent != Some(expected) {
            return Err("intent mismatch".into());
        }
        let floor = tr.accepted_build(app).unwrap_or(0);
        let old_floor = cur.as_ref().map(|p| p.1 as u64).unwrap_or(0);
        if floor < old_floor || (floor > old_floor && floor != build as u64) {
            return Err("unexplained trust floor".into());
        }
        if cur
            .as_ref()
            .is_some_and(|(old, b)| build < *b || (build == *b && id != *old))
        {
            return Err("rollback or conflict".into());
        }
        let changed = cur
            .as_ref()
            .is_none_or(|(old, b)| old != &id || *b != build);
        accept(&mut tr, &bytes, "", app, &profile, t.approved)?;
        hook();
        tx.execute(
            "INSERT INTO activations VALUES (?1,?2,?3,?4,?5)",
            params![self.user, app, request, id, build],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("INSERT INTO current_versions VALUES (?1,?2,?3,?4,?5,?6) ON CONFLICT(user,app) DO UPDATE SET request=excluded.request,package=excluded.package,identity=excluded.identity,build=excluded.build",params![self.user,app,request,bytes,id,build]).map_err(|e|e.to_string())?;
        tx.execute(
            "UPDATE requests SET status='enabled' WHERE user=?1 AND app=?2 AND request=?3",
            params![self.user, app, request],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "DELETE FROM recovery_intents WHERE user=?1 AND app=?2",
            params![self.user, app],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(changed)
    }
}

#[cfg(feature = "experimental-build-activation")]
fn verified_candidate(
    db: &rusqlite::Connection,
    t: &TrustInput<'_>,
    user: &str,
    app: &str,
    request: &str,
    attested_sha256: &str,
) -> Result<(Vec<u8>, String, i64, nsh_package::VerifiedPackage), String> {
    let (bytes, id, build): (Vec<u8>, String, i64) = db
        .query_row(
            "SELECT package,identity,build FROM candidates WHERE user=?1 AND app=?2 AND request=?3",
            params![user, app, request],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| "candidate missing")?;
    if hash(&bytes) != attested_sha256 {
        return Err("candidate attestation mismatch".into());
    }
    let tr = trust(t)?;
    let v = verify(
        &tr,
        &bytes,
        "",
        app,
        &HostProfile::new(t.runtime),
        t.approved,
    )?;
    if v.sha256 != id || i64::try_from(v.app.build).ok() != Some(build) {
        return Err("candidate mismatch".into());
    }
    Ok((bytes, id, build, v))
}

#[cfg(feature = "experimental-build-activation")]
fn publish_confirmation(
    head: &dyn crate::experimental_activation::ActivationHeadStore,
    user: &str,
    device: &str,
    install: &str,
    pending: &crate::experimental_activation::Record,
) -> Result<(), String> {
    let raw = crate::experimental_activation::confirmed_record(pending.raw())?;
    let version = pending
        .version()
        .checked_add(1)
        .ok_or("protected version overflow")?;
    let digest: [u8; 32] = Sha256::digest(&raw).into();
    head.publish(
        user,
        device,
        install,
        (pending.version(), pending.digest()),
        &raw,
    )
    .map_err(|e| e.message().to_string())?;
    let observed = crate::experimental_activation::read_head(head, user, device, install)?;
    if observed.version() != version || observed.digest() != digest || observed.raw() != raw {
        return Err("confirmation head mismatch".into());
    }
    Ok(())
}

#[cfg(feature = "experimental-build-activation")]
pub(crate) fn attempt_row(
    db: &rusqlite::Connection,
    user: &str,
    app: &str,
    request: &str,
) -> Result<Option<(String, String)>, String> {
    if !crate::table_exists(db, "experimental_attempts")? {
        return Ok(None);
    }
    db.query_row(
        "SELECT operation,state FROM experimental_attempts WHERE user=?1 AND app=?2 AND request=?3",
        params![user, app, request],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(|e| e.to_string())
}

#[cfg(feature = "experimental-build-activation")]
fn reject_existing_attempt(
    db: &rusqlite::Connection,
    user: &str,
    app: &str,
    request: &str,
) -> Result<(), String> {
    if let Some((_, state)) = attempt_row(db, user, app, request)? {
        return Err(if state == "confirmed" {
            "experimental activation exists".into()
        } else {
            "activation outcome uncertain".into()
        });
    }
    Ok(())
}

#[cfg(feature = "experimental-build-activation")]
fn fence_attempt(
    db: &rusqlite::Connection,
    user: &str,
    app: &str,
    request: &str,
    operation: &str,
) -> Result<(), String> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS experimental_attempts (user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL, operation TEXT NOT NULL, state TEXT NOT NULL, PRIMARY KEY(user,app,request)); CREATE TABLE IF NOT EXISTS experimental_fence_history (user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL, operation TEXT NOT NULL, state TEXT NOT NULL, PRIMARY KEY(user,app,request))").map_err(|e| e.to_string())?;
    reject_existing_attempt(db, user, app, request)?;
    let history: Option<(String, String)> = db
        .query_row(
            "SELECT operation,state FROM experimental_fence_history WHERE user=?1 AND app=?2 AND request=?3",
            params![user, app, request],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match history {
        Some((_, state)) if state == "fenced" => {
            // A fence existed for this request but is gone without the audited
            // explicit clear transition; never treat that as a fresh attempt.
            return Err("activation fence missing".into());
        }
        Some((_, state)) if state == "cleared" => {
            let updated = db
                .execute(
                    "UPDATE experimental_fence_history SET operation=?4,state='fenced' WHERE user=?1 AND app=?2 AND request=?3 AND state='cleared'",
                    params![user, app, request, operation],
                )
                .map_err(|e| e.to_string())?;
            if updated != 1 {
                return Err("activation fence history changed".into());
            }
        }
        Some(_) => return Err("activation fence history mismatch".into()),
        None => {
            db.execute(
                "INSERT INTO experimental_fence_history VALUES (?1,?2,?3,?4,'fenced')",
                params![user, app, request, operation],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    db.execute(
        "INSERT INTO experimental_attempts VALUES (?1,?2,?3,?4,'started')",
        params![user, app, request, operation],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(feature = "experimental-build-activation")]
fn attempt_matches(
    db: &rusqlite::Connection,
    user: &str,
    app: &str,
    request: &str,
    operation: &str,
    allow_started: bool,
    allow_confirmed: bool,
) -> Result<String, String> {
    crate::experimental_activation::check_attempt(
        db,
        user,
        app,
        request,
        operation,
        allow_started,
        allow_confirmed,
    )
}

#[cfg(feature = "experimental-build-activation")]
fn mark_attempt_confirmed(
    db: &rusqlite::Connection,
    user: &str,
    app: &str,
    request: &str,
    operation: &str,
) -> Result<(), String> {
    let state = attempt_matches(db, user, app, request, operation, true, true)?;
    if state == "started" {
        let updated = db
            .execute(
                "UPDATE experimental_attempts SET state='confirmed' WHERE user=?1 AND app=?2 AND request=?3 AND operation=?4 AND state='started'",
                params![user, app, request, operation],
            )
            .map_err(|e| e.to_string())?;
        if updated != 1 {
            return Err("activation attempt update failed".into());
        }
    }
    Ok(())
}

#[cfg(feature = "experimental-build-activation")]
fn intent_matches(
    db: &rusqlite::Connection,
    user: &str,
    app: &str,
    request: &str,
    id: &str,
    build: i64,
    attested_sha256: &str,
) -> Result<bool, String> {
    let cur = current(db, user, app)?;
    let expected = Some((
        request.to_owned(),
        id.to_owned(),
        build,
        attested_sha256.to_owned(),
        cur.as_ref().map(|p| p.0.clone()),
        cur.as_ref().map(|p| p.1),
    ));
    let intent: Option<(String, String, i64, String, Option<String>, Option<i64>)> = db
        .query_row(
            "SELECT request,identity,build,digest,previous_identity,previous_build FROM recovery_intents WHERE user=?1 AND app=?2",
            params![user, app],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(intent == expected)
}

#[cfg(feature = "experimental-build-activation")]
impl Service {
    /// Persist a verified candidate for a claimed conversation request only
    /// after an externally approved Head record binds the exact request and package.
    pub(crate) fn preview_experimental(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        package: &[u8],
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<(), String> {
        self.check(ticket, "version.preview", app)?;
        if hash(package) != attested_sha256 {
            return Err("build attestation mismatch".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        schema(&tx)?;
        reject_existing_attempt(&tx, &self.user, app, request)?;
        let tr = trust(t)?;
        let v = verify(
            &tr,
            package,
            "",
            app,
            &HostProfile::new(t.runtime),
            t.approved,
        )?;
        let build = i64::try_from(v.app.build).map_err(|_| "build overflow")?;
        let prior: Option<(String, i64, Vec<u8>)> = tx
            .query_row(
                "SELECT identity,build,package FROM candidates WHERE user=?1 AND app=?2 AND request=?3",
                params![self.user, app, request],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if prior
            .as_ref()
            .is_some_and(|(id, b, p)| id != &v.sha256 || *b != build || p != package)
        {
            return Err("candidate conflict".into());
        }
        tx.execute(
            "INSERT OR IGNORE INTO candidates VALUES (?1,?2,?3,?4,?5,?6)",
            params![self.user, app, request, package, v.sha256, build],
        )
        .map_err(|e| e.to_string())?;
        crate::experimental_activation::verify_approved(
            &tx, ticket, app, request, package, &v, t, head,
        )?;
        tx.commit().map_err(|e| e.to_string())
    }

    /// Durably record the exact candidate and previous base for a protected
    /// conversation activation after the approved Head record is rechecked.
    pub(crate) fn prepare_experimental(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<(), String> {
        self.check(ticket, "version.enable", app)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        schema(&tx)?;
        reject_existing_attempt(&tx, &self.user, app, request)?;
        let (bytes, id, build, v) =
            verified_candidate(&tx, t, &self.user, app, request, attested_sha256)?;
        crate::experimental_activation::verify_approved(
            &tx, ticket, app, request, &bytes, &v, t, head,
        )?;
        let prev = current(&tx, &self.user, app)?;
        let desired = (
            request.to_owned(),
            id.clone(),
            build,
            attested_sha256.to_owned(),
            prev.as_ref().map(|p| p.0.clone()),
            prev.as_ref().map(|p| p.1),
        );
        let existing: Option<(String, String, i64, String, Option<String>, Option<i64>)> = tx
            .query_row(
                "SELECT request,identity,build,digest,previous_identity,previous_build FROM recovery_intents WHERE user=?1 AND app=?2",
                params![self.user, app],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(old) = existing {
            if old != desired {
                return Err("different pending intent".into());
            }
        } else {
            tx.execute(
                "INSERT INTO recovery_intents VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    self.user,
                    app,
                    request,
                    id,
                    build,
                    attested_sha256,
                    desired.4,
                    desired.5
                ],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    /// Actual experimental activation transaction. The pending Head record is
    /// CAS-published before any trust/SQLite mutation, the SQLite rows commit
    /// inside the installation lock, post-commit evidence is re-read and only
    /// then is the adjacent confirmed record published. An existing committed
    /// pending state is reconciled without re-activating; an unknown state
    /// returns an error and is never retried or re-signed.
    pub(crate) fn activate_experimental(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHeadStore,
    ) -> Result<bool, String> {
        self.activate_experimental_inner(
            ticket,
            app,
            request,
            attested_sha256,
            t,
            head,
            || {},
            || {},
        )
    }

    #[cfg(feature = "recovery-test-hooks")]
    pub(crate) fn activate_experimental_hook(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHeadStore,
        after_accept: impl FnOnce(),
        after_commit: impl FnOnce(),
    ) -> Result<bool, String> {
        self.activate_experimental_inner(
            ticket,
            app,
            request,
            attested_sha256,
            t,
            head,
            after_accept,
            after_commit,
        )
    }

    fn activate_experimental_inner(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHeadStore,
        after_accept: impl FnOnce(),
        after_commit: impl FnOnce(),
    ) -> Result<bool, String> {
        use crate::experimental_activation::{
            self as ea, PHASE_APPROVED, PHASE_CONFIRMED, PHASE_PENDING,
        };
        self.check(ticket, "version.enable", app)?;
        if ticket.scope.task != request || ticket.scope.resource != app {
            return Err("protected request scope mismatch".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        schema(&tx)?;
        let (bytes, id, build, v) =
            verified_candidate(&tx, t, &self.user, app, request, attested_sha256)?;
        let install = ea::installation(&tx, t)?;
        let record = ea::read_head(head, &self.user, &self.device, &install)?;
        match record.phase() {
            PHASE_CONFIRMED => {
                let record =
                    ea::verify_confirmed(&tx, ticket, app, request, &bytes, &v, t, head)?;
                let state = attempt_matches(
                    &tx,
                    &self.user,
                    app,
                    request,
                    record.operation(),
                    true,
                    true,
                )?;
                tx.commit().map_err(|e| e.to_string())?;
                check_authority(&self.db, ticket)?;
                if state != "confirmed" {
                    return Err("explicit confirmation required".into());
                }
                Ok(false)
            }
            PHASE_PENDING => {
                match ea::verify_committed_pending(
                    &tx, ticket, app, request, &bytes, &v, t, head,
                ) {
                    Ok(pending) => {
                        attempt_matches(
                            &tx,
                            &self.user,
                            app,
                            request,
                            pending.operation(),
                            true,
                            false,
                        )?;
                        tx.commit().map_err(|e| e.to_string())?;
                        check_authority(&self.db, ticket)?;
                        Err("explicit confirmation required".into())
                    }
                    Err(error) => {
                        // Pending Head without a committed enabled request is an
                        // unknown outcome: never publish again or enable.
                        let status: Option<String> = tx
                            .query_row(
                                "SELECT status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
                                params![self.user, app, request],
                                |r| r.get(0),
                            )
                            .optional()
                            .map_err(|e| e.to_string())?;
                        if status.as_deref() != Some("enabled") {
                            Err("activation outcome unconfirmed".into())
                        } else {
                            Err(error)
                        }
                    }
                }
            }
            PHASE_APPROVED => {
                let approved =
                    ea::verify_approved(&tx, ticket, app, request, &bytes, &v, t, head)?;
                if !intent_matches(
                    &tx,
                    &self.user,
                    app,
                    request,
                    &id,
                    build,
                    attested_sha256,
                )? {
                    return Err("intent mismatch".into());
                }
                reject_existing_attempt(&tx, &self.user, app, request)?;
                fence_attempt(&tx, &self.user, app, request, approved.operation())?;
                tx.commit().map_err(|e| e.to_string())?;
                // The durable started fence now makes any later unknown outcome
                // block instead of allowing a second publication or enable.
                let tx = self
                    .db
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(|e| e.to_string())?;
                check_authority(&tx, ticket)?;
                let (bytes, id, build, v) =
                    verified_candidate(&tx, t, &self.user, app, request, attested_sha256)?;
                let approved =
                    ea::verify_approved(&tx, ticket, app, request, &bytes, &v, t, head)?;
                if !intent_matches(
                    &tx,
                    &self.user,
                    app,
                    request,
                    &id,
                    build,
                    attested_sha256,
                )? {
                    return Err("intent mismatch".into());
                }
                if attempt_row(&tx, &self.user, app, request)?
                    != Some((approved.operation().to_owned(), "started".to_owned()))
                {
                    return Err("activation outcome uncertain".into());
                }
                let pending_raw = ea::pending_record(&approved)?;
                let expected_version = approved
                    .version()
                    .checked_add(1)
                    .ok_or("protected version overflow")?;
                let expected_digest: [u8; 32] = Sha256::digest(&pending_raw).into();
                head.publish(
                    &self.user,
                    &self.device,
                    &install,
                    (approved.version(), approved.digest()),
                    &pending_raw,
                )
                .map_err(|e| e.message().to_string())?;
                let observed = ea::read_head(head, &self.user, &self.device, &install)?;
                if observed.version() != expected_version
                    || observed.digest() != expected_digest
                    || observed.raw() != pending_raw
                {
                    return Err("pending head mismatch".into());
                }
                let pending =
                    ea::verify_pending_precommit(&tx, ticket, app, request, &bytes, &v, t, head)?;
                let pending_digest = hash(pending.raw());
                let mut tr = trust(t)?;
                accept(
                    &mut tr,
                    &bytes,
                    "",
                    app,
                    &HostProfile::new(t.runtime),
                    t.approved,
                )?;
                after_accept();
                tx.execute_batch("CREATE TABLE IF NOT EXISTS experimental_activations (user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL, operation TEXT NOT NULL, pending_digest TEXT NOT NULL, package_digest TEXT NOT NULL, identity TEXT NOT NULL, build INTEGER NOT NULL, PRIMARY KEY(user,app,request), UNIQUE(user,app,operation))").map_err(|e| e.to_string())?;
                if tx
                    .execute(
                        "INSERT INTO activations VALUES (?1,?2,?3,?4,?5)",
                        params![self.user, app, request, id, build],
                    )
                    .map_err(|e| e.to_string())?
                    != 1
                {
                    return Err("activation already exists".into());
                }
                tx.execute(
                    "INSERT INTO current_versions VALUES (?1,?2,?3,?4,?5,?6) ON CONFLICT(user,app) DO UPDATE SET request=excluded.request,package=excluded.package,identity=excluded.identity,build=excluded.build",
                    params![self.user, app, request, bytes, id, build],
                )
                .map_err(|e| e.to_string())?;
                if tx
                    .execute(
                        "UPDATE requests SET status='enabled' WHERE user=?1 AND app=?2 AND request=?3 AND status='chat_claimed'",
                        params![self.user, app, request],
                    )
                    .map_err(|e| e.to_string())?
                    != 1
                {
                    return Err("version not eligible to activate".into());
                }
                if tx
                    .execute(
                        "DELETE FROM recovery_intents WHERE user=?1 AND app=?2",
                        params![self.user, app],
                    )
                    .map_err(|e| e.to_string())?
                    != 1
                {
                    return Err("intent mismatch".into());
                }
                tx.execute(
                    "INSERT INTO experimental_activations VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![
                        self.user,
                        app,
                        request,
                        approved.operation(),
                        pending_digest,
                        approved.package_digest(),
                        id,
                        build
                    ],
                )
                .map_err(|e| e.to_string())?;
                tx.commit().map_err(|e| e.to_string())?;
                after_commit();
                let snapshot =
                    self.db.unchecked_transaction().map_err(|e| e.to_string())?;
                check_authority(&snapshot, ticket)?;
                let pending = ea::verify_committed_pending(
                    &snapshot, ticket, app, request, &bytes, &v, t, head,
                )?;
                attempt_matches(
                    &snapshot,
                    &self.user,
                    app,
                    request,
                    pending.operation(),
                    true,
                    false,
                )?;
                snapshot.commit().map_err(|e| e.to_string())?;
                check_authority(&self.db, ticket)?;
                publish_confirmation(head, &self.user, &self.device, &install, &pending)?;
                let snapshot =
                    self.db.unchecked_transaction().map_err(|e| e.to_string())?;
                ea::verify_confirmed(
                    &snapshot, ticket, app, request, &bytes, &v, t, head,
                )?;
                snapshot.commit().map_err(|e| e.to_string())?;
                check_authority(&self.db, ticket)?;
                mark_attempt_confirmed(
                    &self.db,
                    &self.user,
                    app,
                    request,
                    pending.operation(),
                )?;
                Ok(true)
            }
            _ => Err("activation outcome unconfirmed".into()),
        }
    }

    /// Explicitly publish the confirmation record for a provably committed
    /// pending activation, or report an already confirmed one. This re-verifies
    /// the trust floor and authority but never writes the floor, SQLite rows,
    /// or signs anything.
    pub(crate) fn confirm_experimental(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHeadStore,
    ) -> Result<bool, String> {
        use crate::experimental_activation::{self as ea, PHASE_CONFIRMED, PHASE_PENDING};
        self.check(ticket, "version.enable", app)?;
        if ticket.scope.task != request || ticket.scope.resource != app {
            return Err("protected request scope mismatch".into());
        }
        let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        let (bytes, _id, _build, v) =
            verified_candidate(&tx, t, &self.user, app, request, attested_sha256)?;
        let install = ea::installation(&tx, t)?;
        let record = ea::read_head(head, &self.user, &self.device, &install)?;
        match record.phase() {
            PHASE_CONFIRMED => {
                let record =
                    ea::verify_confirmed(&tx, ticket, app, request, &bytes, &v, t, head)?;
                attempt_matches(
                    &tx,
                    &self.user,
                    app,
                    request,
                    record.operation(),
                    true,
                    true,
                )?;
                tx.commit().map_err(|e| e.to_string())?;
                check_authority(&self.db, ticket)?;
                mark_attempt_confirmed(
                    &self.db,
                    &self.user,
                    app,
                    request,
                    record.operation(),
                )?;
                Ok(false)
            }
            PHASE_PENDING => {
                let pending = ea::verify_committed_pending(
                    &tx, ticket, app, request, &bytes, &v, t, head,
                )?;
                attempt_matches(
                    &tx,
                    &self.user,
                    app,
                    request,
                    pending.operation(),
                    true,
                    false,
                )?;
                tx.commit().map_err(|e| e.to_string())?;
                check_authority(&self.db, ticket)?;
                publish_confirmation(head, &self.user, &self.device, &install, &pending)?;
                let snapshot =
                    self.db.unchecked_transaction().map_err(|e| e.to_string())?;
                ea::verify_confirmed(
                    &snapshot, ticket, app, request, &bytes, &v, t, head,
                )?;
                snapshot.commit().map_err(|e| e.to_string())?;
                check_authority(&self.db, ticket)?;
                mark_attempt_confirmed(
                    &self.db,
                    &self.user,
                    app,
                    request,
                    pending.operation(),
                )?;
                Ok(true)
            }
            _ => Err("activation outcome unconfirmed".into()),
        }
    }

    /// Controlled forward recovery from read-only trusted evidence. A verified
    /// confirmed Head only advances a matching started fence (no publication);
    /// a verified committed pending state goes through the existing explicit
    /// confirmation path; uncommitted or conflicting evidence returns an
    /// explicit error without accepting, signing, publishing pending or enabling.
    pub(crate) fn recover_experimental(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHeadStore,
    ) -> Result<crate::experimental_activation::RecoveryOutcome, String> {
        use crate::experimental_activation::{
            self as ea, PHASE_APPROVED, PHASE_CONFIRMED, PHASE_PENDING, RecoveryOutcome,
        };
        self.check(ticket, "version.enable", app)?;
        if ticket.scope.task != request || ticket.scope.resource != app {
            return Err("protected request scope mismatch".into());
        }
        enum Classification {
            Confirmed,
            Pending(ea::Record),
        }
        let classification = {
            let snapshot = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
            check_authority(&snapshot, ticket)?;
            let (bytes, _id, _build, v) = verified_candidate(
                &snapshot,
                t,
                &self.user,
                app,
                request,
                attested_sha256,
            )?;
            let install = ea::installation(&snapshot, t)?;
            let observed =
                ea::read_head(head, &self.user, &self.device, &install)?;
            let classification = match observed.phase() {
                PHASE_CONFIRMED => {
                    let bound = ea::verify_head_binding(
                        &snapshot,
                        ticket,
                        app,
                        request,
                        &bytes,
                        &v,
                        t,
                        head,
                        PHASE_CONFIRMED,
                    )?;
                    ea::check_attempt(
                        &snapshot,
                        &self.user,
                        app,
                        request,
                        bound.operation(),
                        true,
                        true,
                    )?;
                    match ea::verify_confirmed(
                        &snapshot, ticket, app, request, &bytes, &v, t, head,
                    ) {
                        Ok(_) => Classification::Confirmed,
                        Err(error) => {
                            return Err(format!("activation evidence conflict: {error}"))
                        }
                    }
                }
                PHASE_PENDING => {
                    let bound = ea::verify_head_binding(
                        &snapshot,
                        ticket,
                        app,
                        request,
                        &bytes,
                        &v,
                        t,
                        head,
                        PHASE_PENDING,
                    )?;
                    ea::check_attempt(
                        &snapshot,
                        &self.user,
                        app,
                        request,
                        bound.operation(),
                        true,
                        false,
                    )?;
                    match ea::verify_committed_pending(
                        &snapshot, ticket, app, request, &bytes, &v, t, head,
                    ) {
                        Ok(pending) => Classification::Pending(pending),
                        Err(_) => {
                            match ea::verify_uncommitted_pending(
                                &snapshot, ticket, app, request, &bytes, &v, t, head,
                            ) {
                                Ok(_) => {
                                    return Err(
                                        "activation uncommitted: pending head without committed activation"
                                            .into(),
                                    )
                                }
                                Err(error) => {
                                    return Err(format!(
                                        "activation evidence conflict: {error}"
                                    ))
                                }
                            }
                        }
                    }
                }
                PHASE_APPROVED => {
                    let approved = ea::verify_approved(
                        &snapshot, ticket, app, request, &bytes, &v, t, head,
                    )?;
                    let attempt = attempt_row(&snapshot, &self.user, app, request)?;
                    match attempt {
                        None => return Err("activation attempt missing".into()),
                        Some((operation, _)) if operation != approved.operation() => {
                            return Err("activation attempt mismatch".into())
                        }
                        Some((_, state)) if state != "started" => {
                            return Err("activation attempt mismatch".into())
                        }
                        Some(_) => {
                            return Err(
                                "activation uncommitted: approved head with started fence"
                                    .into(),
                            )
                        }
                    }
                }
                _ => return Err("activation outcome unconfirmed".into()),
            };
            snapshot.commit().map_err(|e| e.to_string())?;
            classification
        };
        match classification {
            Classification::Confirmed => {
                let tx = self
                    .db
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(|e| e.to_string())?;
                check_authority(&tx, ticket)?;
                let (bytes, _id, _build, v) = verified_candidate(
                    &tx,
                    t,
                    &self.user,
                    app,
                    request,
                    attested_sha256,
                )?;
                let confirmed = ea::verify_confirmed(
                    &tx, ticket, app, request, &bytes, &v, t, head,
                )?;
                let state = attempt_matches(
                    &tx,
                    &self.user,
                    app,
                    request,
                    confirmed.operation(),
                    true,
                    true,
                )?;
                let changed = if state == "started" {
                    let updated = tx
                        .execute(
                            "UPDATE experimental_attempts SET state='confirmed' WHERE user=?1 AND app=?2 AND request=?3 AND operation=?4 AND state='started'",
                            params![
                                self.user,
                                app,
                                request,
                                confirmed.operation()
                            ],
                        )
                        .map_err(|e| e.to_string())?;
                    if updated != 1 {
                        return Err("activation attempt update failed".into());
                    }
                    true
                } else {
                    false
                };
                check_authority(&tx, ticket)?;
                tx.commit().map_err(|e| e.to_string())?;
                Ok(RecoveryOutcome::Confirmed {
                    version: confirmed.version(),
                    digest: confirmed.digest_hex(),
                    build: confirmed.target_build(),
                    pending_digest: confirmed
                        .pending_digest()
                        .ok_or("protected record invalid")?
                        .to_owned(),
                    fence_changed: changed,
                })
            }
            Classification::Pending(pending) => {
                let pending_digest = ea::hash(pending.raw());
                let confirmed_raw = ea::confirmed_record(pending.raw())?;
                let digest = ea::hash(&confirmed_raw);
                let version = pending
                    .version()
                    .checked_add(1)
                    .ok_or("protected version overflow")?;
                let build = pending.target_build();
                let changed = self.confirm_experimental(
                    ticket,
                    app,
                    request,
                    attested_sha256,
                    t,
                    head,
                )?;
                Ok(RecoveryOutcome::PendingConfirmed {
                    version,
                    digest,
                    build,
                    pending_digest,
                    changed,
                })
            }
        }
    }

    /// Explicitly clear a started activation uncertainty fence. Requires a
    /// dedicated authorization action, a verified approved binding with the
    /// original base/intent, a matching started fence, and a trusted negative
    /// Head proof that no pending/confirmed publication was accepted or can
    /// still complete. The delete and append-only audit row commit atomically;
    /// trust floor, Head, packages and activation evidence are untouched.
    pub(crate) fn clear_experimental_fence(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<(), String> {
        self.clear_experimental_fence_inner(
            ticket,
            app,
            request,
            attested_sha256,
            t,
            head,
            || {},
        )
    }

    #[cfg(feature = "recovery-test-hooks")]
    pub(crate) fn clear_experimental_fence_hook(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
        before_commit: impl FnOnce(),
    ) -> Result<(), String> {
        self.clear_experimental_fence_inner(
            ticket,
            app,
            request,
            attested_sha256,
            t,
            head,
            before_commit,
        )
    }

    fn clear_experimental_fence_inner(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        t: &TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
        before_commit: impl FnOnce(),
    ) -> Result<(), String> {
        use crate::experimental_activation as ea;
        self.check(ticket, "version.clear_activation_fence", app)?;
        if ticket.scope.task != request || ticket.scope.resource != app {
            return Err("clear scope mismatch".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        schema(&tx)?;
        let (bytes, id, build, v) = verified_candidate(
            &tx,
            t,
            &self.user,
            app,
            request,
            attested_sha256,
        )?;
        let approved = ea::verify_approved(
            &tx, ticket, app, request, &bytes, &v, t, head,
        )?;
        if !intent_matches(
            &tx,
            &self.user,
            app,
            request,
            &id,
            build,
            attested_sha256,
        )? {
            return Err("intent mismatch".into());
        }
        let state = attempt_matches(
            &tx,
            &self.user,
            app,
            request,
            approved.operation(),
            true,
            false,
        )?;
        if state != "started" {
            return Err("activation attempt mismatch".into());
        }
        let install = ea::installation(&tx, t)?;
        let proof = head.prove_no_accepted_publication(
            &self.user,
            &self.device,
            &install,
            approved.version(),
            &approved.digest(),
            approved.operation(),
        )?;
        proof.check()?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS experimental_fence_audit (id INTEGER PRIMARY KEY AUTOINCREMENT,user TEXT NOT NULL,app TEXT NOT NULL,request TEXT NOT NULL,operation TEXT NOT NULL,previous_state TEXT NOT NULL,approved_version INTEGER NOT NULL,approved_digest TEXT NOT NULL,authorization_action TEXT NOT NULL,authorization_page TEXT NOT NULL,task TEXT NOT NULL,authority_generation INTEGER NOT NULL); CREATE TRIGGER IF NOT EXISTS experimental_fence_audit_no_update BEFORE UPDATE ON experimental_fence_audit BEGIN SELECT RAISE(ABORT,'audit immutable'); END; CREATE TRIGGER IF NOT EXISTS experimental_fence_audit_no_delete BEFORE DELETE ON experimental_fence_audit BEGIN SELECT RAISE(ABORT,'audit immutable'); END;").map_err(|e| format!("activation audit unavailable: {e}"))?;
        let deleted = tx
            .execute(
                "DELETE FROM experimental_attempts WHERE user=?1 AND app=?2 AND request=?3 AND operation=?4 AND state='started'",
                params![self.user, app, request, approved.operation()],
            )
            .map_err(|e| format!("activation fence clear failed: {e}"))?;
        if deleted != 1 {
            return Err("activation attempt changed".into());
        }
        let history_updated = tx
            .execute(
                "UPDATE experimental_fence_history SET state='cleared' WHERE user=?1 AND app=?2 AND request=?3 AND operation=?4 AND state='fenced'",
                params![self.user, app, request, approved.operation()],
            )
            .map_err(|_| "activation fence history missing".to_string())?;
        if history_updated != 1 {
            return Err("activation fence history missing".into());
        }
        let inserted = tx
            .execute(
                "INSERT INTO experimental_fence_audit (user,app,request,operation,previous_state,approved_version,approved_digest,authorization_action,authorization_page,task,authority_generation) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                params![
                    self.user,
                    app,
                    request,
                    approved.operation(),
                    state,
                    approved.version(),
                    approved.digest_hex(),
                    ticket.scope.action,
                    ticket.scope.page,
                    ticket.scope.task,
                    ticket.generation,
                ],
            )
            .map_err(|e| format!("activation audit failed: {e}"))?;
        if inserted != 1 {
            return Err("activation audit failed: no audit row inserted".into());
        }
        check_authority(&tx, ticket)?;
        before_commit();
        proof.check()?;
        check_authority(&tx, ticket)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Scope;
    use std::{
        env, fs,
        process::{Command, Stdio},
    };
    const APP: &str = "com.example.pawko.planexperiment";
    fn scope(action: &str) -> Scope {
        Scope {
            user: "alice".into(),
            device: "test-device".into(),
            page: "test-page".into(),
            action: action.into(),
            task: "test-task".into(),
            resource: APP.into(),
        }
    }
    fn grant(s: &mut Service, action: &str) -> Ticket {
        let p = scope(action);
        s.grant(p.clone()).unwrap();
        s.authorize(p).unwrap()
    }
    fn fixture() -> Option<(std::path::PathBuf, PublicKey, Option<Value>)> {
        let p = std::path::PathBuf::from(env::var("PAWKO_HOST_PLAN").ok()?);
        let root =
            PublicKey::from_base64(fs::read_to_string(p.join("root.pub")).ok()?.trim()).ok()?;
        let bytes = fs::read(p.join("plan-1.nshpkg")).ok()?;
        let size = u32::from_le_bytes(bytes[8..12].try_into().ok()?) as usize;
        let h: Value = serde_json::from_slice(&bytes[12..12 + size]).ok()?;
        Some((p, root, h.get("capabilities").cloned()))
    }
    #[test]
    #[ignore = "requires signed local PAWKO_HOST_PLAN fixture"]
    fn host_plan_restart_and_concurrent_recovery() {
        let Some((fixture, root, approved)) = fixture() else {
            panic!("PAWKO_HOST_PLAN fixture required")
        };
        let one = fs::read(fixture.join("plan-1.nshpkg")).unwrap();
        let two = fs::read(fixture.join("plan-2.nshpkg")).unwrap();
        assert_eq!(
            hash(&one),
            env::var("PAWKO_HOST_SHA1").unwrap_or_else(|_| {
                "09682edfa130b0b7926a046c7ce7c5a432d0741e18cffe02e724535bc80074d6".into()
            })
        );
        assert_eq!(
            hash(&two),
            env::var("PAWKO_HOST_SHA2").unwrap_or_else(|_| {
                "171eb9cafadee7bf1e3b221feaec685fcef8bf4b5d8c6a32ae2054f2669645fb".into()
            })
        );
        assert_eq!(
            hash(&fs::read(fixture.join("root.pub")).unwrap()),
            env::var("PAWKO_HOST_ROOT_SHA").unwrap_or_else(|_| {
                "f9cf947b0427603f4708b3830b743ca2d537343e87ecf63afbca1e4292e6bf85".into()
            })
        );
        if let Ok(d) = env::var("PAWKO_RECOVERY_CHILD") {
            let d = std::path::PathBuf::from(d);
            let mut s = Service::open(&d.join("db.sqlite"), "alice", "test-device").unwrap();
            if env::var("PAWKO_RECOVERY_FAIL_AUTH").is_ok() {
                s.db.execute_batch("CREATE TEMP TRIGGER fail_auth BEFORE UPDATE ON authority BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;").unwrap();
                assert!(s.revoke(&scope("version.enable")).is_err());
                assert!(s.authority_blocked().unwrap());
                std::process::exit(78);
            }
            let enable = grant(&mut s, "version.enable");
            let ti = TrustInput {
                directory: &d.join("trust"),
                root: &root,
                approved: &approved,
                runtime: "0.11.1",
            };
            let crash = env::var("PAWKO_RECOVERY_CRASH").is_ok();
            let result = s.resume_inner(&enable, APP, "upgrade", &hash(&two), &ti, || {
                if crash {
                    std::process::exit(72)
                }
            });
            if env::var("PAWKO_RECOVERY_EXPECT_DENIED").is_ok() {
                use std::io::{Read, Write};
                assert!(result.is_err());
                assert!(s.authorize(scope("version.enable")).is_err());
                let mut stream =
                    std::os::unix::net::UnixStream::connect(env::var("PAWKO_SYNC_SOCKET").unwrap())
                        .unwrap();
                stream.write_all(b"D").unwrap();
                let mut b = [0];
                stream.read_exact(&mut b).unwrap();
                assert!(
                    s.resume_recovery(&enable, APP, "upgrade", &hash(&two), &ti)
                        .is_err()
                );
                assert!(s.authorize(scope("version.enable")).is_ok());
            } else {
                assert!(result.is_ok(), "{result:?}");
            }
            return;
        }
        let d = env::temp_dir().join(format!("pawko-rust-recovery-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let path = d.join("db.sqlite");
        let tdir = d.join("trust");
        let mut tr = open_store(&tdir, StoreAccess::AuthorizedFirstInitialization).unwrap();
        tr.add_root(root.clone());
        let profile = HostProfile::new("0.11.1");
        let v1 = verify(&tr, &one, "", APP, &profile, &approved).unwrap();
        accept(&mut tr, &one, "", APP, &profile, &approved).unwrap();
        drop(tr);
        let ti = TrustInput {
            directory: &tdir,
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        let mut s = Service::initialize(&path, "alice", "test-device").unwrap();
        schema(&s.db).unwrap();
        s.db.execute(
            "INSERT INTO current_versions VALUES (?1,?2,?3,?4,?5,?6)",
            params!["alice", APP, "base", one, v1.sha256, 1],
        )
        .unwrap();
        let w = grant(&mut s, "draft.write");
        let q = grant(&mut s, "draft.enqueue");
        let p = grant(&mut s, "version.preview");
        let e = grant(&mut s, "version.enable");
        s.save_draft(
            &w,
            APP,
            "synthetic",
            "new model plan",
            r#"{"total":30001,"ids":["alice","bob","child"],"weights":[5,5,7]}"#,
        )
        .unwrap();
        s.enqueue(&q, APP, "upgrade").unwrap();
        s.preview_candidate(&p, APP, "upgrade", &two, &hash(&two), &ti)
            .unwrap();
        s.prepare_recovery(&e, APP, "upgrade", &hash(&two), &ti)
            .unwrap();
        use std::io::{Read, Write};
        for event in ["revoke", "switch", "failed"] {
            let switched = event == "switch";
            let socket = d.join(format!("recovery-sync-{event}.sock"));
            let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
            let mut child = Command::new(env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    "recovery::tests::host_plan_restart_and_concurrent_recovery",
                ])
                .env("PAWKO_RECOVERY_CHILD", &d)
                .env("PAWKO_HOST_PLAN", &fixture)
                .env("PAWKO_RECOVERY_EXPECT_DENIED", "1")
                .env("PAWKO_SYNC_ACTION", "version.enable")
                .env("PAWKO_SYNC_SOCKET", &socket)
                .env("PAWKO_SYNC_SWITCH", if switched { "yes" } else { "no" })
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            let (mut paused, _) = listener.accept().unwrap();
            let mut b = [0];
            paused.read_exact(&mut b).unwrap();
            assert_eq!(&b, b"R");
            if switched {
                s.switch_identity("bob", "test-device").unwrap();
            } else if event == "failed" {
                let status = Command::new(env::current_exe().unwrap())
                    .args([
                        "--ignored",
                        "--exact",
                        "recovery::tests::host_plan_restart_and_concurrent_recovery",
                    ])
                    .env("PAWKO_RECOVERY_CHILD", &d)
                    .env("PAWKO_HOST_PLAN", &fixture)
                    .env("PAWKO_RECOVERY_FAIL_AUTH", "1")
                    .stdout(Stdio::null())
                    .status()
                    .unwrap();
                assert_eq!(status.code(), Some(78));
                assert!(s.authority_blocked().unwrap());
                let reopened = Service::open(&path, "alice", "test-device").unwrap();
                assert!(reopened.authority_blocked().unwrap());
                drop(reopened);
            } else {
                s.revoke(&scope("version.enable")).unwrap();
            }
            paused.write_all(b"X").unwrap();
            let (mut denied, _) = listener.accept().unwrap();
            denied.read_exact(&mut b).unwrap();
            assert_eq!(&b, b"D");
            assert_eq!(
                s.db.query_row("SELECT count(*) FROM activations", [], |r| r
                    .get::<_, u32>(0))
                    .unwrap(),
                0
            );
            assert_eq!(current(&s.db, "alice", APP).unwrap().unwrap().1, 1);
            let preserved: String =
                s.db.query_row(
                    "SELECT inputs FROM drafts WHERE user=?1 AND app=?2",
                    params!["alice", APP],
                    |r| r.get(0),
                )
                .unwrap();
            assert!(preserved.contains("30001") && preserved.contains("5,5,7"));
            assert_eq!(trust(&ti).unwrap().accepted_build(APP), Some(1));
            if switched {
                s.switch_identity("alice", "test-device").unwrap();
            } else if event == "failed" {
                s.recover_authority().unwrap();
                assert!(!s.authority_blocked().unwrap());
            }
            grant(&mut s, "version.enable");
            denied.write_all(b"X").unwrap();
            assert!(child.wait().unwrap().success());
        }
        drop(s);
        let exe = env::current_exe().unwrap();
        let spawn = |crash: bool| {
            let mut c = Command::new(&exe);
            c.args([
                "--ignored",
                "--exact",
                "recovery::tests::host_plan_restart_and_concurrent_recovery",
                "--nocapture",
            ])
            .env("PAWKO_RECOVERY_CHILD", &d)
            .env("PAWKO_HOST_PLAN", &fixture)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
            if crash {
                c.env("PAWKO_RECOVERY_CRASH", "1");
            }
            c.spawn().unwrap()
        };
        assert_eq!(spawn(true).wait().unwrap().code(), Some(72));
        let tr = trust(&ti).unwrap();
        assert!(verify(&tr, &one, "", APP, &profile, &approved).is_err());
        assert!(verify(&tr, &two, "", APP, &profile, &approved).is_ok());
        drop(tr);
        let mut s = Service::open(&path, "alice", "test-device").unwrap();
        let read = grant(&mut s, "draft.read");
        let open = grant(&mut s, "version.open");
        assert!(s.reopen_version(&open, APP, &hash(&one), &ti).is_err());
        assert!(
            s.open_draft(&read, APP)
                .unwrap()
                .unwrap()
                .2
                .contains("30001")
        );
        assert_eq!(current(&s.db, "alice", APP).unwrap().unwrap().1, 1);
        let enable = grant(&mut s, "version.enable");
        let (saved, saved_id, saved_build):(Vec<u8>,String,i64)=s.db.query_row("SELECT package,identity,build FROM candidates WHERE user='alice' AND app=?1 AND request='upgrade'",[APP],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
        s.db.execute(
            "DELETE FROM candidates WHERE user='alice' AND app=?1 AND request='upgrade'",
            [APP],
        )
        .unwrap();
        assert!(
            s.resume_recovery(&enable, APP, "upgrade", &hash(&two), &ti)
                .is_err()
        );
        s.db.execute(
            "INSERT INTO candidates VALUES ('alice',?1,'upgrade',?2,?3,?4)",
            params![APP, saved, "wrong", saved_build],
        )
        .unwrap();
        assert!(
            s.resume_recovery(&enable, APP, "upgrade", &hash(&two), &ti)
                .is_err()
        );
        s.db.execute(
            "UPDATE candidates SET identity=?1 WHERE user='alice' AND app=?2 AND request='upgrade'",
            params![saved_id, APP],
        )
        .unwrap();
        let absent = TrustInput {
            directory: &d.join("missing"),
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        assert!(
            s.resume_recovery(&enable, APP, "upgrade", &hash(&two), &absent)
                .is_err()
        );
        s.revoke(&scope("version.enable")).unwrap();
        assert!(
            s.resume_recovery(&enable, APP, "upgrade", &hash(&two), &ti)
                .is_err()
        );
        s.switch_identity("bob", "test-device").unwrap();
        assert!(
            s.resume_recovery(&enable, APP, "upgrade", &hash(&two), &ti)
                .is_err()
        );
        s.switch_identity("alice", "test-device").unwrap();
        drop(s);
        let mut a = spawn(false);
        let mut b = spawn(false);
        assert!(a.wait().unwrap().success());
        assert!(b.wait().unwrap().success());
        let mut s = Service::open(&path, "alice", "test-device").unwrap();
        let e = grant(&mut s, "version.enable");
        let r = grant(&mut s, "draft.read");
        let o = grant(&mut s, "version.open");
        assert_eq!(
            s.reopen_version(&o, APP, &hash(&two), &ti).unwrap(),
            Some(two.clone())
        );
        s.prepare_recovery(&e, APP, "upgrade", &hash(&two), &ti)
            .unwrap();
        assert_eq!(
            s.db.query_row("SELECT count(*) FROM recovery_intents", [], |r| r
                .get::<_, u32>(0))
                .unwrap(),
            0
        );
        assert!(
            !s.resume_recovery(&e, APP, "upgrade", &hash(&two), &ti)
                .unwrap()
        );
        assert_eq!(current(&s.db, "alice", APP).unwrap().unwrap().1, 2);
        assert_eq!(
            s.db.query_row("SELECT count(*) FROM activations", [], |r| r
                .get::<_, u32>(0))
                .unwrap(),
            1
        );
        assert!(s.open_draft(&r, APP).unwrap().unwrap().2.contains("5,5,7"));
        assert!(
            s.resume_recovery(&e, APP, "missing", &hash(&two), &ti)
                .is_err()
        );
        assert!(s.resume_recovery(&e, APP, "upgrade", "wrong", &ti).is_err());
        let absent = TrustInput {
            directory: &d.join("missing"),
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        assert!(
            s.resume_recovery(&e, APP, "upgrade", &hash(&two), &absent)
                .is_err()
        );
        let lowerdir = d.join("independent-lower-floor");
        let mut lower = open_store(&lowerdir, StoreAccess::AuthorizedFirstInitialization).unwrap();
        lower.add_root(root.clone());
        accept(&mut lower, &one, "", APP, &profile, &approved).unwrap();
        drop(lower);
        let lower_t = TrustInput {
            directory: &lowerdir,
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        assert!(s.reopen_version(&o, APP, &hash(&two), &lower_t).is_err());
        assert!(
            s.resume_recovery(&e, APP, "upgrade", &hash(&two), &lower_t)
                .is_err()
        );
        drop(s);
        fs::remove_dir_all(d).unwrap();
    }
}
