//! Built-in album agents handle bounded task dialogue and source planning.
use serde::{Deserialize,Serialize};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};
use sha2::{Digest,Sha256};
use crate::{handoff::Token,policy::{Policy,Scope},render::{render_ordered,RenderError},services::{AlbumBinding,Capability,Registry,Service},task::AlbumTask,Snapshot};

#[derive(Clone,Copy)]
pub struct Photo<'a> {pub data:&'a [u8],pub captured_at:i64}
#[derive(Clone,Copy)]
pub enum Sort {Original,Date,AgentDefault}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceStamp {digest:String,captured_at:i64}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceScope {user:String,device:String,task:String,resource:String}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlbumPlan {order:Vec<usize>,#[serde(default)] source:Option<SourceScope>,#[serde(default)] stamps:Vec<SourceStamp>}
impl AlbumPlan {
    pub fn original(count:usize)->Option<Self> {if count==0 || count>60 {None} else {Some(Self{order:(0..count).collect(),source:None,stamps:vec![]})}}
    pub fn valid(&self,count:usize)->bool {
        if count==0 || count>60 || self.order.len()!=count || (self.source.is_some() && self.stamps.len()!=count) || (self.source.is_none() && !self.stamps.is_empty()) {return false;}
        let mut seen=vec![false;count];
        for &index in &self.order {if index>=count || seen[index] {return false;}seen[index]=true;}true
    }
    pub fn bound_to(&self,state:&Snapshot)->bool {
        match &self.source {Some(source)=>source.user==state.owner_id && source.device==state.executing_device && source.task==state.task_id,None=>true}
    }
    pub fn order(&self)->&[usize] {&self.order}
    pub(crate) fn bound(&self)->bool {self.source.is_some()}
    pub(crate) fn scope_matches(&self,scope:&Scope)->bool {
        match &self.source {Some(s)=>s.user==scope.user && s.device==scope.device && s.task==scope.task && s.resource==scope.resource,None=>true}
    }
    pub(crate) fn source_allowed(&self,policy:&Policy)->bool {
        match &self.source {Some(source)=>policy.authorize(&Scope{user:source.user.clone(),device:source.device.clone(),task:source.task.clone(),page:"album".into(),action:"album.read".into(),resource:source.resource.clone()}).is_some(),None=>true}
    }
    fn authorized(&self,state:&Snapshot,photos:&[Photo<'_>],policy:&Policy,scope:&Scope)->bool {
        let Some(source)=&self.source else {return false;};
        if photos.iter().try_fold(0usize,|n,p|n.checked_add(p.data.len())).map_or(true,|n|n>6*1024*1024) {return false;}
        self.valid(photos.len()) && self.bound_to(state) && scope.user==source.user && scope.device==source.device && scope.task==source.task &&
            scope.resource==source.resource && scope.page=="album" && scope.action=="album.read" && policy.authorize(scope).is_some() &&
            photos.iter().zip(&self.stamps).all(|(photo,stamp)|photo.captured_at==stamp.captured_at && URL_SAFE_NO_PAD.encode(Sha256::digest(photo.data))==stamp.digest)
    }
    fn render(&self,photos:&[Photo<'_>],cover:usize,binding:&AlbumBinding)->Result<Vec<u8>,RenderError> {
        if !self.valid(photos.len()) || cover==0 || cover>photos.len(){return Err(RenderError::InvalidCover);}
        let originals:Vec<&[u8]>=photos.iter().map(|photo|photo.data).collect();
        render_ordered(&originals,&self.order,cover,binding)
    }
}
pub trait Agent {
    fn id(&self)->&'static str;
    fn prepare(&self,photos:&[Photo<'_>],sort:Sort,policy:&Policy,scope:&Scope)->Option<AlbumPlan>;
    /// Text-only suggestion; confirmation and writes remain explicit host actions.
    fn respond(&self,_task:&AlbumTask,_policy:&Policy,_scope:&Scope,_token:&Token,_message:&str)->Result<String,RenderError> {Err(RenderError::NotAuthorized)}
    /// A replacement must have current read authority and use the persisted source binding and plan.
    fn resume(&self,task:&AlbumTask,photos:&[Photo<'_>],binding:&AlbumBinding,policy:&Policy,scope:&Scope,token:&Token,access:&crate::services::RuntimeAccess<'_>)->Result<Vec<u8>,RenderError> {
        if !access.permits(policy,task,Some(binding)) {return Err(RenderError::NotAuthorized);}
        if !task.session_live() || task.lease().agent()!=self.id() || task.agent_version()!=Some(1) || task.lease().check(token).is_err() || task.snapshot().count as usize!=photos.len() {return Err(RenderError::NotAuthorized);}
        let plan=task.plan().ok_or(RenderError::NotAuthorized)?;
        if !plan.authorized(task.snapshot(),photos,policy,scope) {return Err(RenderError::NotAuthorized);}
        plan.render(photos,task.snapshot().cover as usize,binding)
    }
}
fn dialogue(task:&AlbumTask,policy:&Policy,scope:&Scope,token:&Token,id:&str,message:&str,recap:bool)->Result<String,RenderError> {
    let state=task.snapshot();
    if message.trim().is_empty() || message.len()>4096 || !task.session_live() || task.lease().agent()!=id || task.agent_version()!=Some(1) ||
        task.lease().check(token).is_err() || state.status!=crate::Status::Review || state.confirmed ||
        scope.user!=state.owner_id || scope.device!=state.executing_device || scope.task!=state.task_id ||
        scope.page!="album" || scope.action!="export.confirm" || scope.resource!=task.resource() ||
        policy.authorize(scope).is_none() || task.plan().map_or(true,|plan|!plan.bound() || !plan.source_allowed(policy)) {return Err(RenderError::NotAuthorized);}
    let answer=if message.contains("封面") {format!("当前封面是第 {} 张。",state.cover)}
        else if message.contains("草稿") {format!("草稿：{}",task.draft())}
        else if message.contains("进度") {format!("已准备 {} / {} 张。",task.progress(),state.count)}
        else if message.contains("确认") || message.contains("导出") {"相册仍待你确认；这条回复不会导出。".into()}
        else {"可以问我封面、草稿、进度或确认步骤。".into()};
    if recap {Ok(format!("交接核对：第 {} 张封面，{} / {} 张，草稿：{}；待确认。{}",state.cover,task.progress(),state.count,task.draft(),answer))}
    else {Ok(format!("{} 请确认后再导出。",answer))}
}
fn prepare(photos:&[Photo<'_>],sort:Sort,date_default:bool,policy:&Policy,scope:&Scope)->Option<AlbumPlan> {
    if scope.user.is_empty() || scope.device.is_empty() || scope.task.is_empty() || scope.resource.is_empty() || scope.user.len()>256 || scope.device.len()>256 || scope.task.len()>256 || scope.resource.len()>512 || scope.page!="album" || scope.action!="album.read" || policy.authorize(scope).is_none() {return None;}
    if photos.iter().try_fold(0usize,|n,p|n.checked_add(p.data.len())).map_or(true,|n|n>6*1024*1024) {return None;}
    let mut plan=AlbumPlan::original(photos.len())?;
    plan.source=Some(SourceScope{user:scope.user.clone(),device:scope.device.clone(),task:scope.task.clone(),resource:scope.resource.clone()});
    plan.stamps=photos.iter().map(|p|SourceStamp{digest:URL_SAFE_NO_PAD.encode(Sha256::digest(p.data)),captured_at:p.captured_at}).collect();
    if matches!(sort,Sort::Date) || matches!(sort,Sort::AgentDefault) && date_default {plan.order.sort_by_key(|&i|(photos[i].captured_at,i));}
    Some(plan)
}
struct OriginalFirst;
impl Agent for OriginalFirst {
    fn id(&self)->&'static str {"original-first"}
    fn prepare(&self,photos:&[Photo<'_>],sort:Sort,policy:&Policy,scope:&Scope)->Option<AlbumPlan> {prepare(photos,sort,false,policy,scope)}
    fn respond(&self,task:&AlbumTask,policy:&Policy,scope:&Scope,token:&Token,message:&str)->Result<String,RenderError> {dialogue(task,policy,scope,token,self.id(),message,false)}
}
struct DateFirst;
impl Agent for DateFirst {
    fn id(&self)->&'static str {"date-first"}
    fn prepare(&self,photos:&[Photo<'_>],sort:Sort,policy:&Policy,scope:&Scope)->Option<AlbumPlan> {prepare(photos,sort,true,policy,scope)}
    fn respond(&self,task:&AlbumTask,policy:&Policy,scope:&Scope,token:&Token,message:&str)->Result<String,RenderError> {dialogue(task,policy,scope,token,self.id(),message,true)}
}
pub fn built_in(package:&str,version:u32)->Option<Box<dyn Agent>> {
    let capability=Capability{name:"album.agent".into(),version:1};let mut registry=Registry::default();
    for name in ["original-first","date-first"] {registry.register(Service{package:name.into(),capability:capability.clone(),required:vec![],optional:vec![]}).ok()?;}
    let requested=Capability{name:capability.name.clone(),version};
    registry.resolve(&requested,&std::collections::HashMap::from([(requested.clone(),package.to_owned())])).ok()?;
    match package {"original-first"=>Some(Box::new(OriginalFirst)),"date-first"=>Some(Box::new(DateFirst)),_=>None}
}
