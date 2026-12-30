//! In-memory built-in migration contract. The host owns authorization and durable storage.
use std::collections::{BTreeMap,BTreeSet,HashMap};
use crate::{policy::{Policy,Scope},services::{Capability,Registry,Service}};

#[derive(Clone,serde::Serialize,serde::Deserialize)]
enum Rows { Ordered(Vec<(String,String)>), Indexed(BTreeMap<String,String>) }
pub mod durable;
impl Rows {
    fn map(&self)->BTreeMap<String,String> {match self {Self::Ordered(rows)=>rows.iter().cloned().collect(),Self::Indexed(rows)=>rows.clone()}}
    fn new(package:&str,rows:BTreeMap<String,String>)->Option<Self> {match package {"memory-ordered"=>Some(Self::Ordered(rows.into_iter().collect())),"memory-indexed"=>Some(Self::Indexed(rows)),_=>None}}
}
/// Opaque host checkpoint. Never expose it to an untrusted page.
#[derive(Clone)]
pub struct Checkpoint {owner:String,device:String,task:String,package:String,rows:Rows,revision:u64}
pub enum Commit {Committed,NotCommitted,Unknown}
#[derive(Debug,PartialEq,Eq)]
pub enum Outcome {Applied,Denied,Incompatible,NotCommitted,Unknown}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct MemoryStatus<'a> {pub selected:&'a str,pub effective:Option<&'a str>,pub blocked:bool}
pub struct Memory {checkpoint:Checkpoint,deleted:BTreeSet<String>,blocked:bool}
impl Memory {
    /// This object is process-local; trusted hosts must protect their own durable ledger.
    pub fn new(owner:String,device:String,task:String)->Option<Self> {
        if owner.is_empty() || device.is_empty() || task.is_empty() {return None;}
        Some(Self{checkpoint:Checkpoint{owner,device,task,package:"memory-ordered".into(),rows:Rows::Ordered(vec![]),revision:1},deleted:BTreeSet::new(),blocked:false})
    }
    fn allowed(&self,policy:&Policy,scope:&Scope,action:&str,resource:&str)->bool {
        !self.blocked && scope.user==self.checkpoint.owner && scope.device==self.checkpoint.device && scope.task==self.checkpoint.task &&
            scope.page=="memory" && scope.action==action && scope.resource==resource && policy.authorize(scope).is_some()
    }
    /// `None` means an unconfirmed commit or authority failure; never present it as effective.
    pub fn provider(&self)->Option<&str> {(!self.blocked).then(||self.checkpoint.package.as_str())}
    /// `selected` must come from trusted host configuration, not page input.
    pub fn status<'a>(&'a self,selected:&'a str)->MemoryStatus<'a> {
        MemoryStatus{selected,effective:self.provider(),blocked:self.blocked}
    }
    pub fn revision(&self)->u64 {self.checkpoint.revision}
    pub fn checkpoint(&self)->Checkpoint {self.checkpoint.clone()}
    /// Returns no record for a missing, deleted or unauthorized item.
    pub fn read(&self,policy:&Policy,scope:&Scope,id:&str)->Option<String> {
        if !self.allowed(policy,scope,"memory.read",id) || self.deleted.contains(id) {return None;}self.checkpoint.rows.map().get(id).cloned()
    }
    pub fn put(&mut self,policy:&Policy,scope:&Scope,id:&str,value:&str)->bool {
        if id.is_empty() || value.len()>16384 || self.deleted.contains(id) || !self.allowed(policy,scope,"memory.write",id) {return false;}
        let Some(revision)=self.checkpoint.revision.checked_add(1) else {return false;};let mut rows=self.checkpoint.rows.map();rows.insert(id.into(),value.into());
        self.checkpoint.rows=Rows::new(&self.checkpoint.package,rows).unwrap();self.checkpoint.revision=revision;true
    }
    pub fn delete(&mut self,policy:&Policy,scope:&Scope,id:&str)->bool {
        if id.is_empty() || !self.allowed(policy,scope,"memory.delete",id) {return false;}
        let Some(revision)=self.checkpoint.revision.checked_add(1) else {return false;};let mut rows=self.checkpoint.rows.map();rows.remove(id);
        self.deleted.insert(id.into());self.checkpoint.rows=Rows::new(&self.checkpoint.package,rows).unwrap();self.checkpoint.revision=revision;true
    }
    fn resolved(package:&str)->bool {
        let capability=Capability{name:"memory.store".into(),version:1};let mut registry=Registry::default();
        for name in ["memory-ordered","memory-indexed"] {if registry.register(Service{package:name.into(),capability:capability.clone(),required:vec![],optional:vec![]}).is_err(){return false;}}
        registry.resolve(&capability,&HashMap::from([(capability.clone(),package.into())])).is_ok()
    }
    /// The host must atomically commit and distinguish known rollback from an unknown result.
    pub fn switch<F>(&mut self,policy:&Policy,scope:&Scope,package:&str,commit:F)->Outcome where F:FnOnce(&Checkpoint)->Commit {
        if !self.allowed(policy,scope,"memory.migrate","preferences") {return Outcome::Denied;}
        if !Self::resolved(package) {return Outcome::Incompatible;}
        let Some(revision)=self.checkpoint.revision.checked_add(1) else {return Outcome::Denied;};
        let mut rows=self.checkpoint.rows.map();rows.retain(|id,_|!self.deleted.contains(id));
        let mut next=self.checkpoint.clone();next.rows=Rows::new(package,rows).unwrap();next.package=package.into();next.revision=revision;
        match commit(&next) {Commit::Committed=>{self.checkpoint=next;Outcome::Applied},Commit::NotCommitted=>Outcome::NotCommitted,Commit::Unknown=>{self.blocked=true;Outcome::Unknown}}
    }
    /// Roll back the provider only; data always comes from the current authoritative state.
    pub fn rollback<F>(&mut self,policy:&Policy,scope:&Scope,old:&Checkpoint,commit:F)->Outcome where F:FnOnce(&Checkpoint)->Commit {
        if old.owner!=self.checkpoint.owner || old.device!=self.checkpoint.device || old.task!=self.checkpoint.task {return Outcome::Denied;}
        self.switch(policy,scope,&old.package,commit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope(action:&str,resource:&str)->Scope {Scope{user:"user".into(),device:"device".into(),page:"memory".into(),action:action.into(),task:"task".into(),resource:resource.into()}}
    #[test]
    fn failed_migration_keeps_preferences_and_rollback_never_revives_deleted_records() {
        let mut policy=Policy::default();let migrate=scope("memory.migrate","preferences");let read=scope("memory.read","preference");
        let write=scope("memory.write","preference");let secret_write=scope("memory.write","private");let deleted_write=scope("memory.write","deleted");
        let deleted_read=scope("memory.read","deleted");let deleted_delete=scope("memory.delete","deleted");
        for grant in [&migrate,&read,&write,&secret_write,&deleted_write,&deleted_read,&deleted_delete] {policy.grant(grant.clone());}
        let mut memory=Memory::new("user".into(),"device".into(),"task".into()).unwrap();
        assert!(memory.put(&policy,&write,"preference","confirmed"));assert!(memory.put(&policy,&secret_write,"private","secret"));
        assert!(memory.put(&policy,&deleted_write,"deleted","old"));let old=memory.checkpoint();let original_revision=memory.revision();
        let unauthorized=scope("memory.read","private");assert_eq!(memory.read(&policy,&unauthorized,"private"),None);
        assert_eq!(memory.switch(&policy,&migrate,"memory-indexed",|_|Commit::NotCommitted),Outcome::NotCommitted);
        assert_eq!(memory.provider(),Some("memory-ordered"));assert_eq!(memory.revision(),original_revision);
        assert_eq!(memory.checkpoint.rows.map().len(),3);
        assert_eq!(memory.read(&policy,&read,"preference").as_deref(),Some("confirmed"));assert_eq!(memory.read(&policy,&unauthorized,"private"),None);
        let mut durable=None;assert_eq!(memory.switch(&policy,&migrate,"memory-indexed",|next|{durable=Some(next.clone());Commit::Committed}),Outcome::Applied);
        assert!(matches!(memory.checkpoint.rows,Rows::Indexed(_)));assert_eq!(durable.as_ref().unwrap().rows.map().len(),3);
        assert!(memory.delete(&policy,&deleted_delete,"deleted"));assert_eq!(memory.read(&policy,&deleted_read,"deleted"),None);
        assert_eq!(memory.rollback(&policy,&migrate,&old,|next|{durable=Some(next.clone());Commit::Committed}),Outcome::Applied);
        assert!(matches!(memory.checkpoint.rows,Rows::Ordered(_)));assert_eq!(memory.read(&policy,&deleted_read,"deleted"),None);
        assert_eq!(memory.read(&policy,&read,"preference").as_deref(),Some("confirmed"));assert_eq!(memory.read(&policy,&unauthorized,"private"),None);
        assert_eq!(durable.unwrap().rows.map().len(),2);assert!(!memory.put(&policy,&deleted_write,"deleted","revived"));
        policy.revoke(&read);assert_eq!(memory.read(&policy,&read,"preference"),None);
        assert_eq!(memory.switch(&policy,&migrate,"memory-indexed",|_|Commit::Committed),Outcome::Applied);
        assert_eq!(memory.read(&policy,&read,"preference"),None);
    }
    #[test]
    fn unknown_migration_outcome_blocks_retries_and_reads() {
        let mut policy=Policy::default();let migrate=scope("memory.migrate","preferences");let write=scope("memory.write","preference");let read=scope("memory.read","preference");
        for grant in [&migrate,&write,&read] {policy.grant(grant.clone());}
        let mut memory=Memory::new("user".into(),"device".into(),"task".into()).unwrap();assert!(memory.put(&policy,&write,"preference","confirmed"));
        let mut saved=None;assert_eq!(memory.switch(&policy,&migrate,"memory-indexed",|next|{saved=Some(next.clone());Commit::Unknown}),Outcome::Unknown);
        assert!(saved.is_some());assert_eq!(memory.read(&policy,&read,"preference"),None);
        assert_eq!(memory.provider(),None);
        assert_eq!(memory.status("memory-indexed"),MemoryStatus{selected:"memory-indexed",effective:None,blocked:true});
        assert_eq!(memory.switch(&policy,&migrate,"memory-indexed",|_|panic!("must not retry")),Outcome::Denied);
    }
    #[test]
    fn incompatible_switch_reports_reason_and_separates_selected_from_effective() {
        let mut policy=Policy::default();let migrate=scope("memory.migrate","preferences");let read=scope("memory.read","preference");
        let write=scope("memory.write","preference");let private_write=scope("memory.write","private");let private_read=scope("memory.read","private");
        let deleted_write=scope("memory.write","deleted");let deleted_read=scope("memory.read","deleted");let delete=scope("memory.delete","deleted");
        for grant in [&migrate,&read,&write,&private_write,&deleted_write,&deleted_read,&delete] {policy.grant(grant.clone());}
        let mut memory=Memory::new("user".into(),"device".into(),"task".into()).unwrap();
        assert!(memory.put(&policy,&write,"preference","confirmed"));assert!(memory.put(&policy,&private_write,"private","secret"));
        assert!(memory.put(&policy,&deleted_write,"deleted","old"));assert!(memory.delete(&policy,&delete,"deleted"));
        let old=memory.checkpoint();
        assert_eq!(memory.switch(&Policy::default(),&migrate,"memory-future",|_|panic!("unauthorized switch")),Outcome::Denied);
        assert_eq!(memory.switch(&policy,&migrate,"memory-future",|_|panic!("incompatible switch")),Outcome::Incompatible);
        assert_eq!(memory.provider(),Some("memory-ordered"));
        assert_eq!(memory.status("memory-future"),MemoryStatus{selected:"memory-future",effective:Some("memory-ordered"),blocked:false});
        let reported=format!("{:?}",memory.status("memory-future"));assert!(!reported.contains("confirmed")&&!reported.contains("secret"));
        assert_eq!(memory.read(&policy,&read,"preference").as_deref(),Some("confirmed"));
        assert_eq!(memory.read(&policy,&private_read,"private"),None);assert_eq!(memory.read(&policy,&deleted_read,"deleted"),None);
        assert!(!memory.put(&policy,&deleted_write,"deleted","revived"));
        assert_eq!(memory.switch(&policy,&migrate,"memory-indexed",|_|Commit::Committed),Outcome::Applied);
        assert_eq!(memory.rollback(&policy,&migrate,&old,|_|Commit::Committed),Outcome::Applied);
        assert_eq!(memory.status("memory-indexed"),MemoryStatus{selected:"memory-indexed",effective:Some("memory-ordered"),blocked:false});
        assert_eq!(memory.read(&policy,&deleted_read,"deleted"),None);assert_eq!(memory.read(&policy,&private_read,"private"),None);
        policy.revoke(&read);assert_eq!(memory.read(&policy,&read,"preference"),None);
    }
}
