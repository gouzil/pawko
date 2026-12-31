//! Isolated test adapter; never a production signer or protected store.
use nsh_package::{App, Contents, HostProfile, SecretKey, TrustStore, build, certify};
use pawko_album::{
    policy::{Policy, Scope},
    vault::task_index::{Head, HeadReader, HeadStore, PublishError, publish_record},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    version: u64,
    domain: String,
    installation: String,
    user: String,
    device: String,
    authorization_page: String,
    app: String,
    request: String,
    request_digest: String,
    base_digest: String,
    base_build: u64,
    target_build: u64,
    output_digest: String,
    capabilities_digest: String,
    package_digest: Option<String>,
    phase: String,
}
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn digest(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}
fn scope(b: &Binding) -> Scope {
    Scope {
        user: b.user.clone(),
        device: b.device.clone(),
        page: "protected-record".into(),
        action: "record.head".into(),
        task: b.domain.clone(),
        resource: b.installation.clone(),
    }
}
fn bytes(b: &Binding) -> Vec<u8> {
    serde_json::to_vec(b).unwrap()
}

fn write_new(path: &Path, data: &[u8]) -> Result<(), ()> {
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| ())?;
    f.write_all(data).map_err(|_| ())?;
    f.sync_all().map_err(|_| ())?;
    Ok(())
}
fn sync_parent(path: &Path) -> Result<(), ()> {
    fs::File::open(path.parent().ok_or(())?)
        .and_then(|f| f.sync_all())
        .map_err(|_| ())
}

// Test-only file implements the protocol, not platform rollback protection.
struct TestHead {
    path: PathBuf,
    scope: Scope,
    fault: Cell<u8>,
    allow_first: Cell<bool>,
}
impl HeadReader for TestHead {
    fn load(&self, s: &Scope) -> Result<Option<Head>, ()> {
        if s != &self.scope || self.path.with_extension("uncertain").exists() {
            return Err(());
        }
        let raw = match fs::read(&self.path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && self.allow_first.get() => {
                return Ok(None);
            }
            Err(_) => return Err(()),
        };
        let v: Value = serde_json::from_slice(&raw).map_err(|_| ())?;
        let version = v["version"].as_u64().ok_or(())?;
        if version == 0 {
            return Err(());
        }
        let digest: [u8; 32] = serde_json::from_value(v["digest"].clone()).map_err(|_| ())?;
        Ok(Some(Head::Current { version, digest }))
    }
}
impl HeadStore for TestHead {
    fn advance(&self, s: &Scope, expected: Option<&Head>, next: &Head) -> Result<(), ()> {
        if self.load(s)?.as_ref() != expected {
            return Err(());
        }
        let Head::Current { version, digest } = next else {
            return Err(());
        };
        let old = match expected {
            None if self.allow_first.get() => 0,
            Some(Head::Current { version, .. }) => *version,
            _ => return Err(()),
        };
        if *version != old.checked_add(1).ok_or(())? {
            return Err(());
        }
        let fence = self.path.with_extension("uncertain");
        write_new(&fence, b"unknown")?;
        sync_parent(&fence)?;
        if self.fault.get() == 1 {
            self.fault.set(0);
            return Err(());
        }
        let tmp = self.path.with_extension("next");
        write_new(
            &tmp,
            &serde_json::to_vec(&json!({"version":version,"digest":digest})).map_err(|_| ())?,
        )?;
        fs::rename(tmp, &self.path).map_err(|_| ())?;
        sync_parent(&self.path)?;
        if self.fault.get() == 2 {
            self.fault.set(0);
            return Err(());
        }
        if self.fault.get() == 3 {
            self.fault.set(0);
            return Ok(());
        }
        fs::remove_file(&fence).map_err(|_| ())?;
        sync_parent(&fence)?;
        self.allow_first.set(false);
        Ok(())
    }
}
fn staged_path(path: &Path, b: &Binding) -> Result<PathBuf, ()> {
    Ok(path.parent().ok_or(())?.join(format!(
        "{}-record-{}-{}",
        path.file_name().ok_or(())?.to_string_lossy(),
        b.version,
        hash(&bytes(b))
    )))
}
fn stage(path: &Path, b: &Binding) -> Result<(), ()> {
    let staged = staged_path(path, b)?;
    if staged.exists() {
        if fs::read(&staged).map_err(|_| ())? != bytes(b) {
            return Err(());
        }
        return Ok(());
    }
    write_new(&staged, &bytes(b))?;
    sync_parent(&staged)
}
fn provision(path: &Path, b: &Binding) -> TestHead {
    assert!(!path.exists());
    assert_eq!(b.version, 1);
    let head = TestHead {
        path: path.into(),
        scope: scope(b),
        fault: Cell::new(0),
        allow_first: Cell::new(true),
    };
    stage(path, b).unwrap();
    publish_record(&head, &scope(b), None, digest(&bytes(b))).unwrap();
    head
}

fn check(
    head: &dyn HeadReader,
    actual: &Binding,
    expected: &Binding,
    phase: &str,
) -> Result<(), ()> {
    let Some(Head::Current {
        version,
        digest: head_digest,
    }) = head.load(&scope(expected))?
    else {
        return Err(());
    };
    if version == 0
        || version != actual.version
        || actual.domain != "personal-build.v1"
        || actual != expected
        || actual.phase != phase
        || digest(&bytes(actual)) != head_digest
    {
        return Err(());
    }
    Ok(())
}
fn transition(head: &TestHead, before: &Binding, after: &Binding) -> Result<(), PublishError> {
    let s = scope(before);
    check(head, before, before, &before.phase).map_err(|_| PublishError::Unavailable)?;
    if scope(after) != s
        || after.version
            != before
                .version
                .checked_add(1)
                .ok_or(PublishError::Unavailable)?
    {
        return Err(PublishError::Unavailable);
    }
    let mut unchanged = after.clone();
    unchanged.phase = before.phase.clone();
    unchanged.version = before.version;
    match (before.phase.as_str(), after.phase.as_str()) {
        ("reconciled", "signed")
            if before.package_digest.is_none()
                && after.package_digest.as_ref().is_some_and(|v| v.len() == 64) =>
        {
            unchanged.package_digest = None
        }
        ("signed", "approved") | ("approved", "activated")
            if before.package_digest.is_some() && before.package_digest == after.package_digest => {
        }
        _ => return Err(PublishError::Unavailable),
    }
    if &unchanged != before {
        return Err(PublishError::Unavailable);
    }
    let old = head
        .load(&s)
        .map_err(|_| PublishError::Unavailable)?
        .ok_or(PublishError::Unavailable)?;
    stage(&head.path, after).map_err(|_| PublishError::Unavailable)?;
    publish_record(head, &s, Some(&old), digest(&bytes(after)))?;
    Ok(())
}

struct HostContext<'a> {
    install: &'a Path,
    root: &'a nsh_package::PublicKey,
    caps: &'a Value,
}
fn installation_id(install: &Path, root: &nsh_package::PublicKey) -> Result<String, String> {
    let path = install.canonicalize().map_err(|e| e.to_string())?;
    Ok(hash(
        format!("{}\0{}", path.display(), root.to_base64()).as_bytes(),
    ))
}
fn checked_state(ctx: &HostContext<'_>, b: &Binding) -> Result<(), String> {
    if b.installation != installation_id(ctx.install, ctx.root)? {
        return Err("installation mismatch".into());
    }
    let db = rusqlite::Connection::open_with_flags(
        ctx.install.join("state.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| e.to_string())?;
    let (request, request_digest, status): (String, String, String) = db
        .query_row(
            "SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
            rusqlite::params![b.user, b.app, b.request],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| "request unavailable")?;
    if !matches!(status.as_str(), "chat_claimed" | "enabled")
        || request_digest != b.request_digest
        || hash(request.as_bytes()) != b.request_digest
    {
        return Err("request mismatch".into());
    }
    let parsed: Value = serde_json::from_str(&request).map_err(|_| "request invalid")?;
    if parsed["kind"] != "personal.conversation.v1"
        || parsed["base"]["build"] != b.base_build
        || parsed["base"]["sha256"] != b.base_digest
    {
        return Err("base mismatch".into());
    }
    let (base, build): (Vec<u8>, i64) = db
        .query_row(
            "SELECT package,build FROM current_versions WHERE user=?1 AND app=?2",
            rusqlite::params![b.user, b.app],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "base unavailable")?;
    if b.target_build <= b.base_build {
        return Err("base mismatch".into());
    }
    let mut trust = pawko_personal_trust::open_store(
        &ctx.install.join("trust"),
        pawko_personal_trust::StoreAccess::Existing,
    )?;
    trust.add_root(ctx.root.clone());
    if status == "chat_claimed" {
        if build != b.base_build as i64
            || hash(&base) != b.base_digest
            || trust.accepted_build(&b.app) != Some(b.base_build)
        {
            return Err("base mismatch".into());
        }
    } else if build != b.target_build as i64
        || b.package_digest.as_deref() != Some(hash(&base).as_str())
        || trust.accepted_build(&b.app) != Some(b.target_build)
    {
        return Err("base mismatch".into());
    }
    pawko_personal_trust::verify(
        &trust,
        &base,
        "",
        &b.app,
        &HostProfile::new("0.11.1"),
        &Some(ctx.caps.clone()),
    )?;
    Ok(())
}

fn checked_package(
    ctx: &HostContext<'_>,
    head: &dyn HeadReader,
    binding: &Binding,
    package: &[u8],
    trust: &TrustStore,
    caps: &Value,
    phase: &str,
) -> Result<(), String> {
    check(head, binding, binding, phase).map_err(|_| "build anchor mismatch")?;
    checked_state(ctx, binding)?;
    if binding.package_digest.as_deref() != Some(hash(package).as_str())
        || binding.capabilities_digest != hash(caps.to_string().as_bytes())
    {
        return Err("candidate mismatch".into());
    }
    let verified = pawko_personal_trust::verify(
        trust,
        package,
        "",
        &binding.app,
        &HostProfile::new("0.11.1"),
        &Some(caps.clone()),
    )?;
    if verified.app.build != binding.target_build
        || hash(verified.source.as_bytes()) != binding.output_digest
    {
        return Err("candidate mismatch".into());
    }
    Ok(())
}

// Explicit test-host reconciliation; the filesystem remains only a test double.
fn reconcile_signed(
    head: &TestHead,
    ctx: &HostContext<'_>,
    expected: &Binding,
    package: &[u8],
    trust: &TrustStore,
    caps: &Value,
) -> Result<(), String> {
    if expected.phase != "signed" || scope(expected) != head.scope {
        return Err("scope mismatch".into());
    }
    checked_state(ctx, expected)?;
    if expected.package_digest.as_deref() != Some(hash(package).as_str())
        || expected.capabilities_digest != hash(caps.to_string().as_bytes())
    {
        return Err("candidate mismatch".into());
    }
    let verified = pawko_personal_trust::verify(
        trust,
        package,
        "",
        &expected.app,
        &HostProfile::new("0.11.1"),
        &Some(caps.clone()),
    )?;
    if verified.app.build != expected.target_build
        || hash(verified.source.as_bytes()) != expected.output_digest
    {
        return Err("candidate mismatch".into());
    }
    let record = fs::read(staged_path(&head.path, expected).map_err(|_| "stage missing")?)
        .map_err(|_| "stage missing")?;
    if record != bytes(expected) {
        return Err("stage mismatch".into());
    }
    let raw: Value = serde_json::from_slice(&fs::read(&head.path).map_err(|_| "head missing")?)
        .map_err(|_| "head invalid")?;
    let got: [u8; 32] =
        serde_json::from_value(raw["digest"].clone()).map_err(|_| "head invalid")?;
    if raw["version"].as_u64() != Some(expected.version) || got != digest(&record) {
        return Err("head mismatch".into());
    }
    fs::remove_file(head.path.with_extension("uncertain")).map_err(|_| "uncertainty missing")?;
    sync_parent(&head.path).map_err(|_| "sync unavailable")?;
    check(head, expected, expected, "signed").map_err(|_| "head unavailable".to_owned())
}

fn checked_sign<F>(
    service: &mut pawko_personal_shared::Service,
    ctx: &HostContext<'_>,
    authorization: pawko_personal_shared::policy::Scope,
    head: &dyn HeadReader,
    actual: &Binding,
    expected: &Binding,
    source: &[u8],
    caps: &Value,
    signer: F,
) -> Result<Vec<u8>, String>
where
    F: FnOnce() -> Result<Vec<u8>, String>,
{
    if authorization.user != expected.user
        || authorization.device != expected.device
        || authorization.page != expected.authorization_page
        || authorization.action != "build.sign"
        || authorization.task != expected.request
        || authorization.resource != expected.app
    {
        return Err("signing scope mismatch".into());
    }
    service.authorize(authorization)?;
    check(head, actual, expected, "reconciled").map_err(|_| "build anchor mismatch")?;
    checked_state(ctx, expected)?;
    if hash(source) != expected.output_digest
        || hash(caps.to_string().as_bytes()) != expected.capabilities_digest
    {
        return Err("build output mismatch".into());
    }
    signer()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (PathBuf, Binding, Value, Vec<u8>) {
        let dir = std::env::temp_dir().join(format!("pawko-binding-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let caps = json!({"network":{"hosts":[],"http":[]},"host":["pawko.split.open","pawko.split.update"]});
        let source = fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../task-3e584a018c3b/observed/generated-bundle.js"),
        )
        .unwrap();
        assert_eq!(
            hash(&source),
            "f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5"
        );
        let b = Binding {
            version: 1,
            domain: "personal-build.v1".into(),
            installation: "unconfigured".into(),
            user: "alice".into(),
            device: "isolated".into(),
            authorization_page: "personal-build".into(),
            app: "com.example.e8.binding".into(),
            request: "revision-1".into(),
            request_digest: hash(b"canonical synthetic request"),
            base_digest: hash(b"verified base package"),
            base_build: 1,
            target_build: 2,
            output_digest: hash(&source),
            capabilities_digest: hash(caps.to_string().as_bytes()),
            package_digest: None,
            phase: "reconciled".into(),
        };
        (dir, b, caps, source)
    }
    fn permit(policy: &mut Policy, s: &Scope) -> pawko_album::policy::Permit {
        assert!(policy.grant(s.clone()));
        policy.authorize(s).unwrap()
    }
    #[test]
    #[ignore = "requires the isolated queued request fixture"]
    fn legacy_request_fixture() {
        let job = PathBuf::from(std::env::var("PAWKO_E8_EXTERNAL_JOB").unwrap());
        let install = job.join("install");
        let public = nsh_package::PublicKey::from_base64(
            fs::read_to_string(job.join("root.pub")).unwrap().trim(),
        )
        .unwrap();
        let caps: Value =
            serde_json::from_slice(&fs::read(job.join("capabilities.json")).unwrap()).unwrap();
        let app = "com.example.n07.healthy";
        let request = "offline-revision";
        let trust = pawko_personal_shared::recovery::TrustInput {
            directory: &install.join("trust"),
            root: &public,
            approved: &Some(caps),
            runtime: "0.11.1",
        };
        let mut host =
            pawko_personal_shared::exclusive::ExclusiveHost::acquire(&install, "alice", "isolated")
                .unwrap();
        host.recover().unwrap();
        let issue = |h: &mut pawko_personal_shared::exclusive::ExclusiveHost, action: &str| {
            let sc = pawko_personal_shared::policy::Scope {
                user: "alice".into(),
                device: "isolated".into(),
                page: "offline-task".into(),
                action: action.into(),
                task: request.into(),
                resource: app.into(),
            };
            h.execute(|s| {
                s.grant(sc.clone())?;
                s.authorize(sc)
            })
            .unwrap()
        };
        let read = issue(&mut host, "conversation.read");
        let record = pawko_personal_shared::conversation::open(&mut host, &read, app, request)
            .unwrap()
            .unwrap();
        assert_eq!(record.status, "chat_pending");
        let base = record.request.base.as_ref().unwrap();
        let legacy = format!(
            "{{\"kind\":\"personal.conversation.v1\",\"prompt\":{},\"base\":{{\"build\":{},\"sha256\":{}}}}}",
            serde_json::to_string(&record.request.prompt).unwrap(),
            base.build,
            serde_json::to_string(&base.package_sha256).unwrap()
        );
        let digest = hash(legacy.as_bytes());
        let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();
        assert_eq!(db.execute("UPDATE requests SET source=?1,digest=?2 WHERE user='alice' AND app=?3 AND request=?4 AND status='chat_pending'",rusqlite::params![legacy,digest,app,request]).unwrap(),1);
        fs::write(
            job.join("legacy-fixture.json"),
            json!({"source":legacy,"digest":digest}).to_string(),
        )
        .unwrap();
        println!(
            "LEGACY_FIXTURE pid={} inserted synthetic historic preserve-order bytes",
            std::process::id()
        );
    }
    #[test]
    #[ignore = "requires the isolated real builder job before dispatch"]
    fn lost_builder_queue_claim() {
        let job = PathBuf::from(std::env::var("PAWKO_E8_EXTERNAL_JOB").unwrap());
        let install = job.join("install");
        let public = nsh_package::PublicKey::from_base64(
            fs::read_to_string(job.join("root.pub")).unwrap().trim(),
        )
        .unwrap();
        let caps: Value =
            serde_json::from_slice(&fs::read(job.join("capabilities.json")).unwrap()).unwrap();
        let app = "com.example.n07.healthy";
        let request = "offline-revision";
        let base = fs::read(job.join("v1.nshpkg")).unwrap();
        let trust = pawko_personal_shared::recovery::TrustInput {
            directory: &install.join("trust"),
            root: &public,
            approved: &Some(caps),
            runtime: "0.11.1",
        };
        let mut host =
            pawko_personal_shared::exclusive::ExclusiveHost::acquire(&install, "alice", "isolated")
                .unwrap();
        host.recover().unwrap();
        let issue = |h: &mut pawko_personal_shared::exclusive::ExclusiveHost, action: &str| {
            let sc = pawko_personal_shared::policy::Scope {
                user: "alice".into(),
                device: "isolated".into(),
                page: "offline-task".into(),
                action: action.into(),
                task: request.into(),
                resource: app.into(),
            };
            h.execute(|s| {
                s.grant(sc.clone())?;
                s.authorize(sc)
            })
            .unwrap()
        };
        let q = issue(&mut host, "conversation.queue");
        let v = issue(&mut host, "version.open");
        let g = issue(&mut host, "conversation.generate");
        let req=pawko_personal_shared::conversation::Request{prompt:"保留原分账成员、总额、默认权重和现有输入，新增一个滑杆，用户操作时将所有成员的权重设置为相同数值。".into(),base:Some(pawko_personal_shared::conversation::BaseVersion{build:1,package_sha256:hash(&base)})};
        assert!(
            pawko_personal_shared::conversation::enqueue(
                &mut host, &q, &v, app, request, &req, &trust
            )
            .unwrap()
        );
        assert!(
            !pawko_personal_shared::conversation::enqueue(
                &mut host, &q, &v, app, request, &req, &trust
            )
            .unwrap()
        );
        rusqlite::Connection::open(install.join("state.sqlite")).unwrap().execute_batch("CREATE TABLE n08_audit(event TEXT NOT NULL); CREATE TRIGGER n08_claim AFTER UPDATE OF status ON requests WHEN NEW.request='offline-revision' AND OLD.status='chat_pending' AND NEW.status='chat_claimed' BEGIN INSERT INTO n08_audit VALUES ('claim'); END; CREATE TRIGGER n08_approval AFTER INSERT ON recovery_intents WHEN NEW.request='offline-revision' BEGIN INSERT INTO n08_audit VALUES ('approval'); END; CREATE TRIGGER n08_enable AFTER INSERT ON activations WHEN NEW.request='offline-revision' BEGIN INSERT INTO n08_audit VALUES ('enable'); END;").unwrap();
        let delivered = Cell::new(0);
        assert!(
            pawko_personal_shared::conversation::claim(
                &mut host,
                &g,
                &v,
                app,
                request,
                &trust,
                |r| {
                    delivered.set(delivered.get() + 1);
                    fs::write(
                        job.join("model-request.json"),
                        json!({"prompt":r.prompt,"base":{"build":1,"sha256":hash(&base)}})
                            .to_string(),
                    )
                    .map_err(|e| e.to_string())
                }
            )
            .unwrap()
        );
        assert!(
            !pawko_personal_shared::conversation::claim(
                &mut host,
                &g,
                &v,
                app,
                request,
                &trust,
                |_| panic!("duplicate claim")
            )
            .unwrap()
        );
        assert_eq!(delivered.get(), 1);
        println!(
            "CROSS_JSON_QUEUE pid={} preserve_order=off claim=1",
            std::process::id()
        );
    }
    #[test]
    #[ignore = "requires the isolated real builder lost-receipt job"]
    fn lost_builder_controlled_signing() {
        let job = PathBuf::from(std::env::var("PAWKO_E8_EXTERNAL_JOB").unwrap());
        let signer = PathBuf::from(std::env::var("PAWKO_E8_SIGNER_DIR").unwrap());
        let install = job.join("install");
        let public = nsh_package::PublicKey::from_base64(
            fs::read_to_string(job.join("root.pub")).unwrap().trim(),
        )
        .unwrap();
        let root = SecretKey::from_base64(
            fs::read_to_string(signer.join("root.secret"))
                .unwrap()
                .trim(),
        )
        .unwrap();
        let release = SecretKey::from_base64(
            fs::read_to_string(signer.join("release.secret"))
                .unwrap()
                .trim(),
        )
        .unwrap();
        assert_eq!(root.public(), public);
        let source = fs::read(job.join("built/build/bundle.js")).unwrap();
        assert_eq!(
            hash(&source),
            "f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5"
        );
        let tsx = fs::read(job.join("source/App.tsx")).unwrap();
        assert_eq!(
            hash(&tsx),
            "6cdb3df1e9ae4f18f002c7e5d617cdd6f7d1590be550fb8b4bd20509ebf0f947"
        );
        let model = fs::read(job.join("model.json")).unwrap();
        assert_eq!(
            hash(&model),
            "ed57ada7eab3fb1e75329bbaf758ab44d46110990d5cbaa641cebef8cbeac2dd"
        );
        assert_eq!(fs::read_to_string(job.join("builder-count")).unwrap(), "1");
        let record: Value =
            serde_json::from_slice(&fs::read(job.join("build-record.json")).unwrap()).unwrap();
        let model_request: Value =
            serde_json::from_slice(&fs::read(job.join("model-request.json")).unwrap()).unwrap();
        let caps: Value =
            serde_json::from_slice(&fs::read(job.join("built/build/capabilities.json")).unwrap())
                .unwrap();
        let original_caps: Value =
            serde_json::from_slice(&fs::read(job.join("capabilities.json")).unwrap()).unwrap();
        assert_eq!(caps, original_caps);
        let app = "com.example.n07.healthy";
        let request = "offline-revision";
        let db = rusqlite::Connection::open_with_flags(
            install.join("state.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let (source_req,request_digest,status):(String,String,String)=db.query_row("SELECT source,digest,status FROM requests WHERE user='alice' AND app=?1 AND request=?2",rusqlite::params![app,request],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
        assert_eq!(status, "chat_claimed");
        assert_eq!(hash(source_req.as_bytes()), request_digest);
        if job.join("legacy-fixture.json").exists() {
            let original: Value =
                serde_json::from_slice(&fs::read(job.join("legacy-fixture.json")).unwrap())
                    .unwrap();
            assert_eq!(original["source"], source_req);
            assert_eq!(original["digest"], request_digest);
            println!("LEGACY_UNCHANGED signer read original bytes and digest");
        }
        let parsed: Value = serde_json::from_str(&source_req).unwrap();
        let base = fs::read(job.join("v1.nshpkg")).unwrap();
        let base_digest = hash(&base);
        assert_eq!(parsed["prompt"], model_request["prompt"]);
        assert_eq!(parsed["base"], model_request["base"]);
        assert_eq!(parsed["base"]["build"], 1);
        assert_eq!(parsed["base"]["sha256"], base_digest);
        assert_eq!(record["id"], request);
        assert_eq!(record["base_sha256"], base_digest);
        assert_eq!(record["model_sha256"], hash(&model));
        assert_eq!(record["bundle_sha256"], hash(&source));
        let (title, inputs): (String, String) = db
            .query_row(
                "SELECT title,inputs FROM drafts WHERE user='alice' AND app=?1",
                [app],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(title, "家庭旅行本地标题");
        let expected: Value =
            serde_json::from_slice(&fs::read(job.join("expected-input.json")).unwrap()).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&inputs).unwrap(), expected);
        assert_ne!(expected["weights"], json!([10, 10, 10]));
        drop(db);
        let context = HostContext {
            install: &install,
            root: &public,
            caps: &caps,
        };
        let binding = Binding {
            version: 1,
            domain: "personal-build.v1".into(),
            installation: installation_id(&install, &public).unwrap(),
            user: "alice".into(),
            device: "isolated".into(),
            authorization_page: "offline-task".into(),
            app: app.into(),
            request: request.into(),
            request_digest,
            base_digest,
            base_build: 1,
            target_build: 2,
            output_digest: hash(&source),
            capabilities_digest: hash(caps.to_string().as_bytes()),
            package_digest: None,
            phase: "reconciled".into(),
        };
        let mut host =
            pawko_personal_shared::exclusive::ExclusiveHost::acquire(&install, "alice", "isolated")
                .unwrap();
        host.recover().unwrap();
        let issue = |h: &mut pawko_personal_shared::exclusive::ExclusiveHost, action: &str| {
            let sc = pawko_personal_shared::policy::Scope {
                user: "alice".into(),
                device: "isolated".into(),
                page: "offline-task".into(),
                action: action.into(),
                task: request.into(),
                resource: app.into(),
            };
            h.execute(|s| {
                s.grant(sc.clone())?;
                s.authorize(sc)
            })
            .unwrap()
        };
        let generate = issue(&mut host, "conversation.generate");
        let version = issue(&mut host, "version.open");
        let req = pawko_personal_shared::conversation::Request {
            prompt: parsed["prompt"].as_str().unwrap().into(),
            base: Some(pawko_personal_shared::conversation::BaseVersion {
                build: 1,
                package_sha256: binding.base_digest.clone(),
            }),
        };
        assert!(
            !pawko_personal_shared::conversation::claim(
                &mut host,
                &generate,
                &version,
                app,
                request,
                &pawko_personal_shared::recovery::TrustInput {
                    directory: &install.join("trust"),
                    root: &public,
                    approved: &Some(caps.clone()),
                    runtime: "0.11.1"
                },
                |_| panic!("duplicate claim")
            )
            .unwrap()
        );
        assert_eq!(req.prompt, model_request["prompt"]);
        let sign_scope = pawko_personal_shared::policy::Scope {
            user: "alice".into(),
            device: "isolated".into(),
            page: "offline-task".into(),
            action: "build.sign".into(),
            task: request.into(),
            resource: app.into(),
        };
        host.execute(|s| s.grant(sign_scope.clone()).map(|_| ()))
            .unwrap();
        let missing_head = TestHead {
            path: job.join("unprovisioned-head"),
            scope: scope(&binding),
            fault: Cell::new(0),
            allow_first: Cell::new(false),
        };
        assert!(
            host.execute(|s| Ok(checked_sign(
                s,
                &context,
                sign_scope.clone(),
                &missing_head,
                &binding,
                &binding,
                &source,
                &caps,
                || panic!("unverified sign")
            )))
            .unwrap()
            .is_err()
        );
        println!("REAL_SIGN_MISSING_REFUSED no signature before reconciled head");
        let head = host
            .execute(|s| {
                s.authorize(sign_scope.clone())?;
                Ok(provision(&job.join("independent-build-head"), &binding))
            })
            .unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let cert = certify(
            &root,
            &release.public(),
            &[app.into()],
            now - 60,
            now + 3600,
        );
        println!(
            "REAL_TEST_CERT now={now} not_before={} not_after={}",
            now - 60,
            now + 3600
        );
        let calls = Cell::new(0);
        let package = host
            .execute(|s| {
                checked_sign(
                    s,
                    &context,
                    sign_scope.clone(),
                    &head,
                    &binding,
                    &binding,
                    &source,
                    &caps,
                    || {
                        calls.set(calls.get() + 1);
                        build(
                            &Contents::new(
                                App {
                                    id: app.into(),
                                    name: "Synthetic recovered candidate".into(),
                                    version: "2".into(),
                                    build: 2,
                                },
                                String::from_utf8(source.clone()).unwrap(),
                            )
                            .capabilities(caps.clone()),
                            &release,
                            &cert,
                        )
                        .map_err(|e| e.to_string())
                    },
                )
            })
            .unwrap();
        assert_eq!(calls.get(), 1);
        let mut trust = TrustStore::new();
        trust.add_root(public.clone());
        let checked = pawko_personal_trust::verify(
            &trust,
            &package,
            "",
            app,
            &HostProfile::new("0.11.1"),
            &Some(caps.clone()),
        )
        .unwrap();
        assert_eq!(hash(checked.source.as_bytes()), binding.output_digest);
        let mut signed = binding.clone();
        signed.version = 2;
        signed.phase = "signed".into();
        signed.package_digest = Some(hash(&package));
        host.execute(|s| {
            s.authorize(sign_scope.clone())?;
            transition(&head, &binding, &signed).map_err(|_| "head uncertain".to_owned())
        })
        .unwrap();
        let ti = pawko_personal_shared::recovery::TrustInput {
            directory: &install.join("trust"),
            root: &public,
            approved: &Some(caps.clone()),
            runtime: "0.11.1",
        };
        let preview = issue(&mut host, "version.preview");
        assert_eq!(
            host.execute(|s| Ok(s.preview_candidate(
                &preview,
                app,
                request,
                &package,
                &hash(&package),
                &ti
            )))
            .unwrap()
            .unwrap_err(),
            "conversation build authority unavailable"
        );
        let approve_scope = pawko_personal_shared::policy::Scope {
            action: "build.approve".into(),
            ..sign_scope.clone()
        };
        host.execute(|s| s.grant(approve_scope.clone()).map(|_| ()))
            .unwrap();
        let mut approved = signed.clone();
        approved.version = 3;
        approved.phase = "approved".into();
        host.execute(|s| {
            s.authorize(approve_scope.clone())?;
            checked_package(&context, &head, &signed, &package, &trust, &caps, "signed")?;
            transition(&head, &signed, &approved).map_err(|_| "head uncertain".to_owned())
        })
        .unwrap();
        assert!(
            host.execute(|s| Ok(checked_sign(
                s,
                &context,
                sign_scope.clone(),
                &head,
                &binding,
                &binding,
                &source,
                &caps,
                || panic!("duplicate signing")
            )))
            .unwrap()
            .is_err()
        );
        let enable = issue(&mut host, "version.enable");
        assert_eq!(
            host.execute(|s| Ok(s.prepare_recovery(&enable, app, request, &hash(&package), &ti)))
                .unwrap()
                .unwrap_err(),
            "conversation build authority unavailable"
        );
        assert_eq!(
            host.execute(|s| Ok(s.resume_recovery(&enable, app, request, &hash(&package), &ti)))
                .unwrap()
                .unwrap_err(),
            "conversation build authority unavailable"
        );
        fs::write(job.join("controlled-v2.nshpkg"), &package).unwrap();
        fs::write(job.join("controlled-approved.json"), bytes(&approved)).unwrap();
        println!(
            "REAL_LOST_SIGN pid={} builder_pid={} claim=1 controlled_sign=1 simulated_approval=1 activation=0 default_rejected title/input retained",
            std::process::id(),
            record["pid"]
        );
    }
    #[test]
    #[ignore = "requires a controlled signing job after lost builder receipt"]
    fn lost_builder_reopen() {
        let job = PathBuf::from(std::env::var("PAWKO_E8_EXTERNAL_JOB").unwrap());
        let install = job.join("install");
        let public = nsh_package::PublicKey::from_base64(
            fs::read_to_string(job.join("root.pub")).unwrap().trim(),
        )
        .unwrap();
        let caps: Value =
            serde_json::from_slice(&fs::read(job.join("capabilities.json")).unwrap()).unwrap();
        let binding: Binding =
            serde_json::from_slice(&fs::read(job.join("controlled-approved.json")).unwrap())
                .unwrap();
        let package = fs::read(job.join("controlled-v2.nshpkg")).unwrap();
        let head = TestHead {
            path: job.join("independent-build-head"),
            scope: scope(&binding),
            fault: Cell::new(0),
            allow_first: Cell::new(false),
        };
        let context = HostContext {
            install: &install,
            root: &public,
            caps: &caps,
        };
        let mut trust = TrustStore::new();
        trust.add_root(public.clone());
        let mut host =
            pawko_personal_shared::exclusive::ExclusiveHost::acquire(&install, "alice", "isolated")
                .unwrap();
        host.recover().unwrap();
        let issue = |h: &mut pawko_personal_shared::exclusive::ExclusiveHost, action: &str| {
            let sc = pawko_personal_shared::policy::Scope {
                user: "alice".into(),
                device: "isolated".into(),
                page: "offline-task".into(),
                action: action.into(),
                task: binding.request.clone(),
                resource: binding.app.clone(),
            };
            h.execute(|s| {
                s.grant(sc.clone())?;
                s.authorize(sc)
            })
            .unwrap()
        };
        let t = pawko_personal_shared::recovery::TrustInput {
            directory: &install.join("trust"),
            root: &public,
            approved: &Some(caps.clone()),
            runtime: "0.11.1",
        };
        let verify_scope = pawko_personal_shared::policy::Scope {
            user: "alice".into(),
            device: "isolated".into(),
            page: "offline-task".into(),
            action: "build.verify".into(),
            task: binding.request.clone(),
            resource: binding.app.clone(),
        };
        host.execute(|s| s.grant(verify_scope.clone()).map(|_| ()))
            .unwrap();
        host.execute(|s| {
            s.authorize(verify_scope.clone())?;
            checked_package(
                &context, &head, &binding, &package, &trust, &caps, "approved",
            )
        })
        .unwrap();
        let g = issue(&mut host, "conversation.generate");
        let v = issue(&mut host, "version.open");
        assert!(
            !pawko_personal_shared::conversation::claim(
                &mut host,
                &g,
                &v,
                &binding.app,
                &binding.request,
                &t,
                |_| panic!("duplicate claim")
            )
            .unwrap()
        );
        let p = issue(&mut host, "version.preview");
        assert_eq!(
            host.execute(|s| Ok(s.preview_candidate(
                &p,
                &binding.app,
                &binding.request,
                &package,
                &hash(&package),
                &t
            )))
            .unwrap()
            .unwrap_err(),
            "conversation build authority unavailable"
        );
        let e = issue(&mut host, "version.enable");
        assert_eq!(
            host.execute(|s| Ok(s.prepare_recovery(
                &e,
                &binding.app,
                &binding.request,
                &hash(&package),
                &t
            )))
            .unwrap()
            .unwrap_err(),
            "conversation build authority unavailable"
        );
        assert_eq!(
            host.execute(|s| Ok(s.resume_recovery(
                &e,
                &binding.app,
                &binding.request,
                &hash(&package),
                &t
            )))
            .unwrap()
            .unwrap_err(),
            "conversation build authority unavailable"
        );
        let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();
        if job.join("legacy-fixture.json").exists() {
            let original: Value =
                serde_json::from_slice(&fs::read(job.join("legacy-fixture.json")).unwrap())
                    .unwrap();
            let (source,digest):(String,String)=db.query_row("SELECT source,digest FROM requests WHERE user='alice' AND app=?1 AND request=?2",rusqlite::params![binding.app,binding.request],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
            assert_eq!(original["source"], source);
            assert_eq!(original["digest"], digest);
            println!("LEGACY_UNCHANGED reopen retained original bytes and digest");
        }
        let count: i64 = db
            .query_row(
                "SELECT count(*) FROM activations WHERE user='alice' AND app=?1 AND request=?2",
                rusqlite::params![binding.app, binding.request],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        let (title, inputs): (String, String) = db
            .query_row(
                "SELECT title,inputs FROM drafts WHERE user='alice' AND app=?1",
                [&binding.app],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(title, "家庭旅行本地标题");
        let expected: Value =
            serde_json::from_slice(&fs::read(job.join("expected-input.json")).unwrap()).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&inputs).unwrap(), expected);
        assert_ne!(expected["weights"], json!([10, 10, 10]));
        println!(
            "REAL_LOST_REOPEN pid={} anchored signed result verified, no resign/claim/activation, default refused",
            std::process::id()
        );
    }
    #[test]
    fn head_child() {
        let Ok(path) = std::env::var("PAWKO_E8_CHILD") else {
            return;
        };
        let dir = Path::new(&path);
        let mode = std::env::var("PAWKO_E8_CHILD_MODE").unwrap_or_else(|_| "activated".into());
        let binding: Binding =
            serde_json::from_slice(&fs::read(dir.join("activated.json")).unwrap()).unwrap();
        let head = TestHead {
            path: dir.join(match mode.as_str() {
                "unknown-after" => "independent-after",
                "unknown-before" => "independent-before",
                _ => "independent-head",
            }),
            scope: scope(&binding),
            fault: Cell::new(0),
            allow_first: Cell::new(false),
        };
        if mode == "activated" {
            check(&head, &binding, &binding, "activated").unwrap();
            assert!(check(&head, &binding, &binding, "reconciled").is_err());
            assert!(check(&head, &binding, &binding, "approved").is_err());
        } else {
            assert!(head.load(&scope(&binding)).is_err());
        }
        println!(
            "HEAD_CHILD pid={} mode={} verified",
            std::process::id(),
            mode
        );
    }
    #[test]
    fn controlled_signing_and_head_protocol_fail_closed() {
        let (dir, mut initial, caps, source) = fixture();
        let install = dir.join("install");
        fs::create_dir(&install).unwrap();
        drop(
            pawko_personal_shared::Service::initialize(
                &install.join("state.sqlite"),
                "alice",
                "isolated",
            )
            .unwrap(),
        );
        fs::write(install.join("authority.lock"), b"").unwrap();
        let mut host =
            pawko_personal_shared::exclusive::ExclusiveHost::acquire(&install, "alice", "isolated")
                .unwrap();
        host.recover().unwrap();
        let root = SecretKey::generate().unwrap();
        let release = SecretKey::generate().unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let other_app = "com.example.e8.other";
        let bootstrap = "com.example.e8.bootstrap";
        let cert = certify(
            &root,
            &release.public(),
            &[initial.app.clone(), other_app.into(), bootstrap.into()],
            now - 60,
            now + 3600,
        );
        let bootstrap_pkg = build(
            &Contents::new(
                App {
                    id: bootstrap.into(),
                    name: "Synthetic bootstrap".into(),
                    version: "1".into(),
                    build: 1,
                },
                "bootstrap",
            ),
            &release,
            &cert,
        )
        .unwrap();
        let trust_dir = install.join("trust");
        let mut store = pawko_personal_trust::open_store(
            &trust_dir,
            pawko_personal_trust::StoreAccess::AuthorizedFirstInitialization,
        )
        .unwrap();
        store.add_root(root.public());
        pawko_personal_trust::accept(
            &mut store,
            &bootstrap_pkg,
            "",
            bootstrap,
            &HostProfile::new("0.11.1"),
            &None,
        )
        .unwrap();
        drop(store);
        let public = root.public();
        initial.installation = installation_id(&install, &public).unwrap();
        let context = HostContext {
            install: &install,
            root: &public,
            caps: &caps,
        };
        let approved_caps = Some(caps.clone());
        let trust_input = pawko_personal_shared::recovery::TrustInput {
            directory: &trust_dir,
            root: &public,
            approved: &approved_caps,
            runtime: "0.11.1",
        };
        let issue = |host: &mut pawko_personal_shared::exclusive::ExclusiveHost,
                     app: &str,
                     task: &str,
                     action: &str| {
            let sc = pawko_personal_shared::policy::Scope {
                user: "alice".into(),
                device: "isolated".into(),
                page: "personal-build".into(),
                action: action.into(),
                task: task.into(),
                resource: app.into(),
            };
            host.execute(|s| {
                s.grant(sc.clone())?;
                s.authorize(sc)
            })
            .unwrap()
        };
        let base = build(
            &Contents::new(
                App {
                    id: initial.app.clone(),
                    name: "Synthetic base".into(),
                    version: "1".into(),
                    build: 1,
                },
                String::from_utf8(source.clone()).unwrap(),
            )
            .capabilities(caps.clone()),
            &release,
            &cert,
        )
        .unwrap();
        let w = issue(&mut host, &initial.app, "baseline", "draft.write");
        host.execute(|s| {
            s.save_draft(
                &w,
                &initial.app,
                "synthetic local title",
                "synthetic",
                r#"{"total":30000,"ids":["adult1","adult2","child"],"weights":[5,6,7]}"#,
            )
        })
        .unwrap();
        let q = issue(&mut host, &initial.app, "baseline", "draft.enqueue");
        host.execute(|s| s.enqueue(&q, &initial.app, "baseline").map(|_| ()))
            .unwrap();
        let p = issue(&mut host, &initial.app, "baseline", "version.preview");
        let e = issue(&mut host, &initial.app, "baseline", "version.enable");
        host.execute(|s| {
            s.preview_candidate(
                &p,
                &initial.app,
                "baseline",
                &base,
                &hash(&base),
                &trust_input,
            )
        })
        .unwrap();
        host.execute(|s| {
            s.prepare_recovery(&e, &initial.app, "baseline", &hash(&base), &trust_input)
        })
        .unwrap();
        assert!(
            host.execute(|s| s.resume_recovery(
                &e,
                &initial.app,
                "baseline",
                &hash(&base),
                &trust_input
            ))
            .unwrap()
        );
        initial.base_digest = hash(&base);
        let req = pawko_personal_shared::conversation::Request {
            prompt: "synthetic revision".into(),
            base: Some(pawko_personal_shared::conversation::BaseVersion {
                build: 1,
                package_sha256: initial.base_digest.clone(),
            }),
        };
        let request_json=json!({"kind":"personal.conversation.v1","prompt":req.prompt,"base":{"build":1,"sha256":initial.base_digest}}).to_string();
        initial.request_digest = hash(request_json.as_bytes());
        let q = issue(
            &mut host,
            &initial.app,
            &initial.request,
            "conversation.queue",
        );
        let v = issue(&mut host, &initial.app, &initial.request, "version.open");
        let g = issue(
            &mut host,
            &initial.app,
            &initial.request,
            "conversation.generate",
        );
        assert!(
            pawko_personal_shared::conversation::enqueue(
                &mut host,
                &q,
                &v,
                &initial.app,
                &initial.request,
                &req,
                &trust_input
            )
            .unwrap()
        );
        let claims = Cell::new(0);
        assert!(
            pawko_personal_shared::conversation::claim(
                &mut host,
                &g,
                &v,
                &initial.app,
                &initial.request,
                &trust_input,
                |_| {
                    claims.set(claims.get() + 1);
                    Ok(())
                }
            )
            .unwrap()
        );
        assert!(
            !pawko_personal_shared::conversation::claim(
                &mut host,
                &g,
                &v,
                &initial.app,
                &initial.request,
                &trust_input,
                |_| panic!("duplicate claim")
            )
            .unwrap()
        );
        assert_eq!(claims.get(), 1);
        let unrelated = build(
            &Contents::new(
                App {
                    id: other_app.into(),
                    name: "Synthetic unrelated".into(),
                    version: "1".into(),
                    build: 1,
                },
                String::from_utf8(source.clone()).unwrap(),
            )
            .capabilities(caps.clone()),
            &release,
            &cert,
        )
        .unwrap();
        let w = issue(&mut host, other_app, "other", "draft.write");
        host.execute(|s| s.save_draft(&w, other_app, "other", "synthetic", r#"{"total":1}"#))
            .unwrap();
        let q = issue(&mut host, other_app, "other", "draft.enqueue");
        host.execute(|s| s.enqueue(&q, other_app, "other").map(|_| ()))
            .unwrap();
        let p = issue(&mut host, other_app, "other", "version.preview");
        let e = issue(&mut host, other_app, "other", "version.enable");
        host.execute(|s| {
            s.preview_candidate(
                &p,
                other_app,
                "other",
                &unrelated,
                &hash(&unrelated),
                &trust_input,
            )
        })
        .unwrap();
        host.execute(|s| {
            s.prepare_recovery(&e, other_app, "other", &hash(&unrelated), &trust_input)
        })
        .unwrap();
        assert!(
            host.execute(|s| s.resume_recovery(
                &e,
                other_app,
                "other",
                &hash(&unrelated),
                &trust_input
            ))
            .unwrap()
        );
        println!(
            "UNRELATED_APP generic signed candidate enabled despite claimed conversation in first app"
        );
        let host_scope = |action: &str| pawko_personal_shared::policy::Scope {
            user: "alice".into(),
            device: "isolated".into(),
            page: "personal-build".into(),
            action: action.into(),
            task: initial.request.clone(),
            resource: initial.app.clone(),
        };
        for action in ["build.sign"] {
            let sc = host_scope(action);
            host.execute(|s| s.grant(sc).map(|_| ())).unwrap();
        }
        let anchor = host
            .execute(|s| {
                s.authorize(host_scope("build.sign"))?;
                Ok(provision(&dir.join("independent-head"), &initial))
            })
            .unwrap();
        let sc = scope(&initial);
        let initial_head = anchor.load(&sc).unwrap().unwrap();
        let mut policy = Policy::default();
        let p = permit(&mut policy, &sc);
        assert!(policy.current(&p, &sc));
        check(&anchor, &initial, &initial, "reconciled").unwrap();
        assert_eq!(initial.output_digest, hash(&source));
        assert_eq!(
            initial.capabilities_digest,
            hash(caps.to_string().as_bytes())
        );
        let signed_calls = Cell::new(0);
        let produce = || {
            signed_calls.set(signed_calls.get() + 1);
            build(
                &Contents::new(
                    App {
                        id: initial.app.clone(),
                        name: "Synthetic".into(),
                        version: "2".into(),
                        build: initial.target_build,
                    },
                    String::from_utf8(source.clone()).unwrap(),
                )
                .capabilities(caps.clone()),
                &release,
                &cert,
            )
            .map_err(|e| e.to_string())
        };
        let missing = TestHead {
            path: dir.join("absent-before-sign"),
            scope: sc.clone(),
            fault: Cell::new(0),
            allow_first: Cell::new(false),
        };
        assert!(
            host.execute(|s| Ok(checked_sign(
                s,
                &context,
                host_scope("build.sign"),
                &missing,
                &initial,
                &initial,
                &source,
                &caps,
                produce
            )))
            .unwrap()
            .is_err()
        );
        let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();
        db.execute(
            "UPDATE requests SET digest='mismatch' WHERE user=?1 AND app=?2 AND request=?3",
            rusqlite::params![initial.user, initial.app, initial.request],
        )
        .unwrap();
        assert!(
            host.execute(|s| Ok(checked_sign(
                s,
                &context,
                host_scope("build.sign"),
                &anchor,
                &initial,
                &initial,
                &source,
                &caps,
                produce
            )))
            .unwrap()
            .is_err()
        );
        db.execute(
            "UPDATE requests SET digest=?4 WHERE user=?1 AND app=?2 AND request=?3",
            rusqlite::params![
                initial.user,
                initial.app,
                initial.request,
                initial.request_digest
            ],
        )
        .unwrap();
        let mut wrong_scope = host_scope("build.sign");
        wrong_scope.task = "other-request".into();
        assert!(
            host.execute(|s| Ok(checked_sign(
                s,
                &context,
                wrong_scope,
                &anchor,
                &initial,
                &initial,
                &source,
                &caps,
                produce
            )))
            .unwrap()
            .is_err()
        );
        let mut wrong_install = initial.clone();
        wrong_install.installation = "other".into();
        assert!(
            host.execute(|s| Ok(checked_sign(
                s,
                &context,
                host_scope("build.sign"),
                &anchor,
                &initial,
                &wrong_install,
                &source,
                &caps,
                produce
            )))
            .unwrap()
            .is_err()
        );
        assert!(
            host.execute(|s| Ok(checked_sign(
                s,
                &context,
                host_scope("build.sign"),
                &anchor,
                &initial,
                &initial,
                b"wrong output",
                &caps,
                produce
            )))
            .unwrap()
            .is_err()
        );
        host.execute(|s| s.revoke(&host_scope("build.sign")))
            .unwrap();
        assert!(
            host.execute(|s| Ok(checked_sign(
                s,
                &context,
                host_scope("build.sign"),
                &anchor,
                &initial,
                &initial,
                &source,
                &caps,
                produce
            )))
            .unwrap()
            .is_err()
        );
        assert_eq!(signed_calls.get(), 0);
        host.execute(|s| s.grant(host_scope("build.sign")).map(|_| ()))
            .unwrap();
        let pkg = host
            .execute(|s| {
                checked_sign(
                    s,
                    &context,
                    host_scope("build.sign"),
                    &anchor,
                    &initial,
                    &initial,
                    &source,
                    &caps,
                    produce,
                )
            })
            .unwrap();
        assert_eq!(signed_calls.get(), 1);
        let mut trust = TrustStore::new();
        trust.add_root(root.public());
        let verified = pawko_personal_trust::verify(
            &trust,
            &pkg,
            "",
            &initial.app,
            &HostProfile::new("0.11.1"),
            &Some(caps.clone()),
        )
        .unwrap();
        assert_eq!(hash(verified.source.as_bytes()), initial.output_digest);
        let mut signed = initial.clone();
        signed.phase = "signed".into();
        signed.version = 2;
        signed.package_digest = Some(hash(&pkg));
        host.execute(|s| {
            s.authorize(host_scope("build.sign"))?;
            transition(&anchor, &initial, &signed).map_err(|_| "anchor update unknown".to_owned())
        })
        .unwrap();
        checked_package(&context, &anchor, &signed, &pkg, &trust, &caps, "signed").unwrap();
        let preview = issue(&mut host, &initial.app, &initial.request, "version.preview");
        assert_eq!(
            host.execute(|s| Ok(s.preview_candidate(
                &preview,
                &initial.app,
                &initial.request,
                &pkg,
                &hash(&pkg),
                &trust_input
            )))
            .unwrap()
            .unwrap_err(),
            "conversation build authority unavailable"
        );
        println!("DEFAULT_HOST refuses signed conversation candidate despite experimental Head");
        let mut approved = signed.clone();
        approved.phase = "approved".into();
        approved.version = 3;
        let mut altered = approved.clone();
        altered.base_digest = hash(b"changed base");
        assert!(transition(&anchor, &signed, &altered).is_err());
        assert!(policy.current(&p, &sc));
        host.execute(|s| s.grant(host_scope("build.approve")).map(|_| ()))
            .unwrap();
        host.execute(|s| {
            s.authorize(host_scope("build.approve"))?;
            checked_package(&context, &anchor, &signed, &pkg, &trust, &caps, "signed")?;
            transition(&anchor, &signed, &approved).map_err(|_| "anchor update unknown".to_owned())
        })
        .unwrap();
        let enable_calls = Cell::new(0);
        host.execute(|s| s.grant(host_scope("build.enable")).map(|_| ()))
            .unwrap();
        let mut activated = approved.clone();
        activated.phase = "activated".into();
        activated.version = 4;
        host.execute(|s| {
            s.authorize(host_scope("build.enable"))?;
            checked_package(
                &context, &anchor, &approved, &pkg, &trust, &caps, "approved",
            )?;
            transition(&anchor, &approved, &activated)
                .map_err(|_| "anchor update unknown".to_owned())?;
            enable_calls.set(enable_calls.get() + 1);
            Ok(())
        })
        .unwrap();
        assert_eq!(enable_calls.get(), 1);
        assert!(
            checked_package(
                &context, &anchor, &approved, &pkg, &trust, &caps, "approved"
            )
            .is_err()
        );
        let mut wrong_caps = caps.clone();
        wrong_caps["network"]["hosts"] = json!(["unapproved.invalid"]);
        assert!(
            checked_package(
                &context,
                &anchor,
                &activated,
                &pkg,
                &trust,
                &wrong_caps,
                "activated"
            )
            .is_err()
        );
        assert!(
            host.execute(|s| Ok(checked_sign(
                s,
                &context,
                host_scope("build.sign"),
                &anchor,
                &initial,
                &initial,
                &source,
                &caps,
                produce
            )))
            .unwrap()
            .is_err()
        );
        assert_eq!(signed_calls.get(), 1);
        assert_eq!(enable_calls.get(), 1);
        let default_enable = issue(&mut host, &initial.app, &initial.request, "version.enable");
        for op in ["prepare", "resume"] {
            let rejected = host
                .execute(|s| {
                    Ok(if op == "prepare" {
                        s.prepare_recovery(
                            &default_enable,
                            &initial.app,
                            &initial.request,
                            &hash(&pkg),
                            &trust_input,
                        )
                        .map(|_| false)
                    } else {
                        s.resume_recovery(
                            &default_enable,
                            &initial.app,
                            &initial.request,
                            &hash(&pkg),
                            &trust_input,
                        )
                    })
                })
                .unwrap();
            assert_eq!(
                rejected.unwrap_err(),
                "conversation build authority unavailable"
            );
        }
        println!(
            "DEFAULT_HOST preview, prepare and resume remain blocked; test activation is only a counter"
        );
        assert_eq!(
            publish_record(
                &anchor,
                &sc,
                Some(&initial_head),
                digest(&bytes(&activated))
            ),
            Err(PublishError::Conflict)
        );
        assert_eq!(
            activated.package_digest.as_deref(),
            Some(hash(&pkg).as_str())
        );
        for wrong in [
            {
                let mut x = activated.clone();
                x.installation = "other".into();
                x
            },
            {
                let mut x = activated.clone();
                x.request_digest = hash(b"other request");
                x
            },
            {
                let mut x = activated.clone();
                x.base_digest = hash(b"other base");
                x
            },
            {
                let mut x = activated.clone();
                x.target_build = 3;
                x
            },
            {
                let mut x = activated.clone();
                x.output_digest = hash(b"other output");
                x
            },
            {
                let mut x = activated.clone();
                x.capabilities_digest = hash(b"network");
                x
            },
            {
                let mut x = activated.clone();
                x.package_digest = Some(hash(b"other package"));
                x
            },
            {
                let mut x = activated.clone();
                x.app = "other app".into();
                x
            },
        ] {
            assert!(check(&anchor, &activated, &wrong, "activated").is_err());
        }
        assert!(check(&anchor, &signed, &signed, "activated").is_err());
        policy.revoke(&sc);
        assert!(!policy.current(&p, &sc));
        host.execute(|s| s.revoke(&host_scope("build.sign")))
            .unwrap();
        assert!(
            host.execute(|s| Ok(s.authorize(host_scope("build.sign"))))
                .unwrap()
                .is_err()
        );
        let v = issue(&mut host, &initial.app, &initial.request, "version.open");
        let g = issue(
            &mut host,
            &initial.app,
            &initial.request,
            "conversation.generate",
        );
        assert!(
            !pawko_personal_shared::conversation::claim(
                &mut host,
                &g,
                &v,
                &initial.app,
                &initial.request,
                &trust_input,
                |_| panic!("duplicate claim")
            )
            .unwrap()
        );
        let read = issue(&mut host, &initial.app, "baseline", "draft.read");
        let saved = host
            .execute(|s| s.open_draft(&read, &initial.app))
            .unwrap()
            .unwrap();
        assert_eq!(saved.0, "synthetic local title");
        assert_eq!(
            serde_json::from_str::<Value>(&saved.2).unwrap()["weights"],
            json!([5, 6, 7])
        );
        println!("ORIGINAL_STATE claim=1 title and non-default input intact");
        let reopened = TestHead {
            path: anchor.path.clone(),
            scope: sc.clone(),
            fault: Cell::new(0),
            allow_first: Cell::new(false),
        };
        check(&reopened, &activated, &activated, "activated").unwrap();
        fs::write(dir.join("activated.json"), bytes(&activated)).unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("tests::head_child")
            .arg("--nocapture")
            .env("PAWKO_E8_CHILD", &dir)
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stderr)
        );
        print!("{}", String::from_utf8_lossy(&child.stdout));
        println!("HEAD_OWNER pid={}", std::process::id());
        struct PendingHead;
        impl HeadReader for PendingHead {
            fn load(&self, _: &Scope) -> Result<Option<Head>, ()> {
                Ok(Some(Head::Pending { version: 1 }))
            }
        }
        impl HeadStore for PendingHead {
            fn advance(&self, _: &Scope, _: Option<&Head>, _: &Head) -> Result<(), ()> {
                panic!("pending must never write")
            }
        }
        assert_eq!(
            publish_record(&PendingHead, &sc, None, digest(b"candidate")),
            Err(PublishError::Unknown)
        );
        let missing_head = TestHead {
            path: dir.join("no-such-head"),
            scope: sc.clone(),
            fault: Cell::new(0),
            allow_first: Cell::new(false),
        };
        assert_eq!(
            publish_record(&missing_head, &sc, None, digest(b"candidate")),
            Err(PublishError::Unavailable)
        );
        let reread = provision(&dir.join("independent-reread"), &initial);
        reread.fault.set(3);
        assert_eq!(
            transition(&reread, &initial, &signed),
            Err(PublishError::Unknown)
        );
        assert!(reread.load(&sc).is_err());
        let after = provision(&dir.join("independent-after"), &initial);
        after.fault.set(2);
        assert_eq!(
            transition(&after, &initial, &signed),
            Err(PublishError::Unknown)
        );
        assert!(check(&after, &initial, &initial, "reconciled").is_err());
        let uncertain_after_restart = TestHead {
            path: after.path.clone(),
            scope: scope(&initial),
            fault: Cell::new(0),
            allow_first: Cell::new(false),
        };
        assert!(uncertain_after_restart.load(&scope(&initial)).is_err());
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("tests::head_child")
            .arg("--nocapture")
            .env("PAWKO_E8_CHILD", &dir)
            .env("PAWKO_E8_CHILD_MODE", "unknown-after")
            .output()
            .unwrap();
        assert!(child.status.success());
        print!("{}", String::from_utf8_lossy(&child.stdout));
        host.execute(|s| s.grant(host_scope("build.reconcile")).map(|_| ()))
            .unwrap();
        host.execute(|s| {
            s.authorize(host_scope("build.reconcile"))?;
            reconcile_signed(
                &uncertain_after_restart,
                &context,
                &signed,
                &pkg,
                &trust,
                &caps,
            )
        })
        .unwrap();
        let mut reconciled_approved = signed.clone();
        reconciled_approved.version = 3;
        reconciled_approved.phase = "approved".into();
        host.execute(|s| {
            s.authorize(host_scope("build.approve"))?;
            checked_package(
                &context,
                &uncertain_after_restart,
                &signed,
                &pkg,
                &trust,
                &caps,
                "signed",
            )?;
            transition(&uncertain_after_restart, &signed, &reconciled_approved)
                .map_err(|_| "anchor update unknown".to_owned())
        })
        .unwrap();
        let mut reconciled_activated = reconciled_approved.clone();
        reconciled_activated.version = 4;
        reconciled_activated.phase = "activated".into();
        let reconciled_enable_calls = Cell::new(0);
        host.execute(|s| {
            s.authorize(host_scope("build.enable"))?;
            checked_package(
                &context,
                &uncertain_after_restart,
                &reconciled_approved,
                &pkg,
                &trust,
                &caps,
                "approved",
            )?;
            transition(
                &uncertain_after_restart,
                &reconciled_approved,
                &reconciled_activated,
            )
            .map_err(|_| "anchor update unknown".to_owned())?;
            reconciled_enable_calls.set(reconciled_enable_calls.get() + 1);
            Ok(())
        })
        .unwrap();
        assert_eq!(reconciled_enable_calls.get(), 1);
        assert!(
            checked_package(
                &context,
                &uncertain_after_restart,
                &reconciled_approved,
                &pkg,
                &trust,
                &caps,
                "approved"
            )
            .is_err()
        );
        assert_eq!(signed_calls.get(), 1);
        println!(
            "UNKNOWN_RECONCILED signed result verified, explicit simulated approval, simulated enable=1, no resign"
        );
        let other = provision(&dir.join("independent-before"), &initial);
        other.fault.set(1);
        assert_eq!(
            transition(&other, &initial, &signed),
            Err(PublishError::Unknown)
        );
        let before_restart = TestHead {
            path: other.path.clone(),
            scope: scope(&initial),
            fault: Cell::new(0),
            allow_first: Cell::new(false),
        };
        assert!(before_restart.load(&scope(&initial)).is_err());
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("tests::head_child")
            .arg("--nocapture")
            .env("PAWKO_E8_CHILD", &dir)
            .env("PAWKO_E8_CHILD_MODE", "unknown-before")
            .output()
            .unwrap();
        assert!(child.status.success());
        print!("{}", String::from_utf8_lossy(&child.stdout));
        assert!(reconcile_signed(&before_restart, &context, &signed, &pkg, &trust, &caps).is_err());
        assert!(before_restart.load(&scope(&initial)).is_err());
        let missing = TestHead {
            path: dir.join("missing"),
            scope: sc.clone(),
            fault: Cell::new(0),
            allow_first: Cell::new(false),
        };
        assert!(missing.load(&sc).is_err());
        drop(host);
        fs::remove_dir_all(dir).unwrap();
        println!(
            "BINDING_CHECK controlled test signer, sign=1 simulated-enable=1; mismatch/revocation/conflict/missing/pending/torn rejected; platform not claimed"
        );
    }
}
