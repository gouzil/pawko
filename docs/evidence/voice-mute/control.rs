
    #[test]
    fn mac_stop_versus_same_package_switch() {
        for terminal in [true, false] {
            let room = Room::new("mac-probe");
            let (policy, mut voice, old, _, _) = setup(&room, "synthetic-clear");
            voice.begin_capture(&policy, &old, "mic").unwrap();
            voice.begin_playback(&policy, &old, "speaker").unwrap();
            let request = if terminal { voice.stop() } else {
                voice.switch(&policy, &old, "synthetic-clear", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1).unwrap()
            };
            let Transition::Waiting { stop, capture: true, playback: true, .. } = request else { panic!() };
            assert!(matches!(voice.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: false }),
                Ok(StopOutcome::Waiting { capture: false, playback: true, .. })));
            let StopOutcome::Settled { transition, .. } = voice.acknowledge_stop(&policy, &stop, StopAck { capture: false, playback: true }).unwrap() else { panic!() };
            assert_eq!(voice.begin_capture(&policy, &old, "old-mic"), Err(Error::Stale));
            assert_eq!(voice.begin_playback(&policy, &old, "old-speaker"), Err(Error::Stale));
            assert_eq!(voice.switch(&policy, &old, "synthetic-clear", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1), Err(Error::Stale));
            if terminal { assert_eq!(transition, Transition::Stopped); }
            else { assert!(matches!(transition, Transition::Active(_))); }
            println!("VOICE_BASELINE stop={terminal} automatic_active={} old_capture=stale old_playback=stale old_switch=stale", !terminal);
        }
    }
