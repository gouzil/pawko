//! Trusted-host input contract for the two incomplete revision-3 handoffs.
//!
//! This is an isolated fixture boundary, not a credential or production authority.
//! A real host must obtain the current authorization generation from its unlocked
//! session/consent state and the unique commit plus interview ownership proof from
//! independently protected durable storage. The fixture reads two host-owned files
//! and a simulated current authorization from the process environment.

use super::*;
use crate::{
    handoff::Token,
    interview::{Phase, Segment, Transcript},
    policy::Scope,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write as _};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub(crate) const MATERIAL_SCOPE: &str = "received-selection";
pub(crate) const INTERVIEW_TASK: &str = "interview-synthetic";
pub(crate) const INTERVIEW_RESOURCE: &str = "synthetic-interview";
// The fixture simulates one handoff-time authorization generation.
pub(crate) const HANDOFF_EPOCH: u64 = 1;
const LIMIT: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HandoffBinding {
    /// Unique durable commit record for this one handoff.
    pub(crate) handoff_id: String,
    pub(crate) material_scope: String,
    pub(crate) material_digest: String,
    pub(crate) revocation_epoch: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CurrentAuthorization {
    pub(crate) binding: HandoffBinding,
    pub(crate) session_id: String,
    pub(crate) grant_id: String,
    pub(crate) grant_source: String,
    /// Current trusted revocation generation; must match the binding.
    pub(crate) grant_generation: u64,
    pub(crate) expires_at: u64,
    pub(crate) now: u64,
    pub(crate) user: String,
    pub(crate) device: String,
    pub(crate) task: String,
    pub(crate) resource: String,
    pub(crate) page: String,
    pub(crate) action: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HandoffCommit {
    pub(crate) binding: HandoffBinding,
    pub(crate) task: String,
    pub(crate) operation: String,
    pub(crate) executor: String,
    pub(crate) from_agent: String,
    pub(crate) to_agent: String,
    pub(crate) from_revision: u64,
    pub(crate) to_revision: u64,
    pub(crate) retired_token_digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InterviewOwnership {
    pub(crate) binding: HandoffBinding,
    pub(crate) session_user: String,
    pub(crate) session_device: String,
    pub(crate) session_task: String,
    pub(crate) session_resource: String,
    pub(crate) prefix_revision: u64,
    pub(crate) phase: Phase,
    pub(crate) segments: Vec<String>,
    pub(crate) prefix_digest: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct HandoffHostInput {
    pub(crate) authorization: Option<CurrentAuthorization>,
    pub(crate) commit: Option<HandoffCommit>,
    pub(crate) interview: Option<InterviewOwnership>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Blocked {
    pub(crate) missing: Vec<&'static str>,
    pub(crate) conflict: bool,
}

impl Blocked {
    fn missing(missing: Vec<&'static str>) -> Self {
        Self {
            missing,
            conflict: false,
        }
    }

    fn conflict() -> Self {
        Self {
            missing: Vec::new(),
            conflict: true,
        }
    }
}

pub(crate) fn missing(input: &HandoffHostInput) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if input.authorization.is_none() {
        missing.push("authorization");
    }
    if input.commit.is_none() {
        missing.push("commit");
    }
    if input.interview.is_none() {
        missing.push("interview");
    }
    missing
}

fn valid_handoff(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid_digest(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(super) fn valid_binding(binding: &HandoffBinding) -> bool {
    valid_handoff(&binding.handoff_id)
        && binding.material_scope == MATERIAL_SCOPE
        && binding.material_digest == EXPECTED
        && binding.revocation_epoch > 0
}

pub(crate) fn retired_token_digest(token: &Token) -> io::Result<String> {
    let bytes = serde_json::to_vec(token).map_err(|_| invalid())?;
    Ok(URL_SAFE_NO_PAD.encode(Sha256::digest(bytes)))
}

#[derive(Serialize)]
struct TranscriptPrefix<'a> {
    user: &'a str,
    device: &'a str,
    task: &'a str,
    resource: &'a str,
    revision: u64,
    phase: Phase,
    events: &'a [Segment],
}

fn transcript_prefix_digest(
    transcript: &Transcript,
    count: usize,
    revision: u64,
    phase: Phase,
) -> Option<String> {
    let value = serde_json::to_value(transcript).ok()?;
    let identity = value.get("identity")?.as_object()?;
    let user = identity.get("user")?.as_str()?;
    let device = identity.get("device")?.as_str()?;
    let task = identity.get("task")?.as_str()?;
    let resource = identity.get("resource")?.as_str()?;
    let events = transcript.events().get(..count)?;
    let prefix = TranscriptPrefix {
        user,
        device,
        task,
        resource,
        revision,
        phase,
        events,
    };
    let bytes = serde_json::to_vec(&prefix).ok()?;
    Some(URL_SAFE_NO_PAD.encode(Sha256::digest(bytes)))
}

fn validate_interview(proof: &InterviewOwnership, transcript: &Transcript) -> Result<(), Blocked> {
    if proof.session_user != "fixture-user"
        || proof.session_device != MAC
        || proof.session_task != INTERVIEW_TASK
        || proof.session_resource != INTERVIEW_RESOURCE
        || proof.segments.len() < 2
        || proof.prefix_revision != proof.segments.len() as u64
        || !valid_digest(&proof.prefix_digest)
    {
        return Err(Blocked::conflict());
    }
    let scope = Scope {
        user: proof.session_user.clone(),
        device: proof.session_device.clone(),
        page: "interview".into(),
        action: "transcript.write".into(),
        task: proof.session_task.clone(),
        resource: proof.session_resource.clone(),
    };
    if !transcript.bound_to(&scope) {
        return Err(Blocked::conflict());
    }
    if transcript.revision() < proof.prefix_revision
        || transcript.events().len() < proof.segments.len()
    {
        return Err(Blocked::conflict());
    }
    if transcript
        .events()
        .iter()
        .take(proof.segments.len())
        .map(|event| event.id.as_str())
        .ne(proof.segments.iter().map(String::as_str))
    {
        return Err(Blocked::conflict());
    }
    if transcript.revision() == proof.prefix_revision && transcript.phase() != proof.phase {
        return Err(Blocked::conflict());
    }
    if transcript_prefix_digest(
        transcript,
        proof.segments.len(),
        proof.prefix_revision,
        proof.phase,
    )
    .as_deref()
        != Some(proof.prefix_digest.as_str())
    {
        return Err(Blocked::conflict());
    }
    Ok(())
}

fn validate_parts<'a>(
    input: &'a HandoffHostInput,
    old_token: &Token,
    received_cover: u32,
    transcript: &Transcript,
) -> Result<(&'a CurrentAuthorization, &'a HandoffCommit, &'a InterviewOwnership), Blocked> {
    let missing = missing(input);
    if !missing.is_empty() {
        return Err(Blocked::missing(missing));
    }
    let authorization = input.authorization.as_ref().unwrap();
    let commit = input.commit.as_ref().unwrap();
    let interview = input.interview.as_ref().unwrap();
    if !valid_binding(&authorization.binding)
        || authorization.binding != commit.binding
        || commit.binding != interview.binding
    {
        return Err(Blocked::conflict());
    }
    if authorization.grant_generation == 0
        || authorization.grant_generation != authorization.binding.revocation_epoch
        || authorization.session_id.is_empty()
        || authorization.session_id.len() > 256
        || authorization.grant_id.is_empty()
        || authorization.grant_id.len() > 256
        || authorization.grant_source.is_empty()
        || authorization.grant_source.len() > 256
        || authorization.now == 0
        || authorization.expires_at <= authorization.now
        || authorization.user != "fixture-user"
        || authorization.device != MAC
        || authorization.task != ID
        || authorization.resource != "private-album"
        || authorization.page != "album"
        || authorization.action != "export.confirm"
    {
        return Err(Blocked::conflict());
    }
    let old_digest = retired_token_digest(old_token).map_err(|_| Blocked::conflict())?;
    if commit.task != ID
        || commit.operation != OP
        || commit.executor != MAC
        || commit.from_agent != "original-first"
        || commit.to_agent != "date-first"
        || commit.from_revision != 3
        || commit.to_revision != 4
        || commit.retired_token_digest != old_digest
        || crate::agent::built_in(&commit.to_agent, 1).is_none()
        || received_cover != 2
    {
        return Err(Blocked::conflict());
    }
    validate_interview(interview, transcript)?;
    Ok((authorization, commit, interview))
}

fn valid_task_common(task: &AlbumTask) -> bool {
    let state = task.snapshot();
    state.task_id == ID
        && state.owner_id == "fixture-user"
        && state.executing_device == MAC
        && state.term == 1
        && state.status == Status::Review
        && !state.confirmed
        && state.receipt.is_none()
        && state.cover == 2
        && state.count == 2
        && task.progress() == 2
        && !task.draft().is_empty()
        && task.draft().len() <= 16384
        && task.resource() == "private-album"
        && matches!(task.lease().write(), Write::Ready)
        && task.bound_preview_digest() == Some(EXPECTED)
        && task
            .plan()
            .is_some_and(|plan| plan.bound() && plan.valid(2) && plan.bound_to(&state))
}

/// Validate trusted host inputs for a revision-3 task still awaiting handoff recovery.
pub(crate) fn verify_pending(
    task: &AlbumTask,
    received_cover: u32,
    stored_old: &Token,
    transcript: &Transcript,
    input: &HandoffHostInput,
) -> Result<(), Blocked> {
    let state = task.snapshot();
    if !valid_task_common(task)
        || state.revision != 3
        || task.lease().agent() != "original-first"
        || task.lease().scheduler() != "round-robin"
        || task.lease().check(stored_old) != Ok(())
    {
        return Err(Blocked::conflict());
    }
    validate_parts(input, stored_old, received_cover, transcript).map(|_| ())
}

/// Revalidate the same host inputs after recovery without authorizing a new write.
pub(crate) fn verify_recovered(
    task: &AlbumTask,
    received_cover: u32,
    stored_old: &Token,
    transcript: &Transcript,
    record: &HandoffCommit,
    input: &HandoffHostInput,
) -> Result<(), Blocked> {
    let state = task.snapshot();
    if !valid_task_common(task)
        || state.revision != 4
        || task.lease().agent() != "date-first"
        || task.lease().scheduler() != "round-robin"
        || task.lease().check(stored_old) != Err(crate::handoff::Error::Stale)
    {
        return Err(Blocked::conflict());
    }
    validate_parts(input, stored_old, received_cover, transcript)?;
    if input.commit.as_ref() != Some(record) {
        return Err(Blocked::conflict());
    }
    Ok(())
}

fn record_path(base: &Path, kind: &str, install: &str) -> PathBuf {
    base.join(format!("pawko-p08-host-{kind}-{install}"))
}

fn read_json<T: DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    let mut file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
        || metadata.nlink() != 1
        || metadata.len() > LIMIT as u64
    {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err(invalid());
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| invalid())
}

fn write_json_new<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if fs::symlink_metadata(path).is_ok() {
        return Err(invalid());
    }
    let bytes = serde_json::to_vec(value).map_err(|_| invalid())?;
    if bytes.len() > LIMIT {
        return Err(invalid());
    }
    let parent = path.parent().ok_or_else(invalid)?;
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| invalid())?;
    let temporary = parent.join(format!(
        "tmp_host_{}",
        random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .mode(0o600)
        .open(&temporary)?;
    if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        let _ = fs::remove_file(&temporary);
        return Err(e);
    }
    drop(file);
    if let Err(e) = fs::hard_link(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(e);
    }
    let _ = fs::remove_file(&temporary);
    fs::File::open(parent).and_then(|dir| dir.sync_all())
}

pub(super) fn current_grant() -> (bool, Option<u64>) {
    let current = std::env::var("P034_HOST_AUTH_CURRENT").ok().as_deref() == Some("1");
    let epoch = std::env::var("P034_HOST_REVOCATION_EPOCH")
        .ok()
        .and_then(|value| value.parse::<u64>().ok());
    (current, epoch)
}

/// A submitted handoff has no revision-3 confirmation commit. The independent
/// simulator binds its current grant to the already opened executor directory.
pub(super) fn writer_grant(v: &NativeVault) -> io::Result<HandoffBinding> {
    let install = v.isolated_run.as_deref().ok_or_else(invalid)?;
    let (current, epoch) = current_grant();
    if !current
        || std::env::var("P034_HOST_INSTALL").as_deref() != Ok(install)
        || std::env::var_os("P034_HOST_ROOT").is_none()
    {
        return Err(invalid());
    }
    let path = record_path(&anchor::base_dir()?, "current", install);
    let auth = read_json::<CurrentAuthorization>(&path)?.ok_or_else(invalid)?;
    let dir = v.dir.metadata()?;
    if !valid_binding(&auth.binding)
        || auth.binding.handoff_id != format!("{:032x}{:032x}", dir.dev(), dir.ino())
        || auth.binding.revocation_epoch != auth.grant_generation
        || epoch != Some(auth.grant_generation)
        || auth.session_id != install
        || auth.grant_id != OP
        || auth.grant_source != "fixture-host-simulated"
        || auth.now == 0
        || auth.expires_at <= auth.now
        || auth.user != v.owner
        || auth.device != MAC
        || auth.task != ID
        || auth.resource != "private-album"
        || auth.page != "album"
        || auth.action != "export.reconcile"
    {
        return Err(invalid());
    }
    Ok(auth.binding)
}

/// Read the fixture's trusted-host inputs. Missing files are represented as absent,
/// never synthesized; malformed or improperly protected files fail closed.
pub(crate) fn read_host_input(v: &NativeVault) -> io::Result<HandoffHostInput> {
    let Some(install) = v.isolated_run.as_deref() else {
        return Ok(HandoffHostInput::default());
    };
    let base = anchor::base_dir()?;
    let commit = read_json::<HandoffCommit>(&record_path(&base, "commit", install))?;
    let interview = read_json::<InterviewOwnership>(&record_path(&base, "interview", install))?;
    let authorization = match &commit {
        Some(commit) => {
            let (current, epoch) = current_grant();
            match (current, epoch) {
                (true, Some(epoch)) if epoch > 0 => Some(CurrentAuthorization {
                    binding: HandoffBinding {
                        handoff_id: commit.binding.handoff_id.clone(),
                        material_scope: commit.binding.material_scope.clone(),
                        material_digest: commit.binding.material_digest.clone(),
                        revocation_epoch: epoch,
                    },
                    session_id: "fixture-host-session".into(),
                    grant_id: "fixture-host-grant".into(),
                    grant_source: "fixture-host-simulated".into(),
                    grant_generation: epoch,
                    expires_at: 20,
                    now: 10,
                    user: "fixture-user".into(),
                    device: MAC.into(),
                    task: ID.into(),
                    resource: "private-album".into(),
                    page: "album".into(),
                    action: "export.confirm".into(),
                }),
                _ => None,
            }
        }
        None => None,
    };
    Ok(HandoffHostInput {
        authorization,
        commit,
        interview,
    })
}

fn build_handoff(
    install: &str,
    old_token: &Token,
    transcript: &Transcript,
) -> io::Result<(HandoffCommit, InterviewOwnership)> {
    if transcript.revision() == 0
        || transcript.revision() != transcript.events().len() as u64
        || transcript.events().len() < 2
    {
        return Err(invalid());
    }
    let prefix_digest = transcript_prefix_digest(
        transcript,
        transcript.events().len(),
        transcript.revision(),
        transcript.phase(),
    )
    .ok_or_else(invalid)?;
    let old_digest = retired_token_digest(old_token)?;
    let unique = format!(
        "p034-handoff/{install}/{ID}/{OP}/{EXPECTED}/{old_digest}/{prefix_digest}"
    );
    let handoff_id: String = Sha256::digest(unique.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let binding = HandoffBinding {
        handoff_id,
        material_scope: MATERIAL_SCOPE.into(),
        material_digest: EXPECTED.into(),
        revocation_epoch: HANDOFF_EPOCH,
    };
    let commit = HandoffCommit {
        binding: binding.clone(),
        task: ID.into(),
        operation: OP.into(),
        executor: MAC.into(),
        from_agent: "original-first".into(),
        to_agent: "date-first".into(),
        from_revision: 3,
        to_revision: 4,
        retired_token_digest: old_digest,
    };
    let interview = InterviewOwnership {
        binding,
        session_user: "fixture-user".into(),
        session_device: MAC.into(),
        session_task: INTERVIEW_TASK.into(),
        session_resource: INTERVIEW_RESOURCE.into(),
        prefix_revision: transcript.revision(),
        phase: transcript.phase(),
        segments: transcript
            .events()
            .iter()
            .map(|event| event.id.clone())
            .collect(),
        prefix_digest,
    };
    Ok((commit, interview))
}

/// Persist the fixture host's unique handoff commit and interview ownership proof
/// before the task checkpoint. These files live outside the vault directory.
pub(crate) fn write_host_handoff(
    v: &NativeVault,
    old_token: &Token,
    transcript: &Transcript,
) -> io::Result<()> {
    let Some(install) = v.isolated_run.as_deref() else {
        return Err(invalid());
    };
    let (commit, interview) = build_handoff(install, old_token, transcript)?;
    let base = anchor::base_dir()?;
    let commit_path = record_path(&base, "commit", install);
    let interview_path = record_path(&base, "interview", install);
    write_json_new(&commit_path, &commit)?;
    if let Err(e) = write_json_new(&interview_path, &interview) {
        let _ = fs::remove_file(&commit_path);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        handoff::Lease,
        interview::{Append, Interview, Store},
        policy::{Policy, Scope},
    };

    struct Buffer(Option<Transcript>);
    impl Store for Buffer {
        fn load(&mut self) -> Result<Option<Transcript>, ()> {
            Ok(self.0.clone())
        }
        fn commit(&mut self, expected: u64, next: &Transcript) -> Result<(), ()> {
            if self.0.as_ref().map_or(0, Transcript::revision) != expected {
                return Err(());
            }
            self.0 = Some(next.clone());
            Ok(())
        }
    }

    fn transcript() -> Transcript {
        let write = Scope {
            user: "fixture-user".into(),
            device: MAC.into(),
            page: "interview".into(),
            action: "transcript.write".into(),
            task: INTERVIEW_TASK.into(),
            resource: INTERVIEW_RESOURCE.into(),
        };
        let mut read = write.clone();
        read.action = "transcript.read".into();
        let mut policy = Policy::default();
        policy.grant(write.clone());
        policy.grant(read.clone());
        let session = Interview::open(&policy, write, Box::new(Buffer(None))).unwrap();
        assert_eq!(session.append(&policy, "a1", "a", 1, "换手前"), Ok(Append::Committed(1)));
        assert_eq!(session.append(&policy, "b1", "b", 1, "换手中"), Ok(Append::Committed(2)));
        session.transcript(&policy, &read).unwrap()
    }

    fn token() -> Token {
        Lease::new(ID.into(), "original-first".into(), "round-robin".into())
            .unwrap()
            .token()
    }

    fn authorization(commit: &HandoffCommit, epoch: u64) -> CurrentAuthorization {
        CurrentAuthorization {
            binding: HandoffBinding {
                handoff_id: commit.binding.handoff_id.clone(),
                material_scope: commit.binding.material_scope.clone(),
                material_digest: commit.binding.material_digest.clone(),
                revocation_epoch: epoch,
            },
            session_id: "fixture-session".into(),
            grant_id: "fixture-grant".into(),
            grant_source: "fixture-only".into(),
            grant_generation: epoch,
            expires_at: 20,
            now: 10,
            user: "fixture-user".into(),
            device: MAC.into(),
            task: ID.into(),
            resource: "private-album".into(),
            page: "album".into(),
            action: "export.confirm".into(),
        }
    }

    fn valid() -> (Token, Transcript, HandoffHostInput) {
        let install = "0123456789abcdef0123456789abcdef";
        let old = token();
        let transcript = transcript();
        let (commit, interview) = build_handoff(install, &old, &transcript).unwrap();
        let input = HandoffHostInput {
            authorization: Some(authorization(&commit, HANDOFF_EPOCH)),
            commit: Some(commit),
            interview: Some(interview),
        };
        (old, transcript, input)
    }

    #[test]
    fn all_three_host_inputs_are_required_and_bound() {
        let (old, transcript, input) = valid();
        assert_eq!(validate_parts(&input, &old, 2, &transcript).map(|_| ()), Ok(()));
        assert_eq!(missing(&HandoffHostInput::default()),
                   vec!["authorization", "commit", "interview"]);
        for (field, name) in [
            ("authorization", "authorization"),
            ("commit", "commit"),
            ("interview", "interview"),
        ] {
            let mut partial = input.clone();
            match field {
                "authorization" => partial.authorization = None,
                "commit" => partial.commit = None,
                _ => partial.interview = None,
            }
            assert_eq!(
                validate_parts(&partial, &old, 2, &transcript).map(|_| ()),
                Err(Blocked::missing(vec![name]))
            );
        }
    }

    #[test]
    fn mismatched_handoff_material_epoch_auth_or_transcript_is_rejected() {
        let (old, transcript, input) = valid();
        let cases: Vec<Box<dyn Fn(&mut HandoffHostInput)>> = vec![
            Box::new(|input| {
                input.authorization.as_mut().unwrap().binding.material_scope = "other".into()
            }),
            Box::new(|input| {
                input.authorization.as_mut().unwrap().binding.material_digest = "x".repeat(43)
            }),
            Box::new(|input| {
                input.commit.as_mut().unwrap().binding.handoff_id = "1".repeat(64)
            }),
            Box::new(|input| {
                input.interview.as_mut().unwrap().binding.revocation_epoch = 2
            }),
            Box::new(|input| {
                input.authorization.as_mut().unwrap().grant_generation = 2
            }),
            Box::new(|input| {
                let auth = input.authorization.as_mut().unwrap();
                auth.expires_at = auth.now;
            }),
            Box::new(|input| {
                input.authorization.as_mut().unwrap().action = "export.write".into()
            }),
            Box::new(|input| {
                input.commit.as_mut().unwrap().retired_token_digest = "x".repeat(43)
            }),
            Box::new(|input| {
                input.commit.as_mut().unwrap().to_agent = "original-first".into()
            }),
            Box::new(|input| {
                input.interview.as_mut().unwrap().prefix_digest = "x".repeat(43)
            }),
            Box::new(|input| {
                input.interview.as_mut().unwrap().segments[0] = "other".into()
            }),
            Box::new(|input| {
                input.interview.as_mut().unwrap().session_task = "other".into()
            }),
            Box::new(|input| {
                let proof = input.interview.as_mut().unwrap();
                proof.segments.push("a2".into());
                proof.prefix_revision = 3;
            }),
        ];
        for mutate in cases {
            let mut changed = input.clone();
            mutate(&mut changed);
            assert_eq!(
                validate_parts(&changed, &old, 2, &transcript).map(|_| ()),
                Err(Blocked::conflict())
            );
        }
        // Wrong material cover, wrong historical token or wrong commit record.
        assert!(matches!(
            validate_parts(&input, &old, 1, &transcript),
            Err(blocked) if blocked.conflict
        ));
        let mut other_lease = Lease::new(ID.into(), "original-first".into(), "round-robin".into())
            .unwrap();
        other_lease.switch_agent("date-first".into()).unwrap();
        let other = other_lease.token();
        assert_ne!(other, old);
        assert!(matches!(
            validate_parts(&input, &other, 2, &transcript),
            Err(blocked) if blocked.conflict
        ));
    }

    #[test]
    fn unique_commit_binding_changes_with_install_and_transcript() {
        let old = token();
        let transcript = transcript();
        let (a, _) = build_handoff("0123456789abcdef0123456789abcdef", &old, &transcript).unwrap();
        let (b, _) = build_handoff("flefedcba9876543210fedcba9876543", &old, &transcript).unwrap();
        assert_ne!(a.binding.handoff_id, b.binding.handoff_id);
        let (again, _) =
            build_handoff("0123456789abcdef0123456789abcdef", &old, &transcript).unwrap();
        assert_eq!(a, again);
    }
}
