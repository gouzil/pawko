//! Host-authorized main-conversation queue; this does not call a model or load a view.
use crate::{Service, Ticket, check_authority, exclusive::ExclusiveHost, recovery::{ExperimentalHead, TrustInput}};
use nsh_package::HostProfile;
use pawko_personal_trust::{StoreAccess, open_store};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseVersion {
    pub build: u64,
    pub package_sha256: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub prompt: String,
    pub base: Option<BaseVersion>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub request: Request,
    pub status: String,
}

fn request_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x))
    {
        return Err("invalid request id".into());
    }
    Ok(())
}
pub(crate) fn check_context(s: &Service, t: &Ticket, action: &str, app: &str, id: &str) -> Result<(), String> {
    request_id(id)?;
    if t.scope.task != id {
        return Err("request scope mismatch".into());
    }
    s.check(t, action, app)
}
pub(crate) fn same_view(a: &Ticket, b: &Ticket) -> Result<(), String> {
    if a.scope.task != b.scope.task {
        return Err("view scope mismatch".into());
    }
    same_page(a, b)
}
fn same_page(a: &Ticket, b: &Ticket) -> Result<(), String> {
    if a.scope.user != b.scope.user
        || a.scope.device != b.scope.device
        || a.scope.page != b.scope.page
        || a.scope.resource != b.scope.resource
    {
        return Err("view scope mismatch".into());
    }
    Ok(())
}
fn encodings(r: &Request) -> Result<(String, String), String> {
    if r.prompt.trim().is_empty() || r.prompt.len() > 8192 || r.prompt.contains('\0') {
        return Err("invalid prompt".into());
    }
    let prompt = serde_json::to_string(&r.prompt).map_err(|_| "invalid prompt")?;
    let base = match &r.base {
        None => "null".to_owned(),
        Some(b) => {
            if b.build == 0
                || b.package_sha256.len() != 64
                || !b
                    .package_sha256
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            {
                return Err("invalid base version".into());
            }
            let digest = serde_json::to_string(&b.package_sha256).map_err(|_| "invalid digest")?;
            format!("{{\"build\":{},\"sha256\":{digest}}}", b.build)
        }
    };
    let canonical =
        format!("{{\"base\":{base},\"kind\":\"personal.conversation.v1\",\"prompt\":{prompt}}}");
    let legacy =
        format!("{{\"kind\":\"personal.conversation.v1\",\"prompt\":{prompt},\"base\":{base}}}");
    Ok((canonical, legacy))
}
pub(crate) fn encode(r: &Request) -> Result<String, String> {
    Ok(encodings(r)?.0)
}

pub(crate) fn decode(source: &str) -> Result<Request, String> {
    let v: Value = serde_json::from_str(source).map_err(|_| "invalid queued request")?;
    let o = v.as_object().ok_or("invalid queued request")?;
    if o.len() != 3 || o.get("kind").and_then(Value::as_str) != Some("personal.conversation.v1") {
        return Err("not a conversation request".into());
    }
    let prompt = o
        .get("prompt")
        .and_then(Value::as_str)
        .ok_or("invalid prompt")?
        .to_owned();
    let base = match o.get("base").ok_or("missing base")? {
        Value::Null => None,
        Value::Object(m) if m.len() == 2 => Some(BaseVersion {
            build: m
                .get("build")
                .and_then(Value::as_u64)
                .ok_or("invalid build")?,
            package_sha256: m
                .get("sha256")
                .and_then(Value::as_str)
                .ok_or("invalid digest")?
                .to_owned(),
        }),
        _ => return Err("invalid base".into()),
    };
    let request = Request { prompt, base };
    let (canonical, legacy) = encodings(&request)?;
    if canonical != source && legacy != source {
        return Err("noncanonical queued request".into());
    }
    Ok(request)
}
fn check_version_scope(
    s: &Service,
    request: &Ticket,
    version: &Ticket,
    app: &str,
    id: &str,
    head: ExperimentalHead<'_>,
) -> Result<(), String> {
    if head.is_some() {
        same_page(request, version)?;
        check_context(s, version, "version.open", app, &version.scope.task)
    } else {
        same_view(request, version)?;
        check_context(s, version, "version.open", app, id)
    }
}

fn checked_base(
    s: &mut Service,
    version: &Ticket,
    app: &str,
    base: &Option<BaseVersion>,
    trust: &TrustInput<'_>,
    head: ExperimentalHead<'_>,
) -> Result<(), String> {
    if head.is_some() && base.is_none() {
        return Err("protected revision base missing".into());
    }
    let digest = base
        .as_ref()
        .map(|b| b.package_sha256.as_str())
        .unwrap_or("");
    let bytes = s.reopen_inner(version, app, digest, trust, head, false)?;
    let mut tr = open_store(trust.directory, StoreAccess::Existing)?;
    tr.add_root(trust.root.clone());
    match (base, bytes) {
        (None, None) if tr.accepted_build(app).is_none() => Ok(()),
        (Some(b), Some(bytes)) => {
            let v = pawko_personal_trust::verify(
                &tr,
                &bytes,
                "",
                app,
                &HostProfile::new(trust.runtime),
                trust.approved,
            )?;
            if v.app.build != b.build {
                return Err("base build mismatch".into());
            }
            Ok(())
        }
        _ => Err("base version or trust state mismatch".into()),
    }
}
fn hash(source: &str) -> String {
    format!("{:x}", Sha256::digest(source.as_bytes()))
}

/// Queue once. A duplicate with the same content has no effects; conflicts fail closed.
pub fn enqueue(
    host: &mut ExclusiveHost,
    queue: &Ticket,
    version: &Ticket,
    app: &str,
    id: &str,
    request: &Request,
    trust: &TrustInput<'_>,
) -> Result<bool, String> {
    enqueue_inner(host, queue, version, app, id, request, trust, None)
}

/// Queue a revision of the exact protected current version named by the open ticket.
#[cfg(feature = "experimental-build-activation")]
pub fn enqueue_revision(
    host: &mut ExclusiveHost,
    queue: &Ticket,
    version: &Ticket,
    app: &str,
    id: &str,
    request: &Request,
    trust: &TrustInput<'_>,
    head: &dyn crate::experimental_activation::ActivationHead,
) -> Result<bool, String> {
    enqueue_inner(host, queue, version, app, id, request, trust, Some(head))
}

fn enqueue_inner(
    host: &mut ExclusiveHost,
    queue: &Ticket,
    version: &Ticket,
    app: &str,
    id: &str,
    request: &Request,
    trust: &TrustInput<'_>,
    head: ExperimentalHead<'_>,
) -> Result<bool, String> {
    host.execute(|s| {
        check_context(s, queue, "conversation.queue", app, id)?;
        check_version_scope(s, queue, version, app, id, head)?;
        let source = encode(request)?;
        let digest = hash(&source);
        let old: Option<(String, String)> =
            s.db.query_row(
                "SELECT source,digest FROM requests WHERE user=?1 AND app=?2 AND request=?3",
                params![s.user, app, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some((prior, prior_hash)) = old {
            if hash(&prior) != prior_hash {
                return Err("queued request corrupt".into());
            }
            return if decode(&prior)? == *request {
                Ok(false)
            } else {
                Err("request conflict".into())
            };
        }
        checked_base(s, version, app, &request.base, trust, head)?;
        let tx =
            s.db.transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| e.to_string())?;
        check_authority(&tx, queue)?;
        check_authority(&tx, version)?;
        #[cfg(feature = "experimental-build-activation")]
        if head.is_some() && crate::experimental_activation::other_unresolved(&tx, &s.user, app, id)? {
            return Err("other build unresolved".into());
        }
        tx.execute(
            "INSERT INTO requests VALUES (?1,?2,?3,?4,?5,'chat_pending')",
            params![s.user, app, id, source, digest],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(true)
    })
}
/// Read the exact queued request only after host authentication and a fresh read grant.
pub fn open(
    host: &mut ExclusiveHost,
    read: &Ticket,
    app: &str,
    id: &str,
) -> Result<Option<Record>, String> {
    host.execute(|s| {
        check_context(s, read, "conversation.read", app, id)?;
        let tx = s.db.unchecked_transaction().map_err(|e| e.to_string())?;
        check_authority(&tx, read)?;
        let row: Option<(String, String, String)> = tx
            .query_row(
                "SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
                params![s.user, app, id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let record = match row {
            None => None,
            Some((source, digest, status)) => {
                if hash(&source) != digest {
                    return Err("queued request corrupt".into());
                }
                if !matches!(status.as_str(), "chat_pending" | "chat_claimed" | "enabled") {
                    return Err("unknown queued state".into());
                }
                Some(Record {
                    request: decode(&source)?,
                    status,
                })
            }
        };
        tx.commit().map_err(|e| e.to_string())?;
        Ok(record)
    })
}
/// Claim commits before returning a prompt. Claimed/unknown work is never auto-retried.
pub fn claim<F>(
    host: &mut ExclusiveHost,
    generate: &Ticket,
    version: &Ticket,
    app: &str,
    id: &str,
    trust: &TrustInput<'_>,
    send: F,
) -> Result<bool, String>
where
    F: FnOnce(&Request) -> Result<(), String>,
{
    claim_inner(host, generate, version, app, id, trust, None, send)
}

/// Revalidate the protected base and claim the queued revision before dispatch.
#[cfg(feature = "experimental-build-activation")]
pub fn claim_revision(
    host: &mut ExclusiveHost,
    generate: &Ticket,
    version: &Ticket,
    app: &str,
    id: &str,
    trust: &TrustInput<'_>,
    head: &dyn crate::experimental_activation::ActivationHead,
    send: impl FnOnce(&Request) -> Result<(), String>,
) -> Result<bool, String> {
    claim_inner(host, generate, version, app, id, trust, Some(head), send)
}

fn claim_inner(
    host: &mut ExclusiveHost,
    generate: &Ticket,
    version: &Ticket,
    app: &str,
    id: &str,
    trust: &TrustInput<'_>,
    head: ExperimentalHead<'_>,
    send: impl FnOnce(&Request) -> Result<(), String>,
) -> Result<bool, String> {
    host.execute(|s|{
        check_context(s,generate,"conversation.generate",app,id)?;
        check_version_scope(s, generate, version, app, id, head)?;
        let (source,digest,status):(String,String,String)=s.db.query_row("SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",params![s.user,app,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"queued request missing")?;
        if hash(&source)!=digest {return Err("queued request corrupt".into());}
        let request=decode(&source)?;
        if status=="chat_claimed" || status=="enabled" { return Ok(false); }
        if status!="chat_pending" {return Err("unknown queued state".into());}
        checked_base(s,version,app,&request.base,trust,head)?;
        let tx=s.db.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|e|e.to_string())?;
        check_authority(&tx,generate)?;check_authority(&tx,version)?;
        if tx.execute("UPDATE requests SET status='chat_claimed' WHERE user=?1 AND app=?2 AND request=?3 AND status='chat_pending' AND digest=?4",params![s.user,app,id,digest]).map_err(|e|e.to_string())?!=1 {return Err("claim changed".into());}
        tx.commit().map_err(|e|e.to_string())?;
        // The host must keep its platform session/revocation gate closed to races
        // while this callback hands the authorized prompt to the local generator.
        send(&request)?;Ok(true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Scope;
    use nsh_package::{App, Contents, HostProfile, SecretKey, build, certify};
    use pawko_personal_trust::{StoreAccess, accept, open_store};
    use std::{
        env, fs,
        os::unix::fs::OpenOptionsExt,
        path::Path,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    const APP: &str = "com.example.chat-split";
    const CREATE: &str = "做一个旅行分账工具，三人可独立调整比例";
    const REVISE: &str = "把孩子设置为半份并显示每个人的图形";
    fn scope(user: &str, id: &str, action: &str) -> Scope {
        Scope {
            user: user.into(),
            device: "test-device".into(),
            page: "main-conversation".into(),
            action: action.into(),
            task: id.into(),
            resource: APP.into(),
        }
    }
    fn issue(h: &mut ExclusiveHost, user: &str, id: &str, action: &str) -> Ticket {
        let p = scope(user, id, action);
        h.execute(|s| {
            s.grant(p.clone())?;
            s.authorize(p)
        })
        .unwrap()
    }
    fn lock(path: &Path) {
        drop(
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path.join("authority.lock"))
                .unwrap(),
        );
    }
    fn read_root(path: &Path) -> nsh_package::PublicKey {
        nsh_package::PublicKey::from_base64(
            fs::read_to_string(path.join("root.pub")).unwrap().trim(),
        )
        .unwrap()
    }
    fn test_capabilities() -> Option<Value> {
        if env::var("PAWKO_CHAT_REAL").is_ok() {
            Some(
                json!({"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false}),
            )
        } else {
            None
        }
    }
    fn child(dir: &Path) {
        let root = read_root(dir);
        let approved = test_capabilities();
        let trust = TrustInput {
            directory: &dir.join("trust"),
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        let mut host = ExclusiveHost::acquire(dir, "alice", "test-device").unwrap();
        host.recover().unwrap();
        let read = issue(&mut host, "alice", "revision", "conversation.read");
        let generate = issue(&mut host, "alice", "revision", "conversation.generate");
        let version = issue(&mut host, "alice", "revision", "version.open");
        let record = open(&mut host, &read, APP, "revision").unwrap().unwrap();
        assert_eq!(record.request.prompt, REVISE);
        let count = dir.join("fake-model-count");
        let expect_first = env::var("PAWKO_CHAT_FIRST").is_ok();
        let sent = claim(
            &mut host,
            &generate,
            &version,
            APP,
            "revision",
            &trust,
            |job| {
                assert!(expect_first);
                assert_eq!(job.prompt, REVISE);
                fs::write(&count, b"one synthetic dispatch").map_err(|e| e.to_string())
            },
        )
        .unwrap();
        assert_eq!(sent, expect_first);
        assert_eq!(fs::read(&count).unwrap(), b"one synthetic dispatch");
    }
    #[test]
    fn canonical_request_accepts_only_two_exact_legacy_encodings() {
        let request = Request {
            prompt: "合成 \"请求\"".into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: "a".repeat(64),
            }),
        };
        let (canonical, legacy) = encodings(&request).unwrap();
        assert!(canonical.starts_with("{\"base\":"));
        assert!(legacy.starts_with("{\"kind\":"));
        assert_eq!(encode(&request).unwrap(), canonical);
        assert_eq!(decode(&canonical).unwrap(), request);
        assert_eq!(decode(&legacy).unwrap(), request);
        assert!(decode(&canonical.replace("{\"base\":", "{ \"base\":")).is_err());
        let duplicate = canonical.replacen(
            "{\"base\":",
            "{\"kind\":\"personal.conversation.v1\",\"base\":",
            1,
        );
        assert!(decode(&duplicate).is_err());
        let reordered = canonical.replacen(
            &format!("{{\"build\":1,\"sha256\":\"{}\"}}", "a".repeat(64)),
            &format!("{{\"sha256\":\"{}\",\"build\":1}}", "a".repeat(64)),
            1,
        );
        assert!(decode(&reordered).is_err());
        let mut invalid = request.clone();
        invalid.base.as_mut().unwrap().package_sha256 = "A".repeat(64);
        assert!(encode(&invalid).is_err());
    }
    #[test]
    fn conversation_queue_recovers_without_duplicate_or_cross_identity() {
        if let Ok(path) = env::var("PAWKO_CHAT_CHILD") {
            child(Path::new(&path));
            return;
        }
        let dir = env::temp_dir().join(format!("pawko-chat-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let root = SecretKey::generate().unwrap();
        let release = SecretKey::generate().unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let cert = certify(
            &root,
            &release.public(),
            &[APP.into(), "com.example.other".into()],
            now - 60,
            now + 3600,
        );
        let pack = |id: &str| {
            build(
                &Contents::new(
                    App {
                        id: id.into(),
                        name: "test".into(),
                        version: "1".into(),
                        build: 1,
                    },
                    "synthetic test module",
                ),
                &release,
                &cert,
            )
            .unwrap()
        };
        let other = pack("com.example.other");
        let fake_one = pack(APP);
        let mut store = open_store(
            &dir.join("trust"),
            StoreAccess::AuthorizedFirstInitialization,
        )
        .unwrap();
        store.add_root(root.public());
        accept(
            &mut store,
            &other,
            "",
            "com.example.other",
            &HostProfile::new("0.11.1"),
            &None,
        )
        .unwrap();
        drop(store);
        fs::write(dir.join("root.pub"), root.public().to_base64()).unwrap();
        drop(Service::initialize(&dir.join("state.sqlite"), "alice", "test-device").unwrap());
        lock(&dir);
        let approved = test_capabilities();
        let public = root.public();
        let trust = TrustInput {
            directory: &dir.join("trust"),
            root: &public,
            approved: &approved,
            runtime: "0.11.1",
        };
        let mut h = ExclusiveHost::acquire(&dir, "alice", "test-device").unwrap();
        h.recover().unwrap();
        let q = issue(&mut h, "alice", "create", "conversation.queue");
        let v = issue(&mut h, "alice", "create", "version.open");
        let request = Request {
            prompt: CREATE.into(),
            base: None,
        };
        assert!(enqueue(&mut h, &q, &v, APP, "create", &request, &trust).unwrap());
        // Fixture only: emulate bytes written by a legacy preserve-order binary.
        let legacy = encodings(&request).unwrap().1;
        let legacy_digest = hash(&legacy);
        h.execute(|s| {s.db.execute("UPDATE requests SET source=?1,digest=?2 WHERE user=?3 AND app=?4 AND request='create'",params![legacy,legacy_digest,s.user,APP]).map_err(|e|e.to_string())?;Ok(())}).unwrap();
        assert!(!enqueue(&mut h, &q, &v, APP, "create", &request, &trust).unwrap());
        let retained:(String,String)=h.execute(|s|s.db.query_row("SELECT source,digest FROM requests WHERE user=?1 AND app=?2 AND request='create'",params![s.user,APP],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())).unwrap();
        assert_eq!(retained, (legacy.clone(), legacy_digest.clone()));
        h.execute(|s| { s.db.execute("UPDATE requests SET digest='tampered' WHERE user=?1 AND app=?2 AND request='create'",params![s.user,APP]).map_err(|e|e.to_string())?; Ok(()) }).unwrap();
        assert_eq!(
            enqueue(&mut h, &q, &v, APP, "create", &request, &trust).unwrap_err(),
            "queued request corrupt"
        );
        h.recover().unwrap();
        h.execute(|s| {
            s.db.execute(
                "UPDATE requests SET digest=?1 WHERE user=?2 AND app=?3 AND request='create'",
                params![legacy_digest, s.user, APP],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
        let q = issue(&mut h, "alice", "create", "conversation.queue");
        let r = issue(&mut h, "alice", "create", "conversation.read");
        let g = issue(&mut h, "alice", "create", "conversation.generate");
        let v = issue(&mut h, "alice", "create", "version.open");
        assert!(!enqueue(&mut h, &q, &v, APP, "create", &request, &trust).unwrap());
        let retained:(String,String)=h.execute(|s|s.db.query_row("SELECT source,digest FROM requests WHERE user=?1 AND app=?2 AND request='create'",params![s.user,APP],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())).unwrap();
        assert_eq!(retained, (legacy.clone(), legacy_digest.clone()));
        assert_eq!(
            open(&mut h, &r, APP, "create").unwrap().unwrap().request,
            request
        );
        let mut calls = 0;
        let mut real_plan: Option<Value> = None;
        assert!(
            claim(&mut h, &g, &v, APP, "create", &trust, |job| {
                use std::io::Write;
                use std::process::Stdio;
                calls += 1;
                assert_eq!(job.prompt, CREATE);
                let real = env::var("PAWKO_CHAT_REAL").is_ok();
                let script = Path::new(env!("CARGO_MANIFEST_DIR")).join(if real {
                    "../chat_model_worker.py"
                } else {
                    "../chat_fake_worker.py"
                });
                let mut command = Command::new("/usr/bin/python3");
                command
                    .arg(script)
                    .env("PYTHONDONTWRITEBYTECODE", "1")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped());
                if real {
                    command.args([
                        "--server",
                        &env::var("PAWKO_CHAT_SERVER").map_err(|_| "server missing")?,
                        "--model",
                        &env::var("PAWKO_CHAT_MODEL").map_err(|_| "model missing")?,
                    ]);
                }
                let mut child = command.spawn().map_err(|e| e.to_string())?;
                child
                    .stdin
                    .take()
                    .ok_or("missing test stdin")?
                    .write_all(
                        json!({"prompt":job.prompt,"base":null})
                            .to_string()
                            .as_bytes(),
                    )
                    .map_err(|e| e.to_string())?;
                let output = child.wait_with_output().map_err(|e| e.to_string())?;
                if real {
                    fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(env::var("PAWKO_CHAT_REAL_LOG").map_err(|_| "test log path missing")?)
                        .and_then(|mut f| f.write_all(&output.stdout))
                        .map_err(|e| e.to_string())?;
                }
                let value =
                    serde_json::from_slice::<Value>(&output.stdout).map_err(|e| e.to_string())?;
                if !output.status.success()
                    || (real && value["accepted"] != true)
                    || (!real && value["validated"] != "person")
                {
                    return Err("test generator failed".into());
                }
                if real {
                    real_plan = Some(value["plan"].clone());
                }
                Ok(())
            })
            .unwrap()
        );
        assert!(
            !claim(&mut h, &g, &v, APP, "create", &trust, |_| {
                calls += 1;
                Ok(())
            })
            .unwrap()
        );
        assert_eq!(calls, 1);
        let one = if let Some(plan) = real_plan {
            // This synthetic request requires three independent member controls.
            assert_eq!(plan["members"].as_array().map(Vec::len), Some(3));
            use std::io::Write;
            use std::os::unix::fs::PermissionsExt;
            use std::process::Stdio;
            let source = dir.join("isolated-source");
            let out = dir.join("isolated-output");
            fs::create_dir(&out).unwrap();
            fs::set_permissions(&out, fs::Permissions::from_mode(0o777)).unwrap();
            let compiler = Path::new(env!("CARGO_MANIFEST_DIR")).join("../compile_chat_plan.py");
            let mut py = Command::new("/usr/bin/python3")
                .arg(compiler)
                .args(["--output", source.to_str().unwrap(), "--app", APP])
                .env("PYTHONDONTWRITEBYTECODE", "1")
                .stdin(Stdio::piped())
                .spawn()
                .unwrap();
            py.stdin
                .take()
                .unwrap()
                .write_all(plan.to_string().as_bytes())
                .unwrap();
            assert!(py.wait().unwrap().success());
            let mounts = [
                format!("type=bind,src={},dst=/input,readonly", source.display()),
                format!("type=bind,src={},dst=/output", out.display()),
            ];
            let status=Command::new("/Users/gouzi/.local/bin/docker").args(["run","--rm","--pull=never","--network","none","--read-only","--cap-drop","ALL","--security-opt","no-new-privileges","--pids-limit","64","--memory","1g","--cpus","2","--user","65534:65534","--tmpfs","/tmp:rw,nosuid,nodev,size=256m","--mount","type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly","--mount","type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly","--mount",&mounts[0],"--mount",&mounts[1],"--env","HOME=/tmp","--env","XDG_CACHE_HOME=/tmp/cache","--env","NSH_TSC=/compiler/package/lib/tsc","bbf0c3acf77c","/bin/sh","-c","cp -R /input /tmp/app && /tool/bin/nsh check /tmp/app --offline && /tool/bin/nsh build /tmp/app --offline -o /output/build"]).status().unwrap();
            assert!(status.success());
            let source = fs::read_to_string(out.join("build/bundle.js")).unwrap();
            let caps: Value =
                serde_json::from_slice(&fs::read(out.join("build/capabilities.json")).unwrap())
                    .unwrap();
            assert_eq!(Some(caps.clone()), approved);
            build(
                &Contents::new(
                    App {
                        id: APP.into(),
                        name: "Synthetic conversation".into(),
                        version: "1".into(),
                        build: 1,
                    },
                    source,
                )
                .capabilities(caps),
                &release,
                &cert,
            )
            .unwrap()
        } else {
            fake_one
        };
        let digest = format!("{:x}", Sha256::digest(&one));
        // Conversation activation stays closed without a protected build authority.
        let preview = issue(&mut h, "alice", "create", "version.preview");
        assert_eq!(
            h.execute(|s| Ok(s.preview_candidate(&preview, APP, "create", &one, &digest, &trust)))
                .unwrap()
                .unwrap_err(),
            "conversation build authority unavailable"
        );
        // Reset only this synthetic fixture before the separate built-in queue tests.
        h.execute(|s| {
            s.db.execute(
                "DELETE FROM requests WHERE user=?1 AND app=?2 AND request='create'",
                params![s.user, APP],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
        // A separate built-in fixture establishes the base for queue tests.
        let bootstrap_write = issue(&mut h, "alice", "bootstrap", "draft.write");
        h.execute(|s| s.save_draft(&bootstrap_write, APP, "synthetic", "trusted fixture", "{}"))
            .unwrap();
        let bootstrap_queue = issue(&mut h, "alice", "bootstrap", "draft.enqueue");
        h.execute(|s| s.enqueue(&bootstrap_queue, APP, "bootstrap").map(|_| ()))
            .unwrap();
        let preview = issue(&mut h, "alice", "bootstrap", "version.preview");
        let enable = issue(&mut h, "alice", "bootstrap", "version.enable");
        h.execute(|s| s.preview_candidate(&preview, APP, "bootstrap", &one, &digest, &trust))
            .unwrap();
        assert!(
            h.execute(|s| s.reopen_version(&v, APP, "", &trust))
                .unwrap()
                .is_none()
        );
        h.execute(|s| s.prepare_recovery(&enable, APP, "bootstrap", &digest, &trust))
            .unwrap();
        assert!(
            h.execute(|s| s.resume_recovery(&enable, APP, "bootstrap", &digest, &trust))
                .unwrap()
        );
        let write = issue(&mut h, "alice", "saved", "draft.write");
        let read = issue(&mut h, "alice", "saved", "draft.read");
        let inputs = r#"{"total":30001,"ids":["a","b","child"],"weights":[5,5,7]}"#;
        h.execute(|s| s.save_draft(&write, APP, "synthetic", "approved source", inputs))
            .unwrap();
        let q = issue(&mut h, "alice", "revision", "conversation.queue");
        let v = issue(&mut h, "alice", "revision", "version.open");
        let r = issue(&mut h, "alice", "revision", "conversation.read");
        let revision = Request {
            prompt: REVISE.into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: digest.clone(),
            }),
        };
        assert!(enqueue(&mut h, &q, &v, APP, "revision", &revision, &trust).unwrap());
        assert_eq!(
            open(&mut h, &r, APP, "revision").unwrap().unwrap().status,
            "chat_pending"
        );
        // Ordinary draft readers must not enumerate conversation prompts.
        assert!(h.execute(|s| s.pending(&read, APP)).unwrap().is_empty());
        assert_eq!(
            h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap().2,
            inputs
        );
        let stale = issue(&mut h, "alice", "revision", "conversation.generate");
        let missing = TrustInput {
            directory: &dir.join("missing-trust"),
            root: &public,
            approved: &approved,
            runtime: "0.11.1",
        };
        assert!(
            claim(&mut h, &stale, &v, APP, "revision", &missing, |_| panic!(
                "missing trust sent prompt"
            ))
            .is_err()
        );
        h.recover().unwrap();
        let stale = issue(&mut h, "alice", "revision", "conversation.generate");
        let v = issue(&mut h, "alice", "revision", "version.open");
        h.execute(|s| s.revoke(&scope("alice", "revision", "conversation.generate")))
            .unwrap();
        assert!(
            claim(&mut h, &stale, &v, APP, "revision", &trust, |_| panic!(
                "revoked prompt sent"
            ))
            .is_err()
        );
        h.recover().unwrap();
        let r = issue(&mut h, "alice", "revision", "conversation.read");
        assert_eq!(
            open(&mut h, &r, APP, "revision").unwrap().unwrap().status,
            "chat_pending"
        );
        drop(h);
        for first in [true, false] {
            let mut c = Command::new(env::current_exe().unwrap());
            c.args(["--exact","conversation::tests::conversation_queue_recovers_without_duplicate_or_cross_identity","--test-threads=1"]).env("PAWKO_CHAT_CHILD",&dir);
            if first {
                c.env("PAWKO_CHAT_FIRST", "1");
            }
            assert!(c.status().unwrap().success());
        }
        let mut h = ExclusiveHost::acquire(&dir, "alice", "test-device").unwrap();
        h.recover().unwrap();
        let read = issue(&mut h, "alice", "saved", "draft.read");
        assert_eq!(
            h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap().2,
            inputs
        );
        let q = issue(&mut h, "alice", "revision", "conversation.queue");
        let v = issue(&mut h, "alice", "revision", "version.open");
        let conflict = Request {
            prompt: "a different request".into(),
            base: revision.base.clone(),
        };
        assert!(enqueue(&mut h, &q, &v, APP, "revision", &conflict, &trust).is_err());
        h.recover().unwrap();
        let r = issue(&mut h, "alice", "revision", "conversation.read");
        assert_eq!(
            open(&mut h, &r, APP, "revision").unwrap().unwrap().request,
            revision
        );
        let g = issue(&mut h, "alice", "blocked", "conversation.generate");
        let v = issue(&mut h, "alice", "blocked", "version.open");
        assert!(
            claim(&mut h, &g, &v, APP, "blocked", &trust, |_| panic!(
                "unapproved prompt"
            ))
            .is_err()
        );
        h.recover().unwrap();
        let q = issue(&mut h, "alice", "failure", "conversation.queue");
        let v = issue(&mut h, "alice", "failure", "version.open");
        let g = issue(&mut h, "alice", "failure", "conversation.generate");
        let failure = Request {
            prompt: "Change the displayed title".into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: digest.clone(),
            }),
        };
        assert!(enqueue(&mut h, &q, &v, APP, "failure", &failure, &trust).unwrap());
        assert!(
            claim(&mut h, &g, &v, APP, "failure", &trust, |_| Err(
                "synthetic handoff failure".into()
            ))
            .is_err()
        );
        h.recover().unwrap();
        let g = issue(&mut h, "alice", "failure", "conversation.generate");
        let v = issue(&mut h, "alice", "failure", "version.open");
        let r = issue(&mut h, "alice", "failure", "conversation.read");
        assert_eq!(
            open(&mut h, &r, APP, "failure").unwrap().unwrap().status,
            "chat_claimed"
        );
        assert!(
            !claim(&mut h, &g, &v, APP, "failure", &trust, |_| panic!(
                "uncertain call retried"
            ))
            .unwrap()
        );
        let q = issue(&mut h, "alice", "bad", "conversation.queue");
        let v = issue(&mut h, "alice", "bad", "version.open");
        let bad = Request {
            prompt: "change layout".into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: "0".repeat(64),
            }),
        };
        assert!(enqueue(&mut h, &q, &v, APP, "bad", &bad, &trust).is_err());
        h.recover().unwrap();
        let old = issue(&mut h, "alice", "revision", "conversation.read");
        h.execute(|s| s.switch_identity("bob", "test-device"))
            .unwrap();
        assert!(open(&mut h, &old, APP, "revision").is_err());
        h.recover().unwrap();
        let bob = issue(&mut h, "bob", "revision", "conversation.read");
        assert!(open(&mut h, &bob, APP, "revision").unwrap().is_none());
        h.execute(|s| s.switch_identity("alice", "test-device"))
            .unwrap();
        h.recover().unwrap();
        let read = issue(&mut h, "alice", "saved", "draft.read");
        assert_eq!(
            h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap().2,
            inputs
        );
        drop(h);
        fs::remove_dir_all(dir).unwrap();
    }
}
