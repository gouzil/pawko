"""Park the actual management reply after the pinned production adapter returns."""
from pathlib import Path
import shutil
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


here = Path(__file__).parent
mode = sys.argv[1]


def gate(manager):
    source = manager.read_text()
    marker = 'use nsh_engine::{Bundle, HostChannel};'
    source = edit(source, marker, '\n#[path = "delivery_gate.rs"]\npub mod delivery_gate;\n' + marker)
    manager.write_text(edit(
        source,
        'Ok(receipt) => call.resolve(receipt),',
        'Ok(receipt) => delivery_gate::reply(call, receipt),',
    ))
    shutil.copyfile(here / 'delivery_gate.rs', manager.parent / 'delivery_gate.rs')


if mode == "protected-runner":
    source = sys.stdin.read()
    source = edit(source, 'cf56c9adb10e^{commit}', '86aaa5aad032^{commit}')
    start = source.index('if [[ "$PAWKO_REMOVAL_MODE" == check ]]; then')
    end = source.index('\nfi', start) + len('\nfi')
    source = source[:start] + source[end:]
    marker = 'python3 -B "$removal/wire.py" "$tests" "$out"'
    source = edit(source, marker, marker + '''
/usr/bin/python3 -B "$PAWKO_POSTCOMMIT_TESTS/wire.py" protected "$tests"
shasum -a 256 "$PAWKO_POSTCOMMIT_TESTS/"{run.sh,wire.py,delivery_gate.rs}
''')
    sys.stdout.write(source)
elif mode == "ordinary-runner":
    source = sys.stdin.read()
    marker = 'manifest="$fixture/native/Cargo.toml"'
    source = edit(source, marker, '''
pinned=$(git rev-parse cf56c9adb10e^{commit})
mkdir "$out/source"
git archive "$pinned" personal/{policy.rs,split.rs,shared,trust,nsh_split_fixture} "$fixture/native" \
    | tar -xf - -C "$out/source"
echo "ordinary_host=$pinned"
shasum -a 256 "$out/source/personal/nsh_split_fixture/"{app_management.rs,management_view.js} \
    "$out/source/personal/shared/src/app_lifecycle.rs" "$PAWKO_POSTCOMMIT_TESTS/"{run.sh,wire.py,delivery_gate.rs}
python3 -B "$PAWKO_POSTCOMMIT_TESTS/wire.py" ordinary "$out/source"
manifest="$out/source/$fixture/native/Cargo.toml"
''')
    marker = 'phase "$out/uninstall" reinstall-reopen reopen-check'
    source = edit(source, marker, marker + '''
phase "$out/postcommit" lost-uninstall deny PAWKO_APP_REMOVAL=remove-lost
phase "$out/postcommit" cold-uninstall reopen PAWKO_APP_REMOVAL=status-removed
phase "$out/postcommit" lost-reinstall reopen PAWKO_APP_REMOVAL=install-lost
phase "$out/postcommit" cold-reinstall reopen PAWKO_APP_REMOVAL=status-restored
phase "$out/postcommit" restored-gesture reopen PAWKO_POSTCOMMIT_PHASE=gesture
phase "$out/postcommit" restored-reopen reopen-check
python3 -B "$PAWKO_POSTCOMMIT_TESTS/wire.py" ordinary-final "$out/postcommit"
''')
    sys.stdout.write(edit(source, 'reinstall-failure mismatch"', 'reinstall-failure mismatch postcommit"'))
elif mode == "protected":
    tests = Path(sys.argv[2])
    gate(tests / "app_management.rs")
    path = tests / "install.rs"
    source = path.read_text()
    marker = '        let startup_count = count(&db, "startup_attempts");'
    source = edit(source, marker, marker + '\n        live::phase("p09-verify-removed", &sc, "P09_STATUS_ONLY");')
    marker = '        live::phase("p09-install", &sc, "P09_REINSTALLED");'
    source = edit(source, marker, marker + '\n        live::phase("p09-verify-restored", &sc, "P09_STATUS_RESTORED");')
    path.write_text(source)
    path = tests / "protected_removal.rs"
    source = path.read_text()
    source = edit(source, '    click(&mut ui, REMOVE, &format!("{REMOVED} · 在途结果待核对"));',
                  '    management::delivery_gate::lose(ui, db, "label:保留本机数据并卸载", INSTALLED, 2, false);')
    source = edit(source, '    click(&mut ui, PREVIEW, DETAIL);\n    click(&mut ui, REMOVE, REMOVED);\n', '')
    source = edit(source, '    click(&mut ui, REINSTALL, RESTORED);\n    click(&mut ui, REINSTALL, RESTORED);\n    assert_eq!(ui.host().calls_answered(), 3);',
                  '    management::delivery_gate::lose(ui, db, "label:重装分账应用", REMOVED, 2, true);')
    source = edit(source, 'const RESTORED: &str = "已重新安装，打开须重新授权 · 保留已安装版本 2 · 草稿和本地标题已保留";\n', '')
    marker = '    let mut approval = scope("app.reinstall", PAGE, REQ);'
    source = edit(source, marker, '''    if matches!(mode, "p09-verify-removed" | "p09-verify-restored") {
        let installed = mode == "p09-verify-restored";
        let version = management::delivery_gate::version(db);
        let mut ui = panel(ctx, t, Arc::new(Mutex::new(host)), |h| h, None, vec![]);
        ui.wait_for(if installed { INSTALLED } else { REMOVED }).unwrap();
        assert_eq!(ui.host().calls_answered(), 1);
        assert_eq!(management::delivery_gate::version(db), version);
        management::delivery_gate::check(db, 2, installed);
        assert_eq!(saved(db), before);
        let marker = if installed { "P09_STATUS_RESTORED" } else { "P09_STATUS_ONLY" };
        println!("{marker} pid={} installed={installed} status_callbacks=1 additional_transactions=0 screen={:?}",
            std::process::id(), ui.screen().texts());
        return;
    }

''' + marker)
    path.write_text(source)
elif mode == "ordinary":
    root = Path(sys.argv[2])
    gate(root / "personal/nsh_split_fixture/app_management.rs")
    tests = root / "personal/evidence/task-d4c94dd59161/native/tests"
    path = tests / "offline_model.rs"
    source = path.read_text()
    source = edit(source, '("install" | "install-failure" | "wrong-package")',
        '("install" | "install-failure" | "wrong-package" | "install-lost" | "status-removed" | "status-restored")')
    path.write_text(source)
    path = tests / "offline_model/retention.rs"
    source = edit(path.read_text(), '    assert_eq!(grants_before == 0, !check_only);',
        '''    if env::var("PAWKO_POSTCOMMIT_PHASE").as_deref() == Ok("gesture") {
        assert_eq!(grants_before, 1); // Only the previous process's app.status grant.
        assert_eq!(prior.query_row("SELECT action FROM authority_grants", [], |r| r.get::<_, String>(0)).unwrap(), "app.status");
    } else {
        assert_eq!(grants_before == 0, !check_only);
    }''')
    path.write_text(source)
    path = tests / "offline_model/app_uninstall_case.rs"
    source = edit(path.read_text(), 'management::ReinstallSelection',
                  'management::{self, ReinstallSelection, delivery_gate}')
    marker = '    assert_eq!(mode, "remove");'
    source = edit(source, marker, '''    if mode == "remove-lost" {
        delivery_gate::instrument_registrations(&db);
        let ro = Connection::open_with_flags(d.join("state.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let active = "打开应用须按现有规则授权 · 保留已安装版本 1 · 草稿和本地标题已保留";
        delivery_gate::lose(manager, &ro, CONFIRM, active, 1, false);
        check_removed(&ro, t);
        assert_eq!(stored(&ro), saved);
        assert!(format!("{channel:?}").contains("handlers: []"));
        drop(page);
        assert!(sender.is_closed());
        answer(shared.clone(), call);
        assert_eq!(shared.lock().unwrap().calls.last().unwrap().1["error"], "application disabled or permission retired");
        assert_eq!(stored(&ro), saved);
        println!("ORDINARY_REMOVAL_LOST pid={} old_handlers=0 late_split_denied=1", std::process::id());
        return;
    }
''' + marker)
    marker = '    let owner = Arc::new(Mutex::new(host(d)));'
    source = edit(source, marker, marker + '''
    if matches!(mode, "status-removed" | "status-restored") {
        let installed = mode == "status-restored";
        issue(&mut owner.lock().unwrap(), "host-management", "app.status");
        let ro = Connection::open_with_flags(d.join("state.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let version = delivery_gate::version(&ro);
        let mut config = EngineConfig::new(management::bundle("旅行分账应用").unwrap());
        config.host = management::channel(owner, |h| h, management::SelectedApp {
            scope: scope("host-management", "app.status"),
            package_digest: digest(&old),
            trust_dir: trust.directory.into(),
            root: public.clone(),
            approved: approved.clone(),
            runtime: trust.runtime.into(),
            head: None,
            reinstall: None,
            split_views: vec![],
        });
        let mut manager = Headless::start(config).unwrap();
        status(&mut manager, if installed {
            "打开应用须按现有规则授权 · 保留已安装版本 1 · 草稿和本地标题已保留"
        } else { REMOVED });
        assert_eq!(manager.host().calls_answered(), 1);
        assert_eq!(delivery_gate::version(&ro), version);
        delivery_gate::check(&ro, 1, installed);
        assert_eq!(stored(&ro), saved);
        println!("ORDINARY_COLD_STATUS pid={} sqlite_inode={} installed={installed} status_callbacks=1 additional_transactions=0 screen={:?}",
            std::process::id(), delivery_gate::inode(&ro), manager.screen().texts());
        return;
    }
''')
    marker = '    if mode == "install-failure" {'
    source = edit(source, marker, '''    if mode == "install-lost" {
        let ro = Connection::open_with_flags(d.join("state.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        delivery_gate::lose(manager, &ro, INSTALL, UNCONFIRMED, 1, true);
        assert_eq!(count(&ro, "SELECT count(*) FROM startup_attempts"), 2);
        assert_eq!(stored(&ro), saved);
        audit(d, &old, 1);
        println!("ORDINARY_REINSTALL_LOST pid={} independent_approval=1 new_starts=0", std::process::id());
        return;
    }
''' + marker)
    path.write_text(source)
elif mode == "ordinary-final":
    import sqlite3

    job = Path(sys.argv[2])
    path = job / "state.sqlite"
    with sqlite3.connect(path.as_uri() + "?mode=ro", uri=True) as db:
        assert db.execute("SELECT action FROM registration_audit ORDER BY rowid").fetchall() == [("delete",), ("insert",)]
        assert db.execute("SELECT generation,build,restored FROM app_removals").fetchall() == [(1, 1, 1)]
        assert db.execute("SELECT count(*) FROM activations").fetchone() == (1,)
        assert db.execute("SELECT count(*) FROM startup_attempts").fetchone() == (4,)
        assert db.execute("SELECT count(*) FROM write_audit").fetchone() == (2,)
        (build, package), = db.execute("SELECT build,package FROM current_versions")
        assert build == 1 and package == (job / "v1.nshpkg").read_bytes()
        (title, raw), = db.execute("SELECT title,inputs FROM drafts")
        print(f"ORDINARY_FINAL sqlite_inode={path.stat().st_ino} registrations=1 original_package=true receipt=1 restored=true activations=1 starts=4 writes=2 title={title!r} inputs={raw}")
else:
    raise SystemExit(mode)
