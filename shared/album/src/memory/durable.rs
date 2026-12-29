//! Experimental host protocol. No production store or anti-rollback root is supplied.
use std::collections::BTreeSet;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use super::{Checkpoint,Commit,Memory,Outcome,Rows};
use crate::policy::{Policy,Scope};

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
pub enum Error {Denied,Unavailable,Stale,Replay,Unknown}
pub enum Change<'a> {Put {id:&'a str,value:&'a str},Delete {id:&'a str},Revoke {id:&'a str},Switch {package:&'a str}}
pub struct DurableMemory {memory:Memory,anchor:Anchor,blocked:bool}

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
fn permitted(policy:&Policy,scope:&Scope,action:&str,resource:&str,owner:&str,device:&str,task:&str)->bool {
    scope.user==owner && scope.device==device && scope.task==task && scope.page=="memory" && scope.action==action && scope.resource==resource && policy.authorize(scope).is_some()
}
impl DurableMemory {
    /// Creation requires a host that can distinguish first creation from loss or rollback.
    pub fn create(policy:&Policy,scope:&Scope,candidates:&mut impl Candidates,anchor_store:&mut impl AnchorStore)->Result<Self,Error> {
        if !valid_id(&scope.user) || !valid_id(&scope.device) || !valid_id(&scope.task) || !permitted(policy,scope,"memory.migrate","preferences",&scope.user,&scope.device,&scope.task) {return Err(Error::Denied);}
        if anchor_store.load().map_err(|_|Error::Unavailable)?.is_some() {return Err(Error::Denied);}
        let memory=Memory::new(scope.user.clone(),scope.device.clone(),scope.task.clone()).ok_or(Error::Denied)?;
        let bytes=image(&memory)?;let hash=digest(&bytes);candidates.prepare(&hash,&bytes).map_err(|_|Error::Unknown)?;
        let anchor=Anchor{owner:scope.user.clone(),device:scope.device.clone(),task:scope.task.clone(),revision:1,digest:hash,deleted:BTreeSet::new(),revoked:BTreeSet::new(),operations:BTreeSet::new()};
        match anchor_store.advance(None,&anchor) {
            Commit::Committed=>if anchor_store.load().ok().flatten().as_ref()==Some(&anchor) {Ok(Self{memory,anchor,blocked:false})} else {Err(Error::Unknown)},
            Commit::NotCommitted=>Err(Error::Unavailable),Commit::Unknown=>Err(Error::Unknown)
        }
    }
    /// A missing, mismatched or rolled-back independent anchor is never treated as empty data.
    pub fn open(policy:&Policy,scope:&Scope,candidates:&mut impl Candidates,anchor_store:&mut impl AnchorStore)->Result<Self,Error> {
        let anchor=anchor_store.load().map_err(|_|Error::Unavailable)?.ok_or(Error::Unavailable)?;
        if !valid_anchor(&anchor) {return Err(Error::Stale);}
        if !permitted(policy,scope,"memory.migrate","preferences",&anchor.owner,&anchor.device,&anchor.task) {return Err(Error::Denied);}
        let bytes=candidates.read(&anchor.digest).map_err(|_|Error::Unavailable)?;
        if bytes.len()>4*1024*1024 || digest(&bytes)!=anchor.digest {return Err(Error::Stale);}
        let image:Image=serde_json::from_slice(&bytes).map_err(|_|Error::Stale)?;
        if anchor_store.load().map_err(|_|Error::Unavailable)?.as_ref()!=Some(&anchor) {return Err(Error::Stale);}
        let rows=image.rows.map();let duplicate=matches!(&image.rows,Rows::Ordered(items) if items.len()!=rows.len());
        if image.owner!=anchor.owner || image.device!=anchor.device || image.task!=anchor.task || image.revision!=anchor.revision || duplicate || rows.len()>4096 ||
            !Memory::resolved(&image.package) || rows.iter().any(|(id,value)|!valid_id(id) || value.len()>16384 || anchor.deleted.contains(id)) {return Err(Error::Stale);}
        let memory=Memory{checkpoint:Checkpoint{owner:image.owner,device:image.device,task:image.task,package:image.package,rows:image.rows,revision:image.revision},deleted:anchor.deleted.clone(),blocked:false};
        Ok(Self{memory,anchor,blocked:false})
    }
    fn current(&mut self,anchor_store:&mut impl AnchorStore)->Result<(),Error> {
        if self.blocked {return Err(Error::Unknown);}
        if anchor_store.load().map_err(|_|{self.blocked=true;Error::Unavailable})?.as_ref()!=Some(&self.anchor) {self.blocked=true;return Err(Error::Stale);}
        Ok(())
    }
    pub fn provider(&self)->&str {self.memory.provider()}
    pub fn revision(&self)->u64 {self.anchor.revision}
    /// The host must hold the same lock through anchor recheck and result delivery.
    pub fn read(&mut self,policy:&Policy,scope:&Scope,id:&str,anchor_store:&mut impl AnchorStore)->Result<Option<String>,Error> {
        self.current(anchor_store)?;
        if self.anchor.deleted.contains(id) || self.anchor.revoked.contains(id) {return Ok(None);}
        let value=self.memory.read(policy,scope,id);self.current(anchor_store)?;Ok(value)
    }
    /// A unique operation is recorded with the independent ledger; unknown never retries.
    pub fn commit(&mut self,policy:&Policy,scope:&Scope,operation:&str,change:Change<'_>,candidates:&mut impl Candidates,anchor_store:&mut impl AnchorStore)->Result<(),Error> {
        self.current(anchor_store)?;
        if operation.is_empty() || operation.len()>128 || self.anchor.operations.contains(operation) {return Err(Error::Replay);}
        if self.anchor.operations.len()>=4096 {return Err(Error::Denied);}
        let mut next=Memory{checkpoint:self.memory.checkpoint.clone(),deleted:self.memory.deleted.clone(),blocked:false};let mut anchor=self.anchor.clone();
        match change {
            Change::Put{id,value}=>{if !valid_id(id) || anchor.revoked.contains(id) || !next.put(policy,scope,id,value) {return Err(Error::Denied);}},
            Change::Delete{id}=>{if !valid_id(id) || !next.delete(policy,scope,id) {return Err(Error::Denied);}anchor.deleted.insert(id.into());},
            Change::Revoke{id}=>{
                if !valid_id(id) || !next.allowed(policy,scope,"memory.revoke",id) {return Err(Error::Denied);}
                anchor.revoked.insert(id.into());next.checkpoint.revision=next.checkpoint.revision.checked_add(1).ok_or(Error::Denied)?;
            },
            Change::Switch{package}=>{if next.switch(policy,scope,package,|_|Commit::Committed)!=Outcome::Applied {return Err(Error::Denied);}},
        }
        anchor.revision=next.revision();anchor.operations.insert(operation.into());if !valid_anchor(&anchor) || next.checkpoint.rows.map().len()>4096 {return Err(Error::Denied);}let bytes=image(&next)?;
        if bytes.len()>4*1024*1024 {return Err(Error::Denied);}anchor.digest=digest(&bytes);
        if candidates.prepare(&anchor.digest,&bytes).is_err() {self.blocked=true;return Err(Error::Unknown);}
        match anchor_store.advance(Some(&self.anchor),&anchor) {
            Commit::Committed=>{self.memory=next;self.anchor=anchor;if self.current(anchor_store).is_err(){self.blocked=true;Err(Error::Unknown)} else {Ok(())}},
            Commit::NotCommitted=>Err(Error::Unavailable),
            Commit::Unknown=>{self.blocked=true;Err(Error::Unknown)},
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;use std::{io::Write,path::{Path,PathBuf}};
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
        anchors.failure=Failure::Before;let before=memory.revision();
        assert_eq!(memory.commit(&policy,&migrate,"failed",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Unavailable));
        assert_eq!(memory.revision(),before);assert_eq!(memory.provider(),"memory-ordered");assert_eq!(memory.read(&policy,&read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
        anchors.failure=Failure::After;
        assert_eq!(memory.commit(&policy,&migrate,"switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Unknown));
        assert_eq!(memory.read(&policy,&read,"preference",&mut anchors),Err(Error::Unknown));drop(memory);
        let objects_before=std::fs::read_dir(&candidates.0).unwrap().count();
        for _ in 0..2 {
            let mut reopened=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();assert_eq!(reopened.provider(),"memory-indexed");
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
            let mut memory=DurableMemory::open(&policy,&migrate,&mut candidates,&mut anchors).unwrap();assert_eq!(memory.provider(),"memory-indexed");
            assert_eq!(memory.read(&policy,&read,"preference",&mut anchors).unwrap().as_deref(),Some("confirmed"));
            assert_eq!(memory.read(&policy,&deleted,"deleted",&mut anchors).unwrap(),None);assert_eq!(memory.read(&policy,&hidden,"hidden",&mut anchors).unwrap(),None);
            assert_eq!(memory.commit(&policy,&migrate,"switch",Change::Switch{package:"memory-indexed"},&mut candidates,&mut anchors),Err(Error::Replay));
        }
        assert_eq!(std::fs::read_dir(&candidates.0).unwrap().count(),count);std::fs::remove_dir_all(dir).unwrap();
    }
}
