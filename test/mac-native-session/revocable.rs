//! Contract test for the test-only revocable mock unlock session that the Mac
//! host uses as its (simulated) authentication service.
//!
//! It compiles mac/nsh-host/host_session.rs together with the real
//! shared/album policy and session modules, with inert stubs for the two host
//! invalidation hooks, and checks the fail-closed behaviour: the gate starts
//! inactive/locked, unlock advances the generation, and lock, revoke, expiry,
//! storage loss and another user all refuse task-view evidence, discovery and
//! the conversation authority; an old binding goes stale after re-unlock.
//! Run single-threaded (`--test-threads=1`): the session is process-global.
mod desktop_chat {
    pub fn invalidate() {}
}
mod desktop_view {
    pub mod fixture {
        pub fn invalidate_session() {}
    }
}

#[path = "host_session.rs"]
mod host_session;

#[cfg(test)]
mod contract {
    use super::host_session::{self, control};
    use pawko_album::policy::Scope;
    use pawko_album::session::{Authority, Denied, Evidence, Session};
    use pawko_album::task_view::Access;

    fn task_scope() -> Scope {
        Scope {
            user: "fixture-user".into(),
            device: "fixture-device".into(),
            page: "task".into(),
            action: "task.read".into(),
            task: "task".into(),
            resource: "resource".into(),
        }
    }

    fn chat_scope() -> Scope {
        Scope {
            user: "synthetic-chat-user".into(),
            device: "isolated-mac".into(),
            page: "conversation".into(),
            action: "conversation.read".into(),
            task: "main".into(),
            resource: "isolated-chat-main".into(),
        }
    }

    /// Authority that re-reads the mock unlock session on every call, as the
    /// host's task-view and conversation authorities do.
    struct HostTask(Scope, u64);
    impl Authority for HostTask {
        fn current(&mut self, _: &Scope) -> Option<Evidence> {
            host_session::evidence(&self.0, self.1).ok()
        }
    }

    struct HostChat(Scope);
    impl Authority for HostChat {
        fn current(&mut self, _: &Scope) -> Option<Evidence> {
            host_session::chat_evidence(&self.0)
        }
    }

    #[test]
    fn mock_unlock_session_refuses_and_stays_revocable() {
        let task = task_scope();
        let chat = chat_scope();
        // Inactive (legacy fixtures) and activate-locked both refuse.
        assert!(control(9));
        assert!(!host_session::active() && !host_session::unlocked());
        assert!(control(0));
        assert!(host_session::active() && !host_session::unlocked());
        assert_eq!(host_session::gate_discover(), Err(Access::Locked));
        assert_eq!(host_session::evidence(&task, 4).unwrap_err(), Access::Locked);
        assert!(host_session::chat_evidence(&chat).is_none());
        assert!(host_session::generation().is_none());

        // Unlock: task evidence and chat authority come from the same
        // generation and validate against a bound session.
        assert!(control(1));
        assert!(host_session::unlocked());
        let generation = host_session::generation().expect("generation while unlocked");
        assert_eq!(host_session::gate_discover(), Ok(()));
        let evidence = host_session::evidence(&task, 4).expect("task evidence");
        assert_eq!(evidence.grant_source, "mock-auth-host");
        assert_eq!(evidence.grant_generation, generation);
        assert_eq!(evidence.session_id, format!("host-session-{generation}"));
        let mut authority = HostTask(task.clone(), 4);
        let bound = Session::bind(&mut authority, &task).expect("bind under unlock");
        assert_eq!(bound.recheck(&mut authority, &task), Ok(()));
        let mut chat_authority = HostChat(chat.clone());
        let chat_bound = Session::bind(&mut chat_authority, &chat).expect("chat bind");
        assert_eq!(chat_bound.recheck(&mut chat_authority, &chat), Ok(()));

        // A scope for another user/device is refused even while unlocked.
        let mut other = task.clone();
        other.user = "someone-else".into();
        assert_eq!(host_session::evidence(&other, 4).unwrap_err(), Access::Denied);
        let mut wrong_device = chat.clone();
        wrong_device.device = "another-mac".into();
        assert!(host_session::chat_evidence(&wrong_device).is_none());

        // Every revocation path refuses the task gate, evidence and chat; a
        // fresh unlock advances the generation and the old bindings stay stale.
        let mut current_generation = generation;
        for (op, expected) in [
            (2, Access::Locked),
            (3, Access::Denied),
            (4, Access::Denied),
            (5, Access::Unavailable),
            (7, Access::Denied),
        ] {
            assert!(control(op));
            assert!(!host_session::unlocked());
            assert!(host_session::generation().is_none());
            assert_eq!(host_session::gate_discover().unwrap_err(), expected);
            assert_eq!(host_session::evidence(&task, 4).unwrap_err(), expected);
            match host_session::chat_evidence(&chat) {
                None => assert_ne!(op, 4, "expired chat evidence is reported as expired"),
                Some(expired) => {
                    assert_eq!(op, 4, "chat authority must be absent unless expired");
                    assert!(expired.expires_at <= expired.now, "expired grant");
                    let mut check = HostChat(chat.clone());
                    assert_eq!(Session::bind(&mut check, &chat).err(), Some(Denied::Expired));
                }
            }
            assert!(bound.recheck(&mut authority, &task).is_err());
            assert!(chat_bound.recheck(&mut chat_authority, &chat).is_err());

            assert!(control(1));
            let fresh = host_session::evidence(&task, 4).expect("fresh evidence");
            assert!(fresh.grant_generation > current_generation);
            current_generation = fresh.grant_generation;
            assert_ne!(fresh.session_id, evidence.session_id);
            // The authority now reports the new generation: the old binding
            // is stale, never accepted.
            assert_eq!(bound.recheck(&mut authority, &task), Err(Denied::Stale));
            assert_eq!(
                chat_bound.recheck(&mut chat_authority, &chat),
                Err(Denied::Stale)
            );
        }

        // Expiry is refused by the session validator even though the mock
        // authority still reports the expired grant.
        assert!(control(4));
        let mut expired_authority = HostChat(chat.clone());
        assert_eq!(
            Session::bind(&mut expired_authority, &chat).err(),
            Some(Denied::Expired)
        );
        assert!(control(9));
    }
}
