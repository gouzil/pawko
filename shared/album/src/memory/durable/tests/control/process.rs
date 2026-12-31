use super::*;
use std::{
    fs::{self, File},
    process::{Command, Stdio},
};

const ROOT: &str = "PAWKO_MEMORY_CONTROL_ROOT";
const OLD: &str = "0/switch";
const FRESH: &str = "1/switch";

fn store(dir: &Path) -> SimAnchor {
    SimAnchor { state: dir.join("anchor/current"), floor: dir.join("independent/floor"), failure: Failure::None }
}

// A simulated host grant for one task. Always lock the stable directory, never
// the grant file whose inode changes at rename. Missing evidence fails closed.
struct Host<'a> {
    dir: &'a Path,
    policy: Policy,
    generation: u64,
}

impl Host<'_> {
    fn lock(&self) -> File {
        let lock = File::open(self.dir.join("independent")).unwrap();
        lock.try_lock().expect("control or another writer held the task lock");
        lock
    }

    fn grant(&self) -> Result<(u64, bool), Error> {
        let bytes = fs::read(self.dir.join("independent/grant")).map_err(|_| Error::Denied)?;
        serde_json::from_slice(&bytes).map_err(|_| Error::Denied)
    }

    fn save(&self, granted: bool) {
        atomic(&self.dir.join("independent/grant"), &serde_json::to_vec(&(self.generation, granted)).unwrap())
            .unwrap();
    }
}

impl CommitPolicy for Host<'_> {
    fn with_policy<T>(&self, check: impl FnOnce(&Policy) -> Result<T, Error>) -> Result<T, Error> {
        let _guard = self.lock();
        if self.grant()? != (self.generation, true) {
            return Err(Error::Denied);
        }
        check(&self.policy)
    }

    fn with_operation<T>(
        &self,
        operation: &str,
        check: impl FnOnce(&Policy) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.with_policy(|policy| {
            // Request IDs are immutable host input. Reopening may renew a session,
            // never the generation of a request already dispatched.
            if !operation.starts_with(&format!("{}/", self.generation)) {
                return Err(Error::Denied);
            }
            check(policy)
        })
    }
}

fn barrier(dir: &Path) {
    fs::write(dir.join("ready"), b"ready").unwrap();
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).unwrap();
    assert_eq!(line, "release\n");
}

fn grants() -> Policy {
    let mut policy = Policy::default();
    policy.grant(scope("memory.migrate", "preferences"));
    for id in ["preference", "hidden", "deleted"] {
        policy.grant(scope("memory.read", id));
    }
    policy
}

fn execute(dir: &Path, mode: &str) {
    let migrate = scope("memory.migrate", "preferences");
    let mut host = Host { dir, policy: grants(), generation: 0 };
    let mut anchors = store(dir);
    let mut files = Files(dir.join("objects"));
    host.generation = host.grant().unwrap().0;
    let mut worker =
        host.with_policy(|policy| DurableMemory::open(policy, &migrate, &mut files, &mut anchors)).unwrap();
    let authority = Arc::new(host);
    match mode {
        "prepare" | "lost" | "late" => {
            let phase = match mode {
                "prepare" => Phase::Prepared,
                "lost" => Phase::LostReceipt,
                _ => Phase::LateReceipt,
            };
            let counts = Arc::new(Mutex::new(Counts::default()));
            let store = CountingAnchor { inner: anchors, counts: counts.clone() };
            let gate = Gate::new();
            let (mut paused, mut receipt) = barriers(store, files.0, counts.clone(), phase, &gate);
            std::thread::scope(|threads| {
                threads.spawn(|| {
                    gate.wait_entered();
                    barrier(dir);
                    gate.release();
                });
                let result = worker.commit(&authority, &migrate, OLD, INDEXED, &mut paused, &mut receipt);
                if phase == Phase::LostReceipt {
                    gate.pause_once();
                }
                let published = phase != Phase::Prepared;
                assert_eq!(result, Err(if published { Error::Unknown } else { Error::Denied }));
                assert_eq!(worker.provider(), None);
                assert_eq!(worker.published(&authority.policy, OLD, &mut receipt), Err(Error::Unknown));
                assert_eq!(authority.with_policy(|p| worker.published(p, OLD, &mut receipt)), Err(Error::Denied));
                let counts = *counts.lock().unwrap();
                assert_eq!((counts.prepare, counts.advance), (1, usize::from(published)));
            });
        }
        "cancelled" | "published" => {
            let committed = mode == "published";
            // A new permit alone must not carry an old ID past admission.
            let counts = Arc::new(Mutex::new(Counts::default()));
            let mut objects = CountingCandidates { inner: files, counts: counts.clone() };
            let mut store = CountingAnchor { inner: anchors, counts: counts.clone() };
            authority
                .with_policy(|p| {
                    assert_eq!(worker.published(p, OLD, &mut store)?, committed);
                    assert_eq!(
                        worker.provider(),
                        Some(if committed { "memory-indexed" } else { "memory-ordered" })
                    );
                    for id in ["preference", "hidden", "deleted", "unapproved"] {
                        let value = worker.read(p, &scope("memory.read", id), id, &mut store)?;
                        assert_eq!(value.as_deref(), (id == "preference").then_some("confirmed"));
                    }
                    Ok(())
                })
                .unwrap();
            assert_eq!(
                worker.commit(&authority, &migrate, OLD, INDEXED, &mut objects, &mut store),
                Err(Error::Denied)
            );
            assert_eq!(counts.lock().unwrap().prepare, 0);
            assert_eq!(counts.lock().unwrap().advance, 0);
            if !committed {
                worker.commit(&authority, &migrate, FRESH, INDEXED, &mut objects, &mut store).unwrap();
                assert_eq!(
                    worker.commit(&authority, &migrate, FRESH, INDEXED, &mut objects, &mut store),
                    Err(Error::Replay)
                );
                assert_eq!(counts.lock().unwrap().prepare, 1);
                assert_eq!(counts.lock().unwrap().advance, 1);
            }
        }
        _ => panic!(),
    }
}

fn spawn(dir: &Path, mode: &str) -> std::process::Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "memory::durable::tests::control::process::migration_across_processes", "--nocapture"])
        .env(ROOT, dir)
        .env("MEMORY_PARENT", std::process::id().to_string())
        .env("MEMORY_MODE", mode)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn migration_across_processes() {
    if let Some(root) = std::env::var_os(ROOT) {
        let dir = PathBuf::from(root);
        let parent = std::env::var("MEMORY_PARENT").unwrap().parse::<u32>().unwrap();
        assert_eq!(parent, unsafe { libc::getppid() } as u32);
        assert_eq!(dir.parent(), Some(std::env::temp_dir().as_path()));
        assert!(dir.file_name().unwrap().to_str().unwrap().starts_with(&format!("pawko-memory-fence-{parent}-")));
        execute(&dir, &std::env::var("MEMORY_MODE").unwrap());
        std::process::exit(0);
    }
    for control in [Control::Revoke, Control::EmergencyStop] {
        for mode in ["prepare", "exit", "lost", "late"] {
            run(control, mode);
        }
    }
}

fn run(control: Control, mode: &str) {
    let dir = temp_dir(&format!("fence-{}", std::process::id()));
    let mut host = Host { dir: &dir, policy: grants(), generation: 0 };
    assert_eq!(host.with_policy(|_| Ok(())), Err(Error::Denied));
    host.save(true);
    let mut anchors = store(&dir);
    let mut files = Files(dir.join("objects"));
    let migrate = scope("memory.migrate", "preferences");
    let private = scope("memory.read", "private");
    host.policy.grant(private.clone());
    let original = seed(&mut host.policy, &migrate, &mut files, &mut anchors);
    let mut child = spawn(&dir, if mode == "exit" { "prepare" } else { mode });
    let deadline = Instant::now() + Duration::from_secs(30);
    while !dir.join("ready").exists() {
        assert!(child.try_wait().unwrap().is_none() && Instant::now() < deadline, "child failed to reach barrier");
        std::thread::sleep(Duration::from_millis(5));
    }
    let published = matches!(mode, "lost" | "late");
    let before = anchors.load().unwrap().unwrap();
    assert_eq!(before.operations.contains(OLD), published);
    assert_eq!(before.revision, original.revision() + u64::from(published));
    let images = snapshot_dir(&files.0);
    assert_eq!(images.len(), original.revision() as usize + 1);
    let receipt = snapshot_dir(&dir.join("anchor"));
    if mode == "exit" {
        // A queued request can outlive even the process that prepared it.
        child.kill().unwrap();
        assert!(!child.wait().unwrap().success());
    }
    let permit = host.policy.authorize(&migrate).unwrap();
    {
        let _lock = host.lock();
        match control {
            Control::Revoke => {
                host.policy.revoke(&migrate);
                host.policy.revoke(&private);
            }
            Control::EmergencyStop => host.policy.revoke_all(),
        }
        host.generation += 1;
        host.save(false);
    }
    assert_eq!(host.with_policy(|_| Ok(())), Err(Error::Denied));
    assert_eq!(
        host.policy.authorize(&scope("memory.read", "preference")).is_some(),
        matches!(control, Control::Revoke)
    );
    independent_task(&migrate);
    {
        let _lock = host.lock();
        for grant in [
            &migrate,
            &scope("memory.read", "preference"),
            &scope("memory.read", "hidden"),
            &scope("memory.read", "deleted"),
        ] {
            host.policy.grant(grant.clone());
        }
        assert!(!host.policy.current(&permit, &migrate));
        assert!(host.policy.authorize(&private).is_none());
        host.save(true);
    }
    let snapshot = snapshot_dir(&dir.join("independent"));
    if mode != "exit" {
        child.stdin.take().unwrap().write_all(b"release\n").unwrap();
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(anchors.load().unwrap().unwrap(), before);
    if !published {
        assert_eq!(before, original.anchor);
    }
    assert_eq!(snapshot_dir(&files.0), images);
    assert_eq!(snapshot_dir(&dir.join("anchor")), receipt);
    assert_eq!(snapshot_dir(&dir.join("independent")), snapshot);
    let recovery = if published { "published" } else { "cancelled" };
    assert!(spawn(&dir, recovery).wait().unwrap().success());
    let after = anchors.load().unwrap().unwrap();
    assert_eq!(after.operations.contains(OLD), published);
    assert_eq!(after.operations.contains(FRESH), !published);
    assert_eq!(after.revision, original.revision() + 1);
    assert_eq!(snapshot_dir(&files.0), images); // identical content can reuse the orphan
    if published {
        assert_eq!(snapshot_dir(&dir.join("anchor")), receipt);
        assert_eq!(snapshot_dir(&dir.join("independent")), snapshot);
    }
    let mut memory = host.with_policy(|p| DurableMemory::open(p, &migrate, &mut files, &mut anchors)).unwrap();
    assert_eq!(memory.provider(), Some("memory-indexed"));
    memory.commit(&host, &migrate, "1/rollback", ORDERED, &mut files, &mut anchors).unwrap();
    let mut checked = host.with_policy(|p| DurableMemory::open(p, &migrate, &mut files, &mut anchors)).unwrap();
    assert_eq!(checked.provider(), Some("memory-ordered"));
    for id in ["preference", "deleted", "hidden", "private", "unapproved"] {
        let value = host.with_policy(|p| checked.read(p, &scope("memory.read", id), id, &mut anchors)).unwrap();
        assert_eq!(value.as_deref(), (id == "preference").then_some("confirmed"));
    }
    println!(
        "MEMORY_FENCE control={control:?} phase={mode} old_published={published} \
         recovery_writes=0 explicit_new={} unrelated=ok rollback=ok",
        usize::from(!published)
    );
    fs::remove_dir_all(dir).unwrap();
}
