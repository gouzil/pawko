use super::*;

fn mute_ticket(transition: Transition) -> ResumeTicket {
    let Transition::Muted(ticket) = transition else { panic!("expected muted voice") };
    ticket
}

const MIC: StopAck = StopAck { capture: true, playback: false };
const SPEAKER: StopAck = StopAck { capture: false, playback: true };

#[test]
fn dual_route_mute_waits_for_both_receipts_then_resumes_explicitly_once() {
    let room = Room::new("dual-mute");
    let (policy, mut voice, old, _, counts) = setup(&room, "synthetic-clear");
    let capture = voice.begin_capture(&policy, &old, "mic").unwrap();
    let playback = voice.begin_playback(&policy, &old, "speaker").unwrap();
    let draft = voice.capture_segment(&policy, &old, &capture, "partial", "unfinished").unwrap();
    voice.play_segment(&policy, &old, &playback, "played", "old").unwrap();
    voice.listen(&policy, &old, "callback").unwrap();
    let Transition::Waiting { stop, capture: true, playback: true, target: None } =
        voice.mute(&policy, &old).unwrap()
    else {
        panic!()
    };
    assert_eq!(voice.begin_capture(&policy, &old, "again"), Err(Error::Stale));
    assert_eq!(voice.play_segment(&policy, &old, &playback, "late", "old"), Err(Error::Stale));
    assert_eq!(voice.capture_segment(&policy, &old, &capture, "late", "old"), Err(Error::Stale));
    assert_eq!(voice.complete_capture(&policy, &old, &capture), Err(Error::Stale));
    assert_eq!(voice.complete_playback(&policy, &old, &playback), Err(Error::Stale));
    assert_eq!(voice.dispatch_callback(&policy, &old, "callback", || panic!()), Err(Error::Stale));
    assert_eq!(
        voice.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: true }),
        Err(Error::Invalid)
    );
    assert!(matches!(
        voice.acknowledge_stop(&policy, &stop, MIC),
        Ok(StopOutcome::Waiting { capture: false, playback: true, target: None, .. })
    ));
    assert_eq!(voice.acknowledge_stop(&policy, &stop, MIC), Err(Error::Duplicate));
    assert!(matches!(voice.status(&policy), Ok(Transition::Waiting { .. })));
    let StopOutcome::Settled { receipt, transition } = voice.acknowledge_stop(&policy, &stop, SPEAKER).unwrap()
    else {
        panic!()
    };
    assert_eq!(receipt.capture_sequence, Some(capture.sequence));
    assert_eq!(receipt.playback_sequence, Some(playback.sequence));
    let token = mute_ticket(transition);
    assert_eq!(voice.status(&policy), Ok(Transition::Muted(token.clone())));
    assert_eq!(voice.acknowledge_stop(&policy, &stop, SPEAKER), Err(Error::Stale));
    let current = voice.resume(&policy, &token).unwrap();
    assert_eq!(draft, "unfinished");
    assert_eq!(result_count(&room.0), 0);
    assert_eq!(counts.stores.load(Ordering::SeqCst), 0);
    assert!(voice.capture.is_none() && voice.playback.is_none());
    assert!(current.generation() > old.generation());
    assert_eq!(current.binding(), old.binding());
    assert_eq!(voice.resume(&policy, &token), Err(Error::Stale));
    assert_eq!(voice.begin_capture(&policy, &old, "late"), Err(Error::Stale));
    assert_eq!(voice.dispatch_callback(&policy, &old, "callback", || panic!()), Err(Error::Stale));
    assert_eq!(voice.begin_playback(&policy, &current, "speaker"), Err(Error::Duplicate));
    let next = voice.begin_playback(&policy, &current, "new-speaker").unwrap();
    assert_eq!(voice.play_segment(&policy, &current, &next, "played", "old"), Err(Error::Duplicate));
    assert_eq!(voice.play_segment(&policy, &current, &playback, "late", "old"), Err(Error::Stale));
    assert_eq!(voice.begin_capture(&policy, &current, "mic"), Err(Error::Duplicate));
    let next_capture = voice.begin_capture(&policy, &current, "new-mic").unwrap();
    assert_eq!(voice.capture_segment(&policy, &current, &next_capture, "partial", "old"), Err(Error::Duplicate));
    assert_eq!(voice.capture_segment(&policy, &current, &capture, "late", "old"), Err(Error::Stale));
    voice.capture_segment(&policy, &current, &next_capture, "fresh", "new").unwrap();
    assert_eq!(voice.complete_capture(&policy, &current, &next_capture).unwrap().output, "new");
    assert_eq!(counts.stores.load(Ordering::SeqCst), 1);
    assert_eq!(events(&room.0).iter().filter(|event| matches!(event, Event::Played { .. })).count(), 1);
    println!("VOICE_MUTE dual=waiting>partial>muted>explicit_active previous_ticket=stale duplicate_resume=stale old_played=1 draft_stores=0");
}

fn settled(voice: &mut VoiceRuntime, policy: &Policy, stop: &StopTicket, ack: StopAck) -> ResumeTicket {
    let StopOutcome::Settled { transition, .. } = voice.acknowledge_stop(policy, stop, ack).unwrap() else {
        panic!("a resource is still waiting");
    };
    mute_ticket(transition)
}

#[test]
fn idle_or_one_route_uses_only_live_resources_and_keeps_other_tasks_running() {
    use crate::checklist::{Checklist, State};
    let mut paused =
        Checklist::new("user", "device", "paused", "album", vec!["one".into(), "two".into()]).unwrap();
    let mut other =
        Checklist::new("user", "device", "unrelated", "list", vec!["a".into(), "b".into(), "c".into()]).unwrap();
    paused.step().unwrap();
    assert!(paused.request_pause() && paused.confirm_pause());
    let saved = paused.clone();
    for (i, route) in [None, Some(MIC), Some(SPEAKER)].into_iter().enumerate() {
        let room = Room::new("single-route");
        let (policy, mut voice, old, _, counts) = setup(&room, "synthetic-clear");
        match route {
            Some(MIC) => {
                voice.begin_capture(&policy, &old, "capture").unwrap();
            }
            Some(SPEAKER) => {
                voice.begin_playback(&policy, &old, "play").unwrap();
            }
            _ => (),
        }
        voice.listen(&policy, &old, "pending").unwrap();
        let locked = room.0.join("lock");
        File::create(&locked).unwrap();
        let locks = counts.locks.load(Ordering::SeqCst);
        let state = voice.mute(&policy, &old).unwrap();
        assert_eq!(counts.locks.load(Ordering::SeqCst), locks);
        assert_eq!(other.step().unwrap().number, i as u32 + 1);
        fs::remove_file(locked).unwrap();
        assert_eq!(voice.dispatch_callback(&policy, &old, "pending", || panic!()), Err(Error::Stale));
        let token = if let Some(ack) = route {
            let Transition::Waiting { stop, capture, playback, target: None } = state else { panic!() };
            assert_eq!((capture, playback), (ack.capture, ack.playback));
            let wrong = StopAck { capture: !capture, playback: !playback };
            assert_eq!(voice.acknowledge_stop(&policy, &stop, wrong), Err(Error::Invalid));
            assert_eq!(
                voice.acknowledge_stop(&policy, &stop, StopAck { capture: false, playback: false }),
                Err(Error::Invalid)
            );
            settled(&mut voice, &policy, &stop, ack)
        } else {
            mute_ticket(state)
        };
        assert_eq!(voice.begin_playback(&policy, &old, "forbidden"), Err(Error::Stale));
        assert_eq!(
            voice.switch(&policy, &old, "synthetic-clear", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1),
            Err(Error::Stale)
        );
        assert_eq!(voice.mute(&policy, &old), Err(Error::Stale));
        assert_eq!(counts.stores.load(Ordering::SeqCst), 0);
        assert_eq!(
            events(&room.0).iter().filter(|event| matches!(event, Event::Stopped { .. })).count(),
            usize::from(route.is_some())
        );
        let next = voice.resume(&policy, &token).unwrap();
        assert_eq!(voice.status(&policy), Ok(Transition::Active(next.clone())));
        assert_eq!(voice.listen(&policy, &next, "pending"), Err(Error::Duplicate));
        let current = mute_ticket(voice.mute(&policy, &next).unwrap());
        assert_eq!(voice.resume(&policy, &token), Err(Error::Stale));
        assert_eq!(voice.mute(&policy, &old), Err(Error::Stale));
        let newest = voice.resume(&policy, &current).unwrap();
        assert!(newest.generation() > next.generation());
        assert_eq!(voice.stop(), Transition::Stopped);
        assert_eq!(voice.resume(&policy, &current), Err(Error::Stale));
        assert_eq!(paused, saved);
        assert_eq!(paused.state(), State::Paused);
        assert_eq!(paused.step(), None);
        assert_eq!(result_count(&room.0), 0);
    }
    assert_eq!(other.state(), State::Done);
    println!("VOICE_MUTE idle=direct single_capture=1 single_playback=1 journal_busy_fence=immediate unrelated_steps=3 paused_steps_added=0");
}

#[test]
fn mute_cancels_handoff_even_after_partial_receipt_and_retains_the_source() {
    for partial in [false, true] {
        let room = Room::new("mute-handoff");
        let (policy, mut voice, source, _, _) = setup(&room, "synthetic-clear");
        voice.begin_capture(&policy, &source, "capture").unwrap();
        voice.begin_playback(&policy, &source, "playback").unwrap();
        let Transition::Waiting { stop, target: Some(package), .. } = voice
            .switch(&policy, &source, "synthetic-guided", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1)
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(package, "synthetic-guided");
        if partial {
            assert!(matches!(voice.acknowledge_stop(&policy, &stop, SPEAKER), Ok(StopOutcome::Waiting { .. })));
        }
        let Transition::Waiting { stop: muted_stop, capture: true, playback, target: None } =
            voice.mute(&policy, &source).unwrap()
        else {
            panic!()
        };
        assert_eq!(stop, muted_stop);
        assert_eq!(playback, !partial);
        if partial {
            assert_eq!(voice.acknowledge_stop(&policy, &stop, SPEAKER), Err(Error::Duplicate));
        } else {
            assert!(matches!(
                voice.acknowledge_stop(&policy, &stop, SPEAKER),
                Ok(StopOutcome::Waiting { target: None, .. })
            ));
        }
        let token = settled(&mut voice, &policy, &stop, MIC);
        assert_eq!(voice.acknowledge_stop(&policy, &stop, MIC), Err(Error::Stale));
        assert_eq!(voice.status(&policy), Ok(Transition::Muted(token.clone())));
        assert_eq!(voice.resume(&policy, &token).unwrap().binding(), source.binding());
        assert!(events(&room.0)
            .iter()
            .all(|e| !matches!(e,Event::Activated{binding,..} if binding.package=="synthetic-guided")));
        assert_eq!(result_count(&room.0), 0);
    }
    println!("VOICE_MUTE handoff=cancelled partial_ack_retained=1 target_activated=0 resumed_source=1");
}

#[test]
fn stop_emergency_revoke_and_external_regrant_cannot_restore_muted_authority() {
    for action in ["end", "emergency", "revoke", "external"] {
        let room = Room::new(action);
        let (mut policy, mut voice, old, _, _) = setup(&room, "synthetic-clear");
        let token = mute_ticket(voice.mute(&policy, &old).unwrap());
        match action {
            "end" => assert_eq!(voice.stop(), Transition::Stopped),
            "emergency" => assert_eq!(voice.emergency_stop(), Transition::Stopped),
            "revoke" => assert_eq!(voice.revoke(&mut policy), Transition::Stopped),
            _ => policy.revoke(&scope()),
        }
        let revoked = matches!(action, "revoke" | "external");
        if revoked {
            assert_eq!(voice.resume(&policy, &token), Err(Error::Denied));
            policy.grant(scope());
        }
        assert_eq!(voice.resume(&policy, &token), Err(if revoked { Error::Denied } else { Error::Stale }));
        let (another, mut next, own, _, _) = setup(&room, "synthetic-clear");
        let fresh = mute_ticket(next.mute(&another, &own).unwrap());
        assert_eq!(next.resume(&another, &token), Err(Error::Stale));
        assert!(next.resume(&another, &fresh).is_ok());
    }
    println!("VOICE_MUTE terminal=end+emergency+revoke+regrant old_resume_rejected=4 foreign_rejected=4");
}

#[test]
fn terminal_control_during_mute_wait_cannot_arm_a_late_resume() {
    for action in ["end", "emergency", "revoke"] {
        let room = Room::new(action);
        let (mut policy, mut voice, old, _, _) = setup(&room, "synthetic-clear");
        voice.begin_capture(&policy, &old, "capture").unwrap();
        let Transition::Waiting { stop, .. } = voice.mute(&policy, &old).unwrap() else { panic!() };
        let fence = match action {
            "end" => voice.stop(),
            "emergency" => voice.emergency_stop(),
            _ => voice.revoke(&mut policy),
        };
        assert!(matches!(fence, Transition::Waiting { target: None, .. }));
        let outcome = voice.acknowledge_stop(&policy, &stop, MIC).unwrap();
        assert!(matches!(outcome, StopOutcome::Settled { transition: Transition::Stopped, .. }));
        assert_eq!(voice.status(&policy), Ok(Transition::Stopped));
        assert_eq!(voice.acknowledge_stop(&policy, &stop, MIC), Err(Error::Stale));
        assert_eq!(result_count(&room.0), 0);
    }
    println!("VOICE_MUTE terminal_while_waiting=3 late_activation=0");
}

#[test]
fn uncertain_audio_stays_blocked_until_read_only_reconciliation_and_confirmation() {
    for mic in [true, false] {
        let room = Room::new("unknown-mute");
        let (policy, mut voice, old, fault, counts) = setup(&room, "synthetic-clear");
        if mic {
            let c = voice.begin_capture(&policy, &old, "req").unwrap();
            voice.capture_segment(&policy, &old, &c, "old", "fixture").unwrap();
            fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
            assert_eq!(voice.complete_capture(&policy, &old, &c), Err(Error::Unknown));
        } else {
            let p = voice.begin_playback(&policy, &old, "req").unwrap();
            voice.play_segment(&policy, &old, &p, "old", "fixture").unwrap();
            fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
            assert_eq!(voice.complete_playback(&policy, &old, &p), Err(Error::Unknown));
        }
        fault.store(FAULT_NONE, Ordering::SeqCst);
        let Transition::Waiting { stop, .. } = voice.mute(&policy, &old).unwrap() else { panic!() };
        let token = settled(&mut voice, &policy, &stop, if mic { MIC } else { SPEAKER });
        assert_eq!(voice.resume(&policy, &token), Err(Error::Blocked));
        assert_eq!(voice.status(&policy), Err(Error::Blocked));
        assert_eq!(voice.confirm_reconciled(&policy), Err(Error::Invalid));
        let log = fs::read(room.0.join("log")).unwrap();
        assert!(matches!(voice.reconcile_read(&policy), Ok(Reconcile::Found { .. })));
        assert_eq!(fs::read(room.0.join("log")).unwrap(), log);
        assert_eq!(voice.resume(&policy, &token), Err(Error::Blocked));
        let expected =
            if mic { capture_text(old.binding(), "fixture") } else { playback_text(old.binding(), "fixture") };
        assert_eq!(voice.confirm_reconciled(&policy).unwrap().output, expected.unwrap());
        assert_eq!(voice.status(&policy), Ok(Transition::Muted(token.clone())));
        let new = voice.resume(&policy, &token).unwrap();
        assert_eq!(voice.resume(&policy, &token), Err(Error::Stale));
        if mic {
            assert_eq!(voice.begin_capture(&policy, &new, "req"), Err(Error::Duplicate));
        } else {
            assert_eq!(voice.begin_playback(&policy, &new, "req"), Err(Error::Duplicate));
        }
        assert_eq!(counts.reads.load(Ordering::SeqCst), 1);
        assert_eq!(counts.stores.load(Ordering::SeqCst), 1);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), 1);
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(
            events(&room.0).iter().filter(|e| matches!(e, Event::Played { .. })).count(),
            usize::from(!mic)
        );
    }
    println!(
        "VOICE_MUTE unknown=capture+playback reads_each=1 stores_each=1 confirmations_each=1 extra_playback=0"
    );
}

#[test]
fn uncertain_stop_or_resume_log_cannot_enable_retry() {
    for fault_point in [FAULT_RECORD_BEFORE, FAULT_RECORD_AFTER] {
        let room = Room::new("resume-failure");
        let (policy, mut voice, old, fault, counts) = setup(&room, "synthetic-clear");
        let token = mute_ticket(voice.mute(&policy, &old).unwrap());
        fs::write(room.0.join("lock"), "held").unwrap();
        assert_eq!(voice.resume(&policy, &token), Err(Error::Locked));
        fs::remove_file(room.0.join("lock")).unwrap();
        assert_eq!(voice.status(&policy), Ok(Transition::Muted(token.clone())));
        fault.store(fault_point, Ordering::SeqCst);
        assert_eq!(voice.resume(&policy, &token), Err(Error::Journal));
        let writes = counts.records.load(Ordering::SeqCst);
        fault.store(FAULT_NONE, Ordering::SeqCst);
        assert_eq!(voice.resume(&policy, &token), Err(Error::Blocked));
        assert_eq!(counts.records.load(Ordering::SeqCst), writes);
        assert_eq!(voice.emergency_stop(), Transition::Stopped);
        assert_eq!(voice.resume(&policy, &token), Err(Error::Blocked));
    }
    let room = Room::new("uncertain-mute");
    let (policy, mut voice, old, fault, _) = setup(&room, "synthetic-clear");
    let c = voice.begin_capture(&policy, &old, "unknown").unwrap();
    fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
    assert_eq!(voice.complete_capture(&policy, &old, &c), Err(Error::Unknown));
    let Transition::Waiting { stop, .. } = voice.mute(&policy, &old).unwrap() else { panic!() };
    fault.store(FAULT_RECORD_AFTER, Ordering::SeqCst);
    assert_eq!(voice.acknowledge_stop(&policy, &stop, MIC), Err(Error::Journal));
    fault.store(FAULT_NONE, Ordering::SeqCst);
    assert!(matches!(voice.reconcile_read(&policy), Ok(Reconcile::Found { .. })));
    voice.confirm_reconciled(&policy).unwrap();
    assert_eq!(voice.status(&policy), Err(Error::Blocked));
    assert_eq!(voice.acknowledge_stop(&policy, &stop, MIC), Err(Error::Blocked));
    assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Stopped { .. })).count(), 1);
    println!("VOICE_MUTE journal_faults=before+after stop_and_result_uncertain=blocked activation_retries=0");
}

#[test]
fn session_and_stop_credentials_reject_cross_instance_and_previous_cycles() {
    let first = Room::new("first");
    let second = Room::new("second");
    let (policy, mut a, old, _, _) = setup(&first, "synthetic-clear");
    let (policy_b, mut b, other, _, _) = setup(&second, "synthetic-clear");
    a.begin_capture(&policy, &old, "capture").unwrap();
    b.begin_capture(&policy_b, &other, "capture").unwrap();
    let Transition::Waiting { stop, .. } = a.mute(&policy, &old).unwrap() else { panic!() };
    let Transition::Waiting { stop: foreign, .. } = b.mute(&policy_b, &other).unwrap() else { panic!() };
    assert_eq!(a.acknowledge_stop(&policy, &foreign, MIC), Err(Error::Stale));
    let foreign_token = settled(&mut b, &policy_b, &foreign, MIC);
    assert_eq!(a.resume(&policy, &foreign_token), Err(Error::Busy));
    assert_eq!(a.resume(&policy_b, &foreign_token), Err(Error::Denied));
    let first_token = settled(&mut a, &policy, &stop, MIC);
    assert_eq!(a.resume(&policy, &foreign_token), Err(Error::Stale));
    assert_eq!(a.resume(&policy_b, &first_token), Err(Error::Denied));
    let current = a.resume(&policy, &first_token).unwrap();
    a.begin_capture(&policy, &current, "next").unwrap();
    let Transition::Waiting { stop: second_stop, .. } = a.mute(&policy, &current).unwrap() else { panic!() };
    assert_eq!(a.acknowledge_stop(&policy, &stop, MIC), Err(Error::Stale));
    assert_eq!(a.resume(&policy, &first_token), Err(Error::Busy));
    let second_token = settled(&mut a, &policy, &second_stop, MIC);
    assert_eq!(a.resume(&policy, &first_token), Err(Error::Stale));
    assert_eq!(a.resume(&policy, &second_token).unwrap().binding(), current.binding());
    assert_eq!(b.status(&policy_b), Ok(Transition::Muted(foreign_token.clone())));
    assert!(b.resume(&policy_b, &foreign_token).is_ok());
    println!("VOICE_MUTE pending_resume=busy cross_instance=stale cross_policy=denied old_stop=stale rounds=2");
}

#[test]
fn missing_result_remains_blocked_and_readback_does_not_restore_terminal_voice() {
    for missing in [true, false] {
        let room = Room::new("unknown-fenced");
        let (policy, mut voice, old, fault, counts) = setup(&room, "synthetic-clear");
        let p = voice.begin_playback(&policy, &old, "req").unwrap();
        voice.play_segment(&policy, &old, &p, "part", "fixture").unwrap();
        fault.store(if missing { FAULT_STORE_BEFORE } else { FAULT_STORE_AFTER }, Ordering::SeqCst);
        assert_eq!(voice.complete_playback(&policy, &old, &p), Err(Error::Unknown));
        fault.store(FAULT_NONE, Ordering::SeqCst);
        let Transition::Waiting { stop, .. } = voice.mute(&policy, &old).unwrap() else { panic!() };
        let token = settled(&mut voice, &policy, &stop, SPEAKER);
        assert_eq!(voice.resume(&policy, &token), Err(Error::Blocked));
        let before = fs::read(room.0.join("log")).unwrap();
        let check = voice.reconcile_read(&policy).unwrap();
        assert_eq!(before, fs::read(room.0.join("log")).unwrap());
        if missing {
            assert_eq!(check, Reconcile::NotFound);
            assert_eq!(voice.confirm_reconciled(&policy), Err(Error::Invalid));
            assert_eq!(voice.resume(&policy, &token), Err(Error::Blocked));
            assert_eq!(result_count(&room.0), 0);
        } else {
            assert!(matches!(check, Reconcile::Found { .. }));
            assert_eq!(voice.emergency_stop(), Transition::Stopped);
            voice.confirm_reconciled(&policy).unwrap();
            assert_eq!(voice.status(&policy), Ok(Transition::Stopped));
            assert_eq!(voice.resume(&policy, &token), Err(Error::Stale));
            assert_eq!(result_count(&room.0), 1);
        }
        assert_eq!(counts.stores.load(Ordering::SeqCst), 1);
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Played { .. })).count(), 1);
    }
    println!("VOICE_MUTE missing_result=blocked emergency_after_read=terminal regenerated=0");
}

#[test]
fn terminal_stop_and_same_binding_switch_are_distinct_from_explicit_mute() {
    for terminal in [true, false] {
        let room = Room::new("mac-baseline");
        let (policy, mut voice, old, _, _) = setup(&room, "synthetic-clear");
        voice.begin_capture(&policy, &old, "mic").unwrap();
        voice.begin_playback(&policy, &old, "speaker").unwrap();
        let request = if terminal {
            voice.stop()
        } else {
            voice.switch(&policy, &old, "synthetic-clear", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1).unwrap()
        };
        let Transition::Waiting { stop, capture: true, playback: true, .. } = request else { panic!() };
        assert!(matches!(
            voice.acknowledge_stop(&policy, &stop, MIC),
            Ok(StopOutcome::Waiting { capture: false, playback: true, .. })
        ));
        let StopOutcome::Settled { transition, .. } = voice.acknowledge_stop(&policy, &stop, SPEAKER).unwrap()
        else {
            panic!()
        };
        assert_eq!(voice.begin_capture(&policy, &old, "old-mic"), Err(Error::Stale));
        assert_eq!(voice.begin_playback(&policy, &old, "old-speaker"), Err(Error::Stale));
        assert_eq!(
            voice.switch(&policy, &old, "synthetic-clear", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1),
            Err(Error::Stale)
        );
        if terminal {
            assert_eq!(transition, Transition::Stopped);
        } else {
            assert!(matches!(transition, Transition::Active(_)));
        }
        println!("VOICE_BASELINE stop={terminal} automatic_active={} old_capture=stale old_playback=stale old_switch=stale", !terminal);
    }
}
