//! Isolated ordinary-draft host. Only the fixture builder and the selecting host
//! may write the private installation. A completion supplies no authority or proof.
use super::*;

fn context(s: &Scope) -> Value {
    json!({"user":s.user,"device":s.device,"page":s.page,"task":s.task,
           "action":s.action,"app":s.resource})
}

fn binding(d: &Path, id: &str, build: usize) -> PathBuf {
    d.join(format!("preview-{}-{build}.json", digest(id.as_bytes())))
}

// The locked synthetic builder has already signed the fixed outputs. The host
// assigns one of its independent receipts when queuing, before callback delivery.
pub(super) fn dispatch(d: &Path, id: &str, source_hash: &str, task: &str, build: usize) {
    let receipts = jsonfile(&d.join("builder-receipts.json"));
    let base = &receipts[0];
    let target = &receipts[build - 1];
    assert_eq!(base["app"], APP);
    assert_eq!(base["build"], 1);
    assert_eq!(target["app"], APP);
    assert_eq!(target["build"], build);
    let record = json!({
        "request":id, "source":source_hash, "scope":context(&scope(task,"version.preview")),
        "base":base,"target":target,"approved":caps()
    });
    let file = fs::File::create_new(binding(d, id, build)).unwrap();
    serde_json::to_writer(file, &record).unwrap();
}

// Only the host retains this handle. Tickets remain scoped to their issuing session.
pub(super) struct Preview<'a> {
    record: Value,
    selected: &'a str,
    read: Ticket,
    open: Ticket,
    preview: Ticket,
}

pub(super) fn select<'a>(
    d: &Path,
    h: &mut ExclusiveHost,
    selected: &'a str,
    task: &str,
    build: usize,
) -> Result<Preview<'a>, String> {
    let file = fs::File::open(binding(d, selected, build)).map_err(|_| "host build record missing")?;
    let record: Value = serde_json::from_reader(file).map_err(|_| "host build record invalid")?;
    let signer = fs::File::open(d.join("builder-receipts.json")).map_err(|_| "builder proof missing")?;
    let receipts: Vec<Value> = serde_json::from_reader(signer).map_err(|_| "builder proof invalid")?;
    if receipts.is_empty()
        || receipts.first() != record.get("base")
        || receipts.get(build.checked_sub(1).ok_or("invalid build")?) != record.get("target")
        || record["base"]["build"] != 1
        || record["base"]["app"] != APP
        || record["target"]["app"] != APP
    {
        return Err("unbound builder proof".into());
    }
    if record["request"] != selected
        || record["scope"] != context(&scope(task, "version.preview"))
        || record["target"]["build"] != build
    {
        return Err("host selection mismatch".into());
    }
    // Only the selecting fixture simulates the approved scopes. Completion cannot refresh a ticket.
    Ok(Preview {
        record,
        selected,
        read: issue(h, "host-inspection", "draft.read"),
        open: issue(h, "host-inspection", "version.open"),
        preview: issue(h, task, "version.preview"),
    })
}

impl Preview<'_> {
    pub(super) fn attestation(&self) -> Result<&str, String> {
        self.record["target"]["package"]
            .as_str()
            .ok_or_else(|| "host build digest missing".into())
    }

    pub(super) fn deliver(
        &self,
        h: &mut ExclusiveHost,
        callback_id: &str,
        bytes: &[u8],
        t: &TrustInput,
    ) -> Result<(), String> {
        if callback_id != self.selected {
            return Err("preview request mismatch".into());
        }
        let receipt = &self.record["target"];
        let expected = self.attestation()?;
        if digest(bytes) != expected {
            return Err("build attestation mismatch".into());
        }
        if self.record.get("approved") != Some(&json!(t.approved)) {
            return Err("preview authority changed".into());
        }
        h.execute(|s| {
            let (_, source, hash) = s
                .pending(&self.read, APP)?
                .into_iter()
                .find(|(id, _, _)| id == self.selected)
                .ok_or("selected draft unavailable")?;
            if digest(source.as_bytes()) != hash || self.record["source"] != hash {
                return Err("queued source mismatch".into());
            }
            let base = &self.record["base"];
            let id = base["package"].as_str().ok_or("missing base")?;
            let installed = s.reopen_version(&self.open, APP, id, t)?.ok_or("base missing")?;
            let mut store = open_store(t.directory, StoreAccess::Existing)?;
            store.add_root(t.root.clone());
            for (record, package) in [(base, installed.as_slice()), (receipt, bytes)] {
                let verified = pawko_personal_trust::verify(
                    &store,
                    package,
                    "",
                    APP,
                    &HostProfile::new(t.runtime),
                    t.approved,
                )?;
                if record["app"] != verified.app.id
                    || record["version"] != verified.app.version
                    || record["build"] != verified.app.build
                    || record["bundle"] != digest(verified.source.as_bytes())
                {
                    return Err("preview version or source mismatch".into());
                }
            }
            drop(store);
            s.preview_candidate(&self.preview, APP, self.selected, bytes, expected, t)
        })
    }
}
