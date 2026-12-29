//! Trusted-host lifecycle for a built-in album exporter and its declared dependencies.
use std::collections::{HashMap,HashSet};
use crate::{policy::{Policy,Scope},render::RenderError,services::{album_exporter,AlbumRuntime,AlbumTicket,Capability,Registry,ResolveError}};

#[derive(Clone,Debug,PartialEq,Eq)]
pub enum RemoteObservation {Unknown,Offline,Online}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct RemoteDependency {pub device:String,pub capability:Capability,pub observed:RemoteObservation}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum State {Inactive,WaitingLocal(Capability),Cycle(Capability),WaitingRemote(RemoteDependency),Denied,Running}

/// The host serializes refresh, policy changes and execution under its task lock.
pub struct AlbumLifecycle {package:String,capability:Capability,remote:Vec<RemoteDependency>,runtime:AlbumRuntime,ticket:Option<AlbumTicket>,state:State,starts:u64}
impl AlbumLifecycle {
    pub fn new(package:&str,capability:Capability,remote:Vec<RemoteDependency>)->Option<Self> {
        let binding=album_exporter(package)?;
        if capability.name!="album.export" || capability.version!=binding.interface_version || remote.iter().any(|r|r.device.is_empty() || r.capability.name.is_empty() || r.capability.version==0) {return None;}
        Some(Self{package:package.into(),capability,remote,runtime:AlbumRuntime::new()?,ticket:None,state:State::Inactive,starts:0})
    }
    pub fn state(&self)->&State {&self.state}
    pub fn starts(&self)->u64 {self.starts}
    pub fn observe_remote(&mut self,device:&str,capability:&Capability,observed:RemoteObservation)->bool {
        let Some(dep)=self.remote.iter_mut().find(|d|d.device==device && &d.capability==capability) else {return false;};dep.observed=observed;true
    }
    fn stop(&mut self,state:State) {self.runtime.disable();self.ticket=None;self.state=state;}
    /// `active` is a trusted host observation, not an authorization grant.
    /// Remote declarations remain waiting even if online until a real transport exists.
    pub fn refresh(&mut self,registry:&Registry,bindings:&HashMap<Capability,String>,active:&HashSet<Capability>,policy:&Policy,scope:&Scope)->&State {
        if bindings.get(&self.capability)!=Some(&self.package) {self.stop(State::WaitingLocal(self.capability.clone()));return &self.state;}
        let resolved=match registry.resolve(&self.capability,bindings) {
            Ok(services)=>services,
            Err(ResolveError::Missing(cap))=>{self.stop(State::WaitingLocal(cap));return &self.state;},
            Err(ResolveError::Cycle(cap))=>{self.stop(State::Cycle(cap));return &self.state;},
            Err(ResolveError::Duplicate)=>{self.stop(State::Denied);return &self.state;},
        };
        if let Some(dep)=resolved.iter().map(|s|&s.capability).find(|c|**c!=self.capability && !active.contains(*c)) {
            self.stop(State::WaitingLocal(dep.clone()));return &self.state;
        }
        if let Some(dep)=self.remote.first().cloned() {self.stop(State::WaitingRemote(dep));return &self.state;}
        if self.ticket.as_ref().is_some_and(|t|self.runtime.current_scope(t,policy,scope)) {self.state=State::Running;return &self.state;}
        let Some(starts)=self.starts.checked_add(1) else {self.stop(State::Denied);return &self.state;};
        match self.runtime.activate(&self.package,policy,scope) {
            Some(ticket)=>{self.ticket=Some(ticket);self.starts=starts;self.state=State::Running;},
            None=>self.stop(State::Denied),
        }
        &self.state
    }
    pub fn render(&self,policy:&Policy,photos:&[&[u8]],cover:usize)->Result<Vec<u8>,RenderError> {
        let ticket=self.ticket.as_ref().ok_or(RenderError::NotAuthorized)?;self.runtime.render(ticket,policy,photos,cover)
    }
}

#[cfg(test)]
mod tests {
    use super::*;use crate::services::Service;
    fn cap(name:&str)->Capability {Capability{name:name.into(),version:1}}
    fn svc(package:&str,name:&str,required:Vec<Capability>,optional:Vec<Capability>)->Service {Service{package:package.into(),capability:cap(name),required,optional}}
    fn scope()->Scope {Scope{user:"u".into(),device:"phone".into(),page:"album".into(),action:"album.read".into(),task:"task".into(),resource:"fixture".into()}}
    #[test]
    fn dependency_recovery_registers_once_and_stop_revokes_execution() {
        let mut registry=Registry::default();registry.register(svc("画册","album.export",vec![cap("test.auth")],vec![cap("optional")])).unwrap();
        let bindings=HashMap::from([(cap("album.export"),"画册".into()),(cap("test.auth"),"test".into())]);
        let mut policy=Policy::default();let scope=scope();policy.grant(scope.clone());let mut active=HashSet::new();
        let mut lifecycle=AlbumLifecycle::new("画册",cap("album.export"),vec![]).unwrap();
        assert_eq!(lifecycle.refresh(&registry,&bindings,&active,&policy,&scope),&State::WaitingLocal(cap("test.auth")));
        registry.register(svc("test","test.auth",vec![],vec![])).unwrap();
        assert_eq!(lifecycle.refresh(&registry,&bindings,&active,&policy,&scope),&State::WaitingLocal(cap("test.auth")));
        active.insert(cap("test.auth"));assert_eq!(lifecycle.refresh(&registry,&bindings,&active,&policy,&scope),&State::Running);
        let png=b"\x89PNG\r\n\x1a\nfixture";assert!(std::str::from_utf8(&lifecycle.render(&policy,&[png],1).unwrap()).unwrap().contains("<figcaption>"));
        assert_eq!(lifecycle.refresh(&registry,&bindings,&active,&policy,&scope),&State::Running);assert_eq!(lifecycle.starts(),1);
        registry.register(svc("optional-provider","optional",vec![],vec![])).unwrap();
        assert!(registry.unregister("optional-provider",&cap("optional")));
        assert_eq!(lifecycle.refresh(&registry,&bindings,&active,&policy,&scope),&State::Running);assert_eq!(lifecycle.starts(),1);
        active.remove(&cap("test.auth"));assert_eq!(lifecycle.refresh(&registry,&bindings,&active,&policy,&scope),&State::WaitingLocal(cap("test.auth")));
        assert_eq!(lifecycle.render(&policy,&[png],1),Err(RenderError::NotAuthorized));
        active.insert(cap("test.auth"));assert_eq!(lifecycle.refresh(&registry,&bindings,&active,&policy,&scope),&State::Running);
        assert_eq!(lifecycle.starts(),2);assert_eq!(lifecycle.refresh(&registry,&bindings,&active,&policy,&scope),&State::Running);assert_eq!(lifecycle.starts(),2);
        policy.revoke(&scope);assert_eq!(lifecycle.refresh(&registry,&bindings,&active,&policy,&scope),&State::Denied);assert!(lifecycle.render(&policy,&[png],1).is_err());
    }
    #[test]
    fn remote_wait_and_cycle_do_not_block_independent_builtin() {
        let mut broken=Registry::default();broken.register(svc("画册","album.export",vec![cap("cycle")],vec![])).unwrap();
        broken.register(svc("test","cycle",vec![cap("album.export")],vec![])).unwrap();
        let bindings=HashMap::from([(cap("album.export"),"画册".into()),(cap("cycle"),"test".into())]);
        let scope=scope();let mut policy=Policy::default();policy.grant(scope.clone());let active=HashSet::new();
        let mut cyclic=AlbumLifecycle::new("画册",cap("album.export"),vec![]).unwrap();
        assert_eq!(cyclic.refresh(&broken,&bindings,&active,&policy,&scope),&State::Cycle(cap("album.export")));
        let mut independent=Registry::default();independent.register(svc("紧凑","album.export",vec![],vec![cap("optional")])).unwrap();
        let compact=HashMap::from([(cap("album.export"),"紧凑".into())]);let mut good=AlbumLifecycle::new("紧凑",cap("album.export"),vec![]).unwrap();
        assert_eq!(good.refresh(&independent,&compact,&active,&policy,&scope),&State::Running);
        let dep=RemoteDependency{device:"mac".into(),capability:cap("album.export"),observed:RemoteObservation::Unknown};
        let mut remote=AlbumLifecycle::new("紧凑",cap("album.export"),vec![dep.clone()]).unwrap();
        assert_eq!(remote.refresh(&independent,&compact,&active,&policy,&scope),&State::WaitingRemote(dep.clone()));
        assert!(remote.observe_remote("mac",&cap("album.export"),RemoteObservation::Online));
        let mut online=dep;online.observed=RemoteObservation::Online;
        assert_eq!(remote.refresh(&independent,&compact,&active,&policy,&scope),&State::WaitingRemote(online));
        assert_eq!(remote.starts(),0);assert!(remote.render(&policy,&[b"\x89PNG\r\n\x1a\nfixture"],1).is_err());
        assert!(std::str::from_utf8(&good.render(&policy,&[b"\x89PNG\r\n\x1a\nfixture"],1).unwrap()).unwrap().contains("<small>"));
    }
}
