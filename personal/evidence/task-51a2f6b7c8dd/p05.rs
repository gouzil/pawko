//! Synthetic personal host using the fixed experimental shared memory implementation.
use crate::{
    memory::{
        Commit,
        durable::{Anchor, AnchorStore, Candidates, Change, DurableMemory, Error},
    },
    policy::{Policy, Scope},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use pawko_personal_shared::{Service, Ticket, exclusive::ExclusiveHost, page, policy};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};
fn hash(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(bytes))
}
fn atomic(path: &Path, bytes: &[u8]) -> Result<(), ()> {
    let temp = path.with_extension("tmp");
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(|_| ())?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|_| ())?;
    fs::rename(temp, path).map_err(|_| ())?;
    fs::File::open(path.parent().ok_or(())?)
        .and_then(|f| f.sync_all())
        .map_err(|_| ())
}
struct Objects(PathBuf);
impl Candidates for Objects {
    fn prepare(&mut self, digest: &str, bytes: &[u8]) -> Result<(), ()> {
        if digest.len() != 43
            || !digest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            || hash(bytes) != digest
            || bytes.len() > 4 * 1024 * 1024
        {
            return Err(());
        }
        let path = self.0.join(digest);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(mut f) => {
                f.write_all(bytes)
                    .and_then(|_| f.sync_all())
                    .map_err(|_| ())?;
                fs::File::open(&self.0)
                    .and_then(|f| f.sync_all())
                    .map_err(|_| ())
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::AlreadyExists
                    && fs::read(path).ok().as_deref() == Some(bytes) =>
            {
                Ok(())
            }
            _ => Err(()),
        }
    }
    fn read(&mut self, digest: &str) -> Result<Vec<u8>, ()> {
        if digest.len() != 43
            || !digest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(());
        }
        let path = self.0.join(digest);
        if fs::metadata(&path).map_err(|_| ())?.len() > 4 * 1024 * 1024 {
            return Err(());
        }
        fs::read(path).map_err(|_| ())
    }
}
#[derive(Clone, Copy)]
enum Fault {
    None,
    Before,
    After,
    Tear,
}
struct FakeAnchor {
    state: PathBuf,
    floor: PathBuf,
    fault: Fault,
}
impl AnchorStore for FakeAnchor {
    fn load(&mut self) -> Result<Option<Anchor>, ()> {
        match (fs::read(&self.state), fs::read(&self.floor)) {
            (Err(a), Err(b))
                if a.kind() == std::io::ErrorKind::NotFound
                    && b.kind() == std::io::ErrorKind::NotFound =>
            {
                Ok(None)
            }
            (Ok(a), Ok(b)) if hash(&a).as_bytes() == b => {
                serde_json::from_slice(&a).map(Some).map_err(|_| ())
            }
            _ => Err(()),
        }
    }
    fn advance(&mut self, expected: Option<&Anchor>, next: &Anchor) -> Commit {
        if self.load().ok().as_ref() != Some(&expected.cloned()) {
            return Commit::NotCommitted;
        }
        let n = serde_json::to_value(next).unwrap();
        if let Some(old) = expected {
            let o = serde_json::to_value(old).unwrap();
            if n["revision"].as_u64() != o["revision"].as_u64().and_then(|v| v.checked_add(1))
                || ["owner", "device", "task"].iter().any(|k| n[*k] != o[*k])
            {
                return Commit::NotCommitted;
            }
            for key in ["deleted", "revoked", "operations"] {
                if !o[key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|v| n[key].as_array().unwrap().contains(v))
                {
                    return Commit::NotCommitted;
                }
            }
        } else if n["revision"] != 1 {
            return Commit::NotCommitted;
        }
        if matches!(self.fault, Fault::Before) {
            self.fault = Fault::None;
            return Commit::NotCommitted;
        }
        let bytes = serde_json::to_vec(next).unwrap();
        if atomic(&self.state, &bytes).is_err() {
            return Commit::Unknown;
        }
        if matches!(self.fault, Fault::Tear) {
            self.fault = Fault::None;
            return Commit::Unknown;
        }
        if atomic(&self.floor, hash(&bytes).as_bytes()).is_err() {
            return Commit::Unknown;
        }
        if matches!(self.fault, Fault::After) {
            self.fault = Fault::None;
            Commit::Unknown
        } else {
            Commit::Committed
        }
    }
}
fn memscope(action: &str, resource: &str) -> Scope {
    Scope {
        user: "user".into(),
        device: "device".into(),
        page: "memory".into(),
        action: action.into(),
        task: "memory-task".into(),
        resource: resource.into(),
    }
}
fn personal(action: &str) -> policy::Scope {
    policy::Scope {
        user: "user".into(),
        device: "device".into(),
        page: "personal".into(),
        action: action.into(),
        task: "travel".into(),
        resource: "com.example.p05".into(),
    }
}
fn ticket(h: &mut ExclusiveHost, action: &str) -> Ticket {
    h.execute(|s| {
        let v = personal(action);
        s.grant(v.clone())?;
        s.authorize(v)
    })
    .unwrap()
}
fn page_update(h: &mut ExclusiveHost, read: &Ticket, write: &Ticket, calc: &Ticket, n: u64) {
    let ids = vec!["adult".into(), "child".into()];
    let v = json!({"total":30000,"ids":ids,"weights":[n,1]});
    let result = page::dispatch(
        h,
        "pawko.split.update",
        read,
        write,
        calc,
        "com.example.p05",
        "synthetic",
        "source",
        &ids,
        &v,
    )
    .unwrap();
    assert_eq!(result["inputs"], v);
}
fn recovered(
    h: &mut ExclusiveHost,
    policy: &Policy,
    migration: &Scope,
    files: &mut Objects,
    anchor: &mut FakeAnchor,
) -> DurableMemory {
    h.execute(|_| {
        DurableMemory::open(policy, migration, files, anchor).map_err(|e| format!("{e:?}"))
    })
    .unwrap()
}
#[test]
fn personal_p05_switch_failure_unknown_and_torn_anchor() {
    let dir = std::env::temp_dir().join(format!("pawko-personal-p05-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    for name in ["objects", "anchor", "independent", "install"] {
        fs::create_dir(dir.join(name)).unwrap();
    }
    let install = dir.join("install");
    drop(Service::initialize(&install.join("state.sqlite"), "user", "device").unwrap());
    drop(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(install.join("authority.lock"))
            .unwrap(),
    );
    let mut host = ExclusiveHost::acquire(&install, "user", "device").unwrap();
    host.recover().unwrap();
    let read = ticket(&mut host, "draft.read");
    let write = ticket(&mut host, "draft.write");
    let calc = ticket(&mut host, "split.calculate");
    let mut files = Objects(dir.join("objects"));
    let mut anchor = FakeAnchor {
        state: dir.join("anchor/current"),
        floor: dir.join("independent/floor"),
        fault: Fault::None,
    };
    let mut policy = Policy::default();
    let migrate = memscope("memory.migrate", "preferences");
    let pref_write = memscope("memory.write", "preference");
    let pref_read = memscope("memory.read", "preference");
    let secret_write = memscope("memory.write", "private");
    let secret_read = memscope("memory.read", "private");
    let delete_write = memscope("memory.write", "deleted");
    let delete_read = memscope("memory.read", "deleted");
    let delete = memscope("memory.delete", "deleted");
    let hidden_write = memscope("memory.write", "hidden");
    let hidden_read = memscope("memory.read", "hidden");
    let revoke = memscope("memory.revoke", "hidden");
    for s in [
        &migrate,
        &pref_write,
        &pref_read,
        &secret_write,
        &delete_write,
        &delete_read,
        &delete,
        &hidden_write,
        &hidden_read,
        &revoke,
    ] {
        policy.grant(s.clone());
    }
    let mut m = host
        .execute(|_| {
            DurableMemory::create(&policy, &migrate, &mut files, &mut anchor)
                .map_err(|e| format!("{e:?}"))
        })
        .unwrap();
    for (s, op, id, value) in [
        (&pref_write, "put-pref", "preference", "confirmed"),
        (&secret_write, "put-private", "private", "secret"),
        (&delete_write, "put-old", "deleted", "old"),
        (&hidden_write, "put-hidden", "hidden", "revoked"),
    ] {
        host.execute(|_| {
            m.commit(
                &policy,
                s,
                op,
                Change::Put { id, value },
                &mut files,
                &mut anchor,
            )
            .map_err(|e| format!("{e:?}"))
        })
        .unwrap();
    }
    let old_anchor = fs::read(&anchor.state).unwrap();
    host.execute(|_| {
        m.commit(
            &policy,
            &delete,
            "delete",
            Change::Delete { id: "deleted" },
            &mut files,
            &mut anchor,
        )
        .map_err(|e| format!("{e:?}"))
    })
    .unwrap();
    host.execute(|_| {
        m.commit(
            &policy,
            &revoke,
            "revoke",
            Change::Revoke { id: "hidden" },
            &mut files,
            &mut anchor,
        )
        .map_err(|e| format!("{e:?}"))
    })
    .unwrap();
    let assert_visible = |m: &mut DurableMemory, a: &mut FakeAnchor| {
        assert_eq!(
            m.read(&policy, &pref_read, "preference", a)
                .unwrap()
                .as_deref(),
            Some("confirmed")
        );
        for (s, id) in [
            (&secret_read, "private"),
            (&delete_read, "deleted"),
            (&hidden_read, "hidden"),
        ] {
            assert_eq!(m.read(&policy, s, id, a).unwrap(), None);
        }
    };
    assert_visible(&mut m, &mut anchor);
    page_update(&mut host, &read, &write, &calc, 2);
    anchor.fault = Fault::Before;
    let before = m.revision();
    assert_eq!(
        host.execute(|_| m
            .commit(
                &policy,
                &migrate,
                "failed-switch",
                Change::Switch {
                    package: "memory-indexed"
                },
                &mut files,
                &mut anchor
            )
            .map_err(|e| format!("{e:?}")))
            .unwrap_err(),
        "Unavailable"
    );
    assert!(host.execute(|_| Ok(())).is_err());
    assert_eq!(m.provider(), "memory-ordered");
    assert_eq!(m.revision(), before);
    drop(m);
    host.recover().unwrap();
    let read = ticket(&mut host, "draft.read");
    let write = ticket(&mut host, "draft.write");
    let calc = ticket(&mut host, "split.calculate");
    let mut m = recovered(&mut host, &policy, &migrate, &mut files, &mut anchor);
    assert_eq!(m.provider(), "memory-ordered");
    assert_eq!(m.revision(), before);
    assert_visible(&mut m, &mut anchor);
    page_update(&mut host, &read, &write, &calc, 3);
    anchor.fault = Fault::After;
    assert!(
        host.execute(|_| m
            .commit(
                &policy,
                &migrate,
                "switch",
                Change::Switch {
                    package: "memory-indexed"
                },
                &mut files,
                &mut anchor
            )
            .map_err(|e| format!("{e:?}")))
            .is_err()
    );
    assert_eq!(
        m.read(&policy, &pref_read, "preference", &mut anchor),
        Err(Error::Unknown)
    );
    assert!(host.execute(|_| Ok(())).is_err());
    drop(m);
    host.recover().unwrap();
    let read = ticket(&mut host, "draft.read");
    let write = ticket(&mut host, "draft.write");
    let calc = ticket(&mut host, "split.calculate");
    let count = fs::read_dir(&files.0).unwrap().count();
    let persisted = fs::read(&anchor.state).unwrap();
    for _ in 0..2 {
        let mut reopened = recovered(&mut host, &policy, &migrate, &mut files, &mut anchor);
        assert_eq!(reopened.provider(), "memory-indexed");
        assert_visible(&mut reopened, &mut anchor);
        assert_eq!(
            reopened.commit(
                &policy,
                &migrate,
                "switch",
                Change::Switch {
                    package: "memory-indexed"
                },
                &mut files,
                &mut anchor
            ),
            Err(Error::Replay)
        );
    }
    assert_eq!(fs::read_dir(&files.0).unwrap().count(), count);
    assert_eq!(fs::read(&anchor.state).unwrap(), persisted);
    page_update(&mut host, &read, &write, &calc, 4);
    let mut m = recovered(&mut host, &policy, &migrate, &mut files, &mut anchor);
    host.execute(|_| {
        m.commit(
            &policy,
            &migrate,
            "rollback",
            Change::Switch {
                package: "memory-ordered",
            },
            &mut files,
            &mut anchor,
        )
        .map_err(|e| format!("{e:?}"))
    })
    .unwrap();
    assert_visible(&mut m, &mut anchor);
    assert_eq!(
        m.commit(
            &policy,
            &delete_write,
            "revive",
            Change::Put {
                id: "deleted",
                value: "revived"
            },
            &mut files,
            &mut anchor
        ),
        Err(Error::Denied)
    );
    let current = fs::read(&anchor.state).unwrap();
    fs::write(&anchor.state, &old_anchor).unwrap();
    assert!(
        host.execute(
            |_| DurableMemory::open(&policy, &migrate, &mut files, &mut anchor)
                .map(|_| ())
                .map_err(|e| format!("{e:?}"))
        )
        .is_err()
    );
    assert!(host.execute(|_| Ok(())).is_err());
    fs::write(&anchor.state, current).unwrap();
    host.recover().unwrap();
    let mut m = recovered(&mut host, &policy, &migrate, &mut files, &mut anchor);
    assert_visible(&mut m, &mut anchor);
    assert_eq!(
        m.commit(
            &policy,
            &migrate,
            "rollback",
            Change::Switch {
                package: "memory-ordered"
            },
            &mut files,
            &mut anchor
        ),
        Err(Error::Replay)
    );
    anchor.fault = Fault::Tear;
    assert!(
        host.execute(|_| m
            .commit(
                &policy,
                &migrate,
                "torn",
                Change::Switch {
                    package: "memory-indexed"
                },
                &mut files,
                &mut anchor
            )
            .map_err(|e| format!("{e:?}")))
            .is_err()
    );
    assert_eq!(
        m.read(&policy, &pref_read, "preference", &mut anchor),
        Err(Error::Unknown)
    );
    assert!(host.execute(|_| Ok(())).is_err());
    drop(m);
    for _ in 0..2 {
        host.recover().unwrap();
        assert!(
            host.execute(
                |_| DurableMemory::open(&policy, &migrate, &mut files, &mut anchor)
                    .map(|_| ())
                    .map_err(|e| format!("{e:?}"))
            )
            .is_err()
        );
        assert!(host.execute(|_| Ok(())).is_err());
    }
    drop(host);
    fs::remove_dir_all(dir).unwrap();
    println!(
        "P05_PERSONAL known failure preserved, unknown reopened twice without replay, deletion/revocation survived rollback, torn anchor denied"
    );
}
