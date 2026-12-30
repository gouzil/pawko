//! Isolated, single-threaded album executor. The shared task owns all transitions.
use super::*;
use pawko_album::{
    checklist::Checklist,
    handoff::{Token, Write},
    scheduler::{self, Candidate, Scheduler},
    task::TaskControl,
};
use std::io::Write as _;

fn check(value: bool) -> Result<(), ()> {
    if value {
        Ok(())
    } else {
        Err(())
    }
}

pub(super) struct Run {
    selector: Box<dyn Scheduler>,
    peer: Checklist,
    queued: Token,
    current: Token,
}

impl Album {
    fn transition(
        &mut self,
        current: &Token,
        command: TaskControl,
        action: &str,
    ) -> Result<Token, ()> {
        let grant = scope(ID, action);
        self.policy.grant(grant.clone());
        let state = self.task.snapshot();
        let token = self
            .task
            .control(
                &self.policy,
                &grant,
                state.term,
                state.revision,
                current,
                command,
                &self.provider.access()?,
                |next| self.vault.checkpoint(next).map_err(|_| ()),
            )
            .map_err(|_| ())?;
        check(self.task.lease().check(&token).is_ok())?;
        Ok(token)
    }

    // Try the current revision against the real write host, bypassing task selection.
    fn reject_dispatch(&mut self, token: &Token) -> Result<(), ()> {
        let write = scope(ID, "export.write");
        let inner = NativeAlbumHost::new(
            &self.vault,
            &self.policy,
            write.clone(),
            &self.task,
            OP.into(),
            self.preview.clone(),
        )
        .map_err(|_| ())?;
        let digest = inner.digest().to_owned();
        let mut host = Probe { inner, calls: 0 };
        let s = self.task.snapshot();
        let result = self.task.execute(
            &self.policy,
            &write,
            s.term,
            s.revision,
            token,
            OP,
            &digest,
            &self.provider.access()?,
            &mut host,
        );
        check(result == WriteOutcome::Denied && host.calls == 0)
    }

    fn review_after_restart(&mut self) -> Result<(), ()> {
        let s = self.task.snapshot();
        self.task
            .reopen_review(
                &self.policy,
                &scope(ID, "export.confirm"),
                s.term,
                s.revision,
                &self.task.lease().token(),
                &self.provider.access()?,
                |next| self.vault.checkpoint(next).map_err(|_| ()),
            )
            .map_err(|_| ())?;
        self.preview()
    }
}

pub(super) fn drive(album: &mut Album, slot: &mut Option<Run>, op: &str) -> Result<Value, ()> {
    let phase = upgrade::phase();
    if phase != "voice-cross" && phase != "voice-cold" {
        return if op == "status" {
            Ok(json!({"label":""}))
        } else {
            Err(())
        };
    }
    let task = &album.task;
    let dir = std::env::temp_dir().join("pawko-p06-cross");
    if slot.is_none() {
        let read = scope(ID, "task.read");
        let peer = if phase == "voice-cross" {
            Checklist::new(&read.user, &read.device, "peer", "合成清单",
                (1..=7).map(|n| format!("peer-{n}")).collect()).ok_or(())?
        } else {
            // Reuse the completed peer. Restart must not enqueue its last item again.
            let receipt = fs::read(dir.join("peer-7")).map_err(|_| ())?;
            let saved: Value = serde_json::from_slice(&receipt).map_err(|_| ())?;
            let peer: Checklist = serde_json::from_value(saved["task"].clone()).map_err(|_| ())?;
            check(peer.valid() && peer.owner() == read.user && peer.executor() == read.device
                && peer.task_id() == "peer" && peer.progress() == 7 && peer.count() == 7)?;
            peer
        };
        *slot = Some(Run {
            selector: scheduler::built_in(task.lease().scheduler(), 1).ok_or(())?,
            queued: task.lease().token(),
            current: task.lease().token(),
            peer,
        });
    }
    let run = slot.as_mut().ok_or(())?;
    match op {
        "pause" => {
            let state = album.task.snapshot().clone();
            run.current =
                album.transition(&run.current, TaskControl::RequestPause, "task.pause")?;
            let old = scope(ID, "task.pause.ack");
            album.policy.grant(old.clone());
            check(matches!(
                album.task.control(
                    &album.policy,
                    &old,
                    state.term,
                    state.revision,
                    &run.queued,
                    TaskControl::ConfirmPause,
                    &album.provider.access()?,
                    |_| Err(())
                ),
                Err(TaskError::Stale)
            ))?;
        }
        "ack" => {
            run.current =
                album.transition(&run.current, TaskControl::ConfirmPause, "task.pause.ack")?;
        }
        "resume" => {
            run.current = album.transition(&run.current, TaskControl::Resume, "task.resume")?;
            check(run.current != run.queued && album.task.lease().check(&run.queued).is_err())?;
        }
        "review" => {
            check(phase == "voice-cold")?;
            album.review_after_restart()?;
            check(album.task.lease().check(&run.queued).is_err())?;
        }
        "dispatch" => {
            check(phase == "voice-cold" && album.task.snapshot().status == Status::Running)?;
            album.reject_dispatch(&run.queued)?;
            check(album.export(&run.current)?)?;
        }
        "verify" => {
            album.policy.grant(scope(ID, "export.reconcile"));
            album.verify_output()?;
            check(album.writes == 1)?;
        }
        "status" | "tick" | "hold" | "restore" => {}
        _ => return Err(()),
    }
    let state = album.task.snapshot().clone();
    check(
        state.cover == 2
            && album.task.progress() == 2
            && album.task.draft() == "test-private-index-draft"
            && album.task.plan().is_some_and(|p| p.order() == [0, 1]),
    )?;
    let restored = album.vault.restore(ID).map_err(|_| ())?;
    check(
        restored.snapshot() == &state
            && restored.draft() == album.task.draft()
            && restored.lease() == album.task.lease()
            && restored.preview_binding() == album.task.preview_binding(),
    )?;
    if op == "status" {
        return Ok(json!({"status":state.status}));
    }
    let selected = run.selector.choose(&[Candidate {
        task: &album.task,
        priority: 1,
    }]);
    check(selected == (state.status == Status::Running).then_some(0))?;
    let mut denied = false;
    if matches!(state.status, Status::PausePending | Status::Paused) {
        check(
            state.confirmed
                && state.receipt.is_none()
                && album.writes == 0
                && matches!(album.task.lease().write(), Write::Ready)
                && album.task.preview_binding().is_some(),
        )?;
        if phase == "voice-cross" {
            album.reject_dispatch(&run.current)?;
            denied = true;
        }
    }
    let step = if op == "tick" && phase == "voice-cross" {
        let item = run.peer.step().ok_or(())?;
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(dir.join(format!("peer-{}", item.number)))
            .map_err(|_| ())?;
        let receipt = json!({"task":run.peer, "step":item});
        f.write_all(receipt.to_string().as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|_| ())?;
        Some(receipt)
    } else {
        None
    };
    if phase == "voice-cold" { check(run.peer.step().is_none())?; }
    let (voice, offset) = if phase == "voice-cross" {
        let log = dir.join("log");
        (
            crate::interaction_fixture::status()?,
            fs::metadata(log).map_err(|_| ())?.len(),
        )
    } else {
        (Value::Null, 0)
    };
    let event = json!({
        "op": op, "task": state.task_id, "status": state.status, "revision": state.revision,
        "head": version(ID)?, "cover": state.cover, "progress": album.task.progress(),
        "confirmed": state.confirmed, "selected": selected, "denied": denied,
        "writes": album.writes, "peer": run.peer.progress(), "step": step,
        "voice": voice["mode"], "generation": voice["generation"], "offset": offset
    });
    println!("NATIVE_M04_DISPATCH {event}");
    Ok(
        json!({"status":state.status,"selected":selected,"peer":run.peer.progress(),
        "revision":state.revision,"writes":album.writes}),
    )
}
