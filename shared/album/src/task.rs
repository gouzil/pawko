//! Task-local handoff state. Only a trusted host may restore or mutate this state.
use serde::{Deserialize,Serialize};
use crate::{authorize_write, decide, execute_fenced_write, AlbumWriteHost, Decision, Intent, Receipt, Snapshot, Status, WriteOutcome, WritePermit};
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
    #[serde(default)] plan: Option<crate::agent::AlbumPlan>,
    #[serde(default)] preview: Option<Preview>,
    #[serde(default)] agent_version: Option<u32>,
    #[serde(default)] scheduler_version: Option<u32>,
    #[serde(skip)] blocked: bool,
    #[serde(skip)] session_live: bool,
    #[serde(skip)] preview_authority: Option<(u64,u64)>,
}
/// Trusted native host for one bound task and one private output.
/// A read permit is issued only inside a current task reconciliation.
/// ```compile_fail
/// use pawko_album::task::ReadPermit;
/// let _ = ReadPermit::issue("task", "operation", "digest");
/// ```
pub struct ReadPermit<'a> { task:&'a str, operation:&'a str, digest:&'a str, #[cfg(any(test, feature = "experimental-native-vault"))] delivery:bool }
impl ReadPermit<'_> {
    pub fn matches(&self,task:&str,operation:&str,digest:&str)->bool {self.task==task && self.operation==operation && self.digest==digest}
    #[cfg(any(test, feature = "experimental-native-vault"))]
    pub(crate) fn allows_delivery(&self)->bool {self.delivery}
}
pub trait AlbumTaskHost {
    fn checkpoint(&mut self, task:&AlbumTask)->Result<(),()>;
    fn recheck(&mut self)->bool;
    fn write_and_readback(&mut self, operation:&str, permit:WritePermit<'_>)->Result<String,()>;
    fn readback(&mut self, operation:&str, permit:ReadPermit<'_>)->Result<Option<String>,()>;
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {binding:crate::services::AlbumBinding,digest:String}
#[derive(Debug,PartialEq,Eq)]
pub enum TaskError { Invalid, Denied, Stale, CheckpointFailed, Blocked }

/// The executor reports quiescence separately from the user's request.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TaskControl { RequestPause, ConfirmPause, Resume }

impl AlbumTask {
    pub fn new(policy:&Policy,scope:&Scope,snapshot:Snapshot,lease:Lease,progress:u32,draft:String)->Result<Self,TaskError> {
        let plan=crate::agent::AlbumPlan::original(snapshot.count as usize).ok_or(TaskError::Invalid)?;
        Self::new_planned(policy,scope,snapshot,lease,progress,draft,plan)
    }
    pub fn new_planned(policy:&Policy,scope:&Scope,snapshot:Snapshot,lease:Lease,progress:u32,draft:String,plan:crate::agent::AlbumPlan)->Result<Self,TaskError> {
        if crate::agent::built_in(lease.agent(),1).is_none() || crate::scheduler::built_in(lease.scheduler(),1).is_none() || lease.task()!=snapshot.task_id || !matches!(lease.write(),crate::handoff::Write::Ready) || progress!=snapshot.count || draft.len()>16384 || scope.resource.is_empty() || !plan.valid(snapshot.count as usize) || !plan.bound_to(&snapshot) {return Err(TaskError::Invalid);}
        let task=Self{snapshot,lease,progress,draft,resource:scope.resource.clone(),plan:Some(plan),preview:None,agent_version:Some(1),scheduler_version:Some(1),blocked:false,session_live:true,preview_authority:None};
        task.authorize_review(policy,scope)?;Ok(task)
    }
    pub fn snapshot(&self)->&Snapshot {&self.snapshot}
    pub fn lease(&self)->&Lease {&self.lease}
    pub fn progress(&self)->u32 {self.progress}
    pub fn draft(&self)->&str {&self.draft}
    pub fn resource(&self)->&str {&self.resource}
    pub fn plan(&self)->Option<&crate::agent::AlbumPlan> {self.plan.as_ref()}
    pub fn preview_binding(&self)->Option<&Preview> {self.preview.as_ref()}
    pub fn agent_version(&self)->Option<u32> {self.agent_version}
    pub fn scheduler_version(&self)->Option<u32> {self.scheduler_version}
    pub fn session_live(&self)->bool {self.session_live && !self.blocked}
    #[cfg(any(test, feature = "experimental-native-vault"))]
    pub(crate) fn bound_preview_digest(&self)->Option<&str> {
        if self.plan.as_ref().is_some_and(|plan|plan.bound()) {self.preview.as_ref().map(|preview|preview.digest.as_str())} else {None}
    }
    fn authorize_review(&self,policy:&Policy,scope:&Scope)->Result<(),TaskError> {
        if self.blocked {return Err(TaskError::Blocked);}
        if scope.resource!=self.resource || self.snapshot.status!=Status::Review || self.plan.as_ref().map_or(true,|p|!p.source_allowed(policy)) {return Err(TaskError::Denied);}
        let intent=Intent::ConfirmExport{task_id:self.snapshot.task_id.clone(),expected_term:self.snapshot.term,expected_revision:self.snapshot.revision,view_id:self.snapshot.view_id.clone()};
        match decide(policy,scope,&self.snapshot,&intent) {Ok(Decision::Apply(_))=>Ok(()),_=>Err(TaskError::Denied)}
    }
    fn version_raw(&self,term:u64,revision:u64)->Result<(),TaskError> {
        if self.blocked {return Err(TaskError::Blocked);}
        if self.agent_version.and_then(|v|crate::agent::built_in(self.lease.agent(),v)).is_none() || self.scheduler_version.and_then(|v|crate::scheduler::built_in(self.lease.scheduler(),v)).is_none() || self.lease.task()!=self.snapshot.task_id || self.resource.is_empty() || self.draft.len()>16384 ||
            self.plan.as_ref().map_or(true,|p|!p.valid(self.snapshot.count as usize) || !p.bound_to(&self.snapshot)) || self.progress>self.snapshot.count || self.snapshot.count==0 || self.snapshot.count>60 ||
            self.snapshot.cover==0 || self.snapshot.cover>self.snapshot.count {return Err(TaskError::Invalid);}
        if self.snapshot.term!=term || self.snapshot.revision!=revision {return Err(TaskError::Stale);}
        if revision>=9_007_199_254_740_991 {return Err(TaskError::Invalid);}
        Ok(())
    }
    fn version(&self,term:u64,revision:u64)->Result<(),TaskError> {
        if !self.session_live {return Err(TaskError::Blocked);}
        self.version_raw(term,revision)
    }
    /// Restored state cannot act until the trusted host authenticates a fresh view and checkpoints it.
    pub fn rebind_view<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,view:String,checkpoint:F)->Result<Token,TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version_raw(term,revision)?;
        if self.session_live || view.is_empty() || view.len()>256 || view==self.snapshot.view_id ||
            !matches!(self.snapshot.status,Status::Review|Status::Running|Status::PausePending|Status::Paused|Status::Verifying|Status::Done) ||
            (matches!(self.snapshot.status,Status::PausePending|Status::Paused) && !self.confirmed_ready()) ||
            (self.snapshot.status==Status::Done && !matches!(self.lease.write(),crate::handoff::Write::Verified{digest,..} if self.snapshot.receipt.as_ref().is_some_and(|r|&r.digest==digest))) ||
            scope.user!=self.snapshot.owner_id || scope.device!=self.snapshot.executing_device || scope.task!=self.snapshot.task_id ||
            scope.page!="album" || scope.action!="session.rebind" || scope.resource!=self.resource || policy.authorize(scope).is_none() {return Err(TaskError::Denied);}
        let mut next=self.clone();
        next.lease.switch_agent(self.lease.agent().to_owned()).map_err(|_|TaskError::Invalid)?;
        next.lease.switch_scheduler(self.lease.scheduler().to_owned()).map_err(|_|TaskError::Invalid)?;
        next.snapshot.view_id=view;next.snapshot.revision+=1;next.session_live=true;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(self.lease.token())
    }
    #[cfg(any(test, feature = "experimental-native-vault"))]
    pub(crate) fn completed_rebind_matches(&self,next:&Self)->bool {
        if self.snapshot.status!=Status::Done || next.snapshot.view_id==self.snapshot.view_id || next.snapshot.revision!=self.snapshot.revision.saturating_add(1) {return false;}
        let mut expected=self.clone();
        if expected.lease.switch_agent(self.lease.agent().to_owned()).is_err() || expected.lease.switch_scheduler(self.lease.scheduler().to_owned()).is_err() {return false;}
        expected.snapshot.view_id=next.snapshot.view_id.clone();expected.snapshot.revision+=1;
        serde_json::to_vec(&expected).ok()==serde_json::to_vec(next).ok()
    }
    /// Idempotent read of a verified result. The trusted host serializes revocation and delivery with this call.
    #[cfg(any(test, feature = "experimental-native-vault"))]
    pub fn deliver_result<F,A>(&self,policy:&Policy,scope:&Scope,term:u64,revision:u64,token:&Token,access:&crate::services::RuntimeAccess<'_>,session:&crate::session::Session,authority:&mut A,read:F)->Result<zeroize::Zeroizing<Vec<u8>>,TaskError>
    where A:crate::session::Authority, F:FnOnce(ReadPermit<'_>)->Result<Vec<u8>,()> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};use sha2::{Digest,Sha256};
        self.version(term,revision)?;
        let (operation,digest)=match self.lease.write() {crate::handoff::Write::Verified{operation,digest} if self.snapshot.status==Status::Done && self.snapshot.receipt.as_ref().is_some_and(|r|&r.digest==digest)=>(operation,digest),_=>return Err(TaskError::Denied)};
        if scope.user!=self.snapshot.owner_id || scope.device!=self.snapshot.executing_device || scope.task!=self.snapshot.task_id || scope.page!="album" || scope.action!="export.reconcile" || scope.resource!=self.resource || policy.authorize(scope).is_none() || !access.permits_recovery(policy,self) || self.lease.check(token).is_err() || session.recheck(authority,scope).is_err() {return Err(TaskError::Denied);}
        let data=zeroize::Zeroizing::new(read(ReadPermit{task:&self.snapshot.task_id,operation,digest,delivery:true}).map_err(|_|TaskError::Denied)?);
        if URL_SAFE_NO_PAD.encode(Sha256::digest(data.as_slice()))!=*digest || !access.permits_recovery(policy,self) || policy.authorize(scope).is_none() || self.lease.check(token).is_err() || session.recheck(authority,scope).is_err() {return Err(TaskError::Denied);}
        Ok(data)
    }
    fn confirmed_ready(&self)->bool {
        self.snapshot.confirmed && self.snapshot.receipt.is_none() && matches!(self.lease.write(),crate::handoff::Write::Ready)
    }

    /// Hold the task lock through checkpoint. Only the current executor may
    /// acknowledge the exact pending revision, after all dispatch has stopped.
    pub fn control<F>(
        &mut self,
        policy: &Policy,
        scope: &Scope,
        term: u64,
        revision: u64,
        token: &Token,
        command: TaskControl,
        access: &crate::services::RuntimeAccess<'_>,
        checkpoint: F,
    ) -> Result<Token, TaskError>
    where
        F: FnOnce(&AlbumTask) -> Result<(), ()>,
    {
        self.version(term, revision)?;
        self.lease.check(token).map_err(|_| TaskError::Stale)?;
        let (action, expected, target) = match command {
            TaskControl::RequestPause => ("task.pause", Status::Running, Status::PausePending),
            TaskControl::ConfirmPause => ("task.pause.ack", Status::PausePending, Status::Paused),
            TaskControl::Resume => ("task.resume", Status::Paused, Status::Running),
        };
        let state = &self.snapshot;
        if state.status != expected
            || !self.confirmed_ready()
            || scope.user != state.owner_id
            || scope.device != state.executing_device
            || scope.task != state.task_id
            || scope.page != "album"
            || scope.resource != self.resource
            || scope.action != action
            || policy.authorize(scope).is_none()
            || self.plan.as_ref().map_or(true, |p| !p.source_allowed(policy))
            || !access.permits(policy, self, self.preview.as_ref().map(|p| &p.binding))
        {
            return Err(TaskError::Denied);
        }
        let mut next = self.clone();
        next.snapshot.status = target;
        next.snapshot.revision += 1;
        if command == TaskControl::Resume {
            let write = Scope { action: "export.write".into(), ..scope.clone() };
            authorize_write(policy, &write, &next.snapshot).map_err(|_| TaskError::Denied)?;
            // Fence queued dispatches even if the same scheduler is retained.
            next.lease.switch_scheduler(self.lease.scheduler().to_owned()).map_err(|_| TaskError::Invalid)?;
        }
        if checkpoint(&next).is_err() {
            self.blocked = true;
            self.lease.block();
            return Err(TaskError::CheckpointFailed);
        }
        *self = next;
        Ok(self.lease.token())
    }

    /// A restored, unsubmitted task must be reviewed and confirmed again.
    pub fn reopen_review<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,token:&Token,access:&crate::services::RuntimeAccess<'_>,checkpoint:F)->Result<(),TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version(term,revision)?;
        let state=&self.snapshot;
        if state.status!=Status::Running || !self.confirmed_ready() ||
            scope.user!=state.owner_id || scope.device!=state.executing_device || scope.task!=state.task_id ||
            scope.page!="album" || scope.action!="export.confirm" || scope.resource!=self.resource || policy.authorize(scope).is_none() ||
            self.plan.as_ref().map_or(true,|p|!p.source_allowed(policy)) || self.lease.check(token).is_err() ||
            !access.permits(policy,self,self.preview.as_ref().map(|p|&p.binding)) {return Err(TaskError::Denied);}
        let mut next=self.clone();next.snapshot.status=Status::Review;next.snapshot.confirmed=false;next.snapshot.revision+=1;
        next.preview=None;next.preview_authority=None;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(())
    }
    /// Caller holds its task lock; no new token is returned before checkpoint succeeds.
    pub fn switch_agent<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,name:String,interface_version:u32,checkpoint:F)->Result<Token,TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version(term,revision)?;
        self.authorize_review(policy,scope)?;
        self.publish_agent(name,interface_version,checkpoint)
    }
    /// The locked host may transfer reconciliation, never the original dispatch.
    #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
    pub(crate) fn switch_submitted_agent<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,name:String,interface_version:u32,checkpoint:F)->Result<Token,TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version(term,revision)?;
        if !matches!(self.lease.write(),crate::handoff::Write::Submitted{digest,..} if self.bound_preview_digest()==Some(digest.as_str())) ||
            !matches!(self.snapshot.status,Status::Running|Status::Verifying) || !self.snapshot.confirmed || self.snapshot.receipt.is_some() ||
            scope.user!=self.snapshot.owner_id || scope.device!=self.snapshot.executing_device || scope.task!=self.snapshot.task_id ||
            scope.page!="album" || scope.action!="export.reconcile" || scope.resource!=self.resource || policy.authorize(scope).is_none() {return Err(TaskError::Denied);}
        self.publish_agent(name,interface_version,checkpoint)
    }
    fn publish_agent<F>(&mut self,name:String,interface_version:u32,checkpoint:F)->Result<Token,TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        if crate::agent::built_in(&name,interface_version).is_none() {return Err(TaskError::Denied);}
        let mut next=self.clone();next.lease.switch_agent(name).map_err(|_|TaskError::Invalid)?;next.agent_version=Some(interface_version);next.snapshot.revision+=1;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(self.lease.token())
    }
    /// The trusted host holds the task lock through authorization and checkpoint.
    /// Experimental P03/P04 path: publish a proven revision-3 Agent handoff once.
    #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
    pub(crate) fn recover_handoff<F>(&mut self, policy:&Policy, scope:&Scope, old_token:&Token, name:&str, interface_version:u32, checkpoint:F) -> Result<Token,TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.authorize_review(policy,scope)?;
        if self.blocked || self.snapshot.revision!=3 || self.lease.agent()!="original-first" || self.lease.scheduler()!="round-robin" ||
            !matches!(self.lease.write(),crate::handoff::Write::Ready) || self.progress!=self.snapshot.count ||
            self.snapshot.count!=2 || self.snapshot.cover!=2 || self.resource!="private-album" ||
            self.draft.is_empty() || self.draft.len()>16384 ||
            self.plan.as_ref().map_or(true,|p|!p.bound() || !p.valid(2) || !p.bound_to(&self.snapshot)) ||
            self.bound_preview_digest().is_none() || self.lease.check(old_token).is_err() ||
            name!="date-first" || crate::agent::built_in(name,interface_version).is_none() {
            return Err(TaskError::Denied);
        }
        let mut next=self.clone();
        next.lease.switch_agent(name.to_owned()).map_err(|_|TaskError::Invalid)?;
        next.agent_version=Some(interface_version);
        next.snapshot.revision=next.snapshot.revision.checked_add(1).ok_or(TaskError::Invalid)?;
        next.session_live=true;
        next.preview_authority=None;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(self.lease.token())
    }
    /// The trusted host holds the task lock through authorization and checkpoint.
    pub fn select_cover<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,token:&Token,cover:u32,access:&crate::services::RuntimeAccess<'_>,checkpoint:F)->Result<(),TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version(term,revision)?;
        if self.snapshot.status!=Status::Review || scope.resource!=self.resource || self.plan.as_ref().map_or(true,|p|!p.source_allowed(policy)) ||
            !access.permits(policy,self,self.preview.as_ref().map(|p|&p.binding)) {return Err(TaskError::Denied);}
        self.lease.check(token).map_err(|_|TaskError::Stale)?;
        let intent=Intent::SelectCover{task_id:self.snapshot.task_id.clone(),expected_term:term,expected_revision:revision,view_id:self.snapshot.view_id.clone(),cover};
        match decide(policy,scope,&self.snapshot,&intent) {
            Ok(Decision::Apply(authorized)) if authorized.recheck(policy,&self.snapshot).is_ok()=>{},
            _=>return Err(TaskError::Denied),
        }
        let mut next=self.clone();next.snapshot.cover=cover;next.snapshot.revision+=1;next.preview=None;next.preview_authority=None;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(())
    }
    /// Render and persist the exact preview binding before it can be confirmed.
    pub fn preview<F>(&mut self,policy:&Policy,confirm_scope:&Scope,read_scope:&Scope,term:u64,revision:u64,token:&Token,photos:&[crate::agent::Photo<'_>],binding:&crate::services::AlbumBinding,access:&crate::services::RuntimeAccess<'_>,checkpoint:F)->Result<Vec<u8>,TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};use sha2::{Digest,Sha256};
        self.version(term,revision)?;self.authorize_review(policy,confirm_scope)?;
        let agent=crate::agent::built_in(self.lease.agent(),self.agent_version.ok_or(TaskError::Denied)?).ok_or(TaskError::Denied)?;
        let bytes=agent.resume(self,photos,binding,policy,read_scope,token,access).map_err(|_|TaskError::Denied)?;
        let mut next=self.clone();next.preview=Some(Preview{binding:binding.clone(),digest:URL_SAFE_NO_PAD.encode(Sha256::digest(&bytes))});next.preview_authority=Some(access.stamp());next.snapshot.revision+=1;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(bytes)
    }
    /// Confirm the reviewed album only for the currently bound Agent and task version.
    pub fn confirm<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,token:&Token,access:&crate::services::RuntimeAccess<'_>,checkpoint:F)->Result<(),TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version(term,revision)?;self.authorize_review(policy,scope)?;
        if !access.permits(policy,self,self.preview.as_ref().map(|p|&p.binding)) {return Err(TaskError::Denied);}
        if self.preview.is_some() && self.preview_authority!=Some(access.stamp()) {return Err(TaskError::Denied);}
        self.lease.check(token).map_err(|_|TaskError::Stale)?;
        if self.plan.as_ref().is_some_and(|p|p.bound()) && self.preview.as_ref().map_or(true,|p|!p.binding.supported()) {return Err(TaskError::Denied);}
        let mut next=self.clone();next.snapshot.status=Status::Running;next.snapshot.confirmed=true;next.snapshot.revision+=1;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(())
    }
    /// Persist the complete task around one synchronous, host-bound write.
    pub fn execute<H:AlbumTaskHost>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,token:&Token,operation:&str,digest:&str,access:&crate::services::RuntimeAccess<'_>,host:&mut H)->WriteOutcome {
        if !access.permits(policy,self,self.preview.as_ref().map(|p|&p.binding)) {return WriteOutcome::Denied;}
        if self.preview.is_some() && self.preview_authority!=Some(access.stamp()) {return WriteOutcome::Denied;}
        if self.version(term,revision).is_err() || scope.resource!=self.resource || self.plan.as_ref().map_or(true,|p|!p.source_allowed(policy)) ||
            self.plan.as_ref().is_some_and(|p|p.bound()) && self.preview.as_ref().map_or(true,|p|p.digest!=digest || !p.binding.supported()) {return WriteOutcome::Denied;}
        struct Adapter<'a,'b,H> { base:AlbumTask, host:&'a mut H, committed:Option<AlbumTask>, access:&'b crate::services::RuntimeAccess<'b>, policy:&'b Policy }
        impl<H:AlbumTaskHost> AlbumWriteHost for Adapter<'_,'_,H> {
            fn checkpoint(&mut self,lease:&Lease)->Result<(),()> {
                let mut next=self.base.clone();next.lease=lease.clone();
                if let crate::handoff::Write::Verified {digest,..}=lease.write() {
                    if next.snapshot.revision>=9_007_199_254_740_991 {return Err(());}
                    next.snapshot.status=Status::Done;next.snapshot.receipt=Some(Receipt{digest:digest.clone()});next.snapshot.revision+=1;
                }
                if !self.access.permits(self.policy,&self.base,self.base.preview.as_ref().map(|p|&p.binding)) {return Err(());}
                self.host.checkpoint(&next)?;self.committed=Some(next);Ok(())
            }
            fn recheck(&mut self)->bool {self.access.permits(self.policy,&self.base,self.base.preview.as_ref().map(|p|&p.binding)) && self.host.recheck()}
            fn write_and_readback(&mut self,operation:&str,permit:WritePermit<'_>)->Result<String,()> {self.host.write_and_readback(operation,permit)}
        }
        let mut lease=self.lease.clone();
        let mut adapter=Adapter{base:self.clone(),host,committed:None,access,policy};
        let result=execute_fenced_write(policy,scope,&self.snapshot,&mut lease,token,operation,digest,&mut adapter);
        match result {
            WriteOutcome::Written=>match adapter.committed {Some(next)=>*self=next,None=>{self.blocked=true;self.lease.block();return WriteOutcome::Unknown;}},
            WriteOutcome::Unknown=>{self.blocked=true;self.lease.block();},
            WriteOutcome::Denied=>{},
        }
        result
    }
    /// Reconcile an uncertain submitted operation without dispatching a write.
    pub fn reconcile<H:AlbumTaskHost>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,token:&Token,access:&crate::services::RuntimeAccess<'_>,host:&mut H)->WriteOutcome {
        if self.version(term,revision).is_err() || scope.resource!=self.resource || self.lease.check(token).is_err() ||
            authorize_write(policy,scope,&self.snapshot).is_err() || !access.permits_recovery(policy,self) || !host.recheck() {return WriteOutcome::Denied;}
        let (operation,expected)=match self.lease.write() {
            crate::handoff::Write::Submitted {operation,digest,..}=>(operation.clone(),digest.clone()),
            _=>return WriteOutcome::Denied,
        };
        let permit=ReadPermit{task:&self.snapshot.task_id,operation:&operation,digest:&expected,#[cfg(any(test, feature = "experimental-native-vault"))] delivery:false};
        let actual=match host.readback(&operation,permit) {Ok(Some(digest)) if digest==expected=>digest,_=>return WriteOutcome::Unknown};
        // The host serializes revocation with result delivery and checks again after the read.
        if !access.permits_recovery(policy,self) || !host.recheck() || self.lease.check(token).is_err() {return WriteOutcome::Unknown;}
        let mut next=self.clone();
        if next.lease.verified(token,&operation,actual.clone()).is_err() {return WriteOutcome::Denied;}
        next.snapshot.status=Status::Done;next.snapshot.receipt=Some(Receipt{digest:actual});next.snapshot.revision+=1;
        if host.checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return WriteOutcome::Unknown;}
        if !access.permits_recovery(policy,self) || !host.recheck() || self.lease.check(token).is_err() {self.blocked=true;self.lease.block();return WriteOutcome::Unknown;}
        *self=next;WriteOutcome::Written
    }
    /// Pending writes remain pending; switching cannot grant a new permit for them.
    pub fn switch_scheduler<F>(&mut self,policy:&Policy,scope:&Scope,term:u64,revision:u64,name:String,interface_version:u32,checkpoint:F)->Result<Token,TaskError>
    where F:FnOnce(&AlbumTask)->Result<(),()> {
        self.version(term,revision)?;
        if crate::scheduler::built_in(&name,interface_version).is_none() {return Err(TaskError::Denied);}
        if self.snapshot.status==Status::Review {self.authorize_review(policy,scope)?;}
        else if scope.resource!=self.resource || authorize_write(policy,scope,&self.snapshot).is_err() {return Err(TaskError::Denied);}
        let mut next=self.clone();next.lease.switch_scheduler(name).map_err(|_|TaskError::Invalid)?;next.scheduler_version=Some(interface_version);next.snapshot.revision+=1;
        if checkpoint(&next).is_err() {self.blocked=true;self.lease.block();return Err(TaskError::CheckpointFailed);}
        *self=next;Ok(self.lease.token())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope(action:&str)->Scope { Scope{user:"user".into(),device:"device".into(),page:"album".into(),action:action.into(),task:"album".into(),resource:"private-album".into()} }
    struct Context { runtime:crate::services::AlbumRuntime, ticket:crate::services::AlbumTicket }
    impl Context {fn access(&self)->crate::services::RuntimeAccess<'_> {crate::services::RuntimeAccess{runtime:&self.runtime,ticket:&self.ticket}}}
    fn fixture()->(AlbumTask,Policy,Scope,Context) {
        let scope=scope("export.confirm");let mut policy=Policy::default();policy.grant(scope.clone());policy.grant(self::scope("session.rebind"));
        let read=self::scope("album.read");policy.grant(read.clone());let mut runtime=crate::services::AlbumRuntime::new().unwrap();let ticket=runtime.activate("画册",&policy,&read).unwrap();
        let state=Snapshot{task_id:"album".into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:3,view_id:"view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
        let lease=Lease::new("album".into(),"original-first".into(),"round-robin".into()).unwrap();
        (AlbumTask::new(&policy,&scope,state,lease,2,"draft".into()).unwrap(),policy,scope,Context{runtime,ticket})
    }
    #[test]
    fn cover_checkpoint_failure_blocks_and_disabled_runtime_rejects() {
        let (mut album,mut policy,_,mut ctx)=fixture();let cover=scope("cover.select");policy.grant(cover.clone());let token=album.lease().token();
        ctx.runtime.disable();
        assert_eq!(album.select_cover(&policy,&cover,1,3,&token,1,&ctx.access(),|_|panic!("disabled checkpoint")),Err(TaskError::Denied));
        assert_eq!(album.snapshot().cover,2);
        let read=scope("album.read");ctx.ticket=ctx.runtime.activate("画册",&policy,&read).unwrap();
        assert_eq!(album.select_cover(&policy,&cover,1,3,&token,1,&ctx.access(),|_|Err(())),Err(TaskError::CheckpointFailed));
        assert_eq!(album.snapshot().cover,2);
        assert_eq!(album.select_cover(&policy,&cover,1,3,&token,1,&ctx.access(),|_|panic!("blocked checkpoint")),Err(TaskError::Blocked));
    }
    #[test]
    fn agent_handoff_retains_review_and_rejects_old_token() {
        let (mut album,policy,scope,ctx)=fixture();let old=album.lease().token();let mut saved=String::new();
        let current=album.switch_agent(&policy,&scope,1,3,"date-first".into(),1,|s|{saved=serde_json::to_string(s).unwrap();Ok(())}).unwrap();
        let mut restored:AlbumTask=serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.snapshot().cover,2);assert_eq!(restored.progress(),2);assert_eq!(restored.draft(),"draft");
        assert_eq!(restored.resource(),"private-album");assert_eq!(restored.snapshot().status,Status::Review);
        assert_eq!(restored.confirm(&policy,&scope,1,4,&old,&ctx.access(),|_|Ok(())),Err(TaskError::Blocked));
        let rebound=restored.rebind_view(&policy,&self::scope("session.rebind"),1,4,"view-new".into(),|_|Ok(())).unwrap();
        assert_eq!(restored.confirm(&policy,&scope,1,5,&current,&ctx.access(),|_|Ok(())),Err(TaskError::Stale));
        restored.confirm(&policy,&scope,1,5,&rebound,&ctx.access(),|_|Ok(())).unwrap();
        assert_eq!(restored.snapshot().status,Status::Running);assert!(restored.snapshot().confirmed);
        assert_eq!(restored.confirm(&policy,&scope,1,5,&rebound,&ctx.access(),|_|Ok(())),Err(TaskError::Stale));
    }
    #[test]
    fn restored_view_requires_current_identity_and_fresh_checkpoint() {
        let (album,mut policy,_,_ctx)=fixture();let saved=serde_json::to_string(&album).unwrap();
        let mut restored:AlbumTask=serde_json::from_str(&saved).unwrap();let session=scope("session.rebind");
        let mut wrong=session.clone();wrong.user="other".into();policy.grant(wrong.clone());
        assert_eq!(restored.rebind_view(&policy,&wrong,1,3,"new-view".into(),|_|Ok(())),Err(TaskError::Denied));
        assert_eq!(restored.rebind_view(&policy,&session,1,3,"view".into(),|_|Ok(())),Err(TaskError::Denied));
        assert_eq!(restored.rebind_view(&policy,&session,1,3,"new-view".into(),|_|Err(())),Err(TaskError::CheckpointFailed));
        assert_eq!(restored.rebind_view(&policy,&session,1,3,"new-view".into(),|_|Ok(())),Err(TaskError::Blocked));
    }
    #[test]
    fn scheduler_switch_fences_inflight_operation_and_keeps_other_task() {
        let (mut album,mut policy,confirm_scope,ctx)=fixture();
        let old=album.lease.token();album.confirm(&policy,&confirm_scope,1,3,&old,&ctx.access(),|_|Ok(())).unwrap();
        let write_scope=scope("export.write");policy.grant(write_scope.clone());
        let old=album.lease.token();album.lease.submit(&old,"op".into(),"a".repeat(43)).unwrap();
        let (other,_,_,_)=fixture();let other_before=serde_json::to_string(&other).unwrap();
        let mut saved=String::new();
        let current=album.switch_scheduler(&policy,&write_scope,1,4,"priority".into(),1,|s|{saved=serde_json::to_string(s).unwrap();Ok(())}).unwrap();
        let restored:AlbumTask=serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.lease.check_dispatch(&old,"op"),Err(crate::handoff::Error::Stale));
        assert_eq!(restored.lease.check_dispatch(&current,"op"),Err(crate::handoff::Error::Stale));
        assert!(matches!(restored.lease.write(),crate::handoff::Write::Submitted{..}));
        assert_eq!(serde_json::to_string(&other).unwrap(),other_before);
    }
    #[test]
    fn failed_handoff_blocks_the_live_instance() {
        let (mut album,policy,scope,_ctx)=fixture();
        assert_eq!(album.switch_agent(&policy,&scope,1,3,"date-first".into(),1,|_|Err(())),Err(TaskError::CheckpointFailed));
        assert_eq!(album.switch_agent(&policy,&scope,1,3,"original-first".into(),1,|_|Ok(())),Err(TaskError::Blocked));
    }
    #[test]
    fn recovery_never_delivers_receipt_after_revocation() {
        struct Host {valid:bool,revoke_on_read:bool,revoke_on_checkpoint:bool,reads:usize}
        impl AlbumTaskHost for Host {
            fn checkpoint(&mut self,_:&AlbumTask)->Result<(),()>{if self.revoke_on_checkpoint {self.valid=false;}Ok(())}
            fn recheck(&mut self)->bool{self.valid}
            fn write_and_readback(&mut self,_:&str,_:WritePermit<'_>)->Result<String,()>{panic!("recovery must not write")}
            fn readback(&mut self,_:&str,_permit:ReadPermit<'_>)->Result<Option<String>,()>{self.reads+=1;if self.revoke_on_read {self.valid=false;}Ok(Some("a".repeat(43)))}
        }
        for phase in 0..3 {
            let (mut album,mut policy,confirm,mut ctx)=fixture();let token=album.lease.token();
            album.confirm(&policy,&confirm,1,3,&token,&ctx.access(),|_|Ok(())).unwrap();
            let write=scope("export.write");policy.grant(write.clone());
            album.lease.submit(&token,"op".into(),"a".repeat(43)).unwrap();
            assert_eq!(album.reopen_review(&policy,&confirm,1,4,&token,&ctx.access(),|_|Ok(())),Err(TaskError::Denied));
            let recovery=scope("export.reconcile");policy.grant(recovery.clone());ctx.ticket=ctx.runtime.activate_recovery("画册",&policy,&recovery).unwrap();
            let mut host=Host{valid:phase!=0,revoke_on_read:phase==1,revoke_on_checkpoint:phase==2,reads:0};
            assert_eq!(album.reconcile(&policy,&write,1,4,&token,&ctx.access(),&mut host),if phase==0 {WriteOutcome::Denied}else{WriteOutcome::Unknown});
            assert_eq!(host.reads,if phase==0 {0}else{1});assert!(album.snapshot.receipt.is_none());
            assert!(matches!(album.lease.write(),crate::handoff::Write::Submitted{..}));
        }
    }
    #[test]
    fn recovery_uses_current_result_grant_without_reissuing_write() {
        struct Host {reads:usize,checkpoints:usize}
        impl AlbumTaskHost for Host {
            fn checkpoint(&mut self,_:&AlbumTask)->Result<(),()>{self.checkpoints+=1;Ok(())}
            fn recheck(&mut self)->bool{true}
            fn write_and_readback(&mut self,_:&str,_:WritePermit<'_>)->Result<String,()>{panic!("recovery must never write")}
            fn readback(&mut self,op:&str,_permit:ReadPermit<'_>)->Result<Option<String>,()>{assert_eq!(op,"op");self.reads+=1;Ok(Some("a".repeat(43)))}
        }
        let (mut album,mut policy,confirm,mut ctx)=fixture();let token=album.lease.token();
        album.confirm(&policy,&confirm,1,3,&token,&ctx.access(),|_|Ok(())).unwrap();
        let write=scope("export.write");policy.grant(write.clone());album.lease.submit(&token,"op".into(),"a".repeat(43)).unwrap();
        policy.revoke(&scope("album.read"));let recovery=scope("export.reconcile");policy.grant(recovery.clone());
        ctx.ticket=ctx.runtime.activate_recovery("画册",&policy,&recovery).unwrap();
        let mut host=Host{reads:0,checkpoints:0};ctx.runtime.disable();
        assert_eq!(album.reconcile(&policy,&write,1,4,&token,&ctx.access(),&mut host),WriteOutcome::Denied);assert_eq!(host.reads,0);
        let next=ctx.runtime.activate_recovery("紧凑",&policy,&recovery).unwrap();
        assert_eq!(album.reconcile(&policy,&write,1,4,&token,&ctx.access(),&mut host),WriteOutcome::Denied);assert_eq!(host.reads,0);
        ctx.ticket=next;assert!(ctx.runtime.render(&ctx.ticket,&policy,&[b"\x89PNG\r\n\x1a\nfixture"],1).is_err());
        assert_eq!(album.execute(&policy,&write,1,4,&token,"op",&"a".repeat(43),&ctx.access(),&mut host),WriteOutcome::Denied);
        assert_eq!(album.reconcile(&policy,&write,1,4,&token,&ctx.access(),&mut host),WriteOutcome::Written);
        assert_eq!(album.reconcile(&policy,&write,1,5,&token,&ctx.access(),&mut host),WriteOutcome::Denied);
        assert_eq!(host.reads,1);assert_eq!(host.checkpoints,1);
    }
}
