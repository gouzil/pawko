//! Only linked by the isolated N07 replay. No page receives a voice handle.
use super::{Arc as HostArc, Shared, TASK_APP, TaskTickets, TrustInput, conversation};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use pawko_album::{
    checklist::{Checklist, State},
    policy::{Policy, Scope},
    voice_service::*,
};
use sha2::{Digest, Sha256};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

// Fixed voice test fixture, copied from the same commit as VoiceRuntime.
include!("fixture.inc");

static CLOCK: OnceLock<Instant> = OnceLock::new();
static PULSES: AtomicUsize = AtomicUsize::new(0);
static FIRST: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static ALIVE: AtomicUsize = AtomicUsize::new(0);

fn us() -> u64 {
    CLOCK.get().unwrap().elapsed().as_micros() as u64
}

pub fn marker(data: &serde_json::Value) {
    if data == "spin" {
        let at = us();
        FIRST.compare_exchange(0, at, Ordering::SeqCst, Ordering::SeqCst).ok();
        LAST.store(at, Ordering::SeqCst);
        PULSES.fetch_add(1, Ordering::SeqCst);
    } else if data == "alive" {
        ALIVE.fetch_add(1, Ordering::SeqCst);
    }
}

pub fn budget() -> Duration {
    Duration::from_millis(match std::env::var("N07_BUDGET").unwrap().as_str() {
        "800" => 800,
        "1600" => 1600,
        _ => panic!("unsupported test budget"),
    })
}

pub struct Probe {
    room: Room,
    policy: Policy,
    voice: VoiceRuntime,
    ticket: Ticket,
    list: Checklist,
    pending: Option<(CaptureTicket, PlaybackTicket)>,
    inputs: Vec<String>,
    outputs: Vec<String>,
}

impl Probe {
    pub fn start(state: &HostArc<Mutex<Shared>>, task: &TaskTickets, trust: &TrustInput<'_>) -> Self {
        CLOCK.set(Instant::now()).unwrap();
        let synthetic = built_in_voice_services();
        assert!(synthetic.iter().any(|v| v.binding.package == "synthetic-clear"
            && v.deterministic
            && !v.network
            && !v.identity_recognition
            && !v.real_microphone
            && !v.real_speaker));
        assert_eq!((scope().user.as_str(), scope().device.as_str()), ("alice", "isolated"));
        println!(
            "SYNTHETIC host_pid={} main={:?} package=synthetic-clear hardware=0 network=0 owner_scope=alice/isolated",
            std::process::id(),
            std::thread::current().id()
        );
        let mut g = state.lock().unwrap();
        let mut list = None;
        assert!(
            conversation::claim(
                &mut g.h,
                &task.generate,
                &task.version,
                TASK_APP,
                "checklist-first",
                trust,
                |request| {
                    assert_eq!(request.prompt, "synthetic checklist task");
                    assert!(list.is_none());
                    list = Checklist::new(
                        "alice",
                        "isolated",
                        "checklist-first",
                        "synthetic",
                        vec!["one".into(), "two".into(), "three".into(), "four".into()],
                    );
                    Ok(())
                }
            )
            .unwrap()
        );
        g.h.execute(|_| {
            let room = Room::new("n07");
            let (policy, voice, ticket, _, _) = setup(&room, "synthetic-clear");
            let mut probe = Self {
                room,
                policy,
                voice,
                ticket,
                list: list.unwrap(),
                pending: None,
                inputs: vec![],
                outputs: vec![],
            };
            probe.step(1);
            probe.pair("before");
            probe.pending = Some(probe.open("interrupt"));
            Ok(probe)
        })
        .unwrap()
    }

    fn step(&mut self, number: u32) {
        let step = self.list.step().unwrap();
        assert_eq!(step.number, number);
        assert_eq!(step.item, ["one", "two", "three", "four"][(number - 1) as usize]);
        assert_eq!(step.done, number == 4);
        println!(
            "LIST t_us={} id={} step={number} item={} done={}",
            us(),
            self.list.task_id(),
            step.item,
            step.done
        );
    }

    fn open(&mut self, id: &str) -> (CaptureTicket, PlaybackTicket) {
        let p = &self.policy;
        let t = &self.ticket;
        let v = &mut self.voice;
        let c = v.begin_capture(p, t, &format!("c-{id}")).unwrap();
        let b = v.begin_playback(p, t, &format!("p-{id}")).unwrap();
        let mic = format!("mic-{id}");
        let spk = format!("speaker-{id}");
        assert_eq!(v.capture_segment(p, t, &c, &mic, id).unwrap(), id);
        assert_eq!(v.play_segment(p, t, &b, &spk, id).unwrap(), format!("合成播报：{id}"));
        assert_eq!(v.capture_segment(p, t, &c, &mic, id), Err(Error::Duplicate));
        assert_eq!(v.play_segment(p, t, &b, &spk, id), Err(Error::Duplicate));
        self.inputs.push(mic);
        self.outputs.push(spk);
        println!(
            "PAIR t_us={} id={id} generation={} capture={} playback={} duplicate_segments=denied",
            us(),
            t.generation(),
            c.id(),
            b.id()
        );
        (c, b)
    }

    fn pair(&mut self, id: &str) {
        let (c, b) = self.open(id);
        self.finish(id, c, b);
    }

    fn finish(&mut self, id: &str, c: CaptureTicket, b: PlaybackTicket) {
        let p = &self.policy;
        let t = &self.ticket;
        let v = &mut self.voice;
        let input = v.complete_capture(p, t, &c).unwrap();
        let output = v.complete_playback(p, t, &b).unwrap();
        assert_eq!(input.output, id);
        assert_eq!(output.output, format!("合成播报：{id}"));
        for (session, receipt) in [(c.id(), input.receipt), (b.id(), output.receipt)] {
            assert_eq!(receipt.request, session);
            assert_eq!(receipt.binding, *t.binding());
            assert_eq!(receipt.generation, t.generation());
            let path = self.room.0.join("results").join(FileJournal::name(
                &scope(),
                "result",
                &format!("{}:{}", if session == c.id() { "capture" } else { "playback" }, session),
            ));
            assert_eq!(receipt.digest, URL_SAFE_NO_PAD.encode(Sha256::digest(fs::read(path).unwrap())));
            println!(
                "RESULT t_us={} request={session} sequence={} hash={}",
                us(),
                receipt.sequence,
                receipt.digest
            );
        }
        assert_eq!(v.complete_capture(p, t, &c), Err(Error::Stale));
        assert_eq!(v.complete_playback(p, t, &b), Err(Error::Stale));
    }

    fn interrupt(&mut self, mute: bool) {
        let p = &self.policy;
        let t = &self.ticket;
        let v = &mut self.voice;
        let kind = if mute { "mute" } else { "stop" };
        let (mic_route, speaker_route) = self.pending.take().unwrap();
        let id = if mute { "interrupt" } else { "cancel" };
        assert_eq!(mic_route.id(), format!("c-{id}"));
        assert_eq!(speaker_route.id(), format!("p-{id}"));
        v.listen(p, t, kind).unwrap();
        let state = if mute { v.mute(p, t).unwrap() } else { v.stop() };
        let Transition::Waiting { stop, capture: true, playback: true, target: None } = state else { panic!() };
        assert_eq!(v.capture_segment(p, t, &mic_route, "late-mic", "discard"), Err(Error::Stale));
        assert_eq!(v.play_segment(p, t, &speaker_route, "late-speaker", "discard"), Err(Error::Stale));
        let mic = StopAck { capture: true, playback: false };
        let speaker = StopAck { capture: false, playback: true };
        assert!(matches!(
            v.acknowledge_stop(p, &stop, mic),
            Ok(StopOutcome::Waiting { capture: false, playback: true, .. })
        ));
        assert_eq!(v.acknowledge_stop(p, &stop, mic), Err(Error::Duplicate));
        println!("ACK t_us={} kind={kind} capture=1 playback=0 waiting=true duplicate=denied", us());
        let StopOutcome::Settled { receipt, transition } = v.acknowledge_stop(p, &stop, speaker).unwrap()
        else {
            panic!()
        };
        assert_eq!(v.acknowledge_stop(p, &stop, speaker), Err(Error::Stale));
        assert_eq!(v.dispatch_callback(p, t, kind, || panic!("late callback")), Err(Error::Stale));
        assert_eq!(v.begin_playback(p, t, "late"), Err(Error::Stale));
        assert_eq!(receipt.generation, t.generation());
        assert!(receipt.stop_generation > receipt.generation);
        assert_eq!(receipt.binding, *t.binding());

        assert_eq!(v.complete_capture(p, t, &mic_route), Err(Error::Stale));
        assert_eq!(v.complete_playback(p, t, &speaker_route), Err(Error::Stale));
        println!(
            "ACK t_us={} kind={kind} confirmed=true generation={} stop_generation={} capture_seq={} playback_seq={} late=denied",
            us(),
            receipt.generation,
            receipt.stop_generation,
            receipt.capture_sequence.unwrap(),
            receipt.playback_sequence.unwrap()
        );
        if let Transition::Muted(resume) = transition {
            assert!(mute);
            let current = v.resume(p, &resume).unwrap();
            assert_eq!(v.resume(p, &resume), Err(Error::Stale));
            assert!(current.generation() > t.generation());
            self.ticket = current;
        } else {
            assert!(!mute);
            assert_eq!(transition, Transition::Stopped);
        }
    }

    pub fn overlap<T>(&mut self, state: &HostArc<Mutex<Shared>>, gesture: impl FnOnce() -> T) -> T {
        std::thread::scope(|s| {
            let worker = s.spawn(|| {
                let end = Instant::now() + Duration::from_secs(6);
                while PULSES.load(Ordering::SeqCst) == 0 {
                    assert!(Instant::now() < end, "no JS marker");
                    std::thread::yield_now();
                }
                let mut guard = state.lock().unwrap();
                guard
                    .h
                    .execute(|_| {
                        let inside = us();
                        println!("GATE t_us={inside} same_owner=true worker={:?}", std::thread::current().id());
                        self.interrupt(true);
                        self.step(2);
                        self.pair("inside");
                        self.pending = Some(self.open("cancel"));
                        self.interrupt(false);
                        // Explicit new session, no implicit restart of the stopped one.
                        let (policy, voice, ticket, _, _) = setup(&self.room, "synthetic-clear");
                        self.policy = policy;
                        self.voice = voice;
                        self.ticket = ticket;
                        self.pending = Some(self.open("across"));
                        let done = us();
                        (inside < done).then_some((inside, done)).ok_or("missing timestamps".into())
                    })
                    .unwrap()
            });
            let start = us();
            let result = gesture();
            let returned = us();
            let (inside, done) = worker.join().unwrap();
            let first = FIRST.load(Ordering::SeqCst);
            let last = LAST.load(Ordering::SeqCst);
            println!(
                "WINDOW start={start} first_js={first} inside={inside} done={done} last_js={last} returned={returned} pulses={} budget_ms={} unit=us",
                PULSES.load(Ordering::SeqCst),
                budget().as_millis()
            );
            assert!(start <= first && first <= inside && done < last && last <= returned);
            assert!(PULSES.load(Ordering::SeqCst) >= 2);
            assert!(last - first >= budget().as_micros() as u64 * 8 / 10);
            assert!(last - first < budget().as_micros() as u64 * 15 / 10);
            assert!(returned - start < 5_000_000);
            result
        })
    }

    pub fn before_exit(&mut self, state: &HostArc<Mutex<Shared>>) {
        state
            .lock()
            .unwrap()
            .h
            .execute(|_| {
                self.step(3);
                let (c, b) = self.pending.take().unwrap();
                self.finish("across", c, b);
                println!("VOICE t_us={} pre_exit=confirmed after_engine_return=true", us());
                Ok(())
            })
            .unwrap();
    }
    pub fn after(&mut self, state: &HostArc<Mutex<Shared>>, failed: bool) {
        let mut g = state.lock().unwrap();
        let saved = events(&self.room.0);
        let mut entered = 0;
        let result = g.h.execute(|_| {
            entered += 1;
            self.step(4);
            self.pair("after");
            assert_eq!(self.voice.stop(), Transition::Stopped);
            Ok(())
        });
        assert_eq!(result.is_err(), failed);
        assert_eq!(entered, usize::from(!failed));
        if failed {
            assert_eq!(saved, events(&self.room.0));
            // The closed host must not dispatch even stop or mute in this fixture.
            for action in ["mute", "stop", "capture", "playback"] {
                let rejected =
                    g.h.execute(|_| -> Result<(), String> { panic!("blocked command entered: {action}") });
                assert_eq!(rejected.unwrap_err(), "host recovery required");
                println!("BLOCK t_us={} command={action} entered=0", us());
            }
            assert_eq!(self.list.progress(), 3);
        } else {
            assert_eq!(self.list.state(), State::Done);
            assert_eq!(self.list.step(), None);
        }
        let rows = events(&self.room.0);
        let mut received = Vec::new();
        let mut played = Vec::new();
        let mut receipts = Vec::new();
        let mut stops = Vec::new();
        let mut opened = Vec::new();
        for row in &rows {
            match row {
                Event::CaptureStarted { request, sequence, .. }
                | Event::PlaybackStarted { request, sequence, .. } => opened.push((request.clone(), *sequence)),
                Event::Captured { segment, .. } => received.push(segment.clone()),
                Event::Played { segment, .. } => played.push(segment.clone()),
                Event::ResultStored { receipt } => receipts.push(receipt.request.clone()),
                Event::Stopped { receipt } => {
                    stops.push((receipt.capture_sequence.unwrap(), receipt.playback_sequence.unwrap()))
                }
                _ => {}
            }
        }
        let ids = if failed {
            vec!["before", "interrupt", "inside", "cancel", "across"]
        } else {
            vec!["before", "interrupt", "inside", "cancel", "across", "after"]
        };
        assert_eq!(received, ids.iter().map(|i| format!("mic-{i}")).collect::<Vec<_>>());
        assert_eq!(played, ids.iter().map(|i| format!("speaker-{i}")).collect::<Vec<_>>());
        assert_eq!(received, self.inputs);
        assert_eq!(played, self.outputs);
        let mut results = vec!["c-before", "p-before", "c-inside", "p-inside", "c-across", "p-across"];
        if !failed {
            results.extend(["c-after", "p-after"]);
        }
        assert_eq!(receipts, results);
        assert_eq!(result_count(&self.room.0), receipts.len());
        assert!(!rows.iter().any(|row| matches!(row, Event::Confirmed { .. })));
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(opened[2 * i].0, format!("c-{id}"));
            assert_eq!(opened[2 * i + 1].0, format!("p-{id}"));
        }
        assert_eq!(opened.len(), ids.len() * 2);
        assert_eq!(stops, [(opened[2].1, opened[3].1), (opened[6].1, opened[7].1)]);
        println!(
            "JOURNAL t_us={} entered={entered} host_error={:?} steps={} capture={received:?} playback={played:?} results={receipts:?} stopped={stops:?} replay=0 omissions=0",
            us(),
            result.err(),
            self.list.progress()
        );
    }
}

pub fn returned(
    limited: &mut super::Headless,
    sender: &HostArc<Mutex<Option<super::HostSender>>>,
    held: &HostArc<Mutex<Vec<super::HostCall>>>,
    install: &Path,
    error: &str,
) {
    assert!(error.contains(&format!("budget of {} ms", budget().as_millis())));
    assert!(error.contains("interrupted"));
    assert_eq!(held.lock().unwrap().len(), 1);
    limited.wait_for("Ready").unwrap();
    assert!(!sender.lock().unwrap().as_ref().unwrap().is_closed());
    limited
        .drag(
            "label:儿童 weight",
            super::Point::new(super::Points(30.), super::Points(0.)),
            super::DragOptions::default(),
        )
        .unwrap();
    assert_eq!(ALIVE.load(Ordering::SeqCst), 1);
    let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();
    let writes: i64 = db.query_row("SELECT count(*) FROM n07_audit", [], |r| r.get(0)).unwrap();
    assert_eq!(writes, 0);
    assert_eq!(held.lock().unwrap().len(), 1);
    println!(
        "ENGINE t_us={} post_error_callback={} auto_stop=false real_held=1 writes=0",
        us(),
        ALIVE.load(Ordering::SeqCst)
    );
}
