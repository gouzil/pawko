use super::*;

#[path = "app_management.rs"]
mod management;

const BEFORE: (u64, Option<u64>, [u64; 3], [u64; 3]) =
    (30000, Some(0), [10, 10, 6], [11539, 11538, 6923]);
const PREVIEW: &str = "查看分账应用卸载影响";
const CANCEL: &str = "取消卸载";
const REMOVE: &str = "保留本机数据并卸载";
const REINSTALL: &str = "重装分账应用";
const INSTALLED: &str = "打开应用须按现有规则授权 · 保留已安装版本 2 · 草稿和本地标题已保留";
const CANCELED: &str = "已取消卸载 · 保留已安装版本 2 · 草稿和本地标题已保留";
const REMOVED: &str = "应用已卸载 · 已移除当前安装 · 卸载回执 1 · 草稿和本地标题已保留";
const DETAIL: &str = "卸载会移除分账应用的当前安装和运行权限，停止新调用。保留本机草稿、标题、信任下限和回执。重装须另行批准和授权。";
const UNKNOWN: &str = "操作结果未确认，请核对应用状态";

fn panel<T: Send + 'static>(
    ctx: &ChildCtx,
    t: &TrustInput<'_>,
    owner: Arc<Mutex<T>>,
    host: fn(&mut T) -> &mut ExclusiveHost,
    reinstall: Option<management::ReinstallSelection>,
    split_views: Vec<(String, HostChannel)>,
) -> Headless {
    let selected = management::SelectedApp {
        scope: scope("app.status", PAGE, REQ),
        package_digest: ctx.arts.hash2.clone(),
        trust_dir: t.directory.into(),
        root: t.root.clone(),
        approved: t.approved.clone(),
        runtime: t.runtime.into(),
        head: Some(Arc::new(ctx.head.clone())),
        reinstall,
        split_views,
    };
    let mut config = EngineConfig::new(management::bundle("本机分账应用管理").unwrap());
    config.ui_sets = vec![nsh_base::registry()];
    config.host = management::channel(owner, host, selected);
    Headless::start(config).unwrap()
}

fn click(ui: &mut Headless, label: &str, result: &str) {
    ui.press(&format!("label:{label}")).unwrap();
    ui.wait_for(result).unwrap();
    println!(
        "P09_BUTTON label={label:?} rendered={:?}",
        ui.screen().texts()
    );
}

pub(super) fn with_page(
    mode: &str,
    ctx: &ChildCtx,
    t: &TrustInput<'_>,
    db: &Connection,
    app: &mut Headless,
    calls: &Calls,
    state: &Arc<Mutex<(ExclusiveHost, Ticket, Ticket, Ticket)>>,
) {
    if matches!(mode, "p09-reopen" | "p09-final") {
        view_receipt(
            app,
            calls,
            db,
            mode,
            "pawko.split.open",
            if mode == "p09-reopen" { BEFORE } else { AFTER },
        );
        let before = saved(db);
        assert_eq!(calls.lock().unwrap().len(), 1);
        if mode == "p09-reopen" {
            assert_eq!(before.2, 10);
            drag(app);
            settle(app);
            view_receipt(app, calls, db, "p09-drag", "pawko.split.update", AFTER);
            assert_eq!(calls.lock().unwrap().len(), 2);
            assert_eq!(saved(db).0, before.0);
        } else {
            assert_eq!(before.2, 11);
        }
        assert_eq!(writes(db), 11);
        println!(
            "P09_REOPEN mode={mode} initial_writes={} after=11 title={:?}",
            before.2, before.0
        );
        return;
    }
    assert_eq!(mode, "p09-remove");
    view_receipt(
        app,
        calls,
        db,
        "protected_removal_before",
        "pawko.split.open",
        BEFORE,
    );
    let before = (draft(db), writes(db));
    assert_eq!(before.1, 10);
    let (stale_start, stale_open) = {
        let mut s = state.lock().unwrap();
        for action in ["app.status", "app.uninstall", "app.reinstall"] {
            issue(&mut s.0, action, PAGE, REQ);
        }
        (
            issue(&mut s.0, "version.start", PAGE, REQ),
            issue(&mut s.0, "version.open", PAGE, REQ),
        )
    };
    let channel = app.host().clone();
    let before_title = saved(db);
    let held = Arc::new(Mutex::new(None));
    let queue = held.clone();
    let baseline = env::var("PAWKO_REMOVAL_MODE").as_deref() == Ok("baseline");
    if !baseline {
        channel.handle("pawko.split.update", move |call| {
            assert!(queue.lock().unwrap().replace(call).is_none());
        });
        drag(app);
        assert_eq!(channel.calls_in_flight(), 1);
        assert_eq!(saved(db), before_title);
    }
    let mut ui = panel(
        ctx,
        t,
        state.clone(),
        |s| &mut s.0,
        None,
        vec![(APP.into(), channel.clone())],
    );
    ui.wait_for(INSTALLED).unwrap();
    click(&mut ui, PREVIEW, DETAIL);
    click(&mut ui, CANCEL, CANCELED);
    click(&mut ui, PREVIEW, DETAIL);
    if baseline {
        click(&mut ui, REMOVE, UNKNOWN);
        let mut s = state.lock().unwrap();
        s.0.recover().unwrap();
        let stop = issue(&mut s.0, "app.uninstall", PAGE, REQ);
        let error =
            s.0.uninstall_retaining_data(&stop, APP, &ctx.arts.hash2)
                .unwrap_err();
        assert_eq!(error, "conversation build authority unavailable");
        s.0.recover().unwrap();
        let ticket = issue(&mut s.0, "app.status", PAGE, REQ);
        let status = s.0.installed_app(&ticket, APP).unwrap();
        assert!(status.installed && !status.disabled && status.uninstall_receipt.is_none());
        assert_eq!((draft(db), writes(db)), before);
        println!(
            "P09_REMOVAL baseline installed=true build=2 uninstall_receipt=none writes_delta=0 error={error:?}"
        );
        return;
    }
    assert_eq!(registrations(db), 1);
    assert_eq!(saved(db), before_title);
    assert_eq!(channel.calls_in_flight(), 1);
    click(&mut ui, REMOVE, &format!("{REMOVED} · 在途结果待核对"));
    assert_eq!(registrations(db), 0);
    assert_eq!(retained(db), (1, true, false));
    assert!(format!("{channel:?}").contains("handlers: []"));
    let call = held
        .lock()
        .unwrap()
        .take()
        .expect("real split update awaiting host dispatch");
    let payload = serde_json::to_vec(call.data()).unwrap();
    let denied = {
        let mut owner = state.lock().unwrap();
        let (h, read, write, calc) = &mut *owner;
        let ids = ["adult1", "adult2", "child"].map(String::from);
        page::dispatch_json(
            h,
            call.name(),
            false,
            read,
            write,
            calc,
            APP,
            "N02",
            "approved synthetic",
            &ids,
            &payload,
        )
        .unwrap_err()
    };
    assert_eq!(denied, "application disabled or permission retired");
    call.reject(denied);
    assert_eq!(channel.calls_in_flight(), 0);
    assert_eq!(calls.lock().unwrap().len(), 1);
    click(&mut ui, PREVIEW, DETAIL);
    click(&mut ui, REMOVE, REMOVED);
    assert_eq!((draft(db), writes(db)), before);
    assert_eq!(saved(db), before_title);
    assert_eq!(retained(db), (1, true, false));
    let mut owner = state.lock().unwrap();
    assert!(
        owner
            .0
            .execute(|s| Ok(s.authorize(scope("app.reinstall", PAGE, REQ))))
            .unwrap()
            .is_err()
    );
    let blocked_start = owner
        .0
        .begin_start_experimental(
            &stale_start,
            &stale_open,
            APP,
            &ctx.arts.hash2,
            "p09-old-start-after-removal",
            t,
            &ctx.head,
        )
        .err()
        .unwrap();
    assert_eq!(blocked_start, "application disabled or permission retired");
    println!(
        "P09_REMOVAL installed=false build=2 late_denied=1 old_handlers=0 stale_launch_denied=1 old_approval_retired=true repeat_no_change=true writes_delta=0 title={:?}",
        before_title.0
    );
}

const RESTORED: &str = "已重新安装，打开须重新授权 · 保留已安装版本 2 · 草稿和本地标题已保留";
const AFTER: (u64, Option<u64>, [u64; 3], [u64; 3]) =
    (30000, Some(0), [9, 10, 6], [10800, 12000, 7200]);

fn drag(app: &mut Headless) {
    app.drag(
        ADULT,
        Point::new(Points(-30.), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
}

fn saved(db: &Connection) -> (String, String, i64) {
    db.query_row(
        "SELECT title, inputs, (SELECT count(*) FROM draft_audit) FROM drafts",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .unwrap()
}

fn registrations(db: &Connection) -> i64 {
    db.query_row("SELECT count(*) FROM current_versions", [], |row| {
        row.get(0)
    })
    .unwrap()
}

fn retained(db: &Connection) -> (i64, bool, bool) {
    db.query_row(
        "SELECT l.generation, l.disabled, r.restored FROM app_lifecycle l
         JOIN app_removals r ON l.user=r.user AND l.app=r.app WHERE r.generation=1 AND r.build=2",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .unwrap()
}

pub(super) fn manage_only(
    mode: &str,
    ctx: &ChildCtx,
    mut host: ExclusiveHost,
    t: &TrustInput<'_>,
    db: &Connection,
) {
    let before = saved(db);
    assert_eq!(before.2, 10);
    issue(&mut host, "app.status", PAGE, REQ);
    if mode == "p09-remove-failure" {
        issue(&mut host, "app.uninstall", PAGE, REQ);
        let mut ui = panel(ctx, t, Arc::new(Mutex::new(host)), |h| h, None, vec![]);
        ui.wait_for(INSTALLED).unwrap();
        click(&mut ui, PREVIEW, DETAIL);
        click(&mut ui, REMOVE, UNKNOWN);
        assert_eq!(registrations(db), 1);
        assert_eq!(saved(db), before);
        println!("P09_REMOVAL_REJECTED registrations=1 writes_delta=0");
        return;
    }

    let mut approval = scope("app.reinstall", PAGE, REQ);
    if mode == "p09-wrong-scope" {
        approval.page = "unrelated approval page".into();
    }
    let package = if mode == "p09-wrong-package" {
        &ctx.arts.v1
    } else {
        &ctx.arts.v2
    };
    let selection = management::ReinstallSelection {
        approval: approval.clone(),
        signed_package: package.clone(),
    };
    assert_eq!(retained(db), (1, true, false));
    assert_eq!(registrations(db), 0);
    assert_eq!(trust_floor(&ctx.install, t.root), Some(2));
    if !matches!(
        mode,
        "p09-unapproved" | "p09-verify-removed" | "p09-install"
    ) {
        host.execute(|s| s.grant(approval.clone())).unwrap();
    }
    let host = Arc::new(Mutex::new(host));
    let mut ui = panel(ctx, t, host.clone(), |h| h, Some(selection), vec![]);
    ui.wait_for(REMOVED).unwrap();
    if mode == "p09-verify-removed" {
        assert_eq!(ui.host().calls_answered(), 1);
        assert_eq!(saved(db), before);
        assert_eq!(registrations(db), 0);
        assert_eq!(retained(db), (1, true, false));
        println!("P09_STATUS_ONLY registrations=0 status_callbacks=1 writes_delta=0");
        return;
    }
    if mode != "p09-install" {
        click(&mut ui, REINSTALL, UNKNOWN);
        assert_eq!(registrations(db), 0);
        assert_eq!(retained(db), (1, true, false));
        assert_eq!(saved(db), before);
        println!(
            "P09_REINSTALL_REJECTED case={mode} registrations=0 restored=false writes_delta=0"
        );
        return;
    }

    assert!(
        host.lock()
            .unwrap()
            .execute(|s| Ok(s.authorize(approval.clone())))
            .unwrap()
            .is_err()
    );
    assert!(host.lock().unwrap().execute(|s| s.grant(approval)).unwrap());
    click(&mut ui, REINSTALL, RESTORED);
    click(&mut ui, REINSTALL, RESTORED);
    assert_eq!(ui.host().calls_answered(), 3);
    assert_eq!(registrations(db), 1);
    assert_eq!(retained(db), (2, false, true));
    assert_eq!(saved(db), before);
    assert!(
        host.lock()
            .unwrap()
            .execute(|s| Ok(s.authorize(scope("version.open", PAGE, REQ))))
            .unwrap()
            .is_err()
    );
    println!(
        "P09_REINSTALLED exact_build=2 approvals=1 registrations=1 repeat_no_change=true automatic_page_grant=false writes_delta=0"
    );
}
