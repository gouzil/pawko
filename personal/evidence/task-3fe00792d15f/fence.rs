//! Only the personal installation owner opens memory. The test controller owns
//! a separate, simulated per-task grant and never opens the installation DB.
use super::*;
use crate::memory::durable::CommitPolicy;
use std::{
    cell::Cell,
    fs::File,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const OLD: &str = "0/migrate";
const INDEX: Change<'static> = Change::Switch { package: "memory-indexed" };
const ORDER: Change<'static> = Change::Switch { package: "memory-ordered" };

fn installation(dir: &Path) -> ExclusiveHost {
    let mut h = ExclusiveHost::acquire(&dir.join("install"), "user", "device").unwrap();
    assert!(h.execute(|_| Ok(())).is_err());
    h.recover().unwrap();
    h
}

fn store(dir: &Path) -> FakeAnchor {
    FakeAnchor {
        state: dir.join("anchor/current"),
        floor: dir.join("independent/floor"),
        fault: Fault::None,
    }
}

fn grants() -> Policy {
    let mut p = Policy::default();
    p.grant(memscope("memory.migrate", "preferences"));
    for id in ["preference", "deleted", "hidden", "private"] {
        p.grant(memscope("memory.write", id));
        if id != "private" {
            p.grant(memscope("memory.read", id));
        }
    }
    p.grant(memscope("memory.delete", "deleted"));
    p.grant(memscope("memory.revoke", "hidden"));
    p
}

fn visible(m: &mut DurableMemory, p: &Policy, a: &mut impl AnchorStore) {
    for id in ["preference", "private", "deleted", "hidden"] {
        let row = m.read(p, &memscope("memory.read", id), id, a).unwrap();
        assert_eq!(row.as_deref(), (id == "preference").then_some("confirmed"), "{id}");
    }
}

fn seed(dir: &Path) {
    fs::create_dir(dir).unwrap();
    for name in ["install", "objects", "anchor", "independent"] {
        fs::create_dir(dir.join(name)).unwrap();
    }
    let install = dir.join("install");
    drop(Service::initialize(&install.join("state.sqlite"), "user", "device").unwrap());
    File::create_new(install.join("authority.lock")).unwrap();
    atomic(&dir.join("independent/grant"), b"0/open").unwrap();
    let mut h = installation(dir);
    h.execute(|_| {
        let p = grants();
        let mut files = Objects(dir.join("objects"));
        let mut a = store(dir);
        let migrate = memscope("memory.migrate", "preferences");
        let mut m = DurableMemory::create(&p, &migrate, &mut files, &mut a).unwrap();
        for (id, value) in [
            ("preference", "confirmed"),
            ("private", "unapproved"),
            ("deleted", "old"),
            ("hidden", "revoked"),
        ] {
            m.commit(&p, &memscope("memory.write", id), id, Change::Put { id, value }, &mut files, &mut a)
                .unwrap();
        }
        for id in ["deleted", "hidden"] {
            assert!(m.read(&p, &memscope("memory.read", id), id, &mut a).unwrap().is_some());
        }
        m.commit(
            &p,
            &memscope("memory.delete", "deleted"),
            "delete",
            Change::Delete { id: "deleted" },
            &mut files,
            &mut a,
        )
        .unwrap();
        m.commit(
            &p,
            &memscope("memory.revoke", "hidden"),
            "revoke",
            Change::Revoke { id: "hidden" },
            &mut files,
            &mut a,
        )
        .unwrap();
        visible(&mut m, &p, &mut a);
        assert_eq!(m.revision(), 7);
        Ok(())
    })
    .unwrap();
}

fn lock(dir: &Path) -> File {
    let file = File::open(dir.join("independent")).unwrap();
    file.try_lock().expect("task lock held across preparation or readback");
    file
}

struct Authority<'a> {
    dir: &'a Path,
    policy: Policy,
    epoch: &'static str,
    checks: Cell<usize>,
}

impl CommitPolicy for Authority<'_> {
    fn with_policy<T>(&self, check: impl FnOnce(&Policy) -> Result<T, Error>) -> Result<T, Error> {
        let _lock = lock(self.dir);
        if fs::read_to_string(self.dir.join("independent/grant")).as_deref().ok() != Some(self.epoch) {
            return Err(Error::Denied);
        }
        check(&self.policy)
    }
    fn with_operation<T>(
        &self,
        id: &str,
        check: impl FnOnce(&Policy) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.checks.set(self.checks.get() + 1);
        self.with_policy(|p| {
            // Immutable synthetic dispatch IDs carry the task grant epoch across process death.
            if id.split_once('/').map(|pair| pair.0) != self.epoch.split_once('/').map(|pair| pair.0) {
                return Err(Error::Denied);
            }
            check(p)
        })
    }
}

fn pause(dir: &Path) {
    fs::write(dir.join("ready"), b"prepared").unwrap();
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).unwrap();
    assert_eq!(line, "release\n");
}

struct Files {
    inner: Objects,
    prepared: usize,
    pause: bool,
}
impl Candidates for Files {
    fn prepare(&mut self, digest: &str, bytes: &[u8]) -> Result<(), ()> {
        self.inner.prepare(digest, bytes)?;
        self.prepared += 1;
        if self.pause {
            pause(self.inner.0.parent().unwrap());
        }
        Ok(())
    }
    fn read(&mut self, digest: &str) -> Result<Vec<u8>, ()> {
        self.inner.read(digest)
    }
}

struct Store {
    inner: FakeAnchor,
    attempts: usize,
    published: usize,
    late: bool,
}
impl AnchorStore for Store {
    fn load(&mut self) -> Result<Option<Anchor>, ()> {
        let result = self.inner.load();
        if self.late && self.published == 1 {
            self.late = false;
            pause(self.inner.state.parent().unwrap().parent().unwrap());
        }
        result
    }
    fn advance(&mut self, old: Option<&Anchor>, new: &Anchor) -> Commit {
        self.attempts += 1;
        let decision = self.inner.advance(old, new);
        if self.inner.load().unwrap().as_ref() == Some(new) {
            self.published += 1;
        }
        decision
    }
}

fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut rows = Vec::new();
    for name in ["objects", "anchor", "independent"] {
        for entry in fs::read_dir(dir.join(name)).unwrap() {
            let path = entry.unwrap().path();
            rows.push((path.clone(), fs::read(path).unwrap()));
        }
    }
    rows.sort();
    rows
}

fn worker(dir: &Path, phase: &str) {
    let mut host = installation(dir);
    let reopened = matches!(
        phase,
        "confirmed" | "cancelled" | "published" | "rolled" | "rolled-published" | "activate" | "rollback"
    );
    let gate = Authority {
        dir,
        policy: grants(),
        epoch: if reopened && phase != "confirmed" { "1/open" } else { "0/open" },
        checks: Cell::new(0),
    };
    let mut files = Files { inner: Objects(dir.join("objects")), prepared: 0, pause: phase == "prepared" };
    let mut store = Store { inner: store(dir), attempts: 0, published: 0, late: phase == "late" };
    let migration = memscope("memory.migrate", "preferences");
    let checkpoint = snapshot(dir);
    let mut m = host
        .execute(|_| {
            gate.with_policy(|p| DurableMemory::open(p, &migration, &mut files, &mut store))
                .map_err(|e| format!("{e:?}"))
        })
        .unwrap();
    if matches!(phase, "incompatible" | "failed") {
        let (change, expected, counts) = if phase == "incompatible" {
            (Change::Switch { package: "memory-future" }, Error::Incompatible, (0, 0, 0))
        } else {
            store.inner.fault = Fault::Before;
            (INDEX, Error::Unavailable, (1, 1, 0))
        };
        let result = host.execute(|_| {
            m.commit(&gate, &migration, OLD, change, &mut files, &mut store).map_err(|e| format!("{e:?}"))
        });
        assert_eq!(result.unwrap_err(), format!("{expected:?}"));
        assert_eq!((files.prepared, store.attempts, store.published), counts);
        assert_eq!(m.provider(), Some("memory-ordered"));
        assert_eq!(m.revision(), 7);
        if phase == "incompatible" {
            assert_eq!(checkpoint, snapshot(dir));
            let status = m.status("memory-future");
            assert_eq!(status.selected, "memory-future");
            assert_eq!(status.effective, Some("memory-ordered"));
        }
        assert!(host.execute(|_| Ok(())).is_err());
        host.recover().unwrap();
        host.execute(|_| {
            visible(&mut m, &gate.policy, &mut store);
            Ok(())
        })
        .unwrap();
        println!("KNOWN phase={phase} result={expected:?} prepare={} cas={} published={} preference=confirmed provider=memory-ordered",files.prepared,store.attempts,store.published);
        return;
    }
    if !reopened {
        let expected = match phase {
            "prepared" => Error::Denied,
            "lost" => {
                store.inner.fault = Fault::After;
                Error::Unknown
            }
            "late" => Error::Unknown,
            _ => panic!("unexpected phase"),
        };
        let result = host.execute(|_| {
            m.commit(&gate, &migration, OLD, INDEX, &mut files, &mut store).map_err(|e| format!("{e:?}"))
        });
        assert_eq!(result.unwrap_err(), format!("{expected:?}"));
        assert!(host.execute(|_| Ok(())).is_err());
        assert_eq!(m.provider(), None);
        assert_eq!(m.published(&gate.policy, OLD, &mut store), Err(Error::Unknown));
        assert_eq!(
            m.read(&gate.policy, &memscope("memory.read", "preference"), "preference", &mut store),
            Err(Error::Unknown)
        );
        let published = usize::from(phase != "prepared");
        assert_eq!((files.prepared, store.attempts, store.published), (1, published, published));
        assert_eq!(gate.checks.get(), if phase == "late" { 3 } else { 2 });
        println!("WORK pid={} phase={phase} result={expected:?} checks={} prepare={} cas={} published={} blocked=true",std::process::id(),gate.checks.get(),files.prepared,store.attempts,store.published);
        return;
    }

    let published = matches!(phase, "published" | "rolled-published" | "rollback");
    let expected =
        if matches!(phase, "published" | "rollback") { "memory-indexed" } else { "memory-ordered" };
    host.execute(|_| {
        gate.with_policy(|p| {
            assert_eq!(m.published(p, OLD, &mut store)?, published);
            assert_eq!(m.provider(), Some(expected));
            visible(&mut m, p, &mut store);
            Ok(())
        })
        .map_err(|e| format!("{e:?}"))
    })
    .unwrap();
    assert_eq!((files.prepared, store.attempts, store.published), (0, 0, 0));
    assert_eq!(snapshot(dir), checkpoint);
    println!("REOPEN pid={} phase={phase} old={} effective={expected} prepare=0 cas=0 published=0 bytes_equal=true confirmed=true hidden=0 deleted=0 private=0",std::process::id(),published);
    if !matches!(phase, "activate" | "rollback") {
        return;
    }

    // Negative admission probe is separate from receipt lookup, never a resend on receipt loss.
    let denied =
        host.execute(|_| Ok(m.commit(&gate, &migration, OLD, INDEX, &mut files, &mut store))).unwrap();
    assert_eq!(denied, Err(Error::Denied));
    assert_eq!(gate.checks.get(), 1);
    assert_eq!((files.prepared, store.attempts, store.published), (0, 0, 0));
    assert_eq!(snapshot(dir), checkpoint);
    println!("OLD_INJECTION result=Denied prepare=0 cas=0 published=0");
    host.execute(|_| {
        if !published {
            m.commit(&gate, &migration, "1/new", INDEX, &mut files, &mut store).unwrap();
            assert_eq!(
                m.commit(&gate, &migration, "1/new", INDEX, &mut files, &mut store),
                Err(Error::Replay)
            );
            assert_eq!((files.prepared, store.attempts, store.published), (1, 1, 1));
            visible(&mut m, &gate.policy, &mut store);
            println!("NEW explicit=true published=1 repeat=Replay");
        }
        let count = store.published;
        m.commit(&gate, &migration, "1/rollback", ORDER, &mut files, &mut store).unwrap();
        assert_eq!(store.published - count, 1);
        visible(&mut m, &gate.policy, &mut store);
        for id in ["deleted", "hidden"] {
            assert_eq!(
                m.commit(
                    &gate,
                    &memscope("memory.write", id),
                    &format!("1/restore-{id}"),
                    Change::Put { id, value: "returned" },
                    &mut files,
                    &mut store
                ),
                Err(Error::Denied)
            );
        }
        assert_eq!(m.provider(), Some("memory-ordered"));
        println!("ROLLBACK published=1 confirmed=true revoked_reput=denied deleted_reput=denied");
        Ok(())
    })
    .unwrap();
}

fn spawn(dir: &Path, phase: &str) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "personal_p05::fence::personal_process", "--nocapture"])
        .env("P05_PARENT", std::process::id().to_string())
        .env("P05_MODE", phase)
        .env("P05_CASE", dir.file_name().unwrap())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap()
}

fn wait_ready(dir: &Path, child: &mut Child) {
    let end = Instant::now() + Duration::from_secs(30);
    while !dir.join("ready").exists() {
        if child.try_wait().unwrap().is_some() || Instant::now() > end {
            let _ = child.kill();
            let _ = child.wait();
            panic!("worker missed preparation barrier");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn control(dir: &Path, stop: bool) {
    let mut p = grants();
    let migrate = memscope("memory.migrate", "preferences");
    let read = memscope("memory.read", "preference");
    let permit = p.authorize(&migrate).unwrap();
    let path = dir.join("independent/grant");
    let _guard = lock(dir);
    assert_eq!(fs::read(&path).unwrap(), b"0/open");
    if stop {
        p.revoke_all();
        atomic(&path, b"1/stopped").unwrap();
    } else {
        p.revoke(&migrate);
        atomic(&path, b"1/revoked").unwrap();
    }
    assert!(p.authorize(&migrate).is_none());
    assert_eq!(p.authorize(&read).is_none(), stop);
    p.grant(migrate.clone());
    assert!(!p.current(&permit, &migrate));
    println!("CONTROL pid={} stop={stop} migration=false read={}", std::process::id(), !stop);
}

fn independent(dir: &Path) {
    let mut host = installation(dir);
    let denied = Authority { dir, policy: grants(), epoch: "0/open", checks: Cell::new(0) };
    assert_eq!(host.execute(|_| Ok(denied.with_policy(|_| Ok(())))).unwrap(), Err(Error::Denied));
    let read = ticket(&mut host, "draft.read");
    let write = ticket(&mut host, "draft.write");
    let calc = ticket(&mut host, "split.calculate");
    page_update(&mut host, &read, &write, &calc, 3);
    println!("INDEPENDENT same_install=true memory_request=denied task=travel personal_dispatch=1");
}

#[test]
fn personal_process() {
    if let Ok(parent) = std::env::var("P05_PARENT") {
        // SAFETY: getppid has no preconditions.
        assert_eq!(parent, unsafe { libc::getppid() }.to_string());
        let case = std::env::var("P05_CASE").unwrap();
        assert!(case.starts_with(&format!("personal-fence-{parent}-")) && !case.contains('/'));
        worker(&std::env::temp_dir().join(case), &std::env::var("P05_MODE").unwrap());
        return;
    }
    for mode in ["failed", "incompatible"] {
        let dir = std::env::temp_dir().join(format!("personal-fence-{}-{mode}", std::process::id()));
        seed(&dir);
        assert!(spawn(&dir, mode).wait().unwrap().success());
        let snapshot_before = snapshot(&dir);
        assert!(spawn(&dir, "confirmed").wait().unwrap().success());
        assert_eq!(snapshot_before, snapshot(&dir));
    }
    for control_name in ["revoke", "stop"] {
        for phase in ["prepared", "exit", "lost", "late"] {
            let dir = std::env::temp_dir()
                .join(format!("personal-fence-{}-{control_name}-{phase}", std::process::id()));
            println!("CASE control={control_name} phase={phase}");
            seed(&dir);
            let before = snapshot(&dir);
            let mut child = spawn(&dir, if phase == "exit" { "prepared" } else { phase });
            println!("DISPATCH worker={} controller={}", child.id(), std::process::id());
            if phase != "lost" {
                wait_ready(&dir, &mut child);
                assert!(ExclusiveHost::acquire(&dir.join("install"), "user", "device").is_err());
                if phase == "exit" {
                    child.kill().unwrap();
                    assert!(!child.wait().unwrap().success());
                    println!("EXIT killed_after_prepare=true");
                }
            } else {
                assert!(child.wait().unwrap().success());
            }
            let committed = matches!(phase, "lost" | "late");
            let current = store(&dir).load().unwrap().unwrap();
            let state = serde_json::to_value(current).unwrap();
            assert_eq!(state["revision"], 7 + u64::from(committed));
            assert_eq!(state["operations"].as_array().unwrap().contains(&json!(OLD)), committed);
            assert_eq!(fs::read_dir(dir.join("objects")).unwrap().count(), 8);
            let durable = fs::read(dir.join("anchor/current")).unwrap();
            control(&dir, control_name == "stop");
            if matches!(phase, "late" | "prepared") {
                let mut pipe = child.stdin.take().unwrap();
                pipe.write_all(b"release\n").unwrap();
                assert!(child.wait().unwrap().success());
            }
            assert_eq!(fs::read(dir.join("anchor/current")).unwrap(), durable);
            independent(&dir);
            {
                let _guard = lock(&dir);
                atomic(&dir.join("independent/grant"), b"1/open").unwrap();
            }
            if !committed {
                for (p, bytes) in before {
                    if !p.ends_with("grant") {
                        assert_eq!(fs::read(p).unwrap(), bytes);
                    }
                }
            }
            println!(
                "DURABLE revision={} old_publications={} candidate_count=8",
                state["revision"],
                usize::from(committed)
            );
            let evidence = snapshot(&dir);
            assert!(spawn(&dir, if committed { "published" } else { "cancelled" })
                .wait()
                .unwrap()
                .success());
            assert_eq!(snapshot(&dir), evidence);
            assert!(spawn(&dir, if committed { "rollback" } else { "activate" }).wait().unwrap().success());
            assert!(spawn(&dir, if committed { "rolled-published" } else { "rolled" })
                .wait()
                .unwrap()
                .success());
        }
    }
    println!("P05_MATRIX controls=2 phases=4 installations=10 workers=36");
}
