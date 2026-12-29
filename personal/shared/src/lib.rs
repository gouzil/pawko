//! Shared in-process primitive. Hosts authenticate identities and serialize this
//! service with revocation, session changes, and actual platform operations.
#[cfg(test)]
mod cross_process;
pub mod exclusive;
pub mod conversation;
pub mod delivery;
pub mod handoff;
pub mod page;
#[path = "../../policy.rs"]
pub mod policy;
pub mod recovery;
#[path = "../../split.rs"]
mod split;
use policy::{Permit, Policy, Scope};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT_INSTANCE: AtomicU64 = AtomicU64::new(1);

pub struct Service {
    db: Connection,
    policy: Policy,
    user: String,
    device: String,
    session: u64,
    instance: u64,
    blocked: bool,
    armed: bool,
}
pub struct Ticket {
    scope: Scope,
    permit: Permit,
    session: u64,
    instance: u64,
    generation: i64,
    version: Option<Option<(String, String, i64, Option<String>)>>,
}

type ViewVersion = Option<(String, String, i64, Option<String>)>;
fn table_exists(db: &Connection, name: &str) -> Result<bool, String> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}
fn current_version(db: &Connection, user: &str, app: &str) -> Result<ViewVersion, String> {
    if !table_exists(db, "current_versions")? {
        return Ok(None);
    }
    let row: Option<(String, String, i64)> = db
        .query_row(
            "SELECT request,identity,build FROM current_versions WHERE user=?1 AND app=?2",
            params![user, app],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some((request, identity, build)) = row else {
        return Ok(None);
    };
    let attempt = if table_exists(db, "startup_attempts")? {
        db.query_row("SELECT attempt FROM startup_attempts WHERE user=?1 AND app=?2 AND request=?3 ORDER BY rowid DESC LIMIT 1",params![user,app,request],|r|r.get(0)).optional().map_err(|e|e.to_string())?
    } else {
        None
    };
    Ok(Some((request, identity, build, attempt)))
}

// Must run while holding the same SQLite transaction as any protected write.
fn authority(db: &Connection, t: &Ticket, issuing: bool) -> Result<(), String> {
    let s = &t.scope;
    let allowed:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM authority a JOIN authority_grants g ON g.user=a.user AND g.device=a.device JOIN authority_gate gate ON gate.id=1 AND gate.blocked=0 WHERE a.id=1 AND a.user=?1 AND a.device=?2 AND a.generation=?3 AND g.page=?4 AND g.action=?5 AND g.task=?6 AND g.resource=?7)",params![s.user,s.device,t.generation,s.page,s.action,s.task,s.resource],|r|r.get(0)).map_err(|e|e.to_string())?;
    if !allowed {
        return Err("shared authority stale or denied".into());
    }
    if let Some(bound) = &t.version {
        let current = current_version(db, &s.user, &s.resource)?;
        if &current != bound {
            return Err("view version changed".into());
        }
        if let Some((request, _, _, attempt)) = current {
            let status: Option<String> = db
                .query_row(
                    "SELECT status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
                    params![s.user, s.resource, request],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            match status.as_deref() {
                Some("startup_failed") => return Err("view startup failed".into()),
                Some("startup_pending") => {
                    let attempt = attempt.ok_or("startup owner missing")?;
                    if !table_exists(db, "startup_owners")? {
                        return Err("startup owner missing".into());
                    }
                    let owner:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM startup_owners WHERE user=?1 AND app=?2 AND attempt=?3 AND instance=?4 AND session=?5 AND generation=?6 AND page=?7 AND task=?8)",params![s.user,s.resource,attempt,t.instance.to_string(),t.session.to_string(),t.generation,s.page,s.task],|r|r.get(0)).map_err(|e|e.to_string())?;
                    if !owner {
                        return Err("startup owner stale".into());
                    }
                    if !issuing && s.action == "draft.write" {
                        return Err("startup unconfirmed".into());
                    }
                }
                _ => {
                    if table_exists(db, "activations")? {
                        let tracked:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM activations WHERE user=?1 AND app=?2 AND request=?3)",params![s.user,s.resource,request],|r|r.get(0)).map_err(|e|e.to_string())?;
                        if tracked && status.as_deref() != Some("enabled") {
                            return Err("view state unavailable".into());
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
fn check_authority(db: &Connection, t: &Ticket) -> Result<(), String> {
    authority(db, t, false)
}
fn active(db: &Connection, user: &str, device: &str) -> Result<(), String> {
    let valid: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM authority WHERE id=1 AND user=?1 AND device=?2)",
            params![user, device],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !valid {
        return Err("shared identity changed".into());
    }
    Ok(())
}
#[cfg(test)]
fn test_pause(action: &str) {
    static PAUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if std::env::var("PAWKO_SYNC_ACTION").ok().as_deref() != Some(action)
        || PAUSED.swap(true, Ordering::SeqCst)
    {
        return;
    }
    use std::io::{Read, Write};
    let mut stream =
        std::os::unix::net::UnixStream::connect(std::env::var("PAWKO_SYNC_SOCKET").unwrap())
            .unwrap();
    stream.write_all(b"R").unwrap();
    let mut resume = [0];
    stream.read_exact(&mut resume).unwrap();
}
impl Service {
    /// Only call after a protected installation record authorizes first initialization.
    /// Existing or partially initialized paths are never replaced.
    pub fn initialize(path: &Path, user: &str, device: &str) -> Result<Self, String> {
        if user.is_empty() || device.is_empty() {
            return Err("identity required".into());
        }
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| e.to_string())?;
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|e| e.to_string())?;
        db.execute_batch("BEGIN IMMEDIATE; CREATE TABLE drafts (user TEXT NOT NULL, app TEXT NOT NULL, title TEXT NOT NULL, source TEXT NOT NULL, inputs TEXT NOT NULL, PRIMARY KEY(user,app)); CREATE TABLE requests (user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL, source TEXT NOT NULL, digest TEXT NOT NULL, status TEXT NOT NULL, PRIMARY KEY(user,app,request)); CREATE TABLE authority (id INTEGER PRIMARY KEY CHECK(id=1), user TEXT NOT NULL, device TEXT NOT NULL, generation INTEGER NOT NULL CHECK(generation>=0)); CREATE TABLE authority_grants (user TEXT NOT NULL,device TEXT NOT NULL,page TEXT NOT NULL,action TEXT NOT NULL,task TEXT NOT NULL,resource TEXT NOT NULL,PRIMARY KEY(user,device,page,action,task,resource)); CREATE TABLE authority_gate (id INTEGER PRIMARY KEY CHECK(id=1), blocked INTEGER NOT NULL CHECK(blocked IN (0,1))); INSERT INTO authority_gate VALUES (1,0);").map_err(|e|e.to_string())?;
        db.execute(
            "INSERT INTO authority VALUES (1,?1,?2,0)",
            params![user, device],
        )
        .map_err(|e| e.to_string())?;
        db.execute_batch("CREATE TABLE auth_requests (user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL, PRIMARY KEY(user,app,request)); COMMIT").map_err(|e| e.to_string())?;
        drop(db);
        Self::open(path, user, device)
    }
    /// The host must first stop all old processes and hold an exclusive protected
    /// installation gate. Migration preserves existing data and starts blocked.
    pub fn migrate_authority_gate(path: &Path, user: &str, device: &str) -> Result<(), String> {
        let mut db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|e| e.to_string())?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        active(&tx, user, device)?;
        tx.prepare("SELECT user,device,page,action,task,resource FROM authority_grants LIMIT 0")
            .map_err(|_| "shared grants missing")?;
        tx.prepare("SELECT user,app,title,source,inputs FROM drafts LIMIT 0")
            .map_err(|_| "drafts missing")?;
        tx.prepare("SELECT user,app,request,source,digest,status FROM requests LIMIT 0")
            .map_err(|_| "requests missing")?;
        tx.execute_batch("CREATE TABLE authority_gate (id INTEGER PRIMARY KEY CHECK(id=1), blocked INTEGER NOT NULL CHECK(blocked IN (0,1))); INSERT INTO authority_gate VALUES (1,1);").map_err(|e|e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }
    /// A successful return confirms a durable installation-wide stop marker.
    /// If it fails, the host must keep its external stop gate closed.
    pub fn arm_authority(&mut self) -> Result<(), String> {
        if self.blocked {
            return Err("authority recovery required".into());
        }
        if self.armed {
            return Err("authority change already armed".into());
        }
        let result = self.arm_authority_inner();
        if result.is_err() {
            self.blocked = true;
        } else {
            self.armed = true;
        }
        result
    }
    fn begin_change(&mut self) -> Result<(), String> {
        if self.armed {
            self.armed = false;
            Ok(())
        } else {
            self.arm_authority_inner()
        }
    }
    fn arm_authority_inner(&mut self) -> Result<(), String> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        active(&tx, &self.user, &self.device)?;
        if tx
            .execute(
                "UPDATE authority_gate SET blocked=1 WHERE id=1 AND blocked=0",
                [],
            )
            .map_err(|e| e.to_string())?
            != 1
        {
            return Err("authority already blocked or missing".into());
        }
        tx.commit().map_err(|e| e.to_string())
    }
    fn finish_change(&mut self, user: &str, device: &str) -> Result<(), String> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        active(&tx, user, device)?;
        if tx
            .execute(
                "UPDATE authority_gate SET blocked=0 WHERE id=1 AND blocked=1",
                [],
            )
            .map_err(|e| e.to_string())?
            != 1
        {
            return Err("authority gate missing".into());
        }
        tx.commit().map_err(|e| e.to_string())
    }
    pub fn authority_blocked(&self) -> Result<bool, String> {
        self.db
            .query_row("SELECT blocked FROM authority_gate WHERE id=1", [], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())
    }
    /// Open an existing protected installation; absence always fails closed.
    pub fn open(path: &Path, user: &str, device: &str) -> Result<Self, String> {
        if user.is_empty() || device.is_empty() {
            return Err("identity required".into());
        }
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|e| e.to_string())?;
        db.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| e.to_string())?;
        let count: i64 = db
            .query_row("SELECT count(*) FROM authority WHERE id=1", [], |r| {
                r.get(0)
            })
            .map_err(|_| "shared authority missing")?;
        if count != 1 {
            return Err("shared authority missing".into());
        }
        db.prepare("SELECT user,device,page,action,task,resource FROM authority_grants LIMIT 0")
            .map_err(|_| "shared grants missing")?;
        let gate: i64 = db
            .query_row("SELECT count(*) FROM authority_gate WHERE id=1", [], |r| {
                r.get(0)
            })
            .map_err(|_| "authority gate missing")?;
        if gate != 1 {
            return Err("authority gate missing".into());
        }
        let instance = NEXT_INSTANCE
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| "instance exhausted")?;
        Ok(Self {
            db,
            policy: Policy::default(),
            user: user.into(),
            device: device.into(),
            session: 0,
            instance,
            blocked: false,
            armed: false,
        })
    }
    pub fn switch_identity(&mut self, user: &str, device: &str) -> Result<(), String> {
        if self.blocked {
            return Err("authority recovery required".into());
        }
        let result = self
            .begin_change()
            .and_then(|_| self.switch_identity_inner(user, device));
        if result.is_err() {
            self.blocked = true;
        }
        result
    }
    fn switch_identity_inner(&mut self, user: &str, device: &str) -> Result<(), String> {
        if user.is_empty() || device.is_empty() {
            return Err("identity required".into());
        }
        let next = self.session.checked_add(1).ok_or("session exhausted")?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        active(&tx, &self.user, &self.device)?;
        if tx.execute("UPDATE authority SET user=?1,device=?2,generation=generation+1 WHERE id=1 AND generation<9223372036854775807",params![user,device]).map_err(|e|e.to_string())?!=1{return Err("generation exhausted".into());}
        tx.execute("DELETE FROM authority_grants", [])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        #[cfg(test)]
        test_pause("authority.after-mutation");
        self.finish_change(user, device)?;
        self.policy = Policy::default();
        self.user = user.into();
        self.device = device.into();
        self.session = next;
        Ok(())
    }
    /// Trusted host only; success means the grant was durably recorded.
    pub fn grant(&mut self, scope: Scope) -> Result<bool, String> {
        if self.blocked {
            return Err("authority recovery required".into());
        }
        if !self.armed && scope.user == self.user && scope.device == self.device {
            let exists=self.db.query_row("SELECT EXISTS(SELECT 1 FROM authority a JOIN authority_grants g ON g.user=a.user AND g.device=a.device JOIN authority_gate x ON x.id=1 AND x.blocked=0 WHERE a.id=1 AND a.user=?1 AND a.device=?2 AND g.page=?3 AND g.action=?4 AND g.task=?5 AND g.resource=?6)",params![scope.user,scope.device,scope.page,scope.action,scope.task,scope.resource],|r|r.get::<_,bool>(0));
            match exists {
                Ok(true) => {
                    self.policy.grant(scope);
                    return Ok(false);
                }
                Ok(false) => {}
                Err(e) => {
                    self.blocked = true;
                    return Err(e.to_string());
                }
            }
        }
        let result = self.begin_change().and_then(|_| self.grant_inner(scope));
        if result.is_err() {
            self.blocked = true;
        }
        result
    }
    fn grant_inner(&mut self, scope: Scope) -> Result<bool, String> {
        if [
            &scope.user,
            &scope.device,
            &scope.page,
            &scope.action,
            &scope.task,
            &scope.resource,
        ]
        .iter()
        .any(|x| x.is_empty())
            || scope.user != self.user
            || scope.device != self.device
        {
            return Err("invalid scope".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        active(&tx, &self.user, &self.device)?;
        let inserted = tx
            .execute(
                "INSERT OR IGNORE INTO authority_grants VALUES (?1,?2,?3,?4,?5,?6)",
                params![
                    scope.user,
                    scope.device,
                    scope.page,
                    scope.action,
                    scope.task,
                    scope.resource
                ],
            )
            .map_err(|e| e.to_string())?
            != 0;
        tx.commit().map_err(|e| e.to_string())?;
        #[cfg(test)]
        test_pause("authority.after-mutation");
        let user = self.user.clone();
        let device = self.device.clone();
        self.finish_change(&user, &device)?;
        self.policy.grant(scope);
        Ok(inserted)
    }
    /// A successful return means all older tickets were invalidated durably.
    pub fn revoke(&mut self, scope: &Scope) -> Result<(), String> {
        if self.blocked {
            return Err("authority recovery required".into());
        }
        let result = self.begin_change().and_then(|_| self.revoke_inner(scope));
        if result.is_err() {
            self.blocked = true;
        }
        result
    }
    fn revoke_inner(&mut self, scope: &Scope) -> Result<(), String> {
        if scope.user != self.user || scope.device != self.device {
            return Err("invalid scope".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        active(&tx, &self.user, &self.device)?;
        tx.execute("DELETE FROM authority_grants WHERE user=?1 AND device=?2 AND page=?3 AND action=?4 AND task=?5 AND resource=?6",params![scope.user,scope.device,scope.page,scope.action,scope.task,scope.resource]).map_err(|e|e.to_string())?;
        if tx.execute("UPDATE authority SET generation=generation+1 WHERE id=1 AND generation<9223372036854775807",[]).map_err(|e|e.to_string())?!=1{return Err("generation exhausted".into());}
        tx.commit().map_err(|e| e.to_string())?;
        #[cfg(test)]
        test_pause("authority.after-mutation");
        let user = self.user.clone();
        let device = self.device.clone();
        self.finish_change(&user, &device)?;
        self.policy.revoke(scope);
        Ok(())
    }
    /// After the host reauthenticates, invalidate all grants before resuming.
    pub fn recover_authority(&mut self) -> Result<(), String> {
        let result = self.recover_authority_inner();
        if result.is_err() {
            self.blocked = true;
        }
        result
    }
    fn recover_authority_inner(&mut self) -> Result<(), String> {
        if !self.authority_blocked()? {
            self.arm_authority_inner()?;
        }
        let next = self.session.checked_add(1).ok_or("session exhausted")?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        active(&tx, &self.user, &self.device)?;
        if tx.execute("UPDATE authority SET generation=generation+1 WHERE id=1 AND generation<9223372036854775807",[]).map_err(|e|e.to_string())? != 1 {return Err("generation exhausted".into());}
        tx.execute("DELETE FROM authority_grants", [])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        #[cfg(test)]
        test_pause("authority.after-mutation");
        let user = self.user.clone();
        let device = self.device.clone();
        self.finish_change(&user, &device)?;
        self.policy = Policy::default();
        self.session = next;
        self.blocked = false;
        self.armed = false;
        Ok(())
    }
    pub fn authorize(&self, scope: Scope) -> Result<Ticket, String> {
        if self.blocked {
            return Err("authority recovery required".into());
        }
        if scope.user != self.user || scope.device != self.device {
            return Err("identity mismatch".into());
        }
        let permit = self.policy.authorize(&scope).ok_or("denied")?;
        let generation: i64 = self
            .db
            .query_row(
                "SELECT generation FROM authority WHERE id=1 AND user=?1 AND device=?2",
                params![scope.user, scope.device],
                |r| r.get(0),
            )
            .map_err(|_| "shared identity changed")?;
        let version = if matches!(scope.action.as_str(), "draft.read" | "draft.write" | "split.calculate") {
            Some(current_version(&self.db, &scope.user, &scope.resource)?)
        } else { None };
        let t = Ticket {
            scope,
            permit,
            session: self.session,
            instance: self.instance,
            generation,
            version,
        };
        authority(&self.db, &t, true)?;
        Ok(t)
    }
    fn check(&self, ticket: &Ticket, action: &str, app: &str) -> Result<(), String> {
        self.check_with_pending(ticket, action, app, false)
    }
    fn check_with_pending(&self, ticket: &Ticket, action: &str, app: &str, issuing: bool) -> Result<(), String> {
        if self.blocked {
            return Err("authority recovery required".into());
        }
        let s = &ticket.scope;
        if ticket.instance != self.instance
            || ticket.session != self.session
            || s.user != self.user
            || s.device != self.device
            || s.action != action
            || s.resource != app
            || !self.policy.current(&ticket.permit, s)
        {
            return Err("stale or denied".into());
        }
        authority(&self.db, ticket, issuing)
    }
    pub fn calculate(
        &self,
        ticket: &Ticket,
        app: &str,
        total: u64,
        fixed: u64,
        weights: &[u64],
    ) -> Result<Vec<u64>, String> {
        self.check(ticket, "split.calculate", app)?;
        let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        if weights.is_empty()
            || weights.len() > 12
            || weights.iter().any(|w| *w == 0 || *w > 10)
            || total > 1_000_000
        {
            return Err("invalid split".into());
        }
        let result = split::split(total, fixed, weights).ok_or("invalid split")?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(result)
    }
    pub fn save_draft(
        &mut self,
        ticket: &Ticket,
        app: &str,
        title: &str,
        source: &str,
        inputs: &str,
    ) -> Result<(), String> {
        self.check(ticket, "draft.write", app)?;
        #[cfg(test)]
        test_pause("draft.write");
        let _: serde_json::Value = serde_json::from_str(inputs).map_err(|_| "invalid inputs")?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        tx.execute("INSERT INTO drafts VALUES (?1,?2,?3,?4,?5) ON CONFLICT(user,app) DO UPDATE SET title=excluded.title,source=excluded.source,inputs=excluded.inputs",params![self.user,app,title,source,inputs]).map_err(|e|e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }
    pub fn open_draft(
        &self,
        ticket: &Ticket,
        app: &str,
    ) -> Result<Option<(String, String, String)>, String> {
        self.check(ticket, "draft.read", app)?;
        let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        let row = tx
            .query_row(
                "SELECT title,source,inputs FROM drafts WHERE user=?1 AND app=?2",
                params![self.user, app],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(row)
    }
    /// Reserve an authentication request before challenge or side effects. A false
    /// result is a replay; uncertain outcomes must be reconciled, never retried.
    /// Existing installations require a separately protected migration; missing state fails closed.
    pub fn claim_auth_request(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
    ) -> Result<bool, String> {
        self.check(ticket, "auth.claim", app)?;
        if request.is_empty()
            || request.len() > 128
            || !request
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err("invalid auth request".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        let inserted = tx
            .execute(
                "INSERT INTO auth_requests (user,app,request) VALUES (?1,?2,?3) ON CONFLICT(user,app,request) DO NOTHING",
                params![self.user, app, request],
            )
            .map_err(|_| "auth replay state unavailable")?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(inserted == 1)
    }
    pub fn enqueue(&mut self, ticket: &Ticket, app: &str, request: &str) -> Result<String, String> {
        self.check(ticket, "draft.enqueue", app)?;
        #[cfg(test)]
        test_pause("draft.enqueue");
        if request.is_empty() {
            return Err("request required".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        let source: String = tx
            .query_row(
                "SELECT source FROM drafts WHERE user=?1 AND app=?2",
                params![self.user, app],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let digest = format!("{:x}", Sha256::digest(source.as_bytes()));
        let old: Option<String> = tx
            .query_row(
                "SELECT digest FROM requests WHERE user=?1 AND app=?2 AND request=?3",
                params![self.user, app, request],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if old.as_ref().is_some_and(|x| x != &digest) {
            return Err("request conflict".into());
        }
        tx.execute(
            "INSERT OR IGNORE INTO requests VALUES (?1,?2,?3,?4,?5,'pending')",
            params![self.user, app, request, source, digest],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(digest)
    }
    pub fn pending(
        &self,
        ticket: &Ticket,
        app: &str,
    ) -> Result<Vec<(String, String, String)>, String> {
        self.check(ticket, "draft.read", app)?;
        let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        let result = {
            let mut s=tx.prepare("SELECT request,source,digest FROM requests WHERE user=?1 AND app=?2 AND status='pending' ORDER BY rowid").map_err(|e|e.to_string())?;
            let rows = s
                .query_map(params![self.user, app], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };
        tx.commit().map_err(|e| e.to_string())?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope(user: &str, action: &str) -> Scope {
        Scope {
            user: user.into(),
            device: "test-device".into(),
            page: "test-page".into(),
            action: action.into(),
            task: "test-task".into(),
            resource: "test-app".into(),
        }
    }
    fn ticket(s: &mut Service, user: &str, action: &str) -> Ticket {
        let p = scope(user, action);
        s.grant(p.clone()).unwrap();
        s.authorize(p).unwrap()
    }
    #[test]
    fn guarded_split_draft_and_queue_survive_reopen() {
        let dir =
            std::env::temp_dir().join(format!("pawko-personal-shared-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("test.sqlite");
        let mut s = Service::initialize(&path, "alice", "test-device").unwrap();
        let calc = ticket(&mut s, "alice", "split.calculate");
        assert_eq!(
            s.calculate(&calc, "test-app", 30000, 0, &[2, 2, 1])
                .unwrap(),
            vec![12000, 12000, 6000]
        );
        for weights in [[3, 2, 1], [2, 3, 1], [2, 2, 3]] {
            assert_eq!(
                s.calculate(&calc, "test-app", 30001, 0, &weights)
                    .unwrap()
                    .iter()
                    .sum::<u64>(),
                30001
            );
        }
        assert_eq!(
            s.calculate(&calc, "test-app", 100, 0, &[1, 1, 1]).unwrap(),
            vec![34, 33, 33]
        );
        let write = ticket(&mut s, "alice", "draft.write");
        let queue = ticket(&mut s, "alice", "draft.enqueue");
        s.save_draft(
            &write,
            "test-app",
            "draft",
            "source one",
            r#"{"weights":[3,2,1]}"#,
        )
        .unwrap();
        let digest = s.enqueue(&queue, "test-app", "r1").unwrap();
        assert_eq!(s.enqueue(&queue, "test-app", "r1").unwrap(), digest);
        s.save_draft(&write, "test-app", "draft", "source two", "{}")
            .unwrap();
        assert!(s.enqueue(&queue, "test-app", "r1").is_err());
        s.revoke(&scope("alice", "draft.write")).unwrap();
        assert!(
            s.save_draft(&write, "test-app", "bad", "bad", "{}")
                .is_err()
        );
        s.switch_identity("bob", "test-device").unwrap();
        assert!(
            s.save_draft(&write, "test-app", "bad", "bad", "{}")
                .is_err()
        );
        let bread = ticket(&mut s, "bob", "draft.read");
        assert!(s.open_draft(&bread, "test-app").unwrap().is_none());
        assert!(s.pending(&bread, "test-app").unwrap().is_empty());
        s.switch_identity("alice", "test-device").unwrap();
        assert!(s.authorize(scope("alice", "draft.enqueue")).is_err());
        drop(s);
        let mut s = Service::open(&path, "alice", "test-device").unwrap();
        let read = ticket(&mut s, "alice", "draft.read");
        assert_eq!(
            s.open_draft(&read, "test-app").unwrap().unwrap().1,
            "source two"
        );
        assert_eq!(s.pending(&read, "test-app").unwrap().len(), 1);
        let result = std::process::Command::new("python3")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("PYTHONPATH", concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
            .arg("-c")
            .arg(
                "import sys; from drafts import Drafts;
try: Drafts(sys.argv[1], 'alice')
except PermissionError: pass
else: raise AssertionError('legacy writer bypassed authority')",
            )
            .arg(&path)
            .status()
            .unwrap();
        assert!(result.success());
        assert_eq!(s.pending(&read, "test-app").unwrap().len(), 1);
        assert!(s.open_draft(&bread, "test-app").is_err());
        drop(s);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
