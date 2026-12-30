//! Continuous N08 acceptance flow. Real local MiniCPM model, official NSH
//! offline build inside a network-disabled container, real NSH Headless view,
//! synthetic keys/installation/draft only. No production signer or platform.
use nsh_package::{App, Contents, HostProfile, PublicKey, SecretKey, build, certify};
use pawko_personal_shared::experimental_activation::{
    Inspection, RecoveryOutcome, handoff_experimental, inspect_readonly,
};
use pawko_personal_shared::{
    Service, Ticket,
    conversation::{self, BaseVersion, Request as ConversationRequest},
    exclusive::ExclusiveHost,
    policy::Scope,
    recovery::TrustInput,
};
use pawko_personal_trust::{StoreAccess, accept, open_store, verify};
use rusqlite::{Connection, OpenFlags, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[path = "n08_flow/flow_view.rs"]
mod flow_view;
#[path = "n08_flow/head_files.rs"]
mod head_files;
use head_files::{HeadFiles, append_accepted_record, append_log};

const APP: &str = "com.example.chat-split";
const BOOTSTRAP: &str = "com.example.other";
const USER: &str = "alice";
const DEVICE: &str = "test-device";
const PAGE: &str = "main-conversation";
const TITLE_V1: &str = "旅行分账";
const TITLE_OFFLINE: &str = "旅行分账（离线草稿）";
const CREATE: &str = "创建旅行分账页，总额300元，两名成人和一名儿童，各人初始均分，可独立调整并显示图形。";
const REVISE: &str = "保留参与者和已有输入，改版让新安装时儿童按成人半份，并修改标题。";
const LEGACY: &str = "legacy-network-preview";
const LEGACY2: &str = "legacy-preview-withdrawn";
const REQ: &str = "revision";
const REQ3: &str = "revision-three";
const PROMPT3: &str = "合成请求：第三次改版，仅用于构建后失败验证";

fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn caps() -> Option<Value> {
    Some(
        json!({"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false}),
    )
}
fn scope(id: &str, action: &str) -> Scope {
    Scope {
        user: USER.into(),
        device: DEVICE.into(),
        page: PAGE.into(),
        action: action.into(),
        task: id.into(),
        resource: APP.into(),
    }
}
fn issue(h: &mut ExclusiveHost, id: &str, action: &str) -> Ticket {
    let p = scope(id, action);
    h.execute(|s| {
        s.grant(p.clone())?;
        s.authorize(p)
    })
    .unwrap()
}
fn root(d: &Path) -> PublicKey {
    PublicKey::from_base64(fs::read_to_string(d.join("root.pub")).unwrap().trim()).unwrap()
}
fn host(d: &Path) -> ExclusiveHost {
    let mut h = ExclusiveHost::acquire(d, USER, DEVICE).unwrap();
    h.recover().unwrap();
    h
}
fn jsonfile(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
fn installation_slot(install: &Path, root: &PublicKey) -> String {
    let canonical = install.canonicalize().unwrap();
    digest(format!("{}\0{}", canonical.display(), root.to_base64()).as_bytes())
}
fn defaults(d: &Path) -> Value {
    let m = jsonfile(&d.join("model-create.json"));
    let members = m["plan"]["members"].as_array().unwrap();
    let ids: Vec<String> = members
        .iter()
        .map(|m| m["id"].as_str().unwrap().into())
        .collect();
    let weights: Vec<u64> = members
        .iter()
        .map(|m| m["weight"].as_u64().unwrap())
        .collect();
    json!({"total":30000,"ids":ids,"weights":weights})
}
fn input(d: &Path) -> Value {
    let m = jsonfile(&d.join("model-create.json"));
    let members = m["plan"]["members"].as_array().unwrap();
    let ids: Vec<String> = members
        .iter()
        .map(|m| m["id"].as_str().unwrap().into())
        .collect();
    let initial = members[0]["weight"].as_u64().unwrap();
    let weights: Vec<u64> = if [5, 6, 7].contains(&initial) {
        vec![2, 3, 4]
    } else {
        vec![5, 6, 7]
    };
    json!({"total":30000,"ids":ids,"weights":weights})
}
fn launch_model(d: &Path, phase: &str, job: &ConversationRequest, base: Option<Value>) -> Result<(), String> {
    let markname = format!("{phase}-model-call");
    let mut counter = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(d.join(markname))
        .map_err(|e| e.to_string())?;
    counter.write_all(b"1").map_err(|e| e.to_string())?;
    let worker =
        PathBuf::from(env::var("PAWKO_PERSONAL_ROOT").map_err(|_| "personal root missing")?)
            .join("offline_real_worker.py");
    let output = d.join(format!("model-{phase}.json"));
    let mut child = Command::new("/usr/bin/python3")
        .arg(worker)
        .args([
            "--server",
            &env::var("PAWKO_OFFLINE_SERVER").map_err(|_| "server missing")?,
            "--model",
            &env::var("PAWKO_OFFLINE_MODEL").map_err(|_| "model missing")?,
            "--output",
            output.to_str().ok_or("path")?,
        ])
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let b = job
        .base
        .as_ref()
        .map(|x| json!({"build":x.build,"sha256":x.package_sha256}));
    let payload = json!({"prompt":job.prompt,"base":b,"approved_base":base});
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .map_err(|e| e.to_string())?;
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("model generation rejected; evidence retained".into());
    }
    Ok(())
}

fn child(d: &Path, phase: &str) {
    let install = d.join("install");
    let public = root(d);
    let approved = caps();
    let td = install.join("trust");
    let t = TrustInput {
        directory: &td,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    match phase {
        "create" => {
            // First creation has no protected entry in this baseline; the test
            // harness invokes the real local model worker directly. The
            // conversation first-create gap is probed separately in a clean
            // installation because an unresolved chat_* request blocks the
            // ordinary path for the same app.
            let req = ConversationRequest {
                prompt: CREATE.into(),
                base: None,
            };
            launch_model(d, "create", &req, None).unwrap();
            println!("FLOW_CREATE_MODEL");
        }
        "offline" => {
            let one = fs::read(d.join("v1.nshpkg")).unwrap();
            let h1 = digest(&one);
            let src = fs::read_to_string(d.join("source-1/App.tsx")).unwrap();
            let def = defaults(d);
            let mut h = host(&install);
            let w = issue(&mut h, "create", "draft.write");
            let dq = issue(&mut h, "create", "draft.enqueue");
            let r = issue(&mut h, "create", "draft.read");
            let p = issue(&mut h, "create", "version.preview");
            let e = issue(&mut h, "create", "version.enable");
            let o = issue(&mut h, "create", "version.open");
            // First install uses the ordinary draft queue with the real v1 package.
            h.execute(|s| s.save_draft(&w, APP, TITLE_V1, &src, &def.to_string()))
                .unwrap();
            let created = h.execute(|s| s.enqueue(&dq, APP, "create")).unwrap();
            assert_eq!(created, digest(src.as_bytes()));
            assert_eq!(
                h.execute(|s| s.preview_candidate(&p, APP, "create", &one, &"0".repeat(64), &t))
                    .unwrap_err(),
                "build attestation mismatch"
            );
            h.recover().unwrap();
            let w = issue(&mut h, "create", "draft.write");
            let dq = issue(&mut h, "create", "draft.enqueue");
            let r = issue(&mut h, "create", "draft.read");
            let p = issue(&mut h, "create", "version.preview");
            let e = issue(&mut h, "create", "version.enable");
            let o = issue(&mut h, "create", "version.open");
            h.execute(|s| s.preview_candidate(&p, APP, "create", &one, &h1, &t))
                .unwrap();
            h.execute(|s| s.prepare_recovery(&e, APP, "create", &h1, &t))
                .unwrap();
            assert!(h.execute(|s| s.resume_recovery(&e, APP, "create", &h1, &t)).unwrap());
            assert!(!h.execute(|s| s.resume_recovery(&e, APP, "create", &h1, &t)).unwrap());
            assert_eq!(
                h.execute(|s| s.reopen_version(&o, APP, &h1, &t))
                    .unwrap()
                    .as_deref(),
                Some(one.as_slice())
            );
            // Activation changed the current version; reissue view-bound tickets.
            let w = issue(&mut h, "create", "draft.write");
            let dq = issue(&mut h, "create", "draft.enqueue");
            let r = issue(&mut h, "create", "draft.read");
            let o = issue(&mut h, "create", "version.open");
            // A pre-existing ordinary pending request stays in the ordinary list.
            let legacy_src = "synthetic legacy draft source; contains no user data";
            let legacy_src2 = "synthetic withdrawn preview draft source; contains no user data";
            h.execute(|s| s.save_draft(&w, APP, TITLE_V1, legacy_src, &def.to_string()))
                .unwrap();
            let ld = h.execute(|s| s.enqueue(&dq, APP, LEGACY)).unwrap();
            assert_eq!(ld, digest(legacy_src.as_bytes()));
            assert_eq!(h.execute(|s| s.enqueue(&dq, APP, LEGACY)).unwrap(), ld);
            h.execute(|s| s.save_draft(&w, APP, TITLE_V1, legacy_src2, &def.to_string()))
                .unwrap();
            let ld2 = h.execute(|s| s.enqueue(&dq, APP, LEGACY2)).unwrap();
            assert_eq!(ld2, digest(legacy_src2.as_bytes()));
            assert_eq!(h.execute(|s| s.enqueue(&dq, APP, LEGACY2)).unwrap(), ld2);
            h.execute(|s| s.save_draft(&w, APP, TITLE_V1, &src, &def.to_string()))
                .unwrap();
            let pend = h.execute(|s| s.pending(&r, APP)).unwrap();
            assert_eq!(pend.len(), 2);
            assert_eq!(pend[0].0, LEGACY);
            assert_eq!(pend[1].0, LEGACY2);
            // Offline local rename: title only, draft source and inputs kept.
            drop(h);
            {
                let mut nh = host(&install);
                let nw = issue(&mut nh, "create", "draft.write");
                assert_eq!(
                    nh.execute(|s| s.rename_draft(&nw, APP, "   ")).unwrap_err(),
                    "invalid title"
                );
                nh.recover().unwrap();
                let nr = issue(&mut nh, "create", "draft.read");
                assert!(nh.execute(|s| s.rename_draft(&nr, APP, "not allowed")).is_err());
            }
            let mut h = host(&install);
            let w = issue(&mut h, "create", "draft.write");
            let r = issue(&mut h, "create", "draft.read");
            let o = issue(&mut h, "create", "version.open");
            h.execute(|s| s.rename_draft(&w, APP, TITLE_OFFLINE)).unwrap();
            let (title, source, inputs) = h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap();
            assert_eq!(title, TITLE_OFFLINE);
            assert_eq!(source, src);
            assert_eq!(serde_json::from_str::<Value>(&inputs).unwrap(), def);
            assert_eq!(
                h.execute(|s| s.reopen_version(&o, APP, &h1, &t))
                    .unwrap()
                    .as_deref(),
                Some(one.as_slice())
            );
            // Request a revision needing a build; no builder or model is running.
            let q = issue(&mut h, "revision", "conversation.queue");
            let v = issue(&mut h, "revision", "version.open");
            let rr = issue(&mut h, "revision", "conversation.read");
            let req = ConversationRequest {
                prompt: REVISE.into(),
                base: Some(BaseVersion {
                    build: 1,
                    package_sha256: h1.clone(),
                }),
            };
            assert!(conversation::enqueue(&mut h, &q, &v, APP, REQ, &req, &t).unwrap());
            assert!(!conversation::enqueue(&mut h, &q, &v, APP, REQ, &req, &t).unwrap());
            let rec = conversation::open(&mut h, &rr, APP, REQ).unwrap().unwrap();
            assert_eq!(rec.status, "chat_pending");
            assert_eq!(rec.request, req);
            let pend = h.execute(|s| s.pending(&r, APP)).unwrap();
            assert_eq!(pend.len(), 2);
            assert_eq!(pend[0].0, LEGACY);
            assert_eq!(pend[1].0, LEGACY2);
            drop(h);
            // Exit and reopen the host while the builder is still offline.
            let mut h = host(&install);
            let r = issue(&mut h, "create", "draft.read");
            let o = issue(&mut h, "create", "version.open");
            let rr = issue(&mut h, "revision", "conversation.read");
            let (title, source, inputs) = h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap();
            assert_eq!(title, TITLE_OFFLINE);
            assert_eq!(source, src);
            assert_eq!(serde_json::from_str::<Value>(&inputs).unwrap(), def);
            assert_eq!(
                conversation::open(&mut h, &rr, APP, REQ).unwrap().unwrap().status,
                "chat_pending"
            );
            let pend = h.execute(|s| s.pending(&r, APP)).unwrap();
            assert_eq!(pend.len(), 2);
            assert_eq!(pend[0].0, LEGACY);
            assert_eq!(pend[1].0, LEGACY2);
            assert_eq!(
                h.execute(|s| s.reopen_version(&o, APP, &h1, &t))
                    .unwrap()
                    .as_deref(),
                Some(one.as_slice())
            );
            drop(h);
            // Real NSH Headless v1: create with drags, then offline reuse.
            flow_view::run(d, &install, None, 1, "create");
            flow_view::run(d, &install, None, 1, "offline");
            let mut h = host(&install);
            let r = issue(&mut h, "create", "draft.read");
            let o = issue(&mut h, "create", "version.open");
            let rr = issue(&mut h, "revision", "conversation.read");
            let (title, source, inputs) = h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap();
            assert_eq!(title, TITLE_OFFLINE);
            assert_eq!(source, src);
            let offline_inputs = jsonfile(&d.join("view-offline.json"))["inputs"].clone();
            assert_eq!(serde_json::from_str::<Value>(&inputs).unwrap(), offline_inputs);
            assert_ne!(offline_inputs, input(d));
            assert_eq!(
                conversation::open(&mut h, &rr, APP, REQ).unwrap().unwrap().status,
                "chat_pending"
            );
            let pend = h.execute(|s| s.pending(&r, APP)).unwrap();
            assert_eq!(pend.len(), 2);
            assert_eq!(pend[0].0, LEGACY);
            assert_eq!(pend[1].0, LEGACY2);
            assert_eq!(
                h.execute(|s| s.reopen_version(&o, APP, &h1, &t))
                    .unwrap()
                    .as_deref(),
                Some(one.as_slice())
            );
            println!("FLOW_OFFLINE_OK title={title} inputs={}", input(d));
        }
        "resume" => {
            let one = fs::read(d.join("v1.nshpkg")).unwrap();
            let h1 = digest(&one);
            let offline_inputs = jsonfile(&d.join("view-offline.json"))["inputs"].clone();
            let mut h = host(&install);
            let rr = issue(&mut h, "revision", "conversation.read");
            let dr = issue(&mut h, "revision", "draft.read");
            let rec = conversation::open(&mut h, &rr, APP, REQ).unwrap().unwrap();
            assert_eq!(rec.status, "chat_pending");
            assert_eq!(rec.request.prompt, REVISE);
            assert_eq!(
                rec.request.base,
                Some(BaseVersion {
                    build: 1,
                    package_sha256: h1.clone()
                })
            );
            let (title, source, inputs) = h.execute(|s| s.open_draft(&dr, APP)).unwrap().unwrap();
            assert_eq!(title, TITLE_OFFLINE);
            assert_eq!(source, fs::read_to_string(d.join("source-1/App.tsx")).unwrap());
            assert_eq!(serde_json::from_str::<Value>(&inputs).unwrap(), offline_inputs);
            let pend = h.execute(|s| s.pending(&dr, APP)).unwrap();
            assert_eq!(pend.len(), 2);
            assert_eq!(pend[0].0, LEGACY);
            assert_eq!(pend[1].0, LEGACY2);
            // Revoked generation ticket must not reach the model.
            let g_bad = issue(&mut h, "revision", "conversation.generate");
            let o_bad = issue(&mut h, "revision", "version.open");
            h.execute(|s| s.revoke(&scope("revision", "conversation.generate")))
                .unwrap();
            assert!(
                conversation::claim(&mut h, &g_bad, &o_bad, APP, REQ, &t, |_| panic!(
                    "revoked generate reached model"
                ))
                .is_err()
            );
            h.recover().unwrap();
            let g = issue(&mut h, "revision", "conversation.generate");
            let o = issue(&mut h, "revision", "version.open");
            let rr = issue(&mut h, "revision", "conversation.read");
            let raw = jsonfile(&d.join("model-create.json"))["raw_plan"].clone();
            assert!(
                conversation::claim(&mut h, &g, &o, APP, REQ, &t, |job| launch_model(
                    d, "revision", job, Some(raw)
                ))
                .unwrap()
            );
            assert!(
                !conversation::claim(&mut h, &g, &o, APP, REQ, &t, |_| panic!(
                    "duplicate revision generation"
                ))
                .unwrap()
            );
            assert_eq!(
                conversation::open(&mut h, &rr, APP, REQ).unwrap().unwrap().status,
                "chat_claimed"
            );
            println!("FLOW_REVISION_CLAIMED");
        }
        "approve" => {
            let install = &install;
            let one = fs::read(d.join("v1.nshpkg")).unwrap();
            let two = fs::read(d.join("v2.nshpkg")).unwrap();
            let hash1 = digest(&one);
            let hash2 = digest(&two);
            let db = Connection::open_with_flags(
                install.join("state.sqlite"),
                OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .unwrap();
            let (source, stored, status): (String, String, String) = db
                .query_row(
                    "SELECT source,digest,status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
                    params![USER, APP, REQ],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .unwrap();
            assert_eq!(status, "chat_claimed");
            assert_eq!(digest(source.as_bytes()), stored);
            let request: Value = serde_json::from_str(&source).unwrap();
            assert_eq!(request["kind"], "personal.conversation.v1");
            assert_eq!(request["prompt"], REVISE);
            assert_eq!(request["base"]["build"], 1);
            assert_eq!(request["base"]["sha256"], hash1);
            let (cur_req, cur_pkg, cur_build): (String, Vec<u8>, i64) = db
                .query_row(
                    "SELECT request,package,build FROM current_versions WHERE user=?1 AND app=?2",
                    params![USER, APP],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .unwrap();
            assert_eq!(cur_req, "create");
            assert_eq!(cur_build, 1);
            assert_eq!(cur_pkg, one);
            let (title, src, inputs): (String, String, String) = db
                .query_row(
                    "SELECT title,source,inputs FROM drafts WHERE user=?1 AND app=?2",
                    params![USER, APP],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .unwrap();
            assert_eq!(title, TITLE_OFFLINE);
            assert_eq!(src, fs::read_to_string(d.join("source-1/App.tsx")).unwrap());
            assert_eq!(
                serde_json::from_str::<Value>(&inputs).unwrap(),
                jsonfile(&d.join("view-offline.json"))["inputs"].clone()
            );
            let mut tr = open_store(&install.join("trust"), StoreAccess::Existing).unwrap();
            tr.add_root(public.clone());
            let v1 = verify(&tr, &one, "", APP, &HostProfile::new("0.11.1"), &approved).unwrap();
            let v2 = verify(&tr, &two, "", APP, &HostProfile::new("0.11.1"), &approved).unwrap();
            assert_eq!(v1.app.build, 1);
            assert_eq!(v2.app.build, 2);
            let slot = installation_slot(install, &public);
            let operation = digest(
                format!(
                    "personal-activation.v1\0{slot}\0{USER}\0{APP}\0{REQ}\0{stored}\0{hash2}"
                )
                .as_bytes(),
            );
            let record = json!({
                "version": 1,
                "domain": "personal-build.v1",
                "installation": slot,
                "user": USER,
                "device": DEVICE,
                "authorization_page": PAGE,
                "app": APP,
                "request": REQ,
                "request_digest": stored,
                "base_digest": hash1,
                "base_build": 1,
                "target_build": 2,
                "output_digest": digest(v2.source.as_bytes()),
                "capabilities_digest": digest(v2.capabilities.as_ref().unwrap().to_string().as_bytes()),
                "package_digest": hash2,
                "phase": "approved",
                "operation": operation,
                "pending_digest": null,
            });
            let raw = serde_json::to_vec(&record).unwrap();
            let digest_hex = digest(&raw);
            let head_dir = d.join("head");
            fs::create_dir_all(&head_dir).unwrap();
            fs::write(head_dir.join(format!("record-{digest_hex}")), &raw).unwrap();
            let dg: [u8; 32] = Sha256::digest(&raw).into();
            fs::write(
                head_dir.join("head.json"),
                serde_json::to_vec(&json!({"version": 1, "digest": dg})).unwrap(),
            )
            .unwrap();
            append_accepted_record(&head_dir, &raw, 1).unwrap();
            append_log(
                &head_dir,
                &json!({"pid": std::process::id(), "phase": "approved", "kind": "approved", "next_version": 1, "written_digest": digest_hex, "outcome": "provision", "fault": null}),
            );
            let report = json!({
                "version": 1,
                "digest": digest_hex,
                "operation": operation,
                "request_digest": stored,
                "package_digest": hash2,
                "base_digest": hash1,
                "installation": slot,
            });
            fs::write(d.join("approve-report.json"), serde_json::to_vec_pretty(&report).unwrap())
                .unwrap();
            println!("FLOW_APPROVED version=1 digest={digest_hex} operation={operation}");
        }
        "reopen" | "after-failure" => {
            let slot = installation_slot(&install, &public);
            let head = HeadFiles::new(d.join("head"), USER.into(), DEVICE.into(), slot);
            flow_view::run(d, &install, Some(&head), 2, phase);
        }
        _ => panic!("unexpected phase {phase}"),
    }
}

fn phase_status(d: &Path, phase: &str) -> std::process::ExitStatus {
    let exe = env::current_exe().unwrap();
    let page_phase = matches!(phase, "offline" | "reopen" | "after-failure");
    let mut cmd = if page_phase {
        let path = d.canonicalize().unwrap();
        let mut exceptions = String::new();
        for p in path.ancestors().chain(exe.ancestors()) {
            if p.starts_with("/Users/gouzi") {
                exceptions.push_str(&format!(
                    "(require-not (literal {}))",
                    serde_json::to_string(p.to_str().unwrap()).unwrap()
                ));
            }
        }
        let profile = format!(
            "(version 1)(allow default)(deny network* (remote ip))(deny process-exec (require-not (literal {})))(deny file-read* (require-all (subpath \"/Users/gouzi\") {} (require-not (subpath {}))))(deny file-write* (require-not (subpath {})))",
            serde_json::to_string(exe.to_str().unwrap()).unwrap(),
            exceptions,
            serde_json::to_string(path.to_str().unwrap()).unwrap(),
            serde_json::to_string(path.to_str().unwrap()).unwrap()
        );
        let mut c = Command::new("/usr/bin/sandbox-exec");
        c.args(["-p", &profile]).arg(&exe);
        c
    } else {
        Command::new(&exe)
    };
    cmd.args([
        "--ignored",
        "--exact",
        "continuous_offline_recovery",
        "--test-threads=1",
        "--nocapture",
    ])
    .env("PAWKO_OFFLINE_PHASE", phase)
    .env("PAWKO_OFFLINE_DIR", d)
    .status()
    .unwrap()
}
fn run_phase(d: &Path, phase: &str) {
    let status = phase_status(d, phase);
    assert!(
        status.success(),
        "phase {phase} failed; evidence retained at {}",
        d.display()
    );
}

fn compile_plan(d: &Path, plan: &Value, source: &Path, number: u64) {
    let compiler = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("compile_plan.py");
    let mut py = Command::new("/usr/bin/python3")
        .arg(compiler)
        .args([
            "--output",
            source.to_str().unwrap(),
            "--app",
            APP,
            "--build",
            &number.to_string(),
        ])
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    py.stdin
        .take()
        .unwrap()
        .write_all(plan.to_string().as_bytes())
        .unwrap();
    assert!(py.wait().unwrap().success(), "TSX translation failed");
}

fn docker_build(source: &Path, output: &Path) -> std::process::Output {
    let binds = [
        format!("type=bind,src={},dst=/input,readonly", source.display()),
        format!("type=bind,src={},dst=/output", output.display()),
    ];
    Command::new("/Users/gouzi/.local/bin/docker").args(["run","--rm","--pull=never","--network","none","--read-only","--cap-drop","ALL","--security-opt","no-new-privileges","--pids-limit","64","--memory","1g","--cpus","2","--user","65534:65534","--tmpfs","/tmp:rw,nosuid,nodev,size=256m","--mount","type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly","--mount","type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly","--mount",&binds[0],"--mount",&binds[1],"--env","HOME=/tmp","--env","XDG_CACHE_HOME=/tmp/cache","--env","NSH_TSC=/compiler/package/lib/tsc","bbf0c3acf77c","/bin/sh","-c","cp -R /input /tmp/app && /tool/bin/nsh check /tmp/app --offline && /tool/bin/nsh build /tmp/app --offline -o /output/build"]).output().unwrap()
}

fn build_package(
    d: &Path,
    install: &Path,
    plan: &Value,
    number: u64,
    key: &SecretKey,
    cert: &nsh_package::Certificate,
    public: &PublicKey,
) -> Vec<u8> {
    let source = d.join(format!("source-{number}"));
    let output = d.join(format!("output-{number}"));
    compile_plan(d, plan, &source, number);
    fs::create_dir(&output).unwrap();
    fs::set_permissions(&output, fs::Permissions::from_mode(0o777)).unwrap();
    let run = docker_build(&source, &output);
    fs::write(
        d.join(format!("build-{number}.log")),
        format!(
            "status={:?}\nstdout:\n{}\nstderr:\n{}\n",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        ),
    )
    .unwrap();
    assert!(run.status.success(), "official NSH build failed for build {number}");
    let built = fs::read_to_string(output.join("build/bundle.js")).unwrap();
    let actual: Value =
        serde_json::from_slice(&fs::read(output.join("build/capabilities.json")).unwrap()).unwrap();
    assert_eq!(Some(actual.clone()), caps());
    let bytes = build(
        &Contents::new(
            App {
                id: APP.into(),
                name: "Synthetic offline revision".into(),
                version: "1".into(),
                build: number,
            },
            built.clone(),
        )
        .capabilities(actual),
        key,
        cert,
    )
    .unwrap();
    let mut trust = open_store(&install.join("trust"), StoreAccess::Existing).unwrap();
    trust.add_root(public.clone());
    let verified = verify(
        &trust,
        &bytes,
        "",
        APP,
        &HostProfile::new("0.11.1"),
        &caps(),
    )
    .unwrap();
    assert_eq!(verified.app.build, number);
    assert_eq!(verified.source, built);
    fs::write(d.join(format!("v{number}.nshpkg")), &bytes).unwrap();
    bytes
}
fn candidate(
    d: &Path,
    install: &Path,
    phase: &str,
    number: u64,
    key: &SecretKey,
    cert: &nsh_package::Certificate,
    public: &PublicKey,
) -> Vec<u8> {
    let model = jsonfile(&d.join(format!("model-{phase}.json")));
    assert_eq!(model["accepted"], true);
    build_package(d, install, &model["plan"], number, key, cert, public)
}
fn verify_info(
    install: &Path,
    public: &PublicKey,
    approved: &Option<Value>,
    bytes: &[u8],
) -> (String, Option<Value>) {
    let mut tr = open_store(&install.join("trust"), StoreAccess::Existing).unwrap();
    tr.add_root(public.clone());
    let v = verify(&tr, bytes, "", APP, &HostProfile::new("0.11.1"), approved).unwrap();
    (v.source, v.capabilities)
}
fn trust_floor(install: &Path, root: &PublicKey) -> Option<u64> {
    let mut tr = open_store(&install.join("trust"), StoreAccess::Existing).unwrap();
    tr.add_root(root.clone());
    tr.accepted_build(APP)
}
fn publishes(head: &Path) -> Vec<Value> {
    fs::read_to_string(head.join("publishes.log"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}
fn head_pointer(head: &Path) -> (u64, [u8; 32]) {
    let p = jsonfile(&head.join("head.json"));
    (
        p["version"].as_u64().unwrap(),
        serde_json::from_value(p["digest"].clone()).unwrap(),
    )
}
fn count_rows(install: &Path, table: &str, request: &str) -> i64 {
    let db = Connection::open_with_flags(
        install.join("state.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let sql = format!("SELECT count(*) FROM {table} WHERE user=?1 AND app=?2 AND request=?3");
    db.query_row(&sql, params![USER, APP, request], |r| r.get(0))
        .unwrap()
}
fn current_build(install: &Path) -> i64 {
    let db = Connection::open_with_flags(
        install.join("state.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    db.query_row(
        "SELECT build FROM current_versions WHERE user=?1 AND app=?2",
        params![USER, APP],
        |r| r.get(0),
    )
    .unwrap()
}
fn request_status(install: &Path, request: &str) -> String {
    let db = Connection::open_with_flags(
        install.join("state.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    db.query_row(
        "SELECT status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
        params![USER, APP, request],
        |r| r.get(0),
    )
    .unwrap()
}
fn draft_row(install: &Path) -> (String, String, String) {
    let db = Connection::open_with_flags(
        install.join("state.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    db.query_row(
        "SELECT title,source,inputs FROM drafts WHERE user=?1 AND app=?2",
        params![USER, APP],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .unwrap()
}
fn failed_build(d: &Path, plan: &Value) -> i32 {
    let source = d.join("source-fail");
    let output = d.join("output-fail");
    compile_plan(d, plan, &source, 3);
    // Simulate a real builder failure: generated TSX that fails nsh check.
    let mut tsx = fs::read_to_string(source.join("App.tsx")).unwrap();
    tsx.push_str("\nconst brokenGeneratedModule = ;\n");
    fs::write(source.join("App.tsx"), tsx).unwrap();
    fs::create_dir(&output).unwrap();
    fs::set_permissions(&output, fs::Permissions::from_mode(0o777)).unwrap();
    let run = docker_build(&source, &output);
    fs::write(
        d.join("build-failure.log"),
        format!(
            "status={:?}\nstdout:\n{}\nstderr:\n{}\n",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        ),
    )
    .unwrap();
    assert!(!output.join("build/bundle.js").exists());
    run.status.code().unwrap_or(-1)
}

#[test]
#[ignore = "requires authorized local model and isolated official NSH tools"]
fn continuous_offline_recovery() {
    let d =
        PathBuf::from(env::var("PAWKO_OFFLINE_DIR").expect("new isolated output path required"));
    if let Ok(phase) = env::var("PAWKO_OFFLINE_PHASE") {
        child(&d, &phase);
        return;
    }
    fs::create_dir(&d).expect("output directory must not exist");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o700)).unwrap();
    let root = SecretKey::generate().unwrap();
    let release = SecretKey::generate().unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cert = certify(
        &root,
        &release.public(),
        &[APP.into(), BOOTSTRAP.into()],
        now - 60,
        now + 3600,
    );
    let other = build(
        &Contents::new(
            App {
                id: BOOTSTRAP.into(),
                name: "synthetic setup".into(),
                version: "1".into(),
                build: 1,
            },
            "setup",
        ),
        &release,
        &cert,
    )
    .unwrap();
    let install = d.join("install");
    fs::create_dir(&install).unwrap();
    let mut store = open_store(
        &install.join("trust"),
        StoreAccess::AuthorizedFirstInitialization,
    )
    .unwrap();
    store.add_root(root.public());
    accept(
        &mut store,
        &other,
        "",
        BOOTSTRAP,
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(store);
    fs::write(d.join("bootstrap.nshpkg"), &other).unwrap();
    fs::write(d.join("root.pub"), root.public().to_base64()).unwrap();
    drop(Service::initialize(&install.join("state.sqlite"), USER, DEVICE).unwrap());
    drop(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(install.join("authority.lock"))
            .unwrap(),
    );
    let public = root.public();
    let approved = caps();

    // 1. Real local model creates the first plan in the conversation queue.
    run_phase(&d, "create");
    // 2. Official NSH offline build + independent signature and verification.
    let one = candidate(&d, &install, "create", 1, &release, &cert, &public);
    let first = jsonfile(&d.join("model-create.json"));
    fs::write(
        d.join("plan-link.json"),
        json!({"package_sha256":digest(&one),"plan_sha256":digest(first["raw_plan"].to_string().as_bytes())}).to_string(),
    )
    .unwrap();
    let h1 = digest(&one);
    // 3. First install via ordinary draft queue; offline rename, revision queued.
    run_phase(&d, "offline");
    // 4. Builder returns: real model revision generation, once.
    run_phase(&d, "resume");
    // 5. Official NSH offline build + signature for build 2.
    let two = candidate(&d, &install, "revision", 2, &release, &cert, &public);
    let h2 = digest(&two);
    // 6. Independent simulated approval record for the exact revision package.
    run_phase(&d, "approve");
    let head_dir = d.join("head");
    let slot = installation_slot(&install, &public);
    let head = HeadFiles::new(head_dir.clone(), USER.into(), DEVICE.into(), slot.clone());
    let td = install.join("trust");
    let t = TrustInput {
        directory: &td,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut h = host(&install);
    let open_v1 = issue(&mut h, "create", "version.open");
    let dr = issue(&mut h, "create", "draft.read");
    let pv = issue(&mut h, "revision", "version.preview");
    let en = issue(&mut h, "revision", "version.enable");
    let o_v2 = issue(&mut h, "revision", "version.open");
    let p0 = head_pointer(&head_dir);
    assert_eq!(p0.0, 1);
    let pub0 = publishes(&head_dir).len();
    // Negative: wrong attested digest and corrupted package never record a candidate.
    assert_eq!(
        h.preview_experimental(&pv, APP, REQ, &two, &"0".repeat(64), &t, &head)
            .unwrap_err(),
        "build attestation mismatch"
    );
    h.recover().unwrap();
    let open_v1 = issue(&mut h, "create", "version.open");
    let dr = issue(&mut h, "create", "draft.read");
    let pv = issue(&mut h, "revision", "version.preview");
    let en = issue(&mut h, "revision", "version.enable");
    let o_v2 = issue(&mut h, "revision", "version.open");
    let corrupt = {
        let mut c = two.clone();
        let n = c.len();
        c[n - 1] ^= 1;
        c
    };
    let cerr = h
        .preview_experimental(&pv, APP, REQ, &corrupt, &digest(&corrupt), &t, &head)
        .unwrap_err();
    println!("CORRUPT_PACKAGE_REJECTED {cerr}");
    assert!(cerr.contains("signature"), "{cerr}");
    h.recover().unwrap();
    let open_v1 = issue(&mut h, "create", "version.open");
    let dr = issue(&mut h, "create", "draft.read");
    let pv = issue(&mut h, "revision", "version.preview");
    let en = issue(&mut h, "revision", "version.enable");
    let o_v2 = issue(&mut h, "revision", "version.open");
    assert_eq!(count_rows(&install, "candidates", REQ), 0);
    assert_eq!(head_pointer(&head_dir), p0);
    assert_eq!(publishes(&head_dir).len(), pub0);
    assert_eq!(trust_floor(&install, &public), Some(1));
    assert_eq!(
        h.execute(|s| s.reopen_version(&open_v1, APP, &h1, &t))
            .unwrap()
            .as_deref(),
        Some(one.as_slice())
    );
    // Positive preview: candidate recorded, current version and trust unchanged.
    h.preview_experimental(&pv, APP, REQ, &two, &h2, &t, &head).unwrap();
    h.preview_experimental(&pv, APP, REQ, &two, &h2, &t, &head).unwrap();
    assert_eq!(count_rows(&install, "candidates", REQ), 1);
    assert_eq!(current_build(&install), 1);
    assert_eq!(trust_floor(&install, &public), Some(1));
    assert_eq!(
        h.execute(|s| s.reopen_version(&open_v1, APP, &h1, &t))
            .unwrap()
            .as_deref(),
        Some(one.as_slice())
    );
    h.prepare_experimental(&en, APP, REQ, &h2, &t, &head).unwrap();
    assert_eq!(
        h.execute(|s| s.reopen_version(&open_v1, APP, &h1, &t))
            .unwrap()
            .as_deref(),
        Some(one.as_slice())
    );
    // Revocation before activation: no Head publication, no activation, old build stays.
    h.execute(|s| s.revoke(&scope(REQ, "version.enable"))).unwrap();
    let denied = h
        .activate_experimental(&en, APP, REQ, &h2, &t, &head)
        .unwrap_err();
    println!("REVOKED_ACTIVATION_REJECTED {denied}");
    assert!(denied.contains("denied") || denied.contains("stale"), "{denied}");
    assert_eq!(head_pointer(&head_dir), p0);
    assert_eq!(publishes(&head_dir).len(), pub0);
    assert_eq!(trust_floor(&install, &public), Some(1));
    assert_eq!(current_build(&install), 1);
    assert_eq!(count_rows(&install, "activations", REQ), 0);
    assert_eq!(request_status(&install, REQ), "chat_claimed");
    h.recover().unwrap();
    // Explicit activation: pending then confirmed Head, trust floor advances once.
    let en = issue(&mut h, "revision", "version.enable");
    let open_v1 = issue(&mut h, "create", "version.open");
    let dr = issue(&mut h, "create", "draft.read");
    let o_v2 = issue(&mut h, "revision", "version.open");
    let changed = h.activate_experimental(&en, APP, REQ, &h2, &t, &head).unwrap();
    assert!(changed);
    let p1 = head_pointer(&head_dir);
    assert_eq!(p1.0, 3);
    // Read-only inspection takes a shared lock; close the exclusive host first.
    drop(h);
    let insp = inspect_readonly(
        &install.join("state.sqlite"),
        USER,
        DEVICE,
        PAGE,
        APP,
        REQ,
        &t,
        &head,
    )
    .unwrap();
    match &insp {
        Inspection::Confirmed {
            version,
            digest: dg,
            build,
            pending_digest,
        } => {
            assert_eq!(*version, 3);
            assert_eq!(*build, 2);
            assert_eq!(dg, &hex_bytes(&p1.1));
            assert!(!pending_digest.is_empty());
            println!("INSPECT_CONFIRMED version={version} build={build} pending={pending_digest:?}");
        }
        _ => panic!("unexpected inspection"),
    }
    assert_eq!(trust_floor(&install, &public), Some(2));
    assert_eq!(count_rows(&install, "activations", REQ), 1);
    assert_eq!(request_status(&install, REQ), "enabled");
    let mut h = host(&install);
    let en = issue(&mut h, "revision", "version.enable");
    let open_v1 = issue(&mut h, "create", "version.open");
    let dr = issue(&mut h, "create", "draft.read");
    let o_v2 = issue(&mut h, "revision", "version.open");
    // Repeat activation and repeat recovery must not publish or enable again.
    let pub_before = publishes(&head_dir).len();
    assert!(!h.activate_experimental(&en, APP, REQ, &h2, &t, &head).unwrap());
    assert_eq!(publishes(&head_dir).len(), pub_before);
    let rec = h.recover_experimental(&en, APP, REQ, &h2, &t, &head).unwrap();
    match rec {
        RecoveryOutcome::Confirmed {
            version,
            digest: dg,
            build,
            pending_digest: _,
            fence_changed,
        } => {
            assert_eq!(version, 3);
            assert_eq!(build, 2);
            assert_eq!(dg, hex_bytes(&p1.1));
            assert!(!fence_changed);
        }
        _ => panic!("unexpected recovery outcome"),
    }
    assert_eq!(publishes(&head_dir).len(), pub_before);
    assert_eq!(head_pointer(&head_dir), p1);
    // Default reopen now refuses; protected reopen returns the exact v2 package.
    let derr = h.execute(|s| s.reopen_version(&o_v2, APP, &h2, &t)).unwrap_err();
    println!("DEFAULT_REOPEN_AFTER_PROTECTED {derr}");
    assert!(derr.contains("protected reopen"), "{derr}");
    h.recover().unwrap();
    let o_v2 = issue(&mut h, "revision", "version.open");
    let dr = issue(&mut h, "create", "draft.read");
    assert_eq!(
        h.reopen_experimental(&o_v2, APP, &h2, &t, &head).unwrap().as_deref(),
        Some(two.as_slice())
    );
    let (title, source, inputs) = h.execute(|s| s.open_draft(&dr, APP)).unwrap().unwrap();
    assert_eq!(title, TITLE_OFFLINE);
    assert_eq!(source, fs::read_to_string(d.join("source-1/App.tsx")).unwrap());
    assert_eq!(
        serde_json::from_str::<Value>(&inputs).unwrap(),
        jsonfile(&d.join("view-offline.json"))["inputs"].clone()
    );
    let pend = h.execute(|s| s.pending(&dr, APP)).unwrap();
    assert_eq!(pend.len(), 2);
    assert_eq!(pend[0].0, LEGACY);
    assert_eq!(pend[1].0, LEGACY2);
    drop(h);
    // 7. Exit/reopen: real Headless v2 uses protected begin_start; draft preserved.
    // First open v2 with protected begin_start and verify in-flight revocation is denied.
    flow_view::run(&d, &install, Some(&head), 2, "revision");
    let revision_inputs = jsonfile(&d.join("view-revision.json"))["inputs"].clone();
    assert_eq!(revision_inputs, jsonfile(&d.join("view-offline.json"))["inputs"].clone());
    run_phase(&d, "reopen");
    let reopen_inputs = jsonfile(&d.join("view-reopen.json"))["inputs"].clone();
    assert_eq!(reopen_inputs, jsonfile(&d.join("view-offline.json"))["inputs"].clone());

    // 8. Real NSH build failure for the next revision: old v2 still usable.
    let plan2 = jsonfile(&d.join("model-revision.json"))["plan"].clone();
    let fail_code = failed_build(&d, &plan2);
    println!("REAL_BUILD_FAILURE code={fail_code}");
    assert_ne!(fail_code, 0);
    assert!(!d.join("v3.nshpkg").exists());
    assert_eq!(head_pointer(&head_dir), p1);
    assert_eq!(trust_floor(&install, &public), Some(2));
    assert_eq!(current_build(&install), 2);
    assert_eq!(count_rows(&install, "activations", REQ), 1);
    run_phase(&d, "after-failure");
    let failed_inputs = jsonfile(&d.join("view-after-failure.json"))["inputs"].clone();
    let mut h = host(&install);
    let dr = issue(&mut h, "revision", "draft.read");
    let o2 = issue(&mut h, "revision", "version.open");
    let (title, _, inputs) = h.execute(|s| s.open_draft(&dr, APP)).unwrap().unwrap();
    assert_eq!(title, TITLE_OFFLINE);
    assert_eq!(serde_json::from_str::<Value>(&inputs).unwrap(), failed_inputs);
    assert_eq!(
        h.reopen_experimental(&o2, APP, &h2, &t, &head).unwrap().as_deref(),
        Some(two.as_slice())
    );
    drop(h);

    // 9. A later successor (build 3) is built and independently approved, then
    //    staged by handoff. Its enable grant is revoked before activation.
    let three = build_package(&d, &install, &plan2, 3, &release, &cert, &public);
    let h3 = digest(&three);
    let (src3, caps3) = verify_info(&install, &public, &approved, &three);
    let canonical = format!(
        "{{\"base\":{{\"build\":2,\"sha256\":\"{h2}\"}},\"kind\":\"personal.conversation.v1\",\"prompt\":{}}}",
        serde_json::to_string(PROMPT3).unwrap()
    );
    let stored3 = digest(canonical.as_bytes());
    let req3 = ConversationRequest {
        prompt: PROMPT3.into(),
        base: Some(BaseVersion {
            build: 2,
            package_sha256: h2.clone(),
        }),
    };
    let operation3 = digest(
        format!(
            "personal-activation.v1\0{slot}\0{USER}\0{APP}\0{REQ3}\0{stored3}\0{h3}"
        )
        .as_bytes(),
    );
    let record3 = json!({
        "version": 4,
        "domain": "personal-build.v1",
        "installation": slot,
        "user": USER,
        "device": DEVICE,
        "authorization_page": PAGE,
        "app": APP,
        "request": REQ3,
        "request_digest": stored3,
        "base_digest": h2,
        "base_build": 2,
        "target_build": 3,
        "output_digest": digest(src3.as_bytes()),
        "capabilities_digest": digest(caps3.as_ref().unwrap().to_string().as_bytes()),
        "package_digest": h3,
        "phase": "approved",
        "operation": operation3,
        "pending_digest": null,
    });
    let raw3 = serde_json::to_vec(&record3).unwrap();
    let prior = head_pointer(&head_dir);
    assert_eq!(prior, p1);
    fs::write(
        head_dir.join("decision.json"),
        serde_json::to_vec(&json!({"prior": [prior.0, prior.1], "request": REQ3, "approved": true, "record": record3}))
            .unwrap(),
    )
    .unwrap();
    let mut h = host(&install);
    let q3 = issue(&mut h, REQ3, "conversation.queue");
    let g3 = issue(&mut h, REQ3, "conversation.generate");
    let o3 = issue(&mut h, REQ3, "version.open");
    let pv3 = issue(&mut h, REQ3, "version.preview");
    let en3 = issue(&mut h, REQ3, "version.enable");
    let open_old = issue(&mut h, REQ, "version.open");
    let before = publishes(&head_dir).len();
    handoff_experimental(
        &mut h,
        &q3,
        &g3,
        &open_old,
        &pv3,
        &en3,
        APP,
        REQ3,
        &req3,
        &three,
        &h3,
        &t,
        &head,
    )
    .unwrap();
    let p4 = head_pointer(&head_dir);
    assert_eq!(p4.0, 4);
    assert_eq!(publishes(&head_dir).len(), before + 1);
    assert_eq!(current_build(&install), 2);
    assert_eq!(trust_floor(&install, &public), Some(2));
    assert_eq!(request_status(&install, REQ3), "chat_claimed");
    assert_eq!(count_rows(&install, "candidates", REQ3), 1);
    let db = Connection::open_with_flags(
        install.join("state.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let (s3, d3): (String, String) = db
        .query_row(
            "SELECT source,digest FROM requests WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, REQ3],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(s3, canonical);
    assert_eq!(d3, stored3);
    drop(db);
    let pv3 = issue(&mut h, REQ3, "version.preview");
    let en3 = issue(&mut h, REQ3, "version.enable");
    h.preview_experimental(&pv3, APP, REQ3, &three, &h3, &t, &head).unwrap();
    h.prepare_experimental(&en3, APP, REQ3, &h3, &t, &head).unwrap();
    // Old version is no longer reopenable once the approved successor is published.
    let perr = h
        .reopen_experimental(&open_old, APP, &h2, &t, &head)
        .unwrap_err();
    println!("OLD_PROTECTED_REOPEN_AFTER_HANDOFF {perr}");
    h.recover().unwrap();
    let open_old = issue(&mut h, REQ, "version.open");
    let derr = h.execute(|s| s.reopen_version(&open_old, APP, &h2, &t)).unwrap_err();
    println!("OLD_DEFAULT_REOPEN_AFTER_HANDOFF {derr}");
    h.recover().unwrap();
    let en3 = issue(&mut h, REQ3, "version.enable");
    // Revoked enable after prepare: activation must not publish pending/confirmed.
    h.execute(|s| s.revoke(&scope(REQ3, "version.enable"))).unwrap();
    let denied3 = h
        .activate_experimental(&en3, APP, REQ3, &h3, &t, &head)
        .unwrap_err();
    println!("POST_HANDOFF_REVOKED_ACTIVATION {denied3}");
    assert!(denied3.contains("denied") || denied3.contains("stale"), "{denied3}");
    assert_eq!(head_pointer(&head_dir), p4);
    assert_eq!(publishes(&head_dir).len(), before + 1);
    assert_eq!(trust_floor(&install, &public), Some(2));
    assert_eq!(current_build(&install), 2);
    assert_eq!(request_status(&install, REQ3), "chat_claimed");
    assert_eq!(count_rows(&install, "activations", REQ3), 0);
    assert_eq!(count_rows(&install, "activations", REQ), 1);
    h.recover().unwrap();
    drop(h);
    // Draft title and latest saved inputs are still in the database; the old
    // page cannot be launched through either reopen path while Head is approved.
    let (title, _, inputs) = draft_row(&install);
    assert_eq!(title, TITLE_OFFLINE);
    assert_eq!(serde_json::from_str::<Value>(&inputs).unwrap(), failed_inputs);

    // Wiring gap probe in a separate, clean installation: conversation
    // first-create has no implemented activation entry, and its unresolved
    // chat_* row blocks the ordinary path for the same app.
    let gap_install = d.join("gap-install");
    fs::create_dir(&gap_install).unwrap();
    {
        let mut store = open_store(
            &gap_install.join("trust"),
            StoreAccess::AuthorizedFirstInitialization,
        )
        .unwrap();
        store.add_root(public.clone());
        accept(
            &mut store,
            &other,
            "",
            BOOTSTRAP,
            &HostProfile::new("0.11.1"),
            &None,
        )
        .unwrap();
    }
    drop(Service::initialize(&gap_install.join("state.sqlite"), USER, DEVICE).unwrap());
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(gap_install.join("authority.lock"))
        .unwrap();
    let gtd = gap_install.join("trust");
    let gt = TrustInput {
        directory: &gtd,
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut gh = host(&gap_install);
    let gq = issue(&mut gh, "gap-create", "conversation.queue");
    let gv = issue(&mut gh, "gap-create", "version.open");
    let gg = issue(&mut gh, "gap-create", "conversation.generate");
    let gr = issue(&mut gh, "gap-create", "conversation.read");
    let greq = ConversationRequest {
        prompt: CREATE.into(),
        base: None,
    };
    assert!(
        conversation::enqueue(&mut gh, &gq, &gv, APP, "gap-create", &greq, &gt).unwrap()
    );
    let mut gap_callbacks = 0;
    assert!(
        conversation::claim(&mut gh, &gg, &gv, APP, "gap-create", &gt, |_| {
            gap_callbacks += 1;
            Ok(())
        })
        .unwrap()
    );
    assert_eq!(gap_callbacks, 1);
    assert_eq!(
        conversation::open(&mut gh, &gr, APP, "gap-create")
            .unwrap()
            .unwrap()
            .status,
        "chat_claimed"
    );
    let gsrc = fs::read_to_string(d.join("source-1/App.tsx")).unwrap();
    let gdef = defaults(&d);
    let gw = issue(&mut gh, "first-install", "draft.write");
    let gdq = issue(&mut gh, "first-install", "draft.enqueue");
    let gp = issue(&mut gh, "first-install", "version.preview");
    gh.execute(|s| s.save_draft(&gw, APP, TITLE_V1, &gsrc, &gdef.to_string()))
        .unwrap();
    gh.execute(|s| s.enqueue(&gdq, APP, "first-install")).unwrap();
    let gperr = gh
        .execute(|s| s.preview_candidate(&gp, APP, "first-install", &one, &h1, &gt))
        .unwrap_err();
    assert_eq!(gperr, "conversation build authority unavailable");
    gh.recover().unwrap();
    let ge = issue(&mut gh, "first-install", "version.enable");
    let geerr = gh
        .execute(|s| s.prepare_recovery(&ge, APP, "first-install", &h1, &gt))
        .unwrap_err();
    assert_eq!(geerr, "conversation build authority unavailable");
    gh.recover().unwrap();
    let gpp = issue(&mut gh, "gap-create", "version.preview");
    let gap_head_dir = d.join("gap-head");
    fs::create_dir(&gap_head_dir).unwrap();
    let gap_head = HeadFiles::new(
        gap_head_dir,
        USER.into(),
        DEVICE.into(),
        installation_slot(&gap_install, &public),
    );
    let gperr3 = gh
        .preview_experimental(&gpp, APP, "gap-create", &one, &h1, &gt, &gap_head)
        .unwrap_err();
    assert!(gperr3.contains("unavailable"), "{gperr3}");
    gh.recover().unwrap();
    let gr2 = issue(&mut gh, "gap-create", "conversation.read");
    assert_eq!(
        conversation::open(&mut gh, &gr2, APP, "gap-create")
            .unwrap()
            .unwrap()
            .status,
        "chat_claimed"
    );
    let gap_result = json!({
        "conversation_request": "gap-create",
        "conversation_status": "chat_claimed",
        "conversation_claim_callbacks": gap_callbacks,
        "ordinary_preview_error": gperr,
        "ordinary_prepare_error": geerr,
        "protected_preview_error": gperr3,
        "trust_floor": trust_floor(&gap_install, &public),
    });
    println!("FLOW_FIRST_CREATE_GAP {gap_result}");

    // Summary of counts.
    let m1 = jsonfile(&d.join("model-create.json"));
    let m2 = jsonfile(&d.join("model-revision.json"));
    let create_calls = m1["attempts"].as_array().unwrap().len();
    let revision_calls = m2["attempts"].as_array().unwrap().len();
    let create_claim = fs::read_to_string(d.join("create-model-call")).unwrap();
    let revision_claim = fs::read_to_string(d.join("revision-model-call")).unwrap();
    let pubs = publishes(&head_dir);
    let count_pub = |phase: &str, kind: &str| -> usize {
        pubs.iter()
            .filter(|p| p["phase"] == phase && p["kind"] == kind)
            .count()
    };
    let summary = json!({
        "create_model_invocation_marker": create_claim.parse::<u32>().unwrap(),
        "create_model_calls": create_calls,
        "create_corrections": create_calls - 1,
        "create_builds": 1,
        "create_candidates": count_rows(&install, "candidates", "create"),
        "create_activations": count_rows(&install, "activations", "create"),
        "revision_model_callbacks": revision_claim.parse::<u32>().unwrap(),
        "revision_model_calls": revision_calls,
        "revision_corrections": revision_calls - 1,
        "revision_builds": 1,
        "revision_candidates": count_rows(&install, "candidates", REQ),
        "revision_activations": count_rows(&install, "activations", REQ),
        "revision_three_builds": 1,
        "revision_three_candidates": count_rows(&install, "candidates", REQ3),
        "revision_three_activations": count_rows(&install, "activations", REQ3),
        "failed_real_builds": 1,
        "successful_nsh_builds": 3,
        "approval_records": 2,
        "head_publishes_provision": count_pub("approved", "approved"),
        "head_publishes_pending": count_pub("activation_pending", "pending"),
        "head_publishes_confirmed": count_pub("confirmed", "confirm"),
        "head_pointer_version": head_pointer(&head_dir).0,
        "trust_floor": trust_floor(&install, &public),
        "current_build": current_build(&install),
        "legacy_pending_retained": count_rows(&install, "requests", LEGACY),
        "legacy_pending_second_retained": count_rows(&install, "requests", LEGACY2),
        "revision_three_status": request_status(&install, REQ3),
        "title": title,
        "final_inputs": failed_inputs,
        "build1_sha256": h1,
        "build2_sha256": h2,
        "build3_sha256": h3,
        "root_sha256": digest(&fs::read(d.join("root.pub")).unwrap()),
        "first_create_gap": gap_result,
    });
    fs::write(d.join("summary.json"), serde_json::to_vec_pretty(&summary).unwrap()).unwrap();
    println!("FLOW_SUMMARY {summary}");
}
