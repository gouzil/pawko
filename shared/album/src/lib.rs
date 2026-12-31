//! Album state and authorization boundary shared by native hosts.
//! The host owns storage, serialization and the actual export operation.
#[cfg(test)]
extern crate self as pawko_album;
#[cfg(test)]
mod legacy_contract_tests;
#[cfg(test)]
mod d_scenarios;
pub mod services;
pub mod discovery;
pub mod lifecycle;
pub mod interaction;
pub mod model_service;
pub mod voice_service;
pub mod tool_service;
pub mod checklist;
pub mod commands;
pub mod interview;
#[cfg(any(test, feature = "experimental-memory"))]
pub mod memory;
pub mod supervisor;
pub mod handoff;
pub mod render;
#[cfg(any(test, feature = "experimental-native-import"))]
pub mod import;
pub mod ffi;
pub mod task;
pub mod task_view;
pub mod session;
pub mod scheduler;
pub mod agent;
#[cfg(any(test, all(debug_assertions, feature = "experimental-p08-fixture")))]
#[cfg_attr(not(test), allow(dead_code))]
mod mock_auth;
#[cfg(any(test, feature = "experimental-native-vault"))]
pub mod vault;
use serde::{Deserialize, Serialize};
#[path = "../vendor/policy.rs"]
pub mod policy;
use policy::{Permit, Policy, Scope};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status { Review, Running, Paused, PausePending, StopUnconfirmed, WaitingTransfer, AuthorizationRequired, Verifying, Done, Cancelled, Failed }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt { pub digest: String }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub task_id: String,
    pub owner_id: String,
    pub executing_device: String,
    pub term: u64,
    pub revision: u64,
    pub view_id: String,
    pub status: Status,
    pub cover: u32,
    pub count: u32,
    pub confirmed: bool,
    pub receipt: Option<Receipt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Intent {
    SelectCover { task_id: String, expected_term: u64, expected_revision: u64, view_id: String, cover: u32 },
    ConfirmExport { task_id: String, expected_term: u64, expected_revision: u64, view_id: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostAction { SelectCover { task_id: String, cover: u32 }, ConfirmExport { task_id: String } }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error { InvalidSnapshot, ScopeMismatch, NotAuthorized, Stale, NotReviewing, InvalidCover, Revoked, AlreadySubmitted, CheckpointFailed }

pub enum Decision { Apply(Authorized), AlreadyAccepted, AlreadyComplete(Receipt) }

pub struct Authorized { permit: Permit, scope: Scope, snapshot: Snapshot, action: HostAction }

impl Authorized {
    /// The host must hold the same lock through this check and the side-effect submission.
    pub fn recheck<'a>(&'a self, policy: &Policy, current: &Snapshot) -> Result<&'a HostAction, Error> {
        if !policy.current(&self.permit, &self.scope) { return Err(Error::Revoked); }
        if current.task_id != self.scope.task || current.owner_id != self.scope.user ||
            current.executing_device != self.scope.device { return Err(Error::ScopeMismatch); }
        if current != &self.snapshot { return Err(Error::Stale); }
        if !matches!(current.status, Status::Review | Status::Running | Status::Paused) || current.confirmed { return Err(Error::NotReviewing); }
        Ok(&self.action)
    }
}

/// A separate permit for the actual write, acquired only from trusted host permissions.
pub struct WriteAuthorized { permit: Permit, scope: Scope, snapshot: Snapshot }
impl WriteAuthorized {
    /// The executor must retain its lock through this check and the write submission.
    pub fn recheck(&self, policy: &Policy, current: &Snapshot) -> Result<(), Error> {
        if !policy.current(&self.permit, &self.scope) { return Err(Error::Revoked); }
        if current != &self.snapshot { return Err(Error::Stale); }
        if !write_state(&self.scope.action,current) { return Err(Error::NotReviewing); }
        Ok(())
    }
}
/// One in-memory write permit; the host holds its task lock through checkpoint and dispatch.
pub(crate) struct FencedWrite { write: WriteAuthorized, token: handoff::Token, task: String, operation: String }
impl FencedWrite {
    /// Consumes the permit even on failure; an uncertain operation must be reconciled.
    pub fn recheck(self, policy: &Policy, current: &Snapshot, lease: &handoff::Lease) -> Result<(), Error> {
        if lease.task() != self.task { return Err(Error::ScopeMismatch); }
        lease.check_dispatch(&self.token, &self.operation).map_err(|_| Error::Stale)?;
        self.write.recheck(policy, current)
    }
}
/// Checkpoint the submission before issuing its only in-memory write permit.
/// A checkpoint failure requires the host to stop the task and reload trusted storage.
pub(crate) fn authorize_fenced_write<F>(policy: &Policy, scope: &Scope, state: &Snapshot, lease: &mut handoff::Lease, token: &handoff::Token, operation: &str, digest: &str, checkpoint: F) -> Result<FencedWrite, Error>
where F: FnOnce(&handoff::Lease) -> Result<(), ()> {
    if lease.task() != state.task_id || scope.action != "export.write" { return Err(Error::ScopeMismatch); }
    let write = authorize_write(policy, scope, state)?;
    let mut next=lease.clone();
    next.submit(token, operation.into(), digest.into()).map_err(|e| match e {
        handoff::Error::Pending | handoff::Error::Complete => Error::AlreadySubmitted,
        _ => Error::Stale,
    })?;
    if checkpoint(&next).is_err() { lease.block(); return Err(Error::CheckpointFailed); }
    *lease=next;
    Ok(FencedWrite { write, token: token.clone(), task: state.task_id.clone(), operation: operation.into() })
}
/// A single-use write capability created only after the core has checkpointed and rechecked.
/// It cannot be retained beyond the synchronous host callback in safe Rust.
/// ```compile_fail
/// use pawko_album::{AlbumWriteHost, WritePermit};
/// use pawko_album::handoff::Lease;
/// struct BadHost { saved: Option<WritePermit<'static>> }
/// impl AlbumWriteHost for BadHost {
///     fn checkpoint(&mut self, _: &Lease) -> Result<(), ()> { Ok(()) }
///     fn recheck(&mut self) -> bool { true }
///     fn write_and_readback(&mut self, _: &str, permit: WritePermit<'_>) -> Result<String, ()> {
///         self.saved = Some(permit);
///         Ok(String::new())
///     }
/// }
/// ```
pub struct WritePermit<'a> { task:String, operation:String, digest:String, _call:std::marker::PhantomData<&'a mut ()> }
impl<'a> WritePermit<'a> {
    fn issue(_call:&'a mut (),task:&str,operation:&str,digest:&str)->Self {Self{task:task.into(),operation:operation.into(),digest:digest.into(),_call:std::marker::PhantomData}}
    pub fn matches(&self,task:&str,operation:&str,digest:&str)->bool {self.task==task && self.operation==operation && self.digest==digest}
}
/// Trusted, synchronous host callbacks. The host owns the task lock and the bound file.
pub trait AlbumWriteHost {
    fn checkpoint(&mut self, lease: &handoff::Lease) -> Result<(), ()>;
    fn recheck(&mut self) -> bool;
    fn write_and_readback(&mut self, operation: &str, permit:WritePermit<'_>) -> Result<String, ()>;
}
/// Direct low-level submission is not a public entry point.
/// ```compile_fail
/// use pawko_album::{execute_fenced_write, authorize_fenced_write};
/// ```
#[derive(Debug, PartialEq, Eq)]
pub enum WriteOutcome { Written, Denied, Unknown }
/// The host must bind the operation, task and digest to its own immutable pending write.
pub(crate) fn execute_fenced_write<H: AlbumWriteHost>(policy: &Policy, scope: &Scope, state: &Snapshot, lease: &mut handoff::Lease, token: &handoff::Token, operation: &str, digest: &str, host: &mut H) -> WriteOutcome {
    if digest.is_empty() || operation.is_empty() { return WriteOutcome::Denied; }
    let permit=match authorize_fenced_write(policy,scope,state,lease,token,operation,digest,|next|host.checkpoint(next)) {
        Ok(permit)=>permit,
        Err(Error::AlreadySubmitted | Error::CheckpointFailed)=>return WriteOutcome::Unknown,
        Err(_)=>return WriteOutcome::Denied,
    };
    if !host.recheck() || permit.recheck(policy,state,lease).is_err() { lease.block(); return WriteOutcome::Unknown; }
    let mut call=();
    let actual=match host.write_and_readback(operation,WritePermit::issue(&mut call,&state.task_id,operation,digest)) { Ok(actual)=>actual, Err(())=>{ lease.block(); return WriteOutcome::Unknown; } };
    if actual!=digest { lease.block(); return WriteOutcome::Unknown; }
    let mut next=lease.clone();
    if next.verified(token,operation,actual).is_err() || host.checkpoint(&next).is_err() { lease.block(); return WriteOutcome::Unknown; }
    if !host.recheck() { lease.block(); return WriteOutcome::Unknown; }
    *lease=next;
    WriteOutcome::Written
}
fn write_state(action: &str,state: &Snapshot) -> bool {
    match action {
        "export.write" => matches!(state.status, Status::Running | Status::Verifying),
        "export.copy" => state.status == Status::Done && state.receipt.as_ref().is_some_and(|r| !r.digest.is_empty()),
        _ => false,
    }
}
fn write_resource(action: &str,resource: &str) -> bool {
    match action {
        "export.write" => resource == "private-album",
        "export.copy" => resource.strip_prefix("dir-").is_some_and(|s| s.len() == 43 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')),
        _ => false,
    }
}
pub fn authorize_write(policy: &Policy, scope: &Scope, state: &Snapshot) -> Result<WriteAuthorized, Error> {
    if state.task_id.is_empty() || state.owner_id.is_empty() || state.executing_device.is_empty() ||
        state.term == 0 || state.term > 9_007_199_254_740_991 || state.view_id.is_empty() || state.count == 0 || state.count > 60 ||
        state.cover == 0 || state.cover > state.count { return Err(Error::InvalidSnapshot); }
    if scope.task != state.task_id || scope.user != state.owner_id || scope.device != state.executing_device ||
        scope.page != "album" || !write_resource(&scope.action,&scope.resource) { return Err(Error::ScopeMismatch); }
    if state.revision >= 9_007_199_254_740_991 ||
        (state.status == Status::Running && state.revision >= 9_007_199_254_740_990) { return Err(Error::InvalidSnapshot); }
    if !write_state(&scope.action,state) { return Err(Error::NotReviewing); }
    let permit=policy.authorize(scope).ok_or(Error::NotAuthorized)?;
    Ok(WriteAuthorized { permit, scope: scope.clone(), snapshot: state.clone() })
}

/// Decide from an authenticated host snapshot; never invent a completion receipt.
pub fn decide(policy: &Policy, scope: &Scope, state: &Snapshot, intent: &Intent) -> Result<Decision, Error> {
    if state.task_id.is_empty() || state.owner_id.is_empty() || state.executing_device.is_empty() ||
        state.term == 0 || state.term > 9_007_199_254_740_991 || state.revision > 9_007_199_254_740_991 ||
        state.view_id.is_empty() || state.count == 0 || state.count > 60 || state.cover == 0 || state.cover > state.count ||
        (state.status == Status::Done && state.receipt.as_ref().map_or(true, |r| r.digest.is_empty())) {
        return Err(Error::InvalidSnapshot);
    }
    let (task, term, revision, view_id, action_name) = match intent {
        Intent::SelectCover { task_id, expected_term, expected_revision, view_id, .. } => (task_id, *expected_term, *expected_revision, view_id, "cover.select"),
        Intent::ConfirmExport { task_id, expected_term, expected_revision, view_id } => (task_id, *expected_term, *expected_revision, view_id, "export.confirm"),
    };
    if view_id != &state.view_id || term != state.term { return Err(Error::Stale); }
    if task != &state.task_id || scope.task != state.task_id || scope.user != state.owner_id ||
        scope.device != state.executing_device || scope.page != "album" || scope.action != action_name {
        return Err(Error::ScopeMismatch);
    }
    let permit = policy.authorize(scope).ok_or(Error::NotAuthorized)?;
    if matches!(intent, Intent::ConfirmExport { .. }) && state.confirmed {
        return match (&state.status, &state.receipt) {
            (Status::Done, Some(receipt)) => Ok(Decision::AlreadyComplete(receipt.clone())),
            _ => Ok(Decision::AlreadyAccepted),
        };
    }
    if revision != state.revision { return Err(Error::Stale); }
    if state.revision >= 9_007_199_254_740_991 { return Err(Error::InvalidSnapshot); }
    if state.confirmed || match intent {
        Intent::ConfirmExport { .. } => state.status != Status::Review,
        Intent::SelectCover { .. } => !matches!(state.status, Status::Review | Status::Running | Status::Paused),
    } { return Err(Error::NotReviewing); }
    let action = match intent {
        Intent::SelectCover { cover, .. } => {
            if *cover == 0 || *cover > state.count { return Err(Error::InvalidCover); }
            HostAction::SelectCover { task_id: task.clone(), cover: *cover }
        }
        Intent::ConfirmExport { .. } => HostAction::ConfirmExport { task_id: task.clone() },
    };
    Ok(Decision::Apply(Authorized { permit, scope: scope.clone(), snapshot: state.clone(), action }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot() -> Snapshot { Snapshot { task_id:"task".into(), owner_id:"user".into(), executing_device:"mac".into(), term:1, revision:4, view_id:"session".into(), status:Status::Review, cover:1, count:3, confirmed:false, receipt:None } }
    fn scope(action:&str) -> Scope { Scope { user:"user".into(), device:"mac".into(), page:"album".into(), action:action.into(), task:"task".into(), resource:"vault".into() } }
    #[test]
    fn validates_user_revision_and_revocation() {
        let mut policy=Policy::default(); let s=scope("cover.select"); let state=snapshot();
        let i=Intent::SelectCover { task_id:"task".into(), expected_term:1, expected_revision:4, view_id:"session".into(), cover:2 };
        assert!(matches!(decide(&policy,&s,&state,&i),Err(Error::NotAuthorized)));
        assert!(policy.grant(s.clone()));
        let permit=match decide(&policy,&s,&state,&i).unwrap(){Decision::Apply(v)=>v,_=>panic!()};
        assert!(matches!(permit.recheck(&policy,&state),Ok(HostAction::SelectCover { cover:2,.. })));
        let mut other=state.clone();other.owner_id="other".into();
        assert!(matches!(permit.recheck(&policy,&other),Err(Error::ScopeMismatch)));
        other=state.clone();other.view_id="old-view".into();
        assert!(matches!(permit.recheck(&policy,&other),Err(Error::Stale)));
        other=state.clone();other.term+=1;
        assert!(matches!(permit.recheck(&policy,&other),Err(Error::Stale)));
        other=state.clone();other.revision+=1;
        assert!(matches!(permit.recheck(&policy,&other),Err(Error::Stale)));
        policy.revoke(&s);
        assert!(matches!(permit.recheck(&policy,&state),Err(Error::Revoked)));
    }
    #[test]
    fn repeated_confirmation_never_fabricates_a_receipt() {
        let mut policy=Policy::default();let s=scope("export.confirm");policy.grant(s.clone());
        let intent=Intent::ConfirmExport { task_id:"task".into(), expected_term:1, expected_revision:4, view_id:"session".into() };
        let mut state=snapshot();assert!(matches!(decide(&policy,&s,&state,&intent),Ok(Decision::Apply(_))));
        state.confirmed=true;state.status=Status::Verifying;state.revision=5;
        assert!(matches!(decide(&policy,&s,&state,&intent),Ok(Decision::AlreadyAccepted)));
        state.status=Status::Done;
        assert!(matches!(decide(&policy,&s,&state,&intent),Err(Error::InvalidSnapshot)));
        state.receipt=Some(Receipt{digest:"verified".into()});
        assert!(matches!(decide(&policy,&s,&state,&intent),Ok(Decision::AlreadyComplete(_))));
    }
    #[test]
    fn rejects_old_view_term_and_version_overflow() {
        let mut policy=Policy::default();let s=scope("export.confirm");policy.grant(s.clone());
        let mut state=snapshot();
        let old=Intent::ConfirmExport { task_id:"task".into(), expected_term:1, expected_revision:4, view_id:"old".into() };
        assert!(matches!(decide(&policy,&s,&state,&old),Err(Error::Stale)));
        let old_term=Intent::ConfirmExport { task_id:"task".into(), expected_term:2, expected_revision:4, view_id:"session".into() };
        assert!(matches!(decide(&policy,&s,&state,&old_term),Err(Error::Stale)));
        state.revision=9_007_199_254_740_991;
        let max=Intent::ConfirmExport { task_id:"task".into(), expected_term:1, expected_revision:state.revision, view_id:"session".into() };
        assert!(matches!(decide(&policy,&s,&state,&max),Err(Error::InvalidSnapshot)));
    }
    #[test]
    fn write_is_rechecked_after_revocation_or_state_change() {
        let mut policy=Policy::default();let mut s=scope("export.write");s.resource="private-album".into();policy.grant(s.clone());
        let mut state=snapshot();state.status=Status::Running;state.confirmed=true;
        let permit=authorize_write(&policy,&s,&state).unwrap();
        assert_eq!(permit.recheck(&policy,&state),Ok(()));
        let mut changed=state.clone();changed.revision+=1;
        assert_eq!(permit.recheck(&policy,&changed),Err(Error::Stale));
        policy.revoke(&s);
        assert_eq!(permit.recheck(&policy,&state),Err(Error::Revoked));
    }
    #[test]
    fn fenced_write_checkpoints_once_and_rejects_old_writers() {
        let mut policy=Policy::default(); let mut scope=scope("export.write"); scope.resource="private-album".into(); policy.grant(scope.clone());
        let mut state=snapshot(); state.status=Status::Running; state.confirmed=true;
        let mut lease=handoff::Lease::new("task".into(),"agent-a".into(),"scheduler-a".into()).unwrap();
        let token=lease.token();
        let clean=serde_json::to_string(&lease).unwrap();
        assert!(matches!(authorize_fenced_write(&policy,&scope,&state,&mut lease,&token,"op",&"a".repeat(43),|_|Err(())),Err(Error::CheckpointFailed)));
        assert_eq!(lease.write(),&handoff::Write::Ready);
        assert!(matches!(authorize_fenced_write(&policy,&scope,&state,&mut lease,&token,"op",&"a".repeat(43),|_|Ok(())),Err(Error::Stale)));
        assert_eq!(lease.switch_scheduler("new".into()),Err(handoff::Error::Blocked));
        let mut lease:handoff::Lease=serde_json::from_str(&clean).unwrap();
        let token=lease.token();
        let mut saved=String::new();
        let permit=authorize_fenced_write(&policy,&scope,&state,&mut lease,&token,"op",&"a".repeat(43),|next|{saved=serde_json::to_string(next).unwrap();Ok(())}).unwrap();
        let mut restored:handoff::Lease=serde_json::from_str(&saved).unwrap();
        let current=restored.token();
        assert!(matches!(authorize_fenced_write(&policy,&scope,&state,&mut restored,&current,"op",&"a".repeat(43),|_|Ok(())),Err(Error::AlreadySubmitted)));
        lease.switch_scheduler("scheduler-b".into()).unwrap();
        assert_eq!(permit.recheck(&policy,&state,&lease),Err(Error::Stale));
        let current=lease.token();
        assert!(matches!(authorize_fenced_write(&policy,&scope,&state,&mut lease,&current,"op",&"a".repeat(43),|_|Ok(())),Err(Error::AlreadySubmitted)));
        let mut lease=handoff::Lease::new("task".into(),"agent".into(),"scheduler".into()).unwrap();
        let current=lease.token();
        let permit=authorize_fenced_write(&policy,&scope,&state,&mut lease,&current,"ok",&"a".repeat(43),|_|Ok(())).unwrap();
        assert_eq!(permit.recheck(&policy,&state,&lease),Ok(()));
        assert!(matches!(authorize_fenced_write(&policy,&scope,&state,&mut lease,&current,"ok",&"a".repeat(43),|_|Ok(())),Err(Error::AlreadySubmitted)));
        let mut lease=handoff::Lease::new("task".into(),"agent".into(),"scheduler".into()).unwrap();
        let current=lease.token();
        let permit=authorize_fenced_write(&policy,&scope,&state,&mut lease,&current,"op2",&"a".repeat(43),|_|Ok(())).unwrap();
        policy.revoke(&scope);
        assert_eq!(permit.recheck(&policy,&state,&lease),Err(Error::Revoked));
    }
    #[test]
    fn synchronous_host_writes_real_file_once_and_reads_it_back() {
        use std::io::Write;
        use sha2::{Digest,Sha256};
        use base64::{Engine as _,engine::general_purpose::URL_SAFE_NO_PAD};
        struct Host { path: std::path::PathBuf, saved: String, writes: usize }
        impl AlbumWriteHost for Host {
            fn checkpoint(&mut self, lease:&handoff::Lease)->Result<(),()> { self.saved=serde_json::to_string(lease).map_err(|_|())?; Ok(()) }
            fn recheck(&mut self)->bool { true }
            fn write_and_readback(&mut self, operation:&str, _permit:WritePermit<'_>)->Result<String,()> {
                if operation!="op" {return Err(());}
                let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&self.path).map_err(|_|())?;
                file.write_all(b"synthetic album").map_err(|_|())?; file.sync_all().map_err(|_|())?;
                self.writes+=1;
                let bytes=std::fs::read(&self.path).map_err(|_|())?;
                Ok(URL_SAFE_NO_PAD.encode(Sha256::digest(bytes)))
            }
        }
        let path=std::env::temp_dir().join(format!("pawko-fenced-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let digest=URL_SAFE_NO_PAD.encode(Sha256::digest(b"synthetic album"));
        let mut host=Host {path:path.clone(),saved:String::new(),writes:0};
        let mut policy=Policy::default();let mut scope=scope("export.write");scope.resource="private-album".into();policy.grant(scope.clone());
        let mut state=snapshot();state.status=Status::Running;state.confirmed=true;
        let mut lease=handoff::Lease::new("task".into(),"agent".into(),"scheduler".into()).unwrap();let token=lease.token();
        assert_eq!(execute_fenced_write(&policy,&scope,&state,&mut lease,&token,"op",&digest,&mut host),WriteOutcome::Written);
        assert_eq!(host.writes,1);assert_eq!(std::fs::read(&path).unwrap(),b"synthetic album");
        let mut reopened:handoff::Lease=serde_json::from_str(&host.saved).unwrap();let current=reopened.token();
        assert_eq!(execute_fenced_write(&policy,&scope,&state,&mut reopened,&current,"op",&digest,&mut host),WriteOutcome::Unknown);
        assert_eq!(host.writes,1);std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn uncertain_checkpoint_reloads_submitted_instead_of_issuing_again() {
        let mut policy=Policy::default(); let mut scope=scope("export.write"); scope.resource="private-album".into(); policy.grant(scope.clone());
        let mut state=snapshot(); state.status=Status::Running; state.confirmed=true;
        let mut lease=handoff::Lease::new("task".into(),"agent".into(),"scheduler".into()).unwrap();
        let token=lease.token(); let mut durable=String::new();
        assert!(matches!(authorize_fenced_write(&policy,&scope,&state,&mut lease,&token,"op",&"a".repeat(43),|next| {
            durable=serde_json::to_string(next).unwrap(); Err(())
        }),Err(Error::CheckpointFailed)));
        assert_eq!(lease.check(&token),Err(handoff::Error::Blocked));
        let mut recovered:handoff::Lease=serde_json::from_str(&durable).unwrap();
        let token=recovered.token();
        assert!(matches!(authorize_fenced_write(&policy,&scope,&state,&mut recovered,&token,"op",&"a".repeat(43),|_|Ok(())),Err(Error::AlreadySubmitted)));
        assert!(matches!(recovered.write(),handoff::Write::Submitted { operation,.. } if operation=="op"));
    }
    #[test]
    fn external_copy_requires_a_completed_verified_result_and_current_grant() {
        let mut policy=Policy::default();let mut s=scope("export.copy");s.resource="private-album".into();policy.grant(s.clone());
        let mut state=snapshot();state.status=Status::Done;state.receipt=Some(Receipt{digest:"verified".into()});
        assert!(matches!(authorize_write(&policy,&s,&state),Err(Error::ScopeMismatch)));
        s.resource=format!("dir-{}", "a".repeat(43));policy.grant(s.clone());
        state.receipt=None;
        assert!(matches!(authorize_write(&policy,&s,&state),Err(Error::NotReviewing)));
        state.receipt=Some(Receipt{digest:"verified".into()});
        let permit=authorize_write(&policy,&s,&state).unwrap();
        assert_eq!(permit.recheck(&policy,&state),Ok(()));
        policy.revoke(&s);
        assert_eq!(permit.recheck(&policy,&state),Err(Error::Revoked));
    }
    #[test]
    fn wire_format_is_strict_and_round_trips() {
        let intent=Intent::SelectCover{task_id:"task".into(),expected_term:1,expected_revision:4,view_id:"session".into(),cover:2};
        let json=serde_json::to_string(&intent).unwrap();
        assert_eq!(serde_json::from_str::<Intent>(&json).unwrap(),intent);
        assert!(serde_json::from_str::<Intent>(r#"{"type":"confirm_export","task_id":"task","expected_revision":4,"extra":true}"#).is_err());
    }
}
