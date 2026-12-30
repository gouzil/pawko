//! Experimental host protocol. No production store or anti-rollback root is supplied.
use std::collections::BTreeSet;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use super::{Checkpoint,Commit,Memory,MemoryStatus,Outcome,Rows};
use crate::policy::{Permit,Policy,Scope};

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    owner:String,device:String,task:String,revision:u64,digest:String,
    deleted:BTreeSet<String>,revoked:BTreeSet<String>,operations:BTreeSet<String>,
}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Image {owner:String,device:String,task:String,package:String,revision:u64,rows:Rows}

/// Candidate objects are immutable, durable and addressed by their digest.
/// The trusted host must bound reads to 4 MiB before allocating.
pub trait Candidates {
    fn prepare(&mut self,digest:&str,bytes:&[u8])->Result<(),()>;
    fn read(&mut self,digest:&str)->Result<Vec<u8>,()>;
}
/// A trusted independent backend must authenticate, prevent rollback and atomically CAS.
/// It must enforce identity, revision and monotonic deleted/revoked/operation ledgers.
/// `None` is valid only for a host-verified first creation, never an unavailable anchor.
pub trait AnchorStore {
    fn load(&mut self)->Result<Option<Anchor>,()>;
    fn advance(&mut self,expected:Option<&Anchor>,next:&Anchor)->Commit;
}
#[derive(Debug,PartialEq,Eq)]
pub enum Error {Denied,Incompatible,Unavailable,Stale,Replay,Unknown}
pub enum Change<'a> {Put {id:&'a str,value:&'a str},Delete {id:&'a str},Revoke {id:&'a str},Switch {package:&'a str}}
pub struct DurableMemory {
    memory: Memory,
    anchor: Anchor,
    blocked: bool,
    // Re-granting migration requires an explicit reopen, even at the same revision.
    migration: (Scope, Permit),
}

/// One live authority per task. The host must serialize control changes with
/// the anchor CAS and result delivery. Slow preparation and readback run unlocked.
/// Use a shared mutex for concurrent controls. A plain Policy is synchronous only.
pub trait CommitPolicy {
    fn with_policy<T>(&self, check: impl FnOnce(&Policy) -> Result<T, Error>) -> Result<T, Error>;

    /// Concurrent hosts must check the original, host-issued request identity
    /// under the task lock, including after reopening with a fresh permit.
    /// Synchronous callers rely on their own dispatch fence.
    fn with_operation<T>(&self, _operation: &str, check: impl FnOnce(&Policy) -> Result<T, Error>) -> Result<T, Error> {
        self.with_policy(check)
    }
}

impl CommitPolicy for Policy {
    fn with_policy<T>(&self, check: impl FnOnce(&Policy) -> Result<T, Error>) -> Result<T, Error> {
        check(self)
    }
}

impl<T: CommitPolicy> CommitPolicy for std::sync::Arc<T> {
    fn with_policy<R>(&self, check: impl FnOnce(&Policy) -> Result<R, Error>) -> Result<R, Error> {
        self.as_ref().with_policy(check)
    }

    fn with_operation<R>(&self, operation: &str, check: impl FnOnce(&Policy) -> Result<R, Error>) -> Result<R, Error> {
        self.as_ref().with_operation(operation, check)
    }
}

impl CommitPolicy for std::sync::Mutex<Policy> {
    fn with_policy<T>(&self, check: impl FnOnce(&Policy) -> Result<T, Error>) -> Result<T, Error> {
        let policy = self.lock().map_err(|_| Error::Denied)?;
        check(&policy)
    }
}

fn digest(bytes:&[u8])->String {URL_SAFE_NO_PAD.encode(Sha256::digest(bytes))}
fn valid_id(id:&str)->bool {!id.is_empty() && id.len()<=256}
fn valid_anchor(a:&Anchor)->bool {
    valid_id(&a.owner) && valid_id(&a.device) && valid_id(&a.task) && a.revision>0 && a.digest.len()==43 &&
        a.digest.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'_' || c==b'-') &&
        a.deleted.len()<=4096 && a.revoked.len()<=4096 && a.operations.len()<=4096 &&
        a.deleted.iter().chain(&a.revoked).all(|s|valid_id(s)) && a.operations.iter().all(|s|!s.is_empty() && s.len()<=128)
}
fn image(memory:&Memory)->Result<Vec<u8>,Error> {
    let c=&memory.checkpoint;
    serde_json::to_vec(&Image{owner:c.owner.clone(),device:c.device.clone(),task:c.task.clone(),package:c.package.clone(),revision:c.revision,rows:c.rows.clone()}).map_err(|_|Error::Unavailable)
}
fn migration_permit(policy: &Policy, scope: &Scope, owner: &str, device: &str, task: &str) -> Result<Permit, Error> {
    if scope.user != owner || scope.device != device || scope.task != task || scope.page != "memory"
        || scope.action != "memory.migrate" || scope.resource != "preferences"
    {
        return Err(Error::Denied);
    }
    policy.authorize(scope).ok_or(Error::Denied)
}
impl DurableMemory {
    /// Creation requires a host that can distinguish first creation from loss or rollback.
    pub fn create(policy:&Policy,scope:&Scope,candidates:&mut impl Candidates,anchor_store:&mut impl AnchorStore)->Result<Self,Error> {
        if !valid_id(&scope.user) || !valid_id(&scope.device) || !valid_id(&scope.task) {return Err(Error::Denied);}
        let migration = migration_permit(policy, scope, &scope.user, &scope.device, &scope.task)?;
        if anchor_store.load().map_err(|_|Error::Unavailable)?.is_some() {return Err(Error::Denied);}
        let memory=Memory::new(scope.user.clone(),scope.device.clone(),scope.task.clone()).ok_or(Error::Denied)?;
        let bytes=image(&memory)?;let hash=digest(&bytes);candidates.prepare(&hash,&bytes).map_err(|_|Error::Unknown)?;
        let anchor=Anchor{owner:scope.user.clone(),device:scope.device.clone(),task:scope.task.clone(),revision:1,digest:hash,deleted:BTreeSet::new(),revoked:BTreeSet::new(),operations:BTreeSet::new()};
        match anchor_store.advance(None,&anchor) {
            Commit::Committed=>if anchor_store.load().ok().flatten().as_ref()==Some(&anchor) {Ok(Self{memory,anchor,blocked:false,migration:(scope.clone(),migration)})} else {Err(Error::Unknown)},
            Commit::NotCommitted=>Err(Error::Unavailable),Commit::Unknown=>Err(Error::Unknown)
        }
    }
    /// A missing, mismatched or rolled-back independent anchor is never treated as empty data.
    pub fn open(policy:&Policy,scope:&Scope,candidates:&mut impl Candidates,anchor_store:&mut impl AnchorStore)->Result<Self,Error> {
        let anchor=anchor_store.load().map_err(|_|Error::Unavailable)?.ok_or(Error::Unavailable)?;
        if !valid_anchor(&anchor) {return Err(Error::Stale);}
        let migration = migration_permit(policy, scope, &anchor.owner, &anchor.device, &anchor.task)?;
        let bytes=candidates.read(&anchor.digest).map_err(|_|Error::Unavailable)?;
        if bytes.len()>4*1024*1024 || digest(&bytes)!=anchor.digest {return Err(Error::Stale);}
        let image:Image=serde_json::from_slice(&bytes).map_err(|_|Error::Stale)?;
        if anchor_store.load().map_err(|_|Error::Unavailable)?.as_ref()!=Some(&anchor) {return Err(Error::Stale);}
        let rows=image.rows.map();let duplicate=matches!(&image.rows,Rows::Ordered(items) if items.len()!=rows.len());
        if image.owner!=anchor.owner || image.device!=anchor.device || image.task!=anchor.task || image.revision!=anchor.revision || duplicate ||
            !valid_id(&image.package) || rows.len()>4096 || rows.iter().any(|(id,value)|!valid_id(id) || value.len()>16384 || anchor.deleted.contains(id)) {return Err(Error::Stale);}
        if !Memory::resolved(&image.package) {return Err(Error::Incompatible);}
        let memory=Memory{checkpoint:Checkpoint{owner:image.owner,device:image.device,task:image.task,package:image.package,rows:image.rows,revision:image.revision},deleted:anchor.deleted.clone(),blocked:false};
        Ok(Self{memory,anchor,blocked:false,migration:(scope.clone(),migration)})
    }
    fn current(&mut self,anchor_store:&mut impl AnchorStore)->Result<(),Error> {
        if self.blocked {return Err(Error::Unknown);}
        if anchor_store.load().map_err(|_|{self.blocked=true;Error::Unavailable})?.as_ref()!=Some(&self.anchor) {self.blocked=true;return Err(Error::Stale);}
        Ok(())
    }
    fn session_current(&self, policy: &Policy) -> bool {
        let (scope, permit) = &self.migration;
        policy.current(permit, scope)
    }
    fn recheck(&self, policy: &Policy, permit: &Permit, scope: &Scope) -> Result<(), Error> {
        if self.session_current(policy) && policy.current(permit, scope) {
            Ok(())
        } else {
            Err(Error::Denied)
        }
    }
    pub fn provider(&self)->Option<&str> {(!self.blocked).then(||self.memory.provider()).flatten()}
    /// `selected` must come from trusted host configuration, not page input.
    pub fn status<'a>(&'a self,selected:&'a str)->MemoryStatus<'a> {
        MemoryStatus{selected,effective:self.provider(),blocked:self.blocked||self.memory.blocked}
    }
    pub fn revision(&self)->u64 {self.anchor.revision}
    /// The host must hold the same lock through anchor recheck and result delivery.
    pub fn read(&mut self,policy:&Policy,scope:&Scope,id:&str,anchor_store:&mut impl AnchorStore)->Result<Option<String>,Error> {
        self.current(anchor_store)?;
        if !self.session_current(policy) {return Err(Error::Denied);}
        if self.anchor.deleted.contains(id) || self.anchor.revoked.contains(id) {return Ok(None);}
        let value=self.memory.read(policy,scope,id);self.current(anchor_store)?;Ok(value)
    }
    /// Read only the original operation receipt after an authorized reopen.
    /// A missing entry never authorizes replay. Hold the task lock through delivery.
    pub fn published(&mut self, policy: &Policy, operation: &str, store: &mut impl AnchorStore) -> Result<bool, Error> {
        self.current(store)?;
        if !self.session_current(policy) || operation.is_empty() || operation.len() > 128 {
            return Err(Error::Denied);
        }
        Ok(self.anchor.operations.contains(operation))
    }

    /// A unique operation is recorded with the independent ledger; unknown never retries.
    pub fn commit(
        &mut self,
        authority: &impl CommitPolicy,
        scope: &Scope,
        operation: &str,
        change: Change<'_>,
        candidates: &mut impl Candidates,
        anchor_store: &mut impl AnchorStore,
    ) -> Result<(), Error> {
        self.current(anchor_store)?;
        let mut next = Memory {
            checkpoint: self.memory.checkpoint.clone(),
            deleted: self.memory.deleted.clone(),
            blocked: false,
        };
        let mut anchor = self.anchor.clone();
        let permit = authority.with_operation(operation, |policy| {
            if !self.session_current(policy) {
                return Err(Error::Denied);
            }
            let permit = policy.authorize(scope).ok_or(Error::Denied)?;
            if operation.is_empty() || operation.len() > 128 || self.anchor.operations.contains(operation) {
                return Err(Error::Replay);
            }
            if self.anchor.operations.len() >= 4096 {
                return Err(Error::Denied);
            }
            match change {
                Change::Put { id, value } => {
                    if !valid_id(id) || anchor.revoked.contains(id) || !next.put(policy, scope, id, value) {
                        return Err(Error::Denied);
                    }
                }
                Change::Delete { id } => {
                    if !valid_id(id) || !next.delete(policy, scope, id) {
                        return Err(Error::Denied);
                    }
                    anchor.deleted.insert(id.into());
                }
                Change::Revoke { id } => {
                    if !valid_id(id) || !next.allowed(policy, scope, "memory.revoke", id) {
                        return Err(Error::Denied);
                    }
                    anchor.revoked.insert(id.into());
                    next.checkpoint.revision =
                        next.checkpoint.revision.checked_add(1).ok_or(Error::Denied)?;
                }
                Change::Switch { package } => {
                    match next.switch(policy, scope, package, |_| Commit::Committed) {
                        Outcome::Applied => {}
                        Outcome::Denied => return Err(Error::Denied),
                        Outcome::Incompatible => return Err(Error::Incompatible),
                        Outcome::NotCommitted => return Err(Error::Unavailable),
                        Outcome::Unknown => return Err(Error::Unknown),
                    }
                }
            }
            Ok(permit)
        })?;
        anchor.revision = next.revision();
        anchor.operations.insert(operation.into());
        if !valid_anchor(&anchor) || next.checkpoint.rows.map().len() > 4096 {
            return Err(Error::Denied);
        }
        let bytes = image(&next)?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err(Error::Denied);
        }
        anchor.digest = digest(&bytes);
        if candidates.prepare(&anchor.digest, &bytes).is_err() {
            self.blocked = true;
            return Err(Error::Unknown);
        }
        let decision = authority
            .with_operation(operation, |policy| {
                self.recheck(policy, &permit, scope)?;
                Ok(anchor_store.advance(Some(&self.anchor), &anchor))
            })
            .inspect_err(|_| self.blocked = true)?;
        match decision {
            Commit::Committed => {
                // A late receipt cannot confirm a switch to an invalidated executor.
                self.blocked = true;
                if anchor_store.load().ok().flatten().as_ref() != Some(&anchor) {
                    return Err(Error::Unknown);
                }
                authority.with_operation(operation, |policy| {
                    self.recheck(policy, &permit, scope)?;
                    self.memory = next;
                    self.anchor = anchor;
                    self.blocked = false;
                    Ok(())
                }).map_err(|_| Error::Unknown)
            }
            Commit::NotCommitted => Err(Error::Unavailable),
            Commit::Unknown => {
                self.blocked = true;
                Err(Error::Unknown)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    mod control;
    use super::*;use std::{io::Write,path::{Path,PathBuf},sync::{Arc,Condvar,Mutex},time::{Duration,Instant}};
    fn scope(action:&str,resource:&str)->Scope {Scope{user:"user".into(),device:"device".into(),page:"memory".into(),action:action.into(),task:"task".into(),resource:resource.into()}}
    fn atomic(path:&Path,bytes:&[u8])->Result<(),()> {
        let parent=path.parent().ok_or(())?;let temp=parent.join("pending.tmp");
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|_|())?;
        file.write_all(bytes).map_err(|_|())?;file.sync_all().map_err(|_|())?;std::fs::rename(temp,path).map_err(|_|())?;
        std::fs::File::open(parent).and_then(|f|f.sync_all()).map_err(|_|())
    }
    struct Files(PathBuf);
    impl Candidates for Files {
        fn prepare(&mut self,hash:&str,bytes:&[u8])->Result<(),()> {
            if hash.len()!=43 || !hash.bytes().all(|b|b.is_ascii_alphanumeric() || b==b'_' || b==b'-') || digest(bytes)!=hash {return Err(());}
            let path=self.0.join(hash);
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file)=>{file.write_all(bytes).map_err(|_|())?;file.sync_all().map_err(|_|())?;std::fs::File::open(&self.0).and_then(|f|f.sync_all()).map_err(|_|())},
                Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists && std::fs::read(path).ok().as_deref()==Some(bytes)=>Ok(()),Err(_)=>Err(()),
            }
        }
        fn read(&mut self,hash:&str)->Result<Vec<u8>,()> {
            if hash.len()!=43 || !hash.bytes().all(|b|b.is_ascii_alphanumeric() || b==b'_' || b==b'-') {return Err(());}
            std::fs::read(self.0.join(hash)).map_err(|_|())
        }
    }
    #[derive(Clone,Copy)] enum Failure {None,Before,Between,After}
    struct SimAnchor {state:PathBuf,floor:PathBuf,failure:Failure}
    impl AnchorStore for SimAnchor {
        fn load(&mut self)->Result<Option<Anchor>,()> {
            let state=std::fs::read(&self.state);let floor=std::fs::read(&self.floor);
            match (state,floor) {
                (Err(a),Err(b)) if a.kind()==std::io::ErrorKind::NotFound && b.kind()==std::io::ErrorKind::NotFound=>Ok(None),
                (Ok(bytes),Ok(floor)) if digest(&bytes).as_bytes()==floor=>serde_json::from_slice(&bytes).map(Some).map_err(|_|()),
                _=>Err(()),
            }
        }
        fn advance(&mut self,expected:Option<&Anchor>,next:&Anchor)->Commit {
            let current=match self.load(){Ok(value)=>value,Err(_)=>return Commit::NotCommitted};
            if current.as_ref()!=expected {return Commit::NotCommitted;}
            if expected.is_some_and(|old|old.revision.checked_add(1)!=Some(next.revision)) || expected.is_none() && next.revision!=1 {return Commit::NotCommitted;}
            if expected.is_some_and(|old|old.owner!=next.owner || old.device!=next.device || old.task!=next.task || !old.deleted.is_subset(&next.deleted) || !old.revoked.is_subset(&next.revoked) || !old.operations.is_subset(&next.operations)) {return Commit::NotCommitted;}
            if matches!(self.failure,Failure::Before) {self.failure=Failure::None;return Commit::NotCommitted;}
            let bytes=serde_json::to_vec(next).unwrap();
            if atomic(&self.state,&bytes).is_err() {return Commit::Unknown;}
            if matches!(self.failure,Failure::Between) {self.failure=Failure::None;return Commit::Unknown;}
            if atomic(&self.floor,digest(&bytes).as_bytes()).is_err() {return Commit::Unknown;}
            if matches!(self.failure,Failure::After) {self.failure=Failure::None;Commit::Unknown} else {Commit::Committed}
        }
    }
    fn temp_dir(label:&str)->PathBuf {
        let dir=std::env::temp_dir().join(format!("pawko-memory-{label}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();for name in ["objects","anchor","independent"] {std::fs::create_dir(dir.join(name)).unwrap();}dir
    }
    fn snapshot_dir(path:&Path)->Vec<(String,Vec<u8>)> {
        let mut entries=std::fs::read_dir(path).unwrap().map(|entry|{let entry=entry.unwrap();(entry.file_name().to_string_lossy().into_owned(),std::fs::read(entry.path()).unwrap())}).collect::<Vec<_>>();
        entries.sort();entries
    }
    #[derive(Clone)]
    struct SharedAnchor(Arc<Mutex<SimAnchor>>);
    impl AnchorStore for SharedAnchor {
        fn load(&mut self)->Result<Option<Anchor>,()> {self.0.lock().unwrap().load()}
        fn advance(&mut self,expected:Option<&Anchor>,next:&Anchor)->Commit {self.0.lock().unwrap().advance(expected,next)}
    }
    #[derive(Clone)]
    struct Gate {state:Arc<(Mutex<(bool,bool,bool)>,Condvar)>}
    impl Gate {
        fn new()->Self {Self{state:Arc::new((Mutex::new((false,false,false)),Condvar::new()))}}
        fn pause_once(&self) {
            let (lock,cvar)=&*self.state;let mut state=lock.lock().unwrap();
            if state.2 {return;}state.2=true;state.0=true;cvar.notify_all();
            let deadline=Instant::now()+Duration::from_secs(30);
            while !state.1 {
                let timeout=deadline.saturating_duration_since(Instant::now());
                if timeout.is_zero() {panic!("candidate pause was not released");}
                let (next,result)=cvar.wait_timeout(state,timeout).unwrap();state=next;
                if result.timed_out() && !state.1 {panic!("candidate pause was not released");}
            }
        }
        fn wait_entered(&self) {
            let (lock,cvar)=&*self.state;let mut state=lock.lock().unwrap();
            let deadline=Instant::now()+Duration::from_secs(30);
            while !state.0 {
                let timeout=deadline.saturating_duration_since(Instant::now());
                if timeout.is_zero() {panic!("candidate pause was not reached");}
                let (next,result)=cvar.wait_timeout(state,timeout).unwrap();state=next;
                if result.timed_out() && !state.0 {panic!("candidate pause was not reached");}
            }
        }
        fn release(&self) {
            let (lock,cvar)=&*self.state;let mut state=lock.lock().unwrap();
            state.1=true;cvar.notify_all();
        }
    }
    struct ReleaseOnDrop(Gate);
    impl Drop for ReleaseOnDrop {fn drop(&mut self){self.0.release();}}
    struct PausedCandidates<C> {inner:C,gate:Gate,needle:&'static [u8]}
    impl<C: Candidates> Candidates for PausedCandidates<C> {
        fn prepare(&mut self,hash:&str,bytes:&[u8])->Result<(),()> {
            let result=self.inner.prepare(hash,bytes);
            if result.is_ok() && bytes.windows(self.needle.len()).any(|window|window==self.needle) {self.gate.pause_once();}
            result
        }
        fn read(&mut self,hash:&str)->Result<Vec<u8>,()> {self.inner.read(hash)}
    }
    #[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
    struct Counts {prepare:usize,advance:usize,read:usize,load:usize}
    struct CountingCandidates {inner:Files,counts:Arc<Mutex<Counts>>}
    impl Candidates for CountingCandidates {
        fn prepare(&mut self,hash:&str,bytes:&[u8])->Result<(),()> {self.counts.lock().unwrap().prepare+=1;self.inner.prepare(hash,bytes)}
        fn read(&mut self,hash:&str)->Result<Vec<u8>,()> {self.counts.lock().unwrap().read+=1;self.inner.read(hash)}
    }
    struct CountingAnchor {inner:SimAnchor,counts:Arc<Mutex<Counts>>}
    impl AnchorStore for CountingAnchor {
        fn load(&mut self)->Result<Option<Anchor>,()> {self.counts.lock().unwrap().load+=1;self.inner.load()}
        fn advance(&mut self,expected:Option<&Anchor>,next:&Anchor)->Commit {self.counts.lock().unwrap().advance+=1;self.inner.advance(expected,next)}
    }
    #[test]
    fn atomic_migration_reopens_unknown_and_rejects_rollback() {
        let dir=std::env::temp_dir().join(format!("pawko-memory-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();for name in ["objects","anchor","independent"] {std::fs::create_dir(dir.join(name)).unwrap();}
        let mut candidates=Files(dir.join("objects"));let mut anchors=SimAnchor{state:dir.join("anchor/current"),floor:dir.join("independent/floor"),failure:Failure::None};
        let mut policy=Policy::default();let migrate=scope("memory.migrate","preferences");let write=scope("memory.write","preference");let read=scope("memory.read","preference");
        let deleted_write=scope("memory.write","deleted");let deleted_read=scope("memory.read","deleted");let delete=scope("memory.delete","deleted");
        let hidden_write=scope("memory.write","hidden");let hidden_read=scope("memory.read","hidden");let revoke=scope("memory.revoke","hidden");
        let private_write=scope("memory.write","private");let private_read=scope("memory.read","private");
        for grant in [&migrate,&write,&read,&deleted_write,&deleted_read,&delete,&hidden_write,&hidden_read,&revoke,&private_write] {policy.grant(grant.clone());}
        let mut memory=DurableMemory::create(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
        let mut other=migrate.clone();other.user="other".into();policy.grant(other.clone());
        assert!(matches!(DurableMemory::open(&policy,&other,&mut candidates,&mut anchors),Err(Error::Denied)));
        memory.commit(&policy,&write,"put-pref",Change::Put{id:"preference",value:"confirmed"},&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&deleted_write,"put-deleted",Change::Put{id:"deleted",value:"old"},&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&hidden_write,"put-hidden",Change::Put{id:"hidden",value:"secret"},&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&private_write,"put-private",Change::Put{id:"private",value:"unapproved"},&mut candidates,&mut anchors).unwrap();
        let old_anchor=std::fs::read(&anchors.state).unwrap();let old_image=candidates.read(&memory.anchor.digest).unwrap();
        let mut stale=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&delete,"delete",Change::Delete{id:"deleted"},&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&revoke,"revoke",Change::Revoke{id:"hidden"},&mut candidates,&mut anchors).unwrap();
        assert_eq!(stale.read(&policy,&hidden_read,"hidden",&mut anchors),Err(Error::Stale));
        assert_eq!(memory.read(&policy,&hidden_read,"hidden",&mut anchors).unwrap(),None);assert_eq!(memory.read(&policy,&deleted_read,"deleted",&mut anchors).unwrap(),None);
        let anchor_before=std::fs::read(&anchors.state).unwrap();let objects_before=std::fs::read_dir(&candidates.0).unwrap().count();
        assert_eq!(memory.commit(&policy,&migrate,"incompatible",Change::Switch{package:"memory-future"},&mut candidates,&mut anchors),Err(Error::Incompatible));
        assert_eq!(memory.provider(),Some("memory-ordered"));
        assert_eq!(memory.status("memory-future"),MemoryStatus{selected:"memory-future",effective:Some("memory-ordered"),blocked:false});
        assert_eq!(memory.read(&policy,&read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
        assert_eq!(memory.read(&policy,&hidden_read,"hidden",&mut anchors).unwrap(),None);assert_eq!(memory.read(&policy,&deleted_read,"deleted",&mut anchors).unwrap(),None);
        assert_eq!(memory.read(&policy,&private_read,"private",&mut anchors).unwrap(),None);
        assert_eq!(std::fs::read(&anchors.state).unwrap(),anchor_before);assert_eq!(std::fs::read_dir(&candidates.0).unwrap().count(),objects_before);
        anchors.failure=Failure::Before;let before=memory.revision();
        assert_eq!(memory.commit(&policy,&migrate,"failed",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Unavailable));
        assert_eq!(memory.revision(),before);assert_eq!(memory.provider(),Some("memory-ordered"));
        assert_eq!(memory.status("memory-indexed"),MemoryStatus{selected:"memory-indexed",effective:Some("memory-ordered"),blocked:false});
        assert_eq!(memory.read(&policy,&read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
        anchors.failure=Failure::After;
        assert_eq!(memory.commit(&policy,&migrate,"switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Unknown));
        assert_eq!(memory.provider(),None);
        assert_eq!(memory.status("memory-indexed"),MemoryStatus{selected:"memory-indexed",effective:None,blocked:true});
        assert_eq!(memory.read(&policy,&read,"preference",&mut anchors),Err(Error::Unknown));drop(memory);
        let objects_before=std::fs::read_dir(&candidates.0).unwrap().count();
        for _ in 0..2 {
            let mut reopened=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();assert_eq!(reopened.provider(),Some("memory-indexed"));
            assert_eq!(reopened.status("memory-indexed"),MemoryStatus{selected:"memory-indexed",effective:Some("memory-indexed"),blocked:false});
            assert_eq!(reopened.read(&policy,&read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
            assert_eq!(reopened.read(&policy,&hidden_read,"hidden",&mut anchors).unwrap(),None);assert_eq!(reopened.read(&policy,&deleted_read,"deleted",&mut anchors).unwrap(),None);
            assert_eq!(reopened.read(&policy,&private_read,"private",&mut anchors).unwrap(),None);
            assert_eq!(reopened.commit(&policy,&migrate,"switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Replay));
        }
        assert_eq!(std::fs::read_dir(&candidates.0).unwrap().count(),objects_before);
        let latest_anchor=std::fs::read(&anchors.state).unwrap();let anchor=anchors.load().unwrap().unwrap();let path=candidates.0.join(&anchor.digest);let latest_image=std::fs::read(&path).unwrap();
        std::fs::write(&path,&old_image).unwrap();assert!(matches!(DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors),Err(Error::Stale)));std::fs::write(&path,latest_image).unwrap();
        std::fs::write(&anchors.state,&old_anchor).unwrap();assert!(matches!(DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors),Err(Error::Unavailable)));std::fs::write(&anchors.state,latest_anchor).unwrap();
        let mut reopened=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
        assert_eq!(reopened.commit(&policy,&deleted_write,"revive-deleted",Change::Put{id:"deleted",value:"revived"},&mut candidates,&mut anchors),Err(Error::Denied));
        assert_eq!(reopened.commit(&policy,&hidden_write,"revive-revoked",Change::Put{id:"hidden",value:"revived"},&mut candidates,&mut anchors),Err(Error::Denied));
        reopened.commit(&policy,&migrate,"rollback-provider",Change::Switch{package:"memory-ordered"},&mut candidates,&mut anchors).unwrap();
        assert_eq!(reopened.read(&policy,&deleted_read,"deleted",&mut anchors).unwrap(),None);assert_eq!(reopened.read(&policy,&hidden_read,"hidden",&mut anchors).unwrap(),None);
        anchors.failure=Failure::Between;
        assert_eq!(reopened.commit(&policy,&migrate,"ambiguous-anchor",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Unknown));
        assert!(matches!(DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors),Err(Error::Unavailable)));
        assert!(matches!(DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors),Err(Error::Unavailable)));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn process_exit_after_ambiguous_commit_recovers_without_resubmission() {
        const ROOT:&str="PAWKO_MEMORY_RECOVERY_ROOT";const PARENT:&str="PAWKO_MEMORY_RECOVERY_PARENT";
        if let Some(root)=std::env::var_os(ROOT) {
            let dir=PathBuf::from(root);let parent=std::env::var(PARENT).unwrap().parse::<u32>().unwrap();
            assert_eq!(parent,unsafe{libc::getppid()} as u32);assert_eq!(dir.parent(),Some(std::env::temp_dir().as_path()));
            assert!(dir.file_name().unwrap().to_string_lossy().starts_with(&format!("pawko-memory-process-{parent}-")));
            let mut candidates=Files(dir.join("objects"));let mut anchors=SimAnchor{state:dir.join("anchor/current"),floor:dir.join("independent/floor"),failure:Failure::None};
            assert!(std::fs::read_dir(&candidates.0).unwrap().next().is_none());assert!(anchors.load().unwrap().is_none());
            let migrate=scope("memory.migrate","preferences");let write=scope("memory.write","preference");let delete_write=scope("memory.write","deleted");
            let delete=scope("memory.delete","deleted");let hidden_write=scope("memory.write","hidden");let revoke=scope("memory.revoke","hidden");
            let mut policy=Policy::default();for grant in [&migrate,&write,&delete_write,&delete,&hidden_write,&revoke] {policy.grant(grant.clone());}
            let mut memory=DurableMemory::create(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
            memory.commit(&policy,&write,"put-pref",Change::Put{id:"preference",value:"confirmed"},&mut candidates,&mut anchors).unwrap();
            memory.commit(&policy,&delete_write,"put-deleted",Change::Put{id:"deleted",value:"old"},&mut candidates,&mut anchors).unwrap();
            memory.commit(&policy,&hidden_write,"put-hidden",Change::Put{id:"hidden",value:"secret"},&mut candidates,&mut anchors).unwrap();
            memory.commit(&policy,&delete,"delete",Change::Delete{id:"deleted"},&mut candidates,&mut anchors).unwrap();
            memory.commit(&policy,&revoke,"revoke",Change::Revoke{id:"hidden"},&mut candidates,&mut anchors).unwrap();
            anchors.failure=Failure::After;
            assert_eq!(memory.commit(&policy,&migrate,"switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Unknown));
            std::process::exit(0);
        }
        let dir=std::env::temp_dir().join(format!("pawko-memory-process-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();for name in ["objects","anchor","independent"] {std::fs::create_dir(dir.join(name)).unwrap();}
        let status=std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","memory::durable::tests::process_exit_after_ambiguous_commit_recovers_without_resubmission"])
            .env(ROOT,&dir).env(PARENT,std::process::id().to_string()).status().unwrap();assert!(status.success());
        let mut candidates=Files(dir.join("objects"));let mut anchors=SimAnchor{state:dir.join("anchor/current"),floor:dir.join("independent/floor"),failure:Failure::None};
        let migrate=scope("memory.migrate","preferences");let read=scope("memory.read","preference");let deleted=scope("memory.read","deleted");let hidden=scope("memory.read","hidden");
        let mut policy=Policy::default();for grant in [&migrate,&read,&deleted,&hidden] {policy.grant(grant.clone());}
        let count=std::fs::read_dir(&candidates.0).unwrap().count();
        for _ in 0..2 {
            let mut memory=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();assert_eq!(memory.provider(),Some("memory-indexed"));
            assert_eq!(memory.read(&policy,&read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
            assert_eq!(memory.read(&policy,&deleted,"deleted",&mut anchors).unwrap(),None);assert_eq!(memory.read(&policy,&hidden,"hidden",&mut anchors).unwrap(),None);
            assert_eq!(memory.commit(&policy,&migrate,"switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Replay));
        }
        assert_eq!(std::fs::read_dir(&candidates.0).unwrap().count(),count);std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn incompatible_reopen_reports_reason_without_mutating_anchor_or_candidates() {
        let dir=temp_dir("incompatible-open");let objects=dir.join("objects");
        let mut candidates=Files(objects.clone());
        let mut anchors=SimAnchor{state:dir.join("anchor/current"),floor:dir.join("independent/floor"),failure:Failure::None};
        let migrate=scope("memory.migrate","preferences");let write=scope("memory.write","preference");
        let mut policy=Policy::default();for grant in [&migrate,&write] {policy.grant(grant.clone());}
        let mut memory=DurableMemory::create(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&write,"put-pref",Change::Put{id:"preference",value:"confirmed"},&mut candidates,&mut anchors).unwrap();
        let bytes=candidates.read(&memory.anchor.digest).unwrap();let mut image:Image=serde_json::from_slice(&bytes).unwrap();
        let mut anchor=memory.anchor.clone();anchor.revision+=1;anchor.operations.insert("new-format".into());image.revision=anchor.revision;image.package="memory-future".into();
        let bytes=serde_json::to_vec(&image).unwrap();anchor.digest=digest(&bytes);candidates.prepare(&anchor.digest,&bytes).unwrap();
        assert!(matches!(anchors.advance(Some(&memory.anchor),&anchor),Commit::Committed));
        let anchor_bytes=std::fs::read(&anchors.state).unwrap();let floor_bytes=std::fs::read(&anchors.floor).unwrap();let objects_before=snapshot_dir(&objects);
        assert!(matches!(DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors),Err(Error::Incompatible)));
        assert_eq!(std::fs::read(&anchors.state).unwrap(),anchor_bytes);assert_eq!(std::fs::read(&anchors.floor).unwrap(),floor_bytes);
        assert_eq!(snapshot_dir(&objects),objects_before);
        println!("MEMORY_SWITCH incompatible_reopen=reason_only selected=memory-future effective=unknown mutations=0");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn idle_switch_fences_old_executor_and_reopens_new_provider() {
        let dir=temp_dir("idle-switch");let objects=dir.join("objects");
        let mut candidates=Files(objects.clone());
        let mut anchors=SimAnchor{state:dir.join("anchor/current"),floor:dir.join("independent/floor"),failure:Failure::None};
        let migrate=scope("memory.migrate","preferences");let write=scope("memory.write","preference");let read=scope("memory.read","preference");
        let mut policy=Policy::default();for grant in [&migrate,&write,&read] {policy.grant(grant.clone());}
        let mut memory=DurableMemory::create(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&write,"put-pref",Change::Put{id:"preference",value:"confirmed"},&mut candidates,&mut anchors).unwrap();
        let mut stale=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
        let before=memory.revision();
        memory.commit(&policy,&migrate,"idle-switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors).unwrap();
        assert_eq!(memory.provider(),Some("memory-indexed"));assert_eq!(memory.revision(),before+1);
        assert_eq!(memory.read(&policy,&read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
        assert_eq!(stale.commit(&policy,&write,"stale-write",Change::Put{id:"preference",value:"stale"},&mut candidates,&mut anchors),Err(Error::Stale));
        assert_eq!(stale.read(&policy,&read,"preference",&mut anchors),Err(Error::Unknown));
        let objects_before=std::fs::read_dir(&objects).unwrap().count();
        for _ in 0..2 {
            let mut reopened=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
            assert_eq!(reopened.provider(),Some("memory-indexed"));
            assert_eq!(reopened.read(&policy,&read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
            assert_eq!(reopened.commit(&policy,&migrate,"idle-switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Replay));
        }
        assert_eq!(std::fs::read_dir(&objects).unwrap().count(),objects_before);
        println!("MEMORY_SWITCH idle=applied provider=memory-indexed old_executor=stale replay=rejected objects={objects_before}");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn pending_write_switch_and_reopen_fence_old_executor() {
        let dir=temp_dir("pending-write");let objects=dir.join("objects");
        let anchors=SharedAnchor(Arc::new(Mutex::new(SimAnchor{state:dir.join("anchor/current"),floor:dir.join("independent/floor"),failure:Failure::None})));
        let migrate=scope("memory.migrate","preferences");let write=scope("memory.write","preference");let read=scope("memory.read","preference");
        let mut policy=Policy::default();for grant in [&migrate,&write,&read] {policy.grant(grant.clone());}
        let policy=Arc::new(policy);
        let mut candidates=Files(objects.clone());let mut anchors_main=anchors.clone();
        let mut initial=DurableMemory::create(&policy,&migrate,&mut candidates,&mut anchors_main).unwrap();
        initial.commit(&policy,&write,"put-pref",Change::Put{id:"preference",value:"confirmed"},&mut candidates,&mut anchors_main).unwrap();
        let mut old=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors_main).unwrap();
        let mut switcher=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors_main).unwrap();
        let gate=Gate::new();
        let paused=PausedCandidates{inner:Files(objects.clone()),gate:gate.clone(),needle:b"stale-write"};
        let policy_old=policy.clone();let write_old=write.clone();let read_old=read.clone();let mut anchors_old=anchors.clone();
        let handle=std::thread::spawn(move|| {
            let mut candidates=paused;
            let result=old.commit(&policy_old,&write_old,"stale-write-op",Change::Put{id:"preference",value:"stale-write"},&mut candidates,&mut anchors_old);
            let next=old.commit(&policy_old,&write_old,"stale-write-op-2",Change::Put{id:"preference",value:"stale-2"},&mut candidates,&mut anchors_old);
            let read_after=old.read(&policy_old,&read_old,"preference",&mut anchors_old);
            (result,next,read_after)
        });
        gate.wait_entered();
        let guard=ReleaseOnDrop(gate.clone());
        let mut anchors_switch=anchors.clone();
        switcher.commit(&policy,&migrate,"pending-write-switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors_switch).unwrap();
        let mut anchors_reopen=anchors.clone();
        let mut reopened=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors_reopen).unwrap();
        assert_eq!(reopened.provider(),Some("memory-indexed"));
        assert_eq!(reopened.read(&policy,&read,"preference",&mut anchors_reopen).unwrap().as_deref(),Some("confirmed"));
        drop(guard);
        let (old_result,old_next,old_read)=handle.join().unwrap();
        assert_eq!(old_result,Err(Error::Unavailable));
        assert_eq!(old_next,Err(Error::Stale));
        assert_eq!(old_read,Err(Error::Unknown));
        let objects_before=std::fs::read_dir(&objects).unwrap().count();
        let mut anchors_check=anchors.clone();let anchor=anchors_check.load().unwrap().unwrap();
        assert!(!anchor.operations.contains("stale-write-op"));assert!(anchor.operations.contains("pending-write-switch"));
        for _ in 0..2 {
            let mut anchors_reopen=anchors.clone();
            let mut reopened=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors_reopen).unwrap();
            assert_eq!(reopened.provider(),Some("memory-indexed"));
            assert_eq!(reopened.read(&policy,&read,"preference",&mut anchors_reopen).unwrap().as_deref(),Some("confirmed"));
            assert_eq!(reopened.commit(&policy,&migrate,"pending-write-switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors_reopen),Err(Error::Replay));
        }
        assert_eq!(std::fs::read_dir(&objects).unwrap().count(),objects_before);
        println!("MEMORY_SWITCH pending_write=blocked_by_switch old_cas=unavailable old_executor=stale provider=memory-indexed preference=confirmed orphan_not_published=1");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn pending_migration_switch_and_reopen_keep_original_provider_and_new_write() {
        let dir=temp_dir("pending-migration");let objects=dir.join("objects");
        let anchors=SharedAnchor(Arc::new(Mutex::new(SimAnchor{state:dir.join("anchor/current"),floor:dir.join("independent/floor"),failure:Failure::None})));
        let migrate=scope("memory.migrate","preferences");let write=scope("memory.write","preference");let read=scope("memory.read","preference");
        let mut policy=Policy::default();for grant in [&migrate,&write,&read] {policy.grant(grant.clone());}
        let policy=Arc::new(policy);
        let mut candidates=Files(objects.clone());let mut anchors_main=anchors.clone();
        let mut initial=DurableMemory::create(&policy,&migrate,&mut candidates,&mut anchors_main).unwrap();
        initial.commit(&policy,&write,"put-pref",Change::Put{id:"preference",value:"confirmed"},&mut candidates,&mut anchors_main).unwrap();
        let mut old=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors_main).unwrap();
        let mut writer=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors_main).unwrap();
        let gate=Gate::new();
        let paused=PausedCandidates{inner:Files(objects.clone()),gate:gate.clone(),needle:b"memory-indexed"};
        let policy_old=policy.clone();let migrate_old=migrate.clone();let read_old=read.clone();let mut anchors_old=anchors.clone();
        let handle=std::thread::spawn(move|| {
            let mut candidates=paused;
            let result=old.commit(&policy_old,&migrate_old,"pending-migration-op",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors_old);
            let read_after=old.read(&policy_old,&read_old,"preference",&mut anchors_old);
            (result,read_after)
        });
        gate.wait_entered();
        let guard=ReleaseOnDrop(gate.clone());
        let mut anchors_writer=anchors.clone();
        writer.commit(&policy,&write,"write-during-migration",Change::Put{id:"preference",value:"updated"},&mut candidates,&mut anchors_writer).unwrap();
        let mut anchors_reopen=anchors.clone();
        let mut reopened=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors_reopen).unwrap();
        assert_eq!(reopened.provider(),Some("memory-ordered"));
        assert_eq!(reopened.read(&policy,&read,"preference",&mut anchors_reopen).unwrap().as_deref(),Some("updated"));
        drop(guard);
        let (old_result,old_read)=handle.join().unwrap();
        assert_eq!(old_result,Err(Error::Unavailable));
        assert_eq!(old_read,Err(Error::Stale));
        let mut anchors_check=anchors.clone();let anchor=anchors_check.load().unwrap().unwrap();
        assert!(!anchor.operations.contains("pending-migration-op"));assert!(anchor.operations.contains("write-during-migration"));
        let mut anchors_reopen2=anchors.clone();
        let mut reopened2=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors_reopen2).unwrap();
        assert_eq!(reopened2.provider(),Some("memory-ordered"));
        assert_eq!(reopened2.read(&policy,&read,"preference",&mut anchors_reopen2).unwrap().as_deref(),Some("updated"));
        reopened2.commit(&policy,&migrate,"migration-retry",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors_reopen2).unwrap();
        assert_eq!(reopened2.provider(),Some("memory-indexed"));
        assert_eq!(reopened2.read(&policy,&read,"preference",&mut anchors_reopen2).unwrap().as_deref(),Some("updated"));
        let mut anchors_reopen3=anchors.clone();
        let mut reopened3=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors_reopen3).unwrap();
        assert_eq!(reopened3.provider(),Some("memory-indexed"));
        assert_eq!(reopened3.read(&policy,&read,"preference",&mut anchors_reopen3).unwrap().as_deref(),Some("updated"));
        println!("MEMORY_SWITCH pending_migration=unavailable provider_kept=memory-ordered newer_write=updated reopen=consistent retry=applied");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn unknown_switch_blocks_then_read_only_reopen_never_prepares_or_advances() {
        let dir=temp_dir("unknown-readonly");let objects=dir.join("objects");
        let counts=Arc::new(Mutex::new(Counts::default()));
        let mut candidates=CountingCandidates{inner:Files(objects.clone()),counts:counts.clone()};
        let mut anchors=CountingAnchor{inner:SimAnchor{state:dir.join("anchor/current"),floor:dir.join("independent/floor"),failure:Failure::None},counts:counts.clone()};
        let migrate=scope("memory.migrate","preferences");let write=scope("memory.write","preference");let read=scope("memory.read","preference");
        let mut policy=Policy::default();for grant in [&migrate,&write,&read] {policy.grant(grant.clone());}
        let mut memory=DurableMemory::create(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&write,"put-pref",Change::Put{id:"preference",value:"confirmed"},&mut candidates,&mut anchors).unwrap();
        let before=*counts.lock().unwrap();
        anchors.inner.failure=Failure::After;
        assert_eq!(memory.commit(&policy,&migrate,"unknown-switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Unknown));
        let after_unknown=*counts.lock().unwrap();
        assert_eq!((after_unknown.prepare,after_unknown.advance),(before.prepare+1,before.advance+1));
        let anchor_bytes=std::fs::read(&anchors.inner.state).unwrap();let floor_bytes=std::fs::read(&anchors.inner.floor).unwrap();
        let object_snapshot=snapshot_dir(&objects);
        assert_eq!(memory.read(&policy,&read,"preference",&mut anchors),Err(Error::Unknown));
        assert_eq!(memory.commit(&policy,&write,"blocked-write",Change::Put{id:"preference",value:"blocked"},&mut candidates,&mut anchors),Err(Error::Unknown));
        let blocked=*counts.lock().unwrap();assert_eq!((blocked.prepare,blocked.advance),(after_unknown.prepare,after_unknown.advance));
        for _ in 0..2 {
            let mut reopened=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
            assert_eq!(reopened.provider(),Some("memory-indexed"));
            assert_eq!(reopened.read(&policy,&read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
            assert_eq!(reopened.commit(&policy,&migrate,"unknown-switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Replay));
        }
        let reconciled=*counts.lock().unwrap();assert_eq!((reconciled.prepare,reconciled.advance),(after_unknown.prepare,after_unknown.advance));
        assert_eq!(std::fs::read(&anchors.inner.state).unwrap(),anchor_bytes);assert_eq!(std::fs::read(&anchors.inner.floor).unwrap(),floor_bytes);
        assert_eq!(snapshot_dir(&objects),object_snapshot);
        println!("MEMORY_SWITCH unknown=blocked read_only_reopen=ok prepare_calls={} advance_calls={} duplicate_submit=rejected",after_unknown.prepare,after_unknown.advance);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn rollback_after_reopen_keeps_deleted_and_revoked_hidden() {
        let dir=temp_dir("rollback-reopen");let objects=dir.join("objects");
        let mut candidates=Files(objects.clone());
        let mut anchors=SimAnchor{state:dir.join("anchor/current"),floor:dir.join("independent/floor"),failure:Failure::None};
        let migrate=scope("memory.migrate","preferences");
        let pref_write=scope("memory.write","preference");let pref_read=scope("memory.read","preference");
        let private_write=scope("memory.write","private");let private_read=scope("memory.read","private");
        let deleted_write=scope("memory.write","deleted");let deleted_read=scope("memory.read","deleted");let delete=scope("memory.delete","deleted");
        let hidden_write=scope("memory.write","hidden");let hidden_read=scope("memory.read","hidden");let revoke=scope("memory.revoke","hidden");
        let mut policy=Policy::default();for grant in [&migrate,&pref_write,&pref_read,&private_write,&private_read,&deleted_write,&deleted_read,&delete,&hidden_write,&hidden_read,&revoke] {policy.grant(grant.clone());}
        let mut memory=DurableMemory::create(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
        for (op,scope,id,value) in [("put-pref",&pref_write,"preference","confirmed"),("put-private",&private_write,"private","secret"),("put-deleted",&deleted_write,"deleted","old"),("put-hidden",&hidden_write,"hidden","secret")] {
            memory.commit(&policy,scope,op,Change::Put{id,value},&mut candidates,&mut anchors).unwrap();
        }
        memory.commit(&policy,&migrate,"switch-indexed",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&delete,"delete",Change::Delete{id:"deleted"},&mut candidates,&mut anchors).unwrap();
        memory.commit(&policy,&revoke,"revoke",Change::Revoke{id:"hidden"},&mut candidates,&mut anchors).unwrap();
        policy.revoke(&private_read);
        memory.commit(&policy,&migrate,"rollback-provider",Change::Switch{package:"memory-ordered"},&mut candidates,&mut anchors).unwrap();
        assert_eq!(memory.provider(),Some("memory-ordered"));
        assert_eq!(memory.read(&policy,&pref_read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
        assert_eq!(memory.read(&policy,&deleted_read,"deleted",&mut anchors).unwrap(),None);
        assert_eq!(memory.read(&policy,&hidden_read,"hidden",&mut anchors).unwrap(),None);
        assert_eq!(memory.read(&policy,&private_read,"private",&mut anchors).unwrap(),None);
        let objects_before=std::fs::read_dir(&objects).unwrap().count();
        let mut reopened=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();
        assert_eq!(reopened.provider(),Some("memory-ordered"));
        assert_eq!(reopened.read(&policy,&pref_read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
        assert_eq!(reopened.read(&policy,&deleted_read,"deleted",&mut anchors).unwrap(),None);
        assert_eq!(reopened.read(&policy,&hidden_read,"hidden",&mut anchors).unwrap(),None);
        assert_eq!(reopened.read(&policy,&private_read,"private",&mut anchors).unwrap(),None);
        assert_eq!(reopened.commit(&policy,&deleted_write,"revive-deleted",Change::Put{id:"deleted",value:"revived"},&mut candidates,&mut anchors),Err(Error::Denied));
        assert_eq!(reopened.commit(&policy,&hidden_write,"revive-hidden",Change::Put{id:"hidden",value:"revived"},&mut candidates,&mut anchors),Err(Error::Denied));
        assert_eq!(std::fs::read_dir(&objects).unwrap().count(),objects_before);
        println!("MEMORY_SWITCH rollback_provider=memory-ordered deleted_hidden=1 revoked_record_hidden=1 revoked_permission_hidden=1 reopen=consistent");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
