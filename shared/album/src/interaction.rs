//! Built-in interaction handoff. A trusted host serializes events, policy and device stops.
use std::collections::{HashMap,HashSet};
use crate::{policy::{Permit,Policy,Scope},services::{Capability,Registry,Service}};

fn built_in(name:&str,version:u32)->bool {
    let cap=Capability{name:"interaction.dialogue".into(),version:1};let mut registry=Registry::default();
    for package in ["direct","guided"] {registry.register(Service{package:package.into(),capability:cap.clone(),required:vec![],optional:vec![]}).expect("distinct built-ins");}
    let requested=Capability{name:cap.name,version};
    registry.resolve(&requested,&HashMap::from([(requested.clone(),name.to_owned())])).is_ok()
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Ticket {instance:u64,generation:u64}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct StopTicket {instance:u64,generation:u64}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct ResourceTicket {instance:u64,generation:u64,sequence:u64,capture:bool}
#[derive(Debug,PartialEq,Eq)]
pub enum Error {Denied,Stale,Busy,Invalid,Duplicate}
#[derive(Debug,PartialEq,Eq)]
pub enum Transition {Active(Ticket),Waiting{stop:StopTicket,capture:bool,playback:bool},Stopped}

/// This object models authority and synthetic events, not operating-system audio.
/// Host stop acknowledgements must identify this stop request and follow actual device stop.
pub struct Interaction {
    instance:u64,generation:u64,scope:Scope,permit:Permit,active:Option<String>,pending:Option<String>,
    capture:Option<u64>,playback:Option<u64>,sequence:u64,waiting:Option<StopTicket>,seen:HashSet<String>,played:HashSet<String>,
}
impl Interaction {
    pub fn new(policy:&Policy,scope:Scope,package:&str,version:u32)->Result<(Self,Ticket),Error> {
        if scope.page!="interaction" || scope.action!="interaction.use" || [&scope.user,&scope.device,&scope.task,&scope.resource].iter().any(|s|s.is_empty()) || !built_in(package,version) {return Err(Error::Invalid);}
        let permit=policy.authorize(&scope).ok_or(Error::Denied)?;
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
        let instance=NEXT.try_update(std::sync::atomic::Ordering::Relaxed,std::sync::atomic::Ordering::Relaxed,|n|n.checked_add(1)).map_err(|_|Error::Invalid)?;
        let current=Ticket{instance,generation:1};
        Ok((Self{instance,generation:1,scope,permit,active:Some(package.into()),pending:None,capture:None,playback:None,sequence:0,waiting:None,seen:HashSet::new(),played:HashSet::new()},current))
    }
    fn check(&self,policy:&Policy,ticket:&Ticket)->Result<(),Error> {
        if !policy.current(&self.permit,&self.scope) {return Err(Error::Denied);}
        if self.active.is_none() || ticket.instance!=self.instance || ticket.generation!=self.generation {return Err(Error::Stale);}Ok(())
    }
    fn ticket(&self)->Ticket {Ticket{instance:self.instance,generation:self.generation}}
    fn transition(&self)->Transition {
        if let Some(stop)=&self.waiting {Transition::Waiting{stop:stop.clone(),capture:self.capture.is_some(),playback:self.playback.is_some()}}
        else if self.active.is_some() {Transition::Active(self.ticket())} else {Transition::Stopped}
    }
    pub fn status(&self,policy:&Policy)->Result<Transition,Error> {
        if self.active.is_some() && !policy.current(&self.permit,&self.scope) {return Err(Error::Denied);}
        Ok(self.transition())
    }
    fn resource(&mut self,capture:bool)->Result<ResourceTicket,Error> {
        self.sequence=self.sequence.checked_add(1).ok_or(Error::Invalid)?;
        if capture {self.capture=Some(self.sequence);} else {self.playback=Some(self.sequence);}
        Ok(ResourceTicket{instance:self.instance,generation:self.generation,sequence:self.sequence,capture})
    }
    pub fn begin_capture(&mut self,policy:&Policy,ticket:&Ticket)->Result<ResourceTicket,Error> {
        self.check(policy,ticket)?;if self.capture.is_some() {return Err(Error::Busy);}self.resource(true)
    }
    /// Each synthetic event can be consumed only once, including across a replacement.
    pub fn receive(&mut self,policy:&Policy,ticket:&Ticket,capture:&ResourceTicket,id:&str,text:&str)->Result<String,Error> {
        self.check(policy,ticket)?;
        if !capture.capture || capture.instance!=self.instance || capture.generation!=self.generation || self.capture!=Some(capture.sequence) {return Err(Error::Stale);}
        if id.is_empty() || id.len()>256 || text.is_empty() || text.len()>4096 || self.seen.len()>=4096 {return Err(Error::Invalid);}
        if !self.seen.insert(id.into()) {return Err(Error::Duplicate);}
        Ok(match self.active.as_deref() {Some("direct")=>text.to_owned(),Some("guided")=>format!("已收到：{text}"),_=>return Err(Error::Denied)})
    }
    pub fn begin_playback(&mut self,policy:&Policy,ticket:&Ticket,id:&str)->Result<ResourceTicket,Error> {
        self.check(policy,ticket)?;if self.playback.is_some() {return Err(Error::Busy);}
        if id.is_empty() || id.len()>256 || self.played.len()>=4096 {return Err(Error::Invalid);}
        if self.played.contains(id) {return Err(Error::Duplicate);}
        let resource=self.resource(false)?;self.played.insert(id.into());Ok(resource)
    }
    /// A completion can release a device even when its permission has expired.
    pub fn complete(&mut self,ticket:&ResourceTicket)->Result<(),Error> {
        if self.active.is_none() || ticket.instance!=self.instance || ticket.generation!=self.generation {return Err(Error::Stale);}
        let current=if ticket.capture {&mut self.capture} else {&mut self.playback};
        if *current!=Some(ticket.sequence) {return Err(Error::Stale);}*current=None;Ok(())
    }
    /// Once requested, old callbacks are fenced immediately; activation waits for stops.
    pub fn switch(&mut self,policy:&Policy,ticket:&Ticket,package:&str,version:u32)->Result<Transition,Error> {
        self.check(policy,ticket)?;if !built_in(package,version) {return Err(Error::Invalid);}
        self.generation=self.generation.checked_add(1).ok_or(Error::Invalid)?;self.active=None;self.pending=Some(package.into());
        if self.capture.is_some() || self.playback.is_some() {self.waiting=Some(StopTicket{instance:self.instance,generation:self.generation});}
        else {self.active=self.pending.take();}
        Ok(self.transition())
    }
    /// Stop is unconditional, including while a replacement is waiting or a grant is revoked.
    pub fn stop(&mut self)->Transition {
        self.pending=None;self.active=None;
        if self.waiting.is_none() && (self.capture.is_some() || self.playback.is_some()) {
            self.generation=self.generation.saturating_add(1);self.waiting=Some(StopTicket{instance:self.instance,generation:self.generation});
        }
        self.transition()
    }
    /// Revoke first, then ask the host to stop all active devices; neither needs a live ticket.
    pub fn revoke(&mut self,policy:&mut Policy)->Transition {policy.revoke(&self.scope);self.stop()}
    /// Acknowledgements are accepted even after revocation, but never start a replacement then.
    pub fn acknowledge_stop(&mut self,policy:&Policy,stop:&StopTicket,capture:bool,playback:bool)->Result<Transition,Error> {
        if self.waiting.as_ref()!=Some(stop) {return Err(Error::Stale);}
        if capture {self.capture=None;}if playback {self.playback=None;}
        if self.capture.is_none() && self.playback.is_none() {
            self.waiting=None;
            if policy.current(&self.permit,&self.scope) {self.active=self.pending.take();} else {self.pending=None;}
        }
        Ok(self.transition())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(Policy,Scope,Interaction,Ticket) {
        let scope=Scope{user:"synthetic".into(),device:"test".into(),page:"interaction".into(),action:"interaction.use".into(),task:"session".into(),resource:"synthetic-audio".into()};
        let mut policy=Policy::default();policy.grant(scope.clone());let (runtime,ticket)=Interaction::new(&policy,scope.clone(),"direct",1).unwrap();(policy,scope,runtime,ticket)
    }
    #[test]
    fn switch_waits_for_both_stops_fences_old_and_never_replays() {
        let (policy,_,mut session,old)=fixture();let old_capture=session.begin_capture(&policy,&old).unwrap();session.begin_playback(&policy,&old,"sound-1").unwrap();
        assert_eq!(session.receive(&policy,&old,&old_capture,"input-1","hello").unwrap(),"hello");assert_eq!(session.begin_capture(&policy,&old),Err(Error::Busy));assert_eq!(session.begin_playback(&policy,&old,"sound-2"),Err(Error::Busy));
        let Transition::Waiting{stop,capture:true,playback:true}=session.switch(&policy,&old,"guided",1).unwrap() else {panic!("expected stop conditions")};
        assert_eq!(session.receive(&policy,&old,&old_capture,"late","old"),Err(Error::Stale));assert_eq!(session.begin_playback(&policy,&old,"sound-1"),Err(Error::Stale));
        assert!(matches!(session.acknowledge_stop(&policy,&stop,true,false),Ok(Transition::Waiting{capture:false,playback:true,..})));
        let Transition::Active(current)=session.acknowledge_stop(&policy,&stop,false,true).unwrap() else {panic!("expected activation")};
        assert_eq!(session.acknowledge_stop(&policy,&stop,true,true),Err(Error::Stale));let capture=session.begin_capture(&policy,&current).unwrap();
        assert_eq!(session.receive(&policy,&current,&capture,"input-1","hello"),Err(Error::Duplicate));assert_eq!(session.receive(&policy,&current,&capture,"input-2","hello").unwrap(),"已收到：hello");
        assert_eq!(session.begin_playback(&policy,&current,"sound-1"),Err(Error::Duplicate));let playback=session.begin_playback(&policy,&current,"sound-2").unwrap();session.complete(&capture).unwrap();session.complete(&playback).unwrap();
        let next=session.begin_playback(&policy,&current,"sound-3").unwrap();assert_eq!(session.complete(&playback),Err(Error::Stale));assert_eq!(session.begin_playback(&policy,&current,"sound-4"),Err(Error::Busy));session.complete(&next).unwrap();
        let next_capture=session.begin_capture(&policy,&current).unwrap();assert_eq!(session.receive(&policy,&current,&capture,"late","old"),Err(Error::Stale));session.complete(&next_capture).unwrap();
    }
    #[test]
    fn revoke_and_stop_cancel_pending_without_authority() {
        let (mut policy,scope,mut session,old)=fixture();let old_capture=session.begin_capture(&policy,&old).unwrap();
        let Transition::Waiting{stop,..}=session.switch(&policy,&old,"guided",1).unwrap() else {panic!()};
        assert!(matches!(session.revoke(&mut policy),Transition::Waiting{capture:true,..}));
        assert_eq!(session.receive(&policy,&old,&old_capture,"late","hello"),Err(Error::Denied));
        assert_eq!(session.acknowledge_stop(&policy,&stop,true,false),Ok(Transition::Stopped));
        policy.grant(scope);assert_eq!(session.begin_capture(&policy,&old),Err(Error::Denied));assert_eq!(session.stop(),Transition::Stopped);
    }
    #[test]
    fn immediate_switch_validates_version_and_stop_cancels_pending() {
        let (policy,_,mut session,old)=fixture();assert_eq!(session.switch(&policy,&old,"guided",2),Err(Error::Invalid));
        let Transition::Active(current)=session.switch(&policy,&old,"guided",1).unwrap() else {panic!()};
        session.begin_capture(&policy,&current).unwrap();let Transition::Waiting{stop,..}=session.switch(&policy,&current,"direct",1).unwrap() else {panic!()};
        assert!(matches!(session.stop(),Transition::Waiting{..}));assert_eq!(session.acknowledge_stop(&policy,&stop,true,false),Ok(Transition::Stopped));
        assert_eq!(session.begin_capture(&policy,&current),Err(Error::Stale));
    }
    #[test]
    fn external_revocation_and_regrant_cannot_resurrect_pending_switch() {
        let (mut policy,scope,mut session,old)=fixture();session.begin_playback(&policy,&old,"sound").unwrap();
        let Transition::Waiting{stop,..}=session.switch(&policy,&old,"guided",1).unwrap() else {panic!()};
        policy.revoke(&scope);policy.grant(scope);
        assert_eq!(session.acknowledge_stop(&policy,&stop,false,true),Ok(Transition::Stopped));
        assert_eq!(session.begin_playback(&policy,&old,"new"),Err(Error::Denied));assert_eq!(session.stop(),Transition::Stopped);
    }
}
