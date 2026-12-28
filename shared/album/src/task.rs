//! Task-local handoff state. Only a trusted host may restore or mutate this state.
use serde::{Deserialize,Serialize};
use crate::{authorize_write, decide, execute_fenced_write, AlbumWriteHost, Decision, Intent, Receipt, Snapshot, Status, WriteOutcome};
use crate::handoff::{Lease,Token};
use crate::policy::{Policy,Scope};

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlbumTask {
    snapshot: Snapshot,
    lease: Lease,
    progress: u32,
    draft: String,
    resource: String,
    #[serde(skip)] blocked: bool,
}
/// Trusted native host for one bound task and one private output.
pub trait AlbumTaskHost {
    fn checkpoint(&mut self, task:&AlbumTask)->Result<(),()>;
    fn recheck(&mut self)->bool;
    fn write_and_readback(&mut self, operation:&str)->Result<String,()>;
    fn readback(&mut self, operation:&str)->Result<Option<String>,()>;
}
#[derive(Debug,PartialEq,Eq)]
pub enum TaskError { Invalid, Denied, Stale, CheckpointFailed, Blocked }
impl AlbumTask {
    pub fn new(policy:&Policy,scope:&Scope,snapshot:Snapshot,lease:Lease,progress:u32,draft:String)->Result<Self,TaskError> {
        if lease.task()!=snapshot.task_id || !matches!(lease.write(),crate::handoff::Write::Ready) || progress!=snapshot.count || draft.len()>16384 || scope.resource.is_empty() {return Err(TaskError::Invalid);}
        let task=Self{snapshot,lease,progress,draft,resource:scope.resource.clone(),blocked:false};
        task.authorize_review(policy,scope)?;Ok(task)
    }
    pub fn snapshot(&self)->&Snapshot {&self.snapshot}
    pub fn lease(&self)->&Lease {&self.lease}
    pub fn progress(&self)->u32 {self.progress}
    pub fn draft(&self)->&str {&self.draft}
    pub fn resource(&self)->&str {&self.resource}
    fn authorize_review(&self,policy:&Policy,scope:&Scope)->Result<(),TaskError> {
        if self.blocked {return Err(TaskError::Blocked);}
        if scope.resource!=self.resource || self.snapshot.status!=Status::Review {return Err(TaskError::Denied);}
        let intent=Intent::ConfirmExport{task_id:self.snapshot.task_id.clone(),expected_term:self.snapshot.term,expected_revision:self.snapshot.revision,view_id:self.snapshot.view_id.clone()};
        match decide(policy,scope,&self.snapshot,&intent) {Ok(Decision::Apply(_))=>Ok(()),_=>Err(TaskError::Denied)}
    }
    fn version(&self,term:u64,revision:u64)->Result<(),TaskError> {
        if self.blocked {return Err(TaskError::Blocked);}
        if self.lease.task()!=self.snapshot.task_id || self.resource.is_empty() || self.draft.len()>16384 ||
            self.progress>self.snapshot.count || self.snapshot.count==0 || self.snapshot.count>60 ||
            self.snapshot.cover==0 || self.snapshot.cover>self.snapshot.count {return Err(TaskError::Invalid);}
        if self.snapshot.term!=term || self.snapshot.revision!=revision {return Err(TaskError::Stale);}
        if revision>=9_007_199_254_740_991 {return Err(TaskError::Invalid);}
        Ok(())
    }
    /// Caller holds its task lock; no new token is returned before checkpoint succeeds.
    pub fn switch_agent<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,name:String,checkpoint:F)->Result<Token,TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version(term,revision)?;self.authorize_review(policy,scope)?;
        let mut next=self.clone();next.lease.switch_agent(name).map_err(|_|TaskError::Invalid)?;next.snapshot.revision+=1;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(self.lease.token())
    }
    /// Confirm the reviewed album only for the currently bound Agent and task version.
    pub fn confirm<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,token:&Token,checkpoint:F)->Result<(),TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version(term,revision)?;self.authorize_review(policy,scope)?;
        self.lease.check(token).map_err(|_|TaskError::Stale)?;
        let mut next=self.clone();next.snapshot.status=Status::Running;next.snapshot.confirmed=true;next.snapshot.revision+=1;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(())
    }
    /// Persist the complete task around one synchronous, host-bound write.
    pub fn execute<H:AlbumTaskHost>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,token:&Token,operation:&str,digest:&str,host:&mut H)->WriteOutcome {
        if self.version(term,revision).is_err() || scope.resource!=self.resource {return WriteOutcome::Denied;}
        struct Adapter<'a,H> { base:AlbumTask, host:&'a mut H, committed:Option<AlbumTask> }
        impl<H:AlbumTaskHost> AlbumWriteHost for Adapter<'_,H> {
            fn checkpoint(&mut self,lease:&Lease)->Result<(),()> {
                let mut next=self.base.clone();next.lease=lease.clone();
                if let crate::handoff::Write::Verified {digest,..}=lease.write() {
                    if next.snapshot.revision>=9_007_199_254_740_991 {return Err(());}
                    next.snapshot.status=Status::Done;next.snapshot.receipt=Some(Receipt{digest:digest.clone()});next.snapshot.revision+=1;
                }
                self.host.checkpoint(&next)?;self.committed=Some(next);Ok(())
            }
            fn recheck(&mut self)->bool {self.host.recheck()}
            fn write_and_readback(&mut self,operation:&str)->Result<String,()> {self.host.write_and_readback(operation)}
        }
        let mut lease=self.lease.clone();
        let mut adapter=Adapter{base:self.clone(),host,committed:None};
        let result=execute_fenced_write(policy,scope,&self.snapshot,&mut lease,token,operation,digest,&mut adapter);
        match result {
            WriteOutcome::Written=>match adapter.committed {Some(next)=>*self=next,None=>{self.blocked=true;self.lease.block();return WriteOutcome::Unknown;}},
            WriteOutcome::Unknown=>{self.blocked=true;self.lease.block();},
            WriteOutcome::Denied=>{},
        }
        result
    }
    /// Reconcile an uncertain submitted operation without dispatching a write.
    pub fn reconcile<H:AlbumTaskHost>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,token:&Token,host:&mut H)->WriteOutcome {
        if self.version(term,revision).is_err() || scope.resource!=self.resource || self.lease.check(token).is_err() ||
            authorize_write(policy,scope,&self.snapshot).is_err() || !host.recheck() {return WriteOutcome::Denied;}
        let (operation,expected)=match self.lease.write() {
            crate::handoff::Write::Submitted {operation,digest,..}=>(operation.clone(),digest.clone()),
            _=>return WriteOutcome::Denied,
        };
        let actual=match host.readback(&operation) {Ok(Some(digest)) if digest==expected=>digest,_=>return WriteOutcome::Unknown};
        let mut next=self.clone();
        if next.lease.verified(token,&operation,actual.clone()).is_err() {return WriteOutcome::Denied;}
        next.snapshot.status=Status::Done;next.snapshot.receipt=Some(Receipt{digest:actual});next.snapshot.revision+=1;
        if host.checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return WriteOutcome::Unknown;}
        *self=next;WriteOutcome::Written
    }
    /// Pending writes remain pending; switching cannot grant a new permit for them.
    pub fn switch_scheduler<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,name:String,checkpoint:F)->Result<Token,TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version(term,revision)?;
        if scope.resource!=self.resource || authorize_write(policy,scope,&self.snapshot).is_err() {return Err(TaskError::Denied);}
        let mut next=self.clone();next.lease.switch_scheduler(name).map_err(|_|TaskError::Invalid)?;next.snapshot.revision+=1;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(self.lease.token())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope(action:&str)->Scope { Scope{user:"user".into(),device:"device".into(),page:"album".into(),action:action.into(),task:"album".into(),resource:"private-album".into()} }
    fn fixture()->(AlbumTask,Policy,Scope) {
        let scope=scope("export.confirm");let mut policy=Policy::default();policy.grant(scope.clone());
        let state=Snapshot{task_id:"album".into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:3,view_id:"view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
        let lease=Lease::new("album".into(),"agent-a".into(),"scheduler-a".into()).unwrap();
        (AlbumTask::new(&policy,&scope,state,lease,2,"draft".into()).unwrap(),policy,scope)
    }
    #[test]
    fn agent_handoff_retains_review_and_rejects_old_token() {
        let (mut album,policy,scope)=fixture();let old=album.lease().token();let mut saved=String::new();
        let current=album.switch_agent(&policy,&scope,1,3,"agent-b".into(),|s|{saved=serde_json::to_string(s).unwrap();Ok(())}).unwrap();
        let mut restored:AlbumTask=serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.snapshot().cover,2);assert_eq!(restored.progress(),2);assert_eq!(restored.draft(),"draft");
        assert_eq!(restored.resource(),"private-album");assert_eq!(restored.snapshot().status,Status::Review);
        assert_eq!(restored.confirm(&policy,&scope,1,4,&old,|_|Ok(())),Err(TaskError::Stale));
        restored.confirm(&policy,&scope,1,4,&current,|_|Ok(())).unwrap();
        assert_eq!(restored.snapshot().status,Status::Running);assert!(restored.snapshot().confirmed);
        assert_eq!(restored.confirm(&policy,&scope,1,4,&current,|_|Ok(())),Err(TaskError::Stale));
    }
    #[test]
    fn scheduler_switch_fences_inflight_operation_and_keeps_other_task() {
        let (mut album,mut policy,confirm_scope)=fixture();
        let old=album.lease.token();album.confirm(&policy,&confirm_scope,1,3,&old,|_|Ok(())).unwrap();
        let write_scope=scope("export.write");policy.grant(write_scope.clone());
        let old=album.lease.token();album.lease.submit(&old,"op".into(),"a".repeat(43)).unwrap();
        let (other,_,_)=fixture();let other_before=serde_json::to_string(&other).unwrap();
        let mut saved=String::new();
        let current=album.switch_scheduler(&policy,&write_scope,1,4,"scheduler-b".into(),|s|{saved=serde_json::to_string(s).unwrap();Ok(())}).unwrap();
        let restored:AlbumTask=serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.lease.check_dispatch(&old,"op"),Err(crate::handoff::Error::Stale));
        assert_eq!(restored.lease.check_dispatch(&current,"op"),Err(crate::handoff::Error::Stale));
        assert!(matches!(restored.lease.write(),crate::handoff::Write::Submitted{..}));
        assert_eq!(serde_json::to_string(&other).unwrap(),other_before);
    }
    #[test]
    fn failed_handoff_blocks_the_live_instance() {
        let (mut album,policy,scope)=fixture();
        assert_eq!(album.switch_agent(&policy,&scope,1,3,"agent-b".into(),|_|Err(())),Err(TaskError::CheckpointFailed));
        assert_eq!(album.switch_agent(&policy,&scope,1,3,"agent-c".into(),|_|Ok(())),Err(TaskError::Blocked));
    }
}
