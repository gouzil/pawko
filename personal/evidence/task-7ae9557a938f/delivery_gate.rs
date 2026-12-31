// Copied only into the isolated test adapter. The host has already committed at this boundary.
use nsh_engine::HostCall;
use nsh_testing::Headless;
use rusqlite::Connection;
use serde_json::Value;
use std::{os::unix::fs::MetadataExt, sync::Mutex};

static HELD: Mutex<Option<(HostCall, Value)>> = Mutex::new(None);

pub(super) fn reply(call: HostCall, receipt: Value) {
    let mode = std::env::var("PAWKO_ACT_CHILD")
        .or_else(|_| std::env::var("PAWKO_APP_REMOVAL"))
        .unwrap_or_default();
    let method = call.name();
    if method == "pawko.app.status" {
        println!(
            "COLD_OR_INITIAL_STATUS pid={} receipt={receipt}",
            std::process::id()
        );
    }
    if matches!(
        (mode.as_str(), method),
        ("p09-remove" | "remove-lost", "pawko.app.uninstall")
            | ("p09-install" | "install-lost", "pawko.app.reinstall")
    ) {
        assert!(HELD.lock().unwrap().replace((call, receipt)).is_none());
    } else {
        call.resolve(receipt);
    }
}

pub fn instrument_registrations(db: &Connection) {
    db.execute_batch(
        "CREATE TABLE registration_audit(action TEXT);
         CREATE TRIGGER saved_registration AFTER INSERT ON current_versions BEGIN
            INSERT INTO registration_audit VALUES('insert'); END;
         CREATE TRIGGER retired_registration AFTER DELETE ON current_versions BEGIN
            INSERT INTO registration_audit VALUES('delete'); END;",
    )
    .unwrap();
}

pub fn check(db: &Connection, build: i64, installed: bool) {
    let tally = |sql| db.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap();
    assert_eq!(
        tally("SELECT count(*) FROM current_versions"),
        i64::from(installed)
    );
    if installed {
        assert_eq!(tally("SELECT build FROM current_versions"), build);
    }
    assert_eq!(tally("SELECT count(*) FROM app_removals"), 1);
    assert_eq!(tally("SELECT build FROM app_removals"), build);
    assert_eq!(tally("SELECT generation FROM app_removals"), 1);
    assert_eq!(
        tally("SELECT restored FROM app_removals"),
        i64::from(installed)
    );
    assert_eq!(
        tally("SELECT count(*) FROM registration_audit WHERE action='delete'"),
        1
    );
    assert_eq!(
        tally("SELECT count(*) FROM registration_audit WHERE action='insert'"),
        i64::from(installed)
    );
    assert_eq!(
        tally(
            "SELECT count(*) FROM authority_grants
             WHERE resource=(SELECT app FROM app_removals)
             AND action IN ('version.start','version.open','draft.write','split.calculate')"
        ),
        0
    );
    assert_eq!(
        tally("SELECT generation FROM app_lifecycle"),
        if installed { 2 } else { 1 }
    );
    assert_eq!(
        tally("SELECT disabled FROM app_lifecycle"),
        i64::from(!installed)
    );
}

pub fn version(db: &Connection) -> i64 {
    db.query_row("PRAGMA data_version", [], |row| row.get(0))
        .unwrap()
}

pub fn inode(db: &Connection) -> u64 {
    std::fs::metadata(db.path().unwrap()).unwrap().ino()
}

pub fn lose(
    mut ui: Headless,
    db: &Connection,
    button: &str,
    preexisting: &str,
    build: i64,
    installed: bool,
) {
    let answer_count = ui.host().calls_answered();
    ui.press(button).unwrap();
    let (call, receipt) = HELD
        .lock()
        .unwrap()
        .take()
        .expect("committed result parked");
    assert_eq!(ui.host().calls_in_flight(), 1);
    assert_eq!(ui.host().calls_answered(), answer_count);
    assert!(!call.sender().is_closed());
    assert_eq!(receipt["build"], build);
    assert_eq!(receipt["installed"], installed);
    assert_eq!(receipt["uninstall_receipt"], "1");
    assert_eq!(receipt["draft_retained"], true);
    check(db, build, installed);
    let approvals = db
        .query_row(
            "SELECT count(*) FROM authority_grants WHERE resource=(SELECT app FROM app_removals)
         AND action='app.reinstall'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap();
    assert_eq!(approvals, i64::from(installed));
    let page_before: Vec<_> = ui.screen().texts().into_iter().map(str::to_owned).collect();
    assert!(page_before.iter().any(|s| s == preexisting));
    assert!(!page_before.iter().any(|s| s.starts_with(if installed {
        "已重新安装"
    } else {
        "应用已卸载"
    })));
    let data_version = version(db);
    ui.press(button).unwrap();
    assert!(HELD.lock().unwrap().is_none());
    assert_eq!(ui.host().calls_in_flight(), 1);
    assert_eq!(ui.host().calls_answered(), answer_count);
    assert_eq!(ui.screen().texts(), page_before);
    assert_eq!(version(db), data_version);
    println!(
        "COMMIT_WITHOUT_DELIVERY pid={} sqlite_inode={} method={} receipt={receipt} unanswered=1 duplicate_dispatches=0 reinstall_grants={approvals} rendered={page_before:?}",
        std::process::id(),
        inode(db),
        call.name()
    );
    let sender = call.sender();
    let method = call.name().to_owned();
    drop(ui);
    assert!(sender.is_closed());
    call.resolve(receipt);
    assert_eq!(version(db), data_version);
    check(db, build, installed);
    println!(
        "LATE_MANAGEMENT_REPLY pid={} method={method} sender_closed=true additional_transactions=0",
        std::process::id()
    );
}
