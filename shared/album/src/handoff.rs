//! Durable task handoff primitives; the host must serialize and checkpoint each transition.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lease {
    task: String,
    agent: String,
    scheduler: String,
    agent_epoch: u64,
    scheduler_epoch: u64,
    write: Write,
    #[serde(skip)] blocked: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum Write { Ready, Submitted { operation: String, digest: String, agent_epoch: u64, scheduler_epoch: u64 }, Verified { operation: String, digest: String } }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Token { task: String, agent_epoch: u64, scheduler_epoch: u64 }
#[derive(Debug, PartialEq, Eq)]
pub enum Error { Invalid, Stale, Pending, Complete, Blocked }

fn valid_digest(digest:&str)->bool { digest.len()==43 && digest.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'_' || c==b'-') }

impl Lease {
    pub fn new(task: String, agent: String, scheduler: String) -> Result<Self, Error> {
        if task.is_empty() || agent.is_empty() || scheduler.is_empty() || task.len()>256 || agent.len()>256 || scheduler.len()>256 { return Err(Error::Invalid); }
        Ok(Self { task, agent, scheduler, agent_epoch: 1, scheduler_epoch: 1, write: Write::Ready, blocked: false })
    }
    pub fn task(&self) -> &str { &self.task }
    pub fn agent(&self) -> &str { &self.agent }
    pub fn scheduler(&self) -> &str { &self.scheduler }
    pub fn write(&self) -> &Write { &self.write }
    pub fn token(&self) -> Token { Token { task: self.task.clone(), agent_epoch: self.agent_epoch, scheduler_epoch: self.scheduler_epoch } }
    pub fn check(&self, token: &Token) -> Result<(), Error> { if self.blocked { Err(Error::Blocked) } else if *token == self.token() { Ok(()) } else { Err(Error::Stale) } }
    pub(crate) fn block(&mut self) { self.blocked=true; }
    pub fn switch_agent(&mut self, name: String) -> Result<(), Error> {
        if self.blocked { return Err(Error::Blocked); }
        if name.is_empty() || name.len()>256 { return Err(Error::Invalid); }
        let epoch = self.agent_epoch.checked_add(1).ok_or(Error::Invalid)?;
        self.agent = name; self.agent_epoch = epoch; Ok(())
    }
    pub fn switch_scheduler(&mut self, name: String) -> Result<(), Error> {
        if self.blocked { return Err(Error::Blocked); }
        if name.is_empty() || name.len()>256 { return Err(Error::Invalid); }
        let epoch = self.scheduler_epoch.checked_add(1).ok_or(Error::Invalid)?;
        self.scheduler = name; self.scheduler_epoch = epoch; Ok(())
    }
    /// Persist Submitted before dispatch. An unknown result must never reset this state.
    pub fn submit(&mut self, token: &Token, operation: String, digest: String) -> Result<(), Error> {
        self.check(token)?;
        if operation.is_empty() || operation.len()>128 || !valid_digest(&digest) { return Err(Error::Invalid); }
        match self.write { Write::Ready => {}, Write::Submitted { .. } => return Err(Error::Pending), Write::Verified { .. } => return Err(Error::Complete) }
        self.write = Write::Submitted { operation, digest, agent_epoch: self.agent_epoch, scheduler_epoch: self.scheduler_epoch }; Ok(())
    }
    /// An operation dispatched under a previous generation can only be reconciled.
    pub fn check_dispatch(&self, token: &Token, operation: &str) -> Result<(), Error> {
        self.check(token)?;
        match &self.write {
            Write::Submitted { operation: current, agent_epoch, scheduler_epoch, .. }
                if current == operation && *agent_epoch == token.agent_epoch && *scheduler_epoch == token.scheduler_epoch => Ok(()),
            _ => Err(Error::Stale),
        }
    }
    /// Only a trusted host's readback may provide the digest; stale callbacks are rejected.
    pub fn verified(&mut self, token: &Token, operation: &str, digest: String) -> Result<(), Error> {
        self.check(token)?;
        if !valid_digest(&digest) { return Err(Error::Invalid); }
        match &self.write {
            Write::Submitted { operation: current, digest: expected, .. } if current == operation && expected == &digest => {},
            Write::Verified { .. } => return Err(Error::Complete),
            _ => return Err(Error::Invalid),
        }
        self.write = Write::Verified { operation: operation.into(), digest }; Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_rejects_old_writer_and_unknown_survives_restart() {
        let mut lease = Lease::new("album".into(), "a".into(), "s".into()).unwrap();
        let old = lease.token();
        let encoded=serde_json::to_string(&old).unwrap();
        assert_eq!(serde_json::from_str::<Token>(&encoded).unwrap(),old);
        assert!(serde_json::from_str::<Token>(r#"{"task":"album","agent_epoch":1,"scheduler_epoch":1,"extra":true}"#).is_err());
        lease.submit(&old, "export".into(), "a".repeat(43)).unwrap();
        lease.switch_agent("b".into()).unwrap();
        lease.switch_scheduler("t".into()).unwrap();
        assert_eq!(lease.verified(&old, "export", "a".repeat(43)), Err(Error::Stale));
        let serialized = serde_json::to_string(&lease).unwrap();
        let mut restored: Lease = serde_json::from_str(&serialized).unwrap();
        let current = restored.token();
        assert_eq!(restored.submit(&current, "export".into(), "a".repeat(43)), Err(Error::Pending));
        assert_eq!(restored.check_dispatch(&current, "export"), Err(Error::Stale));
        assert_eq!(restored.verified(&current, "wrong", "a".repeat(43)), Err(Error::Invalid));
        assert_eq!(restored.verified(&current, "export", "b".repeat(43)), Err(Error::Invalid));
        restored.verified(&current, "export", "a".repeat(43)).unwrap();
        assert_eq!(restored.submit(&current, "export".into(), "a".repeat(43)), Err(Error::Complete));
        assert_eq!(restored.verified(&current, "export", "a".repeat(43)), Err(Error::Complete));
    }
}
