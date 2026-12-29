//! Built-in interaction handoff. A trusted host serializes events, policy and device stops.
use std::{collections::HashMap,io::Read};
use crate::{policy::{Permit,Policy,Scope},services::{Capability,Registry,Service}};

fn built_in(name:&str,version:u32)->bool {
    let cap=Capability{name:"interaction.dialogue".into(),version:1};let mut registry=Registry::default();
    for package in ["direct","guided"] {registry.register(Service{package:package.into(),capability:cap.clone(),required:vec![],optional:vec![]}).expect("distinct built-ins");}
    let requested=Capability{name:cap.name,version};
    registry.resolve(&requested,&HashMap::from([(requested.clone(),name.to_owned())])).is_ok()
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Ticket {instance:[u8;16],generation:u64}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct StopTicket {instance:[u8;16],generation:u64,sequence:u64}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct ResourceTicket {instance:[u8;16],generation:u64,sequence:u64,capture:bool}
#[derive(Debug,PartialEq,Eq)]
pub enum Error {Denied,Stale,Busy,Invalid,Duplicate,Journal}
#[derive(Debug,PartialEq,Eq)]
pub enum Transition {Active(Ticket),Waiting{stop:StopTicket,capture:bool,playback:bool},Stopped}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub enum EventKind {Capture,Input,Playback}
#[derive(Debug,PartialEq,Eq)]
pub enum Claim {Fresh,Duplicate}
/// Trusted host storage must atomically and durably claim a scope/kind/id across processes.
/// An error includes an unknown commit result and must never be retried as a fresh event.
pub trait Journal: Send {
    fn ready(&mut self,scope:&Scope)->Result<(),()>;
    fn claim(&mut self,scope:&Scope,kind:EventKind,id:&str)->Result<Claim,()>;
}

/// This object models authority and synthetic events, not operating-system audio.
/// Host stop acknowledgements must identify this stop request and follow actual device stop.
pub struct Interaction {
    instance:[u8;16],generation:u64,scope:Scope,permit:Permit,active:Option<String>,pending:Option<String>,
    capture:Option<u64>,playback:Option<u64>,sequence:u64,waiting:Option<StopTicket>,journal:Box<dyn Journal>,blocked:bool,
}
impl Interaction {
    pub fn new(policy:&Policy,scope:Scope,package:&str,version:u32,mut journal:Box<dyn Journal>)->Result<(Self,Ticket),Error> {
        if scope.page!="interaction" || scope.action!="interaction.use" || [&scope.user,&scope.device,&scope.task,&scope.resource].iter().any(|s|s.is_empty()) || !built_in(package,version) {return Err(Error::Invalid);}
        let permit=policy.authorize(&scope).ok_or(Error::Denied)?;
        journal.ready(&scope).map_err(|_|Error::Journal)?;
        let mut instance=[0;16];std::fs::File::open("/dev/urandom").and_then(|mut f|f.read_exact(&mut instance)).map_err(|_|Error::Journal)?;
        let current=Ticket{instance,generation:1};
        Ok((Self{instance,generation:1,scope,permit,active:Some(package.into()),pending:None,capture:None,playback:None,sequence:0,waiting:None,journal,blocked:false},current))
    }
    fn check(&self,policy:&Policy,ticket:&Ticket)->Result<(),Error> {
        if self.blocked {return Err(Error::Journal);}
        if !policy.current(&self.permit,&self.scope) {return Err(Error::Denied);}
        if self.active.is_none() || ticket.instance!=self.instance || ticket.generation!=self.generation {return Err(Error::Stale);}Ok(())
    }
    fn ticket(&self)->Ticket {Ticket{instance:self.instance,generation:self.generation}}
    fn transition(&self)->Transition {
        if let Some(stop)=&self.waiting {Transition::Waiting{stop:stop.clone(),capture:self.capture.is_some(),playback:self.playback.is_some()}}
        else if self.active.is_some() {Transition::Active(self.ticket())} else {Transition::Stopped}
    }
    pub fn status(&self,policy:&Policy)->Result<Transition,Error> {
        if self.active.is_some() && self.blocked {return Err(Error::Journal);}
        if self.active.is_some() && !policy.current(&self.permit,&self.scope) {return Err(Error::Denied);}
        Ok(self.transition())
    }
    fn resource(&mut self,capture:bool)->Result<ResourceTicket,Error> {
        self.sequence=self.sequence.checked_add(1).ok_or(Error::Invalid)?;
        if capture {self.capture=Some(self.sequence);} else {self.playback=Some(self.sequence);}
        Ok(ResourceTicket{instance:self.instance,generation:self.generation,sequence:self.sequence,capture})
    }
    fn claim(&mut self,kind:EventKind,id:&str)->Result<(),Error> {
        if id.is_empty() || id.len()>256 {return Err(Error::Invalid);}
        match self.journal.claim(&self.scope,kind,id) {
            Ok(Claim::Fresh)=>Ok(()),Ok(Claim::Duplicate)=>Err(Error::Duplicate),
            Err(())=>{self.blocked=true;Err(Error::Journal)},
        }
    }
    pub fn begin_capture(&mut self,policy:&Policy,ticket:&Ticket,id:&str)->Result<ResourceTicket,Error> {
        self.check(policy,ticket)?;if self.capture.is_some() {return Err(Error::Busy);}
        self.claim(EventKind::Capture,id)?;self.resource(true)
    }
    /// Each synthetic event can be consumed only once, including across a replacement.
    pub fn receive(&mut self,policy:&Policy,ticket:&Ticket,capture:&ResourceTicket,id:&str,text:&str)->Result<String,Error> {
        self.check(policy,ticket)?;
        if !capture.capture || capture.instance!=self.instance || capture.generation!=self.generation || self.capture!=Some(capture.sequence) {return Err(Error::Stale);}
        if text.is_empty() || text.len()>4096 {return Err(Error::Invalid);}
        self.claim(EventKind::Input,id)?;
        Ok(match self.active.as_deref() {Some("direct")=>text.to_owned(),Some("guided")=>format!("已收到：{text}"),_=>return Err(Error::Denied)})
    }
    pub fn begin_playback(&mut self,policy:&Policy,ticket:&Ticket,id:&str)->Result<ResourceTicket,Error> {
        self.check(policy,ticket)?;if self.playback.is_some() {return Err(Error::Busy);}
        self.claim(EventKind::Playback,id)?;self.resource(false)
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
        if self.capture.is_some() || self.playback.is_some() {self.waiting=Some(StopTicket{instance:self.instance,generation:self.generation,sequence:self.sequence});}
        else {self.active=self.pending.take();}
        Ok(self.transition())
    }
    /// Stop is unconditional, including while a replacement is waiting or a grant is revoked.
    pub fn stop(&mut self)->Transition {
        self.pending=None;self.active=None;
        if self.waiting.is_none() && (self.capture.is_some() || self.playback.is_some()) {
            self.generation=self.generation.saturating_add(1);self.waiting=Some(StopTicket{instance:self.instance,generation:self.generation,sequence:self.sequence});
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
            if !self.blocked && policy.current(&self.permit,&self.scope) {self.active=self.pending.take();} else {self.pending=None;}
        }
        Ok(self.transition())
    }
}

#[cfg(test)]
mod tests {
    use super::*;use std::collections::HashSet;
    #[derive(Default)] struct MemoryJournal(HashSet<(EventKind,String)>);
    impl Journal for MemoryJournal {
        fn ready(&mut self,_:&Scope)->Result<(),()> {Ok(())}
        fn claim(&mut self,_:&Scope,kind:EventKind,id:&str)->Result<Claim,()> {Ok(if self.0.insert((kind,id.into())) {Claim::Fresh} else {Claim::Duplicate})}
    }
    fn fixture()->(Policy,Scope,Interaction,Ticket) {
        let scope=Scope{user:"synthetic".into(),device:"test".into(),page:"interaction".into(),action:"interaction.use".into(),task:"session".into(),resource:"synthetic-audio".into()};
        let mut policy=Policy::default();policy.grant(scope.clone());let (runtime,ticket)=Interaction::new(&policy,scope.clone(),"direct",1,Box::new(MemoryJournal::default())).unwrap();(policy,scope,runtime,ticket)
    }
    #[test]
    fn switch_waits_for_both_stops_fences_old_and_never_replays() {
        let (policy,_,mut session,old)=fixture();let old_capture=session.begin_capture(&policy,&old,"capture-1").unwrap();session.begin_playback(&policy,&old,"sound-1").unwrap();
        assert_eq!(session.receive(&policy,&old,&old_capture,"input-1","hello").unwrap(),"hello");assert_eq!(session.begin_capture(&policy,&old,"busy"),Err(Error::Busy));assert_eq!(session.begin_playback(&policy,&old,"sound-2"),Err(Error::Busy));
        let Transition::Waiting{stop,capture:true,playback:true}=session.switch(&policy,&old,"guided",1).unwrap() else {panic!("expected stop conditions")};
        assert_eq!(session.receive(&policy,&old,&old_capture,"late","old"),Err(Error::Stale));assert_eq!(session.begin_playback(&policy,&old,"sound-1"),Err(Error::Stale));
        assert!(matches!(session.acknowledge_stop(&policy,&stop,true,false),Ok(Transition::Waiting{capture:false,playback:true,..})));
        let Transition::Active(current)=session.acknowledge_stop(&policy,&stop,false,true).unwrap() else {panic!("expected activation")};
        assert_eq!(session.acknowledge_stop(&policy,&stop,true,true),Err(Error::Stale));let capture=session.begin_capture(&policy,&current,"capture-2").unwrap();
        assert_eq!(session.receive(&policy,&current,&capture,"input-1","hello"),Err(Error::Duplicate));assert_eq!(session.receive(&policy,&current,&capture,"input-2","hello").unwrap(),"已收到：hello");
        assert_eq!(session.begin_playback(&policy,&current,"sound-1"),Err(Error::Duplicate));let playback=session.begin_playback(&policy,&current,"sound-2").unwrap();session.complete(&capture).unwrap();session.complete(&playback).unwrap();
        let next=session.begin_playback(&policy,&current,"sound-3").unwrap();assert_eq!(session.complete(&playback),Err(Error::Stale));assert_eq!(session.begin_playback(&policy,&current,"sound-4"),Err(Error::Busy));session.complete(&next).unwrap();
        let next_capture=session.begin_capture(&policy,&current,"capture-3").unwrap();assert_eq!(session.receive(&policy,&current,&capture,"late","old"),Err(Error::Stale));session.complete(&next_capture).unwrap();
    }
    #[test]
    fn revoke_and_stop_cancel_pending_without_authority() {
        let (mut policy,scope,mut session,old)=fixture();let old_capture=session.begin_capture(&policy,&old,"capture").unwrap();
        let Transition::Waiting{stop,..}=session.switch(&policy,&old,"guided",1).unwrap() else {panic!()};
        assert!(matches!(session.revoke(&mut policy),Transition::Waiting{capture:true,..}));
        assert_eq!(session.receive(&policy,&old,&old_capture,"late","hello"),Err(Error::Denied));
        assert_eq!(session.acknowledge_stop(&policy,&stop,true,false),Ok(Transition::Stopped));
        policy.grant(scope);assert_eq!(session.begin_capture(&policy,&old,"again"),Err(Error::Denied));assert_eq!(session.stop(),Transition::Stopped);
    }
    #[test]
    fn immediate_switch_validates_version_and_stop_cancels_pending() {
        let (policy,_,mut session,old)=fixture();assert_eq!(session.switch(&policy,&old,"guided",2),Err(Error::Invalid));
        let Transition::Active(current)=session.switch(&policy,&old,"guided",1).unwrap() else {panic!()};
        session.begin_capture(&policy,&current,"capture").unwrap();let Transition::Waiting{stop,..}=session.switch(&policy,&current,"direct",1).unwrap() else {panic!()};
        assert!(matches!(session.stop(),Transition::Waiting{..}));assert_eq!(session.acknowledge_stop(&policy,&stop,true,false),Ok(Transition::Stopped));
        assert_eq!(session.begin_capture(&policy,&current,"again"),Err(Error::Stale));
    }
    #[test]
    fn external_revocation_and_regrant_cannot_resurrect_pending_switch() {
        let (mut policy,scope,mut session,old)=fixture();session.begin_playback(&policy,&old,"sound").unwrap();
        let Transition::Waiting{stop,..}=session.switch(&policy,&old,"guided",1).unwrap() else {panic!()};
        policy.revoke(&scope);policy.grant(scope);
        assert_eq!(session.acknowledge_stop(&policy,&stop,false,true),Ok(Transition::Stopped));
        assert_eq!(session.begin_playback(&policy,&old,"new"),Err(Error::Denied));assert_eq!(session.stop(),Transition::Stopped);
    }
    // Synthetic local files test atomic claims; this is not an authenticated platform journal.
    struct FileJournal(std::path::PathBuf);
    impl Journal for FileJournal {
        fn ready(&mut self,_:&Scope)->Result<(),()> {if self.0.is_dir(){Ok(())}else{Err(())}}
        fn claim(&mut self,scope:&Scope,kind:EventKind,id:&str)->Result<Claim,()> {
            use sha2::{Digest,Sha256};use std::{fs::OpenOptions,io::Write};
            let mut hash=Sha256::new();for part in [&scope.user,&scope.device,&scope.page,&scope.action,&scope.task,&scope.resource] {
                hash.update((part.len() as u64).to_be_bytes());hash.update(part.as_bytes());
            }
            hash.update([match kind {EventKind::Capture=>0,EventKind::Input=>1,EventKind::Playback=>2}]);hash.update(id.as_bytes());
            let name=hash.finalize().iter().map(|b|format!("{b:02x}")).collect::<String>();
            match OpenOptions::new().write(true).create_new(true).open(self.0.join(name)) {
                Ok(mut f)=>{f.write_all(b"claimed").map_err(|_|())?;f.sync_all().map_err(|_|())?;std::fs::File::open(&self.0).and_then(|d|d.sync_all()).map_err(|_|())?;Ok(Claim::Fresh)},
                Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>Ok(Claim::Duplicate),Err(_)=>Err(()),
            }
        }
    }
    fn file_fixture(path:&std::path::Path)->(Policy,Interaction,Ticket) {
        let (policy,scope,_,_)=fixture();let (interaction,ticket)=Interaction::new(&policy,scope,"direct",1,Box::new(FileJournal(path.into()))).unwrap();(policy,interaction,ticket)
    }
    fn temp_dir()->std::path::PathBuf {
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
        let path=std::env::temp_dir().join(format!("pawko-interaction-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir(&path).unwrap();path
    }
    #[test]
    fn journal_child_process() {
        let Some(path)=std::env::var_os("PAWKO_INTERACTION_JOURNAL_TEST") else {return;};
        let (policy,mut interaction,ticket)=file_fixture(std::path::Path::new(&path));
        assert_eq!(interaction.begin_capture(&policy,&ticket,"capture-1"),Err(Error::Duplicate));
        let capture=interaction.begin_capture(&policy,&ticket,"capture-child").unwrap();
        assert_eq!(interaction.receive(&policy,&ticket,&capture,"input-1","hello"),Err(Error::Duplicate));
        assert_eq!(interaction.begin_playback(&policy,&ticket,"sound-1"),Err(Error::Duplicate));
    }
    #[test]
    fn journal_child_race() {
        let Some(path)=std::env::var_os("PAWKO_INTERACTION_RACE_TEST") else {return;};
        let (policy,mut interaction,ticket)=file_fixture(std::path::Path::new(&path));
        let code=match interaction.begin_capture(&policy,&ticket,"same-capture") {Ok(_)=>0,Err(Error::Duplicate)=>2,_=>3};
        std::process::exit(code);
    }
    #[test]
    fn atomic_claim_allows_one_of_two_processes() {
        let path=temp_dir();let run=||std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","interaction::tests::journal_child_race"]).env("PAWKO_INTERACTION_RACE_TEST",&path).spawn().unwrap();
        let mut a=run();let mut b=run();let mut codes=[a.wait().unwrap().code().unwrap(),b.wait().unwrap().code().unwrap()];codes.sort();assert_eq!(codes,[0,2]);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn durable_claims_survive_restart_and_another_process() {
        let path=temp_dir();let (policy,mut interaction,ticket)=file_fixture(&path);
        let capture=interaction.begin_capture(&policy,&ticket,"capture-1").unwrap();
        assert_eq!(interaction.receive(&policy,&ticket,&capture,"input-1","hello").unwrap(),"hello");
        interaction.begin_playback(&policy,&ticket,"sound-1").unwrap();drop(interaction);
        let status=std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","interaction::tests::journal_child_process"]).env("PAWKO_INTERACTION_JOURNAL_TEST",&path).status().unwrap();assert!(status.success());
        let (policy,mut restarted,ticket)=file_fixture(&path);
        assert_eq!(restarted.begin_capture(&policy,&ticket,"capture-child"),Err(Error::Duplicate));
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn uncertain_commit_blocks_further_work_but_stop_remains_available() {
        struct FailAfter(FileJournal);
        impl Journal for FailAfter {
            fn ready(&mut self,s:&Scope)->Result<(),()> {self.0.ready(s)}
            fn claim(&mut self,s:&Scope,k:EventKind,id:&str)->Result<Claim,()> {
                let result=self.0.claim(s,k,id)?;if k==EventKind::Input {Err(())} else {Ok(result)}
            }
        }
        let path=temp_dir();let (policy,scope,_,_)=fixture();let (mut interaction,ticket)=Interaction::new(&policy,scope,"direct",1,Box::new(FailAfter(FileJournal(path.clone())))).unwrap();
        let capture=interaction.begin_capture(&policy,&ticket,"capture").unwrap();
        assert_eq!(interaction.receive(&policy,&ticket,&capture,"uncertain","hello"),Err(Error::Journal));
        assert_eq!(interaction.begin_playback(&policy,&ticket,"sound"),Err(Error::Journal));
        let Transition::Waiting{stop,capture:true,..}=interaction.stop() else {panic!()};
        assert_eq!(interaction.acknowledge_stop(&policy,&stop,true,false),Ok(Transition::Stopped));drop(interaction);
        let (policy,mut reopened,ticket)=file_fixture(&path);let capture=reopened.begin_capture(&policy,&ticket,"new-capture").unwrap();
        assert_eq!(reopened.receive(&policy,&ticket,&capture,"uncertain","hello"),Err(Error::Duplicate));
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn unavailable_journal_and_old_stop_ticket_are_rejected() {
        let (policy,scope,mut old,ticket)=fixture();
        let missing=temp_dir();std::fs::remove_dir(&missing).unwrap();
        assert!(matches!(Interaction::new(&policy,scope,"direct",1,Box::new(FileJournal(missing))),Err(Error::Journal)));
        old.begin_capture(&policy,&ticket,"old").unwrap();let Transition::Waiting{stop:old_stop,..}=old.stop() else {panic!()};
        let (policy,_,mut next,ticket)=fixture();next.begin_capture(&policy,&ticket,"new").unwrap();let Transition::Waiting{stop:new_stop,..}=next.stop() else {panic!()};
        assert_eq!(next.acknowledge_stop(&policy,&old_stop,true,false),Err(Error::Stale));
        assert_eq!(next.acknowledge_stop(&policy,&new_stop,true,false),Ok(Transition::Stopped));
    }
    #[test]
    fn stop_tickets_do_not_repeat_when_generation_is_exhausted() {
        let (policy,_,mut interaction,mut ticket)=fixture();interaction.generation=u64::MAX-1;ticket.generation=u64::MAX-1;
        interaction.begin_capture(&policy,&ticket,"first").unwrap();
        let Transition::Waiting{stop:old,..}=interaction.switch(&policy,&ticket,"guided",1).unwrap() else {panic!()};
        let Transition::Active(current)=interaction.acknowledge_stop(&policy,&old,true,false).unwrap() else {panic!()};
        interaction.begin_capture(&policy,&current,"second").unwrap();let Transition::Waiting{stop:new,..}=interaction.stop() else {panic!()};
        assert_ne!(old,new);assert_eq!(interaction.acknowledge_stop(&policy,&old,true,false),Err(Error::Stale));
        assert_eq!(interaction.acknowledge_stop(&policy,&new,true,false),Ok(Transition::Stopped));
    }
}
