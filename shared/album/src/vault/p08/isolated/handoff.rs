//! Synthetic controls over the same locked task. No caller supplies a grant, token or agent state.
use super::*;
use crate::{
    handoff::{Error, Token},
    interview::{Append, Interview, Phase, Store, Transcript},
    scheduler::{built_in, Candidate},
};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Change {
    Agent,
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

#[derive(Default, Serialize, Deserialize)]
struct Counts {
    checkpoints: u64,
    exports: u64,
    original: Option<Token>,
}

fn counts(v: &NativeVault) -> io::Result<Counts> {
    match load(v, "counts")? {
        Some(data) => Ok(serde_json::from_slice(&data)?),
        None => Ok(Counts::default()),
    }
}

// The single-change fixture checkpoints every review revision starting at 2.
// Counts can veto a conflicting snapshot, never authorize a handoff or restore a grant.
pub(super) fn check_review(v: &NativeVault, task: &AlbumTask) -> io::Result<()> {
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

// Capture the actual submitter before the process can exit without returning stdout.
pub(in crate::vault) fn record(
    v: &NativeVault,
    event: &str,
    task: Option<&AlbumTask>,
) -> io::Result<()> {
    if v.device != MAC || v.owner != "fixture-user" {
        return Ok(());
    }
    let mut c = counts(v)?;
    match task {
        Some(task) => {
            c.checkpoints += 1;
            match task.lease().write() {
                Write::Submitted { .. } if c.original.is_none() => {
                    c.original = Some(task.lease().token())
                }
                _ => {}
            }
        }
        None => c.exports += 1,
    }
    eprintln!(
        "P034 {event} checkpoints={} exports={}",
        c.checkpoints, c.exports
    );
    save(v, "counts", &serde_json::to_vec(&c)?)
}

pub(super) fn stats(v: &NativeVault) -> io::Result<Value> {
    let counts = counts(v)?;
    let mut result = json!({"status":"stats","checkpoints":counts.checkpoints,"exports":counts.exports,
        "write_calls":0});
    let task = match v.restore(ID) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound && counts.checkpoints == 0 => {
            return Ok(result)
        }
        Err(e) => return Err(e),
    };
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

pub(super) fn agent(v: &NativeVault, run: &str, mut task: AlbumTask) -> io::Result<Value> {
    if task.snapshot().status != Status::Review
        || task.lease().agent() != "original-first"
        || task.bound_preview_digest() != Some(EXPECTED)
    {
        return Err(invalid());
    }
    let mut policy = Policy::default();
    let confirm = scope(MAC, "export.confirm", "private-album");
    let read = scope(MAC, "album.read", "received-selection");
    policy.grant(confirm.clone());
    policy.grant(read.clone());
    let old = reopen(v, &mut task, &mut policy)?;
    interrupt(v, "agent-rebind");
    let first = crate::agent::built_in(task.lease().agent(), 1).unwrap();
    let before = first
        .respond(&task, &policy, &confirm, &old, "草稿和确认步骤？")
        .map_err(|_| invalid())?;
    let (ip, session, ir) = interview(v)?;
    if session.append(&ip, "a1", "a", 1, "换手前").is_err() {
        return Err(invalid());
    }
    let revision = task.snapshot().revision;
    let new = task
        .switch_agent(
            &policy,
            &confirm,
            1,
            revision,
            "date-first".into(),
            1,
            |next| {
                std::thread::scope(|threads| {
                    let during = threads.spawn(|| session.append(&ip, "b1", "b", 1, "换手中"));
                    // Reopening the replacement requires both records. Publish the task last.
                    save(v, "original-agent", &serde_json::to_vec(&old).map_err(|_| ())?)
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
                    interrupt(v, "agent-staged");
                    v.checkpoint(next).map_err(|_| ())?;
                    interrupt(v, "agent-checkpoint");
                    Ok(())
                })
            },
        )
        .map_err(|_| invalid())?;
    assert!(first
        .respond(&task, &policy, &confirm, &old, "确认导出")
        .is_err());
    assert!(first
        .respond(&task, &policy, &confirm, &new, "草稿")
        .is_err());
    assert_eq!(task.lease().check(&old), Err(Error::Stale));
    let current = crate::agent::built_in(task.lease().agent(), 1).unwrap();
    let after = current
        .respond(&task, &policy, &confirm, &new, "草稿和确认步骤？")
        .map_err(|_| invalid())?;
    assert_ne!(before, after);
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
