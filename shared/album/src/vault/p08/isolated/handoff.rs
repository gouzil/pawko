//! Synthetic controls over the same locked task. No caller supplies a grant, token or agent state.
use super::*;
use super::{anchor, host};
use super::anchor::RollbackAnchor;
use crate::vault::task_name;
use crate::{
    handoff::{Error, Token},
    interview::{Append, Interview, Phase, Store, Transcript},
    scheduler::{built_in, Candidate},
};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Change {
    Agent,
    Recovery,
    Scheduler,
}

impl Change {
    pub(super) fn bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&json!({"change":self,"task":ID,"operation":OP,"executor":MAC})).unwrap()
    }
}

pub(super) fn review(run: &str, agent: &str) -> String {
    let mut binding = format!("{run}/{ID}/{OP}/{MAC}/{EXPECTED}");
    if agent != "original-first" {
        binding.push('/');
        binding.push_str(agent);
    }
    URL_SAFE_NO_PAD.encode(Sha256::digest(binding))
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Counts {
    checkpoints: u64,
    exports: u64,
    original: Option<Token>,
    #[serde(default)]
    recovery_agent: bool,
}

fn counts(v: &NativeVault) -> io::Result<Counts> {
    match load(v, "counts")? {
        Some(data) => Ok(serde_json::from_slice(&data)?),
        None => Ok(Counts::default()),
    }
}

fn verify_anchor_state(
    anchor: &anchor::SimulatedFileAnchor,
    state: &anchor::AnchorState,
    c: &Counts,
    task: &AlbumTask,
) -> io::Result<()> {
    if state.install != anchor.install()
        || state.task != ID
        || state.revision != task.snapshot().revision
        || state.checkpoints != c.checkpoints
        || state.exports != c.exports
        || state.task_digest != anchor::task_digest(task)?
    {
        return Err(invalid());
    }
    Ok(())
}

// The single-change fixture checkpoints every review revision starting at 2.
// Counts and the independent anchor can veto a conflicting snapshot, never authorize
// a handoff or restore a grant.
pub(super) fn anchor_verify(v: &NativeVault, task: &AlbumTask) -> io::Result<()> {
    if v.device != MAC || v.owner != "fixture-user" {
        return Ok(());
    }
    let Some(anchor) = anchor::SimulatedFileAnchor::for_vault(v)? else {
        return Ok(());
    };
    let c = counts(v)?;
    let state = anchor.load()?.ok_or_else(invalid)?;
    verify_anchor_state(&anchor, &state, &c, task)
}

pub(super) fn anchor_handoff(v: &NativeVault) -> io::Result<Option<String>> {
    let Some(anchor) = anchor::SimulatedFileAnchor::for_vault(v)? else {
        return Ok(None);
    };
    Ok(anchor.load()?.and_then(|state| state.handoff))
}

pub(super) fn anchor_set_handoff(
    v: &NativeVault,
    binding: &host::HandoffBinding,
    task: &AlbumTask,
) -> io::Result<()> {
    let anchor = anchor::SimulatedFileAnchor::for_vault(v)?.ok_or_else(invalid)?;
    let c = counts(v)?;
    let state = anchor.load()?.ok_or_else(invalid)?;
    verify_anchor_state(&anchor, &state, &c, task)?;
    match state.handoff.as_deref() {
        Some(id) if id == binding.handoff_id => Ok(()),
        Some(_) => Err(invalid()),
        None => {
            let mut next = state.clone();
            next.handoff = Some(binding.handoff_id.clone());
            anchor.advance(Some(&state), &next)
        }
    }
}

pub(in crate::vault) fn before_checkpoint(
    v: &NativeVault,
    previous: Option<&AlbumTask>,
    _next: &AlbumTask,
) -> io::Result<()> {
    if v.device != MAC || v.owner != "fixture-user" {
        return Ok(());
    }
    let Some(anchor) = anchor::SimulatedFileAnchor::for_vault(v)? else {
        return Ok(());
    };
    let c = counts(v)?;
    let state = anchor.load()?;
    match previous {
        None => {
            if c.checkpoints != 0 || c.exports != 0 || state.is_some() {
                return Err(invalid());
            }
        }
        Some(old) => {
            let state = state.ok_or_else(invalid)?;
            verify_anchor_state(&anchor, &state, &c, old)?;
        }
    }
    Ok(())
}

// Capture the actual submitter before the process can exit without returning stdout.
pub(in crate::vault) fn after_checkpoint(
    v: &NativeVault,
    previous: Option<&AlbumTask>,
    task: &AlbumTask,
) -> io::Result<()> {
    if v.device != MAC || v.owner != "fixture-user" {
        return Ok(());
    }
    let mut c = counts(v)?;
    let old = c.clone();
    let anchor = anchor::SimulatedFileAnchor::for_vault(v)?;
    let expected = match (&anchor, previous) {
        (Some(anchor), None) => {
            if old.checkpoints != 0 || old.exports != 0 || anchor.load()?.is_some() {
                return Err(invalid());
            }
            None
        }
        (Some(anchor), Some(previous)) => {
            let state = anchor.load()?.ok_or_else(invalid)?;
            verify_anchor_state(anchor, &state, &old, previous)?;
            Some(state)
        }
        _ => None,
    };
    c.checkpoints = c.checkpoints.checked_add(1).ok_or_else(invalid)?;
    if previous.is_some_and(|t| {
        matches!(t.lease().write(), Write::Submitted { .. })
            && t.lease().agent() != task.lease().agent()
    }) {
        c.recovery_agent = true;
    }
    match task.lease().write() {
        Write::Submitted { .. } if c.original.is_none() => c.original = Some(task.lease().token()),
        _ => {}
    }
    eprintln!(
        "P034 checkpoints checkpoints={} exports={}",
        c.checkpoints, c.exports
    );
    save(v, "counts", &serde_json::to_vec(&c)?)?;
    if let Some(anchor) = anchor {
        let next = anchor::AnchorState {
            install: anchor.install().to_owned(),
            task: ID.into(),
            revision: task.snapshot().revision,
            checkpoints: c.checkpoints,
            exports: c.exports,
            task_digest: anchor::task_digest(task)?,
            handoff: expected.as_ref().and_then(|state| state.handoff.clone()),
            writer: match &expected {
                Some(old) if old.writer.is_some() => old.writer.clone(),
                _ if matches!(task.lease().write(), Write::Submitted { .. })
                    && std::env::var_os("P034_HOST_ROOT").is_some() => Some(host::writer_grant(v)?),
                _ => None,
            },
        };
        anchor.advance(expected.as_ref(), &next)?;
    }
    Ok(())
}

pub(in crate::vault) fn record_export(v: &NativeVault) -> io::Result<()> {
    if v.device != MAC || v.owner != "fixture-user" {
        return Ok(());
    }
    let mut c = counts(v)?;
    let anchor = anchor::SimulatedFileAnchor::for_vault(v)?;
    let expected = if let Some(anchor) = &anchor {
        let state = anchor.load()?.ok_or_else(invalid)?;
        let task = v.restore(ID)?;
        verify_anchor_state(anchor, &state, &c, &task)?;
        Some(state)
    } else {
        None
    };
    c.exports = c.exports.checked_add(1).ok_or_else(invalid)?;
    eprintln!(
        "P034 exports checkpoints={} exports={}",
        c.checkpoints, c.exports
    );
    save(v, "counts", &serde_json::to_vec(&c)?)?;
    if let (Some(anchor), Some(expected)) = (anchor, expected) {
        let mut next = expected.clone();
        next.exports = c.exports;
        anchor.advance(Some(&expected), &next)?;
    }
    Ok(())
}

pub(super) fn check_review(v: &NativeVault, task: &AlbumTask) -> io::Result<()> {
    anchor_verify(v, task)?;
    let c = counts(v)?;
    if c.checkpoints.checked_add(1) != Some(task.snapshot().revision)
        || c.exports != 0
        || c.original.is_some()
    {
        return Err(invalid());
    }
    match (task.lease().agent(), load(v, "original-agent")?) {
        ("original-first", None) => Ok(()),
        ("date-first", Some(saved)) => {
            let old: Token = serde_json::from_slice(&saved)?;
            if task.lease().check(&old) != Err(Error::Stale) {
                return Err(invalid());
            }
            Ok(())
        }
        _ => Err(invalid()),
    }
}

pub(super) fn stats(v: &NativeVault) -> io::Result<Value> {
    let counts = counts(v)?;
    let mut result = json!({"status":"stats","checkpoints":counts.checkpoints,"exports":counts.exports,
        "write_calls":0});
    let task = match v.restore(ID) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound && counts.checkpoints == 0 => {
            if let Some(anchor) = anchor::SimulatedFileAnchor::for_vault(v)? {
                if anchor.load()?.is_some() {
                    return Err(invalid());
                }
            }
            return Ok(result)
        }
        Err(e) => return Err(e),
    };
    anchor_verify(v, &task)?;
    let state = match task.lease().write() {
        Write::Ready => "ready",
        Write::Submitted { .. } => "submitted",
        Write::Verified { .. } => "verified",
    };
    result["task"] = json!(ID);
    result["agent"] = json!(task.lease().agent());
    result["scheduler"] = json!(task.lease().scheduler());
    result["state"] = json!(state);
    result["confirmed"] = json!(task.snapshot().confirmed);
    result["cover"] = json!(task.snapshot().cover);
    result["revision"] = json!(task.snapshot().revision);
    result["progress"] = json!(task.progress());
    result["draft"] = json!(task.draft());
    result["resource"] = json!(task.resource());
    let read = scope(MAC, "album.read", "received-selection");
    if !task
        .plan()
        .is_some_and(|p| p.bound() && p.scope_matches(&read))
    {
        return Err(invalid());
    }
    result["received_scope"] = json!(read.resource);
    result["preview"] = json!(task.bound_preview_digest());
    Ok(result)
}

// A single serialized fixture session. The outer vault lock covers load to sealed publication.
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

fn interview(v: &NativeVault) -> io::Result<(Policy, Interview, Scope)> {
    let mut policy = Policy::default();
    let mut write = scope(MAC, "transcript.write", "synthetic-interview");
    write.page = "interview".into();
    write.task = "interview-synthetic".into();
    let mut read = write.clone();
    read.action = "transcript.read".into();
    policy.grant(write.clone());
    policy.grant(read.clone());
    let prior = load(v, "transcript")?
        .map(|b| serde_json::from_slice(&b))
        .transpose()?;
    let session =
        Interview::open(&policy, write, Box::new(Buffer(prior))).map_err(|_| invalid())?;
    Ok((policy, session, read))
}

pub(super) fn continue_interview(v: &NativeVault) -> io::Result<Value> {
    let (policy, session, read) = interview(v)?;
    if session
        .transcript(&policy, &read)
        .map_err(|_| invalid())?
        .revision()
        < 2
    {
        return Err(invalid());
    }
    let result = session
        .append(&policy, "a2", "a", 2, "换手后")
        .map_err(|_| invalid())?;
    let transcript = session.transcript(&policy, &read).map_err(|_| invalid())?;
    if transcript.phase() != Phase::Accepting || transcript.events().len() != 3 {
        return Err(invalid());
    }
    if result == Append::Committed(3) {
        save(v, "transcript", &serde_json::to_vec(&transcript)?)?;
    }
    Ok(
        json!({"status":"active","revision":transcript.revision(),"duplicate":result==Append::Duplicate(3),
        "segments":transcript.events().iter().map(|s|s.id.as_str()).collect::<Vec<_>>(),"write_calls":0}),
    )
}

fn reopen(v: &NativeVault, t: &mut AlbumTask, policy: &mut Policy) -> io::Result<Token> {
    let rebind = scope(MAC, "session.rebind", "private-album");
    policy.grant(rebind.clone());
    let rev = t.snapshot().revision;
    t.rebind_view(policy, &rebind, 1, rev, format!("relay-{rev}"), |next| {
        v.checkpoint(next).map_err(|_| ())
    })
    .map_err(|_| invalid())
}

// Only this simulated host supplies the current grant. Neither frame nor retired
// review supplies authority. The locked vault and the sealed task bind the operation.
fn bound_operation(v: &NativeVault, task: &AlbumTask) -> bool {
    let state = task.snapshot();
    let read = scope(MAC, "album.read", "received-selection");
    state.owner_id == v.owner
        && state.executing_device == MAC
        && state.task_id == ID
        && state.confirmed
        && task.resource() == "private-album"
        && task
            .plan()
            .is_some_and(|p| p.bound() && p.scope_matches(&read))
        && task.bound_preview_digest() == Some(EXPECTED)
        && matches!(task.lease().write(), Write::Submitted { operation, digest, .. }
            | Write::Verified { operation, digest } if operation == OP && digest == EXPECTED)
}

/// Called under the installation lock. A fresh grant may advance the host floor
/// only for the exact checkpoint it authorizes, never from a stale task copy.
pub(super) fn writer_current(v: &NativeVault, task: &AlbumTask, required: bool) -> io::Result<()> {
    let anchor = anchor::SimulatedFileAnchor::for_vault(v)?.ok_or_else(invalid)?;
    let state = anchor.load()?.ok_or_else(invalid)?;
    let c = counts(v)?;
    verify_anchor_state(&anchor, &state, &c, task)?;
    let Some(previous) = &state.writer else {
        // No legacy fallback for an enrolled executor, even if the proof is absent.
        if required
            || c.recovery_agent
            || (std::env::var_os("P034_HOST_ROOT").is_some()
                && !matches!(task.lease().write(), Write::Ready))
        {
            return Err(invalid());
        }
        return Ok(());
    };
    if !bound_operation(v, task) || c.original.is_none() || c.exports != 1 {
        return Err(invalid());
    }
    let current = host::writer_grant(v)?;
    if current == *previous {
        return Ok(());
    }
    if current.revocation_epoch <= previous.revocation_epoch {
        return Err(invalid());
    }
    let mut next = state.clone();
    next.writer = Some(current);
    anchor.advance(Some(&state), &next)
}

pub(super) fn agent(v: &NativeVault, run: &str, mut task: AlbumTask) -> io::Result<Value> {
    let submitted = matches!(task.lease().write(), Write::Submitted { .. });
    if (!submitted && task.snapshot().status != Status::Review)
        || task.lease().agent() != "original-first"
        || task.bound_preview_digest() != Some(EXPECTED)
    {
        return Err(invalid());
    }
    let mut policy = Policy::default();
    let confirm = scope(MAC, "export.confirm", "private-album");
    let read = scope(MAC, "album.read", "received-selection");
    let recovery = scope(MAC, "export.reconcile", "private-album");
    if submitted {
        policy.grant(recovery.clone());
    } else {
        policy.grant(read.clone());
        policy.grant(confirm.clone());
    }
    let pending = task.lease().write().clone();
    let old = reopen(v, &mut task, &mut policy)?;
    interrupt(v, "agent-rebind");
    let first = crate::agent::built_in(task.lease().agent(), 1).unwrap();
    let before = if submitted {
        None
    } else {
        Some(
            first
                .respond(&task, &policy, &confirm, &old, "草稿和确认步骤？")
                .map_err(|_| invalid())?,
        )
    };
    let (ip, session, ir) = interview(v)?;
    if session.append(&ip, "a1", "a", 1, "换手前").is_err() {
        return Err(invalid());
    }
    let revision = task.snapshot().revision;
    let checkpoint = |next: &AlbumTask| {
        std::thread::scope(|threads| {
            let during = threads.spawn(|| session.append(&ip, "b1", "b", 1, "换手中"));
            // Reopening the replacement requires both records. Publish the task last.
            save(
                v,
                "original-agent",
                &serde_json::to_vec(&old).map_err(|_| ())?,
            )
            .map_err(|_| ())?;
            assert_eq!(
                during.join().map_err(|_| ())?.map_err(|_| ())?,
                Append::Committed(2)
            );
            let saved = session.transcript(&ip, &ir).map_err(|_| ())?;
            save(
                v,
                "transcript",
                &serde_json::to_vec(&saved).map_err(|_| ())?,
            )
            .map_err(|_| ())?;
            // The trusted host records its unique handoff commit and interview
            // ownership proof before publishing the task checkpoint.
            if !submitted {
                host::write_host_handoff(v, &old, &saved).map_err(|_| ())?;
            }
            interrupt(v, "agent-staged");
            v.checkpoint(next).map_err(|_| ())?;
            interrupt(v, "agent-checkpoint");
            Ok(())
        })
    };
    let name = "date-first".into();
    let new = if submitted {
        task.switch_submitted_agent(&policy, &recovery, 1, revision, name, 1, checkpoint)
    } else {
        task.switch_agent(&policy, &confirm, 1, revision, name, 1, checkpoint)
    }
    .map_err(|_| invalid())?;
    assert!(first
        .respond(&task, &policy, &confirm, &old, "确认导出")
        .is_err());
    assert!(first
        .respond(&task, &policy, &confirm, &new, "草稿")
        .is_err());
    assert_eq!(task.lease().check(&old), Err(Error::Stale));
    let current = crate::agent::built_in(task.lease().agent(), 1).unwrap();
    if submitted {
        assert_eq!(task.lease().write(), &pending);
        let original = counts(v)?.original.ok_or_else(invalid)?;
        assert_eq!(
            task.lease().check_dispatch(&original, OP),
            Err(Error::Stale)
        );
        assert_eq!(
            task.lease()
                .clone()
                .verified(&original, OP.into(), EXPECTED.into()),
            Err(Error::Stale)
        );
        assert!(policy
            .authorize(&scope(MAC, "export.write", "private-album"))
            .is_none());
        assert!(policy.authorize(&read).is_none());
        assert!(policy.authorize(&confirm).is_none());
        assert_eq!(task.lease().check_dispatch(&new, OP), Err(Error::Stale));
        assert_eq!(
            task.lease()
                .clone()
                .submit(&new, OP.into(), EXPECTED.into()),
            Err(Error::Pending)
        );
        assert_eq!(
            task.lease()
                .clone()
                .submit(&new, "another-export".into(), EXPECTED.into()),
            Err(Error::Pending)
        );
        assert!(current
            .respond(&task, &policy, &confirm, &new, "确认导出")
            .is_err());
        let mut result = stats(v)?;
        result["status"] = json!("pending");
        result["dispatch"] = json!("blocked");
        return Ok(result);
    }
    let after = current
        .respond(&task, &policy, &confirm, &new, "草稿和确认步骤？")
        .map_err(|_| invalid())?;
    assert_ne!(before.as_ref(), Some(&after));
    let denied = ["export.write", "export.copy", "transcript.write"]
        .iter()
        .all(|a| policy.authorize(&scope(MAC, a, "private-album")).is_none());
    assert!(
        denied
            && policy
                .authorize(&scope(MAC, "album.read", "excluded.png"))
                .is_none()
    );
    let saved = v.restore(ID)?;
    assert_eq!(saved.snapshot().status, Status::Review);
    assert!(!saved.snapshot().confirmed);
    assert_eq!(saved.bound_preview_digest(), Some(EXPECTED));
    let mut result = stats(v)?;
    result["status"] = json!("review");
    result["review"] = json!(review(run, saved.lease().agent()));
    result["before"] = json!(before);
    result["after"] = json!(after);
    result["old_token"] = json!("stale");
    result["extra_permissions"] = json!(!denied);
    result["interview"] = json!(session.transcript(&ip, &ir).unwrap().revision());
    assert_eq!(result["received_scope"], read.resource);
    Ok(result)
}

pub(super) fn scheduler(v: &NativeVault, mut task: AlbumTask, late: bool) -> io::Result<Value> {
    let original = counts(v)?.original.ok_or_else(invalid)?;
    if late {
        if task.lease().scheduler() != "priority" {
            return Err(invalid());
        }
        let mut candidate = task.lease().clone();
        if candidate.verified(&original, OP.into(), EXPECTED.into())
            != Err(crate::handoff::Error::Stale)
        {
            return Err(invalid());
        }
        return Ok(json!({"status":"stale","write_calls":0}));
    }
    if task.lease().scheduler() != "round-robin"
        || !matches!(task.lease().write(),
        Write::Submitted{operation,digest,..} if operation==OP && digest==EXPECTED)
    {
        return Err(invalid());
    }
    let submitted = task.lease().write().clone();
    let mut policy = Policy::default();
    let write = scope(MAC, "export.write", "private-album");
    policy.grant(write.clone());
    let rebound = reopen(v, &mut task, &mut policy)?;
    interrupt(v, "scheduler-rebind");
    let rev = task.snapshot().revision;
    let current = task
        .switch_scheduler(&policy, &write, 1, rev, "priority".into(), 1, |next| {
            v.checkpoint(next).map_err(|_| ())
        })
        .map_err(|_| invalid())?;
    assert_eq!(task.lease().write(), &submitted);
    let check = scope(MAC, "export.reconcile", "private-album");
    policy.grant(check.clone());
    assert!(policy
        .authorize(&scope(MAC, "album.read", "received-selection"))
        .is_none());
    let mut runtime = AlbumRuntime::new().unwrap();
    let ticket = runtime
        .activate_recovery(EXPORTER, &policy, &check)
        .unwrap();
    let access = RuntimeAccess {
        runtime: &runtime,
        ticket: &ticket,
    };
    let mut recovery =
        NativeAlbumHost::recover(v, &policy, write.clone(), &task, OP.into(), &access)?;
    let revision = task.snapshot().revision;
    assert_eq!(
        task.execute(
            &policy,
            &write,
            1,
            revision,
            &original,
            OP,
            EXPECTED,
            &access,
            &mut recovery
        ),
        WriteOutcome::Denied
    );
    assert_eq!(
        task.reconcile(
            &policy,
            &write,
            1,
            revision,
            &original,
            &access,
            &mut recovery
        ),
        WriteOutcome::Denied
    );
    assert_eq!(task.lease().write(), &submitted);

    assert_eq!(task.lease().check(&rebound), Err(Error::Stale));
    assert_eq!(
        task.lease().check_dispatch(&original, OP),
        Err(Error::Stale)
    );
    assert_eq!(task.lease().check_dispatch(&current, OP), Err(Error::Stale));
    assert_eq!(
        task.lease()
            .clone()
            .submit(&current, OP.into(), EXPECTED.into()),
        Err(Error::Pending)
    );
    assert_eq!(
        task.lease()
            .clone()
            .verified(&rebound, OP.into(), EXPECTED.into()),
        Err(Error::Stale)
    );
    let mut replacement = built_in(task.lease().scheduler(), 1).unwrap();
    assert_eq!(
        replacement.choose(&[Candidate {
            task: &task,
            priority: 1
        }]),
        None
    );
    let mut result = stats(v)?;
    result["status"] = json!("pending");
    result["dispatch"] = json!("blocked");
    result["old_dispatch"] = json!("stale");
    result["old_execute"] = json!("denied");
    result["executor"] = json!(MAC);
    result["operation"] = json!(OP);
    Ok(result)
}

fn unknown(missing: Vec<&'static str>, conflict: bool) -> Value {
    json!({"status":"unknown","write_calls":0,"missing":missing,"conflict":conflict})
}

fn no_output(v: &NativeVault) -> io::Result<bool> {
    match v.read(&task_name("out", ID)?) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
        _ => Ok(false),
    }
}

fn pending_json(run: &str, task: &AlbumTask) -> Value {
    json!({
        "status":"review",
        "review":review(run, task.lease().agent()),
        "task":ID,
        "operation":OP,
        "executor":MAC,
        "cover":2,
        "required":FILES,
        "revision":task.snapshot().revision,
        "write_calls":0
    })
}

/// Explicit trusted-host verification of a revision-3 handoff. Without all three
/// bound inputs (and the persisted task/material/interview records) it remains unknown.
/// With complete valid input it publishes revision 4 and still requires a fresh approval.
pub(super) fn verify(v: &NativeVault, run: &str) -> io::Result<Value> {
    let current = match v.restore(ID) {
        Ok(task) => task,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(invalid()),
        Err(e) => return Err(e),
    };
    if anchor_verify(v, &current).is_err() {
        return Ok(unknown(Vec::new(), true));
    }
    let input = match host::read_host_input(v) {
        Ok(input) => input,
        Err(_) => return Ok(unknown(Vec::new(), true)),
    };
    let stored_old_bytes = load(v, "original-agent")?;
    let transcript_bytes = load(v, "transcript")?;
    let received_bytes = load(v, "received")?;
    let mut missing = host::missing(&input);
    if stored_old_bytes.is_none() {
        missing.push("original-agent");
    }
    if transcript_bytes.is_none() {
        missing.push("transcript");
    }
    if received_bytes.is_none() {
        missing.push("received");
    }
    if !missing.is_empty() {
        return Ok(unknown(missing, false));
    }
    let stored_old: Token = match serde_json::from_slice(stored_old_bytes.as_ref().unwrap()) {
        Ok(token) => token,
        Err(_) => return Ok(unknown(Vec::new(), true)),
    };
    let transcript: Transcript = match serde_json::from_slice(transcript_bytes.as_ref().unwrap()) {
        Ok(transcript) => transcript,
        Err(_) => return Ok(unknown(Vec::new(), true)),
    };
    let received = match delivery(received_bytes.as_ref().unwrap()) {
        Ok(received) => received,
        Err(_) => return Ok(unknown(Vec::new(), true)),
    };
    if current.snapshot().revision == 4 && current.lease().agent() == "date-first" {
        let record_bytes = match load(v, "verified-handoff")? {
            Some(bytes) => bytes,
            None => return Ok(unknown(vec!["verified-handoff"], false)),
        };
        let record: host::HandoffCommit = match serde_json::from_slice(&record_bytes) {
            Ok(record) => record,
            Err(_) => return Ok(unknown(Vec::new(), true)),
        };
        match anchor_handoff(v) {
            Ok(Some(id)) if id == record.binding.handoff_id => {}
            _ => return Ok(unknown(Vec::new(), true)),
        }
        if counts(v)?.exports != 0 || !no_output(v)? {
            return Ok(unknown(Vec::new(), true));
        }
        return match host::verify_recovered(
            &current,
            received.cover,
            &stored_old,
            &transcript,
            &record,
            &input,
        ) {
            Ok(()) => {
                let mut result = pending_json(run, &current);
                result["recovered"] = json!(true);
                result["replay"] = json!(true);
                Ok(result)
            }
            Err(blocked) => Ok(unknown(blocked.missing, blocked.conflict)),
        };
    }
    if current.snapshot().revision != 3 || current.lease().agent() != "original-first" {
        return Ok(unknown(Vec::new(), true));
    }
    let c = counts(v)?;
    if c.exports != 0
        || c.original.is_some()
        || c.checkpoints.checked_add(1) != Some(current.snapshot().revision)
        || !no_output(v)?
        || anchor_handoff(v)?.is_some()
    {
        return Ok(unknown(Vec::new(), true));
    }
    if let Err(blocked) =
        host::verify_pending(&current, received.cover, &stored_old, &transcript, &input)
    {
        return Ok(unknown(blocked.missing, blocked.conflict));
    }

    // Trusted host inputs are complete and bound. Publish revision 4 once, then
    // require a fresh explicit approval through the normal review path.
    let mut policy = Policy::default();
    let confirm = scope(MAC, "export.confirm", "private-album");
    let read = scope(MAC, "album.read", "received-selection");
    policy.grant(confirm.clone());
    policy.grant(read);
    let mut task = current;
    if task
        .recover_handoff(
            &policy,
            &confirm,
            &stored_old,
            "date-first",
            1,
            |next| v.checkpoint(next).map_err(|_| ()),
        )
        .is_err()
    {
        return Err(invalid());
    }
    let record = input.commit.as_ref().unwrap();
    anchor_set_handoff(v, &record.binding, &task)?;
    save(v, "verified-handoff", &serde_json::to_vec(record)?)?;
    let mut result = pending_json(run, &task);
    result["recovered"] = json!(true);
    result["replay"] = json!(false);
    Ok(result)
}
