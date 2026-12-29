//! Only the sealed decision can end a submitted synthetic lease. No approval material crosses roles.
use super::*;
use crate::vault::task_name;

// This fixture permits a single Agent change and never changes the scheduler while in review.
fn decision(run: &str, revision: u64) -> Value {
    json!({"install":run, "task":ID, "operation":OP, "executor":MAC,
           "preview_digest":EXPECTED, "decision":"rejected", "revision":revision})
}

pub(super) fn review_revision(v: &NativeVault, task: &AlbumTask) -> io::Result<u64> {
    let snapshot = task.snapshot();
    let generation = match task.lease().agent() {
        "original-first" => 2,
        "date-first" => 4,
        _ => return Err(invalid()),
    };
    if snapshot.revision != generation
        || snapshot.status != Status::Review
        || snapshot.confirmed
        || snapshot.receipt.is_some()
        || snapshot.cover != 2
        || !matches!(task.lease().write(), Write::Ready)
        || task.bound_preview_digest() != Some(EXPECTED)
        || delivery(&load(v, "received")?.ok_or_else(invalid)?)?.cover != 2
        || !v.current()
    {
        return Err(invalid());
    }
    handoff::check_review(v, task)?;
    match v.read(&task_name("out", ID)?) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(generation),
        _ => Err(invalid()),
    }
}

fn eligible(v: &NativeVault, run: &str, task: &AlbumTask) -> io::Result<Value> {
    Ok(decision(run, review_revision(v, task)?))
}

pub(super) fn commit(v: &NativeVault, run: &str, task: &AlbumTask) -> io::Result<()> {
    let record = serde_json::to_vec(&eligible(v, run, task)?)?;
    save(v, "refused", &record)?;
    if load(v, "refused")?.as_ref() != Some(&record) {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn query(v: &NativeVault, run: &str, task: &AlbumTask) -> io::Result<Option<Value>> {
    let Some(record) = load(v, "refused")? else {
        return Ok(None);
    };
    let mut frame = eligible(v, run, task)?;
    // A legacy local-only refusal has no transferable decision.
    if record == handoff::review(run, task.lease().agent()).as_bytes() {
        return Ok(None);
    }
    if record != serde_json::to_vec(&frame)? {
        return Err(invalid());
    }
    // Confirm a possibly interrupted directory sync before relaying the durable record.
    v.dir.sync_all()?;
    frame["proof"] = json!(STANDARD.encode(v.read("refused")?));
    Ok(Some(
        json!({"status":"rejected","frame":frame,"write_calls":0}),
    ))
}

fn verify(v: &NativeVault, run: &str, frame: &Value) -> io::Result<()> {
    let revision = match load(v, "requested-agent")?.as_deref() {
        None => 2,
        Some(b"date-first") => 4,
        _ => return Err(invalid()),
    };
    let expected = decision(run, revision);
    let proof = frame["proof"].as_str().ok_or_else(invalid)?;
    if proof.len() > 1024 {
        return Err(invalid());
    }
    let mut full = expected.clone();
    full["proof"] = json!(proof);
    if &full != frame {
        return Err(invalid());
    }

    // Same synthetic executor identity as serve(). No system identity or production key.
    let key = fixture_key("mac", run);
    let aad = NativeVault::associated_data("fixture-user", MAC, "refused");
    let plain = NativeVault::decrypt(&key, &aad, &STANDARD.decode(proof).map_err(|_| invalid())?)?;
    if plain != serde_json::to_vec(&expected)? {
        return Err(invalid());
    }
    Ok(())
}

fn result() -> Value {
    json!({"status":"rejected","payload_bytes":0,"submissions":0})
}

pub(super) fn accept(v: &NativeVault, run: &str, frame: Value) -> io::Result<Value> {
    verify(v, run, &frame)?;
    // One replacement. Older readers cannot mistake the terminal record for a fresh dispatch.
    save(
        v,
        "dispatch",
        &serde_json::to_vec(&json!({"rejected_v1":frame}))?,
    )?;
    Ok(result())
}

pub(super) fn terminal(
    v: &NativeVault,
    run: &str,
    record: &[u8],
    action: &Action,
) -> io::Result<Option<Value>> {
    let data: Value = serde_json::from_slice(record)?;
    let Some(saved) = data.get("rejected_v1") else {
        return Ok(None);
    };
    if data.as_object().map(|o| o.len()) != Some(1) {
        return Err(invalid());
    }
    verify(v, run, saved)?;
    match action {
        Action::Accept { frame } if frame == saved => {}
        Action::Recover | Action::Send => {}
        _ => return Err(invalid()),
    }
    Ok(Some(result()))
}
