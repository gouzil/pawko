// Only the isolated owner holds the runtime. No host call or recovery capability.
impl Probe {
    fn reject_late(&mut self, resume: &ResumeTicket, expected: Error) {
        let (c, b) = self.pending.as_ref().unwrap();
        let (v, p, t) = (&mut self.voice, &self.policy, &self.ticket);
        assert_eq!(v.resume(p, resume), Err(expected));
        assert_eq!(v.begin_capture(p, t, "retry-c"), Err(Error::Stale));
        assert_eq!(v.begin_playback(p, t, "retry-p"), Err(Error::Stale));
        assert_eq!(
            v.capture_segment(p, t, c, "late-c", "discard"),
            Err(Error::Stale)
        );
        assert_eq!(
            v.play_segment(p, t, b, "late-p", "discard"),
            Err(Error::Stale)
        );
        assert_eq!(v.complete_capture(p, t, c), Err(Error::Stale));
        assert_eq!(v.complete_playback(p, t, b), Err(Error::Stale));
        assert_eq!(
            v.dispatch_callback(p, t, "draft", || panic!("draft delivered")),
            Err(Error::Stale)
        );
    }

    fn blocked_stop(&mut self, owner: &mut Shared) {
        let before = events(&self.room.0);
        let denied = owner.h.execute(|_| Ok(self.voice.stop())).unwrap_err();
        assert_eq!(denied, "host recovery required");
        let (c, b) = self.pending.as_ref().unwrap();
        assert_eq!((c.id(), b.id()), ("c-across", "p-across"));
        let generation = self.ticket.generation();
        assert_eq!((c.generation(), b.generation()), (generation, generation));
        assert_eq!(
            self.voice.status(&self.policy),
            Ok(Transition::Active(self.ticket.clone()))
        );
        assert_eq!(before, events(&self.room.0));
        assert_eq!(result_count(&self.room.0), 4);
        let mut seq = vec![];
        for event in &before {
            match event {
                Event::CaptureStarted {
                    request, sequence, ..
                } if request == c.id() => seq.push(*sequence),
                Event::PlaybackStarted {
                    request, sequence, ..
                } if request == b.id() => seq.push(*sequence),
                _ => {}
            }
        }
        assert_eq!(seq.len(), 2);
        println!(
            "BASELINE pid={} t_us={} normal_stop={denied:?} active_generation={generation} across={seq:?} completed=0 auto_stop=0",
            std::process::id(),
            us()
        );

        // Test driver supplies separate simulated route receipts only after the owner fence.
        let Transition::Waiting {
            stop,
            capture: true,
            playback: true,
            target: None,
        } = self.voice.emergency_stop()
        else {
            panic!()
        };
        let waiting = |capture, playback| Transition::Waiting {
            stop: stop.clone(),
            capture,
            playback,
            target: None,
        };
        let ack = |capture| StopAck {
            capture,
            playback: !capture,
        };
        let (old, resume) = self.previous.take().unwrap();
        let first = budget().as_millis() == 800;
        assert_eq!(
            self.voice.acknowledge_stop(&self.policy, &old, ack(first)),
            Err(Error::Stale)
        );
        self.reject_late(&resume, Error::Busy);
        assert_eq!(self.voice.emergency_stop(), waiting(true, true));
        assert_eq!(events(&self.room.0), before);
        println!(
            "EMERGENCY t_us={} trusted_owner=true pending=both settled=0 old_ack=stale",
            us()
        );
        assert_eq!(
            self.voice.acknowledge_stop(&self.policy, &stop, ack(first)),
            Ok(StopOutcome::Waiting {
                stop: stop.clone(),
                capture: !first,
                playback: first,
                target: None
            })
        );
        assert_eq!(
            self.voice.acknowledge_stop(&self.policy, &stop, ack(first)),
            Err(Error::Duplicate)
        );
        self.reject_late(&resume, Error::Busy);
        assert_eq!(self.voice.emergency_stop(), waiting(!first, first));
        assert_eq!(owner.h.execute(|_| Ok(())).unwrap_err(), denied);
        let partial = events(&self.room.0);
        assert_eq!(&partial[..before.len()], before);
        let [
            Event::StopAcknowledged {
                stop_generation,
                capture,
                playback,
            },
        ] = &partial[before.len()..]
        else {
            panic!()
        };
        assert_eq!((*capture, *playback), (first, !first));
        println!(
            "PARTIAL t_us={} capture={capture} playback={playback} duplicate=denied settled=0 gate=closed",
            us()
        );

        let StopOutcome::Settled {
            receipt,
            transition: Transition::Stopped,
        } = self
            .voice
            .acknowledge_stop(&self.policy, &stop, ack(!first))
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(receipt.generation, generation);
        assert_eq!(receipt.binding, *self.ticket.binding());
        assert_eq!(receipt.stop_generation, *stop_generation);
        assert!(receipt.stop_generation > generation);
        assert_eq!(
            (receipt.capture_sequence, receipt.playback_sequence),
            (Some(seq[0]), Some(seq[1]))
        );
        for route in [first, !first] {
            assert_eq!(
                self.voice.acknowledge_stop(&self.policy, &stop, ack(route)),
                Err(Error::Stale)
            );
        }
        self.reject_late(&resume, Error::Stale);
        assert_eq!(self.voice.emergency_stop(), Transition::Stopped);
        assert_eq!(self.voice.status(&self.policy), Ok(Transition::Stopped));
        assert_eq!(owner.h.execute(|_| Ok(())).unwrap_err(), denied);
        let after = events(&self.room.0);
        assert_eq!(&after[..partial.len()], partial);
        assert_eq!(
            &after[partial.len()..],
            [Event::Stopped {
                receipt: receipt.clone()
            }]
        );
        println!(
            "SETTLED t_us={} receipt={receipt:?} settled=1 callbacks=0 late=denied gate=closed",
            us()
        );
    }
}
