//! Test build only. Main-thread writer, two separately bound read-only summary slots.
//! The keys, approvals and single-writer anchor below are synthetic.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use pawko_album::{
    agent::{built_in, Photo, Sort},
    policy::Permit,
    services::{album_exporter, AlbumTicket},
    session::{Authority, Session},
    task::{AlbumTaskHost, ReadPermit as ResultPermit},
    vault::NativeAlbumHost,
    WriteOutcome, WritePermit,
};
use std::{
    cell::RefCell,
    ffi::{c_char, CStr},
    fs::DirBuilder,
};

const OTHER: &str = "01234567-89ab-cdef-0123-456789abcdee";
const OP: &str = "fixture-menu-export";
const PHOTOS: [&str; 2] = [
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC",
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC",
];

fn scope(id: &str, action: &str) -> Scope {
    Scope {
        user: "fixture-user".into(),
        device: "fixture-device".into(),
        task: id.into(),
        page: if action == "task.read" {
            "task"
        } else {
            "album"
        }
        .into(),
        action: action.into(),
        resource: if action == "album.read" {
            "fixture-source"
        } else {
            "private-album"
        }
        .into(),
    }
}

// The driver runs one process at a time. A missing, pending or malformed
// anchor on resume is never repaired from a body or summary.
struct Anchor(PathBuf);
impl HeadReader for Anchor {
    fn load(&self, _: &Scope) -> Result<Option<Head>, ()> {
        let raw = fs::read(&self.0).map_err(|_| ())?;
        if raw.len() != 40 {
            return Err(());
        }
        let version = u64::from_be_bytes(raw[..8].try_into().map_err(|_| ())?);
        if version == 0 {
            return Ok(None);
        }
        let digest = raw[8..].try_into().map_err(|_| ())?;
        Ok(Some(if digest == [0; 32] {
            Head::Pending { version }
        } else {
            Head::Current { version, digest }
        }))
    }
}
impl HeadStore for Anchor {
    fn advance(&self, s: &Scope, expected: Option<&Head>, next: &Head) -> Result<(), ()> {
        if self.load(s)?.as_ref() != expected {
            return Err(());
        }
        let (version, digest) = match next {
            Head::Pending { version } => (*version, [0; 32]),
            Head::Current { version, digest } => (*version, *digest),
        };
        let slot = self.0.with_extension("next");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&slot)
            .map_err(|_| ())?;
        file.write_all(&version.to_be_bytes())
            .and_then(|_| file.write_all(&digest))
            .and_then(|_| file.sync_all())
            .map_err(|_| ())?;
        fs::rename(slot, &self.0).map_err(|_| ())?;
        File::open(self.0.parent().ok_or(())?)
            .and_then(|dir| dir.sync_all())
            .map_err(|_| ())
    }
}
fn directory(id: &str) -> PathBuf {
    std::env::temp_dir().join(format!("m02-{id}"))
}
fn anchor(id: &str) -> Anchor {
    Anchor(directory(id).join("head"))
}
fn version(id: &str) -> Result<u64, ()> {
    match anchor(id).load(&scope(id, "task.read"))? {
        Some(Head::Current { version, .. }) => Ok(version),
        _ => Err(()),
    }
}

// Hand off only a read-only metadata file, a separate key and a read-only
// head capability. Never return a receipt, photo, source path or export grant.
fn bind_summary(id: &str) -> Result<(), ()> {
    let scope = scope(id, "task.read");
    let evidence = fixture_evidence(&scope, version(id)?);
    let index = directory(id).join("index").join(format!("view_{id}"));
    let mut d = desktop().lock().map_err(|_| ())?;
    d.policy = Policy::default();
    d.policy.grant(scope.clone());
    d.view = None;
    d.host = Box::new(TestHost {
        scope,
        evidence,
        head: Box::new(anchor(id)),
        index,
        case: 4,
    });
    Ok(())
}

struct Probe<'a> {
    inner: NativeAlbumHost<'a>,
    calls: usize,
}
impl AlbumTaskHost for Probe<'_> {
    fn checkpoint(&mut self, t: &AlbumTask) -> Result<(), ()> {
        self.inner.checkpoint(t)
    }
    fn recheck(&mut self) -> bool {
        self.inner.recheck()
    }
    fn write_and_readback(&mut self, o: &str, p: WritePermit<'_>) -> Result<String, ()> {
        self.calls += 1;
        self.inner.write_and_readback(o, p)
    }
    fn readback(&mut self, o: &str, p: ResultPermit<'_>) -> Result<Option<String>, ()> {
        self.inner.readback(o, p)
    }
}

struct Album {
    task: AlbumTask,
    vault: NativeVault,
    policy: Policy,
    runtime: AlbumRuntime,
    ticket: AlbumTicket,
    preview: Vec<u8>,
    writes: usize,
}
fn photos(data: &[Vec<u8>; 2]) -> [Photo<'_>; 2] {
    [
        Photo {
            data: &data[0],
            captured_at: 0,
        },
        Photo {
            data: &data[1],
            captured_at: 1,
        },
    ]
}
impl Album {
    fn open(id: &str, new: bool) -> Result<Self, ()> {
        let root = directory(id);
        let body = root.join("body");
        let index = root.join("index");
        if new {
            for d in [&root, &body, &index] {
                DirBuilder::new().mode(0o700).create(d).map_err(|_| ())?;
            }
            let mut h = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(root.join("head"))
                .map_err(|_| ())?;
            h.write_all(&[0; 40])
                .and_then(|_| h.sync_all())
                .map_err(|_| ())?;
        }
        let read = scope(id, "task.read");
        let vault = NativeVault::open(
            File::open(&body).map_err(|_| ())?,
            [42; 32],
            read.user.clone(),
            read.device.clone(),
        )
        .map_err(|_| ())?
        .with_task_index(
            File::open(&index).map_err(|_| ())?,
            METADATA_KEY,
            read,
            Box::new(anchor(id)),
        )
        .map_err(|_| ())?;
        let mut policy = Policy::default();
        for a in [
            "cover.select",
            "export.confirm",
            "export.write",
            "album.read",
            "session.rebind",
        ] {
            policy.grant(scope(id, a));
        }
        let mut runtime = AlbumRuntime::new().ok_or(())?;
        let ticket = runtime
            .activate("画册", &policy, &scope(id, "album.read"))
            .ok_or(())?;
        let task = if new {
            let data = PHOTOS.map(|s| STANDARD.decode(s).expect("built-in test PNG"));
            let plan = built_in("original-first", 1)
                .ok_or(())?
                .prepare(
                    &photos(&data),
                    Sort::AgentDefault,
                    &policy,
                    &scope(id, "album.read"),
                )
                .ok_or(())?;
            let state = Snapshot {
                task_id: id.into(),
                owner_id: "fixture-user".into(),
                executing_device: "fixture-device".into(),
                term: 1,
                revision: 1,
                view_id: "view-first".into(),
                status: Status::Review,
                cover: 1,
                count: 2,
                confirmed: false,
                receipt: None,
            };
            AlbumTask::new_planned(
                &policy,
                &scope(id, "export.confirm"),
                state,
                Lease::new(id.into(), "original-first".into(), "round-robin".into())
                    .map_err(|_| ())?,
                2,
                "test-private-index-draft".into(),
                plan,
            )
            .map_err(|_| ())?
        } else {
            let mut t = vault.restore(id).map_err(|_| ())?;
            if t.snapshot().cover != 2 || t.snapshot().status != Status::Review {
                return Err(());
            }
            t.rebind_view(
                &policy,
                &scope(id, "session.rebind"),
                1,
                t.snapshot().revision,
                "view-reopened".into(),
                |t| vault.checkpoint(t).map_err(|_| ()),
            )
            .map_err(|_| ())?;
            t
        };
        let mut a = Self {
            task,
            vault,
            policy,
            runtime,
            ticket,
            preview: vec![],
            writes: 0,
        };
        a.preview()?;
        if id == OTHER {
            a.confirm()?;
        }
        Ok(a)
    }
    fn preview(&mut self) -> Result<(), ()> {
        let s = self.task.snapshot();
        let data = PHOTOS.map(|s| STANDARD.decode(s).expect("built-in test PNG"));
        self.preview = self
            .task
            .preview(
                &self.policy,
                &scope(&s.task_id, "export.confirm"),
                &scope(&s.task_id, "album.read"),
                s.term,
                s.revision,
                &self.task.lease().token(),
                &photos(&data),
                &album_exporter("画册").ok_or(())?,
                &RuntimeAccess {
                    runtime: &self.runtime,
                    ticket: &self.ticket,
                },
                |t| self.vault.checkpoint(t).map_err(|_| ()),
            )
            .map_err(|_| ())?;
        Ok(())
    }
    fn select(&mut self, intent: &str) -> Result<(), ()> {
        let s = self.task.snapshot();
        if intent
            != format!(
                "select|{}|{}|{}|{}|2",
                s.task_id, s.term, s.revision, s.view_id
            )
            || s.cover != 1
        {
            return Err(());
        }
        self.task
            .select_cover(
                &self.policy,
                &scope(ID, "cover.select"),
                s.term,
                s.revision,
                &self.task.lease().token(),
                2,
                &RuntimeAccess {
                    runtime: &self.runtime,
                    ticket: &self.ticket,
                },
                |t| self.vault.checkpoint(t).map_err(|_| ()),
            )
            .map_err(|_| ())?;
        self.preview()
    }
    fn confirm(&mut self) -> Result<(), ()> {
        let s = self.task.snapshot();
        self.task
            .confirm(
                &self.policy,
                &scope(&s.task_id, "export.confirm"),
                s.term,
                s.revision,
                &self.task.lease().token(),
                &RuntimeAccess {
                    runtime: &self.runtime,
                    ticket: &self.ticket,
                },
                |t| self.vault.checkpoint(t).map_err(|_| ()),
            )
            .map_err(|_| ())
    }
    fn approve(&mut self, review: &Review) -> Result<bool, ()> {
        let s = self.task.snapshot();
        let write = scope(ID, "export.write");
        // Unlike a page-provided revision, these are captured before the user
        // clicks and must all still authorize this exact review.
        if s != &review.state
            || s.status != Status::Review
            || s.cover != 2
            || !self.policy.current(&review.grant, &write)
            || self.task.lease().check(&review.token).is_err()
        {
            return Ok(false);
        }
        self.confirm()?;
        let inner = NativeAlbumHost::new(
            &self.vault,
            &self.policy,
            write.clone(),
            &self.task,
            OP.into(),
            std::mem::take(&mut self.preview),
        )
        .map_err(|_| ())?;
        let digest = inner.digest().to_owned();
        let mut host = Probe { inner, calls: 0 };
        let outcome = self.task.execute(
            &self.policy,
            &write,
            1,
            self.task.snapshot().revision,
            &review.token,
            OP,
            &digest,
            &RuntimeAccess {
                runtime: &self.runtime,
                ticket: &self.ticket,
            },
            &mut host,
        );
        self.writes += host.calls;
        if outcome != WriteOutcome::Written || self.writes != 1 {
            return Err(());
        }
        Ok(true)
    }
    // Separate from task.read. Only the writer verifies the encrypted HTML.
    fn verify_output(&mut self) -> Result<Value, ()> {
        let auth_scope = scope(ID, "export.reconcile");
        // Separate, simulated delivery approval. The metadata-only driver has no Album at all.
        if self.policy.authorize(&auth_scope).is_none() {
            return Err(());
        }
        let ticket = self
            .runtime
            .activate_recovery("画册", &self.policy, &auth_scope)
            .ok_or(())?;
        let mut auth = MockRead(fixture_evidence(&auth_scope, version(ID)?));
        let session = Session::bind(&mut auth, &auth_scope).map_err(|_| ())?;
        let s = self.task.snapshot();
        let digest = &s.receipt.as_ref().ok_or(())?.digest;
        let data = self
            .task
            .deliver_result(
                &self.policy,
                &auth_scope,
                1,
                s.revision,
                &self.task.lease().token(),
                &RuntimeAccess {
                    runtime: &self.runtime,
                    ticket: &ticket,
                },
                &session,
                &mut auth,
                |p| self.vault.read_result(ID, OP, digest, p).map_err(|_| ()),
            )
            .map_err(|_| ())?;
        let html = std::str::from_utf8(&data).map_err(|_| ())?;
        if !html.contains("封面 · 第 2 张")
            || html.matches(PHOTOS[0]).count() != 1
            || html.matches(PHOTOS[1]).count() != 1
            || !matches!((html.find(PHOTOS[1]),html.find(PHOTOS[0])),(Some(a),Some(b)) if a<b)
        {
            return Err(());
        }
        let (_, image) = html.split_once("src=\"data:image/png;base64,").ok_or(())?;
        let (cover, _) = image.split_once('"').ok_or(())?;
        if cover != PHOTOS[1] {
            return Err(());
        }
        Ok(
            json!({"snapshot":s,"preview_data_uri":format!("data:image/png;base64,{}",cover),
                  "result_label":"已回读唯一导出 · 第二张在前"}),
        )
    }
}
// Result delivery is a distinct mock session, not a task.read permit.
struct MockRead(Evidence);
impl Authority for MockRead {
    fn current(&mut self, s: &Scope) -> Option<Evidence> {
        (s == &self.0.scope).then(|| self.0.clone())
    }
}
struct Review {
    state: Snapshot,
    grant: Permit,
    token: pawko_album::handoff::Token,
}
#[derive(Default)]
struct Trial {
    album: Option<Album>,
    reviews: std::collections::HashMap<u64, Review>,
}
thread_local! {static TRIAL:RefCell<Trial>=RefCell::new(Trial::default());}
impl Trial {
    fn call(&mut self, op: &str) -> Result<Value, ()> {
        match op {
            "setup" => {
                Album::open(OTHER, true)?;
                self.album = Some(Album::open(ID, true)?);
            }
            "resume" => self.album = Some(Album::open(ID, false)?),
            "invalidate" => {
                self.album = None;
                self.reviews.clear();
            }
            "first" => bind_summary(ID)?,
            "second" => bind_summary(OTHER)?,
            "result-denied" => {
                if self
                    .album
                    .as_mut()
                    .is_some_and(|album| album.verify_output().is_ok())
                {
                    return Err(());
                }
                return Ok(json!({"denied":true}));
            }
            "version" => {
                return Ok(json!({
                    "head": version(ID)?,
                    "other": version(OTHER)?,
                    "writes": self.album.as_ref().map_or(0, |a| a.writes)
                }))
            }
            _ => {
                let album = self.album.as_mut().ok_or(())?;
                match op {
                    "bind" => {
                        if album.task.snapshot().cover != 2
                            || album.task.snapshot().status != Status::Review
                        {
                            return Err(());
                        }
                        let review = Review {
                            state: album.task.snapshot().clone(),
                            grant: album
                                .policy
                                .authorize(&scope(ID, "export.write"))
                                .ok_or(())?,
                            token: album.task.lease().token(),
                        };
                        let id = crate::NEXT.fetch_add(1, Ordering::Relaxed);
                        self.reviews.insert(id, review);
                        return Ok(json!({"ticket":id}));
                    }
                    "revoke" => album.policy.revoke(&scope(ID, "export.write")),
                    "renew" => {
                        album.policy.grant(scope(ID, "export.write"));
                    }
                    "grant-result" => {
                        album.policy.grant(scope(ID, "export.reconcile"));
                    }
                    "result" => return album.verify_output(),
                    "review" => {
                        if album.task.snapshot().status != Status::Review {
                            return Err(());
                        }
                        let s = album.task.snapshot();
                        return Ok(
                            json!({"snapshot":s,"preview_data_uri":format!("data:image/png;base64,{}",PHOTOS[(s.cover-1) as usize])}),
                        );
                    }
                    text if text.starts_with("select|") => album.select(text)?,
                    text if text.starts_with("approve:") => {
                        let id = text
                            .strip_prefix("approve:")
                            .ok_or(())?
                            .parse::<u64>()
                            .map_err(|_| ())?;
                        let accepted = match self.reviews.get(&id) {
                            Some(review) => album.approve(review)?,
                            None => false,
                        };
                        return Ok(json!({"accepted":accepted}));
                    }
                    _ => return Err(()),
                }
            }
        }
        Ok(json!({"ok":true}))
    }
}
#[no_mangle]
pub unsafe extern "C" fn pawko_test_album_entries(
    op: *const c_char,
    out: *mut u8,
    capacity: usize,
) -> usize {
    if op.is_null() || out.is_null() {
        return 0;
    }
    let Ok(command) = unsafe { CStr::from_ptr(op) }.to_str() else {
        return 0;
    };
    TRIAL.with(|v| {
        let Ok(mut t) = v.try_borrow_mut() else {
            return 0;
        };
        let Ok(result) = t.call(command) else {
            return 0;
        };
        let Ok(bytes) = serde_json::to_vec(&result) else {
            return 0;
        };
        if bytes.len() > capacity {
            return 0;
        }
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
        }
        bytes.len()
    })
}
