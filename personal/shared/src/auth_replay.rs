//! Trusted-host replay checkpoint. The platform must protect the separate anchor.
use crate::{Service, Ticket, check_authority};
use rusqlite::{Connection, TransactionBehavior, params};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriorRequest {
    pub user: String,
    pub app: String,
    pub request: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnchorState {
    /// Independently authenticated, complete prior history for this installation.
    Legacy(Vec<PriorRequest>),
    Active(String),
}
/// A platform-protected, rollback-resistant record independent of SQLite.
/// `advance` must atomically compare, persist and never restore an older state.
/// An error is an unknown outcome, not proof that the record stayed unchanged.
pub trait ReplayAnchor {
    fn read(&mut self) -> Result<AnchorState, String>;
    fn advance(&mut self, expected: &AnchorState, next: &AnchorState) -> Result<(), String>;
}
fn valid(user: &str, app: &str, request: &str) -> bool {
    !user.is_empty()
        && user.len() <= 256
        && !app.is_empty()
        && app.len() <= 256
        && !request.is_empty()
        && request.len() <= 128
        && request
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
// shortcut: hashing the full ledger is linear, upgrade to authenticated indexing when volume demands it.
fn digest(db: &Connection) -> Result<String, String> {
    let mut query = db
        .prepare("SELECT user,app,request FROM auth_requests ORDER BY user,app,request")
        .map_err(|_| "auth replay state unavailable")?;
    let mut rows = query
        .query([])
        .map_err(|_| "auth replay state unavailable")?;
    let mut hash = Sha256::new();
    hash.update(b"pawko-auth-replay-v1\0");
    while let Some(row) = rows.next().map_err(|_| "auth replay state unavailable")? {
        let user: String = row.get(0).map_err(|_| "auth replay state unavailable")?;
        let app: String = row.get(1).map_err(|_| "auth replay state unavailable")?;
        let request: String = row.get(2).map_err(|_| "auth replay state unavailable")?;
        if !valid(&user, &app, &request) {
            return Err("invalid auth replay state".into());
        }
        for field in [&user, &app, &request] {
            hash.update((field.len() as u64).to_be_bytes());
            hash.update(field.as_bytes());
        }
    }
    Ok(format!("{:x}", hash.finalize()))
}
impl Service {
    /// Trusted host only: while holding its installation gate, migrate once from
    /// the anchor's authenticated complete history; never recreate an active ledger.
    pub fn migrate_auth_replay<A: ReplayAnchor>(
        &mut self,
        ticket: &Ticket,
        app: &str,
        anchor: &mut A,
    ) -> Result<(), String> {
        self.check(ticket, "auth.migrate", app)?;
        let expected = anchor.read()?;
        let AnchorState::Legacy(prior) = &expected else {
            return Err("auth migration not authorized".into());
        };
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS auth_requests (user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL, PRIMARY KEY(user,app,request))").map_err(|_| "auth replay state unavailable")?;
        for r in prior {
            if !valid(&r.user, &r.app, &r.request) {
                return Err("invalid protected auth history".into());
            }
            tx.execute("INSERT INTO auth_requests (user,app,request) VALUES (?1,?2,?3) ON CONFLICT(user,app,request) DO NOTHING", params![r.user,r.app,r.request]).map_err(|_| "auth replay state unavailable")?;
        }
        let next = AnchorState::Active(digest(&tx)?);
        anchor.advance(&expected, &next)?;
        tx.commit().map_err(|e| e.to_string())
    }
    /// Reserve before challenge or side effects; false is a replay. An anchor
    /// mismatch or any uncertain write blocks the operation and needs reconciliation.
    pub fn claim_auth_request<A: ReplayAnchor>(
        &mut self,
        ticket: &Ticket,
        app: &str,
        request: &str,
        anchor: &mut A,
    ) -> Result<bool, String> {
        self.check(ticket, "auth.claim", app)?;
        if !valid(&self.user, app, request) {
            return Err("invalid auth request".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, ticket)?;
        let expected = anchor.read()?;
        if expected != AnchorState::Active(digest(&tx)?) {
            return Err("auth replay anchor mismatch".into());
        }
        let inserted = tx.execute("INSERT INTO auth_requests (user,app,request) VALUES (?1,?2,?3) ON CONFLICT(user,app,request) DO NOTHING", params![self.user,app,request]).map_err(|_| "auth replay state unavailable")?;
        if inserted == 1 {
            anchor.advance(&expected, &AnchorState::Active(digest(&tx)?))?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(inserted == 1)
    }
}
