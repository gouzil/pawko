//! Synthetic-only authentication; never compiled into a normal library build.
use std::collections::HashSet;
use crate::policy::{Permit,Policy,Scope};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Response {Missing,Timeout,Denied,Approved}
#[derive(Debug,PartialEq,Eq)]
pub enum Refusal {Missing,Timeout,Denied,Directory,Replay}
#[derive(Default)]
pub struct MockAuth {seen:HashSet<String>}
pub struct Grant {scope:Scope,permit:Permit,request:String}
impl MockAuth {
    /// The test host supplies the response; this never authenticates a real person.
    pub fn challenge(&mut self,policy:&Policy,scope:&Scope,request:&str,response:Response)->Result<Grant,Refusal> {
        if request.is_empty() || !self.seen.insert(request.into()) {return Err(Refusal::Replay);}
        match response {Response::Missing=>return Err(Refusal::Missing),Response::Timeout=>return Err(Refusal::Timeout),Response::Denied=>return Err(Refusal::Denied),Response::Approved=>{}}
        if scope.page!="album" || scope.action!="export.write" || scope.resource!="private-album" {return Err(Refusal::Directory);}
        let permit=policy.authorize(scope).ok_or(Refusal::Directory)?;
        Ok(Grant{scope:scope.clone(),permit,request:request.into()})
    }
}
impl Grant {
    pub fn current(&self,policy:&Policy,scope:&Scope,request:&str)->bool {
        self.request==request && &self.scope==scope && policy.current(&self.permit,scope)
    }
}
