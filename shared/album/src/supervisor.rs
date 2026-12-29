//! Trusted host supervision for an owned built-in album process.
use std::{collections::HashSet,process::Child};
use crate::{policy::{Policy,Scope},render::RenderError,services::{AlbumRuntime,AlbumTicket}};

/// `Failed` guarantees the initializer left no process alive; `Uncertain` does not.
pub enum InitOutcome { Ready(Option<Child>), Failed, Uncertain }
#[derive(Debug,PartialEq,Eq)]
pub enum Recovery { Recovered(String), Blocked, NoProcess }

/// The host serializes this object with authorization changes and task state.
/// It never alters configuration, tasks, leases or user data.
pub struct AlbumSupervisor {
    runtime:AlbumRuntime, ticket:Option<AlbumTicket>, child:Option<Child>,
    selected:String, scope:Scope, quarantined:HashSet<String>, blocked:bool,
}
impl AlbumSupervisor {
    /// `child` must be the host-owned process for this already-approved built-in.
    pub fn new(policy:&Policy,scope:Scope,selected:&str,child:Child)->Result<Self,Child> {
        let Some(mut runtime)=AlbumRuntime::new() else {return Err(child);};
        let Some(ticket)=runtime.activate(selected,policy,&scope) else {return Err(child);};
        Ok(Self{runtime,ticket:Some(ticket),child:Some(child),selected:selected.into(),scope,quarantined:HashSet::new(),blocked:false})
    }
    pub fn selected(&self)->&str {&self.selected}
    pub fn quarantined(&self,package:&str)->bool {self.quarantined.contains(package)}
    pub fn render(&self,policy:&Policy,photos:&[&[u8]],cover:usize)->Result<Vec<u8>,RenderError> {
        let ticket=self.ticket.as_ref().ok_or(RenderError::NotAuthorized)?;
        self.runtime.render(ticket,policy,photos,cover)
    }
    /// Run on the host's dedicated child-monitor thread. `init` is a trusted,
    /// synchronous built-in launcher; it must not leave a live child on `Failed`.
    pub fn wait_and_recover<F>(&mut self,policy:&Policy,mut init:F)->Recovery
    where F:FnMut(&str)->InitOutcome {
        if self.blocked {return Recovery::Blocked;}
        let Some(child)=self.child.as_mut() else {return Recovery::NoProcess;};
        if child.wait().is_err() {self.runtime.disable();self.ticket=None;self.blocked=true;return Recovery::Blocked;}
        self.child=None;self.runtime.disable();self.ticket=None;
        let failed=self.selected.clone();
        for name in [failed.as_str(),if failed=="画册" {"紧凑"} else {"画册"}] {
            if self.quarantined.contains(name) {continue;}
            let Some(ticket)=self.runtime.activate(name,policy,&self.scope) else {self.blocked=true;return Recovery::Blocked;};
            match init(name) {
                InitOutcome::Ready(child)=>{self.ticket=Some(ticket);self.child=child;return Recovery::Recovered(name.into());}
                InitOutcome::Failed=>{self.runtime.disable();self.quarantined.insert(name.into());}
                InitOutcome::Uncertain=>{self.runtime.disable();self.blocked=true;return Recovery::Blocked;}
            }
        }
        self.blocked=true;Recovery::Blocked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{handoff::{Error,Lease},services::AlbumRuntime};
    const CHILD:&str="PAWKO_SUPERVISOR_TEST_CHILD";
    #[test]
    fn child_process_fixture() {
        if let Ok(parent)=std::env::var(CHILD) {
            assert_eq!(parent.parse::<u32>().unwrap(),unsafe{libc::getppid()} as u32);
            std::process::exit(73);
        }
    }
    fn child()->Child {
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact","supervisor::tests::child_process_fixture"]).env(CHILD,std::process::id().to_string()).spawn().unwrap()
    }
    fn scope(task:&str)->Scope {Scope{user:"u".into(),device:"d".into(),page:"album".into(),action:"album.read".into(),task:task.into(),resource:"fixture".into()}}
    #[test]
    fn crash_then_failed_initialization_quarantines_and_falls_back() {
        let read=scope("task");let peer_read=scope("other");let mut policy=Policy::default();policy.grant(read.clone());policy.grant(peer_read.clone());
        let mut peer=AlbumRuntime::new().unwrap();let peer_ticket=peer.activate("画册",&policy,&peer_read).unwrap();
        let mut lease=Lease::new("task".into(),"original-first".into(),"round-robin".into()).unwrap();let token=lease.token();lease.submit(&token,"op".into(),"a".repeat(43)).unwrap();
        let saved=serde_json::to_vec(&("画册",&lease)).unwrap();let mut supervisor=AlbumSupervisor::new(&policy,read,"画册",child()).ok().unwrap();
        let mut attempts=Vec::new();let outcome=supervisor.wait_and_recover(&policy,|name|{attempts.push(name.to_owned());if name=="画册" {InitOutcome::Failed} else {InitOutcome::Ready(None)}});
        assert_eq!(outcome,Recovery::Recovered("紧凑".into()));assert_eq!(attempts,["画册","紧凑"]);
        assert_eq!(supervisor.selected(),"画册");assert!(supervisor.quarantined("画册"));assert!(!supervisor.quarantined("紧凑"));
        let png=b"\x89PNG\r\n\x1a\nfixture";assert!(std::str::from_utf8(&supervisor.render(&policy,&[png],1).unwrap()).unwrap().contains("<small>"));
        assert!(std::str::from_utf8(&peer.render(&peer_ticket,&policy,&[png],1).unwrap()).unwrap().contains("<figcaption>"));
        assert_eq!(serde_json::to_vec(&(supervisor.selected(),&lease)).unwrap(),saved);
        assert_eq!(lease.submit(&token,"op".into(),"a".repeat(43)),Err(Error::Pending));
        assert!(matches!(lease.write(),crate::handoff::Write::Submitted{..}));
        assert_eq!(supervisor.wait_and_recover(&policy,|_|panic!("unexpected restart")),Recovery::NoProcess);
    }
    #[test]
    fn uncertain_restart_blocks_fallback() {
        let read=scope("task");let mut policy=Policy::default();policy.grant(read.clone());
        let mut supervisor=AlbumSupervisor::new(&policy,read,"画册",child()).ok().unwrap();let mut attempts=0;
        assert_eq!(supervisor.wait_and_recover(&policy,|_|{attempts+=1;InitOutcome::Uncertain}),Recovery::Blocked);
        assert_eq!(attempts,1);assert_eq!(supervisor.wait_and_recover(&policy,|_|panic!("unexpected restart")),Recovery::Blocked);
        assert!(supervisor.render(&policy,&[b"\x89PNG\r\n\x1a\nfixture"],1).is_err());
    }
}
