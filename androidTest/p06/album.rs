//! One local executor. The session mutex serializes controls with the synchronous write.
use crate::session::scope;
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use pawko_album::{
    Intent, Snapshot, Status, WriteOutcome, WritePermit,
    agent::{self, Photo, Sort},
    decide,
    handoff::{Lease, Token, Write},
    policy::{Policy, Scope},
    services::{AlbumRuntime, AlbumTicket, RuntimeAccess},
    task::{AlbumTask, AlbumTaskHost, ReadPermit, TaskControl, TaskError},
};
use sha2::{Digest, Sha256};
use std::{fs, io::Write as _, path::PathBuf};

const OP: &str = "local-output";
const INPUT: [&str; 2] = [
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC",
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC",
];

fn photos() -> [Photo<'static>; 2] {
    static PIXELS: std::sync::OnceLock<[Vec<u8>; 2]> = std::sync::OnceLock::new();
    let [a, b] = PIXELS.get_or_init(|| INPUT.map(|p| STANDARD.decode(p).unwrap()));
    [
        Photo {
            data: a,
            captured_at: 1,
        },
        Photo {
            data: b,
            captured_at: 2,
        },
    ]
}

fn scope_for(action: &str) -> Scope {
    Scope {
        resource: "private-album".into(),
        ..scope("album", action)
    }
}
fn digest(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(bytes))
}

struct Output {
    root: PathBuf,
    preview: Vec<u8>,
    calls: u32,
}

impl AlbumTaskHost for Output {
    fn checkpoint(&mut self, task: &AlbumTask) -> Result<(), ()> {
        let next = self.root.join("next-task");
        let mut f = fs::File::create(&next).map_err(|_| ())?;
        f.write_all(&serde_json::to_vec(task).map_err(|_| ())?)
            .map_err(|_| ())?;
        f.sync_all().map_err(|_| ())?;
        fs::rename(next, self.root.join("task")).map_err(|_| ())
    }
    fn recheck(&mut self) -> bool {
        self.root.join("task").is_file()
            && self.root.join("album.html").is_file() == (self.calls == 1)
    }
    fn write_and_readback(&mut self, op: &str, permit: WritePermit<'_>) -> Result<String, ()> {
        self.calls += 1;
        assert_eq!(self.calls, 1);
        assert_eq!(op, OP);
        assert!(permit.matches(&scope_for("export.write").task, op, &digest(&self.preview)));
        let path = self.root.join("album.html");
        let mut f = fs::File::create_new(&path).map_err(|_| ())?;
        f.write_all(&self.preview).map_err(|_| ())?;
        f.sync_all().map_err(|_| ())?;
        let bytes = fs::read(path).map_err(|_| ())?;
        assert_eq!(bytes, self.preview);
        Ok(digest(&bytes))
    }
    fn readback(&mut self, _: &str, _: ReadPermit<'_>) -> Result<Option<String>, ()> {
        panic!("no uncertain delivery in this fixture")
    }
}

pub struct Album {
    task: AlbumTask,
    runtime: AlbumRuntime,
    ticket: AlbumTicket,
    output: Output,
    queued: Token,
    denied: u32,
    confirmations: u32,
    restored: bool,
}

fn checkpoint_digest(task: &AlbumTask) -> Option<String> {
    serde_json::to_value(task.preview_binding()?).ok()?["digest"]
        .as_str()
        .map(str::to_owned)
}

pub fn matches_disk(task: &AlbumTask, root: &std::path::Path, proof: &serde_json::Value) -> bool {
    let Some(hash) = checkpoint_digest(task) else {
        return false;
    };
    let snap = task.snapshot();
    let path = root.join("album.html");
    if proof["digest"] != hash || proof["progress"] != 2 || task.resource() != "private-album" {
        return false;
    }
    match (snap.status.clone(), task.lease().write()) {
        (
            Status::Done,
            Write::Verified {
                operation,
                digest: sealed,
                ..
            },
        ) => {
            proof["calls"] == 1
                && operation == OP
                && sealed == &hash
                && snap.receipt.as_ref().is_some_and(|r| r.digest == hash)
                && fs::read(path).is_ok_and(|bytes| digest(&bytes) == hash)
        }
        (Status::PausePending | Status::Paused, Write::Ready) => {
            proof["calls"] == 0 && snap.receipt.is_none() && matches!(path.try_exists(), Ok(false))
        }
        _ => false,
    }
}

impl Album {
    #[cfg(feature = "n05-durable")]
    pub(super) fn task(&self) -> &AlbumTask {
        &self.task
    }

    fn activate(p: &mut Policy) -> (AlbumRuntime, AlbumTicket) {
        for action in [
            "album.read",
            "cover.select",
            "export.confirm",
            "export.write",
            "task.pause",
            "task.pause.ack",
            "task.resume",
        ] {
            assert!(p.grant(scope_for(action)));
        }
        let read = scope_for("album.read");
        let mut runtime = AlbumRuntime::new().unwrap();
        let ticket = runtime.activate("画册", p, &read).unwrap();
        (runtime, ticket)
    }

    pub fn new(p: &mut Policy, root: PathBuf) -> Self {
        let (runtime, ticket) = Self::activate(p);
        let read = scope_for("album.read");
        let state = Snapshot {
            task_id: read.task.clone(),
            owner_id: read.user.clone(),
            executing_device: read.device.clone(),
            term: 1,
            revision: 1,
            view_id: "draft".into(),
            status: Status::Review,
            cover: 1,
            count: 2,
            confirmed: false,
            receipt: None,
        };
        let lease = Lease::new(
            read.task.clone(),
            "original-first".into(),
            "round-robin".into(),
        )
        .unwrap();
        let plan = agent::built_in(lease.agent(), 1)
            .unwrap()
            .prepare(&photos(), Sort::Original, p, &read)
            .unwrap();
        let mut task = AlbumTask::new_planned(
            p,
            &scope_for("export.confirm"),
            state,
            lease,
            2,
            "synthetic album".into(),
            plan,
        )
        .unwrap();
        let queued = task.lease().token();
        let mut output = Output {
            root,
            preview: vec![],
            calls: 0,
        };
        task.select_cover(
            p,
            &scope_for("cover.select"),
            1,
            1,
            &queued,
            2,
            &RuntimeAccess {
                runtime: &runtime,
                ticket: &ticket,
            },
            |s| output.checkpoint(s),
        )
        .unwrap();
        let mut album = Self {
            task,
            runtime,
            ticket,
            output,
            queued,
            denied: 0,
            confirmations: 0,
            restored: false,
        };
        album.preview(p);
        fs::write(
            album.output.root.join("review"),
            serde_json::to_vec(album.task.snapshot()).unwrap(),
        )
        .unwrap();
        album
    }

    // Called only by the isolated authorization control. No capture or playback runtime.
    pub fn bind(root: PathBuf, mut task: AlbumTask, proof: &serde_json::Value) -> (Self, Policy) {
        let mut p = Policy::default();
        let queued = task.lease().token();
        let revision = task.snapshot().revision;
        let view = format!("restored-{revision}");
        let bind = scope_for("session.rebind");
        assert!(matches!(
            task.rebind_view(&p, &bind, 1, revision, view.clone(), |_| panic!("no grant")),
            Err(TaskError::Denied)
        ));
        assert!(p.grant(bind.clone()));
        let (runtime, ticket) = Self::activate(&mut p);
        let mut output = Output {
            root,
            preview: vec![],
            calls: proof["calls"].as_u64().unwrap().try_into().unwrap(),
        };
        let current = task
            .rebind_view(&p, &bind, 1, revision, view, |t| output.checkpoint(t))
            .unwrap();
        assert_ne!(current, queued);
        assert_eq!(
            task.lease().check(&queued),
            Err(pawko_album::handoff::Error::Stale)
        );
        let access = RuntimeAccess {
            runtime: &runtime,
            ticket: &ticket,
        };
        // Exercise the old confirmation with real permissions in the new view.
        assert!(matches!(
            task.confirm(
                &p,
                &scope_for("export.confirm"),
                1,
                revision,
                &queued,
                &access,
                |_| panic!("old confirm")
            ),
            Err(TaskError::Stale)
        ));
        assert!(matches!(
            task.confirm(
                &p,
                &scope_for("export.confirm"),
                1,
                revision + 1,
                &current,
                &access,
                |_| panic!("unreviewed")
            ),
            Err(TaskError::Denied)
        ));
        let mut album = Self {
            task,
            runtime,
            ticket,
            output,
            queued,
            denied: 0,
            confirmations: proof["confirms"].as_u64().unwrap().try_into().unwrap(),
            restored: true,
        };
        album.execute(&p, &album.queued.clone(), WriteOutcome::Denied);
        (album, p)
    }

    fn preview(&mut self, p: &Policy) {
        let bytes = self
            .task
            .preview(
                p,
                &scope_for("export.confirm"),
                &scope_for("album.read"),
                1,
                self.task.snapshot().revision,
                &self.task.lease().token(),
                &photos(),
                self.runtime.effective(&self.ticket, p).unwrap(),
                &RuntimeAccess {
                    runtime: &self.runtime,
                    ticket: &self.ticket,
                },
                |s| self.output.checkpoint(s),
            )
            .unwrap();
        if !self.output.preview.is_empty() {
            assert_eq!(bytes, self.output.preview);
        }
        self.output.preview = bytes;
    }

    pub(super) fn snapshot(&self) -> &Snapshot {
        self.task.snapshot()
    }

    fn bound_digest(&self) -> String {
        checkpoint_digest(&self.task).unwrap()
    }

    fn execute(&mut self, p: &Policy, token: &Token, expected: WriteOutcome) {
        let state = self.task.snapshot().clone();
        let sha = self.bound_digest();
        let before = self.output.calls;
        let actual = self.task.execute(
            p,
            &scope_for("export.write"),
            state.term,
            state.revision,
            token,
            OP,
            &sha,
            &RuntimeAccess {
                runtime: &self.runtime,
                ticket: &self.ticket,
            },
            &mut self.output,
        );
        assert_eq!(actual, expected);
        if actual == WriteOutcome::Denied {
            assert_eq!(self.output.calls, before);
            assert_eq!(self.task.snapshot(), &state);
            self.denied += 1;
        }
    }

    pub fn observe(&mut self, p: &Policy, op: &str, origin: &str) -> serde_json::Value {
        let token = self.task.lease().token();
        let rev = self.task.snapshot().revision;
        let access = RuntimeAccess {
            runtime: &self.runtime,
            ticket: &self.ticket,
        };
        let confirm = scope_for("export.confirm");
        let output = &mut self.output;
        let task = &mut self.task;
        match (origin, op, &task.snapshot().status) {
            ("page", "approve", Status::Review) => {
                task.confirm(p, &confirm, 1, rev, &token, &access, |t| {
                    output.checkpoint(t)
                })
                .unwrap();
                self.confirmations += 1;
            }
            ("page", "pause", Status::Running) => {
                task.control(
                    p,
                    &scope_for("task.pause"),
                    1,
                    rev,
                    &token,
                    TaskControl::RequestPause,
                    &access,
                    |t| output.checkpoint(t),
                )
                .unwrap();
            }
            ("page", "ack", _) if self.restored => {
                // Only a delayed command is available. No new executor observed the old request.
                assert!(matches!(
                    task.control(
                        p,
                        &scope_for("task.pause.ack"),
                        1,
                        rev,
                        &self.queued,
                        TaskControl::ConfirmPause,
                        &access,
                        |_| panic!("late ack")
                    ),
                    Err(TaskError::Stale)
                ));
            }
            ("page", "ack", Status::PausePending) => {
                // No outstanding host call can coexist with this executor acknowledgement.
                assert_eq!(output.calls, 0);
                assert!(!output.root.join("album.html").exists());
                let grant = scope_for("task.pause.ack");
                assert!(matches!(
                    task.control(
                        p,
                        &grant,
                        1,
                        rev - 1,
                        &token,
                        TaskControl::ConfirmPause,
                        &access,
                        |_| panic!("old ack")
                    ),
                    Err(TaskError::Stale)
                ));
                task.control(
                    p,
                    &grant,
                    1,
                    rev,
                    &token,
                    TaskControl::ConfirmPause,
                    &access,
                    |t| output.checkpoint(t),
                )
                .unwrap();
            }
            ("page", "album-resume", Status::PausePending) => {
                assert!(matches!(
                    task.control(
                        p,
                        &scope_for("task.resume"),
                        1,
                        rev,
                        &token,
                        TaskControl::Resume,
                        &access,
                        |_| panic!("pending resume")
                    ),
                    Err(TaskError::Denied)
                ));
            }
            ("page", "album-resume", Status::Paused) => {
                let original = checkpoint_digest(task).unwrap();
                let fresh = task
                    .control(
                        p,
                        &scope_for("task.resume"),
                        1,
                        rev,
                        &token,
                        TaskControl::Resume,
                        &access,
                        |t| output.checkpoint(t),
                    )
                    .unwrap();
                assert!(task.lease().check(&self.queued).is_err());
                task.reopen_review(p, &confirm, 1, rev + 1, &fresh, &access, |t| {
                    output.checkpoint(t)
                })
                .unwrap();
                self.preview(p);
                assert_eq!(self.bound_digest(), original);
            }
            ("page", "export", Status::Running) => {
                if self.queued != token {
                    self.execute(p, &self.queued.clone(), WriteOutcome::Denied);
                }
                self.execute(p, &token, WriteOutcome::Written);
            }
            ("page", "approve", Status::Done) => {
                assert!(
                    task.confirm(p, &confirm, 1, rev, &token, &access, |_| panic!(
                        "duplicate confirmation"
                    ))
                    .is_err()
                );
            }
            _ => {}
        }
        // Probe write eligibility even with a current token and valid write grant.
        if self.task.snapshot().status != Status::Running {
            self.execute(p, &self.task.lease().token(), WriteOutcome::Denied);
        }
        let s = self.task.snapshot();
        let saved: AlbumTask =
            serde_json::from_slice(&fs::read(self.output.root.join("task")).unwrap()).unwrap();
        assert_eq!(saved.snapshot(), s);
        assert_eq!(saved.lease(), self.task.lease());
        assert_eq!(saved.progress(), self.task.progress());
        assert_eq!(saved.plan(), self.task.plan());
        assert_eq!(saved.preview_binding(), self.task.preview_binding());
        assert_eq!(self.task.progress(), 2);
        assert_eq!(s.cover, 2);
        assert_eq!(self.task.draft(), "synthetic album");
        assert_eq!(saved.draft(), self.task.draft());
        assert_eq!(
            s.confirmed,
            self.confirmations > 0 && s.status != Status::Review
        );
        if s.status == Status::Review {
            let confirm = Intent::ConfirmExport {
                task_id: s.task_id.clone(),
                expected_term: 1,
                expected_revision: 1,
                view_id: s.view_id.clone(),
            };
            assert!(matches!(
                decide(p, &scope_for("export.confirm"), s, &confirm),
                Err(pawko_album::Error::Stale)
            ));
            let destination = scope_for("export.write");
            assert!(matches!(
                pawko_album::authorize_write(p, &destination, s),
                Err(pawko_album::Error::NotReviewing)
            ));
        }
        let path = self.output.root.join("album.html");
        if s.status == Status::Done {
            assert_eq!(self.output.calls, 1);
            let hash = digest(&fs::read(path).unwrap());
            assert_eq!(s.receipt.as_ref().unwrap().digest, hash);
            assert!(
                matches!(self.task.lease().write(),Write::Verified{digest, ..} if digest==&hash)
            );
        } else {
            assert!(matches!(self.task.lease().write(), Write::Ready));
            assert!(s.receipt.is_none() && !path.exists() && self.output.calls == 0);
        }
        let sha = self.bound_digest();
        if !self.output.preview.is_empty() {
            assert_eq!(sha, digest(&self.output.preview));
        }
        serde_json::json!({"snapshot":s,"calls":self.output.calls,"denied":self.denied,"confirms":self.confirmations,"progress":self.task.progress(),"digest":sha})
    }
}
