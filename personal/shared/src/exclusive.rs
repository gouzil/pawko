//! Testable cooperating-host gate. The platform must protect this directory,
//! authenticate callers, and forbid all access that bypasses this host.
use crate::Service;
#[cfg(feature = "experimental-build-activation")]
pub use crate::app_lifecycle::manage::InstalledApp;
use std::{
    collections::HashSet,
    fs::{File, OpenOptions},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

pub struct ExclusiveHost {
    lock: File,
    path: PathBuf,
    service: Service,
    ready: bool,
    revoked_views: HashSet<(String, Option<String>)>,
}

pub struct PackageRevocation {
    pub sequence: u64,
    stopped: Vec<(String, Option<String>)>,
}

impl PackageRevocation {
    /// The identity is the NSH identity from the host's verified package.
    pub fn stops(&self, identity: &str) -> bool {
        self.stopped.iter().any(|(package, _)| package == identity)
    }
}

impl ExclusiveHost {
    fn lock(installation: &Path) -> Result<(File, PathBuf), String> {
        let directory = installation.canonicalize().map_err(|e| e.to_string())?;
        let path = directory.join("authority.lock");
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&path)
            .map_err(|e| e.to_string())?;
        let metadata = lock.metadata().map_err(|e| e.to_string())?;
        if !metadata.file_type().is_file()
            || metadata.file_type().is_symlink()
            || metadata.nlink() != 1
        {
            return Err("invalid lock file".into());
        }
        // SAFETY: valid open descriptor, flock changes only its advisory lock.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err("installation already owned".into());
        }
        Ok((lock, directory))
    }
    fn check_lock(&self) -> Result<(), String> {
        let a = self.lock.metadata().map_err(|e| e.to_string())?;
        let b = std::fs::symlink_metadata(self.path.join("authority.lock"))
            .map_err(|e| e.to_string())?;
        if !b.file_type().is_file()
            || b.file_type().is_symlink()
            || a.nlink() != 1
            || b.nlink() != 1
            || (a.dev(), a.ino()) != (b.dev(), b.ino())
        {
            return Err("installation lock replaced".into());
        }
        Ok(())
    }
    /// Caller authenticates identity first; takeover is not authorized to write
    /// until it separately calls `recover` and reissues approved grants.
    pub fn acquire(installation: &Path, user: &str, device: &str) -> Result<Self, String> {
        let (lock, path) = Self::lock(installation)?;
        let service = Service::open(&path.join("state.sqlite"), user, device)?;
        let host = Self {
            lock,
            path,
            service,
            ready: false,
            revoked_views: HashSet::new(),
        };
        host.check_lock()?;
        Ok(host)
    }
    /// Explicit legacy migration requires the platform to have stopped all old
    /// processes; the migrated database stays blocked until `recover`.
    pub fn migrate(installation: &Path, user: &str, device: &str) -> Result<Self, String> {
        let (lock, path) = Self::lock(installation)?;
        Service::migrate_authority_gate(&path.join("state.sqlite"), user, device)?;
        let service = Service::open(&path.join("state.sqlite"), user, device)?;
        let host = Self {
            lock,
            path,
            service,
            ready: false,
            revoked_views: HashSet::new(),
        };
        host.check_lock()?;
        Ok(host)
    }
    /// Trusted host invokes only after reauthentication and resolving any
    /// external system permission/commit uncertainty. All old grants are cleared.
    pub fn recover(&mut self) -> Result<(), String> {
        self.ready = false;
        self.check_lock()?;
        self.service.recover_authority()?;
        self.check_lock()?;
        self.ready = true;
        Ok(())
    }

    /// Trusted owner only. Use the installation's startup trust store and the
    /// same serialization as page callbacks. Before returning to the event
    /// loop, detach the affected views using the result; the callback fence is
    /// already in place and does not depend on successful UI teardown.
    pub fn apply_package_revocations(
        &mut self,
        trust: &crate::recovery::TrustInput<'_>,
        list: nsh_package::Revocations,
    ) -> Result<PackageRevocation, String> {
        let (sequence, stopped) = self.execute(|s| s.apply_package_revocations(trust, list))?;
        self.revoked_views.extend(stopped.iter().cloned());
        Ok(PackageRevocation { sequence, stopped })
    }

    pub(crate) fn check_page_tickets(&mut self, tickets: [&crate::Ticket; 3]) -> Result<(), String> {
        for ticket in tickets {
            if let Some(Some((_, identity, _, attempt))) = &ticket.version {
                if self.revoked_views.iter().any(|(package, startup)| package == identity && startup == attempt) {
                    return Err("page package revoked".into());
                }
            }
        }
        let stopped = self.execute(|service| {
            for ticket in tickets {
                if crate::app_lifecycle::ticket_stopped(&service.db, ticket)? {
                    return Ok(true);
                }
            }
            Ok(false)
        })?;
        if stopped {
            return Err("application disabled or permission retired".into());
        }
        Ok(())
    }

    #[cfg(feature = "experimental-build-activation")]
    pub fn installed_app(&mut self, ticket: &crate::Ticket, app: &str) -> Result<InstalledApp, String> {
        self.execute(|service| service.installed_app(ticket, app))
    }

    #[cfg(feature = "experimental-build-activation")]
    pub fn disable_app(&mut self, ticket: &crate::Ticket, app: &str) -> Result<InstalledApp, String> {
        self.execute(|service| service.disable_app(ticket, app))
    }

    #[cfg(feature = "experimental-build-activation")]
    pub fn uninstall_retaining_data(
        &mut self, ticket: &crate::Ticket, app: &str, expected_digest: &str,
    ) -> Result<InstalledApp, String> {
        self.execute(|service| service.uninstall_retaining_data(ticket, app, expected_digest, None))
    }

    /// Restore the exact package named by the durable removal receipt.
    /// The host separately approves this action and provides the signed package.
    #[cfg(feature = "experimental-build-activation")]
    pub fn reinstall_retained_app(
        &mut self, ticket: &crate::Ticket, app: &str, package: &[u8],
        trust: &crate::recovery::TrustInput<'_>,
    ) -> Result<InstalledApp, String> {
        self.execute(|service| service.reinstall_retained_app(ticket, app, package, trust, None))
    }

    /// Remove a protected registration only after verifying its original confirmed Head.
    #[cfg(feature = "experimental-build-activation")]
    pub fn uninstall_retaining_data_experimental(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        expected_digest: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<InstalledApp, String> {
        self.execute(|service| {
            service.uninstall_retaining_data(ticket, app, expected_digest, Some((trust, head)))
        })
    }

    /// Restore the exact protected registration without publishing a new activation.
    #[cfg(feature = "experimental-build-activation")]
    pub fn reinstall_retained_app_experimental(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        package: &[u8],
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<InstalledApp, String> {
        self.execute(|service| service.reinstall_retained_app(ticket, app, package, trust, Some(head)))
    }

    /// Recheck the installed package and its original activation evidence.
    /// This does not grant page scopes or launch the application.
    #[cfg(feature = "experimental-build-activation")]
    pub fn reenable_app(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        digest: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: Option<&dyn crate::experimental_activation::ActivationHead>,
    ) -> Result<(), String> {
        self.execute(|service| service.reenable_app(ticket, app, digest, trust, head))
    }
    #[cfg(feature = "experimental-build-activation")]
    pub fn reopen_experimental(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        digest: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<Option<Vec<u8>>, String> {
        self.execute(|service| service.reopen_experimental(ticket, app, digest, trust, head))
    }
    #[cfg(feature = "experimental-build-activation")]
    pub fn begin_start_experimental(
        &mut self,
        start: &crate::Ticket,
        open: &crate::Ticket,
        app: &str,
        digest: &str,
        attempt: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<crate::recovery::PreparedStart, String> {
        self.execute(|service| {
            service.begin_start_experimental(start, open, app, digest, attempt, trust, head)
        })
    }
    #[cfg(feature = "experimental-build-activation")]
    pub fn preview_experimental(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        request: &str,
        package: &[u8],
        attested_sha256: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<(), String> {
        self.execute(|service| {
            service.preview_experimental(ticket, app, request, package, attested_sha256, trust, head)
        })
    }
    #[cfg(feature = "experimental-build-activation")]
    pub fn prepare_experimental(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<(), String> {
        self.execute(|service| {
            service.prepare_experimental(ticket, app, request, attested_sha256, trust, head)
        })
    }
    #[cfg(feature = "experimental-build-activation")]
    pub fn activate_experimental(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHeadStore,
    ) -> Result<bool, String> {
        self.execute(|service| {
            service.activate_experimental(ticket, app, request, attested_sha256, trust, head)
        })
    }
    #[cfg(all(
        feature = "experimental-build-activation",
        feature = "recovery-test-hooks"
    ))]
    pub fn activate_experimental_hook(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHeadStore,
        after_accept: impl FnOnce(),
        after_commit: impl FnOnce(),
    ) -> Result<bool, String> {
        self.execute(|service| {
            service.activate_experimental_hook(
                ticket,
                app,
                request,
                attested_sha256,
                trust,
                head,
                after_accept,
                after_commit,
            )
        })
    }
    #[cfg(feature = "experimental-build-activation")]
    pub fn confirm_experimental(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHeadStore,
    ) -> Result<bool, String> {
        self.execute(|service| {
            service.confirm_experimental(ticket, app, request, attested_sha256, trust, head)
        })
    }
    #[cfg(feature = "experimental-build-activation")]
    pub fn recover_experimental(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHeadStore,
    ) -> Result<crate::experimental_activation::RecoveryOutcome, String> {
        self.execute(|service| {
            service.recover_experimental(ticket, app, request, attested_sha256, trust, head)
        })
    }
    #[cfg(feature = "experimental-build-activation")]
    pub fn clear_experimental_fence(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
    ) -> Result<(), String> {
        self.execute(|service| {
            service.clear_experimental_fence(ticket, app, request, attested_sha256, trust, head)
        })
    }
    #[cfg(all(
        feature = "experimental-build-activation",
        feature = "recovery-test-hooks"
    ))]
    pub fn clear_experimental_fence_hook(
        &mut self,
        ticket: &crate::Ticket,
        app: &str,
        request: &str,
        attested_sha256: &str,
        trust: &crate::recovery::TrustInput<'_>,
        head: &dyn crate::experimental_activation::ActivationHead,
        before_commit: impl FnOnce(),
    ) -> Result<(), String> {
        self.execute(|service| {
            service.clear_experimental_fence_hook(
                ticket,
                app,
                request,
                attested_sha256,
                trust,
                head,
                before_commit,
            )
        })
    }
    /// One serialized host request; any error makes this host fail closed.
    /// Caller must stop side effects and explicitly recover after reconciliation.
    pub fn execute<T>(
        &mut self,
        op: impl FnOnce(&mut Service) -> Result<T, String>,
    ) -> Result<T, String> {
        if !self.ready {
            return Err("host recovery required".into());
        }
        if let Err(e) = self.check_lock() {
            self.ready = false;
            return Err(e);
        }
        let result = op(&mut self.service);
        if result.is_err() {
            self.ready = false;
            return result;
        }
        if let Err(e) = self.check_lock() {
            self.ready = false;
            return Err(e);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{policy::Scope, recovery::TrustInput};
    use nsh_package::{HostProfile, PublicKey};
    use pawko_personal_trust::{StoreAccess, accept, open_store, verify};
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::{
        env, fs,
        io::{Read, Write},
        os::unix::net::{UnixListener, UnixStream},
        process::{Command, Stdio},
    };
    const APP: &str = "com.example.pawko.planexperiment";
    fn scope(action: &str) -> Scope {
        Scope {
            user: "alice".into(),
            device: "device".into(),
            page: "page".into(),
            action: action.into(),
            task: "task".into(),
            resource: APP.into(),
        }
    }
    fn issue(h: &mut ExclusiveHost, action: &str) -> crate::Ticket {
        h.execute(|s| {
            let p = scope(action);
            s.grant(p.clone())?;
            s.authorize(p)
        })
        .unwrap()
    }
    fn digest(b: &[u8]) -> String {
        format!("{:x}", Sha256::digest(b))
    }
    fn fixture() -> (PathBuf, PublicKey, Option<Value>) {
        let p = PathBuf::from(env::var("PAWKO_HOST_PLAN").expect("PAWKO_HOST_PLAN"));
        let root =
            PublicKey::from_base64(fs::read_to_string(p.join("root.pub")).unwrap().trim()).unwrap();
        let b = fs::read(p.join("plan-1.nshpkg")).unwrap();
        let n = u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize;
        let h: Value = serde_json::from_slice(&b[12..12 + n]).unwrap();
        (p, root, h.get("capabilities").cloned())
    }
    #[test]
    #[ignore = "requires signed local PAWKO_HOST_PLAN fixture"]
    fn failed_marker_owner_crash_and_takeover() {
        let (fixture, root, approved) = fixture();
        let one = fs::read(fixture.join("plan-1.nshpkg")).unwrap();
        let two = fs::read(fixture.join("plan-2.nshpkg")).unwrap();
        if let Ok(dir) = env::var("PAWKO_EXCLUSIVE_CHILD") {
            let d = PathBuf::from(dir);
            let socket = env::var("PAWKO_EXCLUSIVE_SOCKET").unwrap();
            let mut h = ExclusiveHost::acquire(&d, "alice", "device").unwrap();
            assert!(h.execute(|_| Ok(())).is_err());
            h.recover().unwrap();
            let w = issue(&mut h, "draft.write");
            let q = issue(&mut h, "draft.enqueue");
            let r = issue(&mut h, "draft.read");
            let c = issue(&mut h, "split.calculate");
            let p = issue(&mut h, "version.preview");
            let e = issue(&mut h, "version.enable");
            let input = json!({"total":30001,"ids":["a","b","c"],"weights":[5,5,7]});
            h.execute(|s| s.save_draft(&w, APP, "original", "synthetic v2", &input.to_string()))
                .unwrap();
            h.execute(|s| s.enqueue(&q, APP, "upgrade").map(|_| ()))
                .unwrap();
            let ti = TrustInput {
                directory: &d.join("trust"),
                root: &root,
                approved: &approved,
                runtime: "0.11.1",
            };
            h.execute(|s| s.preview_candidate(&p, APP, "upgrade", &two, &digest(&two), &ti))
                .unwrap();
            let profile = HostProfile::new("0.11.1");
            let mut tr = open_store(&d.join("trust"), StoreAccess::Existing).unwrap();
            tr.add_root(root.clone());
            let old = verify(&tr, &one, "", APP, &profile, &approved).unwrap();
            h.execute(|s| {
                s.db.execute(
                    "INSERT INTO current_versions VALUES (?1,?2,?3,?4,?5,?6)",
                    rusqlite::params!["alice", APP, "base", one, old.sha256, 1],
                )
                .map(|_| ())
                .map_err(|e| e.to_string())
            })
            .unwrap();
            h.execute(|s| s.prepare_recovery(&e, APP, "upgrade", &digest(&two), &ti))
                .unwrap();
            let queued = issue(&mut h, "draft.write");
            let shared = std::sync::Arc::new(std::sync::Mutex::new(h));
            let mut owner = shared.lock().unwrap();
            owner.execute(|s|s.db.execute_batch("CREATE TRIGGER fail_gate BEFORE UPDATE ON authority_gate BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;").map_err(|e|e.to_string())).unwrap();
            let (sent, received) = std::sync::mpsc::channel();
            let worker_host = shared.clone();
            let worker = std::thread::spawn(move || {
                sent.send(()).unwrap();
                let mut host = worker_host.lock().unwrap();
                host.execute(|s| s.save_draft(&queued, APP, "queued bad", "bad", "{}"))
            });
            received.recv().unwrap();
            assert!(owner.execute(|s| s.revoke(&scope("draft.write"))).is_err());
            drop(owner);
            assert!(worker.join().unwrap().is_err());
            let mut h = shared.lock().unwrap();
            assert!(
                h.execute(|s| s.save_draft(&w, APP, "bad", "bad", "{}"))
                    .is_err()
            );
            assert!(
                h.execute(|s| s.enqueue(&q, APP, "forbidden").map(|_| ()))
                    .is_err()
            );
            assert!(
                h.execute(|s| crate::page::handle(
                    s,
                    &r,
                    &w,
                    &c,
                    APP,
                    "bad",
                    "bad",
                    &["a".into(), "b".into(), "c".into()],
                    &input,
                    true
                )
                .map(|_| ()))
                    .is_err()
            );
            assert!(
                h.execute(|s| s
                    .resume_recovery(&e, APP, "upgrade", &digest(&two), &ti)
                    .map(|_| ()))
                    .is_err()
            );
            let mut stream = UnixStream::connect(socket).unwrap();
            stream.write_all(b"F").unwrap();
            let mut b = [0];
            stream.read_exact(&mut b).unwrap();
            panic!("owner must be killed");
        }
        assert_eq!(
            digest(&one),
            env::var("PAWKO_HOST_SHA1").unwrap_or_else(|_| "09682edfa130b0b7926a046c7ce7c5a432d0741e18cffe02e724535bc80074d6".into())
        );
        assert_eq!(
            digest(&two),
            env::var("PAWKO_HOST_SHA2").unwrap_or_else(|_| "171eb9cafadee7bf1e3b221feaec685fcef8bf4b5d8c6a32ae2054f2669645fb".into())
        );
        let d = env::temp_dir().join(format!("pawko-exclusive-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let db = d.join("state.sqlite");
        drop(Service::initialize(&db, "alice", "device").unwrap());
        use std::os::unix::fs::OpenOptionsExt;
        drop(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(d.join("authority.lock"))
                .unwrap(),
        );
        let mut tr =
            open_store(&d.join("trust"), StoreAccess::AuthorizedFirstInitialization).unwrap();
        tr.add_root(root.clone());
        accept(
            &mut tr,
            &one,
            "",
            APP,
            &HostProfile::new("0.11.1"),
            &approved,
        )
        .unwrap();
        drop(tr);
        let socket = d.join("s");
        let listener = UnixListener::bind(&socket).unwrap();
        let mut child = Command::new(env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "exclusive::tests::failed_marker_owner_crash_and_takeover",
            ])
            .env("PAWKO_EXCLUSIVE_CHILD", &d)
            .env("PAWKO_EXCLUSIVE_SOCKET", &socket)
            .env("PAWKO_HOST_PLAN", &fixture)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let (mut signal, _) = listener.accept().unwrap();
        let mut b = [0];
        signal.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"F");
        assert!(ExclusiveHost::acquire(&d, "alice", "device").is_err());
        let dbread =
            rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        assert_eq!(
            dbread
                .query_row("SELECT count(*) FROM activations", [], |r| r
                    .get::<_, u32>(0))
                .unwrap(),
            0
        );
        assert!(
            dbread
                .query_row(
                    "SELECT inputs FROM drafts WHERE user='alice' AND app=?1",
                    [APP],
                    |r| r.get::<_, String>(0)
                )
                .unwrap()
                .contains("5,5,7")
        );
        drop(dbread);
        child.kill().unwrap();
        assert!(!child.wait().unwrap().success());
        let mut takeover = ExclusiveHost::acquire(&d, "alice", "device").unwrap();
        assert!(takeover.execute(|_| Ok(())).is_err());
        assert!(takeover.recover().is_err());
        assert!(takeover.execute(|_| Ok(())).is_err());
        drop(takeover);
        let dbtest = rusqlite::Connection::open(&db).unwrap();
        dbtest.execute_batch("DROP TRIGGER fail_gate").unwrap();
        drop(dbtest);
        let mut h = ExclusiveHost::acquire(&d, "alice", "device").unwrap();
        assert!(h.execute(|_| Ok(())).is_err());
        h.recover().unwrap();
        assert!(
            h.execute(|s| s.authorize(scope("draft.write")).map(|_| ()))
                .is_err()
        );
        h.recover().unwrap();
        let w = issue(&mut h, "draft.write");
        let q = issue(&mut h, "draft.enqueue");
        let e = issue(&mut h, "version.enable");
        let r = issue(&mut h, "draft.read");
        let input = h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap().2;
        assert!(input.contains("5,5,7"));
        let ti = TrustInput {
            directory: &d.join("trust"),
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        h.execute(|s| s.save_draft(&w, APP, "original", "synthetic v2", &input))
            .unwrap();
        h.execute(|s| s.enqueue(&q, APP, "upgrade").map(|_| ()))
            .unwrap();
        assert!(
            h.execute(|s| s.resume_recovery(&e, APP, "upgrade", &digest(&two), &ti))
                .unwrap()
        );
        assert!(
            !h.execute(|s| s.resume_recovery(&e, APP, "upgrade", &digest(&two), &ti))
                .unwrap()
        );
        let old = w;
        drop(h);
        let mut reopened = ExclusiveHost::acquire(&d, "alice", "device").unwrap();
        reopened.recover().unwrap();
        assert!(
            reopened
                .execute(|s| s.save_draft(&old, APP, "bad", "bad", "{}"))
                .is_err()
        );
        assert_eq!(
            reopened
                .service
                .db
                .query_row("SELECT count(*) FROM activations", [], |r| r
                    .get::<_, u32>(0))
                .unwrap(),
            1
        );
        drop(reopened);
        fs::remove_dir_all(d).unwrap();
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;
    use crate::policy::Scope;
    #[test]
    fn explicit_exclusive_legacy_migration_preserves_input() {
        use std::os::unix::fs::OpenOptionsExt;
        let d =
            std::env::temp_dir().join(format!("pawko-exclusive-migrate-{}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        drop(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(d.join("authority.lock"))
                .unwrap(),
        );
        let db = rusqlite::Connection::open(d.join("state.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE authority(id INTEGER PRIMARY KEY,user TEXT,device TEXT,generation INTEGER); INSERT INTO authority VALUES(1,'alice','device',8); CREATE TABLE authority_grants(user TEXT,device TEXT,page TEXT,action TEXT,task TEXT,resource TEXT); CREATE TABLE drafts(user TEXT,app TEXT,title TEXT,source TEXT,inputs TEXT,PRIMARY KEY(user,app)); INSERT INTO drafts VALUES('alice','app','old','old','{\"total\":30001}'); CREATE TABLE requests(user TEXT,app TEXT,request TEXT,source TEXT,digest TEXT,status TEXT,PRIMARY KEY(user,app,request));").unwrap();
        drop(db);
        assert!(ExclusiveHost::acquire(&d, "alice", "device").is_err());
        let mut host = None;
        for _ in 0..100 {
            match ExclusiveHost::migrate(&d, "alice", "device") {
                Ok(h) => {
                    host = Some(h);
                    break;
                }
                Err(e) if e == "installation already owned" => {
                    std::thread::sleep(std::time::Duration::from_millis(10))
                }
                Err(e) => panic!("migration failed: {e}"),
            }
        }
        let mut h = host.expect("installation lock remained busy");
        assert!(h.execute(|_| Ok(())).is_err());
        h.recover().unwrap();
        let scope = Scope {
            user: "alice".into(),
            device: "device".into(),
            page: "page".into(),
            action: "draft.read".into(),
            task: "task".into(),
            resource: "app".into(),
        };
        let ticket = h
            .execute(|s| {
                s.grant(scope.clone())?;
                s.authorize(scope)
            })
            .unwrap();
        assert!(
            h.execute(|s| s.open_draft(&ticket, "app"))
                .unwrap()
                .unwrap()
                .2
                .contains("30001")
        );
        assert!(ExclusiveHost::migrate(&d, "alice", "device").is_err());
        drop(h);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn replaced_lock_is_refused_before_next_request() {
        use std::os::unix::fs::OpenOptionsExt;
        let d =
            std::env::temp_dir().join(format!("pawko-exclusive-replaced-{}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        drop(Service::initialize(&d.join("state.sqlite"), "alice", "device").unwrap());
        let path = d.join("authority.lock");
        drop(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
                .unwrap(),
        );
        let mut h = ExclusiveHost::acquire(&d, "alice", "device").unwrap();
        h.recover().unwrap();
        std::fs::rename(&path, d.join("old-lock")).unwrap();
        drop(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
                .unwrap(),
        );
        assert!(h.execute(|_| Ok(())).is_err());
        assert!(h.execute(|_| Ok(())).is_err());
        drop(h);
        std::fs::remove_dir_all(d).unwrap();
    }
}
