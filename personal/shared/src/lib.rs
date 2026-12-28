//! Shared in-process primitive. Hosts authenticate identities and serialize this
//! service with revocation, session changes, and actual platform operations.
#[path = "../../policy.rs"]
pub mod policy;
pub mod page;
pub mod recovery;
#[path = "../../split.rs"]
mod split;
use policy::{Permit, Policy, Scope};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::atomic::{AtomicU64, Ordering}};
static NEXT_INSTANCE: AtomicU64 = AtomicU64::new(1);

pub struct Service { db: Connection, policy: Policy, user: String, device: String, session: u64, instance: u64 }
pub struct Ticket { scope: Scope, permit: Permit, session: u64, instance: u64 }
impl Service {
    pub fn open(path: &Path, user: &str, device: &str) -> Result<Self, String> {
        if user.is_empty() || device.is_empty() { return Err("identity required".into()); }
        let db = Connection::open(path).map_err(|e| e.to_string())?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS drafts (user TEXT NOT NULL, app TEXT NOT NULL, title TEXT NOT NULL, source TEXT NOT NULL, inputs TEXT NOT NULL, PRIMARY KEY(user,app)); CREATE TABLE IF NOT EXISTS requests (user TEXT NOT NULL, app TEXT NOT NULL, request TEXT NOT NULL, source TEXT NOT NULL, digest TEXT NOT NULL, status TEXT NOT NULL, PRIMARY KEY(user,app,request));").map_err(|e| e.to_string())?;
        let instance = NEXT_INSTANCE.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1)).map_err(|_| "instance exhausted")?;
        Ok(Self { db, policy: Policy::default(), user: user.into(), device: device.into(), session: 0, instance })
    }
    pub fn switch_identity(&mut self, user: &str, device: &str) -> Result<(), String> {
        if user.is_empty() || device.is_empty() { return Err("identity required".into()); }
        self.session = self.session.checked_add(1).ok_or("session exhausted")?;
        self.policy = Policy::default(); self.user = user.into(); self.device = device.into(); Ok(())
    }
    pub fn grant(&mut self, scope: Scope) -> bool { self.policy.grant(scope) }
    pub fn revoke(&mut self, scope: &Scope) { self.policy.revoke(scope); }
    pub fn authorize(&self, scope: Scope) -> Result<Ticket, String> {
        if scope.user != self.user || scope.device != self.device { return Err("identity mismatch".into()); }
        let permit = self.policy.authorize(&scope).ok_or("denied")?;
        Ok(Ticket { scope, permit, session: self.session, instance: self.instance })
    }
    fn check(&self, ticket: &Ticket, action: &str, app: &str) -> Result<(), String> {
        let s = &ticket.scope;
        if ticket.instance != self.instance || ticket.session != self.session || s.user != self.user || s.device != self.device || s.action != action || s.resource != app || !self.policy.current(&ticket.permit, s) { return Err("stale or denied".into()); }
        Ok(())
    }
    pub fn calculate(&self, ticket: &Ticket, app: &str, total: u64, fixed: u64, weights: &[u64]) -> Result<Vec<u64>, String> {
        self.check(ticket,"split.calculate",app)?;
        if weights.is_empty() || weights.len()>12 || weights.iter().any(|w| *w==0 || *w>10) || total>1_000_000 { return Err("invalid split".into()); }
        split::split(total,fixed,weights).ok_or_else(|| "invalid split".into())
    }
    pub fn save_draft(&mut self, ticket: &Ticket, app: &str, title: &str, source: &str, inputs: &str) -> Result<(), String> {
        self.check(ticket,"draft.write",app)?;
        let _: serde_json::Value = serde_json::from_str(inputs).map_err(|_| "invalid inputs")?;
        self.db.execute("INSERT INTO drafts VALUES (?1,?2,?3,?4,?5) ON CONFLICT(user,app) DO UPDATE SET title=excluded.title,source=excluded.source,inputs=excluded.inputs",params![self.user,app,title,source,inputs]).map_err(|e| e.to_string())?;
        Ok(())
    }
    pub fn open_draft(&self, ticket: &Ticket, app: &str) -> Result<Option<(String,String,String)>, String> {
        self.check(ticket,"draft.read",app)?;
        self.db.query_row("SELECT title,source,inputs FROM drafts WHERE user=?1 AND app=?2",params![self.user,app],|r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e| e.to_string())
    }
    pub fn enqueue(&mut self, ticket: &Ticket, app: &str, request: &str) -> Result<String, String> {
        self.check(ticket,"draft.enqueue",app)?;
        if request.is_empty() { return Err("request required".into()); }
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|e| e.to_string())?;
        let source: String = tx.query_row("SELECT source FROM drafts WHERE user=?1 AND app=?2",params![self.user,app],|r|r.get(0)).map_err(|e|e.to_string())?;
        let digest = format!("{:x}",Sha256::digest(source.as_bytes()));
        let old: Option<String> = tx.query_row("SELECT digest FROM requests WHERE user=?1 AND app=?2 AND request=?3",params![self.user,app,request],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
        if old.as_ref().is_some_and(|x| x != &digest) { return Err("request conflict".into()); }
        tx.execute("INSERT OR IGNORE INTO requests VALUES (?1,?2,?3,?4,?5,'pending')",params![self.user,app,request,source,digest]).map_err(|e|e.to_string())?;
        tx.commit().map_err(|e|e.to_string())?; Ok(digest)
    }
    pub fn pending(&self, ticket: &Ticket, app: &str) -> Result<Vec<(String,String,String)>, String> {
        self.check(ticket,"draft.read",app)?;
        let mut s=self.db.prepare("SELECT request,source,digest FROM requests WHERE user=?1 AND app=?2 AND status='pending' ORDER BY rowid").map_err(|e|e.to_string())?;
        let rows=s.query_map(params![self.user,app],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|e|e.to_string())?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope(user: &str, action: &str) -> Scope { Scope { user:user.into(),device:"test-device".into(),page:"test-page".into(),action:action.into(),task:"test-task".into(),resource:"test-app".into() } }
    fn ticket(s: &mut Service, user: &str, action: &str) -> Ticket { let p=scope(user,action); s.grant(p.clone()); s.authorize(p).unwrap() }
    #[test]
    fn guarded_split_draft_and_queue_survive_reopen() {
        let dir=std::env::temp_dir().join(format!("pawko-personal-shared-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap(); let path=dir.join("test.sqlite");
        let mut s=Service::open(&path,"alice","test-device").unwrap();
        let calc=ticket(&mut s,"alice","split.calculate");
        assert_eq!(s.calculate(&calc,"test-app",30000,0,&[2,2,1]).unwrap(),vec![12000,12000,6000]);
        for weights in [[3,2,1],[2,3,1],[2,2,3]] { assert_eq!(s.calculate(&calc,"test-app",30001,0,&weights).unwrap().iter().sum::<u64>(),30001); }
        assert_eq!(s.calculate(&calc,"test-app",100,0,&[1,1,1]).unwrap(),vec![34,33,33]);
        let write=ticket(&mut s,"alice","draft.write");let queue=ticket(&mut s,"alice","draft.enqueue");
        s.save_draft(&write,"test-app","draft","source one",r#"{"weights":[3,2,1]}"#).unwrap();
        let digest=s.enqueue(&queue,"test-app","r1").unwrap();assert_eq!(s.enqueue(&queue,"test-app","r1").unwrap(),digest);
        s.save_draft(&write,"test-app","draft","source two","{}").unwrap();assert!(s.enqueue(&queue,"test-app","r1").is_err());
        s.revoke(&scope("alice","draft.write"));assert!(s.save_draft(&write,"test-app","bad","bad","{}").is_err());
        s.switch_identity("bob","test-device").unwrap();assert!(s.save_draft(&write,"test-app","bad","bad","{}").is_err());
        let bread=ticket(&mut s,"bob","draft.read");assert!(s.open_draft(&bread,"test-app").unwrap().is_none());assert!(s.pending(&bread,"test-app").unwrap().is_empty());
        s.switch_identity("alice","test-device").unwrap(); assert!(s.authorize(scope("alice","draft.enqueue")).is_err());
        drop(s);
        let mut s=Service::open(&path,"alice","test-device").unwrap();let read=ticket(&mut s,"alice","draft.read");
        assert_eq!(s.open_draft(&read,"test-app").unwrap().unwrap().1,"source two");assert_eq!(s.pending(&read,"test-app").unwrap().len(),1);
        let result=std::process::Command::new("python3")
            .env("PYTHONDONTWRITEBYTECODE","1").env("PYTHONPATH",concat!(env!("CARGO_MANIFEST_DIR"),"/.."))
            .arg("-c").arg("import sys; from drafts import Drafts; d=Drafts(sys.argv[1], 'alice'); assert d.open('test-app')[1] == 'source two'; assert len(d.pending('test-app')) == 1; d.enqueue('test-app','r2'); d.close()")
            .arg(&path).status().unwrap();
        assert!(result.success()); assert_eq!(s.pending(&read,"test-app").unwrap().len(),2);
        assert!(s.open_draft(&bread,"test-app").is_err());
        drop(s);std::fs::remove_dir_all(dir).unwrap();
    }
}
