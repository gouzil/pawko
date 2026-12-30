//! Offline synthetic resource controller. The application process owns the session.
use pawko_album::{
    Snapshot, Status, interaction as i,
    policy::{Policy, Scope},
    task::AlbumTask,
    voice_service as v,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const CLEAR: &str = "synthetic-clear";
const GUIDED: &str = "synthetic-guided";
const HALF: &str = "相册先换到";
static NEXT: AtomicUsize = AtomicUsize::new(0);

pub(super) fn scope(page: &str, action: &str) -> Scope {
    Scope {
        user: "fixture".into(),
        device: "phone".into(),
        page: page.into(),
        action: action.into(),
        task: if cfg!(feature = "n05") {
            "00000000-0000-4000-8000-000000000005"
        } else {
            "conversation"
        }
        .into(),
        resource: "test-input".into(),
    }
}

pub struct Session {
    policy: Policy,
    conversation: Scope,
    album: super::album::Album,
    root: PathBuf,
    draft: String,
    dialogue: i::Interaction,
    speaker: i::Ticket,
    input: i::ResourceTicket,
    output: i::ResourceTicket,
    voice: v::VoiceRuntime,
    ticket: v::Ticket,
    capture: v::CaptureTicket,
    playback: v::PlaybackTicket,
    resume: Option<v::ResumeTicket>,
    phase: &'static str,
    source: &'static str,
    playing: bool,
    continued: bool,
    rejected: usize,
}

fn album_stage(album: &Value) -> &'static str {
    match album["status"].as_str().unwrap() {
        "review" => "待确认",
        "running" => "已确认待执行",
        "pause_pending" => "等待执行端确认暂停",
        "paused" => "已暂停",
        "done" => "已完成",
        _ => unreachable!(),
    }
}

impl Session {
    // A cold shortcut can report absence, never acknowledge resources or recreate a ticket.
    pub fn history(
        bound: &mut Option<(super::album::Album, Policy)>,
        op: &str,
        source: &str,
    ) -> Option<Value> {
        let root = PathBuf::from(super::ROOT);
        let saved: Value = serde_json::from_slice(&fs::read(root.join("state")).ok()?).ok()?;
        let run = saved["run"].as_str()?;
        let id = run.strip_prefix("run-")?.parse::<usize>().ok()?;
        let dir = root.join(format!("run-{id}"));
        let task: AlbumTask = serde_json::from_slice(&fs::read(dir.join("task")).ok()?).ok()?;
        let album = task.snapshot();
        let checked: Snapshot = serde_json::from_slice(&fs::read(dir.join("review")).ok()?).ok()?;
        if saved["album"] != json!(album)
            || saved["proof"]["snapshot"] != saved["album"]
            || album.cover != 2
            || album.count != 2
            || saved["draft"] != HALF
            || task.progress() != 2
            || task.draft() != "synthetic album"
            || task.lease().task() != album.task_id
            || task.session_live()
            || album.task_id != checked.task_id
            || album.term != checked.term
            || album.owner_id != checked.owner_id
            || album.executing_device != checked.executing_device
            || checked.status != Status::Review
            || checked.revision != 3
            || checked.cover != 2
            || checked.confirmed
            || checked.receipt.is_some()
        {
            return None;
        }
        if bound.is_none()
            && *album != checked
            && (!matches!(
                album.status,
                Status::PausePending | Status::Paused | Status::Done
            ) || !album.confirmed
                || !super::album::matches_disk(&task, &dir, &saved["proof"]))
        {
            return None;
        }
        let prior = match saved["phase"].as_str()? {
            "detached" => saved["prior"].as_str()?,
            phase => phase,
        };
        let last = match prior {
            "muted" => "上次已静音",
            "switching" => "上次切换未完成",
            "stopped" => "上次已停止",
            "active" => "上次会话已断开",
            _ => return None,
        };
        let mut proof = saved["proof"].clone();
        if let Some((album, _)) = bound.as_ref() {
            assert_eq!(proof["snapshot"], serde_json::json!(album.snapshot()));
        }
        if op == "authorize"
            && source == "page"
            && matches!(album.status, Status::Paused | Status::PausePending)
            && bound.is_none()
        {
            *bound = Some(super::album::Album::bind(dir, task, &proof));
        }
        if let Some((album, policy)) = bound {
            proof = album.observe(policy, op, source);
        }
        let album = &proof["snapshot"];
        let stage = album_stage(album);
        let authority = if bound.is_some() {
            "已单独授权"
        } else {
            "只读记录"
        };
        let text = format!(
            "{last} · 原会话不可继续 · 无新停止回执\n未发草稿：{HALF}\n相册{stage} · 封面二 · 导出 {} · {authority}",
            proof["calls"]
        );
        Some(
            json!({"text":text,"phase":"detached","prior":prior,"playing":false,"continued":false,
                        "album":album,"draft":HALF,"run":run,"proof":proof,"rebound":bound.is_some()}),
        )
    }

    pub fn new() -> Self {
        // The process-local counter resets on cold launch. Never reuse a prior journal.
        let root = loop {
            let path = PathBuf::from(super::ROOT)
                .join(format!("run-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("create session directory: {e}"),
            }
        };
        let mut policy = Policy::default();
        let album = super::album::Album::new(&mut policy, root.clone());

        let conversation = scope("interaction", "interaction.use");
        let voice_scope = scope("voice", "voice.use");
        policy.grant(conversation.clone());
        policy.grant(voice_scope.clone());
        let (mut dialogue, speaker) = i::Interaction::new(
            &policy,
            conversation.clone(),
            "direct",
            1,
            i::test_journal(),
        )
        .unwrap();
        let (mut voice, ticket) = v::VoiceRuntime::new(
            &policy,
            voice_scope,
            CLEAR,
            v::CAPTURE_CAPABILITY,
            1,
            v::PLAYBACK_CAPABILITY,
            1,
            v::test_journal(root.clone()),
        )
        .unwrap();
        let input = dialogue
            .begin_capture(&policy, &speaker, "input-1")
            .unwrap();
        let output = dialogue
            .begin_playback(&policy, &speaker, "output-1")
            .unwrap();
        let capture = voice.begin_capture(&policy, &ticket, "capture-1").unwrap();
        let playback = voice.begin_playback(&policy, &ticket, "play-1").unwrap();
        let draft = voice
            .capture_segment(&policy, &ticket, &capture, "half", HALF)
            .unwrap();
        assert_eq!(
            dialogue
                .receive(&policy, &speaker, &input, "partial", &draft)
                .unwrap(),
            HALF
        );
        voice
            .play_segment(&policy, &ticket, &playback, "old", "旧答")
            .unwrap();
        voice.listen(&policy, &ticket, "old-listener").unwrap();
        let mut s = Self {
            policy,
            conversation,
            album,
            root,
            draft,
            dialogue,
            speaker,
            input,
            output,
            voice,
            ticket,
            capture,
            playback,
            resume: None,
            phase: "active",
            source: "direct",
            playing: true,
            continued: false,
            rejected: 0,
        };
        s.exclusive();
        s
    }

    fn exclusive(&mut self) {
        let (p, t) = (&self.policy, &self.ticket);
        assert_eq!(self.voice.begin_capture(p, t, "busy"), Err(v::Error::Busy));
        assert_eq!(
            self.dialogue.begin_capture(p, &self.speaker, "busy"),
            Err(i::Error::Busy)
        );
        if self.playing {
            assert_eq!(
                self.voice.begin_playback(p, t, "busy-play"),
                Err(v::Error::Busy)
            );
            assert_eq!(
                self.dialogue.begin_playback(p, &self.speaker, "busy-play"),
                Err(i::Error::Busy)
            );
        }
    }

    fn fence(&mut self) {
        let (p, t, r) = (&self.policy, &self.ticket, &mut self.voice);
        assert!(matches!(
            r.capture_segment(p, t, &self.capture, "late", "迟到"),
            Err(v::Error::Stale | v::Error::Denied)
        ));
        assert!(matches!(
            r.play_segment(p, t, &self.playback, "late", "旧答"),
            Err(v::Error::Stale | v::Error::Denied)
        ));
        assert!(matches!(
            r.dispatch_callback(p, t, "old-listener", || panic!("late callback")),
            Err(v::Error::Stale | v::Error::Denied)
        ));
        assert!(matches!(
            self.dialogue
                .receive(p, &self.speaker, &self.input, "late", "迟到"),
            Err(i::Error::Stale | i::Error::Denied)
        ));
        self.rejected += 1;
    }

    fn switch(&mut self) {
        assert!(matches!(
            self.dialogue
                .switch(&self.policy, &self.speaker, "guided", 1)
                .unwrap(),
            i::Transition::Waiting {
                capture: true,
                playback: true,
                ..
            }
        ));
        assert!(matches!(
            self.voice
                .switch(
                    &self.policy,
                    &self.ticket,
                    GUIDED,
                    v::CAPTURE_CAPABILITY,
                    1,
                    v::PLAYBACK_CAPABILITY,
                    1
                )
                .unwrap(),
            v::Transition::Waiting {
                capture: true,
                playback: true,
                ..
            }
        ));
        self.phase = "switching";
        self.fence();
    }

    // Acknowledgements are synthetic host observations, separate from the launcher input.
    fn ack(&mut self, capture: bool) {
        let v::Transition::Waiting {
            stop,
            capture: c,
            playback: b,
            ..
        } = self.voice.status(&self.policy).unwrap()
        else {
            panic!("not waiting")
        };
        let i::Transition::Waiting {
            stop: other,
            capture: ic,
            playback: ib,
        } = self.dialogue.status(&self.policy).unwrap()
        else {
            panic!("not paired")
        };
        assert_eq!((c, b), (ic, ib));
        let one = self
            .dialogue
            .acknowledge_stop(&self.policy, &other, capture, !capture)
            .unwrap();
        let ack = v::StopAck {
            capture,
            playback: !capture,
        };
        let result = self
            .voice
            .acknowledge_stop(&self.policy, &stop, ack)
            .unwrap();
        #[cfg(feature = "n07")]
        super::n07::mark(
            "voice_ack",
            json!({
                "route": if capture {"capture"} else {"playback"},
                "settled": matches!(&result, v::StopOutcome::Settled { .. })
            }),
        );
        if !capture {
            self.playing = false;
        }
        self.fence();
        match result {
            v::StopOutcome::Waiting {
                capture: c,
                playback: b,
                ..
            } => {
                assert!(
                    matches!(one,i::Transition::Waiting{capture,playback,..} if(capture,playback)==(c,b))
                );
                assert_eq!(
                    self.voice.acknowledge_stop(&self.policy, &stop, ack),
                    Err(v::Error::Duplicate)
                );
            }
            v::StopOutcome::Settled { transition, .. } => {
                assert_eq!(
                    self.voice.acknowledge_stop(&self.policy, &stop, ack),
                    Err(v::Error::Stale)
                );
                assert_eq!(
                    self.dialogue
                        .acknowledge_stop(&self.policy, &other, true, true),
                    Err(i::Error::Stale)
                );
                match (transition, one) {
                    (v::Transition::Active(t), i::Transition::Active(next)) => {
                        assert_eq!(t.binding().package, GUIDED);
                        self.source = "guided";
                        self.begin_fresh(t, next, "guided");
                    }
                    (v::Transition::Muted(token), i::Transition::Stopped) => {
                        self.resume = Some(token);
                        self.phase = "muted";
                    }
                    (v::Transition::Stopped, i::Transition::Stopped) => self.phase = "stopped",
                    _ => panic!("unexpected handoff"),
                }
            }
        }
    }

    fn begin_fresh(&mut self, t: v::Ticket, next: i::Ticket, id: &str) {
        let (p, r) = (&self.policy, &mut self.voice);
        assert_eq!(
            r.begin_capture(p, &t, self.capture.id()),
            Err(v::Error::Duplicate)
        );
        assert_eq!(
            r.begin_playback(p, &t, self.playback.id()),
            Err(v::Error::Duplicate)
        );
        let cap = r.begin_capture(p, &t, &format!("capture-{id}")).unwrap();
        let play = r.begin_playback(p, &t, &format!("play-{id}")).unwrap();
        assert_eq!(
            r.play_segment(p, &t, &play, "old", "旧答"),
            Err(v::Error::Duplicate)
        );
        assert_eq!(
            r.capture_segment(p, &t, &cap, "half", "旧稿"),
            Err(v::Error::Duplicate)
        );
        assert_eq!(
            r.play_segment(p, &t, &self.playback, "other", "旧答"),
            Err(v::Error::Stale)
        );
        let input = self
            .dialogue
            .begin_capture(p, &next, &format!("input-{id}"))
            .unwrap();
        let output = self
            .dialogue
            .begin_playback(p, &next, &format!("output-{id}"))
            .unwrap();
        let partial = r.capture_segment(p, &t, &cap, id, "新片段").unwrap();
        let answer = self
            .dialogue
            .receive(p, &next, &input, id, &partial)
            .unwrap();
        if self.source == "guided" {
            assert!(answer.starts_with("已收到：引导收音："));
        } else {
            assert_eq!(answer, "新片段");
        }
        r.play_segment(p, &t, &play, id, "新答").unwrap();
        r.listen(p, &t, &format!("cb-{id}")).unwrap();
        let mut calls = 0;
        for _ in 0..2 {
            let result = r.dispatch_callback(p, &t, &format!("cb-{id}"), || calls += 1);
            if result.is_err() {
                assert_eq!(result, Err(v::Error::Duplicate));
            }
        }
        assert_eq!(calls, 1);
        self.ticket = t;
        self.speaker = next;
        self.input = input;
        self.output = output;
        self.capture = cap;
        self.playback = play;
        self.playing = true;
        self.phase = "active";
        self.exclusive();
    }

    fn interrupt(&mut self) {
        if self.phase == "switching" {
            self.ack(false);
            return;
        }
        if self.phase != "active" || !self.playing {
            return;
        }
        let (p, t, r) = (&self.policy, &self.ticket, &mut self.voice);
        self.dialogue.complete(&self.output).unwrap();
        r.complete_playback(p, t, &self.playback).unwrap();
        // Release just the playback route. No audio command is sent to Android.
        assert_eq!(
            r.complete_playback(p, t, &self.playback),
            Err(v::Error::Stale)
        );
        assert_eq!(
            r.play_segment(p, t, &self.playback, "late", "迟到"),
            Err(v::Error::Stale)
        );
        r.capture_segment(p, t, &self.capture, "ongoing", "合成续听")
            .unwrap();
        self.dialogue
            .receive(p, &self.speaker, &self.input, "ongoing", "合成续听")
            .unwrap();
        #[cfg(feature = "n07")]
        super::n07::mark(
            "interrupt_receipt",
            json!({"route":"playback", "capture":"continued"}),
        );
        self.playing = false;
        self.exclusive();
    }

    fn halt(&mut self, op: &str) {
        let state = match op {
            "mute" => {
                self.dialogue.stop();
                self.voice.mute(&self.policy, &self.ticket).unwrap()
            }
            "revoke" => {
                self.dialogue.revoke(&mut self.policy);
                self.voice.revoke(&mut self.policy)
            }
            _ => {
                self.dialogue.stop();
                self.voice.emergency_stop()
            }
        };
        self.fence();
        if let (Some(token), v::Transition::Waiting { .. }) = (&self.resume, &state) {
            assert_eq!(
                self.voice.resume(&self.policy, token),
                Err(if op == "revoke" {
                    v::Error::Denied
                } else {
                    v::Error::Busy
                })
            );
        }
        self.phase = if matches!(state, v::Transition::Stopped) {
            "stopped"
        } else {
            "stopping"
        };
        if let v::Transition::Waiting {
            capture,
            playback,
            target: None,
            ..
        } = state
        {
            if playback {
                self.ack(false)
            }
            if capture {
                self.ack(true)
            }
        }
        assert!(matches!(self.phase, "muted" | "stopped"));
        if self.phase == "muted" {
            assert!(matches!(
                self.voice.status(&self.policy),
                Ok(v::Transition::Muted(_))
            ));
        }
        if self.phase == "stopped" {
            if op == "revoke" {
                assert!(matches!(
                    self.voice
                        .begin_capture(&self.policy, &self.ticket, "revoked"),
                    Err(v::Error::Denied)
                ));
            }
            assert!(matches!(
                self.voice.status(&self.policy),
                Ok(v::Transition::Stopped)
            ));
            if let Some(token) = &self.resume {
                assert_eq!(
                    self.voice.resume(&self.policy, token),
                    Err(if op == "revoke" {
                        v::Error::Denied
                    } else {
                        v::Error::Stale
                    })
                );
            }
        }
    }

    pub fn done(&self) -> bool {
        self.phase == "stopped"
    }

    pub fn apply(&mut self, op: &str, origin: &str) -> Value {
        let voice_control = origin == "launcher" || (cfg!(feature = "n07") && origin == "page");
        match (origin, op) {
            ("page", "switch")
                if self.phase == "active" && !self.continued && self.source == "direct" =>
            {
                self.switch()
            }
            ("page", "playback") if self.phase == "switching" && self.playing => self.ack(false),
            ("page", "capture") if self.phase == "switching" => self.ack(true),
            ("page", "resume") if self.phase == "muted" => {
                let token = self.resume.as_ref().unwrap();
                let t = self.voice.resume(&self.policy, token).unwrap();
                assert_eq!(self.voice.resume(&self.policy, token), Err(v::Error::Stale));
                assert_eq!(t.binding(), self.ticket.binding());
                self.fence();
                let (host, next) = i::Interaction::new(
                    &self.policy,
                    self.conversation.clone(),
                    self.source,
                    1,
                    i::test_journal(),
                )
                .unwrap();
                self.dialogue = host;
                let id = if self.continued {
                    format!("resumed-{}", t.generation())
                } else {
                    "resumed".to_string()
                };
                self.continued = true;
                self.begin_fresh(t, next, &id);
            }
            (_, "interrupt") if voice_control => self.interrupt(),
            (_, "mute") if voice_control && matches!(self.phase, "active" | "switching") => {
                self.halt(op)
            }
            (_, "stop") if voice_control => self.halt(op),
            ("launcher", "revoke") => self.halt(op),
            _ => {}
        }
        assert_eq!(self.draft, HALF);
        let proof = self.album.observe(&self.policy, op, origin);
        let album = &proof["snapshot"];
        let stage = album_stage(album);
        let state = match self.phase {
            "switching" if self.playing => "等待收音和播报均停止",
            "switching" => "等待收音停止",
            "muted" => "已静音，点继续才恢复",
            "stopped" => "已停止",
            _ if !self.playing => "已打断，仍在收音",
            _ => "合成收播中",
        };
        let name = if self.source == "direct" {
            "直答 v1"
        } else {
            "引导 v1"
        };
        let condition = if self.phase == "switching" {
            " → 引导 v1"
        } else {
            ""
        };
        let text = format!(
            "{name}{condition} · {state}\n未发草稿：{}\n相册{stage} · 封面二 · 导出 {}",
            self.draft, proof["calls"]
        );
        json!({"text":text,"phase":self.phase,"binding":self.source,"playing":self.playing,
               "continued":self.continued,"late_rejected":self.rejected,"album":album,"proof":proof,"draft":self.draft,
               "run":self.root.file_name().unwrap().to_str().unwrap(),"generation":self.ticket.generation()})
    }
}
