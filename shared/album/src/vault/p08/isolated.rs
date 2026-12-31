//! One private, synthetic operation per installation. No socket or caller-supplied file.
use super::*;
mod anchor;
mod refusal;
pub(in crate::vault) mod handoff;
mod host;
use serde_json::{json, Value};
use std::io::{self, BufRead};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};

// Golden digest for the two fixed PNGs in this exporter version. Never trust a relay's status alone.
const EXPECTED: &str = "9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20";

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case", deny_unknown_fields)]
enum Action {
    Stats,
    Interview,
    Request { change: handoff::Change },
    SwitchAgent { review: String, frame: Value },
    RecoverAgent { frame: Value },
    SwitchScheduler { frame: Value },
    Late { frame: Value },
    Inspect,
    Send,
    Deny,
    Revoked,
    Recover,
    Accept { frame: Value },
    Receive { frame: Value },
    ResumeReview { revision: u64 },
    Approve { review: String },
    ApproveLoss { review: String },
    Reject { review: String },
    Query { frame: Value },
    VerifyHandoff,
}

// Synthetic process exits are private to this debug host, outside the wire protocol.
pub(in crate::vault) fn interrupt(v: &NativeVault, point: &str) {
    if v.device == MAC
        && v.owner == "fixture-user"
        && std::env::var("P034_EXIT_AT").as_deref() == Ok(point)
    {
        eprintln!("P034 interrupted={point}");
        std::process::exit(75);
    }
}

fn save(v: &NativeVault, name: &str, data: &[u8]) -> io::Result<()> {
    v.replace(name, &v.seal(name, data)?)
}

pub(super) fn load(v: &NativeVault, name: &str) -> io::Result<Option<Vec<u8>>> {
    match v.read(name) {
        Ok(data) => v.unseal(name, &data).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn verified(run: &str) -> Value {
    json!({"install":run,"task":ID,"operation":OP,"executor":MAC,"digest":EXPECTED})
}

fn phone(v: &NativeVault, root: PathBuf, run: &str, action: Action) -> io::Result<Value> {
    let offer = Offer::inspect(true);
    let deny = || json!({"status":"denied","payload_bytes":0,"submissions":0});
    if matches!(action, Action::Inspect) {
        return Ok(
            json!({"status":"offer","executor":offer.executor,"package":offer.package,
            "interface":offer.interface,"version":offer.package_version,"required":offer.required,
            "task":ID,"operation":OP,"cover":offer.cover,"installed_locally":false}),
        );
    }
    if !matches!(
        action,
        Action::Send
            | Action::Deny
            | Action::Revoked
            | Action::Recover
            | Action::Request { .. }
            | Action::Accept { .. }
    ) {
        return Err(invalid());
    }
    let source = root.join("source");
    if let Some(record) = load(v, "dispatch")? {
        if let Some(done) = refusal::terminal(v, run, &record, &action)? {
            return Ok(done);
        }
        let mut lease: Lease = serde_json::from_slice(&record)?;
        if lease.task() != ID || lease.scheduler() != MAC || lease.agent() != EXPORTER {
            return Err(invalid());
        }
        match lease.write() {
            Write::Submitted {
                operation, digest, ..
            }
            | Write::Verified { operation, digest }
                if operation == OP && digest == EXPECTED => {}
            _ => return Err(invalid()),
        }
        if let Action::Request { change } = action {
            if !matches!(lease.write(), Write::Submitted { .. }) {
                return Err(invalid());
            }
            if matches!(change, handoff::Change::Agent) {
                // Fence the previous review before returning the change command.
                save(v, "requested-agent", b"date-first")?;
            }
            return Ok(json!({"status":"request","payload_bytes":0,"submissions":0,
                "frame":{"install":run,"wire":STANDARD.encode(change.bytes())}}));
        }
        if matches!(action, Action::Deny | Action::Revoked) {
            return Ok(deny());
        }
        if let Action::Accept { frame } = action {
            if frame.get("decision").is_some() {
                if !matches!(lease.write(), Write::Submitted { .. }) {
                    return Err(invalid());
                }
                return refusal::accept(v, run, frame);
            }
            if frame != verified(run) {
                return Err(invalid());
            }
            if matches!(lease.write(), Write::Submitted { .. }) {
                lease
                    .verified(&lease.token(), OP.into(), EXPECTED.into())
                    .map_err(|_| invalid())?;
                save(v, "dispatch", &serde_json::to_vec(&lease)?)?;
            }
        }
        if matches!(lease.write(), Write::Verified { .. }) {
            return Ok(
                json!({"status":"verified","frame":verified(run),"payload_bytes":0,"submissions":0}),
            );
        }
        let query = query_bytes();
        return Ok(
            json!({"status":"pending","payload_bytes":0,"submissions":0,"query_bytes":query.len(),
            "frame":{"install":run,"wire":STANDARD.encode(query)}}),
        );
    }
    // An interrupted first send cannot mint another dispatch on this installation.
    if !matches!(action, Action::Send | Action::Deny | Action::Revoked) || source.try_exists()? {
        return Err(invalid());
    }
    let mut phone = Phone::new(offer, source);
    let permits = if matches!(action, Action::Deny) {
        HashMap::new()
    } else {
        phone.consent(&FILES)
    };
    if matches!(action, Action::Revoked) {
        phone.policy.revoke(&grants(FILES[1]).1);
    }
    let mut response = Ok(deny());
    let reply=phone.dispatch(&permits, |wire,first| {
        assert!(first);
        let mut lease=Lease::new(ID.into(),EXPORTER.into(),MAC.into()).unwrap();
        lease.submit(&lease.token(),OP.into(),EXPECTED.into()).unwrap();
        response=save(v,"dispatch",&serde_json::to_vec(&lease).unwrap()).map(|_| json!({
            "status":"submitted","wire_bytes":wire.len(),"frame":{"install":run,"wire":STANDARD.encode(wire)}
        }));
        Reply::Unknown
    });
    assert!(matches!(reply, Reply::Denied | Reply::Unknown));
    let mut result = response?;
    result["payload_bytes"] = json!(phone.calls.payload_bytes);
    result["submissions"] = json!(phone.calls.submissions);
    Ok(result)
}

fn wire(frame: Value, run: &str) -> io::Result<Vec<u8>> {
    if frame["install"] != run || frame.as_object().map(|o| o.len()) != Some(2) {
        return Err(invalid());
    }
    STANDARD
        .decode(frame["wire"].as_str().ok_or_else(invalid)?)
        .map_err(|_| invalid())
}

fn mac(v: &NativeVault, run: &str, action: Action) -> io::Result<Value> {
    let unknown = json!({"status":"unknown","write_calls":0});
    if let Action::Query { frame } = action {
        if wire(frame, run)? != query_bytes() {
            return Err(invalid());
        }
        let task = match v.restore(ID) {
            Ok(task) => task,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(unknown),
            Err(e) => return Err(e),
        };
        if handoff::writer_current(v, &task, false).is_err() {
            return Ok(unknown);
        }
        if matches!(task.lease().write(), Write::Ready) {
            return Ok(refusal::query(v, run, &task)?.unwrap_or(unknown));
        }
        return match probe(v) {
            Some(digest) if digest == EXPECTED => {
                Ok(json!({"status":"verified","frame":verified(run),"cover":2,"write_calls":0}))
            }
            _ => Ok(unknown),
        };
    }
    let current = match v.restore(ID) {
        Ok(task) => Some(task),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    if matches!(action, Action::Interview) {
        return handoff::continue_interview(v);
    }
    if let Some(task) = &current {
        if !matches!(task.lease().write(), Write::Ready) {
            handoff::writer_current(v, task, matches!(action, Action::RecoverAgent { .. }))?;
        }
    }
    if matches!(action, Action::Stats) {
        return handoff::stats(v);
    }
    if matches!(action, Action::VerifyHandoff) {
        return handoff::verify(v, run);
    }
    let review = handoff::review(
        run,
        current
            .as_ref()
            .map(|task| task.lease().agent())
            .unwrap_or("original-first"),
    );
    let pending = json!({"status":"review","review":review,"task":ID,"operation":OP,"executor":MAC,"cover":2,"required":FILES,"write_calls":0});
    let denied = json!({"status":"denied","write_calls":0});
    if load(v, "refused")?.is_some() {
        return Ok(denied);
    }
    // Rebinding alone retires the old approval even while the Agent name is unchanged.
    let ready = current
        .as_ref()
        .filter(|task| task.snapshot().status == Status::Review)
        .map(|task| refusal::review_revision(v, task))
        .transpose()?;
    if let Action::ResumeReview { revision } = action {
        if ready != Some(revision) {
            return Err(invalid());
        }
        return Ok(pending);
    }
    let late = matches!(action, Action::Late { .. });
    match action {
        Action::RecoverAgent { frame } => {
            let task = current.ok_or_else(invalid)?;
            if wire(frame, run)? != handoff::Change::Recovery.bytes()
                || !matches!(task.lease().write(), Write::Submitted { .. })
            {
                return Err(invalid());
            }
            return handoff::agent(v, run, task);
        }
        Action::SwitchAgent {
            frame,
            review: previous,
        } => {
            if ready.is_none()
                || previous != review
                || wire(frame, run)? != handoff::Change::Agent.bytes()
            {
                return Err(invalid());
            }
            return handoff::agent(v, run, current.ok_or_else(invalid)?);
        }
        Action::SwitchScheduler { frame } | Action::Late { frame } => {
            if wire(frame, run)? != handoff::Change::Scheduler.bytes() {
                return Err(invalid());
            }
            return handoff::scheduler(v, current.ok_or_else(invalid)?, late);
        }
        _ => {}
    }
    let staged = load(v, "received")?;
    if let Action::Receive { frame } = action {
        let bytes = wire(frame, run)?;
        let request = delivery(&bytes)?;
        if let Some(previous) = staged {
            if previous != bytes {
                return Err(invalid());
            }
            return Ok(if v.restore(ID)?.snapshot().status == Status::Review {
                pending
            } else {
                unknown
            });
        }
        if v.restore(ID).err().map(|e| e.kind()) != Some(io::ErrorKind::NotFound) {
            return Err(invalid());
        }
        let digest = export(v, request, Export::Review);
        if digest != EXPECTED {
            return Err(invalid());
        }
        save(v, "received", &bytes)?;
        return Ok(pending);
    }
    let approval = match &action {
        Action::Approve { review } | Action::ApproveLoss { review } | Action::Reject { review } => {
            review
        }
        _ => return Err(invalid()),
    };
    if approval != &review {
        return Err(invalid());
    }
    let bytes = staged.ok_or_else(invalid)?;
    let task = current.ok_or_else(invalid)?;
    if task.snapshot().status != Status::Review {
        return Ok(unknown);
    }
    if matches!(action, Action::Reject { .. }) {
        refusal::commit(v, run, &task)?;
        return Ok(denied);
    }
    if std::env::var_os("P034_HOST_ROOT").is_some() {
        host::writer_grant(v)?;
    }
    let mode = if matches!(action, Action::ApproveLoss { .. }) {
        Export::LoseReceipt
    } else {
        Export::Approve(EXPECTED.into())
    };
    let digest = export(v, delivery(&bytes)?, mode);
    assert_eq!(digest, EXPECTED);
    Ok(json!({"status":"written","write_calls":1}))
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn fixture_key(role: &str, run: &str) -> [u8; 32] {
    Sha256::digest(format!("synthetic-only/{role}/{run}")).into()
}

pub fn serve() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [role, run] = args.as_slice() else {
        return Err(invalid());
    };
    if run.len() != 32
        || !run
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(invalid());
    }
    let device = match role.as_str() {
        "phone" => PHONE,
        "mac" => MAC,
        _ => return Err(invalid()),
    };
    let mut line = Vec::new();
    io::stdin().lock().take(4097).read_until(b'\n', &mut line)?;
    if line.pop() != Some(b'\n') || line.len() > 4096 {
        return Err(invalid());
    }
    let action = serde_json::from_slice(&line)?;
    let base = PathBuf::from(std::env::var_os("TMPDIR").ok_or_else(invalid)?);
    if !base.is_absolute() {
        return Err(invalid());
    }
    let metadata = fs::symlink_metadata(&base)?;
    if !metadata.is_dir()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o777 != 0o700
    {
        return Err(invalid());
    }
    let root = base.join(format!("pawko-p08-{role}-{run}"));
    match fs::DirBuilder::new().mode(0o700).create(&root) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let dir = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(&root)?;
    let key = fixture_key(role, run);
    let vault = NativeVault::open(dir, key, "fixture-user".into(), device.into())?
        .with_isolated_run(run.clone())?;
    // The directory lock handles a single copy. Hold the independent installation
    // lock across restore, grant check, anchor CAS, readback and stdout publication.
    let _writer = if device == MAC && !matches!(action, Action::Interview) {
        Some(anchor::lock_executor(run)?)
    } else {
        None
    };
    let result = if device == PHONE {
        phone(&vault, root, run, action)?
    } else {
        mac(&vault, run, action)?
    };
    let response = serde_json::to_vec(&result)?;
    if response.len() > 4096 {
        return Err(invalid());
    }
    let mut out = io::stdout().lock();
    out.write_all(&response)?;
    out.write_all(b"\n")?;
    out.flush()
}
