//! Album state and authorization boundary shared by native hosts.
//! The host owns storage, serialization and the actual export operation.
use serde::{Deserialize, Serialize};
#[path = "../vendor/policy.rs"]
pub mod policy;
use policy::{Permit, Policy, Scope};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status { Review, Running, Paused, PausePending, StopUnconfirmed, Verifying, Done, Failed }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt { pub digest: String }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub task_id: String,
    pub owner_id: String,
    pub executing_device: String,
    pub revision: u64,
    pub status: Status,
    pub cover: u32,
    pub count: u32,
    pub confirmed: bool,
    pub receipt: Option<Receipt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Intent {
    SelectCover { task_id: String, expected_revision: u64, cover: u32 },
    ConfirmExport { task_id: String, expected_revision: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostAction { SelectCover { task_id: String, cover: u32 }, ConfirmExport { task_id: String } }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error { InvalidSnapshot, ScopeMismatch, NotAuthorized, Stale, NotReviewing, InvalidCover, Revoked }

pub enum Decision { Apply(Authorized), AlreadyAccepted, AlreadyComplete(Receipt) }

pub struct Authorized { permit: Permit, scope: Scope, snapshot: Snapshot, action: HostAction }

impl Authorized {
    /// The host must hold the same lock through this check and the side-effect submission.
    pub fn recheck<'a>(&'a self, policy: &Policy, current: &Snapshot) -> Result<&'a HostAction, Error> {
        if !policy.current(&self.permit, &self.scope) { return Err(Error::Revoked); }
        if current.task_id != self.scope.task || current.owner_id != self.scope.user ||
            current.executing_device != self.scope.device { return Err(Error::ScopeMismatch); }
        if current != &self.snapshot { return Err(Error::Stale); }
        if current.status != Status::Review || current.confirmed { return Err(Error::NotReviewing); }
        Ok(&self.action)
    }
}

/// Decide from an authenticated host snapshot; never invent a completion receipt.
pub fn decide(policy: &Policy, scope: &Scope, state: &Snapshot, intent: &Intent) -> Result<Decision, Error> {
    if state.task_id.is_empty() || state.owner_id.is_empty() || state.executing_device.is_empty() ||
        state.count == 0 || state.cover == 0 || state.cover > state.count ||
        (state.status == Status::Done && state.receipt.as_ref().map_or(true, |r| r.digest.is_empty())) {
        return Err(Error::InvalidSnapshot);
    }
    let (task, revision, action_name) = match intent {
        Intent::SelectCover { task_id, expected_revision, .. } => (task_id, *expected_revision, "cover.select"),
        Intent::ConfirmExport { task_id, expected_revision } => (task_id, *expected_revision, "export.confirm"),
    };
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
    if state.status != Status::Review || state.confirmed { return Err(Error::NotReviewing); }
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
    fn snapshot() -> Snapshot { Snapshot { task_id:"task".into(), owner_id:"user".into(), executing_device:"mac".into(), revision:4, status:Status::Review, cover:1, count:3, confirmed:false, receipt:None } }
    fn scope(action:&str) -> Scope { Scope { user:"user".into(), device:"mac".into(), page:"album".into(), action:action.into(), task:"task".into(), resource:"vault".into() } }
    #[test]
    fn validates_user_revision_and_revocation() {
        let mut policy=Policy::default(); let s=scope("cover.select"); let state=snapshot();
        let i=Intent::SelectCover { task_id:"task".into(), expected_revision:4, cover:2 };
        assert!(matches!(decide(&policy,&s,&state,&i),Err(Error::NotAuthorized)));
        assert!(policy.grant(s.clone()));
        let permit=match decide(&policy,&s,&state,&i).unwrap(){Decision::Apply(v)=>v,_=>panic!()};
        assert!(matches!(permit.recheck(&policy,&state),Ok(HostAction::SelectCover { cover:2,.. })));
        let mut other=state.clone();other.owner_id="other".into();
        assert!(matches!(permit.recheck(&policy,&other),Err(Error::ScopeMismatch)));
        other=state.clone();other.revision+=1;
        assert!(matches!(permit.recheck(&policy,&other),Err(Error::Stale)));
        policy.revoke(&s);
        assert!(matches!(permit.recheck(&policy,&state),Err(Error::Revoked)));
    }
    #[test]
    fn repeated_confirmation_never_fabricates_a_receipt() {
        let mut policy=Policy::default();let s=scope("export.confirm");policy.grant(s.clone());
        let intent=Intent::ConfirmExport { task_id:"task".into(), expected_revision:4 };
        let mut state=snapshot();assert!(matches!(decide(&policy,&s,&state,&intent),Ok(Decision::Apply(_))));
        state.confirmed=true;state.status=Status::Verifying;state.revision=5;
        assert!(matches!(decide(&policy,&s,&state,&intent),Ok(Decision::AlreadyAccepted)));
        state.status=Status::Done;
        assert!(matches!(decide(&policy,&s,&state,&intent),Err(Error::InvalidSnapshot)));
        state.receipt=Some(Receipt{digest:"verified".into()});
        assert!(matches!(decide(&policy,&s,&state,&intent),Ok(Decision::AlreadyComplete(_))));
    }
    #[test]
    fn wire_format_is_strict_and_round_trips() {
        let intent=Intent::SelectCover{task_id:"task".into(),expected_revision:4,cover:2};
        let json=serde_json::to_string(&intent).unwrap();
        assert_eq!(serde_json::from_str::<Intent>(&json).unwrap(),intent);
        assert!(serde_json::from_str::<Intent>(r#"{"type":"confirm_export","task_id":"task","expected_revision":4,"extra":true}"#).is_err());
    }
}
