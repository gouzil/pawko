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
    assert_eq!(draft, "unfinished");
    assert_eq!(counts.stores.load(Ordering::SeqCst), 1);
    assert_eq!(events(&room.0).iter().filter(|event| matches!(event, Event::Played { .. })).count(), 1);
    println!("VOICE_MUTE dual=waiting>partial>muted>explicit_active previous_ticket=stale duplicate_resume=stale old_played=1 draft_stores=0");
}
