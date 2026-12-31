//! Isolated Android caller of the fixed personal activation experiment.
use super::*;
use nsh_package::{HostProfile, PublicKey, SecretKey};
use pawko_personal_shared::{
    conversation::{self, BaseVersion, Request},
    experimental_activation::{
        ApprovalPublication, DOMAIN, UpgradeAuthority, confirm_handoff_experimental,
        handoff_experimental, inspect_handoff_readonly, stage_first_experimental,
    },
};
use pawko_personal_trust::verify;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::Path};

#[cfg(feature = "first-recovery")]
#[path = "first_recovery.rs"]
mod recovery_probe;

const USER: &str = "synthetic";
const DEVICE: &str = "device";
pub(super) const PAGE: &str = "main-conversation";
const BASE_REQ: &str = "base";
pub(super) const REQ: &str = "offline-revision";

include!("first_adapter.rs");
mod receipt {
    include!("first_receipt.rs");
}

fn revision(package: &str) -> Request {
    Request {
        prompt: REVISE.into(),
        base: Some(BaseVersion {
            build: 1,
            package_sha256: package.into(),
        }),
    }
}

fn db(base: &Path) -> Connection {
    Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap()
}

fn head(base: &Path, root: &PublicKey) -> HeadFiles {
    HeadFiles::new(
        base.join("test-head"),
        USER.into(),
        DEVICE.into(),
        installation_slot(base, root),
    )
}

#[cfg(feature = "protected-management")]
#[path = "first_management.rs"]
pub(super) mod management;

fn ticket(h: &mut ExclusiveHost, task: &str, action: &str) -> Ticket {
    let scope = Scope {
        page: PAGE.into(),
        task: task.into(),
        ..scope(action)
    };
    h.execute(|s| {
        s.grant(scope.clone())?;
        s.authorize(scope)
    })
    .unwrap()
}

pub(super) fn page_ticket(h: &mut ExclusiveHost, build: u64, action: &str) -> Ticket {
    ticket(h, if build == 1 { BASE_REQ } else { REQ }, action)
}

fn reopen_host(base: &Path) -> ExclusiveHost {
    let mut h = ExclusiveHost::acquire(base, USER, DEVICE).unwrap();
    h.recover().unwrap();
    h
}

fn audits(base: &Path) -> (i64, i64, i64, i64, i64) {
    db(base)
        .query_row(
            "SELECT (SELECT count(*) FROM requests), (SELECT count(*) FROM candidates),
                (SELECT count(*) FROM activations), (SELECT count(*) FROM startup_attempts),
                (SELECT count(*) FROM fixture_draft_writes)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap()
}

fn initialize(base: &Path, root: &PublicKey) {
    assert_eq!(hash(ROOT.as_bytes()), env!("PAWKO_FIXTURE_ROOT"));
    fs::create_dir(base).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(base.join("authority.lock"))
        .unwrap();
    drop(Service::initialize(&base.join("state.sqlite"), USER, DEVICE).unwrap());
    travel::draft_audit(base);
    let mut tr = open_store(
        &base.join("trust"),
        StoreAccess::AuthorizedFirstInitialization,
    )
    .unwrap();
    tr.add_root(root.clone());
    // Persist an empty test trust store using an installation-local initialization key.
    let bootstrap = SecretKey::generate().unwrap();
    tr.add_root(bootstrap.public());
    assert_eq!(
        tr.update_revocations(nsh_package::revoke(&bootstrap, 1, &[], &[]))
            .unwrap(),
        1
    );
    assert_eq!(tr.accepted_build(APP), None);
    let head = head(base, root);
    fs::create_dir(&head.dir).unwrap();
    head.write_record(
        &serde_json::to_vec(&json!({
            "domain":DOMAIN,"version":0,"phase":"initialized",
            "installation":head.install,"user":USER,"device":DEVICE,
        }))
        .unwrap(),
        0,
    )
    .unwrap();
    let trust_dir = base.join("trust");
    let input = TrustInput {
        directory: &trust_dir,
        root,
        approved: &approved(),
        runtime: "0.11.1",
    };
    let mut h = reopen_host(base);
    let open = ticket(&mut h, BASE_REQ, "version.open");
    assert_eq!(
        h.reopen_experimental(&open, APP, EXPECTED_PACKAGE, &input, &head)
            .unwrap(),
        None
    );
    assert_eq!(audits(base), (0, 0, 0, 0, 0));
    log::warn!(
        "N01_FIRST_INIT head=0 requests=0 candidates=0 activations=0 starts=0 writes=0 floor=none run={RUN_ID}"
    );
}

pub(super) fn open(context: &ComponentContext, base: PathBuf) -> MiniApp {
    let installed = base
        .exists()
        .then(|| {
            db(&base)
                .query_row(
                    "SELECT build FROM current_versions WHERE user=?1 AND app=?2",
                    [USER, APP],
                    |r| r.get::<_, u64>(0),
                )
                .optional()
                .unwrap()
        })
        .flatten();
    #[cfg(feature = "first-recovery")]
    let installed = installed.filter(|&build| !recovery_probe::blocks_open(&base, build));
    #[cfg(feature = "protected-hot")]
    let installed = installed.filter(|_| !hot_start_denied(&base));
    #[cfg(feature = "protected-management")]
    let installed = installed.filter(|_| !management::blocks_open(&base));
    if let Some(build) = installed {
        let (bundle, state) = prepare_open(context, &base, build, reopen_host(&base));
        return MiniApp::mount(context, bundle, state);
    }
    MiniApp::blank(context)
}

pub(super) fn prepare_open(
    context: &ComponentContext,
    base: &Path,
    build: u64,
    mut h: ExclusiveHost,
) -> (Bundle, Arc<Mutex<State>>) {
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    let trust_dir = base.join("trust");
    let input = TrustInput {
        directory: &trust_dir,
        root: &root,
        approved: &approved(),
        runtime: "0.11.1",
    };
    let head = head(base, &root);
    let (req, sha, expected) = match build {
        1 => (BASE_REQ, EXPECTED_PACKAGE, PACKAGE),
        2 => (REQ, offline::TWO_HASH, offline::TWO),
        _ => panic!("unexpected protected build"),
    };
    let opened = ticket(&mut h, req, "version.open");
    let start = ticket(&mut h, req, "version.start");
    let (_, _, activated, started, writes) = audits(base);
    assert_eq!(activated, build as i64);
    assert_eq!(
        h.reopen_experimental(&opened, APP, sha, &input, &head)
            .unwrap()
            .as_deref(),
        Some(expected)
    );
    let prepared = h
        .begin_start_experimental(
            &start,
            &opened,
            APP,
            sha,
            &format!("android-protected-{started}"),
            &input,
            &head,
        )
        .unwrap();
    assert_eq!(prepared.package, expected);
    log::warn!(
        "N01_PROTECTED_OPEN build={build} package={sha} activations={activated} starts_before={started} writes={writes} run={RUN_ID}"
    );
    offline::prepare_mount(context, h, start, prepared, trust_dir, build, "protected")
}

#[cfg(feature = "retained-protected")]
pub(super) fn retained_head(
    base: &Path,
    root: &PublicKey,
) -> Arc<dyn pawko_personal_shared::experimental_activation::ActivationHead + Send + Sync> {
    Arc::new(head(base, root))
}

#[cfg(feature = "retained-protected")]
pub(super) fn retained_anchor(base: &Path, root: &PublicKey) -> Value {
    let head = head(base, root);
    json!({
        "version": head.pointer().unwrap().0,
        "publishes": publishes(&head.dir).len(),
        "tree_sha256": hash(&serde_json::to_vec(&tree_hashes(&head.dir)).unwrap()),
    })
}

pub(super) fn control_uninstalled(context: &ComponentContext, action: &str) {
    let base = storage_dir(context);
    #[cfg(feature = "protected-hot")]
    if action == "status" && hot_state(&base).as_deref() == Some("current") {
        context.emit("caption", json!("分账页已停用，原草稿保留"));
        return;
    }
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    if action == "init" && !base.exists() {
        initialize(&base, &root);
        context.emit("caption", json!("信任已初始化 · 零已安装版本"));
        return;
    }
    if !base.exists() {
        return;
    }
    let head = head(&base, &root);
    let trust_dir = base.join("trust");
    let input = TrustInput {
        directory: &trust_dir,
        root: &root,
        approved: &approved(),
        runtime: "0.11.1",
    };
    #[cfg(feature = "first-recovery")]
    if let Some(notice) = recovery_probe::control(&base, action, &input, &head) {
        context.emit("caption", json!(notice));
        return;
    }
    let interrupt = cfg!(feature = "first-recovery") && action == "confirm-interrupt";
    let reviewed = (action == "confirm" || interrupt).then(|| {
        inspect_handoff_readonly(
            &base.join("state.sqlite"),
            USER,
            DEVICE,
            PAGE,
            APP,
            BASE_REQ,
            EXPECTED_PACKAGE,
            &input,
            &head,
        )
        .unwrap()
    });
    let mut h = reopen_host(&base);
    let queue = ticket(&mut h, BASE_REQ, "conversation.queue");
    let generate = ticket(&mut h, BASE_REQ, "conversation.generate");
    let open = ticket(&mut h, BASE_REQ, "version.open");
    let preview = ticket(&mut h, BASE_REQ, "version.preview");
    let enable = ticket(&mut h, BASE_REQ, "version.enable");
    let stage = |h: &mut ExclusiveHost| {
        let [queue, generate, open, preview, enable] = [
            "conversation.queue",
            "conversation.generate",
            "version.open",
            "version.preview",
            "version.enable",
        ]
        .map(|action| ticket(h, BASE_REQ, action));
        stage_first_experimental(
            h,
            &queue,
            &generate,
            &open,
            &preview,
            &enable,
            APP,
            BASE_REQ,
            PACKAGE,
            EXPECTED_PACKAGE,
            &input,
            &head,
        )
    };
    let deny_start = |h: &mut ExclusiveHost, attempt: &str| {
        // Expected denials close the old host authority. Probe under a fresh grant.
        h.recover().unwrap();
        let start = ticket(h, BASE_REQ, "version.start");
        let open = ticket(h, BASE_REQ, "version.open");
        assert_eq!(
            h.begin_start_experimental(
                &start,
                &open,
                APP,
                EXPECTED_PACKAGE,
                attempt,
                &input,
                &head
            )
            .err()
            .as_deref(),
            Some("no current version")
        );
    };
    let notice = match action {
        "claim" => {
            let request = Request {
                prompt: CREATE.into(),
                base: None,
            };
            assert!(
                conversation::enqueue(&mut h, &queue, &open, APP, BASE_REQ, &request, &input)
                    .unwrap()
            );
            assert!(
                !conversation::enqueue(&mut h, &queue, &open, APP, BASE_REQ, &request, &input)
                    .unwrap()
            );
            assert!(
                conversation::claim(&mut h, &generate, &open, APP, BASE_REQ, &input, |got| {
                    assert_eq!(got, &request);
                    assert_eq!(hash(PACKAGE), EXPECTED_PACKAGE);
                    Ok(())
                })
                .unwrap()
            );
            assert!(
                !conversation::claim(&mut h, &generate, &open, APP, BASE_REQ, &input, |_| panic!(
                    "duplicate dispatch"
                ))
                .unwrap()
            );
            let ordinary = h
                .execute(|s| {
                    s.preview_candidate(&preview, APP, BASE_REQ, PACKAGE, EXPECTED_PACKAGE, &input)
                })
                .unwrap_err();
            assert_eq!(ordinary, "conversation build authority unavailable");
            assert_eq!(audits(&base), (1, 0, 0, 0, 0));
            assert!(publishes(&head.dir).is_empty());
            h.recover().unwrap();
            assert_eq!(stage(&mut h).unwrap_err(), "first decision unavailable");
            assert_eq!(audits(&base), (1, 0, 0, 0, 0));
            assert!(publishes(&head.dir).is_empty());
            deny_start(&mut h, "without-approval");
            assert_eq!(audits(&base), (1, 0, 0, 0, 0));
            log::warn!(
                "N01_FIRST_CLAIM req={BASE_REQ} dispatch=1 repeat=0 ordinary_denied=1 no_approval_denied=1 starts=0 run={RUN_ID}"
            );
            "已关联构建 · 缺本机批准"
        }
        "approve" => {
            decision(&head, &db(&base), &input, PACKAGE, BASE_REQ, None, true);
            stage(&mut h).unwrap();
            let error = h
                .prepare_experimental(&enable, APP, BASE_REQ, EXPECTED_PACKAGE, &input, &head)
                .unwrap_err();
            assert_eq!(error, "upgrade publication unacknowledged");
            assert_eq!(audits(&base), (1, 1, 0, 0, 0));
            assert_eq!(publishes(&head.dir).len(), 1);
            deny_start(&mut h, "without-confirmation");
            assert_eq!(audits(&base), (1, 1, 0, 0, 0));
            log::warn!(
                "N01_FIRST_AWAIT_CONFIRM approvals=1 candidates=1 activations=0 starts=0 run={RUN_ID}"
            );
            "手机已模拟批准 · 尚未确认"
        }
        "confirm" | "confirm-interrupt" if action == "confirm" || interrupt => {
            let reviewed = reviewed.unwrap();
            assert_eq!(reviewed.publication, ApprovalPublication::Accepted);
            let confirm = ticket(&mut h, BASE_REQ, "version.confirm_first");
            confirm_handoff_experimental(
                &mut h, &confirm, &queue, &generate, &open, &preview, &enable, APP, BASE_REQ,
                &reviewed, &input, &head,
            )
            .unwrap();
            #[cfg(feature = "first-recovery")]
            if interrupt {
                recovery_probe::interrupt(&mut h, &preview, &enable, &base, &input, &head);
                context.emit("caption", json!("启用结果待核实"));
                return;
            }
            activate(
                &mut h,
                &preview,
                &enable,
                BASE_REQ,
                PACKAGE,
                EXPECTED_PACKAGE,
                &input,
                &head,
            );
            assert_eq!(audits(&base), (1, 1, 1, 0, 0));
            assert_eq!(publishes(&head.dir).len(), 3);
            log::warn!(
                "N01_FIRST_CONFIRMED approvals=1 confirmations=1 activations=1 repeat=0 starts=0 run={RUN_ID}"
            );
            "首版已确认并启用一次"
        }
        _ => return,
    };
    context.emit("caption", json!(notice));
}

#[cfg(feature = "protected-hot")]
pub(super) fn hot_snapshot(base: &Path) -> Value {
    let sql = db(base);
    let current: (u64, String, Vec<u8>) = sql
        .query_row(
            "SELECT build,request,package FROM current_versions WHERE user=?1 AND app=?2",
            [USER, APP],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        (current.0, current.1.as_str(), current.2.as_slice()),
        (2, REQ, offline::TWO)
    );
    let mut query = sql.prepare(
        "SELECT build,package_digest FROM experimental_activations WHERE user=?1 AND app=?2 ORDER BY build",
    ).unwrap();
    let activated: Vec<(u64, String)> = query
        .query_map([USER, APP], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        activated,
        [(1, EXPECTED_PACKAGE.into()), (2, offline::TWO_HASH.into())]
    );
    let (requests, candidates, changes, starts, writes) = audits(base);
    assert_eq!((requests, candidates, changes), (2, 2, 2));
    let (title, inputs): (String, String) = sql
        .query_row(
            "SELECT title,inputs FROM drafts WHERE user=?1 AND app=?2",
            [USER, APP],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let inputs: Value = serde_json::from_str(&inputs).unwrap();
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    let head = head(base, &root);
    assert_eq!(head.pointer().unwrap().0, 6);
    assert_eq!(publishes(&head.dir).len(), 6);
    json!({"title":title,"inputs":inputs,"writes":writes,"starts":starts,
           "current_build":current.0,"activated":activated,
           "head_sha256":hash(&serde_json::to_vec(&tree_hashes(&head.dir)).unwrap())})
}

#[cfg(feature = "protected-hot")]
fn hot_state(base: &Path) -> Option<String> {
    match fs::read_to_string(base.join("protected-hot-state")) {
        Ok(state) => Some(state),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => panic!("read protected hot state: {err}"),
    }
}

#[cfg(feature = "protected-hot")]
fn hot_start_denied(base: &Path) -> bool {
    let Some(target) = hot_state(base) else {
        return false;
    };
    let snapshot = hot_snapshot(base);
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    let trust_dir = base.join("trust");
    let input = TrustInput {
        directory: &trust_dir,
        root: &root,
        approved: &approved(),
        runtime: "0.11.1",
    };
    let trust = n06::trust_for_build(&input, 2);
    if target == "old" {
        assert!(matches!(
            trust.verify(PACKAGE, ""),
            Err(nsh_package::Error::Revoked(_))
        ));
        assert_eq!(trust.verify(offline::TWO, "").unwrap().app.build, 2);
        log::warn!(
            "N06_UPGRADE_COLD_OLD_REVOKED floor=2 current_build=2 snapshot={snapshot} run={RUN_ID}"
        );
        return false;
    }
    assert_eq!(target, "current");
    let stopped: Value =
        serde_json::from_slice(&fs::read(base.join("protected-hot-snapshot.json")).unwrap())
            .unwrap();
    assert_eq!(snapshot, stopped);
    let old = trust.verify(PACKAGE, "").unwrap_err();
    let current = trust.verify(offline::TWO, "").unwrap_err();
    assert!(matches!(old, nsh_package::Error::Rollback { .. }));
    assert!(matches!(current, nsh_package::Error::Revoked(_)));
    log::warn!("N06_UPGRADE_TRUST floor=2 old={old:?} current={current:?} run={RUN_ID}");
    let head = head(base, &root);
    let mut h = reopen_host(base);
    for (build, digest, expected) in [
        (2, offline::TWO_HASH, current.to_string()),
        (
            1,
            EXPECTED_PACKAGE,
            "current attestation mismatch".to_owned(),
        ),
    ] {
        let open = ticket(&mut h, REQ, "version.open");
        assert_eq!(
            h.reopen_experimental(&open, APP, digest, &input, &head)
                .unwrap_err(),
            expected
        );
        h.recover().unwrap();
        let open = ticket(&mut h, REQ, "version.open");
        let start = ticket(&mut h, REQ, "version.start");
        let error = h
            .begin_start_experimental(&start, &open, APP, digest, "hot-denied", &input, &head)
            .err()
            .unwrap();
        assert_eq!(error, expected);
        log::warn!(
            "N06_UPGRADE_START_DENIED requested_build={build} reason={error:?} run={RUN_ID}"
        );
        h.recover().unwrap();
    }
    assert_eq!(hot_snapshot(base), snapshot);
    log::warn!(
        "N06_UPGRADE_COLD_STOPPED startup_delta=0 draft_delta=0 current_build=2 snapshot={snapshot} run={RUN_ID}"
    );
    true
}

fn activate(
    h: &mut ExclusiveHost,
    preview: &Ticket,
    enable: &Ticket,
    req: &str,
    pkg: &[u8],
    hash: &str,
    input: &TrustInput,
    head: &HeadFiles,
) {
    h.preview_experimental(preview, APP, req, pkg, hash, input, head)
        .unwrap();
    h.prepare_experimental(enable, APP, req, hash, input, head)
        .unwrap();
    assert!(
        h.activate_experimental(enable, APP, req, hash, input, head)
            .unwrap()
    );
    assert!(
        !h.activate_experimental(enable, APP, req, hash, input, head)
            .unwrap()
    );
}

pub(super) fn control_installed(state: &mut State, action: &str) {
    if !state.active || !state.healthy || state.build != 1 {
        return;
    }
    let base = state.trust_dir.parent().unwrap();
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    let input = TrustInput {
        directory: &state.trust_dir,
        root: &root,
        approved: &approved(),
        runtime: "0.11.1",
    };
    let head = head(base, &root);
    let (_, _, _, started, writes) = audits(base);
    let h = &mut state.h;
    let preview = ticket(h, REQ, "version.preview");
    let enable = ticket(h, REQ, "version.enable");
    let notice = match action {
        "revise" | "revise-interrupt" if action == "revise" || cfg!(feature = "first-recovery") => {
            let interrupt = action == "revise-interrupt";
            decision(
                &head,
                &db(base),
                &input,
                offline::TWO,
                REQ,
                Some(PACKAGE),
                true,
            );
            let queue = ticket(h, REQ, "conversation.queue");
            let generate = ticket(h, REQ, "conversation.generate");
            let open = ticket(h, BASE_REQ, "version.open");
            if interrupt {
                fs::write(head.dir.join("fault-other"), "unknown-write").unwrap();
            }
            let result = handoff_experimental(
                h,
                &queue,
                &generate,
                &open,
                &preview,
                &enable,
                APP,
                REQ,
                &revision(EXPECTED_PACKAGE),
                offline::TWO,
                offline::TWO_HASH,
                &input,
                &head,
            );
            #[cfg(feature = "first-recovery")]
            if interrupt {
                assert_eq!(result.unwrap_err(), "activation head outcome unknown");
                state.active = false;
                recovery_probe::upgrade_audit(base, &input, &head, "approval_reply_lost", 1, 0);
                state.outer.emit("caption", json!("改版批准待核实"));
                return;
            }
            result.unwrap();
            assert_eq!(audits(base), (2, 2, 1, started, writes));
            assert_eq!(publishes(&head.dir).len(), 4);
            log::warn!(
                "N01_PROTECTED_REVISION approvals=2 activations=1 writes={writes} run={RUN_ID}"
            );
            "改版已模拟批准 · 未启用"
        }
        "enable" => {
            activate(
                h,
                &preview,
                &enable,
                REQ,
                offline::TWO,
                offline::TWO_HASH,
                &input,
                &head,
            );
            state.active = false;
            assert_eq!(audits(base), (2, 2, 2, started, writes));
            assert_eq!(publishes(&head.dir).len(), 6);
            log::warn!(
                "N01_PROTECTED_ENABLED approvals=2 activations=2 repeat=0 writes={writes} run={RUN_ID}"
            );
            "新版已启用一次"
        }
        #[cfg(feature = "first-recovery")]
        "enable-interrupt" => {
            recovery_probe::interrupt_activation(h, &preview, &enable, REQ, &input, &head);
            state.active = false;
            recovery_probe::upgrade_audit(base, &input, &head, "activation_reply_lost", 2, 1);
            "改版启用结果待核实"
        }
        _ => return,
    };
    state.outer.emit("caption", json!(notice));
}
