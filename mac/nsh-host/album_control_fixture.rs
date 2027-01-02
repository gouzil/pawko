//! Isolated, single-threaded album executor. The shared task owns all transitions.
use super::*;
use pawko_album::{
    checklist::Checklist,
    handoff::{Token, Write},
    scheduler::{self, Candidate, Scheduler},
    task::TaskControl,
};
use std::io::Write as _;

#[track_caller]
fn check(value: bool) -> Result<(), ()> {
    if value {
        Ok(())
    } else {
        eprintln!("album control check failed at {}", std::panic::Location::caller());
        Err(())
    }
}

pub(super) struct Run {
    selector: Box<dyn Scheduler>,
    peer: Checklist,
    queued: Token,
    current: Token,
}

pub(super) fn scheduler_state(task: &AlbumTask, package: &str, status: Status) -> Result<(), ()> {
    let state = task.snapshot();
    check(state.task_id == ID && state.owner_id == scope(ID, "export.write").user
        && state.executing_device == scope(ID, "export.write").device && state.term == 1
        && state.cover == 2 && state.count == 2 && state.confirmed && state.status == status
        && task.progress() == 2 && task.draft() == "test-private-index-draft"
        && task.plan().is_some_and(|p| p.order() == [0, 1])
        && task.lease().agent() == "original-first" && task.lease().scheduler() == package
        && task.scheduler_version() == Some(1))?;
    let candidates = [Candidate { task, priority: 1 }];
    let rr = scheduler::built_in("round-robin", 1).ok_or(())?.choose(&candidates);
    let high = scheduler::built_in("priority", 1).ok_or(())?.choose(&candidates);
    let ready = matches!(task.lease().write(), Write::Ready);
    check(rr == ready.then_some(0) && high.is_none() && state.receipt.is_some() == (status == Status::Done))?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_| ())?.as_millis();
    let event = json!({"task":state.task_id, "device":state.executing_device, "status":state.status,
        "cover":state.cover, "progress":task.progress(), "draft":"same", "confirmed":state.confirmed,
        "revision":state.revision,"view":state.view_id,"scheduler":task.lease().scheduler(),
        "token":task.lease().token(), "write":task.lease().write(), "rr":rr, "priority":high,
        "head":version(ID)?, "unix_ms":stamp});
    eprintln!("NATIVE_P04_STATE {event}");
    Ok(())
}

impl Album {
    pub(super) fn scheduler_selected(&self) -> Result<(), ()> {
        scheduler_state(&self.task, "round-robin", Status::Running)?;
        check(self.writes == 0 && matches!(self.task.lease().write(), Write::Ready))
    }

    pub(super) fn scheduler_handoff(&mut self) -> Result<(), ()> {
        use pawko_album::handoff::Error as LeaseError;
        let write = scope(ID, "export.write");
        let read = scope(ID, "album.read");
        let lookup = scope(ID, "export.reconcile");
        check(!self.task.session_live() && self.writes == 1 && version(ID)? == 5)?;
        // Unknown blocks the live writer. Reopen the durable Submitted state under a new view.
        let mut next = self.vault.restore(ID).map_err(|_| ())?;
        scheduler_state(&next, "round-robin", Status::Running)?;
        let before = next.snapshot().clone();
        let writer = next.lease().token();
        let submitted = next.lease().write().clone();
        let Write::Submitted { operation, digest, .. } = &submitted else { return Err(()); };
        let late: (String, String) = serde_json::from_slice(
            &fs::read(directory(ID).join("p04-late")).map_err(|_| ())?).map_err(|_| ())?;
        check(operation == OP && (&late.0, &late.1) == (operation, digest)
            && self.preview.is_empty() && next.preview_binding() == self.task.preview_binding())?;
        self.policy.revoke(&read);
        let scopes = [write.clone(), scope(ID, "session.rebind"), scope(ID, "export.confirm"), scope(ID, "cover.select")];
        let permits = scopes.each_ref().map(|s| self.policy.authorize(s));
        let previous = next.rebind_view(&self.policy, &scope(ID, "session.rebind"), before.term,
            before.revision, "mac-handoff".into(), |t| self.vault.checkpoint(t).map_err(|_| ())).map_err(|_| ())?;
        check(version(ID)? == 6 && next.lease().check(&previous).is_ok())?;
        scheduler_state(&next, "round-robin", Status::Running)?;
        let mut expected = next.snapshot().clone();
        expected.revision += 1;
        let current = next.switch_scheduler(&self.policy, &write, before.term, next.snapshot().revision,
            "priority".into(), 1, |t| self.vault.checkpoint(t).map_err(|_| ())).map_err(|_| ())?;
        let saved = self.vault.restore(ID).map_err(|_| ())?;
        scheduler_state(&saved, "priority", Status::Running)?;
        check(version(ID)? == 7 && saved.snapshot() == next.snapshot() && saved.snapshot() == &expected
            && saved.plan() == self.task.plan() && saved.preview_binding() == self.task.preview_binding()
            && saved.lease() == next.lease() && saved.lease().write() == &submitted
            && next.lease().check(&current).is_ok() && next.lease().check(&previous) == Err(LeaseError::Stale)
            && scopes.iter().zip(permits).all(|(s, p)| p.is_some_and(|p| self.policy.current(&p, s)))
            && self.policy.authorize(&read).is_none() && self.policy.authorize(&lookup).is_none()
            && self.policy.authorize(&scope(OTHER, "export.write")).is_none()
            && self.policy.authorize(&scope(ID, "network.connect")).is_none())?;
        // A session fence and the scheduler fence must independently reject the prior writer.
        for token in [&writer, &previous, &current] {
            check(next.lease().check_dispatch(token, OP) == Err(LeaseError::Stale))?;
        }
        for token in [&writer, &writer, &previous] {
            check(next.lease().clone().verified(token, &late.0, late.1.clone()) == Err(LeaseError::Stale))?;
        }
        check(next.lease().write() == &submitted && next.snapshot().receipt.is_none() && version(ID)? == 7)?;
        self.task = next;
        eprintln!("NATIVE_P04_HANDOFF head=5->6->7 rebind=1 switch=1 late=3 dispatch=0 grants=4 source=0 lookup=0 writes={}", self.writes);
        Ok(())
    }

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
    pub(super) fn reject_dispatch(&mut self, token: &Token) -> Result<(), ()> {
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
        let mut host = Probe { inner, calls: 0, reads: 0 };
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

    pub(super) fn interview_handoff(&mut self) -> Result<(), ()> {
        use crate::desktop_chat::InterviewWorker;
        let before = self.task.snapshot().clone();
        check(self.task.lease().agent() == "original-first" && self.task.agent_version() == Some(1)
            && self.task.draft() == "test-private-index-draft" && self.task.preview_binding().is_some())?;
        let confirm = scope(ID, "export.confirm");
        let read = scope(ID, "album.read");
        let old = self.task.lease().token();
        let original = built_in("original-first", 1).ok_or(())?;
        self.check_preserved()?;
        check(original.respond(&self.task, &self.policy, &confirm, &old, "封面")
            .map_err(|_| ())?.contains("第 2 张"))?;
        let grants = [read.clone(), confirm.clone(), scope(ID, "export.write"),
            scope(ID, "cover.select"), scope(ID, "session.rebind")]
            .map(|s| self.policy.authorize(&s).map(|permit| (s, permit)));
        let mut writer = InterviewWorker::launch().ok_or(())?;
        check(writer.turn(0, Some("合成访谈第一段")) == Some((1, 1, false)))?;
        // The second durable receipt gates publication of the new Agent lease.
        let vault = &self.vault;
        let token = self.task.switch_agent(&self.policy, &confirm, before.term, before.revision,
            "date-first".into(), 1, |candidate| {
                eprintln!("NATIVE_P03_FENCE begin head={} old=original-first new=date-first", version(ID)?);
                check(writer.turn(1, Some("合成访谈第二段")) == Some((2, 2, false)))?;
                vault.checkpoint(candidate).map_err(|_| ())
            }).map_err(|_| ())?;
        eprintln!("NATIVE_P03_FENCE published head={}", version(ID)?);
        check(writer.turn(2, Some("合成访谈第三段")) == Some((3, 3, false)))?;
        self.check_preserved()?;
        let saved = self.vault.restore(ID).map_err(|_| ())?;
        let mut expected = before;
        expected.revision += 1;
        check(self.task.snapshot() == &expected && saved.snapshot() == &expected
            && saved.lease() == self.task.lease() && saved.lease().agent() == "date-first"
            && saved.agent_version() == Some(1) && saved.resource() == self.task.resource()
            && saved.draft() == self.task.draft() && saved.progress() == self.task.progress()
            && saved.plan() == self.task.plan() && saved.preview_binding() == self.task.preview_binding()
            && saved.lease().check(&old).is_err() && saved.lease().check(&token).is_ok()
            && grants.iter().all(|g| g.as_ref().is_some_and(|(s, permit)| self.policy.current(permit, s)))
            && self.policy.authorize(&scope(OTHER, "export.write")).is_none()
            && self.policy.authorize(&scope(ID, "network.connect")).is_none()
            && self.policy.authorize(&scope(ID, "export.reconcile")).is_none())?;
        let mut attempted = false;
        let stale = self.task.confirm(&self.policy, &confirm, expected.term, expected.revision,
            &old, &self.provider.access()?, |_| { attempted = true; Err(()) });
        let images = PHOTOS.map(|s| STANDARD.decode(s).expect("built-in test PNG"));
        check(stale == Err(TaskError::Stale) && !attempted
            && original.resume(&self.task, &photos(&images), &album_exporter("画册").ok_or(())?,
                &self.policy, &read, &old, &self.provider.access()?).is_err()
            && original.respond(&self.task, &self.policy, &confirm, &old, "确认").is_err())?;
        let reply = built_in("date-first", 1).ok_or(())?.respond(&self.task, &self.policy, &confirm,
            &token, "草稿").map_err(|_| ())?;
        check(reply.contains("第 2 张") && reply.contains(self.task.draft()) &&
              reply.contains("2 / 2") && reply.contains("待确认"))?;
        let prior = std::mem::take(&mut self.preview);
        check(self.vault.restore(ID).map_err(|_| ())?.snapshot() == &expected && version(ID)? == 4)?;
        self.preview()?;
        self.check_preserved()?;
        check(self.preview == prior && self.task.preview_binding() == saved.preview_binding()
            && !directory(ID).join("body").join(format!("out_{ID}")).try_exists().map_err(|_| ())?)?;
        eprintln!("NATIVE_P03_FENCE ready head={} cover=2 progress=2 draft=same grants=5 stale=denied writes={}", version(ID)?, self.writes);
        Ok(())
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
