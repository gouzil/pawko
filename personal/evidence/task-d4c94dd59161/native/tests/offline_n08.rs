//! Offline synthetic installation; build availability is controlled by the driver.
use super::*;
use pawko_personal_shared::conversation::BaseVersion;
use pawko_personal_shared::recovery::StartupOutcome;
use pawko_personal_trust::verify;
use std::os::unix::fs::PermissionsExt;
const TITLE: &str = "家庭旅行本地标题";
const REV: &str = "offline-revision";
fn interrupted_mode() -> bool {
    env::var("PAWKO_N08_INTERRUPTED").as_deref() == Ok("1")
}
fn model_mode() -> bool {
    env::var("PAWKO_N08_MODEL").as_deref() == Ok("1")
}
fn revision_prompt() -> &'static str {
    if model_mode() {
        "保留原分账成员、总额、默认权重和现有输入，新增一个滑杆，用户操作时将所有成员的权重设置为相同数值。"
    } else {
        "增加快速调节交互"
    }
}
fn ticket(h: &mut ExclusiveHost, action: &str) -> Ticket {
    issue(h, GOOD, "good", action)
}
fn task(h: &mut ExclusiveHost, action: &str) -> Ticket {
    h.execute(|s| {
        let mut sc = scope(GOOD, "offline-task", action);
        sc.task = REV.into();
        s.grant(sc.clone())?;
        s.authorize(sc)
    })
    .unwrap()
}
fn context(job: &Path) -> (nsh_package::PublicKey, Option<Value>) {
    (
        nsh_package::PublicKey::from_base64(
            fs::read_to_string(job.join("root.pub")).unwrap().trim(),
        )
        .unwrap(),
        Some(serde_json::from_slice(&fs::read(job.join("capabilities.json")).unwrap()).unwrap()),
    )
}
fn host(job: &Path) -> ExclusiveHost {
    let mut h = ExclusiveHost::acquire(&job.join("install"), "alice", "isolated").unwrap();
    assert!(h.execute(|_| Ok(())).is_err());
    h.recover().unwrap();
    h
}
fn source(job: &Path, n: usize) -> String {
    fs::read_to_string(job.join(format!("source-{n}.js"))).unwrap()
}
fn start(job: &Path, mut h: ExclusiveHost, number: usize) -> (Headless, Arc<Mutex<Shared>>) {
    let (root, approved) = context(job);
    let td = job.join("install/trust");
    let t = TrustInput {
        directory: &td,
        root: &root,
        approved: &approved,
        runtime: "0.11.1",
    };
    let package = fs::read(job.join(format!("v{number}.nshpkg"))).unwrap();
    let open = ticket(&mut h, "version.open");
    let bytes = h
        .execute(|s| s.reopen_version(&open, GOOD, &digest(&package), &t))
        .unwrap()
        .unwrap();
    assert_eq!(bytes, package);
    let mut tr = open_store(&td, StoreAccess::Existing).unwrap();
    tr.add_root(root.clone());
    let verified = verify(
        &tr,
        &bytes,
        "",
        GOOD,
        &HostProfile::new("0.11.1"),
        &approved,
    )
    .unwrap();
    assert_eq!(verified.source, source(job, number));
    let st = ticket(&mut h, "version.start");
    let op = ticket(&mut h, "version.open");
    let prepared = h
        .execute(|s| {
            s.begin_start(
                &st,
                &op,
                GOOD,
                &digest(&package),
                &format!("n08-{number}-{}", std::process::id()),
                &t,
            )
        })
        .unwrap();
    let good = issue_view(&mut h, GOOD, "good");
    let bad = issue_view(&mut h, BAD, "bad");
    let queue = ticket(&mut h, "draft.enqueue");
    let shared = Arc::new(Mutex::new(Shared {
        h,
        good,
        bad,
        queue,
    }));
    let mut cfg = EngineConfig::new(bundle(
        &verified.source,
        &approved.as_ref().unwrap().to_string(),
    ));
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.host = channel(shared.clone(), true, Arc::new(Mutex::new(None)), None);
    let mut page = Headless::start(cfg).unwrap();
    page.wait_for("Ready").unwrap();
    shared
        .lock()
        .unwrap()
        .h
        .execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
        .unwrap();
    (page, shared)
}
#[test]
#[ignore = "requires offline N08 fixtures"]
fn n08_offline_phase() {
    let path = env::var("PAWKO_N08_DIR").unwrap();
    let job = Path::new(&path);
    let phase = env::var("PAWKO_N08_PHASE").unwrap();
    let install = job.join("install");
    if phase == "seed" {
        fs::create_dir(&install).unwrap();
        drop(Service::initialize(&install.join("state.sqlite"), "alice", "isolated").unwrap());
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(install.join("authority.lock"))
            .unwrap();
        let root = SecretKey::generate().unwrap();
        let release = SecretKey::generate().unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let cert = certify(
            &root,
            &release.public(),
            &[GOOD.into(), "com.example.n08.bootstrap".into()],
            now - 60,
            now + 3600,
        );
        let cap: Value =
            serde_json::from_slice(&fs::read(job.join("capabilities.json")).unwrap()).unwrap();
        let s1 = fs::read_to_string(job.join("bundle-1.js")).unwrap();
        assert_eq!(
            digest(s1.as_bytes()),
            "6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9"
        );
        if model_mode() {
            for (name, value) in [
                ("root.secret", root.to_base64()),
                ("release.secret", release.to_base64()),
            ] {
                let path = job.join(name);
                fs::write(&path, value).unwrap();
                fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
            }
        }
        let s2 = if model_mode() {
            String::new()
        } else {
            let s2 = fs::read_to_string(job.join("bundle-2.js")).unwrap();
            assert_eq!(
                digest(s2.as_bytes()),
                "4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc"
            );
            let needle = "return __nsh_hv0;";
            assert_eq!(s2.matches(needle).count(), 1);
            let extra = r#"insert(__nsh_hv0, component(Slider, { get accessibilityLabel() { return "Quick adjust"; }, get value() { return weights()[0]; }, min: 1, max: 10, step: 1, get disabled() { return !ready(); }, onChange: ({value}) => updateWeight(0,value), trackClass: "h-8 justify-center px-[10px]", indicatorClass: "h-2 rounded-full", thumbStyle: {width: 20, height: 20, backgroundColor: "gray"}, style: {width: 280, height: 32} }), __nsh_hv4); return __nsh_hv0;"#;
            s2.replacen(needle, extra, 1)
        };
        for (i, src) in [(1, &s1), (2, &s2)] {
            if model_mode() && i == 2 {
                continue;
            }
            fs::write(job.join(format!("source-{i}.js")), src).unwrap();
            let contents = Contents::new(
                App {
                    id: GOOD.into(),
                    name: "Synthetic N08".into(),
                    version: i.to_string(),
                    build: i as u64,
                },
                src,
            )
            .capabilities(cap.clone());
            let pkg = build(&contents, &release, &cert).unwrap();
            fs::write(job.join(format!("v{i}.nshpkg")), pkg).unwrap();
        }
        fs::write(
            job.join("v1.sha256"),
            digest(&fs::read(job.join("v1.nshpkg")).unwrap()),
        )
        .unwrap();
        fs::write(job.join("root.pub"), root.public().to_base64()).unwrap();
        let mut tr = open_store(
            &install.join("trust"),
            StoreAccess::AuthorizedFirstInitialization,
        )
        .unwrap();
        tr.add_root(root.public());
        let bootstrap = build(
            &Contents::new(
                App {
                    id: "com.example.n08.bootstrap".into(),
                    name: "bootstrap".into(),
                    version: "1".into(),
                    build: 1,
                },
                "seed",
            ),
            &release,
            &cert,
        )
        .unwrap();
        accept(
            &mut tr,
            &bootstrap,
            "",
            "com.example.n08.bootstrap",
            &HostProfile::new("0.11.1"),
            &None,
        )
        .unwrap();
        drop(tr);
        let approved = Some(cap);
        let td = install.join("trust");
        let public = root.public();
        let t = TrustInput {
            directory: &td,
            root: &public,
            approved: &approved,
            runtime: "0.11.1",
        };
        let mut h = host(job);
        let input = json!({"total":30000,"ids":["adult1","adult2","child"],"weights":[5,6,7]});
        let w = ticket(&mut h, "draft.write");
        h.execute(|s| s.save_draft(&w, GOOD, "original", "synthetic", &input.to_string()))
            .unwrap();
        let q = ticket(&mut h, "draft.enqueue");
        h.execute(|s| s.enqueue(&q, GOOD, "initial").map(|_| ()))
            .unwrap();
        let p = ticket(&mut h, "version.preview");
        let e = ticket(&mut h, "version.enable");
        let one = fs::read(job.join("v1.nshpkg")).unwrap();
        let hash = digest(&one);
        h.execute(|s| s.preview_candidate(&p, GOOD, "initial", &one, &hash, &t))
            .unwrap();
        h.execute(|s| s.prepare_recovery(&e, GOOD, "initial", &hash, &t))
            .unwrap();
        assert!(
            h.execute(|s| s.resume_recovery(&e, GOOD, "initial", &hash, &t))
                .unwrap()
        );
        println!(
            "N08 seed verified and approved build 1; model_mode={}",
            model_mode()
        );
        return;
    }
    let (root, approved) = context(job);
    let td = install.join("trust");
    let t = TrustInput {
        directory: &td,
        root: &root,
        approved: &approved,
        runtime: "0.11.1",
    };
    let mut h = host(job);
    let one = fs::read(job.join("v1.nshpkg")).unwrap();
    let one_hash = digest(&one);
    assert_eq!(one_hash, fs::read_to_string(job.join("v1.sha256")).unwrap());
    if phase == "rename" {
        let (mut page, shared) = start(job, h, 1);
        {
            let mut g = shared.lock().unwrap();
            let Shared { h, good, .. } = &mut *g;
            let before = h
                .execute(|s| s.open_draft(&good.read, GOOD))
                .unwrap()
                .unwrap();
            assert!(
                h.execute(|s| Ok(s.rename_draft(&good.write, GOOD, "  ")))
                    .unwrap()
                    .is_err()
            );
            h.execute(|s| s.rename_draft(&good.write, GOOD, TITLE))
                .unwrap();
            let after = h
                .execute(|s| s.open_draft(&good.read, GOOD))
                .unwrap()
                .unwrap();
            assert_eq!(after.0, TITLE);
            assert_eq!((&after.1, &after.2), (&before.1, &before.2));
        }
        page.drag(
            "label:成人A weight",
            Point::new(Points(30.), Points(0.)),
            DragOptions::default(),
        )
        .unwrap();
        page.wait_for("Ready").unwrap();
        let mut g = shared.lock().unwrap();
        let Shared { h, good, .. } = &mut *g;
        let saved = h
            .execute(|s| s.open_draft(&good.read, GOOD))
            .unwrap()
            .unwrap();
        assert_eq!(saved.0, TITLE);
        fs::write(job.join("expected-input.json"), &saved.2).unwrap();
        h.execute(|s| s.revoke(&scope(GOOD, "good", "draft.write")))
            .unwrap();
        assert!(
            h.execute(|s| Ok(s.rename_draft(&good.write, GOOD, "denied")))
                .unwrap()
                .is_err()
        );
        let stored: String = rusqlite::Connection::open(install.join("state.sqlite"))
            .unwrap()
            .query_row("SELECT title FROM drafts WHERE app=?1", [GOOD], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(stored, TITLE);
        assert_eq!(digest(&fs::read(job.join("v1.nshpkg")).unwrap()), one_hash);
        println!(
            "N08 offline local title persisted through real page callback; cached package unchanged"
        );
        return;
    }
    if phase == "queue" {
        let (_page, shared) = start(job, h, 1);
        let mut g = shared.lock().unwrap();
        let Shared { h, good, .. } = &mut *g;
        let saved = h
            .execute(|s| s.open_draft(&good.read, GOOD))
            .unwrap()
            .unwrap();
        assert_eq!(saved.0, TITLE);
        assert_eq!(
            saved.2,
            fs::read_to_string(job.join("expected-input.json")).unwrap()
        );
        let q = task(h, "conversation.queue");
        let v = task(h, "version.open");
        let r = Request {
            prompt: revision_prompt().into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: one_hash.clone(),
            }),
        };
        assert!(conversation::enqueue(h, &q, &v, GOOD, REV, &r, &t).unwrap());
        assert!(!conversation::enqueue(h, &q, &v, GOOD, REV, &r, &t).unwrap());
        if interrupted_mode() {
            rusqlite::Connection::open(install.join("state.sqlite")).unwrap().execute_batch("CREATE TABLE n08_audit(event TEXT NOT NULL); CREATE TRIGGER n08_claim AFTER UPDATE OF status ON requests WHEN NEW.request='offline-revision' AND OLD.status='chat_pending' AND NEW.status='chat_claimed' BEGIN INSERT INTO n08_audit VALUES ('claim'); END; CREATE TRIGGER n08_approval AFTER INSERT ON recovery_intents WHEN NEW.request='offline-revision' BEGIN INSERT INTO n08_audit VALUES ('approval'); END; CREATE TRIGGER n08_enable AFTER INSERT ON activations WHEN NEW.request='offline-revision' BEGIN INSERT INTO n08_audit VALUES ('enable'); END;").unwrap();
        }
        println!("N08 offline cached page reopened and revision pending, no build or claim");
        return;
    }
    if phase == "inspect" {
        let (_page, shared) = start(job, h, 1);
        let mut state = shared.lock().unwrap();
        let Shared { h, good, .. } = &mut *state;
        let saved = h
            .execute(|s| s.open_draft(&good.read, GOOD))
            .unwrap()
            .unwrap();
        assert_eq!(saved.0, TITLE);
        assert_eq!(
            saved.2,
            fs::read_to_string(job.join("expected-input.json")).unwrap()
        );
        let r = task(h, "conversation.read");
        let record = conversation::open(h, &r, GOOD, REV).unwrap().unwrap();
        assert_eq!(record.status, "chat_pending");
        assert_eq!(record.request.prompt, revision_prompt());
        let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();
        let n: i64 = db
            .query_row(
                "SELECT count(*) FROM activations WHERE app=?1 AND request=?2",
                [GOOD, REV],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
        println!(
            "N08 builder unavailable: cached page, renamed title, draft and pending request intact; no activation"
        );
        return;
    }
    if phase == "inspect-unknown" {
        assert!(interrupted_mode());
        let (_page, shared) = start(job, h, 1);
        let mut state = shared.lock().unwrap();
        let Shared { h, good, .. } = &mut *state;
        let saved = h
            .execute(|s| s.open_draft(&good.read, GOOD))
            .unwrap()
            .unwrap();
        assert_eq!(saved.0, TITLE);
        assert_eq!(
            saved.2,
            fs::read_to_string(job.join("expected-input.json")).unwrap()
        );
        let q = task(h, "conversation.queue");
        let v = task(h, "version.open");
        let g = task(h, "conversation.generate");
        let read = task(h, "conversation.read");
        let req = Request {
            prompt: revision_prompt().into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: one_hash.clone(),
            }),
        };
        assert!(!conversation::enqueue(h, &q, &v, GOOD, REV, &req, &t).unwrap());
        assert_eq!(
            conversation::open(h, &read, GOOD, REV)
                .unwrap()
                .unwrap()
                .status,
            "chat_claimed"
        );
        assert!(
            !conversation::claim(h, &g, &v, GOOD, REV, &t, |_| panic!(
                "unknown result redelivered"
            ))
            .unwrap()
        );
        let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();
        for table in ["candidates", "activations"] {
            let n: i64 = db
                .query_row(
                    &format!("SELECT count(*) FROM {table} WHERE app=?1 AND request=?2"),
                    [GOOD, REV],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 0);
        }
        let claims: i64 = db
            .query_row(
                "SELECT count(*) FROM n08_audit WHERE event='claim'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(claims, 1);
        let decisions: i64 = db
            .query_row(
                "SELECT count(*) FROM n08_audit WHERE event IN ('approval','enable')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(decisions, 0);
        println!(
            "UNKNOWN_INSPECT pid={} old page title/input valid; retry not delivered; claim=1 approval=0 activation=0",
            std::process::id()
        );
        return;
    }
    if phase == "claim" {
        assert!(model_mode());
        let q = task(&mut h, "conversation.queue");
        let v = task(&mut h, "version.open");
        let g = task(&mut h, "conversation.generate");
        let request = Request {
            prompt: revision_prompt().into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: one_hash.clone(),
            }),
        };
        assert!(!conversation::enqueue(&mut h, &q, &v, GOOD, REV, &request, &t).unwrap());
        let mut delivered = 0;
        assert!(
            conversation::claim(&mut h, &g, &v, GOOD, REV, &t, |r| {
                delivered += 1;
                fs::write(
                    job.join("model-request.json"),
                    json!({"prompt":r.prompt,"base":{"build":1,"sha256":one_hash}}).to_string(),
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })
            .unwrap()
        );
        assert_eq!(delivered, 1);
        if interrupted_mode() {
            fs::write(job.join("claim.pid"), std::process::id().to_string()).unwrap();
        }
        assert!(
            !conversation::claim(&mut h, &g, &v, GOOD, REV, &t, |_| panic!(
                "duplicate model claim"
            ))
            .unwrap()
        );
        println!(
            "MODEL_REVISION claimed once pid={} after builder recovery",
            std::process::id()
        );
        return;
    }
    if phase == "sign" {
        assert!(model_mode());
        if interrupted_mode() {
            assert!(
                job.join("reconciled.json").is_file(),
                "unknown result requires reconciliation"
            );
            assert_eq!(
                fs::read_to_string(job.join("synthetic-approval"))
                    .ok()
                    .as_deref(),
                Some("approved-after-reconciliation"),
                "unknown result requires explicit reconciliation and approval"
            );
        }
        let record: Value =
            serde_json::from_slice(&fs::read(job.join("model.json")).unwrap()).unwrap();
        assert_eq!(record["accepted"], true);
        assert_eq!(record["interaction"]["kind"], "equal_weight_slider");
        let s2 = fs::read_to_string(job.join("built/build/bundle.js")).unwrap();
        let cap: Value =
            serde_json::from_slice(&fs::read(job.join("built/build/capabilities.json")).unwrap())
                .unwrap();
        assert_eq!(Some(cap.clone()), approved);
        let rootkey =
            SecretKey::from_base64(fs::read_to_string(job.join("root.secret")).unwrap().trim())
                .unwrap();
        let release = SecretKey::from_base64(
            fs::read_to_string(job.join("release.secret"))
                .unwrap()
                .trim(),
        )
        .unwrap();
        assert_eq!(rootkey.public(), root);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let cert = certify(
            &rootkey,
            &release.public(),
            &[GOOD.into()],
            now - 60,
            now + 3600,
        );
        let contents = Contents::new(
            App {
                id: GOOD.into(),
                name: "Synthetic N08 model revision".into(),
                version: "2".into(),
                build: 2,
            },
            &s2,
        )
        .capabilities(cap);
        let pkg = build(&contents, &release, &cert).unwrap();
        let mut tr = open_store(&td, StoreAccess::Existing).unwrap();
        tr.add_root(root.clone());
        let checked = verify(&tr, &pkg, "", GOOD, &HostProfile::new("0.11.1"), &approved).unwrap();
        assert_eq!(checked.source, s2);
        fs::write(job.join("source-2.js"), s2).unwrap();
        fs::write(job.join("v2.nshpkg"), &pkg).unwrap();
        println!(
            "MODEL_REVISION signed and independently verified generated candidate sha256={}",
            digest(&pkg)
        );
        return;
    }
    if phase == "failure" {
        let v = task(&mut h, "version.open");
        assert_eq!(
            h.execute(|s| s.reopen_version(&v, GOOD, &one_hash, &t))
                .unwrap()
                .unwrap(),
            one
        );
        let read = ticket(&mut h, "draft.read");
        let saved = h.execute(|s| s.open_draft(&read, GOOD)).unwrap().unwrap();
        assert_eq!(saved.0, TITLE);
        assert_eq!(
            saved.2,
            fs::read_to_string(job.join("expected-input.json")).unwrap()
        );
        let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();
        let n: i64 = db
            .query_row(
                "SELECT count(*) FROM activations WHERE app=?1 AND request=?2",
                [GOOD, REV],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
        println!(
            "MODEL_REVISION failure retained old verified package title and input; no activation"
        );
        return;
    }
    if phase == "resume" {
        let q = task(&mut h, "conversation.queue");
        let v = task(&mut h, "version.open");
        let g = task(&mut h, "conversation.generate");
        let r = Request {
            prompt: revision_prompt().into(),
            base: Some(BaseVersion {
                build: 1,
                package_sha256: one_hash.clone(),
            }),
        };
        assert!(!conversation::enqueue(&mut h, &q, &v, GOOD, REV, &r, &t).unwrap());
        if !model_mode() {
            let mut delivered = 0;
            assert!(
                conversation::claim(&mut h, &g, &v, GOOD, REV, &t, |_| {
                    delivered += 1;
                    Ok(())
                })
                .unwrap()
            );
            assert_eq!(delivered, 1);
        }
        assert!(
            !conversation::claim(&mut h, &g, &v, GOOD, REV, &t, |_| panic!("duplicate claim"))
                .unwrap()
        );
        let two = fs::read(job.join("v2.nshpkg")).unwrap();
        let hash = digest(&two);
        let p = ticket(&mut h, "version.preview");
        let e = ticket(&mut h, "version.enable");
        h.execute(|s| s.preview_candidate(&p, GOOD, REV, &two, &hash, &t))
            .unwrap();
        assert_eq!(
            h.execute(|s| s.reopen_version(&v, GOOD, &one_hash, &t))
                .unwrap()
                .unwrap(),
            one
        );
        // The test grants explicit approval at this point.
        h.execute(|s| s.prepare_recovery(&e, GOOD, REV, &hash, &t))
            .unwrap();
        assert!(
            h.execute(|s| s.resume_recovery(&e, GOOD, REV, &hash, &t))
                .unwrap()
        );
        assert!(
            !h.execute(|s| s.resume_recovery(&e, GOOD, REV, &hash, &t))
                .unwrap()
        );
        if interrupted_mode() {
            fs::write(job.join("enable.pid"), std::process::id().to_string()).unwrap();
        }
        println!(
            "N08 pid={} verified candidate enabled once after separate test approval",
            std::process::id()
        );
        return;
    }
    if phase == "late" {
        assert!(interrupted_mode());
        let two = fs::read(job.join("v2.nshpkg")).unwrap();
        let hash = digest(&two);
        let p = ticket(&mut h, "version.preview");
        let e = ticket(&mut h, "version.enable");
        h.execute(|s| s.preview_candidate(&p, GOOD, REV, &two, &hash, &t))
            .unwrap();
        h.execute(|s| s.prepare_recovery(&e, GOOD, REV, &hash, &t))
            .unwrap();
        assert!(
            !h.execute(|s| s.resume_recovery(&e, GOOD, REV, &hash, &t))
                .unwrap()
        );
        let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();
        for event in ["claim", "approval", "enable"] {
            let n: i64 = db
                .query_row(
                    "SELECT count(*) FROM n08_audit WHERE event=?1",
                    [event],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "event {event}");
        }
        assert_eq!(fs::read_to_string(job.join("builder-count")).unwrap(), "1");
        assert_eq!(digest(&fs::read(job.join("v1.nshpkg")).unwrap()), one_hash);
        println!(
            "LATE_RESULT pid={} duplicate candidate accepted idempotently; build=1 claim=1 approval=1 enable=1",
            std::process::id()
        );
        return;
    }
    assert_eq!(phase, "final");
    let q = task(&mut h, "conversation.queue");
    let v = task(&mut h, "version.open");
    let g = task(&mut h, "conversation.generate");
    let r = Request {
        prompt: revision_prompt().into(),
        base: Some(BaseVersion {
            build: 1,
            package_sha256: one_hash.clone(),
        }),
    };
    assert!(!conversation::enqueue(&mut h, &q, &v, GOOD, REV, &r, &t).unwrap());
    assert!(
        !conversation::claim(&mut h, &g, &v, GOOD, REV, &t, |_| panic!("replayed claim")).unwrap()
    );
    let two = fs::read(job.join("v2.nshpkg")).unwrap();
    let e = ticket(&mut h, "version.enable");
    assert!(
        !h.execute(|s| s.resume_recovery(&e, GOOD, REV, &digest(&two), &t))
            .unwrap()
    );
    let (mut page, shared) = start(job, h, 2);
    {
        let mut g = shared.lock().unwrap();
        let Shared { h, good, .. } = &mut *g;
        let saved = h
            .execute(|s| s.open_draft(&good.read, GOOD))
            .unwrap()
            .unwrap();
        assert_eq!(saved.0, TITLE);
        assert_eq!(
            saved.2,
            fs::read_to_string(job.join("expected-input.json")).unwrap()
        );
    }
    page.drag(
        if model_mode() {
            "label:Equal weights"
        } else {
            "label:Quick adjust"
        },
        Point::new(Points(30.), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    page.wait_for("Ready").unwrap();
    {
        let mut g = shared.lock().unwrap();
        let Shared { h, good, .. } = &mut *g;
        let saved = h
            .execute(|s| s.open_draft(&good.read, GOOD))
            .unwrap()
            .unwrap();
        assert_eq!(saved.0, TITLE);
        assert_ne!(
            saved.2,
            fs::read_to_string(job.join("expected-input.json")).unwrap()
        );
        if model_mode() {
            let value: Value = serde_json::from_str(&saved.2).unwrap();
            assert_eq!(value["weights"][0], value["weights"][1]);
            assert_eq!(value["weights"][1], value["weights"][2]);
        }
    }
    let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM activations WHERE app=?1 AND request=?2",
            [GOOD, REV],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(digest(&fs::read(job.join("v1.nshpkg")).unwrap()), one_hash);
    println!(
        "N08 final cached old package unchanged, title/input preserved, added interaction works, activation once"
    );
}
