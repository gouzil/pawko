//! Built-in task selection only. Dispatch remains subject to task authorization and fencing.
use crate::{handoff::Write,task::AlbumTask,Status};

pub struct Candidate<'a> { pub task:&'a AlbumTask, pub priority:u8 }
fn ready(candidate:&Candidate<'_>,scheduler:&str)->bool {
    let lease=candidate.task.lease();
    candidate.task.session_live() && candidate.task.lease().scheduler()==scheduler && candidate.task.scheduler_version()==Some(1) && candidate.task.snapshot().status==Status::Running && matches!(lease.write(),Write::Ready) && lease.check(&lease.token()).is_ok()
}
pub trait Scheduler { fn choose(&mut self,tasks:&[Candidate<'_>])->Option<usize>; }

#[derive(Default)]
pub struct RoundRobin {cursor:usize}
impl Scheduler for RoundRobin {
    fn choose(&mut self,tasks:&[Candidate<'_>])->Option<usize> {
        if tasks.is_empty() {return None;}
        for offset in 0..tasks.len() {
            let index=(self.cursor+offset)%tasks.len();
            if ready(&tasks[index],"round-robin") {self.cursor=(index+1)%tasks.len();return Some(index);}
        }
        None
    }
}
#[derive(Default)]
pub struct Priority;
impl Scheduler for Priority {
    fn choose(&mut self,tasks:&[Candidate<'_>])->Option<usize> {
        tasks.iter().enumerate().filter(|(_,task)|ready(task,"priority")).max_by_key(|(index,task)|(task.priority,std::cmp::Reverse(*index))).map(|(index,_)|index)
    }
}

/// Resolve only the compiled-in scheduler capability and exact interface version.
pub fn built_in(package:&str,version:u32)->Option<Box<dyn Scheduler>> {
    use crate::services::{Capability,Registry,Service};
    let capability=Capability{name:"task.scheduler".into(),version:1};
    let mut registry=Registry::default();
    for name in ["round-robin","priority"] {
        registry.register(Service{package:name.into(),capability:capability.clone(),required:vec![],optional:vec![]}).ok()?;
    }
    let requested=Capability{name:capability.name.clone(),version};
    let bindings=std::collections::HashMap::from([(requested.clone(),package.to_owned())]);
    registry.resolve(&requested,&bindings).ok()?;
    match package {"round-robin"=>Some(Box::new(RoundRobin::default())),"priority"=>Some(Box::new(Priority)),_=>None}
}
