//! Only the isolated test driver joins the capture callback to the D04 action model.
//! No change to the signed split page or either production API.
#![allow(dead_code, unused_imports)]
use super::{Arc as SharedArc, Mutex, ViewHost};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use pawko_album::{
    commands::{Command as ScriptedCommand, parse_scripted_command},
    policy::{Policy, Scope},
    voice_service::*,
};
use sha2::{Digest, Sha256};

include!("../fixture.inc");
include!("../scene.inc");

type Owner = SharedArc<Mutex<ViewHost>>;

pub(super) struct Driver {
    room: Room,
    voice: VoiceRuntime,
    ticket: Ticket,
    album: AlbumProgress,
    in_flight: Option<CaptureTicket>,
    speaker: Option<PlaybackTicket>,
    processed: usize,
}

impl Driver {
    pub(super) fn new(owner: &Owner, phase: &str) -> (Policy, Self) {
        owner.lock().unwrap().h.execute(|_| {
            let service = built_in_voice_services().into_iter()
                .find(|s| s.binding.package == "synthetic-clear").unwrap();
            assert!(service.deterministic && !service.network && !service.identity_recognition
                && !service.real_microphone && !service.real_speaker);
            let room = Room::new("p07");
            let (policy, voice, ticket, _, _) = setup(&room, &service.binding.package);
            let actor = scope();
            let album = AlbumProgress::start(&actor.user, &actor.device, "d04-album", 12, 1);
            assert_eq!(result_count(&room.0), 0);
            println!("SCRIPT phase={phase} pid={} owner={:p} builtin={} actor={}/{} local=true test_bridge=true hardware=0", std::process::id(), SharedArc::as_ptr(owner),service.binding.package,actor.user,actor.device);
            Ok((policy, Self {room,voice,ticket,album,in_flight:None,speaker:None,processed:0}))
        }).unwrap()
    }

    pub(super) fn begin(&mut self, owner: &Owner, policy: &Policy, id: &str) {
        owner
            .lock()
            .unwrap()
            .h
            .execute(|_| {
                let c = self
                    .voice
                    .begin_capture(policy, &self.ticket, &format!("c-{id}"))
                    .unwrap();
                self.voice.listen(policy, &self.ticket, id).unwrap();
                if id == "owner-fence" {
                    self.speaker = Some(
                        self.voice
                            .begin_playback(policy, &self.ticket, "p-fence")
                            .unwrap(),
                    );
                }
                assert!(self.in_flight.replace(c).is_none());
                println!(
                    "ARM event={id} capture=pending callback=registered playback_pending={}",
                    self.speaker.is_some()
                );
                Ok(())
            })
            .unwrap();
    }

    // The command is selected by the completed transcript. The matching test-only
    // model performs the action, then we read the effect back before replying.
    fn apply(album: &mut AlbumProgress, text: &str) -> (ScriptedCommand, String) {
        let cmd = parse_scripted_command(text).unwrap();
        let actor = scope();
        let outcome = control(
            &actor.user,
            &actor.device,
            &album.owner,
            &album.executor,
            cmd,
        )
        .unwrap();
        let start = album.view();
        match cmd {
            ScriptedCommand::PauseAlbum => {
                assert!(album.request_pause());
                assert_eq!(album.view().state, "pause_pending");
                assert!(album.confirm_pause());
                assert_eq!(album.view().state, "paused");
                assert_eq!(album.step(), None);
                assert_eq!(album.progress, start.progress);
            }
            ScriptedCommand::ResumeAlbum => {
                assert!(album.resume());
                assert_eq!(album.step(), Some(start.progress + 1));
                assert_eq!(album.view().state, "running");
            }
            _ => panic!("unexpected ordinary command"),
        }
        (cmd, outcome.to_owned())
    }

    fn deliver(&mut self, policy: &Policy, id: &str, phrase: &str) {
        let capture = self.in_flight.take().unwrap();
        let v = &mut self.voice;
        let ticket = &self.ticket;
        let album = &mut self.album;
        let log = events(&self.room.0);
        let start = album.view();
        let initial = result_count(&self.room.0);
        let mic = format!("mic-{id}");
        v.capture_segment(policy, ticket, &capture, &mic, phrase)
            .unwrap();
        let result = v.complete_capture(policy, ticket, &capture).unwrap();
        let mut dispatch = None;
        v.dispatch_callback(policy, ticket, id, || {
            dispatch = Some(Self::apply(album, &result.output));
        })
        .unwrap();
        let (cmd, answer) = dispatch.unwrap();
        assert_eq!(
            v.dispatch_callback(policy, ticket, id, || panic!("duplicate action")),
            Err(Error::Duplicate)
        );
        let play = v
            .begin_playback(policy, ticket, &format!("p-{id}"))
            .unwrap();
        v.play_segment(policy, ticket, &play, &format!("spk-{id}"), &answer)
            .unwrap();
        let reply = v.complete_playback(policy, ticket, &play).unwrap();
        assert_eq!(reply.output, format!("合成播报：{answer}"));
        let saved = events(&self.room.0);
        assert_eq!(&saved[..log.len()], log);
        let tail = &saved[log.len()..];
        assert!(matches!(tail, [
            Event::Captured {request, segment, ..},
            Event::ResultStored {receipt: input},
            Event::PlaybackStarted {request: output, ..},
            Event::Played {request: played, ..},
            Event::ResultStored {receipt: stored}
        ] if request==capture.id() && segment==&mic && input==&result.receipt
            && output==play.id() && played==play.id() && stored==&reply.receipt));
        for (kind, receipt) in [("capture", &result.receipt), ("playback", &reply.receipt)] {
            let key = format!("{kind}:{}", receipt.request);
            let bytes = fs::read(self.room.0.join("results").join(FileJournal::name(
                &scope(),
                "result",
                &key,
            )))
            .unwrap();
            assert_eq!(
                receipt.digest,
                URL_SAFE_NO_PAD.encode(Sha256::digest(&bytes))
            );
        }
        assert_eq!(result_count(&self.room.0), initial + 2);
        self.processed += 1;
        let end = album.view();
        println!(
            "ACTION event={id} transcript={} parsed={cmd:?} result={answer} state={}->{} progress={}->{} revision={}->{} callback=1 duplicate=denied text_reply={} voice_files={} sequences={},{} tail={}",
            result.output,
            start.state,
            end.state,
            start.progress,
            end.progress,
            start.revision,
            end.revision,
            reply.output,
            initial + 2,
            result.receipt.sequence,
            reply.receipt.sequence,
            serde_json::to_string(tail).unwrap()
        );
    }

    pub(super) fn finish(&mut self, owner: &Owner, policy: &Policy, id: &str) {
        let mut view = owner.lock().unwrap();
        view.h
            .execute(|_| {
                let before = self.album.progress;
                self.deliver(policy, id, "暂停相册");
                let next = format!("resume-{id}");
                self.in_flight = Some(
                    self.voice
                        .begin_capture(policy, &self.ticket, &format!("c-{next}"))
                        .unwrap(),
                );
                self.voice.listen(policy, &self.ticket, &next).unwrap();
                self.deliver(policy, &next, "继续相册");
                assert_eq!(self.album.progress, before + 1);
                println!("PAIR_DONE event={id} pause_advance=0 resume_advance=1 restricted=0");
                Ok(())
            })
            .unwrap();
    }

    pub(super) fn check(&self, phase: &str) {
        let expected = if phase == "reopen" { 12 } else { 0 };
        assert_eq!(self.processed, expected);
        assert_eq!(self.album.progress as usize, expected / 2);
        assert_eq!(result_count(&self.room.0), expected * 2);
        let log = events(&self.room.0);
        assert_eq!(log.len(), 1 + expected * 6);
        assert_eq!(
            log.iter()
                .filter(|e| matches!(e, Event::Stopped { .. }))
                .count(),
            0
        );
        println!(
            "ORDINARY phase={phase} actions={expected} progress={} events={} results={} physical_audio=0",
            self.album.progress,
            log.len(),
            result_count(&self.room.0)
        );
    }

    pub(super) fn blocked(&mut self, owner: &Owner, policy: &Policy) {
        let mut view = owner.lock().unwrap();
        let gate = "host recovery required";
        let before = events(&self.room.0);
        let previous = self.album.view();
        let capture = self.in_flight.take().unwrap();
        let pending = self.speaker.take().unwrap();
        assert!(matches!(
            self.voice.status(policy),
            Ok(Transition::Active(_))
        ));
        let mut entered = false;
        let denied = view.h.execute(|_| {
            entered = true;
            self.in_flight = Some(capture.clone());
            self.deliver(policy, "owner-fence", "暂停相册");
            Ok(())
        });
        assert_eq!(denied.unwrap_err(), gate);
        assert!(!entered);
        assert_eq!(view.h.execute(|_| Ok(self.voice.stop())).unwrap_err(), gate);
        assert_eq!(events(&self.room.0), before);
        println!("FENCED active=true ordinary_entered=0 normal_stop_entered=0 event_delta=0");
        let Transition::Waiting {
            stop,
            capture: true,
            playback: true,
            target: None,
        } = self.voice.emergency_stop()
        else {
            panic!()
        };
        let ack = |capture| StopAck {
            capture,
            playback: !capture,
        };
        assert!(matches!(
            self.voice.acknowledge_stop(policy, &stop, ack(true)),
            Ok(StopOutcome::Waiting {
                capture: false,
                playback: true,
                ..
            })
        ));
        assert_eq!(view.h.execute(|_| Ok(())).unwrap_err(), gate);
        let StopOutcome::Settled {
            receipt,
            transition: Transition::Stopped,
        } = self
            .voice
            .acknowledge_stop(policy, &stop, ack(false))
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(
            (receipt.capture_sequence, receipt.playback_sequence),
            (Some(1), Some(2))
        );
        assert_eq!(
            self.voice.acknowledge_stop(policy, &stop, ack(false)),
            Err(Error::Stale)
        );
        assert_eq!(
            self.voice
                .dispatch_callback(policy, &self.ticket, "owner-fence", || panic!(
                    "late command"
                )),
            Err(Error::Stale)
        );
        assert_eq!(
            self.voice.complete_capture(policy, &self.ticket, &capture),
            Err(Error::Stale)
        );
        assert_eq!(
            self.voice.complete_playback(policy, &self.ticket, &pending),
            Err(Error::Stale)
        );
        assert_eq!(self.voice.emergency_stop(), Transition::Stopped);
        assert_eq!(view.h.execute(|_| Ok(())).unwrap_err(), gate);
        assert_eq!(self.album.view(), previous);
        assert_eq!(result_count(&self.room.0), 0);
        let after = events(&self.room.0);
        assert_eq!(&after[..before.len()], before);
        assert_eq!(
            after[before.len()..],
            [
                Event::StopAcknowledged {
                    stop_generation: receipt.stop_generation,
                    capture: true,
                    playback: false
                },
                Event::Stopped { receipt }
            ]
        );
        println!(
            "EMERGENCY pending=2 first_ack=waiting settled=1 late=stale actions=0 results=0 gate=closed tail={}",
            serde_json::to_string(&after[before.len()..]).unwrap()
        );
    }
}
