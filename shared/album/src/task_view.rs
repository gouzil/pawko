//! Scoped, read-only task summaries for a trusted native host.
use crate::{policy::{Permit,Policy,Scope},session::{Authority,Evidence,Session},Status};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Access {Locked,Denied,Unavailable}
#[derive(Clone,Debug,PartialEq,Eq)]
#[cfg_attr(any(test, feature="experimental-native-vault"),derive(serde::Serialize,serde::Deserialize),serde(deny_unknown_fields))]
pub struct Summary {pub task_id:String,pub term:u64,pub revision:u64,pub status:Status,pub progress:u32,pub cover:u32,pub count:u32}
#[derive(Debug,PartialEq,Eq)]
pub enum ResultView {Locked,Denied,Unavailable,Empty,Present(Summary)}
impl From<Access> for ResultView {
    fn from(value:Access)->Self {match value {Access::Locked=>Self::Locked,Access::Denied=>Self::Denied,Access::Unavailable=>Self::Unavailable}}
}
/// Only a current bound view can create this call-scoped permit.
/// ```compile_fail
/// use pawko_album::task_view::ReadPermit;
/// let _ = ReadPermit { scope: todo!(), version: 1 };
/// ```
pub struct ReadPermit<'a> {scope:&'a Scope,version:u64}
impl ReadPermit<'_> {
    pub fn matches(&self,scope:&Scope,version:u64)->bool {self.scope==scope && self.version==version}
}
/// The native host independently authenticates the unlocked session, grant and
/// rollback-resistant version; no page supplies this authority or storage callback.
pub trait Host {
    fn current_scope(&mut self)->Result<Scope,Access>;
    fn evidence(&mut self,scope:&Scope)->Result<Evidence,Access>;
    /// None means authenticated complete metadata proves absence; missing index is an error.
    fn read(&mut self,permit:ReadPermit<'_>)->Result<StoredTask,()>;
}
/// Only trusted host storage supplies the authenticated checkpoint version.
pub struct StoredTask {pub checkpoint_version:u64,pub task:Option<StoredSummary>}
/// Authenticated metadata-only projection; it contains no draft, file or transcript body.
#[derive(Clone)]
pub struct StoredSummary {pub owner:String,pub device:String,pub resource:String,pub summary:Summary}
struct One(Evidence);
impl Authority for One {fn current(&mut self,_:&Scope)->Option<Evidence> {Some(self.0.clone())}}
fn evidence<H:Host>(host:&mut H,scope:&Scope)->Result<Evidence,Access> {
    let e=host.evidence(scope)?;
    if &e.scope!=scope {return Err(Access::Denied);}
    if e.checkpoint_version==0 || e.trusted_version==0 || e.checkpoint_version!=e.trusted_version {return Err(Access::Unavailable);}
    Ok(e)
}
/// The host serializes lock, revocation, storage and delivery under its native session lock.
pub struct View {scope:Scope,permit:Permit,session:Session,version:u64}
impl View {
    pub fn bind<H:Host>(policy:&Policy,host:&mut H)->Result<Self,Access> {
        let scope=host.current_scope()?;
        if scope.page!="task" || scope.action!="task.read" || [&scope.user,&scope.device,&scope.task,&scope.resource].iter().any(|s|s.is_empty() || s.len()>256) {return Err(Access::Denied);}
        let permit=policy.authorize(&scope).ok_or(Access::Denied)?;let e=evidence(host,&scope)?;
        let version=e.checkpoint_version;
        let session=Session::bind(&mut One(e),&scope).map_err(|_|Access::Denied)?;
        Ok(Self{scope,permit,session,version})
    }
    fn check<H:Host>(&self,policy:&Policy,host:&mut H)->Result<(),Access> {
        let current=host.current_scope()?;
        if current!=self.scope || !policy.current(&self.permit,&self.scope) {return Err(Access::Denied);}
        let e=evidence(host,&self.scope)?;
        self.session.recheck(&mut One(e),&self.scope).map_err(|_|Access::Denied)
    }
    pub fn read<H:Host>(&self,policy:&Policy,host:&mut H)->ResultView {
        if let Err(e)=self.check(policy,host) {return e.into();}
        let result=host.read(ReadPermit{scope:&self.scope,version:self.version});
        if let Err(e)=self.check(policy,host) {return e.into();}
        let stored=match result {Ok(value) if value.checkpoint_version==self.version=>value,_=>return ResultView::Unavailable};
        let task=match stored.task {None=>return ResultView::Empty,Some(task)=>task};let summary=task.summary;
        if summary.task_id!=self.scope.task || task.owner!=self.scope.user || task.device!=self.scope.device || task.resource!=self.scope.resource ||
            summary.term==0 || summary.revision>9_007_199_254_740_991 || summary.count==0 || summary.count>60 || summary.cover==0 || summary.cover>summary.count || summary.progress>summary.count {return ResultView::Unavailable;}
        ResultView::Present(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;use crate::{handoff::Lease,task::AlbumTask,Snapshot};
    #[derive(Clone,Copy)] enum During {None,Lock,Revoke,Identity,Version}
    struct Fixture {scope:Scope,evidence:Evidence,gate:Option<Access>,task:Option<StoredSummary>,version:u64,fail:bool,during:During,reads:usize}
    impl Host for Fixture {
        fn current_scope(&mut self)->Result<Scope,Access> {self.gate.map_or_else(||Ok(self.scope.clone()),Err)}
        fn evidence(&mut self,_:&Scope)->Result<Evidence,Access> {self.gate.map_or_else(||Ok(self.evidence.clone()),Err)}
        fn read(&mut self,permit:ReadPermit<'_>)->Result<StoredTask,()> {
            assert!(permit.matches(&self.scope,self.evidence.checkpoint_version));self.reads+=1;
            if self.fail {return Err(());}
            let result=StoredTask{checkpoint_version:self.version,task:self.task.clone()};
            match self.during {During::None=>{},During::Lock=>self.gate=Some(Access::Locked),During::Revoke=>self.evidence.grant_generation+=1,During::Identity=>self.scope.user="another".into(),During::Version=>self.evidence.checkpoint_version+=1}
            Ok(result)
        }
    }
    fn fixture()->(Policy,Fixture) {
        let scope=Scope{user:"fixture-user".into(),device:"fixture-device".into(),page:"task".into(),action:"task.read".into(),task:"fixture-task".into(),resource:"fixture-resource".into()};
        let mut policy=Policy::default();policy.grant(scope.clone());
        let mut album_scope=scope.clone();album_scope.page="album".into();album_scope.action="export.confirm".into();policy.grant(album_scope.clone());
        let state=Snapshot{task_id:scope.task.clone(),owner_id:scope.user.clone(),executing_device:scope.device.clone(),term:1,revision:3,view_id:"fixture-view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
        let lease=Lease::new(scope.task.clone(),"original-first".into(),"round-robin".into()).unwrap();
        let task=AlbumTask::new(&policy,&album_scope,state,lease,2,"private draft never returned".into()).unwrap();
        let snapshot=task.snapshot();let projection=StoredSummary{owner:snapshot.owner_id.clone(),device:snapshot.executing_device.clone(),resource:task.resource().into(),summary:Summary{task_id:snapshot.task_id.clone(),term:snapshot.term,revision:snapshot.revision,status:snapshot.status.clone(),progress:task.progress(),cover:snapshot.cover,count:snapshot.count}};
        let e=Evidence{scope:scope.clone(),session_id:"session".into(),grant_id:"grant".into(),grant_source:"fixture".into(),grant_generation:1,expires_at:20,now:10,checkpoint_version:7,trusted_version:7};
        (policy,Fixture{scope,evidence:e,gate:None,task:Some(projection),version:7,fail:false,during:During::None,reads:0})
    }
    #[test]
    fn three_views_share_only_authorized_summary() {
        let (policy,mut host)=fixture();let a=View::bind(&policy,&mut host).unwrap();let b=View::bind(&policy,&mut host).unwrap();let c=View::bind(&policy,&mut host).unwrap();
        let expected=ResultView::Present(Summary{task_id:"fixture-task".into(),term:1,revision:3,status:Status::Review,progress:2,cover:2,count:2});
        assert_eq!(a.read(&policy,&mut host),expected);assert_eq!(b.read(&policy,&mut host),expected);assert_eq!(c.read(&policy,&mut host),expected);assert_eq!(host.reads,3);
    }
    #[test]
    fn lock_identity_and_revocation_reject_old_view_before_and_after_read() {
        for during in [During::Lock,During::Revoke,During::Identity,During::Version] {
            let (mut policy,mut host)=fixture();let view=View::bind(&policy,&mut host).unwrap();host.during=during;
            let result=view.read(&policy,&mut host);
            assert_eq!(result,match during {During::Lock=>ResultView::Locked,During::Version=>ResultView::Unavailable,_=>ResultView::Denied});
            assert_eq!(host.reads,1);assert!(!matches!(view.read(&policy,&mut host),ResultView::Present(_)));assert_eq!(host.reads,1);
            policy.revoke(&host.scope);
        }
        let (mut policy,mut host)=fixture();let view=View::bind(&policy,&mut host).unwrap();policy.revoke(&host.scope);policy.grant(host.scope.clone());
        assert_eq!(view.read(&policy,&mut host),ResultView::Denied);assert_eq!(host.reads,0);
    }
    #[test]
    fn empty_unavailable_denied_and_locked_are_distinct() {
        let (mut policy,mut host)=fixture();let view=View::bind(&policy,&mut host).unwrap();
        host.task.as_mut().unwrap().owner="another".into();assert_eq!(view.read(&policy,&mut host),ResultView::Unavailable);
        host.task=None;assert_eq!(view.read(&policy,&mut host),ResultView::Empty);
        host.fail=true;assert_eq!(view.read(&policy,&mut host),ResultView::Unavailable);host.fail=false;
        host.version=6;assert_eq!(view.read(&policy,&mut host),ResultView::Unavailable);
        host.gate=Some(Access::Locked);assert_eq!(view.read(&policy,&mut host),ResultView::Locked);assert!(matches!(View::bind(&policy,&mut host),Err(Access::Locked)));
        host.gate=Some(Access::Unavailable);assert!(matches!(View::bind(&policy,&mut host),Err(Access::Unavailable)));
        host.gate=Some(Access::Denied);assert!(matches!(View::bind(&policy,&mut host),Err(Access::Denied)));
        host.gate=None;host.evidence.now=20;assert!(matches!(View::bind(&policy,&mut host),Err(Access::Denied)));host.evidence.now=10;
        policy.revoke(&host.scope);assert!(matches!(View::bind(&policy,&mut host),Err(Access::Denied)));
    }
}
