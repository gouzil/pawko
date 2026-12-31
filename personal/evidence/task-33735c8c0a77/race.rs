use super::*;
use pawko_personal_shared::experimental_activation::{
    ApprovalPublication, RecoveryOutcome, inspect_handoff_readonly,
};
use std::time::{Duration, Instant};

fn wall_ns() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn event(dir: &Path, label: &str) -> Result<(), String> {
    let stamp = wall_ns();
    fs::write(dir.join(label), stamp.to_string()).map_err(|e| e.to_string())?;
    println!(
        "RACE_EVENT phase={} event={label} pid={} wall_ns={stamp}",
        dir.file_name().unwrap().to_string_lossy(),
        std::process::id()
    );
    Ok(())
}

fn wait_for(dir: &Path, names: &[&str]) -> Result<(), String> {
    let start = Instant::now();
    while !names.iter().all(|name| dir.join(name).is_file()) {
        if start.elapsed() >= Duration::from_secs(12) {
            return Err(format!("synchronization timeout: {names:?}"));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

fn context() -> Option<(PathBuf, String, String)> {
    Some((
        PathBuf::from(env::var_os("PAWKO_RACE_DIR")?),
        env::var("PAWKO_RACE_LANE").ok()?,
        env::var("PAWKO_RACE_KIND").ok()?,
    ))
}

// Runs inside the real inspection call, after its shared installation lock.
pub(super) fn inside_receipt() -> Result<(), String> {
    if let Some((dir, lane, kind)) = context() {
        if kind.starts_with("approval-") {
            event(&dir, &format!("inside-{lane}"))?;
            wait_for(&dir, &["inside-a", "inside-b"])?;
            if kind == "approval-missing" {
                return Err("approval receipt unavailable".into());
            }
        }
    }
    Ok(())
}

// Runs at the adapter boundary during the existing recovery transaction.
pub(super) fn inside_confirmation() -> Result<(), String> {
    if let Some((dir, lane, kind)) = context() {
        if kind == "recover-pending" {
            event(&dir, &format!("inside-{lane}"))?;
            wait_for(&dir, &["busy"])?;
        }
    }
    Ok(())
}

pub(super) fn child() {
    let (dir, lane, kind) = context().unwrap();
    let job = job_path();
    let public = job.join("public");
    let root = PublicKey::from_base64(fs::read_to_string(public.join("root.pub")).unwrap().trim())
        .unwrap();
    let caps =
        Some(serde_json::from_slice(&fs::read(public.join("capabilities.json")).unwrap()).unwrap());
    let package = fs::read(public.join("v1.nshpkg")).unwrap();
    let digest = hash(&package);
    let install = PathBuf::from(env::var_os("PAWKO_ACT_DIR").unwrap());
    let trust = TrustInput {
        directory: &install.join("trust"),
        root: &root,
        approved: &caps,
        runtime: "0.11.1",
    };
    let head = HeadFiles::new(
        PathBuf::from(env::var_os("PAWKO_ACT_HEAD").unwrap()),
        USER.into(),
        DEVICE.into(),
        installation_slot(&install, &root),
    );
    event(&dir, &format!("ready-{lane}")).unwrap();
    wait_for(&dir, &["release"]).unwrap();
    let start = Instant::now();
    event(&dir, &format!("enter-{lane}")).unwrap();
    match kind.as_str() {
        "approval-missing" | "approval-accepted" => {
            let result = inspect_handoff_readonly(
                &install.join("state.sqlite"),
                USER,
                DEVICE,
                PAGE,
                APP,
                BASE_REQ,
                &digest,
                &trust,
                &head,
            );
            if kind == "approval-missing" {
                assert_eq!(result.unwrap_err(), "approval receipt unavailable");
                println!(
                    "RACE_RESULT phase={kind} lane={lane} pid={} Err(approval receipt unavailable)",
                    std::process::id()
                );
            } else {
                let receipt = result.unwrap();
                assert_eq!(receipt.publication, ApprovalPublication::Accepted);
                assert_eq!(receipt.version, 1);
                assert_eq!(receipt.package_digest, digest);
                println!(
                    "RACE_RESULT phase={kind} lane={lane} pid={} Ok({receipt:?})",
                    std::process::id()
                );
            }
        }
        "recover-pending" => match ExclusiveHost::acquire(&install, USER, DEVICE) {
            Ok(mut host) => {
                event(&dir, &format!("owner-{lane}")).unwrap();
                host.recover().unwrap();
                let enable = issue(&mut host, "version.enable", PAGE, BASE_REQ);
                let result = host
                    .recover_experimental(&enable, APP, BASE_REQ, &digest, &trust, &head)
                    .unwrap();
                assert!(matches!(
                    result,
                    RecoveryOutcome::PendingConfirmed {
                        version: 3,
                        build: 1,
                        changed: true,
                        ..
                    }
                ));
                println!(
                    "RACE_RESULT phase={kind} lane={lane} pid={} Ok({result:?})",
                    std::process::id()
                );
                event(&dir, &format!("return-{lane}")).unwrap();
                drop(host);
                return;
            }
            Err(error) => {
                assert_eq!(error, "installation already owned");
                println!(
                    "RACE_RESULT phase={kind} lane={lane} pid={} Err({error})",
                    std::process::id()
                );
                event(&dir, "busy").unwrap();
            }
        },
        _ => panic!("unexpected race kind {kind}"),
    }
    println!(
        "RACE_ELAPSED phase={kind} lane={lane} us={}",
        start.elapsed().as_micros()
    );
    event(&dir, &format!("return-{lane}")).unwrap();
}

fn pair(sc: &Scenario, kind: &str) -> String {
    let dir = job_path().join(kind);
    fs::create_dir(&dir).unwrap();
    let children = ["a", "b"].map(|lane| {
        Command::new("/usr/bin/sandbox-exec")
            .args(["-f", &env::var("PAWKO_LIVE_PAGE_SANDBOX").unwrap()])
            .arg(env::current_exe().unwrap())
            .args(["--exact", "activation_transaction", "--nocapture"])
            .env("HOME", "/nonexistent")
            .env("PATH", "/usr/bin:/bin")
            .env("PAWKO_ACT_CHILD", "race-worker")
            .env("PAWKO_RACE_DIR", &dir)
            .env("PAWKO_RACE_LANE", lane)
            .env("PAWKO_RACE_KIND", kind)
            .envs(sc.envs())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    });
    assert_ne!(children[0].id(), children[1].id());
    let ready = wait_for(&dir, &["ready-a", "ready-b"]).and_then(|()| event(&dir, "release"));
    let mut combined = String::new();
    let mut success = true;
    for child in children {
        let out = child.wait_with_output().unwrap();
        success &= out.status.success();
        combined.push_str(&output_text(&out));
    }
    print!("{combined}");
    ready.unwrap();
    assert!(success, "{kind} did not complete");
    let at = |label: &str| {
        fs::read_to_string(dir.join(label))
            .unwrap()
            .parse::<u128>()
            .unwrap()
    };
    let release = at("release");
    assert!(at("ready-a").max(at("ready-b")) <= release);
    assert!(release <= at("enter-a").min(at("enter-b")));
    assert!(at("enter-a").max(at("enter-b")) <= at("return-a").min(at("return-b")));
    if kind.starts_with("approval-") {
        assert!(at("inside-a").max(at("inside-b")) <= at("return-a").min(at("return-b")));
    } else {
        let (owner, contender) = if dir.join("owner-a").is_file() {
            ("a", "b")
        } else {
            ("b", "a")
        };
        // The lock can reject the contender before the owner logs its own acquisition.
        assert!(!dir.join(format!("owner-{contender}")).exists());
        assert!(at(&format!("enter-{owner}")) <= at(&format!("owner-{owner}")));
        assert!(at(&format!("owner-{owner}")) <= at(&format!("inside-{owner}")));
        assert!(at(&format!("enter-{contender}")) <= at("busy"));
        assert!(at("busy") <= at(&format!("return-{contender}")));
        assert!(at(&format!("inside-{owner}")).max(at("busy")) <= at(&format!("return-{owner}")));
    }
    combined
}

fn count(db: &Path, table: &str) -> i64 {
    let db = open_read_only(db);
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

pub(super) fn verify(sc: &Scenario, db: &Path, signed: &Path) {
    live::phase("install-approve", sc, "N01_DECISION");
    add_fault(&sc.head, "other", "unknown-write");
    live::phase("install-stage", sc, "activation head outcome unknown");
    assert_eq!(count(db, "activations"), 0);
    let before = (tree_hashes(&sc.install), tree_hashes(&sc.head));
    let missing = pair(sc, "approval-missing");
    assert_eq!(
        missing.matches("Err(approval receipt unavailable)").count(),
        2
    );
    assert_eq!((tree_hashes(&sc.install), tree_hashes(&sc.head)), before);
    let accepted = pair(sc, "approval-accepted");
    assert_eq!(accepted.matches("publication: Accepted").count(), 2);
    assert_eq!((tree_hashes(&sc.install), tree_hashes(&sc.head)), before);
    assert_eq!(publishes(&sc.head).len(), 1);
    assert_eq!(count(db, "activations"), 0);
    println!("RACE_INSPECTIONS_DONE approvals_written=1 activations=0 snapshot_unchanged=true");

    live::phase("install-confirm-approval", sc, "N01_ACK");
    live::phase("install-prepare", sc, "N01_PREVIEW_PREPARE");
    add_fault(&sc.head, "confirm", "unknown-nowrite");
    live::phase("install-activate", sc, "activation head outcome unknown");
    assert_eq!(count(db, "activations"), 1);
    let previous = publishes(&sc.head);
    assert_eq!(previous.len(), 3);
    assert_eq!(previous[2]["outcome"], "unknown");
    assert!(previous[2]["written_digest"].is_null());
    let before_head = head_snapshot(&sc.head);
    assert_eq!(
        (before_head.version, before_head.phase.as_str()),
        (2, "activation_pending")
    );
    let outputs = pair(sc, "recover-pending");
    assert_eq!(outputs.matches("Ok(PendingConfirmed").count(), 1);
    assert_eq!(
        outputs.matches("Err(installation already owned)").count(),
        1
    );
    let after = publishes(&sc.head);
    assert_eq!(&after[..3], previous);
    assert_eq!(after.len(), 4);
    assert_eq!(after[3]["kind"], "confirm");
    assert_eq!(after[3]["outcome"], "ok");
    let accepted_versions: Vec<_> = fs::read_to_string(sc.head.join("accepted.log"))
        .unwrap()
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line).unwrap()["version"]
                .as_u64()
                .unwrap()
        })
        .collect();
    assert_eq!(accepted_versions, [0, 1, 2, 3]);
    assert_eq!(count(db, "activations"), 1);
    println!(
        "RACE_RECOVERY_DONE approval_attempts=1 approvals_accepted=1 activations=1 confirmation_attempts=2 confirmations_accepted=1 accepted_versions={accepted_versions:?}"
    );

    let package = fs::read(signed).unwrap();
    live::phase("install-repeat-activate", sc, "changed=false");
    live::phase("n02-base", sc, "N02_BASE_OK");
    let writes = count(db, "draft_audit");
    assert!(writes > 0);
    live::phase("n01-reopen", sc, "N01_REOPEN_OK");
    assert_eq!(count(db, "draft_audit"), writes);
    assert_eq!(count(db, "activations"), 1);
    assert_eq!(count(db, "requests"), 1);
    assert_eq!(publishes(&sc.head), after);
    assert_eq!(fs::read(signed).unwrap(), package);
    assert_eq!(
        fs::read(job_path().join("build-dispatched")).unwrap(),
        b"one replay build"
    );
    println!(
        "FIRST_RECOVERY_RACE_OK pending_pairs=3 approvals=1 activations=1 confirmations=1 replay_builds=1 rebuilds=0 reopen_writes=0"
    );
}
