use super::{
    app_lifecycle_case::{count, db, management::ReinstallSelection, panel, status, stored},
    *,
};
use std::time::Duration;

const PREVIEW_REMOVAL: &str = "label:查看分账应用卸载影响";
const CONFIRM: &str = "label:保留本机数据并卸载";
const CANCEL: &str = "label:取消卸载";
const INSTALL: &str = "label:重装分账应用";
const DETAIL: &str = "卸载会移除分账应用的当前安装和运行权限，停止新调用。保留本机草稿、标题、信任下限和回执。重装须另行批准和授权。";
const REMOVED: &str = "应用已卸载 · 已移除当前安装 · 卸载回执 1 · 草稿和本地标题已保留";
const RESTORED: &str = "已重新安装，打开须重新授权 · 保留已安装版本 1 · 草稿和本地标题已保留";
const UNCONFIRMED: &str = "操作结果未确认，请核对应用状态";

fn selection(package: &[u8]) -> ReinstallSelection {
    ReinstallSelection {
        approval: scope("independent-reinstall", "app.reinstall"),
        signed_package: package.to_vec(),
    }
}

fn removal(db: &Connection) -> (i64, bool) {
    assert_eq!(count(db, "SELECT count(*) FROM app_removals"), 1);
    db.query_row(
        "SELECT generation,restored FROM app_removals WHERE app=?1",
        [APP],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

fn check_removed(db: &Connection, t: &TrustInput<'_>) {
    assert_eq!(removal(db), (1, false));
    assert_eq!(count(db, "SELECT count(*) FROM current_versions"), 0);
    assert_eq!(
        count(db, "SELECT count(*) FROM activations WHERE build=1"),
        1
    );
    assert_eq!(count(db, "SELECT count(*) FROM startup_attempts"), 2);
    assert_eq!(count(db, "SELECT count(*) FROM write_audit"), 1);
    assert_eq!(
        open_store(t.directory, StoreAccess::Existing)
            .unwrap()
            .accepted_build(APP),
        Some(1)
    );
}

pub(super) fn remove(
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
    let mut unrelated = scope("unrelated", "draft.write");
    unrelated.resource = "com.example.other-page".into();
    let other = shared
        .lock()
        .unwrap()
        .h
        .execute(|s| {
            s.grant(unrelated.clone())?;
            s.authorize(unrelated)
        })
        .unwrap();
    issue(
        &mut shared.lock().unwrap().h,
        "independent-reinstall",
        "app.reinstall",
    );
    let start = issue(&mut shared.lock().unwrap().h, "view", "version.start");
    let open = issue(&mut shared.lock().unwrap().h, "view", "version.open");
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
        Some(selection(package)),
    );
    manager
        .wait_for("打开应用须按现有规则授权 · 保留已安装版本 1 · 草稿和本地标题已保留")
        .unwrap();
    manager.press(PREVIEW_REMOVAL).unwrap();
    status(&mut manager, DETAIL);
    manager.press(CANCEL).unwrap();
    status(
        &mut manager,
        "已取消卸载 · 保留已安装版本 1 · 草稿和本地标题已保留",
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM sqlite_master WHERE name='app_removals'"
        ),
        0
    );
    assert_eq!(channel.calls_in_flight(), 1);
    assert_eq!(stored(&db), saved);
    shared
        .lock()
        .unwrap()
        .h
        .execute(|s| s.authorize(scope("view", "draft.write")))
        .unwrap();
    audit(d, package, 1);
    println!(
        "UNINSTALL_CANCELED pid={} removal_receipts=0 install_present=1 writes=1",
        std::process::id()
    );

    manager.press(PREVIEW_REMOVAL).unwrap();
    status(&mut manager, DETAIL);
    if mode == "remove-failure" {
        db.execute_batch(
            "CREATE TRIGGER fail_uninstall BEFORE DELETE ON current_versions
             BEGIN SELECT RAISE(ABORT,'synthetic uninstall write failure'); END;",
        )
        .unwrap();
        manager.press(CONFIRM).unwrap();
        status(&mut manager, UNCONFIRMED);
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM sqlite_master WHERE name='app_removals'"
            ),
            0
        );
        assert!(
            format!("{channel:?}")
                .contains(r#"handlers: ["pawko.split.open", "pawko.split.update"]"#)
        );
        assert_eq!(stored(&db), saved);
        audit(d, package, 1);
        drop(page);
        call.reject("uninstall not confirmed");
        println!("UNINSTALL_WRITE_FAILURE success=false install_present=1 receipt=0");
        return;
    }
    assert_eq!(mode, "remove");
    manager.press(CONFIRM).unwrap();
    status(&mut manager, &format!("{REMOVED} · 在途结果待核对"));
    check_removed(&db, t);
    assert!(format!("{channel:?}").contains("handlers: []"));
    assert!(format!("{other_channel:?}").contains(r#"handlers: ["pawko.split.open"]"#));
    drop(page);
    assert!(sender.is_closed());
    answer(shared.clone(), call);
    assert_eq!(channel.calls_in_flight(), 0);
    {
        let mut state = shared.lock().unwrap();
        assert_eq!(
            state.calls.last().unwrap().1["error"],
            "application disabled or permission retired"
        );
        let ViewHost { h, write, .. } = &mut *state;
        assert!(
            h.execute(|s| Ok(s.rename_draft(write, APP, "retired")))
                .unwrap()
                .is_err()
        );
        assert!(
            h.execute(|s| Ok(s.authorize(scope("independent-reinstall", "app.reinstall"))))
                .unwrap()
                .is_err()
        );
        let retired_start = h
            .execute(|s| {
                Ok(s.begin_start(
                    &start,
                    &open,
                    APP,
                    &digest(package),
                    "retired-after-uninstall",
                    t,
                ))
            })
            .unwrap();
        assert_eq!(
            retired_start.err().as_deref(),
            Some("application disabled or permission retired")
        );
        h.execute(|s| s.save_draft(&other, "com.example.other-page", "other", "synthetic", "{}"))
            .unwrap();
    }
    manager.press(PREVIEW_REMOVAL).unwrap();
    status(&mut manager, DETAIL);
    manager.press(CONFIRM).unwrap();
    status(&mut manager, REMOVED);
    check_removed(&db, t);
    assert_eq!(stored(&db), saved);
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM authority_grants WHERE resource='com.example.chat-split' AND action NOT LIKE 'app.%'"
        ),
        0
    );
    println!(
        "UNINSTALLED pid={} registrations=0 receipts=1 retired_approval=1 late_writes=0 unrelated_write=1",
        std::process::id()
    );
}

pub(crate) fn reinstall(d: &Path, mode: &str) {
    let old = fs::read(d.join("v1.nshpkg")).unwrap();
    let package = if mode == "wrong-package" {
        fs::read(d.join("v2.nshpkg")).unwrap()
    } else {
        old.clone()
    };
    let public = root(d);
    let approved = caps();
    let trust = TrustInput {
        directory: &d.join("trust"),
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let db = db(d);
    let saved = stored(&db);
    let owner = Arc::new(Mutex::new(host(d)));
    let mut manager = panel(
        owner.clone(),
        |h| h,
        &trust,
        &old,
        vec![],
        Some(selection(&package)),
    );
    status(&mut manager, REMOVED);
    check_removed(&db, &trust);
    manager.press(INSTALL).unwrap();
    status(&mut manager, UNCONFIRMED);
    check_removed(&db, &trust);
    println!(
        "REINSTALL_UNAPPROVED pid={} stopped_before_registration=1",
        std::process::id()
    );
    issue(
        &mut owner.lock().unwrap(),
        "independent-reinstall",
        "app.reinstall",
    );
    if mode == "install-failure" {
        db.execute_batch(
            "CREATE TRIGGER fail_reinstall BEFORE INSERT ON current_versions
             BEGIN SELECT RAISE(ABORT,'synthetic reinstall write failure'); END;",
        )
        .unwrap();
    }
    manager.press(INSTALL).unwrap();
    if mode != "install" {
        manager.wait(Duration::from_millis(250)).unwrap();
        status(&mut manager, UNCONFIRMED);
        check_removed(&db, &trust);
        assert_eq!(stored(&db), saved);
        assert!(owner.lock().unwrap().execute(|_| Ok(())).is_err());
        println!(
            "REINSTALL_REJECTED pid={} case={mode} registrations=0 receipt_restored=0",
            std::process::id()
        );
        return;
    }
    status(&mut manager, RESTORED);
    let answered = manager.host().calls_answered();
    manager.press(INSTALL).unwrap();
    manager.wait(Duration::from_millis(250)).unwrap();
    assert_eq!(manager.host().calls_answered(), answered + 1);
    status(&mut manager, RESTORED);
    assert_eq!(removal(&db), (1, true));
    assert_eq!(count(&db, "SELECT generation FROM app_lifecycle"), 2);
    assert_eq!(count(&db, "SELECT count(*) FROM startup_attempts"), 2);
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM authority_grants WHERE resource='com.example.chat-split' AND action NOT LIKE 'app.%'"
        ),
        0
    );
    assert_eq!(stored(&db), saved);
    audit(d, &old, 1);
    println!(
        "REINSTALLED pid={} registrations=1 receipts=1 repeat_no_change=1 automatic_starts=0 automatic_grants=0",
        std::process::id()
    );
    drop(manager);
    owner.lock().unwrap().recover().unwrap();
    drop(owner);
    reopen(d, false);
}
