use super::*;

#[path = "../../../../../nsh_split_fixture/app_management.rs"]
pub(super) mod management;

const CLOSE: &str = "label:停用分账应用";
const REENABLE: &str = "label:重新启用分账应用";
const ACTIVE: &str = "打开应用须按现有规则授权 · 保留已安装版本 1 · 草稿和本地标题已保留";
const DISABLED: &str = "应用已停用 · 保留已安装版本 1 · 草稿和本地标题已保留";
const UNKNOWN: &str = "操作结果未确认，请核对应用状态";

pub(super) fn panel<T: Send + 'static>(
    owner: Arc<Mutex<T>>,
    select: fn(&mut T) -> &mut ExclusiveHost,
    t: &TrustInput<'_>,
    package: &[u8],
    split_views: Vec<(String, HostChannel)>,
    reinstall: Option<management::ReinstallSelection>,
) -> Headless {
    for (_, action) in management::ACTIONS {
        issue(
            select(&mut owner.lock().unwrap()),
            "host-management",
            action,
        );
    }
    if reinstall.is_some() {
        issue(select(&mut owner.lock().unwrap()), "host-management", "app.uninstall");
    }
    let mut cfg = EngineConfig::new(management::bundle("旅行分账应用").unwrap());
    cfg.host = management::channel(
        owner,
        select,
        management::SelectedApp {
            scope: scope("host-management", "app.status"),
            package_digest: digest(package),
            trust_dir: t.directory.to_owned(),
            root: t.root.clone(),
            approved: t.approved.clone(),
            runtime: t.runtime.into(),
            head: None,
            reinstall,
            split_views,
        },
    );
    Headless::start(cfg).unwrap()
}

pub(super) fn db(d: &Path) -> Connection {
    Connection::open(d.join("state.sqlite")).unwrap()
}

pub(super) fn count(db: &Connection, query: &str) -> i64 {
    db.query_row(query, [], |r| r.get(0)).unwrap()
}

fn disabled(db: &Connection) -> (i64, bool) {
    db.query_row(
        "SELECT generation,disabled FROM app_lifecycle WHERE app=?1",
        [APP],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

pub(super) fn stored(db: &Connection) -> (String, String, String) {
    db.query_row(
        "SELECT title,source,inputs FROM drafts WHERE app=?1",
        [APP],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .unwrap()
}

pub(super) fn status(manager: &mut Headless, text: &str) {
    manager.wait_for(text).unwrap();
    println!("MANAGEMENT_VISIBLE {text}");
}

pub(super) fn disable(
    mode: &str,
    d: &Path,
    page: Headless,
    shared: Arc<Mutex<ViewHost>>,
    call: HostCall,
    t: &TrustInput<'_>,
    package: &[u8],
) {
    let db = db(d);
    let saved = stored(&db);
    let channel = page.host().clone();
    let sender = call.sender();
    let mut different = scope("unrelated", "draft.write");
    different.resource = "com.example.other-page".into();
    let other = shared
        .lock()
        .unwrap()
        .h
        .execute(|s| {
            s.grant(different.clone())?;
            s.authorize(different)
        })
        .unwrap();
    let other_channel = HostChannel::new();
    other_channel.handle("pawko.split.open", |call| call.resolve(json!(null)));
    let mut manager = panel(
        shared.clone(),
        |s| &mut s.h,
        t,
        package,
        vec![
            (APP.into(), channel.clone()),
            ("com.example.other-page".into(), other_channel.clone()),
        ],
        None,
    );
    status(&mut manager, ACTIVE);
    if mode == "write-failure" {
        db.execute_batch(
            "CREATE TRIGGER fail_disable BEFORE DELETE ON authority_grants
             WHEN OLD.resource='com.example.chat-split' AND OLD.action='draft.write'
             BEGIN SELECT RAISE(ABORT,'synthetic disable write failure'); END;",
        )
        .unwrap();
        manager.press(CLOSE).unwrap();
        status(&mut manager, UNKNOWN);
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM sqlite_master WHERE name='app_lifecycle'"
            ),
            0
        );
        assert!(
            format!("{channel:?}")
                .contains(r#"handlers: ["pawko.split.open", "pawko.split.update"]"#)
        );
        assert!(shared.lock().unwrap().h.execute(|_| Ok(())).is_err());
        audit(d, package, 1);
        assert_eq!(stored(&db), saved);
        drop(page);
        call.reject("stop result unconfirmed");
        println!(
            "DISABLE_WRITE_FAILURE pid={} success=false fence_rolled_back=true handlers_retained=2",
            std::process::id()
        );
        return;
    }

    manager.press(CLOSE).unwrap();
    status(&mut manager, &format!("{DISABLED} · 在途结果待核对"));
    assert_eq!(disabled(&db), (1, true));
    assert!(format!("{channel:?}").contains("handlers: []"));
    assert!(format!("{other_channel:?}").contains(r#"handlers: ["pawko.split.open"]"#));
    assert_eq!(channel.calls_in_flight(), 1);
    drop(page);
    assert!(sender.is_closed());
    answer(shared.clone(), call);
    assert_eq!(channel.calls_in_flight(), 0);
    let retired = shared.lock().unwrap().calls.last().unwrap().1.clone();
    assert_eq!(
        retired["error"],
        "application disabled or permission retired"
    );
    manager.press(CLOSE).unwrap();
    status(&mut manager, DISABLED);
    assert_eq!(disabled(&db), (1, true));
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM authority_grants WHERE resource='com.example.chat-split' AND action NOT LIKE 'app.%'"
        ),
        0
    );
    {
        let mut state = shared.lock().unwrap();
        let ViewHost { h, write, .. } = &mut *state;
        assert!(
            h.execute(|s| Ok(s.rename_draft(write, APP, "retired")))
                .unwrap()
                .is_err()
        );
        h.execute(|s| s.save_draft(&other, "com.example.other-page", "other", "synthetic", "{}"))
            .unwrap();
    }
    audit(d, package, 1);
    assert_eq!(stored(&db), saved);
    assert_eq!(count(&db, "SELECT count(*) FROM startup_attempts"), 2);
    println!(
        "DISABLED pid={} generation=1 repeat_no_change=true old_write=0 late_update=0 unrelated_write=1 healthy_starts=2",
        std::process::id()
    );
    if mode == "revoked" {
        let list = nsh_package::Revocations::from_json(
            &fs::read_to_string(d.join("lifecycle-revocations.json")).unwrap(),
        )
        .unwrap();
        let accepted = shared
            .lock()
            .unwrap()
            .h
            .apply_package_revocations(t, list)
            .unwrap();
        assert_eq!(accepted.sequence, 2);
        manager.press(REENABLE).unwrap();
        status(&mut manager, UNKNOWN);
        let mut trust = open_store(t.directory, StoreAccess::Existing).unwrap();
        trust.add_root(t.root.clone());
        assert!(matches!(
            trust.verify(package, ""),
            Err(nsh_package::Error::Revoked(_))
        ));
        assert_eq!(disabled(&db), (1, true));
        assert_eq!(count(&db, "SELECT count(*) FROM startup_attempts"), 2);
        audit(d, package, 1);
        assert_eq!(stored(&db), saved);
        println!("REENABLE_REVOKED refused=true starts=2 disabled=true");
    } else {
        assert_eq!(mode, "disable");
    }
}

pub(crate) fn enable(d: &Path) {
    let old = fs::read(d.join("v1.nshpkg")).unwrap();
    let root = root(d);
    let trust = TrustInput {
        directory: &d.join("trust"),
        root: &root,
        approved: &caps(),
        runtime: "0.11.1",
    };
    let db = db(d);
    let saved = stored(&db);
    let owner = Arc::new(Mutex::new(host(d)));
    let mut manager = panel(owner.clone(), |h| h, &trust, &old, vec![], None);
    status(&mut manager, DISABLED);
    assert_eq!(disabled(&db), (1, true));
    let error = owner
        .lock()
        .unwrap()
        .execute(|s| Ok(s.grant(scope("reopen", "version.start"))))
        .unwrap()
        .unwrap_err();
    assert_eq!(error, "application disabled");
    assert_eq!(count(&db, "SELECT count(*) FROM startup_attempts"), 2);
    manager.press(REENABLE).unwrap();
    status(&mut manager, ACTIVE);
    assert_eq!(disabled(&db), (1, false));
    assert_eq!(count(&db, "SELECT count(*) FROM startup_attempts"), 2);
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM authority_grants WHERE resource='com.example.chat-split' AND action NOT LIKE 'app.%'"
        ),
        0
    );
    assert_eq!(stored(&db), saved);
    println!(
        "REENABLED pid={} install_reused=true auto_start=0 auto_grants=0",
        std::process::id()
    );
    // The original reopen exercises its own explicit page authorization in a fresh host session.
    drop(manager);
    owner.lock().unwrap().recover().unwrap();
    drop(owner);
    reopen(d, false);
}

pub(super) fn failed(
    d: &Path,
    page: Headless,
    shared: Arc<Mutex<ViewHost>>,
    t: &TrustInput<'_>,
    package: &[u8],
) {
    let db = db(d);
    let saved = stored(&db);
    cycles::stop(page);
    let mut state = shared.lock().unwrap();
    let start = issue(&mut state.h, "failed-open", "version.start");
    let open = issue(&mut state.h, "failed-open", "version.open");
    let prepared = state
        .h
        .execute(|s| s.begin_start(&start, &open, APP, &digest(package), "failed-open", t))
        .unwrap();
    assert_eq!(prepared.package, package);
    let mut store = open_store(t.directory, StoreAccess::Existing).unwrap();
    store.add_root(t.root.clone());
    let verified = pawko_personal_trust::verify(
        &store,
        &prepared.package,
        "",
        APP,
        &HostProfile::new(t.runtime),
        t.approved,
    )
    .unwrap();
    let mut cfg = EngineConfig::new(
        Bundle::source(verified.source)
            .with_capabilities_json(Some(&t.approved.as_ref().unwrap().to_string()))
            .unwrap(),
    );
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.limits.max_nodes = 1;
    let mut failed_page = Headless::start(cfg).unwrap();
    let failure = failed_page.first_render().unwrap_err();
    assert!(failure.contains("created more than 1 nodes"), "{failure}");
    state
        .h
        .execute(|s| s.finish_start(&start, &prepared.lease, StartupOutcome::Failed, t))
        .unwrap();
    drop(state);
    drop(failed_page);
    let mut manager = panel(shared, |s| &mut s.h, t, package, vec![], None);
    status(
        &mut manager,
        "应用启动失败 · 保留已安装版本 1 · 草稿和本地标题已保留",
    );
    manager.press(CLOSE).unwrap();
    status(&mut manager, DISABLED);
    manager.press(REENABLE).unwrap();
    status(&mut manager, UNKNOWN);
    assert_eq!(disabled(&db), (1, true));
    assert_eq!(count(&db, "SELECT count(*) FROM startup_attempts"), 3);
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM startup_attempts WHERE outcome='startup_failed'"
        ),
        1
    );
    audit(d, package, 1);
    assert_eq!(stored(&db), saved);
    println!("REENABLE_STARTUP_FAILED refused=true verify=ok disabled=true engine={failure:?}");
}
