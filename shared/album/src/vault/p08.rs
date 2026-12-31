//! P08 isolated handoff. The external stdio harness requires an explicit debug feature.
#[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
pub(super) mod isolated;

use super::{NativeAlbumHost, NativeVault};
use crate::{
    discovery::{discover, RemoteReport, Selection},
    handoff::{Lease, Write},
    lifecycle::{AlbumLifecycle, RemoteDependency, RemoteObservation, State},
    mock_auth::{MockAuth, Response},
    policy::{Permit, Policy, Scope},
    services::{
        album_exporter, built_in_album_declarations, AlbumRuntime, Location, Registry,
        RuntimeAccess,
    },
    session::{Authority, Evidence, Session},
    task::{AlbumTask, AlbumTaskHost, ReadPermit},
    Snapshot, Status, WriteOutcome, WritePermit,
};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine as _,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Write as _},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
};

#[cfg(test)]
use std::{fs::File, path::Path};

const ID: &str = "01234567-89ab-cdef-0123-456789abcdef";
const OP: &str = "p08-synthetic-second-cover";
const MAC: &str = "fixture-mac";
const PHONE: &str = "fixture-phone";
const EXPORTER: &str = "画册";
const FILES: [&str; 2] = ["red.png", "blue.png"];
const RED: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
const BLUE: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC";

fn scope(device: &str, action: &str, resource: &str) -> Scope {
    Scope {
        user: "fixture-user".into(),
        device: device.into(),
        page: "album".into(),
        action: action.into(),
        task: ID.into(),
        resource: resource.into(),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    pub executor: String,
    pub package: String,
    pub interface: u32,
    pub package_version: String,
    pub required: [&'static str; 2],
    pub cover: u32,
    pub online: bool,
}

impl Offer {
    /// Trusted synthetic inventory. No photo data is inspected here.
    pub(crate) fn inspect(online: bool) -> Self {
        let mut declarations = built_in_album_declarations();
        let remote = declarations.remove(
            declarations
                .iter()
                .position(|entry| entry.service.package == EXPORTER)
                .unwrap(),
        );
        let cap = remote.service.capability.clone();
        let choice = Selection {
            capability: cap.clone(),
            package: EXPORTER.into(),
            location: Location::Remote(MAC.into()),
        };
        let report = RemoteReport {
            device: MAC.into(),
            services: vec![remote],
            observed: if online {
                HashMap::from([(cap.clone(), EXPORTER.into())])
            } else {
                HashMap::new()
            },
        };
        let inventory = discover(&declarations, &HashMap::new(), &[report], Some(&choice)).unwrap();
        assert!(!inventory
            .iter()
            .any(|e| e.installed_locally && e.declaration.service.package == EXPORTER));
        let entry = inventory.iter().find(|e| e.selected).unwrap();
        assert!(!entry.installed_locally);
        assert_eq!(entry.actual, online.then_some(true));
        let Location::Remote(executor) = &entry.declaration.location else {
            panic!("expected remote exporter")
        };
        assert!(entry.declaration.enabled && entry.declaration.compatible);
        let local = &declarations[0].service;
        let mut registry = Registry::default();
        registry.register(local.clone()).unwrap();
        let dep = RemoteDependency {
            device: executor.clone(),
            capability: cap.clone(),
            observed: if online {
                RemoteObservation::Online
            } else {
                RemoteObservation::Offline
            },
        };
        let mut lifecycle =
            AlbumLifecycle::new(&local.package, cap.clone(), vec![dep.clone()]).unwrap();
        let bindings = HashMap::from([(cap.clone(), local.package.clone())]);
        assert_eq!(
            lifecycle.refresh(
                &registry,
                &bindings,
                &HashSet::new(),
                &Policy::default(),
                &scope(PHONE, "album.read", "fixture-source")
            ),
            &State::WaitingRemote(dep)
        );
        assert_eq!(lifecycle.starts(), 0);
        Self {
            executor: executor.clone(),
            package: entry.declaration.service.package.clone(),
            interface: cap.version,
            package_version: entry.declaration.package_version.clone(),
            required: FILES,
            cover: 2,
            online,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Reply {
    Waiting,
    Denied,
    Unknown,
    Verified(String),
}

#[derive(Default, Debug)]
pub(crate) struct Calls {
    pub files: Vec<String>,
    pub payload_bytes: usize,
    pub wire_bytes: usize,
    pub submissions: usize,
    pub probes: usize,
    pub query_bytes: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    task: String,
    operation: String,
    executor: String,
    package: String,
    interface: u32,
    package_version: String,
    cover: u32,
    photos: Vec<(String, Vec<u8>)>,
}

pub(crate) struct FileGrant {
    read: Permit,
    transfer: Permit,
}
fn grants(name: &str) -> (Scope, Scope) {
    let read = scope(PHONE, "album.read", name);
    let send = scope(
        PHONE,
        "album.transfer",
        &format!("{MAC}/{EXPORTER}/{OP}/{name}"),
    );
    (read, send)
}

pub(crate) struct Phone {
    offer: Offer,
    policy: Policy,
    source: PathBuf,
    paired: bool,
    pending: bool,
    receipt: Option<String>,
    pub calls: Calls,
}

impl Phone {
    pub(crate) fn new(offer: Offer, source: PathBuf) -> Self {
        let mut policy = Policy::default();
        fs::create_dir(&source).unwrap();
        for (name, data) in [(FILES[0], RED), (FILES[1], BLUE), ("excluded.png", RED)] {
            policy.grant(grants(name).0);
            let path = source.join(name);
            fs::write(&path, STANDARD.decode(data).unwrap()).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
        }
        Self {
            offer,
            policy,
            source,
            paired: true,
            pending: false,
            receipt: None,
            calls: Calls::default(),
        }
    }
    pub(crate) fn consent(&mut self, approved: &[&str]) -> HashMap<String, FileGrant> {
        let mut grants_by_file = HashMap::new();
        for &name in approved {
            let (read, send) = grants(name);
            self.policy.grant(send.clone());
            grants_by_file.insert(
                name.into(),
                FileGrant {
                    read: self.policy.authorize(&read).unwrap(),
                    transfer: self.policy.authorize(&send).unwrap(),
                },
            );
        }
        grants_by_file
    }
    #[cfg(test)]
    pub(crate) fn request(
        &mut self,
        root: &Path,
        permissions: &HashMap<String, FileGrant>,
    ) -> Reply {
        self.dispatch(permissions, |wire, lost| invoke(root, wire, lost))
    }

    fn dispatch(
        &mut self,
        permissions: &HashMap<String, FileGrant>,
        relay: impl FnOnce(&[u8], bool) -> Reply,
    ) -> Reply {
        if !self.paired || !self.offer.online {
            return Reply::Waiting;
        }
        if self.offer.executor != MAC
            || self.offer.package != EXPORTER
            || self.offer.interface != 1
            || self.offer.package_version != album_exporter(EXPORTER).unwrap().package_version
            || self.offer.cover != 2
            || self.offer.required != FILES
        {
            return Reply::Denied;
        }
        if let Some(receipt) = &self.receipt {
            return Reply::Verified(receipt.clone());
        }
        if self.pending {
            self.calls.probes += 1;
            let query = query_bytes();
            self.calls.query_bytes += query.len();
            let result = relay(&query, false);
            if let Reply::Verified(digest) = &result {
                self.receipt = Some(digest.clone());
            }
            return result;
        }
        // Check the complete set under the host lock before constructing any payload.
        for name in self.offer.required {
            let (read, send) = grants(name);
            let Some(grant) = permissions.get(name) else {
                return Reply::Denied;
            };
            if !self.policy.current(&grant.read, &read)
                || !self.policy.current(&grant.transfer, &send)
            {
                return Reply::Denied;
            }
        }
        let mut photos = Vec::new();
        for name in self.offer.required {
            let data = fs::read(self.source.join(name)).unwrap();
            self.calls.payload_bytes += data.len();
            self.calls.files.push(name.into());
            photos.push((name.into(), data));
        }
        let wire = serde_json::to_vec(&Delivery {
            task: ID.into(),
            operation: OP.into(),
            executor: self.offer.executor.clone(),
            package: self.offer.package.clone(),
            interface: self.offer.interface,
            package_version: self.offer.package_version.clone(),
            cover: self.offer.cover,
            photos,
        })
        .unwrap();
        self.calls.wire_bytes += wire.len();
        self.calls.submissions += 1;
        self.pending = true;
        relay(&wire, true)
    }
}

fn query_bytes() -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"query":OP,"task":ID,"executor":MAC})).unwrap()
}

#[cfg(test)]
const CHILD: &str = "PAWKO_P08_LOCAL_RECEIVER";
#[cfg(test)]
const PARENT: &str = "PAWKO_P08_LOCAL_PARENT";
const LOST: i32 = 73;
#[cfg(test)]
fn invoke(root: &Path, wire: &[u8], lose_reply: bool) -> Reply {
    use std::process::{Command, Stdio};
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "vault::p08::tests::mac_receiver", "--nocapture"])
        .env(CHILD, root)
        .env(PARENT, std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    child.stdin.take().unwrap().write_all(wire).unwrap();
    let output = child.wait_with_output().unwrap();
    let log = String::from_utf8(output.stderr).unwrap();
    let callbacks = log
        .lines()
        .filter(|s| s.starts_with("P08 mac_pid="))
        .collect::<Vec<_>>();
    assert_eq!(callbacks.len(), 1, "unexpected receiver calls {log}");
    assert!(callbacks[0].contains(&format!("mac_pid={pid} operation={OP} ")));
    assert!(callbacks[0].contains(if lose_reply {
        "write_calls=1 receipt=lost"
    } else {
        "write_calls=0"
    }));
    for line in log.lines().filter(|s| s.starts_with("P08 ")) {
        eprintln!("{line}");
    }
    if lose_reply {
        assert_eq!(output.status.code(), Some(LOST), "receiver {pid} {log}");
        return Reply::Unknown;
    }
    assert!(output.status.success(), "receiver {pid} {log}");
    if callbacks[0].contains("unresolved=true") {
        assert!(!log.lines().any(|s| s.starts_with("P08 verified=")));
        return Reply::Unknown;
    }
    let digest = log
        .lines()
        .find_map(|s| s.strip_prefix("P08 verified="))
        .unwrap();
    assert_eq!(digest.len(), 43);
    Reply::Verified(digest.into())
}

/// Forward the fenced write into the real encrypted host, then lose the receipt.
struct Disconnect<'a>(NativeAlbumHost<'a>);
impl AlbumTaskHost for Disconnect<'_> {
    fn checkpoint(&mut self, task: &AlbumTask) -> Result<(), ()> {
        self.0.checkpoint(task)
    }
    fn recheck(&mut self) -> bool {
        self.0.recheck()
    }
    fn write_and_readback(&mut self, op: &str, permit: WritePermit<'_>) -> Result<String, ()> {
        let _digest = self.0.write_and_readback(op, permit)?;
        eprintln!(
            "P08 mac_pid={} operation={op} write_calls=1 receipt=lost",
            std::process::id()
        );
        std::process::exit(LOST)
    }
    fn readback(&mut self, _: &str, _: ReadPermit<'_>) -> Result<Option<String>, ()> {
        panic!("first dispatch cannot reconcile")
    }
}

#[cfg(test)]
fn submit(vault: &NativeVault, wire: &[u8]) {
    export(vault, delivery(wire).unwrap(), Export::LoseReceipt);
}

#[cfg_attr(not(feature = "experimental-p08-fixture"), allow(dead_code))]
enum Export {
    Review,
    Approve(String),
    LoseReceipt,
}

fn delivery(bytes: &[u8]) -> std::io::Result<Delivery> {
    use super::invalid;
    let request: Delivery = serde_json::from_slice(bytes)?;
    if serde_json::to_vec(&request)? != bytes
        || request.task != ID
        || request.executor != MAC
        || request.operation != OP
        || request.package != EXPORTER
        || request.interface != 1
        || request.package_version != album_exporter(EXPORTER).unwrap().package_version
        || request.cover != 2
        || request.photos.len() != FILES.len()
        || request
            .photos
            .iter()
            .enumerate()
            .any(|(i, (name, data))| name != FILES[i] || STANDARD.encode(data) != [RED, BLUE][i])
    {
        return Err(invalid());
    }
    Ok(request)
}

fn export(vault: &NativeVault, request: Delivery, mode: Export) -> String {
    use crate::agent::{built_in, Photo, Sort};
    let mut policy = Policy::default();
    let confirm = scope(MAC, "export.confirm", "private-album");
    let write = scope(MAC, "export.write", "private-album");
    let read = scope(MAC, "album.read", "received-selection");
    for grant in [&confirm, &write, &read] {
        policy.grant(grant.clone());
    }
    let photos: Vec<_> = request
        .photos
        .iter()
        .enumerate()
        .map(|(index, (_, bytes))| Photo {
            data: bytes,
            captured_at: index as i64,
        })
        .collect();
    let agent = built_in("original-first", 1).unwrap();
    let plan = agent
        .prepare(&photos, Sort::AgentDefault, &policy, &read)
        .unwrap();
    let state = Snapshot {
        task_id: ID.into(),
        owner_id: "fixture-user".into(),
        executing_device: MAC.into(),
        term: 1,
        revision: 1,
        view_id: "mac-review".into(),
        status: Status::Review,
        cover: request.cover,
        count: photos.len() as u32,
        confirmed: false,
        receipt: None,
    };
    let new_task = || {
        AlbumTask::new_planned(
            &policy,
            &confirm,
            state,
            Lease::new(ID.into(), "original-first".into(), "round-robin".into()).unwrap(),
            2,
            "合成旅行草稿".into(),
            plan,
        )
        .unwrap()
    };
    let mut runtime = AlbumRuntime::new().unwrap();
    let ticket = runtime.activate(EXPORTER, &policy, &read).unwrap();
    let access = RuntimeAccess {
        runtime: &runtime,
        ticket: &ticket,
    };
    let mut task;
    let token = match vault.restore(ID) {
        Ok(previous) => {
            assert_eq!(previous.snapshot().status, Status::Review);
            task = previous;
            let rebind = scope(MAC, "session.rebind", "private-album");
            policy.grant(rebind.clone());
            let rev = task.snapshot().revision;
            task.rebind_view(&policy, &rebind, 1, rev, format!("review-{rev}"), |next| {
                vault.checkpoint(next).map_err(|_| ())
            })
            .unwrap()
        }
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && matches!(mode, Export::Review | Export::LoseReceipt) =>
        {
            task = new_task();
            task.lease().token()
        }
        _ => panic!("missing or invalid review"),
    };
    let revision = task.snapshot().revision;
    let html = task
        .preview(
            &policy,
            &confirm,
            &read,
            1,
            revision,
            &token,
            &photos,
            &album_exporter(EXPORTER).unwrap(),
            &access,
            |t| vault.checkpoint(t).map_err(|_| ()),
        )
        .unwrap();
    assert!(!task.snapshot().confirmed);
    let digest = URL_SAFE_NO_PAD.encode(Sha256::digest(&html));
    if matches!(mode, Export::Review) {
        return digest;
    }
    if let Export::Approve(expected) = &mode {
        assert_eq!(&digest, expected);
    }
    #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
    let retired = if task.lease().agent() == "date-first" {
        let saved = isolated::load(vault, "original-agent").unwrap().unwrap();
        let old: crate::handoff::Token = serde_json::from_slice(&saved).unwrap();
        assert_eq!(
            task.confirm(
                &policy,
                &confirm,
                1,
                revision + 1,
                &old,
                &access,
                |_| panic!("old confirmation")
            ),
            Err(crate::task::TaskError::Stale)
        );
        Some(old)
    } else {
        None
    };
    let mut auth = MockAuth::default();
    let grant = auth
        .challenge(&policy, &write, OP, Response::Approved)
        .unwrap();
    assert!(grant.current(&policy, &write, OP));
    task.confirm(&policy, &confirm, 1, revision + 1, &token, &access, |t| {
        vault.checkpoint(t).map_err(|_| ())
    })
    .unwrap();
    let mut inner =
        NativeAlbumHost::new(vault, &policy, write.clone(), &task, OP.into(), html).unwrap();
    assert_eq!(inner.digest(), digest);
    assert!(grant.current(&policy, &write, OP));
    #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
    if let Some(old) = retired {
        assert_eq!(
            task.execute(
                &policy,
                &write,
                1,
                revision + 2,
                &old,
                OP,
                &digest,
                &access,
                &mut inner
            ),
            WriteOutcome::Denied
        );
        eprintln!("P03 stale_agent_write=denied");
    }
    let mut scheduler = crate::scheduler::built_in(task.lease().scheduler(), 1).unwrap();
    assert_eq!(
        scheduler.choose(&[crate::scheduler::Candidate {
            task: &task,
            priority: 1
        }]),
        Some(0)
    );
    let result = if matches!(mode, Export::LoseReceipt) {
        task.execute(
            &policy,
            &write,
            1,
            revision + 2,
            &token,
            OP,
            &digest,
            &access,
            &mut Disconnect(inner),
        )
    } else {
        task.execute(
            &policy,
            &write,
            1,
            revision + 2,
            &token,
            OP,
            &digest,
            &access,
            &mut inner,
        )
    };
    assert_eq!(result, WriteOutcome::Written);
    digest
}

struct TestAuthority(Scope);
impl Authority for TestAuthority {
    fn current(&mut self, scope: &Scope) -> Option<Evidence> {
        if scope != &self.0 {
            return None;
        }
        Some(Evidence {
            scope: scope.clone(),
            session_id: "synthetic-session".into(),
            grant_id: "synthetic-result".into(),
            grant_source: "fixture".into(),
            grant_generation: 1,
            expires_at: 20,
            now: 10,
            checkpoint_version: 1,
            trusted_version: 1,
        })
    }
}

fn probe(vault: &NativeVault) -> Option<String> {
    let mut task = vault.restore(ID).unwrap();
    let mut policy = Policy::default();
    let write = scope(MAC, "export.write", "private-album");
    let reconcile = scope(MAC, "export.reconcile", "private-album");
    let rebind = scope(MAC, "session.rebind", "private-album");
    for grant in [&write, &reconcile, &rebind] {
        policy.grant(grant.clone());
    }
    assert!(policy
        .authorize(&scope(MAC, "album.read", "received-selection"))
        .is_none());
    let revision = task.snapshot().revision;
    let token = task
        .rebind_view(
            &policy,
            &rebind,
            1,
            revision,
            format!("reopened-{}", std::process::id()),
            |next| vault.checkpoint(next).map_err(|_| ()),
        )
        .unwrap();
    let mut runtime = AlbumRuntime::new().unwrap();
    let ticket = runtime
        .activate_recovery(EXPORTER, &policy, &reconcile)
        .unwrap();
    let access = RuntimeAccess {
        runtime: &runtime,
        ticket: &ticket,
    };
    let mut reads = 0;
    match task.lease().write() {
        Write::Submitted { operation, .. } if operation == OP => {
            let mut host =
                NativeAlbumHost::recover(vault, &policy, write.clone(), &task, OP.into(), &access)
                    .unwrap();
            let rev = task.snapshot().revision;
            reads += 1;
            match task.reconcile(&policy, &write, 1, rev, &token, &access, &mut host) {
                WriteOutcome::Written => {}
                WriteOutcome::Unknown => {
                    assert!(task.snapshot().receipt.is_none());
                    assert!(matches!(task.lease().write(), Write::Submitted { .. }));
                    eprintln!("P08 mac_pid={} operation={OP} reconcile_reads={reads} delivery_reads=0 write_calls=0 unresolved=true",std::process::id());
                    return None;
                }
                other => panic!("unexpected recovery status {other:?}"),
            }
        }
        Write::Verified { operation, .. } if operation == OP => {}
        _ => panic!("unexpected operation or missing journal"),
    }
    assert_eq!(task.snapshot().status, Status::Done);
    let digest = task.snapshot().receipt.as_ref().unwrap().digest.clone();
    let mut authority = TestAuthority(reconcile.clone());
    let session = Session::bind(&mut authority, &reconcile).unwrap();
    let html = task
        .deliver_result(
            &policy,
            &reconcile,
            1,
            task.snapshot().revision,
            &token,
            &access,
            &session,
            &mut authority,
            |permit| vault.read_result(ID, OP, &digest, permit).map_err(|_| ()),
        )
        .ok()?;
    assert_eq!(
        URL_SAFE_NO_PAD.encode(Sha256::digest(html.as_slice())),
        digest
    );
    let text = std::str::from_utf8(&html).unwrap();
    assert!(text.contains("封面 · 第 2 张"));
    assert!(text.find(BLUE).unwrap() < text.find(RED).unwrap());
    assert_eq!(text.matches("<figure>").count(), 2);
    assert_eq!(text.matches("data:image/png;base64,").count(), 2);
    assert_eq!(text.matches(RED).count(), 1);
    assert_eq!(text.matches(BLUE).count(), 1);
    eprintln!("P08 mac_pid={} operation={OP} reconcile_reads={reads} delivery_reads=1 write_calls=0 cover=2 html_bytes={}",std::process::id(),html.len());
    eprintln!("P08 verified={digest}");
    Some(digest)
}

#[cfg(test)]
pub(crate) mod supervised;

#[cfg(test)]
mod tests {
    use super::*;
    fn originals(dir: &Path) -> Vec<(String, Vec<u8>, u64)> {
        use std::os::unix::fs::MetadataExt;
        let mut items: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| {
                let file = entry.unwrap();
                let meta = file.metadata().unwrap();
                assert_eq!(meta.mode() & 0o222, 0);
                (
                    file.file_name().into_string().unwrap(),
                    fs::read(file.path()).unwrap(),
                    meta.ino(),
                )
            })
            .collect();
        items.sort();
        items
    }
    struct Room(PathBuf);
    impl Room {
        fn new() -> Self {
            let mut nonce = [0u8; 16];
            getrandom::fill(&mut nonce).unwrap();
            let path = std::env::temp_dir().join(format!(
                "pawko-p08-{}-{:032x}",
                std::process::id(),
                u128::from_be_bytes(nonce)
            ));
            fs::create_dir(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            fs::create_dir(path.join("mac")).unwrap();
            fs::set_permissions(path.join("mac"), fs::Permissions::from_mode(0o700)).unwrap();
            Self(path)
        }
    }
    impl Drop for Room {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn mac_receiver() {
        let Some(root) = std::env::var_os(CHILD) else {
            return;
        };
        let root = PathBuf::from(root);
        let pid = std::env::var(PARENT).unwrap().parse::<u32>().unwrap();
        assert_eq!(pid, unsafe { libc::getppid() } as u32);
        assert_eq!(root.file_name().unwrap(), "mac");
        let base = root.parent().unwrap();
        assert_eq!(base.parent(), Some(std::env::temp_dir().as_path()));
        assert!(base
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(&format!("pawko-p08-{pid}-")));
        let mut wire = Vec::new();
        std::io::stdin().take(4097).read_to_end(&mut wire).unwrap();
        assert!(wire.len() <= 4096);
        let vault = NativeVault::open(
            File::open(&root).unwrap(),
            [27; 32],
            "fixture-user".into(),
            MAC.into(),
        )
        .unwrap();
        if wire == query_bytes() {
            probe(&vault);
        } else {
            assert!(fs::read_dir(&root).unwrap().next().is_none());
            submit(&vault, &wire);
        }
    }

    #[test]
    fn pairing_online_and_partial_or_revoked_grants_move_nothing() {
        let room = Room::new();
        let mut phone = Phone::new(Offer::inspect(true), room.0.join("phone"));
        let source_before = originals(&phone.source);
        assert_eq!(phone.offer.executor, MAC);
        assert_eq!(phone.offer.package_version, "1.0.0");
        assert_eq!(phone.offer.required, FILES);
        assert_eq!(
            phone.request(&room.0.join("mac"), &HashMap::new()),
            Reply::Denied
        );
        let partial = phone.consent(&[FILES[0]]);
        assert_eq!(phone.request(&room.0.join("mac"), &partial), Reply::Denied);
        let mut grants = phone.consent(&FILES);
        phone.policy.revoke(&super::grants(FILES[1]).1);
        phone.policy.grant(super::grants(FILES[1]).1);
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Denied);
        grants = phone.consent(&FILES);
        phone.policy.revoke(&super::grants(FILES[0]).0);
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Denied);
        phone.policy.grant(super::grants(FILES[0]).0);
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Denied);
        grants = phone.consent(&FILES);
        phone.offer.online = false;
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Waiting);
        phone.offer.online = true;
        phone.paired = false;
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Waiting);
        phone.paired = true;
        phone.offer.package_version = "2.0.0".into();
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Denied);
        phone.offer = Offer::inspect(true);
        phone.offer.executor = "cloud".into();
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Denied);
        assert_eq!(
            (
                phone.calls.submissions,
                phone.calls.probes,
                phone.calls.payload_bytes,
                phone.calls.wire_bytes
            ),
            (0, 0, 0, 0)
        );
        assert!(phone.calls.files.is_empty());
        assert!(fs::read_dir(room.0.join("mac")).unwrap().next().is_none());
        assert_eq!(originals(&phone.source), source_before);
        assert_eq!(phone.calls.query_bytes, 0);
        eprintln!("P08 denied phone_pid={} paired_online=true selected=fixture-mac required=red.png,blue.png payload_bytes=0 wire_bytes=0 submissions=0 target_files=0",std::process::id());
    }

    #[test]
    fn missing_output_stays_unknown_without_retransmission() {
        let room = Room::new();
        let mac = room.0.join("mac");
        let mut phone = Phone::new(Offer::inspect(true), room.0.join("phone"));
        let grants = phone.consent(&FILES);
        assert_eq!(phone.request(&mac, &grants), Reply::Unknown);
        let first = phone.calls.wire_bytes;
        fs::remove_file(mac.join(format!("out_{ID}"))).unwrap();
        for _ in 0..2 {
            assert_eq!(phone.request(&mac, &grants), Reply::Unknown);
        }
        assert_eq!(
            (
                phone.calls.submissions,
                phone.calls.probes,
                phone.calls.wire_bytes
            ),
            (1, 2, first)
        );
        assert!(!mac.join(format!("out_{ID}")).exists());
        eprintln!("P08 missing=unknown submits={} probes={} extra_payload_bytes=0 outputs_after_removal=0",phone.calls.submissions,phone.calls.probes);
    }

    #[test]
    fn approved_handoff_reopens_and_reconciles_one_encrypted_second_cover() {
        let room = Room::new();
        let mut phone = Phone::new(Offer::inspect(false), room.0.join("phone"));
        let source_before = originals(&phone.source);
        let grants = phone.consent(&FILES);
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Waiting);
        assert_eq!(phone.calls.wire_bytes, 0);
        phone.offer = Offer::inspect(true);
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Unknown);
        assert_eq!(phone.calls.files, FILES);
        assert_eq!(
            phone.calls.payload_bytes,
            STANDARD.decode(RED).unwrap().len() + STANDARD.decode(BLUE).unwrap().len()
        );
        let sealed = fs::read(room.0.join("mac").join(format!("out_{ID}"))).unwrap();
        let before = phone.calls.wire_bytes;
        let checkpoint = NativeVault::open(
            File::open(room.0.join("mac")).unwrap(),
            [27; 32],
            "fixture-user".into(),
            MAC.into(),
        )
        .unwrap();
        let pending = checkpoint.restore(ID).unwrap();
        assert!(matches!(pending.lease().write(),Write::Submitted{operation,..} if operation==OP));
        assert!(pending.snapshot().receipt.is_none());
        drop(checkpoint);
        phone.offer.online = false;
        assert_eq!(phone.request(&room.0.join("mac"), &grants), Reply::Waiting);
        phone.offer.online = true;
        for file in FILES {
            phone.policy.revoke(&super::grants(file).1);
        }
        let result = phone.request(&room.0.join("mac"), &HashMap::new());
        assert!(matches!(result, Reply::Verified(_)));
        assert_eq!(phone.request(&room.0.join("mac"), &HashMap::new()), result);
        assert_eq!(
            (
                phone.calls.submissions,
                phone.calls.probes,
                phone.calls.wire_bytes
            ),
            (1, 1, before)
        );
        assert_eq!(phone.calls.query_bytes, query_bytes().len());
        assert_eq!(invoke(&room.0.join("mac"), &query_bytes(), false), result);
        assert_eq!(originals(&phone.source), source_before);
        assert_eq!(
            fs::read(room.0.join("mac").join(format!("out_{ID}"))).unwrap(),
            sealed
        );
        assert_eq!(
            fs::read_dir(room.0.join("mac"))
                .unwrap()
                .filter_map(Result::ok)
                .filter(|f| f.file_name().to_string_lossy().starts_with("out_"))
                .count(),
            1
        );
        eprintln!("P08 phone_pid={} executor={} package={} interface={} package_version={} files={:?} png_bytes={} wire_bytes={} submits={} probes={} encrypted_bytes={} outputs=1 query_bytes={} duplicate_probe_bytes={} fixture_source_unchanged=true",std::process::id(),phone.offer.executor,phone.offer.package,phone.offer.interface,phone.offer.package_version,phone.calls.files,phone.calls.payload_bytes,phone.calls.wire_bytes,phone.calls.submissions,phone.calls.probes,sealed.len(),phone.calls.query_bytes,query_bytes().len());
    }
}
