//! Synthetic events and AppKit commands for the isolated Mac package only.
use super::*;
use pawko_album::voice_service::{
    test_journal, CaptureTicket, Error, PlaybackTicket, StopAck, StopOutcome, Ticket, Transition,
    VoiceRuntime, CAPTURE_CAPABILITY, INTERFACE_VERSION, PLAYBACK_CAPABILITY,
};
use policy::{Policy, Scope};
use std::{fs::DirBuilder, os::unix::fs::DirBuilderExt, sync::OnceLock};

const CLEAR: &str = "synthetic-clear";
const GUIDED: &str = "synthetic-guided";
const CAPTURE: StopAck = StopAck { capture: true, playback: false };
const PLAYBACK: StopAck = StopAck { capture: false, playback: true };

fn check(ok: bool) -> Result<(), Error> {
    if ok { Ok(()) } else { Err(Error::Invalid) }
}

struct Session {
    policy: Policy,
    scope: Scope,
    runtime: VoiceRuntime,
    ticket: Ticket,
    capture: CaptureTicket,
    playback: PlaybackTicket,
}

impl Session {
    fn open(name: &str, reopen: bool) -> Result<Self, Error> {
        let root = std::env::temp_dir().join(format!("pawko-p06-{name}"));
        if !reopen {
            DirBuilder::new().mode(0o700).create(&root).map_err(|_| Error::Journal)?;
        }
        let scope = Scope {
            user: "synthetic-user".into(), device: "isolated-mac".into(), page: "voice".into(),
            action: "voice.use".into(), task: "voice-session".into(), resource: "test-audio".into(),
        };
        let mut policy = Policy::default();
        policy.grant(scope.clone());
        let (mut runtime, ticket) = VoiceRuntime::new(&policy, scope.clone(), CLEAR,
            CAPTURE_CAPABILITY, INTERFACE_VERSION, PLAYBACK_CAPABILITY, INTERFACE_VERSION, test_journal(root))?;
        if reopen {
            for prefix in ["old", "new"] {
                check(runtime.begin_capture(&policy, &ticket, &format!("{prefix}-capture")) == Err(Error::Duplicate))?;
                check(runtime.begin_playback(&policy, &ticket, &format!("{prefix}-play")) == Err(Error::Duplicate))?;
                check(runtime.listen(&policy, &ticket, &format!("{prefix}-listener")) == Err(Error::Duplicate))?;
            }
        }
        let prefix = if reopen { "reopen" } else { "old" };
        let capture = runtime.begin_capture(&policy, &ticket, &format!("{prefix}-capture"))?;
        let playback = runtime.begin_playback(&policy, &ticket, &format!("{prefix}-play"))?;
        if reopen {
            for id in ["old", "new"] {
                check(runtime.capture_segment(&policy, &ticket, &capture, id, "late") == Err(Error::Duplicate))?;
                check(runtime.play_segment(&policy, &ticket, &playback, id, "late") == Err(Error::Duplicate))?;
            }
        } else {
            check(runtime.begin_capture(&policy, &ticket, "busy") == Err(Error::Busy))?;
            check(runtime.begin_playback(&policy, &ticket, "busy") == Err(Error::Busy))?;
            check(runtime.capture_segment(&policy, &ticket, &capture, "old", "sample")? == "sample")?;
            check(runtime.play_segment(&policy, &ticket, &playback, "old", "sample")? == "合成播报：sample")?;
            runtime.listen(&policy, &ticket, "old-listener")?;
        }
        Ok(Self { policy, scope, runtime, ticket, capture, playback })
    }

    fn label(&self) -> Result<String, Error> {
        Ok(match self.runtime.status(&self.policy)? {
            Transition::Active(ticket) => format!("{} 已生效", ticket.binding().package),
            Transition::Waiting { capture, playback, target, .. } => {
                let pending = match (capture, playback) {
                    (true, true) => "收音与播报",
                    (true, false) => "收音",
                    (false, true) => "播报",
                    _ => return Err(Error::Invalid),
                };
                format!("等待{pending}停止后生效 · {}", target.as_deref().unwrap_or("停止"))
            }
            Transition::Stopped => "已停止".into(),
        })
    }

    fn switch(&mut self) -> Result<(), Error> {
        let target = if self.ticket.binding().package == CLEAR { GUIDED } else { CLEAR };
        let transition = self.runtime.switch(&self.policy, &self.ticket, target,
            CAPTURE_CAPABILITY, INTERFACE_VERSION, PLAYBACK_CAPABILITY, INTERFACE_VERSION)?;
        check(matches!(transition, Transition::Waiting { capture:true, playback:true, .. }))?;
        self.late()
    }

    fn late(&mut self) -> Result<(), Error> {
        let expected = || if self.policy.authorize(&self.scope).is_some() { Error::Stale } else { Error::Denied };
        let (v, p, t) = (&mut self.runtime, &self.policy, &self.ticket);
        check(v.capture_segment(p, t, &self.capture, "late", "late") == Err(expected()))?;
        check(v.play_segment(p, t, &self.playback, "late", "late") == Err(expected()))?;
        check(v.complete_capture(p, t, &self.capture) == Err(expected()))?;
        check(v.complete_playback(p, t, &self.playback) == Err(expected()))?;
        check(v.begin_capture(p, t, "late-capture") == Err(expected()))?;
        check(v.begin_playback(p, t, "late-play") == Err(expected()))?;
        let mut delivered = false;
        let id = if t.generation() == 1 { "old-listener" } else { "new-listener" };
        check(v.dispatch_callback(p, t, id, || delivered = true) == Err(expected()) && !delivered)
    }

    fn receipt(&mut self, ack: StopAck) -> Result<(), Error> {
        let Transition::Waiting { stop, capture, playback, target } = self.runtime.status(&self.policy)?
            else { return Err(Error::Stale) };
        let outcome = self.runtime.acknowledge_stop(&self.policy, &stop, ack)?;
        match outcome {
            StopOutcome::Waiting { capture: c, playback: p, .. } => {
                self.late()?;
                check(c == (capture && !ack.capture) && p == (playback && !ack.playback))?;
                check(self.runtime.acknowledge_stop(&self.policy, &stop, ack) == Err(Error::Duplicate))?;
            }
            StopOutcome::Settled { receipt, transition } => {
                check(receipt.capture_sequence.is_some() && receipt.playback_sequence.is_some())?;
                check(self.runtime.acknowledge_stop(&self.policy, &stop, ack) == Err(Error::Stale))?;
                check(self.runtime.status(&self.policy)? == transition)?;
                self.late()?;
                match transition {
                    Transition::Active(ticket) if target.as_deref() == Some(ticket.binding().package.as_str()) => {
                        self.activate(ticket)?;
                    }
                    Transition::Stopped if target.is_none() => {}
                    _ => return Err(Error::Invalid),
                }
            }
        }
        Ok(())
    }

    fn activate(&mut self, ticket: Ticket) -> Result<(), Error> {
        let (v, p) = (&mut self.runtime, &self.policy);
        check(ticket.binding().package == GUIDED && ticket.generation() == 2)?;
        check(v.begin_capture(p, &ticket, "old-capture") == Err(Error::Duplicate))?;
        check(v.begin_playback(p, &ticket, "old-play") == Err(Error::Duplicate))?;
        check(v.listen(p, &ticket, "old-listener") == Err(Error::Duplicate))?;
        let capture = v.begin_capture(p, &ticket, "new-capture")?;
        let playback = v.begin_playback(p, &ticket, "new-play")?;
        check(v.capture_segment(p, &ticket, &capture, "new", "sample")? == "引导收音：sample")?;
        check(v.play_segment(p, &ticket, &playback, "new", "sample")? == "引导播报：sample")?;
        for id in ["old", "new"] {
            check(v.capture_segment(p, &ticket, &capture, id, "late") == Err(Error::Duplicate))?;
            check(v.play_segment(p, &ticket, &playback, id, "late") == Err(Error::Duplicate))?;
        }
        v.listen(p, &ticket, "new-listener")?;
        let mut count = 0;
        v.dispatch_callback(p, &ticket, "new-listener", || count += 1)?;
        check(v.dispatch_callback(p, &ticket, "new-listener", || count += 1) == Err(Error::Duplicate) && count == 1)?;
        self.late()?;
        self.ticket = ticket;
        self.capture = capture;
        self.playback = playback;
        Ok(())
    }

    fn command(&mut self, op: &str) -> Result<(), Error> {
        match op {
            "switch" => self.switch(),
            "capture" => self.receipt(CAPTURE),
            "playback" => self.receipt(PLAYBACK),
            "interrupt" => {
                // Only the synthetic playback device supplies this completion.
                if matches!(self.runtime.status(&self.policy)?, Transition::Waiting { .. }) {
                    return self.receipt(PLAYBACK);
                }
                let (v, p, t) = (&mut self.runtime, &self.policy, &self.ticket);
                v.complete_playback(p, t, &self.playback)?;
                check(v.complete_playback(p, t, &self.playback) == Err(Error::Stale))?;
                check(v.play_segment(p, t, &self.playback, "late", "late") == Err(Error::Stale))?;
                check(v.begin_capture(p, t, "second") == Err(Error::Busy))?;
                check(v.capture_segment(p, t, &self.capture, "continued", "sample").is_ok())
            }
            "mute" | "emergency" => {
                let transition = if op == "mute" { self.runtime.stop() } else { self.runtime.emergency_stop() };
                check(matches!(transition, Transition::Waiting { target: None, .. }))?;
                self.late()
            }
            "revoke" => {
                let transition = self.runtime.revoke(&mut self.policy);
                check(matches!(transition, Transition::Waiting { target: None, .. }))?;
                self.late()
            }
            "regrant" => {
                self.policy.grant(self.scope.clone());
                check(self.runtime.begin_capture(&self.policy, &self.ticket, "revived") == Err(Error::Denied))?;
                check(self.runtime.status(&self.policy)? == Transition::Stopped)
            }
            "repeat-stop" => check(self.runtime.emergency_stop() == Transition::Stopped),
            "status" => Ok(()),
            _ => Err(Error::Invalid),
        }
    }
}

static SESSION: OnceLock<Mutex<Option<Session>>> = OnceLock::new();

fn execute(op: &str) -> Result<String, Error> {
    let mut holder = SESSION.get_or_init(|| Mutex::new(None)).lock().map_err(|_| Error::Locked)?;
    if let Some(tag) = op.strip_prefix("start-") {
        check(token(tag))?;
        *holder = Some(Session::open(tag, false)?);
    } else if op == "reopen" {
        *holder = Some(Session::open("switch", true)?);
    } else {
        holder.as_mut().ok_or(Error::Invalid)?.command(op)?;
    }
    holder.as_ref().ok_or(Error::Invalid)?.label()
}

pub(crate) fn control(op: &str) -> Result<Value, ()> {
    let label = execute(op).map_err(|error| eprintln!("P06 {op} {error:?}"))?;
    VIEW.with(|view| if let Some(app) = view.borrow().as_ref() {
        let _ = app.host().send("p06.changed", Value::Null);
    });
    Ok(json!({"label": label}))
}

thread_local! { static VIEW: RefCell<Option<Rc<AppView>>> = const { RefCell::new(None) }; }

#[no_mangle]
pub unsafe extern "C" fn pawko_nsh_test_interaction_create(parent: *mut c_void) -> u64 {
    if parent.is_null() { return 0; }
    let Some(mtm) = MainThreadMarker::new() else { return 0; };
    let Ok(caps) = nsh_engine::parse_capabilities(r#"{"host":["p06.status","p06.switch"]}"#) else { return 0; };
    let mut bundle = Bundle::source(include_str!(env!("PAWKO_NSH_INTERACTION_JS")).into());
    bundle.policy.declared = Some(caps.clone());
    bundle.policy.granted = Some(caps);
    set_ui_sets(vec![nsh_base::registry()]);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let Some(dir) = private_view_dir("interaction", id) else { return 0; };
    let app = AppView::new(mtm, AppOptions {
        app_id: "local.pawko.test.interaction".into(), data_dir: Some(dir),
        cache: nsh_engine::CacheOptions::off(), ..AppOptions::default()
    });
    for (cap, op) in [("p06.status", "status"), ("p06.switch", "switch")] {
        app.host().handle(cap, move |call| match execute(op) {
            Ok(label) => call.resolve(Value::String(label)),
            Err(_) => call.reject("拒绝"),
        });
    }
    let parent = unsafe { &*(parent as *const NSView) };
    let child = app.view();
    child.setFrame(parent.bounds());
    child.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
    parent.addSubview(&child);
    app.load(bundle.into());
    VIEW.with(|view| *view.borrow_mut() = Some(app));
    id
}

#[no_mangle]
pub extern "C" fn pawko_nsh_test_interaction_destroy() {
    VIEW.with(|view| if let Some(app) = view.borrow_mut().take() {
        app.stop();
        app.view().removeFromSuperview();
    });
}
