    if mode == "n01-hot" {
        let before = draft(&db);
        let pending = Arc::new(Mutex::new(None));
        let held = pending.clone();
        let channel = app.host().clone();
        channel.handle("pawko.split.update", move |call| {
            assert!(held.lock().unwrap().replace(call).is_none());
        });
        app.drag(ADULT, Point::new(Points(-30.), Points(0.)), DragOptions::default()).unwrap();
        let call = pending.lock().unwrap().take().expect("real NSH update pending");
        let sender = call.sender();
        let payload = serde_json::to_vec(call.data()).unwrap();
        assert!(!sender.is_closed());
        assert_eq!(channel.calls_in_flight(), 1);
        assert_eq!(writes(&db), initial_writes);
        println!("N01_HOT_PENDING pid={} held=1 writes={initial_writes}", std::process::id());
        let list = nsh_package::Revocations::from_json(&fs::read_to_string(ctx.job.join("public/hot-revocations.json")).unwrap()).unwrap();
        let accepted = state.lock().unwrap().0.apply_package_revocations(&t, list).unwrap();
        view_revocation::stop_revoked_split_view(&accepted, &verified.sha256, &channel, || {
            let status = Bundle::source(r#"
                import { append, element, insert, setup } from 'nsh:rt';
                import { mount } from 'nsh';
                setup(null, null, null, null, '{"id":"com.example.local-status","name":"Local status","version":"1","build":1,"development":true}');
                mount(() => {
                    const panel = element('view');
                    const text = element('text');
                    insert(text, '分账页已停用');
                    append(panel, text);
                    return panel;
                });
            "#.to_owned());
            app = Headless::start(EngineConfig::new(status)).map_err(|error| error.to_string())?;
            Ok(())
        }).unwrap();
        let seq = accepted.sequence;
        assert_eq!(seq, 2);
        assert!(sender.is_closed());
        app.wait_for("分账页已停用").unwrap();
        assert!(app.drag(ADULT, Point::new(Points(-30.), Points(0.)), DragOptions::default()).is_err());
        let mut view = state.lock().unwrap();
        let (h, read, write, calc) = &mut *view;
        let ids = ["adult1", "adult2", "child"].map(String::from);
        let err = page::dispatch_json(h, call.name(), call.is_post(), read, write, calc, APP, "N02", "approved synthetic", &ids, &payload).unwrap_err();
        assert_eq!(err, "page package revoked");
        call.reject(err);
        assert_eq!(channel.calls_in_flight(), 0);
        assert_eq!(calls.lock().unwrap().len(), 1);
        assert_eq!((draft(&db), writes(&db)), (before, initial_writes));
        println!("N01_HOT_STOPPED pid={} seq={seq} screen={:?} deferred_denied=1 new_drag_blocked=1 writes_delta=0 total_writes={initial_writes}", std::process::id(), app.screen().texts());
        return;
    }
