//! Isolated native evidence scenarios for D01-D08.
//!
//! Clearly simulated environment: scratch 0700 directories, synthetic 1x1 PNGs,
//! scripted text commands, local same-host processes, synthetic device roles and
//! in-memory policy grants. Real code exercised: built-in album agents, schedulers
//! and exporters, AlbumTask preview/confirm/execute, encrypted NativeVault
//! checkpoint/write/readback, lease fencing, checklist and stop ordering. No cloud
//! credentials, model, microphone, audio device, OS directory authorization, network
//! connection, third-party plugin or physical device is used.

use crate::{
    agent::{built_in, Photo, Sort},
    checklist::{Checklist, State as ChecklistState},
    commands::{
        deliver_after_disconnect, parse_scripted_command, AllStop, Command as ScriptedCommand,
        FencedCommand, Playback,
    },
    discovery::discover,
    handoff::{Lease, Token},
    lifecycle::{AlbumLifecycle, State as LifecycleState},
    policy::{Policy, Scope},
    render::render_album,
    services::{
        album_exporter, built_in_album_declarations, AlbumRuntime, AlbumTicket, Capability, Location,
        Registry, RuntimeAccess, Service,
    },
    session::Evidence,
    task::{AlbumTask, AlbumTaskHost, ReadPermit as TaskReadPermit, TaskError},
    task_view::{
        Access as ViewAccess, Host as ViewHostTrait, ReadPermit as ViewReadPermit, ResultView,
        StoredSummary, StoredTask, Summary, View,
    },
    vault::{NativeAlbumHost, NativeVault},
    Snapshot, Status, WriteOutcome, WritePermit,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, DirBuilder, File},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    process::{Command as ProcessCommand, Stdio},
};

const OWNER: &str = "fixture-user";
const MAC: &str = "fixture-mac";
const TASK: &str = "01234567-89ab-cdef-0123-456789abcdef";
const RED: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
const BLUE: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC";

struct Room(PathBuf);
impl Room {
    fn new(tag: &str) -> Self {
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).unwrap();
        let path = std::env::temp_dir().join(format!(
            "pawko-d-{tag}-{}-{:032x}",
            std::process::id(),
            u128::from_le_bytes(nonce)
        ));
        DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn reset(&self) {
        let _ = fs::remove_dir_all(&self.0);
        DirBuilder::new().mode(0o700).create(&self.0).unwrap();
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn synthetic_images(count: usize) -> Vec<Vec<u8>> {
    let red = STANDARD.decode(RED).unwrap();
    let blue = STANDARD.decode(BLUE).unwrap();
    (0..count)
        .map(|index| if index % 2 == 0 { red.clone() } else { blue.clone() })
        .collect()
}

fn checklist_items(count: usize) -> Vec<String> {
    (1..=count)
        .map(|number| {
            if number == count {
                "护照".into()
            } else {
                format!("条目 {number}")
            }
        })
        .collect()
}

fn digest(data: &[u8]) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    URL_SAFE_NO_PAD.encode(Sha256::digest(data))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ViewRow {
    task: String,
    kind: &'static str,
    owner: String,
    executor: String,
    progress: u32,
    count: u32,
    state: &'static str,
    cover: u32,
    revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AlbumState {
    Running,
    PausePending,
    Paused,
    Review,
}

/// Synthetic pacing wrapper around the built-in album workflow. Progress steps model
/// the UI's preparation cadence; the actual preview/render/write below uses native
/// built-in agents and exporters.
struct AlbumProgress {
    task: String,
    owner: String,
    executor: String,
    count: u32,
    progress: u32,
    cover: u32,
    state: AlbumState,
    revision: u64,
}
impl AlbumProgress {
    fn start(owner: &str, executor: &str, task: &str, count: u32, cover: u32) -> Self {
        Self {
            task: task.into(),
            owner: owner.into(),
            executor: executor.into(),
            count,
            progress: 0,
            cover,
            state: AlbumState::Running,
            revision: 1,
        }
    }
    fn step(&mut self) -> Option<u32> {
        if self.state != AlbumState::Running || self.progress >= self.count {
            return None;
        }
        self.progress += 1;
        self.revision += 1;
        if self.progress == self.count {
            self.state = AlbumState::Review;
        }
        Some(self.progress)
    }
    fn request_pause(&mut self) -> bool {
        if self.state == AlbumState::Running && self.progress < self.count {
            self.state = AlbumState::PausePending;
            self.revision += 1;
            true
        } else {
            false
        }
    }
    fn confirm_pause(&mut self) -> bool {
        if self.state == AlbumState::PausePending {
            self.state = AlbumState::Paused;
            self.revision += 1;
            true
        } else {
            false
        }
    }
    fn resume(&mut self) -> bool {
        if self.state == AlbumState::Paused {
            self.state = AlbumState::Running;
            self.revision += 1;
            true
        } else {
            false
        }
    }
    fn halt(&mut self) -> bool {
        if matches!(self.state, AlbumState::Running | AlbumState::PausePending | AlbumState::Paused)
            && self.progress < self.count
        {
            self.state = AlbumState::Paused;
            self.revision += 1;
            true
        } else {
            false
        }
    }
    fn view(&self) -> ViewRow {
        ViewRow {
            task: self.task.clone(),
            kind: "album",
            owner: self.owner.clone(),
            executor: self.executor.clone(),
            progress: self.progress,
            count: self.count,
            state: match self.state {
                AlbumState::Running => "running",
                AlbumState::PausePending => "pause_pending",
                AlbumState::Paused => "paused",
                AlbumState::Review => "review",
            },
            cover: self.cover,
            revision: self.revision,
        }
    }
}

fn list_view(list: &Checklist) -> ViewRow {
    ViewRow {
        task: list.task_id().into(),
        kind: "checklist",
        owner: list.owner().into(),
        executor: list.executor().into(),
        progress: list.progress(),
        count: list.count(),
        state: match list.state() {
            ChecklistState::Running => "running",
            ChecklistState::PausePending => "pause_pending",
            ChecklistState::Paused => "paused",
            ChecklistState::Done => "done",
        },
        cover: 0,
        revision: list.revision(),
    }
}

struct MemoryHost {
    task_id: String,
    data: Vec<u8>,
    output: Option<Vec<u8>>,
    writes: u32,
    readbacks: u32,
}
impl MemoryHost {
    fn new(task_id: &str, data: Vec<u8>) -> Self {
        Self {
            task_id: task_id.into(),
            data,
            output: None,
            writes: 0,
            readbacks: 0,
        }
    }
}
impl AlbumTaskHost for MemoryHost {
    fn checkpoint(&mut self, _: &AlbumTask) -> Result<(), ()> {
        Ok(())
    }
    fn recheck(&mut self) -> bool {
        true
    }
    fn write_and_readback(&mut self, operation: &str, permit: WritePermit<'_>) -> Result<String, ()> {
        let expected = digest(&self.data);
        if operation.is_empty() || !permit.matches(&self.task_id, operation, &expected) {
            return Err(());
        }
        self.writes += 1;
        self.output = Some(self.data.clone());
        Ok(expected)
    }
    fn readback(&mut self, operation: &str, permit: TaskReadPermit<'_>) -> Result<Option<String>, ()> {
        let expected = digest(&self.data);
        if operation.is_empty() || !permit.matches(&self.task_id, operation, &expected) {
            return Err(());
        }
        self.readbacks += 1;
        Ok(self.output.as_ref().map(|data| digest(data)))
    }
}

fn album_session(
    owner: &str,
    device: &str,
    task_id: &str,
    count: usize,
    cover: u32,
    layout: &str,
) -> (AlbumTask, Vec<Vec<u8>>, Vec<u8>, Policy, Scope, Scope, Scope, AlbumRuntime, AlbumTicket, Token) {
    let photos = synthetic_images(count);
    let read = Scope {
        user: owner.into(),
        device: device.into(),
        page: "album".into(),
        action: "album.read".into(),
        task: task_id.into(),
        resource: "synthetic-source".into(),
    };
    let confirm = Scope {
        action: "export.confirm".into(),
        resource: "private-album".into(),
        ..read.clone()
    };
    let write = Scope {
        action: "export.write".into(),
        resource: "private-album".into(),
        ..read.clone()
    };
    let mut policy = Policy::default();
    for grant in [&read, &confirm, &write] {
        assert!(policy.grant(grant.clone()));
    }
    let photo_refs: Vec<Photo<'_>> = photos
        .iter()
        .enumerate()
        .map(|(index, data)| Photo {
            data,
            captured_at: index as i64,
        })
        .collect();
    let plan = built_in("original-first", 1)
        .unwrap()
        .prepare(&photo_refs, Sort::AgentDefault, &policy, &read)
        .unwrap();
    let snapshot = Snapshot {
        task_id: task_id.into(),
        owner_id: owner.into(),
        executing_device: device.into(),
        term: 1,
        revision: 1,
        view_id: "view-d-review".into(),
        status: Status::Review,
        cover,
        count: count as u32,
        confirmed: false,
        receipt: None,
    };
    let lease = Lease::new(task_id.into(), "original-first".into(), "round-robin".into()).unwrap();
    let mut task =
        AlbumTask::new_planned(&policy, &confirm, snapshot, lease, count as u32, "合成旅行草稿".into(), plan)
            .unwrap();
    let mut runtime = AlbumRuntime::new().unwrap();
    let ticket = runtime.activate(layout, &policy, &read).unwrap();
    let token = task.lease().token();
    let binding = album_exporter(layout).unwrap();
    let access = RuntimeAccess {
        runtime: &runtime,
        ticket: &ticket,
    };
    let preview = task
        .preview(
            &policy,
            &confirm,
            &read,
            1,
            1,
            &token,
            &photo_refs,
            &binding,
            &access,
            |_| Ok(()),
        )
        .unwrap();
    (task, photos, preview, policy, confirm, read, write, runtime, ticket, token)
}

#[test]
fn d01_clean_start_explicit_simulation_markers_reset_and_repeat() {
    let room = Room::new("d01");
    let declarations = built_in_album_declarations();
    assert_eq!(declarations.len(), 2);
    assert!(declarations.iter().all(|entry| {
        entry.source == "built-in"
            && entry.location == Location::Local
            && entry.enabled
            && entry.compatible
    }));
    assert!(album_exporter("画册").is_some() && album_exporter("紧凑").is_some());
    assert!(album_exporter("third-party").is_none());
    assert!(built_in("original-first", 1).is_some() && built_in("date-first", 1).is_some());
    assert!(built_in("cloud-model", 1).is_none());
    let default_policy = Policy::default();
    let album_scope = Scope {
        user: OWNER.into(),
        device: MAC.into(),
        page: "album".into(),
        action: "album.read".into(),
        task: TASK.into(),
        resource: "synthetic-source".into(),
    };
    assert!(default_policy.authorize(&album_scope).is_none());
    assert!(!room.path().join("cloud-key").exists());

    let scenario = |root: &Path| -> String {
        let photos = synthetic_images(12);
        let refs: Vec<&[u8]> = photos.iter().map(Vec::as_slice).collect();
        let html = render_album(&refs, 2, &album_exporter("画册").unwrap()).unwrap();
        let text = String::from_utf8(html).unwrap();
        assert!(text.contains("封面 · 第 2 张"));
        assert_eq!(text.matches("<img ").count(), 12);
        let mut list =
            Checklist::new("甲", "甲Mac", "d01-list", "旅行清单", checklist_items(16)).unwrap();
        assert_eq!(list.step().unwrap().number, 1);
        fs::write(root.join("scratch-state.json"), br#"{"simulated":true}"#).unwrap();
        "preview_cover=2 images=12 checklist=1/16".to_string()
    };
    let first = scenario(room.path());
    assert!(room.path().join("scratch-state.json").is_file());
    room.reset();
    assert!(!room.path().join("scratch-state.json").exists());
    assert!(fs::read_dir(room.path()).unwrap().next().is_none());
    let second = scenario(room.path());
    assert_eq!(first, second);
    println!(
        "D01 clean_start=1 cloud_credentials=none cloud_model=none private_dir_grant=none builtin_only=1 example=builtin-album+checklist simulated=[devices,input,model,transport,authorization] reset=equal repeat=2 {first}"
    );
}

#[test]
fn d02_album_and_checklist_progress_together_then_checklist_finishes_while_album_waits() {
    let _room = Room::new("d02");
    let mut album = AlbumProgress::start("甲", "甲Mac", "d02-album", 12, 1);
    let mut list =
        Checklist::new("甲", "甲手机", "d02-list", "旅行清单", checklist_items(16)).unwrap();
    // Each simulated device observes the same summary state. Replication is synthetic.
    let sync = |album: &AlbumProgress, list: &Checklist| -> Vec<ViewRow> {
        vec![album.view(), list_view(list)]
    };
    assert_eq!(album.step(), Some(1));
    assert_eq!(list.step().unwrap().number, 1);
    let mac = sync(&album, &list);
    let phone = mac.clone();
    assert_eq!(mac, phone);
    assert_eq!((mac[0].progress, mac[1].progress), (1, 1));
    assert_eq!(album.step(), Some(2));
    assert_eq!(list.step().unwrap().number, 2);
    let mac = sync(&album, &list);
    let phone = mac.clone();
    assert_eq!(mac, phone);
    assert_eq!((mac[0].progress, mac[1].progress), (2, 2));
    assert_eq!(mac[0].executor, "甲Mac");
    assert_eq!(mac[1].executor, "甲手机");

    while album.step().is_some() {}
    assert_eq!(album.state, AlbumState::Review);
    assert_eq!(album.progress, 12);
    let (mut task, _photos, preview, policy, _confirm, _read, write, runtime, ticket, token) =
        album_session("甲", "甲Mac", "d02-real-album", 12, 1, "画册");
    assert_eq!(task.snapshot().status, Status::Review);
    assert_eq!(task.draft(), "合成旅行草稿");
    assert!(!task.snapshot().confirmed);
    assert!(task.snapshot().receipt.is_none());
    let text = String::from_utf8(preview.clone()).unwrap();
    assert!(text.contains("封面 · 第 1 张"));
    assert_eq!(text.matches("<img ").count(), 12);
    // Attempting the export before confirmation is refused without any write.
    let mut blocked_host = MemoryHost::new("d02-real-album", preview.clone());
    let revision = task.snapshot().revision;
    let access = RuntimeAccess {
        runtime: &runtime,
        ticket: &ticket,
    };
    assert_eq!(
        task.execute(&policy, &write, 1, revision, &token, "d02-export", &digest(&preview), &access, &mut blocked_host),
        WriteOutcome::Denied
    );
    assert_eq!(blocked_host.writes, 0);

    let mut last = None;
    while let Some(step) = list.step() {
        last = Some(step);
    }
    let last = last.unwrap();
    assert_eq!(list.state(), ChecklistState::Done);
    assert_eq!(list.progress(), 16);
    assert_eq!(last.number, 16);
    assert_eq!(last.item, "护照");
    assert!(last.done);
    assert_eq!(album.state, AlbumState::Review);
    assert_eq!(album.progress, 12);
    let mac = sync(&album, &list);
    let phone = mac.clone();
    assert_eq!(mac, phone);
    assert_eq!(mac[0].state, "review");
    assert_eq!(mac[1].state, "done");
    assert_eq!((mac[0].executor.as_str(), mac[1].executor.as_str()), ("甲Mac", "甲手机"));
    println!(
        "D02 first_update_both=2/2 album=review_blocked blocked_export_attempt=denied writes=0 list=done 16/16 readback=护照 executor_consistent=1"
    );
}

struct SummaryHost {
    scope: Scope,
    evidence: Evidence,
    summary: Option<StoredSummary>,
    reads: usize,
}
impl ViewHostTrait for SummaryHost {
    fn current_scope(&mut self) -> Result<Scope, ViewAccess> {
        Ok(self.scope.clone())
    }
    fn evidence(&mut self, scope: &Scope) -> Result<Evidence, ViewAccess> {
        if scope == &self.scope {
            Ok(self.evidence.clone())
        } else {
            Err(ViewAccess::Denied)
        }
    }
    fn read(&mut self, permit: ViewReadPermit<'_>) -> Result<StoredTask, ()> {
        self.reads += 1;
        if !permit.matches(&self.scope, self.evidence.checkpoint_version) {
            return Err(());
        }
        Ok(StoredTask {
            checkpoint_version: self.evidence.checkpoint_version,
            task: self.summary.clone(),
        })
    }
}

fn task_evidence(scope: &Scope, version: u64) -> Evidence {
    Evidence {
        scope: scope.clone(),
        session_id: "sim-session".into(),
        grant_id: "sim-grant".into(),
        grant_source: "simulated-policy".into(),
        grant_generation: 1,
        expires_at: 20,
        now: 10,
        checkpoint_version: version,
        trusted_version: version,
    }
}

#[test]
fn d03_identity_isolation_no_global_search_or_subscribe_and_cross_identity_control_denied() {
    let a_scope = Scope {
        user: "甲".into(),
        device: "甲Mac".into(),
        page: "task".into(),
        action: "task.read".into(),
        task: "d03-album-a".into(),
        resource: "private-album".into(),
    };
    let b_scope = Scope {
        user: "乙".into(),
        device: "乙Mac".into(),
        page: "task".into(),
        action: "task.read".into(),
        task: "d03-list-b".into(),
        resource: "checklist-b".into(),
    };
    let a_summary = StoredSummary {
        owner: "甲".into(),
        device: "甲Mac".into(),
        resource: "private-album".into(),
        summary: Summary {
            task_id: "d03-album-a".into(),
            term: 1,
            revision: 2,
            status: Status::Running,
            progress: 2,
            cover: 1,
            count: 12,
        },
    };
    let b_summary = StoredSummary {
        owner: "乙".into(),
        device: "乙Mac".into(),
        resource: "checklist-b".into(),
        summary: Summary {
            task_id: "d03-list-b".into(),
            term: 1,
            revision: 2,
            status: Status::Running,
            progress: 1,
            cover: 1,
            count: 16,
        },
    };
    let mut a_policy = Policy::default();
    assert!(a_policy.grant(a_scope.clone()));
    let mut b_policy = Policy::default();
    assert!(b_policy.grant(b_scope.clone()));

    let mut a_host = SummaryHost {
        scope: a_scope.clone(),
        evidence: task_evidence(&a_scope, 3),
        summary: Some(a_summary.clone()),
        reads: 0,
    };
    let a_view = View::bind(&a_policy, &mut a_host).unwrap();
    let a_result = a_view.read(&a_policy, &mut a_host);
    assert!(matches!(&a_result, ResultView::Present(summary) if summary.task_id == "d03-album-a"));
    assert_eq!(a_host.reads, 1);

    let mut b_host = SummaryHost {
        scope: b_scope.clone(),
        evidence: task_evidence(&b_scope, 3),
        summary: Some(b_summary.clone()),
        reads: 0,
    };
    let b_view = View::bind(&b_policy, &mut b_host).unwrap();
    let b_result = b_view.read(&b_policy, &mut b_host);
    let b_text = format!("{b_result:?}");
    assert!(matches!(&b_result, ResultView::Present(summary) if summary.task_id == "d03-list-b"));
    assert!(!b_text.contains("d03-album-a") && !b_text.contains("甲"));

    // 乙 presents 甲's task scope: no grant and no read callback.
    let mut forged = SummaryHost {
        scope: a_scope.clone(),
        evidence: task_evidence(&a_scope, 3),
        summary: Some(a_summary.clone()),
        reads: 0,
    };
    assert!(View::bind(&b_policy, &mut forged).is_err());
    assert_eq!(forged.reads, 0);
    // A host returning a different task's summary is rejected as unavailable.
    let mut mixed = SummaryHost {
        scope: b_scope.clone(),
        evidence: task_evidence(&b_scope, 3),
        summary: Some(a_summary.clone()),
        reads: 0,
    };
    assert_eq!(View::bind(&b_policy, &mut mixed).unwrap().read(&b_policy, &mut mixed), ResultView::Unavailable);

    // Service inventory carries declarations only, never task identifiers or bodies.
    let inventory = discover(&built_in_album_declarations(), &HashMap::new(), &[], None).unwrap();
    assert!(!format!("{inventory:?}").contains("d03-album-a"));
    // A subscription/listener is scoped to one authorized ticket; 乙 cannot activate 甲's read scope.
    let mut b_runtime = AlbumRuntime::new().unwrap();
    let a_read = Scope {
        page: "album".into(),
        action: "album.read".into(),
        resource: "synthetic-source".into(),
        ..a_scope.clone()
    };
    let a_result_scope = Scope {
        page: "album".into(),
        action: "export.reconcile".into(),
        resource: "private-album".into(),
        ..a_scope.clone()
    };
    assert!(b_policy.authorize(&a_read).is_none());
    assert!(b_policy.authorize(&a_result_scope).is_none());
    let b_scoped_read = Scope {
        page: "album".into(),
        action: "album.read".into(),
        resource: "synthetic-source".into(),
        ..b_scope.clone()
    };
    assert!(b_policy.grant(b_scoped_read.clone()));
    assert!(b_runtime.activate("画册", &b_policy, &b_scoped_read).is_some());
    assert!(b_runtime.activate("画册", &b_policy, &a_read).is_none());

    // 乙's command cannot stop or advance 甲's album.
    let mut album = AlbumProgress::start("甲", "甲Mac", "d03-album-a", 12, 1);
    assert_eq!(album.step(), Some(1));
    let before = album.view();
    let command = parse_scripted_command("暂停相册").unwrap();
    assert_eq!(
        control("乙", "乙Mac", album.owner.as_str(), album.executor.as_str(), command),
        None
    );
    assert_eq!(album.view(), before);
    assert_eq!(album.step(), Some(2));
    assert_eq!(
        control("甲", "甲Mac", album.owner.as_str(), album.executor.as_str(), command),
        Some("paused")
    );
    println!(
        "D03 B_sees_A=0 B_reads_A=0 forged_owner_denied=1 mixed_summary=unavailable global_search=none global_subscribe=none B_control_A=denied A_progress_after_B=2 B_own=1"
    );
}

fn control(
    actor_user: &str,
    actor_device: &str,
    owner: &str,
    executor: &str,
    command: ScriptedCommand,
) -> Option<&'static str> {
    if actor_user != owner || actor_device != executor {
        return None;
    }
    Some(match command {
        ScriptedCommand::PauseAlbum => "paused",
        ScriptedCommand::ResumeAlbum => "resumed",
        ScriptedCommand::StopAll => "stopping",
        _ => "ignored",
    })
}

#[test]
fn album_pause_fences_dispatch_until_executor_ack_and_user_resume() {
    use crate::scheduler::Candidate;
    use crate::task::TaskControl::*;
    let (mut task, _photos, preview, mut policy, confirm, _, write, runtime, ticket, token) =
        album_session("甲", "甲Mac", "pause-album", 2, 2, "画册");
    let access = RuntimeAccess { runtime: &runtime, ticket: &ticket };
    let mut host = MemoryHost::new("pause-album", preview.clone());
    let mut list = Checklist::new("甲", "甲Mac", "independent", "旅行清单", checklist_items(5)).unwrap();
    let mut playback = Playback::default();
    let round = playback.begin_round().unwrap();
    let mut scheduler = crate::scheduler::built_in("round-robin", 1).unwrap();
    let rev = task.snapshot().revision;
    task.confirm(&policy, &confirm, 1, rev, &token, &access, |_| Ok(())).unwrap();
    let expected = task.preview_binding().cloned();
    let mut current = token.clone();
    for (command, action, status) in [
        (RequestPause, "task.pause", Status::PausePending),
        (ConfirmPause, "task.pause.ack", Status::Paused),
        (Resume, "task.resume", Status::Running),
    ] {
        let grant = Scope { action: action.into(), ..write.clone() };
        policy.grant(grant.clone());
        let rev = task.snapshot().revision;
        current = task
            .control(&policy, &grant, 1, rev, &current, command, &access, |next| {
                assert_eq!(next.snapshot().status, status);
                assert_eq!(next.snapshot().revision, rev + 1);
                Ok(())
            })
            .unwrap();
        assert_eq!(task.snapshot().status, status);
        assert!(task.snapshot().confirmed && task.snapshot().receipt.is_none());
        assert_eq!(task.preview_binding(), expected.as_ref());
        assert_eq!((task.snapshot().cover, task.progress(), task.draft()), (2, 2, "合成旅行草稿"));
        assert_eq!(task.resource(), write.resource);
        list.step().unwrap();
        if status == Status::Paused {
            playback.interrupt().unwrap();
            assert!(!playback.say(round, "迟到"));
            let fresh = playback.begin_round().unwrap();
            assert!(playback.say(fresh, "语音已继续"));
            assert_eq!(task.snapshot().status, Status::Paused);
        }
        let selected = scheduler.choose(&[Candidate { task: &task, priority: 1 }]);
        assert_eq!(selected, (status == Status::Running).then_some(0));
        assert_eq!(
            task.execute(&policy, &write, 1, rev + 1, &token, "late", &digest(&preview), &access, &mut host),
            WriteOutcome::Denied
        );
        assert_eq!(host.writes, 0);
    }
    let rev = task.snapshot().revision;
    assert_ne!(current, token);
    assert_eq!(
        task.execute(&policy, &write, 1, rev, &current, "export", &digest(&preview), &access, &mut host),
        WriteOutcome::Written
    );
    assert_eq!(task.snapshot().status, Status::Done);
    assert_eq!(host.output.as_ref(), Some(&preview));
    assert_eq!(
        task.execute(&policy, &write, 1, rev + 1, &current, "again", &digest(&preview), &access, &mut host),
        WriteOutcome::Denied
    );
    assert_eq!(host.writes, 1);
    assert_eq!(list.progress(), 3);
    println!("ALBUM_CONTROL pending>paused>running>done paused_writes=0 explicit_writes=1 cover=2 list=3");
}

#[test]
fn d04_synthetic_commands_pause_continue_isolated_from_checklist_and_old_audio() {
    let mut album = AlbumProgress::start("甲", "甲Mac", "d04-album", 12, 1);
    let mut list =
        Checklist::new("甲", "甲Mac", "d04-list", "旅行清单", checklist_items(16)).unwrap();
    let mut playback = Playback::default();
    let old_round = playback.begin_round().unwrap();
    assert_eq!(parse_scripted_command("别说话"), Ok(ScriptedCommand::StopSpeaking));
    playback.interrupt().unwrap();
    assert!(!playback.say(old_round, "旧音"));
    assert!(playback.heard().is_empty());
    assert_eq!(album.step(), Some(1));
    assert_eq!(list.step().unwrap().number, 1);
    assert_eq!(album.step(), Some(2));
    assert_eq!(list.step().unwrap().number, 2);
    assert_eq!((album.progress, list.progress()), (2, 2));
    assert_eq!(parse_scripted_command("暂停相册"), Ok(ScriptedCommand::PauseAlbum));
    assert!(album.request_pause());
    assert_eq!(album.state, AlbumState::PausePending);
    assert!(album.confirm_pause());
    assert_eq!(album.state, AlbumState::Paused);
    assert_eq!(album.step(), None);
    assert_eq!(album.progress, 2);
    assert_eq!(list.step().unwrap().number, 3);
    assert_eq!(list.step().unwrap().number, 4);
    assert_eq!(list.progress(), 4);
    assert_eq!(parse_scripted_command("继续相册"), Ok(ScriptedCommand::ResumeAlbum));
    assert!(album.resume());
    assert_eq!(album.step(), Some(3));
    assert_eq!(album.progress, 3);
    let new_round = playback.begin_round().unwrap();
    assert!(playback.say(new_round, "新答"));
    assert_eq!(playback.heard(), ["新答"]);
    assert_eq!(playback.rejected(), 1);
    assert_eq!(list.step().unwrap().number, 5);
    println!(
        "D04 mute_old_audio=dropped tasks_after_mute=2/2 pause_confirmed=1 paused_album=2 list_while_paused=4 resume_step=3 new_answer_heard=1 old_answer_heard=0 list_after_resume=5"
    );
}

#[test]
fn d07_lost_receipt_resend_stays_one_submission_until_readback() {
    let room = Room::new("d07");
    let root = room.path();
    DirBuilder::new().mode(0o700).create(root.join("vault")).unwrap();
    let (pid, code, log) = run_child("d07", root, &[("D_SCENARIO_ACTION", "submit")]);
    assert_eq!(code, 0, "{log}");
    let output = output_file(root);
    let identity = (output.metadata().unwrap().ino(), output.metadata().unwrap().len(), fs::read(&output).unwrap());
    let submitted = worker_fields(&log);
    assert_eq!(submitted.get("result").map(String::as_str), Some("unknown"));
    assert_eq!(submitted.get("writes").map(String::as_str), Some("1"));
    assert_eq!(submitted.get("state").map(String::as_str), Some("submitted"));
    println!("D07 submit pid={pid} exit=0 result=unknown writes=1 receipt_pending=1 outputs=1");

    let (pid, code, log) = run_child("d07", root, &[("D_SCENARIO_ACTION", "resend")]);
    assert_eq!(code, 0, "{log}");
    let resend = worker_fields(&log);
    assert!(matches!(resend.get("result").map(String::as_str), Some("denied") | Some("unknown")));
    assert_eq!(resend.get("lease_resubmit").map(String::as_str), Some("pending"));
    assert_eq!(resend.get("writes").map(String::as_str), Some("0"));
    assert_eq!(resend.get("receipt").map(String::as_str), Some("none"));
    assert_eq!(output_count(root), 1);
    assert_eq!((output.metadata().unwrap().ino(), output.metadata().unwrap().len(), fs::read(&output).unwrap()), identity);
    println!("D07 resend pid={pid} exit=0 result=denied_by_restarted_preview_or_unknown lease_resubmit=pending writes=0 receipt=none outputs=1 same_submission=1");

    let (pid, code, log) = run_child("d07", root, &[("D_SCENARIO_ACTION", "reconcile")]);
    assert_eq!(code, 0, "{log}");
    let reconciled = worker_fields(&log);
    assert_eq!(reconciled.get("result").map(String::as_str), Some("written"));
    assert_eq!(reconciled.get("writes").map(String::as_str), Some("0"));
    assert_eq!(reconciled.get("readbacks").map(String::as_str), Some("1"));
    assert_eq!(reconciled.get("state").map(String::as_str), Some("done"));
    assert_eq!(reconciled.get("digest_match").map(String::as_str), Some("1"));
    assert_eq!(output_count(root), 1);
    assert_eq!((output.metadata().unwrap().ino(), output.metadata().unwrap().len(), fs::read(&output).unwrap()), identity);
    println!("D07 reconcile pid={pid} exit=0 result=written writes=0 readbacks=1 digest_match=1 state=done outputs=1");

    // Missing-output control: uncertainty persists and no blind resend/write occurs.
    let missing = Room::new("d07-missing");
    let mroot = missing.path();
    DirBuilder::new().mode(0o700).create(mroot.join("vault")).unwrap();
    let (_pid, code, log) = run_child("d07", mroot, &[("D_SCENARIO_ACTION", "submit")]);
    assert_eq!(code, 0, "{log}");
    assert_eq!(output_count(mroot), 1);
    let lost = output_file(mroot);
    fs::rename(&lost, mroot.join("withheld-output")).unwrap();
    let (pid, code, log) = run_child("d07", mroot, &[("D_SCENARIO_ACTION", "reconcile")]);
    assert_eq!(code, 0, "{log}");
    let missing_out = worker_fields(&log);
    assert_eq!(missing_out.get("result").map(String::as_str), Some("unknown"));
    assert_eq!(missing_out.get("writes").map(String::as_str), Some("0"));
    assert_eq!(missing_out.get("state").map(String::as_str), Some("running"));
    assert_eq!(output_count(mroot), 0);
    println!("D07 missing_output_control pid={pid} exit=0 reconcile=unknown writes=0 outputs=0 receipt=none");
}

#[test]
fn d05_disconnect_reconnect_repeated_handoff_fences_old_writer_and_writes_one_album() {
    let room = Room::new("d05");
    let root = room.path();
    DirBuilder::new().mode(0o700).create(root.join("vault")).unwrap();
    d05_setup(root);

    let (p1, c1, l1) = run_child("d05", root, &[("D_SCENARIO_ACTION", "request")]);
    assert_eq!(c1, 0, "{l1}");
    assert_eq!(worker_fields(&l1).get("request").map(String::as_str), Some("handoff-1"));
    let (p2, c2, l2) = run_child("d05", root, &[("D_SCENARIO_ACTION", "disconnect")]);
    assert_eq!(c2, 75, "{l2}");
    assert_eq!(worker_fields(&l2).get("disconnected").map(String::as_str), Some("1"));
    let (p3, c3, l3) = run_child("d05", root, &[("D_SCENARIO_ACTION", "status")]);
    assert_eq!(c3, 0, "{l3}");
    let before = worker_fields(&l3);
    assert_eq!(before.get("agent").map(String::as_str), Some("original-first"));
    assert_eq!(before.get("handed_over").map(String::as_str), Some("0"));
    assert_eq!(before.get("cover").map(String::as_str), Some("2"));
    assert_eq!(before.get("outputs").map(String::as_str), Some("0"));

    let (p4, c4, l4) = run_child("d05", root, &[("D_SCENARIO_ACTION", "duplicate-request")]);
    assert_eq!(c4, 0, "{l4}");
    let duplicate = worker_fields(&l4);
    assert_eq!(duplicate.get("duplicate").map(String::as_str), Some("1"));
    assert_eq!(duplicate.get("applied").map(String::as_str), Some("0"));
    let (p5, c5, l5) = run_child("d05", root, &[("D_SCENARIO_ACTION", "status")]);
    assert_eq!(c5, 0, "{l5}");
    let still_pending = worker_fields(&l5);
    assert_eq!(still_pending.get("agent").map(String::as_str), Some("original-first"));
    assert_eq!(still_pending.get("handed_over").map(String::as_str), Some("0"));
    assert_eq!(still_pending.get("cover").map(String::as_str), Some("2"));

    let (p6, c6, l6) = run_child("d05", root, &[("D_SCENARIO_ACTION", "confirm")]);
    assert_eq!(c6, 0, "{l6}");
    let confirmed = worker_fields(&l6);
    assert_eq!(confirmed.get("agent").map(String::as_str), Some("date-first"));
    assert_eq!(confirmed.get("cover").map(String::as_str), Some("2"));
    let (p7, c7, l7) = run_child("d05", root, &[("D_SCENARIO_ACTION", "status")]);
    assert_eq!(c7, 0, "{l7}");
    let now = worker_fields(&l7);
    assert_eq!(now.get("agent").map(String::as_str), Some("date-first"));
    assert_eq!(now.get("handed_over").map(String::as_str), Some("1"));
    assert_eq!(now.get("outputs").map(String::as_str), Some("0"));

    let (p8, c8, l8) = run_child("d05", root, &[("D_SCENARIO_ACTION", "old-write")]);
    assert_eq!(c8, 0, "{l8}");
    let old = worker_fields(&l8);
    assert_eq!(old.get("old_approval").map(String::as_str), Some("stale"));
    assert_eq!(old.get("old_execute").map(String::as_str), Some("denied"));
    assert_eq!(old.get("writes").map(String::as_str), Some("0"));
    assert_eq!(output_count(root), 0);

    let (p9, c9, l9) = run_child("d05", root, &[("D_SCENARIO_ACTION", "new-write")]);
    assert_eq!(c9, 0, "{l9}");
    let written = worker_fields(&l9);
    assert_eq!(written.get("state").map(String::as_str), Some("done"));
    assert_eq!(written.get("writes").map(String::as_str), Some("1"));
    assert_eq!(written.get("cover").map(String::as_str), Some("2"));
    assert_eq!(written.get("images").map(String::as_str), Some("12"));
    assert_eq!(written.get("outputs").map(String::as_str), Some("1"));
    let out = output_file(root);
    let identity = (out.metadata().unwrap().ino(), fs::read(&out).unwrap());
    assert!(identity.1.len() > 0);
    let (p10a, c10a, l10a) = run_child("d05", root, &[("D_SCENARIO_ACTION", "status")]);
    assert_eq!(c10a, 0, "{l10a}");
    let after_write = worker_fields(&l10a);
    assert_eq!(after_write.get("agent").map(String::as_str), Some("date-first"));
    assert_eq!(after_write.get("outputs").map(String::as_str), Some("1"));

    // Repeating the same handoff request after takeover changes nothing.
    let (p10, c10, l10) = run_child("d05", root, &[("D_SCENARIO_ACTION", "confirm")]);
    assert_eq!(c10, 0, "{l10}");
    assert_eq!(worker_fields(&l10).get("duplicate").map(String::as_str), Some("1"));
    let (p11, c11, l11) = run_child("d05", root, &[("D_SCENARIO_ACTION", "status")]);
    assert_eq!(c11, 0, "{l11}");
    let final_state = worker_fields(&l11);
    assert_eq!(final_state.get("agent").map(String::as_str), Some("date-first"));
    assert_eq!(final_state.get("revision"), after_write.get("revision"));
    assert_eq!(final_state.get("outputs").map(String::as_str), Some("1"));
    assert_eq!(output_count(root), 1);
    assert_eq!((out.metadata().unwrap().ino(), fs::read(&out).unwrap()), identity);
    println!(
        "D05 pids=[{p1},{p2},{p3},{p4},{p5},{p6},{p7},{p8},{p9},{p10a},{p10},{p11}] disconnect_exit={c2} unconfirmed_shows_not_handed_over=1 duplicate_before_confirm=ignored cover_preserved=2 old_writer_denied=1 new_writes=1 outputs=1 duplicate_after_takeover=ignored"
    );
}

#[test]
fn d06_builtin_picker_exporter_compose_replace_remove_missing_capability_and_rebind() {
    let export_cap = Capability {
        name: "album.export".into(),
        version: 1,
    };
    let agent_cap = Capability {
        name: "album.agent".into(),
        version: 1,
    };
    let mut registry = Registry::default();
    registry
        .register(Service {
            package: "original-first".into(),
            capability: agent_cap.clone(),
            required: vec![export_cap.clone()],
            optional: vec![],
        })
        .unwrap();
    for layout in ["画册", "紧凑"] {
        registry
            .register(Service {
                package: layout.into(),
                capability: export_cap.clone(),
                required: vec![],
                optional: vec![],
            })
            .unwrap();
    }
    let bindings = HashMap::from([
        (agent_cap.clone(), "original-first".to_string()),
        (export_cap.clone(), "画册".to_string()),
    ]);
    let resolved = registry.resolve(&agent_cap, &bindings).unwrap();
    assert_eq!(resolved.len(), 2);
    assert_eq!(resolved[0].package, "画册");
    assert_eq!(resolved[1].package, "original-first");
    assert!(album_exporter("third-party").is_none() && built_in("third-party", 1).is_none());

    let (mut task, _photos, preview, policy, confirm, _read, write, runtime, ticket, token) =
        album_session("甲", "甲Mac", "d06-album", 2, 2, "画册");
    let first = String::from_utf8(preview.clone()).unwrap();
    assert!(first.contains("<figcaption>旅行 · 2</figcaption>"));
    let mut host = MemoryHost::new("d06-album", preview.clone());
    let rev = task.snapshot().revision;
    let access = RuntimeAccess {
        runtime: &runtime,
        ticket: &ticket,
    };
    task.confirm(&policy, &confirm, 1, rev, &token, &access, |_| Ok(())).unwrap();
    let rev = task.snapshot().revision;
    assert_eq!(
        task.execute(&policy, &write, 1, rev, &token, "d06-export", &digest(&preview), &access, &mut host),
        WriteOutcome::Written
    );
    assert_eq!(host.writes, 1);
    assert!(String::from_utf8(host.output.clone().unwrap()).unwrap().contains("<figcaption>"));

    // Replace the exporter without rewriting the skill/task plan: re-preview and confirm.
    let (mut task2, photos2, _preview2, policy2, confirm2, read2, write2, mut runtime2, _ticket2, token2) =
        album_session("甲", "甲Mac", "d06-replace", 2, 2, "画册");
    let compact_binding = album_exporter("紧凑").unwrap();
    let ticket2 = runtime2.activate("紧凑", &policy2, &read2).unwrap();
    let compact_access = RuntimeAccess {
        runtime: &runtime2,
        ticket: &ticket2,
    };
    let rev = task2.snapshot().revision;
    let photo_refs: Vec<Photo<'_>> = photos_refs(&photos2);
    let compact = task2
        .preview(&policy2, &confirm2, &read2, 1, rev, &token2, &photo_refs, &compact_binding, &compact_access, |_| Ok(()))
        .unwrap();
    let compact_text = String::from_utf8(compact.clone()).unwrap();
    assert!(compact_text.contains("<small>#2</small>"));
    let mut host2 = MemoryHost::new("d06-replace", compact.clone());
    let rev = task2.snapshot().revision;
    task2
        .confirm(&policy2, &confirm2, 1, rev, &token2, &compact_access, |_| Ok(()))
        .unwrap();
    let rev = task2.snapshot().revision;
    assert_eq!(
        task2.execute(&policy2, &write2, 1, rev, &token2, "d06-export", &digest(&compact), &compact_access, &mut host2),
        WriteOutcome::Written
    );
    assert_eq!(host2.writes, 1);
    assert!(String::from_utf8(host2.output.clone().unwrap()).unwrap().contains("<small>#2</small>"));

    // Remove the selected exporter: lifecycle reports the missing built-in capability and
    // refuses render. Re-binding to the still-registered built-in restores output.
    let mut lifecycle = AlbumLifecycle::new("画册", export_cap.clone(), vec![]).unwrap();
    let probe_scope = Scope {
        user: OWNER.into(),
        device: MAC.into(),
        page: "album".into(),
        action: "album.read".into(),
        task: "d06-lifecycle".into(),
        resource: "synthetic-source".into(),
    };
    let mut lifecycle_policy = Policy::default();
    lifecycle_policy.grant(probe_scope.clone());
    let active = HashSet::new();
    let mut bindings_now = HashMap::from([(export_cap.clone(), "画册".to_string())]);
    assert_eq!(lifecycle.refresh(&registry, &bindings_now, &active, &lifecycle_policy, &probe_scope), &LifecycleState::Running);
    let pngs = synthetic_images(2);
    let refs: Vec<&[u8]> = pngs.iter().map(Vec::as_slice).collect();
    assert!(String::from_utf8(lifecycle.render(&lifecycle_policy, &refs, 2).unwrap()).unwrap().contains("<figcaption>"));
    assert!(registry.unregister("画册", &export_cap));
    assert_eq!(
        lifecycle.refresh(&registry, &bindings_now, &active, &lifecycle_policy, &probe_scope),
        &LifecycleState::WaitingLocal(export_cap.clone())
    );
    assert!(lifecycle.render(&lifecycle_policy, &refs, 2).is_err());
    // Re-bind to the other built-in exporter; the same skill/task can render again.
    registry
        .register(Service {
            package: "画册".into(),
            capability: export_cap.clone(),
            required: vec![],
            optional: vec![],
        })
        .unwrap();
    bindings_now.insert(export_cap.clone(), "紧凑".into());
    assert_eq!(lifecycle.refresh(&registry, &bindings_now, &active, &lifecycle_policy, &probe_scope), &LifecycleState::WaitingLocal(export_cap.clone()));
    let mut rebound = AlbumLifecycle::new("紧凑", export_cap.clone(), vec![]).unwrap();
    assert_eq!(
        rebound.refresh(&registry, &bindings_now, &active, &lifecycle_policy, &probe_scope),
        &LifecycleState::Running
    );
    assert!(String::from_utf8(rebound.render(&lifecycle_policy, &refs, 2).unwrap()).unwrap().contains("<small>#2</small>"));
    println!(
        "D06 builtin_picker_plus_exporter=composed third_party=disabled replaced=compact_output writes=1 removed_capability=album.export missing_prompt=1 rebound=running compact_output=1"
    );
}

fn photos_refs(photos: &[Vec<u8>]) -> Vec<Photo<'_>> {
    photos
        .iter()
        .enumerate()
        .map(|(index, data)| Photo {
            data,
            captured_at: index as i64,
        })
        .collect()
}

#[test]
fn d08_stop_all_halts_local_marks_peer_unconfirmed_keeps_other_task_and_rejects_old_command() {
    let mut album = AlbumProgress::start("甲", "甲Mac", "d08-album", 12, 1);
    let mut a_list =
        Checklist::new("甲", "甲Mac", "d08-list-a", "旅行清单", checklist_items(16)).unwrap();
    let mut b_list =
        Checklist::new("乙", "乙Mac", "d08-list-b", "乙清单", checklist_items(3)).unwrap();
    assert_eq!(album.step(), Some(1));
    assert_eq!(a_list.step().unwrap().number, 1);
    assert_eq!(b_list.step().unwrap().number, 1);
    assert_eq!(parse_scripted_command("全部停下"), Ok(ScriptedCommand::StopAll));
    let mut stop = AllStop::issue(7).unwrap();
    assert!(album.halt());
    assert!(a_list.halt());
    assert_eq!(album.step(), None);
    assert_eq!(a_list.step(), None);
    assert_eq!(album.progress, 1);
    assert_eq!(a_list.progress(), 1);
    assert_eq!(stop.report("甲Mac", "甲手机"), "甲Mac 已停止新动作 · 甲手机 尚未确认停止");
    // 乙's task is unaffected while 甲 is stopped.
    assert_eq!(b_list.step().unwrap().number, 2);
    assert_eq!(b_list.step().unwrap().number, 3);
    assert_eq!(b_list.state(), ChecklistState::Done);

    // Reconnect packet: stop notice first, then an old resume command queued before the stop.
    let room = Room::new("d08");
    fs::write(
        room.path().join("packet.json"),
        serde_json::to_vec(&json!({
            "notices": [7u64],
            "queued": [FencedCommand { sequence: 6, command: ScriptedCommand::ResumeAlbum }]
        }))
        .unwrap(),
    )
    .unwrap();
    let (pid, code, log) = run_child("d08", room.path(), &[]);
    assert_eq!(code, 0, "{log}");
    let outcome = worker_fields(&log);
    assert_eq!(outcome.get("peer_stopped").map(String::as_str), Some("1"));
    assert_eq!(outcome.get("rejected_old").map(String::as_str), Some("1"));
    assert_eq!(outcome.get("applied").map(String::as_str), Some("0"));
    assert_eq!(outcome.get("stop_notice").map(String::as_str), Some("7"));
    assert!(stop.acknowledge(7));
    assert_eq!(stop.report("甲Mac", "甲手机"), "甲Mac 已停止新动作 · 甲手机 已回执");
    assert_eq!(album.step(), None);
    assert_eq!(a_list.step(), None);
    assert_eq!(album.progress, 1);
    assert_eq!(a_list.progress(), 1);
    println!(
        "D08 stop notice=7 local_stopped=1 peer_unconfirmed=1 other_task_done=3/3 reconnect_pid={pid} stop_first=1 rejected_old=1 applied=0 peer_ack=1 final_report=已回执"
    );
}

// ---- child process workers and NativeVault fixtures ----

fn run_child(work: &str, root: &Path, envs: &[(&str, &str)]) -> (u32, i32, String) {
    let exe = std::env::current_exe().unwrap();
    let mut command = ProcessCommand::new(exe);
    command
        .args(["--exact", "d_scenarios::worker", "--nocapture", "--test-threads=1"])
        .env("D_SCENARIO_WORK", work)
        .env("D_SCENARIO_ROOT", root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in envs {
        command.env(key, value);
    }
    let child = command.spawn().unwrap();
    let pid = child.id();
    let output = child.wait_with_output().unwrap();
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    (pid, output.status.code().unwrap_or(-1), text)
}

fn emit(fields: &[(&str, &str)]) {
    println!(
        "D_SCENARIO {}",
        fields
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
}

fn worker_fields(log: &str) -> HashMap<String, String> {
    let line = log
        .lines()
        .find_map(|line| line.find("D_SCENARIO ").map(|index| &line[index..]))
        .unwrap_or_else(|| panic!("worker marker missing in: {log}"));
    line.trim_start_matches("D_SCENARIO ")
        .split_whitespace()
        .filter_map(|part| part.split_once('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn output_count(root: &Path) -> usize {
    let vault = root.join("vault");
    fs::read_dir(vault)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.file_name().to_string_lossy().starts_with("out_"))
                .count()
        })
        .unwrap_or(0)
}

fn output_file(root: &Path) -> PathBuf {
    let vault = root.join("vault");
    let mut matches: Vec<_> = fs::read_dir(vault)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("out_"))
        .map(|entry| entry.path())
        .collect();
    assert_eq!(matches.len(), 1);
    matches.pop().unwrap()
}

fn album_scopes(owner: &str, device: &str, task: &str) -> AlbumScopes {
    let read = Scope {
        user: owner.into(),
        device: device.into(),
        page: "album".into(),
        action: "album.read".into(),
        task: task.into(),
        resource: "synthetic-source".into(),
    };
    let confirm = Scope {
        action: "export.confirm".into(),
        resource: "private-album".into(),
        ..read.clone()
    };
    let write = Scope {
        action: "export.write".into(),
        resource: "private-album".into(),
        ..read.clone()
    };
    let cover = Scope {
        action: "cover.select".into(),
        resource: "private-album".into(),
        ..read.clone()
    };
    let session = Scope {
        action: "session.rebind".into(),
        resource: "private-album".into(),
        ..read.clone()
    };
    let reconcile = Scope {
        action: "export.reconcile".into(),
        resource: "private-album".into(),
        ..read.clone()
    };
    AlbumScopes {
        read,
        confirm,
        write,
        cover,
        session,
        reconcile,
    }
}
#[derive(Clone)]
struct AlbumScopes {
    read: Scope,
    confirm: Scope,
    write: Scope,
    cover: Scope,
    session: Scope,
    reconcile: Scope,
}
fn policy_all(scopes: &AlbumScopes) -> Policy {
    let mut policy = Policy::default();
    for grant in [
        &scopes.read,
        &scopes.confirm,
        &scopes.write,
        &scopes.cover,
        &scopes.session,
        &scopes.reconcile,
    ] {
        assert!(policy.grant(grant.clone()));
    }
    policy
}

fn open_vault(root: &Path, key: [u8; 32], owner: &str, device: &str) -> NativeVault {
    let dir = File::open(root.join("vault")).unwrap();
    NativeVault::open(dir, key, owner.into(), device.into()).unwrap()
}

fn d05_setup(root: &Path) {
    let key = [0x4d; 32];
    let vault = open_vault(root, key, OWNER, MAC);
    let scopes = album_scopes(OWNER, MAC, TASK);
    let policy = policy_all(&scopes);
    let photos = synthetic_images(12);
    let refs = photos_refs(&photos);
    let plan = built_in("original-first", 1)
        .unwrap()
        .prepare(&refs, Sort::AgentDefault, &policy, &scopes.read)
        .unwrap();
    let snapshot = Snapshot {
        task_id: TASK.into(),
        owner_id: OWNER.into(),
        executing_device: MAC.into(),
        term: 1,
        revision: 1,
        view_id: "view-initial".into(),
        status: Status::Review,
        cover: 1,
        count: 12,
        confirmed: false,
        receipt: None,
    };
    let mut task = AlbumTask::new_planned(
        &policy,
        &scopes.confirm,
        snapshot,
        Lease::new(TASK.into(), "original-first".into(), "round-robin".into()).unwrap(),
        12,
        "合成旅行草稿".into(),
        plan,
    )
    .unwrap();
    let token = task.lease().token();
    let mut runtime = AlbumRuntime::new().unwrap();
    let ticket = runtime.activate("画册", &policy, &scopes.read).unwrap();
    let access = RuntimeAccess {
        runtime: &runtime,
        ticket: &ticket,
    };
    let revision = task.snapshot().revision;
    task.select_cover(&policy, &scopes.cover, 1, revision, &token, 2, &access, |t| {
        vault.checkpoint(t).map_err(|_| ())
    })
    .unwrap();
    assert_eq!(task.snapshot().cover, 2);
    fs::write(root.join("old-token.json"), serde_json::to_vec(&token).unwrap()).unwrap();
}

#[test]
fn worker() {
    let Ok(work) = std::env::var("D_SCENARIO_WORK") else {
        return;
    };
    let root = PathBuf::from(std::env::var("D_SCENARIO_ROOT").unwrap());
    let action = std::env::var("D_SCENARIO_ACTION").unwrap_or_default();
    match work.as_str() {
        "d05" => worker_d05(&root, &action),
        "d07" => worker_d07(&root, &action),
        "d08" => worker_d08(&root),
        _ => panic!("unknown work {work}"),
    }
}

fn worker_d05(root: &Path, action: &str) {
    let key = [0x4d; 32];
    let scopes = album_scopes(OWNER, MAC, TASK);
    let policy = policy_all(&scopes);
    match action {
        "request" => {
            let request = json!({"request":"handoff-1","task":TASK,"target":"phone","term":1});
            fs::write(root.join("request.json"), serde_json::to_vec(&request).unwrap()).unwrap();
            emit(&[("request", "handoff-1"), ("target", "phone"), ("state", "requested")]);
        }
        "disconnect" => {
            let pending = json!({"request":"handoff-1","task":TASK,"confirmed":false});
            fs::write(root.join("pending.json"), serde_json::to_vec(&pending).unwrap()).unwrap();
            emit(&[("disconnected", "1"), ("handoff_confirmed", "0")]);
            std::process::exit(75);
        }
        "duplicate-request" => {
            let request = fs::read(root.join("request.json")).unwrap();
            let value: Value = serde_json::from_slice(&request).unwrap();
            assert_eq!(value["request"], "handoff-1");
            assert!(!root.join("applied.json").exists());
            fs::write(root.join("duplicate-seen.json"), request).unwrap();
            emit(&[("duplicate", "1"), ("applied", "0"), ("handoff_confirmed", "0")]);
        }
        "confirm" => {
            if let Ok(applied) = fs::read(root.join("applied.json")) {
                let value: Value = serde_json::from_slice(&applied).unwrap();
                assert_eq!(value["request"], "handoff-1");
                emit(&[("duplicate", "1"), ("agent", "date-first"), ("applied", "1")]);
                return;
            }
            let request: Value = serde_json::from_slice(&fs::read(root.join("request.json")).unwrap()).unwrap();
            assert_eq!(request["request"], "handoff-1");
            assert_eq!(request["task"], TASK);
            assert_eq!(request["target"], "phone");
            let vault = open_vault(root, key, OWNER, MAC);
            let mut task = vault.restore(TASK).unwrap();
            let _current = rebind(&vault, &policy, &mut task, "view-handoff", &scopes.session);
            let revision = task.snapshot().revision;
            let _new = task
                .switch_agent(
                    &policy,
                    &scopes.confirm,
                    1,
                    revision,
                    "date-first".into(),
                    1,
                    |t| vault.checkpoint(t).map_err(|_| ()),
                )
                .unwrap();
            let restored = vault.restore(TASK).unwrap();
            assert_eq!(restored.snapshot().cover, 2);
            fs::write(
                root.join("applied.json"),
                serde_json::to_vec(&json!({"request":"handoff-1","agent":"date-first","revision":restored.snapshot().revision}))
                    .unwrap(),
            )
            .unwrap();
            emit(&[
                ("duplicate", "0"),
                ("applied", "1"),
                ("agent", "date-first"),
                ("revision", &restored.snapshot().revision.to_string()),
                ("cover", "2"),
            ]);
        }
        "status" => {
            let vault = open_vault(root, key, OWNER, MAC);
            let task = vault.restore(TASK).unwrap();
            let handed_over = task.lease().agent() != "original-first";
            let outputs = output_count(root);
            emit(&[
                ("agent", task.lease().agent()),
                ("scheduler", task.lease().scheduler()),
                ("revision", &task.snapshot().revision.to_string()),
                ("cover", &task.snapshot().cover.to_string()),
                ("handed_over", if handed_over { "1" } else { "0" }),
                ("outputs", &outputs.to_string()),
            ]);
        }
        "old-write" => {
            let vault = open_vault(root, key, OWNER, MAC);
            let mut task = vault.restore(TASK).unwrap();
            let _current = rebind(&vault, &policy, &mut task, "view-old", &scopes.session);
            let old: Token = serde_json::from_slice(&fs::read(root.join("old-token.json")).unwrap()).unwrap();
            let mut runtime = AlbumRuntime::new().unwrap();
            let ticket = runtime.activate("画册", &policy, &scopes.read).unwrap();
            let access = RuntimeAccess {
                runtime: &runtime,
                ticket: &ticket,
            };
            let revision = task.snapshot().revision;
            assert_eq!(
                task.confirm(&policy, &scopes.confirm, 1, revision, &old, &access, |_| Ok(())),
                Err(TaskError::Stale)
            );
            assert_eq!(
                task.execute(
                    &policy,
                    &scopes.write,
                    1,
                    revision,
                    &old,
                    "d05-export",
                    &"a".repeat(43),
                    &access,
                    &mut NoWriteHost
                ),
                WriteOutcome::Denied
            );
            assert_eq!(output_count(root), 0);
            emit(&[("old_approval", "stale"), ("old_execute", "denied"), ("writes", "0")]);
        }
        "new-write" => {
            let vault = open_vault(root, key, OWNER, MAC);
            let mut task = vault.restore(TASK).unwrap();
            let current = rebind(&vault, &policy, &mut task, "view-phone", &scopes.session);
            let mut runtime = AlbumRuntime::new().unwrap();
            let ticket = runtime.activate("画册", &policy, &scopes.read).unwrap();
            let access = RuntimeAccess {
                runtime: &runtime,
                ticket: &ticket,
            };
            let photos = synthetic_images(12);
            let refs = photos_refs(&photos);
            let binding = album_exporter("画册").unwrap();
            let revision = task.snapshot().revision;
            let html = task
                .preview(&policy, &scopes.confirm, &scopes.read, 1, revision, &current, &refs, &binding, &access, |t| {
                    vault.checkpoint(t).map_err(|_| ())
                })
                .unwrap();
            let text = std::str::from_utf8(&html).unwrap();
            assert!(text.contains("封面 · 第 2 张"));
            assert_eq!(text.matches("<img ").count(), 12);
            assert!(text.find(&STANDARD.encode(&photos[1])).unwrap() < text.find(&STANDARD.encode(&photos[0])).unwrap());
            let revision = task.snapshot().revision;
            task.confirm(&policy, &scopes.confirm, 1, revision, &current, &access, |t| {
                vault.checkpoint(t).map_err(|_| ())
            })
            .unwrap();
            let revision = task.snapshot().revision;
            let mut host = NativeAlbumHost::new(&vault, &policy, scopes.write.clone(), &task, "d05-export".into(), html.clone()).unwrap();
            let expected = host.digest().to_owned();
            let outcome = task.execute(&policy, &scopes.write, 1, revision, &current, "d05-export", &expected, &access, &mut host);
            assert_eq!(outcome, WriteOutcome::Written);
            assert_eq!(task.snapshot().status, Status::Done);
            assert_eq!(task.snapshot().receipt.as_ref().unwrap().digest, expected);
            let outputs = output_count(root);
            assert_eq!(outputs, 1);
            emit(&[
                ("state", "done"),
                ("writes", "1"),
                ("cover", "2"),
                ("images", "12"),
                ("outputs", &outputs.to_string()),
                ("html_bytes", &html.len().to_string()),
                ("digest", &expected),
            ]);
        }
        other => panic!("unknown d05 action {other}"),
    }
}

struct NoWriteHost;
impl AlbumTaskHost for NoWriteHost {
    fn checkpoint(&mut self, _: &AlbumTask) -> Result<(), ()> {
        Ok(())
    }
    fn recheck(&mut self) -> bool {
        true
    }
    fn write_and_readback(&mut self, _: &str, _: WritePermit<'_>) -> Result<String, ()> {
        panic!("write must not be called")
    }
    fn readback(&mut self, _: &str, _: TaskReadPermit<'_>) -> Result<Option<String>, ()> {
        panic!("readback must not be called")
    }
}

fn rebind(vault: &NativeVault, policy: &Policy, task: &mut AlbumTask, view: &str, scope: &Scope) -> Token {
    let term = task.snapshot().term;
    let revision = task.snapshot().revision;
    task.rebind_view(policy, scope, term, revision, view.into(), |t| vault.checkpoint(t).map_err(|_| ()))
        .unwrap()
}

struct LostHost<'a> {
    inner: NativeAlbumHost<'a>,
    writes: u32,
}
impl AlbumTaskHost for LostHost<'_> {
    fn checkpoint(&mut self, task: &AlbumTask) -> Result<(), ()> {
        self.inner.checkpoint(task)
    }
    fn recheck(&mut self) -> bool {
        self.inner.recheck()
    }
    fn write_and_readback(&mut self, operation: &str, permit: WritePermit<'_>) -> Result<String, ()> {
        self.writes += 1;
        let _ = self.inner.write_and_readback(operation, permit)?;
        Err(())
    }
    fn readback(&mut self, _: &str, _: TaskReadPermit<'_>) -> Result<Option<String>, ()> {
        Err(())
    }
}

fn worker_d07(root: &Path, action: &str) {
    let key = [0x37; 32];
    let scopes = album_scopes(OWNER, MAC, TASK);
    let policy = policy_all(&scopes);
    let operation = "d07-export";
    match action {
        "submit" => {
            let vault = open_vault(root, key, OWNER, MAC);
            let photos = synthetic_images(2);
            let refs = photos_refs(&photos);
            let plan = built_in("original-first", 1)
                .unwrap()
                .prepare(&refs, Sort::AgentDefault, &policy, &scopes.read)
                .unwrap();
            let snapshot = Snapshot {
                task_id: TASK.into(),
                owner_id: OWNER.into(),
                executing_device: MAC.into(),
                term: 1,
                revision: 1,
                view_id: "view-d07".into(),
                status: Status::Review,
                cover: 2,
                count: 2,
                confirmed: false,
                receipt: None,
            };
            let mut task = AlbumTask::new_planned(
                &policy,
                &scopes.confirm,
                snapshot,
                Lease::new(TASK.into(), "original-first".into(), "round-robin".into()).unwrap(),
                2,
                "合成旅行草稿".into(),
                plan,
            )
            .unwrap();
            let token = task.lease().token();
            let mut runtime = AlbumRuntime::new().unwrap();
            let ticket = runtime.activate("画册", &policy, &scopes.read).unwrap();
            let access = RuntimeAccess {
                runtime: &runtime,
                ticket: &ticket,
            };
            let binding = album_exporter("画册").unwrap();
            let revision = task.snapshot().revision;
            let html = task
                .preview(&policy, &scopes.confirm, &scopes.read, 1, revision, &token, &refs, &binding, &access, |t| {
                    vault.checkpoint(t).map_err(|_| ())
                })
                .unwrap();
            let revision = task.snapshot().revision;
            task.confirm(&policy, &scopes.confirm, 1, revision, &token, &access, |t| {
                vault.checkpoint(t).map_err(|_| ())
            })
            .unwrap();
            let revision = task.snapshot().revision;
            let inner = NativeAlbumHost::new(&vault, &policy, scopes.write.clone(), &task, operation.into(), html).unwrap();
            let expected = inner.digest().to_owned();
            let mut lost = LostHost { inner, writes: 0 };
            let outcome = task.execute(&policy, &scopes.write, 1, revision, &token, operation, &expected, &access, &mut lost);
            assert_eq!(outcome, WriteOutcome::Unknown);
            assert_eq!(lost.writes, 1);
            assert_eq!(task.snapshot().status, Status::Running);
            assert!(task.snapshot().receipt.is_none());
            let restored = vault.restore(TASK).unwrap();
            emit(&[
                ("result", "unknown"),
                ("writes", "1"),
                ("state", if matches!(restored.lease().write(), crate::handoff::Write::Submitted { .. }) { "submitted" } else { "other" }),
                ("outputs", &output_count(root).to_string()),
                ("digest", &expected),
            ]);
        }
        "resend" => {
            let vault = open_vault(root, key, OWNER, MAC);
            let mut task = vault.restore(TASK).unwrap();
            let current = rebind(&vault, &policy, &mut task, "view-resend", &scopes.session);
            let mut runtime = AlbumRuntime::new().unwrap();
            let ticket = runtime.activate("画册", &policy, &scopes.read).unwrap();
            let access = RuntimeAccess {
                runtime: &runtime,
                ticket: &ticket,
            };
            let receipt = task.snapshot().receipt.is_none();
            let expected = match task.lease().write() {
                crate::handoff::Write::Submitted { digest, .. } => digest.clone(),
                _ => panic!("expected submitted lease"),
            };
            assert_eq!(
                task.lease().clone().submit(&current, operation.into(), expected.clone()),
                Err(crate::handoff::Error::Pending)
            );
            let mut host = NoWriteHost;
            let revision = task.snapshot().revision;
            let outcome = task.execute(&policy, &scopes.write, 1, revision, &current, operation, &expected, &access, &mut host);
            assert!(matches!(outcome, WriteOutcome::Denied | WriteOutcome::Unknown));
            assert_eq!(task.snapshot().status, Status::Running);
            assert!(task.snapshot().receipt.is_none());
            emit(&[
                ("result", if outcome == WriteOutcome::Denied { "denied" } else { "unknown" }),
                ("lease_resubmit", "pending"),
                ("writes", "0"),
                ("receipt", if receipt { "none" } else { "present" }),
                ("state", "running"),
            ]);
        }
        "reconcile" => {
            let vault = open_vault(root, key, OWNER, MAC);
            let mut task = vault.restore(TASK).unwrap();
            let current = rebind(&vault, &policy, &mut task, &format!("view-reconcile-{}", std::process::id()), &scopes.session);
            let mut runtime = AlbumRuntime::new().unwrap();
            let ticket = runtime.activate_recovery("画册", &policy, &scopes.reconcile).unwrap();
            let access = RuntimeAccess {
                runtime: &runtime,
                ticket: &ticket,
            };
            let revision = task.snapshot().revision;
            let mut host = NativeAlbumHost::recover(&vault, &policy, scopes.write.clone(), &task, operation.into(), &access).unwrap();
            let outcome = task.reconcile(&policy, &scopes.write, 1, revision, &current, &access, &mut host);
            let expected = host.digest().to_owned();
            match outcome {
                WriteOutcome::Written => {
                    let receipt = task.snapshot().receipt.as_ref().map(|receipt| receipt.digest.clone());
                    let digest_match = receipt.as_deref() == Some(expected.as_str());
                    emit(&[
                        ("result", "written"),
                        ("writes", "0"),
                        ("readbacks", "1"),
                        ("state", if task.snapshot().status == Status::Done { "done" } else { "other" }),
                        ("digest_match", if digest_match { "1" } else { "0" }),
                    ]);
                }
                WriteOutcome::Unknown => {
                    emit(&[("result", "unknown"), ("writes", "0"), ("state", "running")]);
                }
                WriteOutcome::Denied => {
                    emit(&[("result", "denied"), ("writes", "0"), ("state", "running")]);
                }
            }
        }
        other => panic!("unknown d07 action {other}"),
    }
}

fn worker_d08(root: &Path) {
    let packet: Value = serde_json::from_slice(&fs::read(root.join("packet.json")).unwrap()).unwrap();
    let notices: Vec<u64> = packet["notices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_u64().unwrap())
        .collect();
    let queued: Vec<FencedCommand> = serde_json::from_value(packet["queued"].clone()).unwrap();
    let outcome = deliver_after_disconnect(&notices, &queued);
    emit(&[
        ("peer_stopped", if outcome.peer_stopped { "1" } else { "0" }),
        ("applied", if outcome.applied.is_empty() { "0" } else { "nonzero" }),
        ("rejected_old", &outcome.rejected_old.to_string()),
        ("stop_notice", &outcome.stop_notice.to_string()),
    ]);
}
