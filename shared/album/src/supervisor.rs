//! Trusted host supervision for an owned built-in album process.
use std::{collections::BTreeMap,process::Child};
use serde::{Deserialize,Serialize};
use crate::{policy::{Policy,Scope},render::RenderError,services::{AlbumRuntime,AlbumTicket,album_exporter}};

/// `Failed` guarantees the initializer left no process alive; `Uncertain` does not.
pub enum InitOutcome { Ready(Option<Child>), Failed, Uncertain }
#[derive(Debug,PartialEq,Eq)]
pub enum Recovery { Recovered(String), Blocked, NoProcess, Running }
#[derive(Debug,PartialEq,Eq)]
pub enum UpgradeCondition { Denied, StopRequired, Blocked, Ready }
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub enum Fault { ProcessExited, RestartFailed, InitUncertain, WaitUncertain, DisabledByUser }
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IsolationState {
    selected:String, user:String, device:String, task:String, resource:String,
    faults:BTreeMap<String,Fault>, blocked:bool, revision:u64,
}
impl IsolationState {
    pub fn selected(&self)->&str {&self.selected}
    pub fn faults(&self)->&BTreeMap<String,Fault> {&self.faults}
    pub fn blocked(&self)->bool {self.blocked}
    pub fn revision(&self)->u64 {self.revision}
}
/// Host storage must authenticate, atomically persist and independently prevent rollback.
/// A save error is uncertain, including when bytes reached storage.
pub trait IsolationStore {
    fn load(&mut self)->Result<Option<IsolationState>,()>;
    fn save(&mut self,state:&IsolationState)->Result<(),()>;
}
/// The host serializes this object with authorization changes and task state.
/// It never alters configuration, tasks, leases or user data.
pub struct AlbumSupervisor {
    runtime:AlbumRuntime, ticket:Option<AlbumTicket>, child:Option<Child>, active:Option<String>,
    scope:Scope, state:IsolationState, needs_check:bool, poisoned:bool,
}
impl AlbumSupervisor {
    /// Only for a new store; on error ownership of the already-started child is returned.
    pub fn new(policy:&Policy,scope:Scope,selected:&str,child:Child,store:&mut impl IsolationStore)->Result<Self,Child> {
        if !matches!(store.load(),Ok(None)) {return Err(child);}
        let Some(mut runtime)=AlbumRuntime::new() else {return Err(child);};
        let Some(ticket)=runtime.activate(selected,policy,&scope) else {return Err(child);};
        let state=IsolationState{selected:selected.into(),user:scope.user.clone(),device:scope.device.clone(),task:scope.task.clone(),resource:scope.resource.clone(),faults:BTreeMap::new(),blocked:false,revision:1};
        if store.save(&state).is_err() {return Err(child);}
        Ok(Self{runtime,ticket:Some(ticket),child:Some(child),active:Some(selected.into()),scope,state,needs_check:false,poisoned:false})
    }
    /// Restoring never starts a service; the host must first verify old processes stopped.
    pub fn restore(scope:Scope,store:&mut impl IsolationStore)->Result<Self,()> {
        let state=store.load()?.ok_or(())?;
        if scope.page!="album" || scope.action!="album.read" || state.user!=scope.user || state.device!=scope.device || state.task!=scope.task || state.resource!=scope.resource ||
           state.revision==0 || album_exporter(&state.selected).is_none() || state.faults.keys().any(|name|album_exporter(name).is_none()) {return Err(());}
        Ok(Self{runtime:AlbumRuntime::new().ok_or(())?,ticket:None,child:None,active:None,scope,state,needs_check:true,poisoned:false})
    }
    pub fn state(&self)->&IsolationState {&self.state}
    pub fn selected(&self)->&str {self.state.selected()}
    pub fn blocked(&self)->bool {self.state.blocked || self.needs_check || self.poisoned}
    pub fn quarantined(&self,package:&str)->bool {self.state.faults.contains_key(package)}
    /// Return an uncertain child to the trusted host; this does not stop it.
    pub fn take_blocked_child(&mut self)->Option<Child> {if self.blocked() {self.child.take()} else {None}}
    fn persist(&mut self,store:&mut impl IsolationStore)->Result<(),()> {
        let Some(revision)=self.state.revision.checked_add(1) else {self.runtime.disable();self.ticket=None;self.state.blocked=true;self.poisoned=true;return Err(());};
        self.state.revision=revision;
        if store.save(&self.state).is_err() {self.runtime.disable();self.ticket=None;self.state.blocked=true;self.poisoned=true;return Err(());}Ok(())
    }
    /// Trusted host calls this only after independently verifying all prior executors stopped.
    pub fn acknowledge_stopped(&mut self,store:&mut impl IsolationStore)->Result<(),()> {
        if self.poisoned || self.child.is_some() {return Err(());}
        self.state.blocked=false;self.persist(store)?;self.needs_check=false;Ok(())
    }
    /// Explicitly re-enable a quarantined built-in; does not start it.
    pub fn enable(&mut self,package:&str,store:&mut impl IsolationStore)->Result<(),()> {
        if self.blocked() || self.child.is_some() || self.ticket.is_some() || self.state.faults.remove(package).is_none() {return Err(());}
        self.persist(store)
    }
    /// Disable an in-process provider; a live child must first be stopped by the host.
    pub fn disable(&mut self,package:&str,store:&mut impl IsolationStore)->Result<(),()> {
        if self.blocked() || self.child.is_some() || self.active.as_deref()!=Some(package) {return Err(());}
        self.runtime.disable();self.ticket=None;self.active=None;self.state.faults.insert(package.into(),Fault::DisabledByUser);
        self.persist(store)
    }
    /// Fence a live child and transfer its handle for the trusted host to stop and reap.
    pub fn begin_disable(&mut self,package:&str,store:&mut impl IsolationStore)->Result<Child,()> {
        if self.blocked() || self.child.is_none() || self.active.as_deref()!=Some(package) {return Err(());}
        self.runtime.disable();self.ticket=None;self.active=None;self.state.blocked=true;
        self.state.faults.insert(package.into(),Fault::DisabledByUser);self.persist(store)?;
        self.child.take().ok_or(())
    }
    /// Explicitly start an enabled built-in after the host has verified old processes stopped.
    pub fn start<F>(&mut self,policy:&Policy,package:&str,store:&mut impl IsolationStore,init:F)->Recovery
    where F:FnOnce(&str)->InitOutcome {
        let Some(binding)=album_exporter(package) else {return Recovery::Blocked;};
        self.start_binding(policy,binding,store,|b|init(&b.package))
    }
    /// Read-only upgrade preview for the selected built-in. Never starts or stops an executor.
    pub fn upgrade_condition(&self,policy:&Policy,next:&crate::services::AlbumBinding)->UpgradeCondition {
        if next.package!=self.selected() || !next.supported() || policy.authorize(&self.scope).is_none() ||
            next.extra_scope(&self.scope).is_some_and(|scope|policy.authorize(&scope).is_none()) {
            return UpgradeCondition::Denied;
        }
        if self.blocked() || self.quarantined(&next.package) {return UpgradeCondition::Blocked;}
        if self.active.is_some() || self.child.is_some() || self.ticket.is_some() {return UpgradeCondition::StopRequired;}
        UpgradeCondition::Ready
    }
    // Recheck actual policy even after a successful upgrade preview.
    // Only the static host selector can supply a binding; no page or loader accepts it.
    fn start_binding<F>(&mut self,policy:&Policy,binding:crate::services::AlbumBinding,store:&mut impl IsolationStore,init:F)->Recovery
    where F:FnOnce(&crate::services::AlbumBinding)->InitOutcome {
        let package=binding.package.as_str();
        if self.blocked() || self.active.is_some() || self.child.is_some() || self.ticket.is_some() || self.quarantined(package) || !binding.supported() {return Recovery::Blocked;}
        self.state.blocked=true;if self.persist(store).is_err() {return Recovery::Blocked;}
        let Some(ticket)=self.runtime.activate_binding(binding.clone(),policy,&self.scope) else {return Recovery::Blocked;};
        match init(&binding) {
            InitOutcome::Ready(child)=>{
                self.child=child;self.state.blocked=false;
                if self.persist(store).is_err() {return Recovery::Blocked;}
                self.ticket=Some(ticket);self.active=Some(package.into());Recovery::Recovered(package.into())
            }
            InitOutcome::Failed=>{
                self.runtime.disable();self.state.faults.insert(package.into(),Fault::RestartFailed);self.state.blocked=false;
                let _=self.persist(store);Recovery::Blocked
            }
            InitOutcome::Uncertain=>{
                self.runtime.disable();self.state.faults.insert(package.into(),Fault::InitUncertain);
                let _=self.persist(store);Recovery::Blocked
            }
        }
    }
    pub fn render(&self,policy:&Policy,photos:&[&[u8]],cover:usize)->Result<Vec<u8>,RenderError> {
        if self.blocked() {return Err(RenderError::NotAuthorized);}
        let ticket=self.ticket.as_ref().ok_or(RenderError::NotAuthorized)?;self.runtime.render(ticket,policy,photos,cover)
    }
    /// Poll without blocking while the host holds the task lock.
    pub fn poll_and_recover<F>(&mut self,policy:&Policy,store:&mut impl IsolationStore,mut init:F)->Recovery
    where F:FnMut(&str)->InitOutcome {
        if self.blocked() {return Recovery::Blocked;}
        let Some(child)=self.child.as_mut() else {return Recovery::NoProcess;};
        let exited=match child.try_wait() {Ok(None)=>return Recovery::Running,Ok(Some(_))=>true,Err(_)=>false};
        let failed=self.active.take().unwrap_or_else(||self.state.selected.clone());
        self.runtime.disable();self.ticket=None;self.state.blocked=true;
        self.state.faults.insert(failed.clone(),if exited {Fault::ProcessExited} else {Fault::WaitUncertain});
        if exited {self.child=None;}
        if self.persist(store).is_err() || !exited {return Recovery::Blocked;}
        for name in [failed.as_str(),if failed=="画册" {"紧凑"} else {"画册"}] {
            if name!=failed && self.state.faults.contains_key(name) {continue;}
            let Some(ticket)=self.runtime.activate(name,policy,&self.scope) else {return Recovery::Blocked;};
            match init(name) {
                InitOutcome::Ready(child)=>{
                    self.child=child;self.state.faults.remove(name);self.state.blocked=false;
                    if self.persist(store).is_err() {return Recovery::Blocked;}
                    self.ticket=Some(ticket);self.active=Some(name.into());return Recovery::Recovered(name.into());
                }
                InitOutcome::Failed=>{
                    self.runtime.disable();self.state.faults.insert(name.into(),Fault::RestartFailed);
                    if self.persist(store).is_err() {return Recovery::Blocked;}
                }
                InitOutcome::Uncertain=>{
                    self.runtime.disable();self.state.faults.insert(name.into(),Fault::InitUncertain);
                    let _=self.persist(store);return Recovery::Blocked;
                }
            }
        }
        Recovery::Blocked
    }
}

#[cfg(test)]
mod tests {
    mod business;
    use super::*;
    use crate::{handoff::{Error,Lease},services::AlbumRuntime};
    #[derive(Default)]
    struct MemoryStore {state:Option<IsolationState>,fail_save:bool,fail_after_save:bool}
    impl IsolationStore for MemoryStore {
        fn load(&mut self)->Result<Option<IsolationState>,()> {Ok(self.state.clone())}
        fn save(&mut self,state:&IsolationState)->Result<(),()> {if self.fail_save {return Err(());}self.state=Some(state.clone());if self.fail_after_save {Err(())} else {Ok(())}}
    }
    struct FileStore(std::path::PathBuf);
    impl IsolationStore for FileStore {
        fn load(&mut self)->Result<Option<IsolationState>,()> {
            match std::fs::read(self.0.join("state.json")) {
                Ok(bytes)=>serde_json::from_slice(&bytes).map(Some).map_err(|_|()),
                Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(_)=>Err(()),
            }
        }
        fn save(&mut self,state:&IsolationState)->Result<(),()> {
            use std::io::Write;
            let tmp=self.0.join("state.tmp");let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|_|())?;
            file.write_all(&serde_json::to_vec(state).map_err(|_|())?).map_err(|_|())?;file.sync_all().map_err(|_|())?;
            std::fs::rename(tmp,self.0.join("state.json")).map_err(|_|())?;std::fs::File::open(&self.0).and_then(|dir|dir.sync_all()).map_err(|_|())
        }
    }
    const CHILD:&str="PAWKO_SUPERVISOR_TEST_CHILD";
    #[test]
    fn child_process_fixture() {
        if let Ok(parent)=std::env::var(CHILD) {
            assert_eq!(parent.parse::<u32>().unwrap(),unsafe{libc::getppid()} as u32);
            if std::env::var_os("PAWKO_SUPERVISOR_WAIT").is_some() {
                use std::io::Read;let mut byte=[0];std::io::stdin().read_exact(&mut byte).unwrap();
            }
            std::process::exit(73);
        }
    }
    fn child()->Child {
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact","supervisor::tests::child_process_fixture"]).env(CHILD,std::process::id().to_string()).spawn().unwrap()
    }
    fn finish_child(supervisor:&mut AlbumSupervisor) {assert!(!supervisor.child.as_mut().unwrap().wait().unwrap().success());}
    fn scope(task:&str)->Scope {Scope{user:"u".into(),device:"d".into(),page:"album".into(),action:"album.read".into(),task:task.into(),resource:"fixture".into()}}
    #[test]
    fn polling_a_live_child_does_not_block_or_restart_it() {
        use std::io::Write;
        let read=scope("task");let mut policy=Policy::default();policy.grant(read.clone());let mut store=MemoryStore::default();
        let child=std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","supervisor::tests::child_process_fixture"])
            .env(CHILD,std::process::id().to_string()).env("PAWKO_SUPERVISOR_WAIT","1").stdin(std::process::Stdio::piped()).spawn().unwrap();
        let mut supervisor=AlbumSupervisor::new(&policy,read,"画册",child,&mut store).ok().unwrap();
        let mut input=supervisor.child.as_mut().unwrap().stdin.take().unwrap();
        assert_eq!(supervisor.poll_and_recover(&policy,&mut store,|_|panic!("live child restarted")),Recovery::Running);
        input.write_all(b"x").unwrap();drop(input);finish_child(&mut supervisor);
        assert_eq!(supervisor.poll_and_recover(&policy,&mut store,|_|InitOutcome::Ready(None)),Recovery::Recovered("画册".into()));
    }
    #[test]
    fn disabling_live_child_fences_before_returning_its_handle() {
        use std::io::Write;
        let read=scope("task");let mut policy=Policy::default();policy.grant(read.clone());let mut store=MemoryStore::default();
        let child=std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","supervisor::tests::child_process_fixture"])
            .env(CHILD,std::process::id().to_string()).env("PAWKO_SUPERVISOR_WAIT","1").stdin(std::process::Stdio::piped()).spawn().unwrap();
        let mut supervisor=AlbumSupervisor::new(&policy,read.clone(),"画册",child,&mut store).ok().unwrap();
        let mut input=supervisor.child.as_mut().unwrap().stdin.take().unwrap();let ticket=supervisor.ticket.take().unwrap();
        let mut owned=supervisor.begin_disable("画册",&mut store).unwrap();assert!(supervisor.blocked());
        assert!(!supervisor.runtime.current(&ticket,&policy));assert_eq!(store.state.as_ref().unwrap().faults().get("画册"),Some(&Fault::DisabledByUser));
        input.write_all(b"x").unwrap();drop(input);assert!(!owned.wait().unwrap().success());
        supervisor.acknowledge_stopped(&mut store).unwrap();drop(supervisor);
        let reopened=AlbumSupervisor::restore(read,&mut store).unwrap();assert_eq!(reopened.state().faults().get("画册"),Some(&Fault::DisabledByUser));
    }
    #[test]
    fn crash_then_failed_initialization_quarantines_and_falls_back() {
        let read=scope("task");let peer_read=scope("other");let mut policy=Policy::default();policy.grant(read.clone());policy.grant(peer_read.clone());
        let mut peer=AlbumRuntime::new().unwrap();let peer_ticket=peer.activate("画册",&policy,&peer_read).unwrap();
        let mut lease=Lease::new("task".into(),"original-first".into(),"round-robin".into()).unwrap();let token=lease.token();lease.submit(&token,"op".into(),"a".repeat(43)).unwrap();
        let dir=std::env::temp_dir().join(format!("pawko-supervisor-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::write(dir.join("unrelated"),b"preserve").unwrap();let mut store=FileStore(dir.clone());
        let saved=serde_json::to_vec(&("画册",&lease)).unwrap();let mut supervisor=AlbumSupervisor::new(&policy,read.clone(),"画册",child(),&mut store).ok().unwrap();
        finish_child(&mut supervisor);let mut attempts=Vec::new();let outcome=supervisor.poll_and_recover(&policy,&mut store,|name|{attempts.push(name.to_owned());if name=="画册" {InitOutcome::Failed} else {InitOutcome::Ready(None)}});
        assert_eq!(outcome,Recovery::Recovered("紧凑".into()));assert_eq!(attempts,["画册","紧凑"]);
        assert_eq!(supervisor.selected(),"画册");assert!(supervisor.quarantined("画册"));assert!(!supervisor.quarantined("紧凑"));
        let png=b"\x89PNG\r\n\x1a\nfixture";assert!(std::str::from_utf8(&supervisor.render(&policy,&[png],1).unwrap()).unwrap().contains("<small>"));
        assert!(std::str::from_utf8(&peer.render(&peer_ticket,&policy,&[png],1).unwrap()).unwrap().contains("<figcaption>"));
        assert_eq!(serde_json::to_vec(&(supervisor.selected(),&lease)).unwrap(),saved);
        assert_eq!(lease.submit(&token,"op".into(),"a".repeat(43)),Err(Error::Pending));
        assert!(matches!(lease.write(),crate::handoff::Write::Submitted{..}));
        assert_eq!(supervisor.poll_and_recover(&policy,&mut store,|_|panic!("unexpected restart")),Recovery::NoProcess);
        let stale_ticket=supervisor.ticket.take().unwrap();drop(supervisor);
        assert!(AlbumSupervisor::restore(scope("other"),&mut store).is_err());
        let mut reopened=AlbumSupervisor::restore(read.clone(),&mut store).unwrap();
        assert!(!reopened.runtime.current(&stale_ticket,&policy));
        assert!(reopened.blocked());assert_eq!(reopened.state().faults().get("画册"),Some(&Fault::RestartFailed));
        assert!(reopened.enable("画册",&mut store).is_err());reopened.acknowledge_stopped(&mut store).unwrap();
        assert_eq!(reopened.start(&policy,"画册",&mut store,|_|panic!("quarantined start")),Recovery::Blocked);
        reopened.enable("画册",&mut store).unwrap();assert!(!reopened.quarantined("画册"));
        assert_eq!(reopened.start(&policy,"画册",&mut store,|_|InitOutcome::Ready(None)),Recovery::Recovered("画册".into()));
        let disabled_ticket=reopened.ticket.take().unwrap();reopened.disable("画册",&mut store).unwrap();
        assert!(!reopened.runtime.current(&disabled_ticket,&policy));drop(reopened);
        let reopened=AlbumSupervisor::restore(read,&mut store).unwrap();assert_eq!(reopened.state().faults().get("画册"),Some(&Fault::DisabledByUser));
        assert_eq!(std::fs::read(dir.join("unrelated")).unwrap(),b"preserve");std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn uncertain_restart_blocks_fallback() {
        let read=scope("task");let mut policy=Policy::default();policy.grant(read.clone());
        let mut store=MemoryStore::default();let mut supervisor=AlbumSupervisor::new(&policy,read.clone(),"画册",child(),&mut store).ok().unwrap();let mut attempts=0;finish_child(&mut supervisor);
        assert_eq!(supervisor.poll_and_recover(&policy,&mut store,|_|{attempts+=1;InitOutcome::Uncertain}),Recovery::Blocked);
        assert_eq!(attempts,1);assert_eq!(supervisor.poll_and_recover(&policy,&mut store,|_|panic!("unexpected restart")),Recovery::Blocked);
        assert!(supervisor.render(&policy,&[b"\x89PNG\r\n\x1a\nfixture"],1).is_err());
        drop(supervisor);let reopened=AlbumSupervisor::restore(read,&mut store).unwrap();assert!(reopened.blocked());assert_eq!(reopened.state().faults().get("画册"),Some(&Fault::InitUncertain));
    }
    #[test]
    fn failed_or_ambiguous_persistence_never_starts_fallback() {
        for saved_then_error in [false,true] {
            let read=scope("task");let mut policy=Policy::default();policy.grant(read.clone());let mut store=MemoryStore::default();
            let mut supervisor=AlbumSupervisor::new(&policy,read.clone(),"画册",child(),&mut store).ok().unwrap();
            store.fail_save=!saved_then_error;store.fail_after_save=saved_then_error;finish_child(&mut supervisor);
            assert_eq!(supervisor.poll_and_recover(&policy,&mut store,|_|panic!("must not start fallback")),Recovery::Blocked);
            assert!(supervisor.blocked());assert!(supervisor.acknowledge_stopped(&mut store).is_err());drop(supervisor);
            store.fail_save=false;store.fail_after_save=false;
            let reopened=AlbumSupervisor::restore(read,&mut store).unwrap();assert!(reopened.blocked());
            if saved_then_error {assert_eq!(reopened.state().faults().get("画册"),Some(&Fault::ProcessExited));}
        }
    }
    #[test]
    fn failed_final_checkpoint_keeps_spawned_child_owned_and_blocks_reopen() {
        struct FailThird {state:Option<IsolationState>,writes:u8}
        impl IsolationStore for FailThird {
            fn load(&mut self)->Result<Option<IsolationState>,()> {Ok(self.state.clone())}
            fn save(&mut self,state:&IsolationState)->Result<(),()> {
                self.writes+=1;self.state=Some(state.clone());if self.writes==3 {Err(())} else {Ok(())}
            }
        }
        let read=scope("task");let mut policy=Policy::default();policy.grant(read.clone());let mut store=FailThird{state:None,writes:0};
        let mut supervisor=AlbumSupervisor::new(&policy,read.clone(),"画册",child(),&mut store).ok().unwrap();finish_child(&mut supervisor);
        assert_eq!(supervisor.poll_and_recover(&policy,&mut store,|_|InitOutcome::Ready(Some(child()))),Recovery::Blocked);
        assert!(supervisor.blocked());assert!(supervisor.acknowledge_stopped(&mut store).is_err());
        let mut owned=supervisor.take_blocked_child().unwrap();assert!(!owned.wait().unwrap().success());drop(supervisor);
        let reopened=AlbumSupervisor::restore(read,&mut store).unwrap();assert!(reopened.blocked());
    }
}
