    let store = verify_store(t);
    let identity = store.verify(old, "").unwrap().sha256;
    let revoked = store.verify(if revoke_current { old } else { next }, "").unwrap().sha256;
    let list = revoke(signer, 2, &[], &[revoked.clone()]);
    let old_channel = page.host().clone();
    let sender = call.sender();
    let payload = serde_json::to_vec(call.data()).unwrap();
    let submitted = now_ns();
    let mut stop_count = 0;
    let accepted = {
        let mut state = shared.lock().unwrap();
        state.h.apply_package_revocations(t, list).unwrap()
    };
    let accepted_ns = now_ns();
    if revoke_current {
        assert!(page.screen().texts().contains(&"Ready"));
        assert_eq!(old_channel.calls_in_flight(), 1);
        let mut state = shared.lock().unwrap();
        let ViewHost { h, read, write, calc, ids, .. } = &mut *state;
        assert_eq!(page::dispatch_json(h, "pawko.split.update", false, read, write, calc, APP, TITLE, "approved test", ids, &payload).unwrap_err(), "page package revoked");
        assert_eq!(writes(db), count);
        println!("HOT_FENCED case={case} wall_ns={} before_teardown=true replay_rejected=1 writes_delta=0", now_ns());
    }
    view_revocation::stop_revoked_split_view(&accepted, &identity, &old_channel, || {
        stop_count += 1;
        *page = retention::status_screen(&["分账页已停用", "当前包已吊销，原草稿已保留"]);
        Ok(())
    }).unwrap();
    let applied = now_ns();
    let sequence = accepted.sequence;
    assert_eq!(sequence, 2);
    let store = verify_store(t);
    assert_eq!(store.accepted_build(APP), Some(1));
    let verified_old = store.verify(old, "").map(|v| v.app.build);
    let verified_next = store.verify(next, "").map(|v| v.app.build);
    let (affected, unaffected) = if revoke_current { (&verified_old, &verified_next) } else { (&verified_next, &verified_old) };
    assert!(matches!(affected, Err(Error::Revoked(_))));
    assert_eq!(affected.as_ref().unwrap_err().to_string(), format!("revoked: package {revoked}"));
    assert_eq!(*unaffected.as_ref().unwrap(), if revoke_current { 2 } else { 1 });
    assert_eq!(grants(db), original_grants);
    assert_eq!(writes(db), count);
    println!("HOT_APPLIED case={case} submit_ns={submitted} accepted_ns={accepted_ns} complete_ns={applied} seq=2 stop_count={stop_count} callbacks={callbacks} writes={count} old={verified_old:?} candidate={verified_next:?} screen={:?}", page.screen().texts());

    if revoke_current {
        assert_eq!(stop_count, 1);
        assert!(sender.is_closed());
        assert!(format!("{old_channel:?}").contains("handlers: []"));
        assert!(page.screen().texts().contains(&"分账页已停用"));
        assert!(page.drag("label:儿童 weight", Point::new(Points(30.), Points(0.)), DragOptions::default()).is_err());
        assert_eq!(shared.lock().unwrap().calls.len(), callbacks);
        assert_eq!(writes(db), count);
        answer(shared.clone(), call);
        assert_eq!(old_channel.calls_in_flight(), 0);
        {
            let mut state = shared.lock().unwrap();
            assert_eq!(state.calls.len(), callbacks + 1);
            assert_eq!(state.calls.last().unwrap().1, json!({"rejected":true,"error":"page package revoked"}));
            let ViewHost { h, read, write, calc, ids, .. } = &mut *state;
            assert_eq!(page::dispatch_json(h, "pawko.split.update", false, read, write, calc, APP, TITLE, "approved test", ids, &payload).unwrap_err(), "page package revoked");
        }
        assert_eq!(draft(db), before);
        assert_eq!(writes(db), count);
        println!("HOT_STOPPED case={case} wall_ns={} pending_rejected=1 new_drag_blocked=1 replay_rejected=1 writes_delta=0 total_writes={count} draft={}", now_ns(), before.1);
    } else {
        assert_eq!(stop_count, 0);
        assert!(!sender.is_closed());
        assert_eq!(old_channel.calls_in_flight(), 1);
        let original = shared.clone();
        page.host().handle("pawko.split.update", move |call| answer(original.clone(), call));
        answer(shared.clone(), call);
        settle(page);
        assert_eq!(old_channel.calls_in_flight(), 0);
        assert_eq!(shared.lock().unwrap().calls.len(), callbacks + 1);
        assert_eq!(writes(db), count + 1);
        let delayed = draft(db).1;
        assert_ne!(delayed, before.1);
        receipt(page, shared, "pawko.split.update", &delayed);
        drag(page, "label:儿童 weight", 30.);
        settle(page);
        let after = draft(db);
        assert_ne!(after.1, delayed);
        assert_eq!(after.0, before.0);
        assert_eq!(shared.lock().unwrap().calls.len(), callbacks + 2);
        assert_eq!(writes(db), count + 2);
        receipt(page, shared, "pawko.split.update", &after.1);
        println!("HOT_CONTINUED case={case} pending_writes=1 new_drag_writes=1 total_writes={} draft={}", writes(db), after.1);
    }
    check_candidate(db, 1);
    assert_eq!(grants(db), original_grants);
    fs::write(d.join("hot-expected.json"), json!({"draft": draft(db).1, "writes": writes(db)}).to_string()).unwrap();
