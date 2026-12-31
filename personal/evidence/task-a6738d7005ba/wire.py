"""Reuse the protected first launch and successor fixtures without applying revocations."""
from pathlib import Path
import shutil
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


probe = Path(__file__).parent
if sys.argv[1] == "runner":
    source = edit(sys.stdin.read(), 'successor=$4\nset -- "$1"', 'successor=$4\nstartup=$5\nset -- "$1"')
    source = edit(source, '7f64e0f65e78^{commit}', '917fccc89700^{commit}')
    source = edit(source, 'for target in current; do', 'for target in healthy failed; do')
    source = edit(source, 'PAWKO_REVOCATION_TARGET="$target"', 'PAWKO_STARTUP_CASE="$target"')
    source = edit(source, 'REVISION_HOT_DONE target=$target ', 'STARTUP_SUCCESSOR_DONE case=$target ')
    marker = 'python3 -B "$successor/wire.py" "$tests"'
    source = edit(source, marker, marker + '''
python3 -B "$startup/wire.py" "$tests"
shasum -a 256 "$startup/"{run.sh,wire.py,successor.rs}
''')
    sys.stdout.write(edit(source, 'SUCCESSOR_OFFLINE_NO_JAVA_OK', 'STARTUP_SUCCESSOR_OFFLINE_NO_JAVA_OK'))
else:
    tests = Path(sys.argv[1])
    install = tests / "install.rs"
    source = install.read_text()
    start = source.index('    let target = env::var("PAWKO_REVOCATION_TARGET")')
    end = source.index('\n}', start)
    install.write_text(source[:start] + '    successor::run(&sc, &release, &cert, &public);' + source[end:])
    shutil.copyfile(probe / "successor.rs", tests / "successor.rs")
    approval = tests.parents[2] / "task-e96c89e9d370/upgrade.rs"
    approval.write_text(edit(approval.read_text(), '"recover-after-revoke"', '"startup-successor"'))

    harness = tests / "activation_transaction.rs"
    harness.write_text(edit(harness.read_text(), '"n01-reopen" | "v2-hot"',
                            '"n01-reopen" | "v2-startup-failure" | "v3-open" | "v3-reopen" | "v2-hot"'))
    page = tests / "n02.rs"
    source = page.read_text()
    start = source.index('    let task = if base { BASE_REQ } else { REQ };')
    end = source.index('    let mut trust =', start)
    source = source[:start] + '''    let successor = matches!(mode, "v3-open" | "v3-reopen");
    let (build, task, expected) = if base {
        (1, BASE_REQ, ctx.arts.v1.clone())
    } else if successor {
        (3, install::successor::REQUEST, fs::read(ctx.job.join("public/v3.nshpkg")).unwrap())
    } else {
        (2, REQ, ctx.arts.v2.clone())
    };
    let o = issue(&mut h, "version.open", PAGE, task);
    let st = issue(&mut h, "version.start", PAGE, task);
    let prepared = h.begin_start_experimental(&st, &o, APP, &hash(&expected), mode, &t, &ctx.head).unwrap();
    assert_eq!(prepared.package, expected);
''' + source[end:]
    source = edit(source, '        expected,', '        &expected,')
    source = edit(source, '    let bundle_name = if base { "bundle-1.js" } else { "bundle-2.js" };',
                  '    let bundle_name = format!("bundle-{build}.js");')
    source = edit(source, '    assert_eq!(verified.app.build, if base { 1 } else { 2 });',
                  '    assert_eq!(verified.app.build, build);')
    source = edit(source, '        hash(expected),', '        hash(&expected),')
    marker = '    let read = issue(&mut h, "draft.read", PAGE, task);'
    source = edit(source, marker, '''    if mode == "v2-startup-failure" {
        assert_eq!(initial_writes, 10);
        let held = Arc::new(Mutex::new(None));
        let queue = held.clone();
        let channel = HostChannel::new();
        channel.handle("pawko.split.open", move |call| {
            assert!(queue.lock().unwrap().replace(call).is_none());
        });
        let bundle = Bundle::source(verified.source)
            .with_capabilities_json(Some(&ctx.arts.caps_json)).unwrap();
        let mut cfg = EngineConfig::new(bundle);
        cfg.ui_sets = vec![nsh_base::registry()];
        cfg.limits.max_nodes = 1;
        cfg.host = channel.clone();
        let mut app = Headless::start(cfg).unwrap();
        let failure = app.first_render().unwrap_err();
        assert!(failure.to_string().contains("created more than 1 nodes"), "{failure}");
        let call = held.lock().unwrap().take().expect("real pending open");
        assert_eq!(channel.calls_in_flight(), 1);
        let sender = call.sender();
        h.execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Failed, &t)).unwrap();
        channel.remove_handler("pawko.split.open");
        drop(app);
        assert!(sender.is_closed());
        call.reject("startup failed; version disabled");
        assert_eq!((draft(&db), writes(&db)), (initial, initial_writes));
        println!("V2_STARTUP_FAILURE pid={} engine={failure:?} held_open=1 durable_failed=1 writes_delta=0",
            std::process::id());
        return;
    }
''' + marker)
    marker = '    if mode == "n01-reopen" {'
    source = edit(source, marker, '''    if successor {
        let after_drag = (30000, Some(0), [9, 10, 6], [10800, 12000, 7200]);
        if mode == "v3-open" {
            view_receipt(&app, &calls, &db, "v3_first_open", open, final_amounts);
            assert_eq!(initial_writes, 10);
            app.drag(ADULT, Point::new(Points(-30.), Points(0.)), DragOptions::default()).unwrap();
            settle(&mut app);
            view_receipt(&app, &calls, &db, "v3_drag", update, after_drag);
            assert_eq!(writes(&db), initial_writes + 1);
            assert_eq!(calls.lock().unwrap().len(), 2);
        } else {
            settle(&mut app);
            view_receipt(&app, &calls, &db, "v3_reopen", open, after_drag);
            assert_eq!(initial_writes, 11);
            assert_eq!(writes(&db), initial_writes);
            assert_eq!(calls.lock().unwrap().len(), 1);
        }
        println!("V3_PAGE_OK mode={mode} initial={initial_writes} final={}", writes(&db));
        return;
    }
''' + marker)
    page.write_text(source)
    install.write_text(edit(install.read_text(), 'mod successor;', 'pub(super) mod successor;'))
