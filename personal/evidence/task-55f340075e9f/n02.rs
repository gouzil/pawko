use super::*;
use std::time::Duration;

pub(super) const REVISION: &str =
    "添加儿童半份规则，把儿童卡片放在成人卡片前，保留已输入的总额与车费";
const FARE: &str = "label:车费";
const TOTAL: &str = "label:Total";
const CHILD: &str = "label:儿童 weight";
const ADULT: &str = "label:成人A weight";
const APPLY: &str = "应用新版分账比例";
const NAMES: [&str; 3] = ["成人A", "成人B", "儿童"];

fn baseline() -> bool {
    env::var("PAWKO_N02_CASE").as_deref() == Ok("baseline")
}

pub(super) fn stage_base(install: &Path) {
    let db = Connection::open(install.join("state.sqlite")).unwrap();
    let source = "isolated signed N02 base fixture";
    assert_eq!(
        db.execute(
            "INSERT INTO requests VALUES (?1,?2,?3,?4,?5,'pending')",
            params![USER, APP, BASE_REQ, source, hash(source.as_bytes())],
        )
        .unwrap(),
        1,
    );
    db.execute_batch(
        "CREATE TABLE draft_audit(kind TEXT, inputs TEXT);
         CREATE TRIGGER audit_insert AFTER INSERT ON drafts BEGIN
             INSERT INTO draft_audit VALUES('insert',new.inputs); END;
         CREATE TRIGGER audit_update AFTER UPDATE ON drafts BEGIN
             INSERT INTO draft_audit VALUES('update',new.inputs); END;
         CREATE TRIGGER audit_delete AFTER DELETE ON drafts BEGIN
             INSERT INTO draft_audit VALUES('delete',old.inputs); END;",
    )
    .unwrap();
    assert_eq!(writes(&db), 0);
}

fn writes(db: &Connection) -> i64 {
    db.query_row("SELECT count(*) FROM draft_audit", [], |r| r.get(0))
        .unwrap()
}

fn draft(db: &Connection) -> Option<String> {
    db.query_row(
        "SELECT inputs FROM drafts WHERE user=?1 AND app=?2",
        params![USER, APP],
        |r| r.get(0),
    )
    .optional()
    .unwrap()
}

pub(super) fn run(job: &Path, arts: &Artifacts) {
    let sc = setup_scenario(job, "n02", arts);
    let db = open_read_only(&sc.install.join("state.sqlite"));
    let before = (draft(&db), writes(&db));
    assert!(before.0.is_some() && before.1 > 0);
    assert_eq!(snapshot(&sc.install).current_build, 1);
    assert_eq!(snapshot(&sc.install).request_status, "chat_claimed");
    assert_eq!(snapshot(&sc.install).activation_rows, 0);
    println!(
        "PREVIEW build=1 revision_approved_test_only=true writes={} draft={:?}",
        before.1, before.0
    );
    print!(
        "{}",
        child_ok("activate", &sc.envs(), "ACTIVATED changed=true")
    );
    assert_eq!((draft(&db), writes(&db)), before);
    assert_eq!(snapshot(&sc.install).activation_rows, 1);
    print!(
        "{}",
        child_ok("n02-revision", &sc.envs(), "N02_REVISION_OK")
    );
    let after = (draft(&db), writes(&db));
    print!("{}", child_ok("n02-reopen", &sc.envs(), "N02_REOPEN_OK"));
    assert_eq!((draft(&db), writes(&db)), after);
    assert_eq!(snapshot(&sc.install).healthy_attempts, 2);
    assert_eq!(snapshot(&sc.install).activation_rows, 1);
    println!(
        "N02_COMPLETE baseline={} revision_activation=1 revision_healthy=2 reopen_delta=0",
        baseline()
    );
}

type Callback = (String, Value, Value);
type Calls = Arc<Mutex<Vec<Callback>>>;

fn view_receipt(
    app: &Headless,
    calls: &Calls,
    db: &Connection,
    event: &str,
    method: &str,
    expected: (u64, Option<u64>, [u64; 3], [u64; 3]),
) {
    let (total, fixed, weights, cents) = expected;
    let list = calls.lock().unwrap();
    let (callback, request, result) = list.last().unwrap();
    assert_eq!(callback, method);
    let inputs = &result["inputs"];
    assert_eq!(inputs["total"], total);
    assert_eq!(inputs.get("fixed").and_then(Value::as_u64), fixed);
    assert_eq!(inputs["weights"], json!(weights));
    assert_eq!(inputs["ids"], json!(["adult1", "adult2", "child"]));
    assert_eq!(result["amounts"], json!(cents));
    assert_eq!(cents.iter().sum::<u64>() + fixed.unwrap_or(0), total);
    assert_eq!(app.host().calls_in_flight(), 0);
    assert_eq!(app.host().calls_answered(), list.len() as u64);
    let texts = app.screen().texts();
    assert!(
        texts.contains(&format!("Total {}.{:02}", total / 100, total % 100).as_str()),
        "{texts:?}"
    );
    for (name, amount) in NAMES.into_iter().zip(cents) {
        let expected = format!("{name} {}.{:02}", amount / 100, amount % 100);
        assert!(
            texts.contains(&expected.as_str()),
            "missing {expected}: {texts:?}"
        );
    }
    if let Some(fixed) = fixed {
        assert!(
            texts.contains(&format!("车费 {}.{:02}", fixed / 100, fixed % 100).as_str()),
            "{texts:?}"
        );
    }
    if let Some(stored) = draft(db) {
        assert_eq!(serde_json::from_str::<Value>(&stored).unwrap(), *inputs);
    }
    println!(
        "PAGE event={event} method={callback} callbacks={} writes={} request={request} receipt={result} rendered={texts:?}",
        list.len(),
        writes(db)
    );
}

fn settle(app: &mut Headless) {
    app.wait_for("Ready").unwrap();
    app.wait(Duration::from_millis(250)).unwrap();
}

fn enter(app: &mut Headless, selector: &str, text: &str) {
    app.clear(selector).unwrap();
    app.type_text(selector, text).unwrap();
    app.submit(selector).unwrap();
    settle(app);
    println!(
        "KEYBOARD selector={selector} typed={text} field={:?}",
        app.screen().input_text(selector).unwrap()
    );
}

fn top(app: &Headless, label: &str) -> f32 {
    app.screen()
        .layout(label)
        .unwrap()
        .unwrap()
        .bounds
        .origin
        .y
        .0
}

pub(super) fn page(mode: &str) {
    let ctx = child_ctx();
    let base = mode == "n02-base";
    let db = open_read_only(&ctx.install.join("state.sqlite"));
    let initial_writes = writes(&db);
    let initial = draft(&db);
    let db_meta = fs::metadata(ctx.install.join("state.sqlite")).unwrap();
    use std::os::unix::fs::MetadataExt;
    println!(
        "PROCESS mode={mode} pid={} sqlite_inode={} writes={initial_writes}",
        std::process::id(),
        db_meta.ino()
    );
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let mut h = open_host(&ctx.install);
    let task = if base { BASE_REQ } else { REQ };
    let o = issue(&mut h, "version.open", PAGE, task);
    let st = issue(&mut h, "version.start", PAGE, task);
    let prepared = if base {
        h.execute(|s| s.begin_start(&st, &o, APP, &ctx.arts.hash1, mode, &t))
            .unwrap()
    } else {
        h.begin_start_experimental(&st, &o, APP, &ctx.arts.hash2, mode, &t, &ctx.head)
            .unwrap()
    };
    let expected = if base { &ctx.arts.v1 } else { &ctx.arts.v2 };
    assert_eq!(&prepared.package, expected);
    let mut trust = open_store(&td, StoreAccess::Existing).unwrap();
    trust.add_root(ctx.arts.root.clone());
    let verified = verify(
        &trust,
        expected,
        "",
        APP,
        &HostProfile::new("0.11.1"),
        t.approved,
    )
    .unwrap();
    let bundle_name = if base { "bundle-1.js" } else { "bundle-2.js" };
    assert_eq!(
        verified.source.as_bytes(),
        fs::read(ctx.job.join("public").join(bundle_name)).unwrap()
    );
    assert_eq!(verified.app.build, if base { 1 } else { 2 });
    println!(
        "VERIFY mode={mode} build={} sha={} source={}",
        verified.app.build,
        hash(expected),
        hash(verified.source.as_bytes())
    );
    let read = issue(&mut h, "draft.read", PAGE, task);
    let write = issue(&mut h, "draft.write", PAGE, task);
    let calc = issue(&mut h, "split.calculate", PAGE, task);
    let state = Arc::new(Mutex::new((h, read, write, calc)));
    let calls = Calls::default();
    let channel = HostChannel::new();
    for method in ["pawko.split.open", "pawko.split.update"] {
        let (state, calls) = (state.clone(), calls.clone());
        channel.handle(method, move |call: HostCall| {
            let bytes = serde_json::to_vec(call.data()).unwrap();
            let mut state = state.lock().unwrap();
            let (h, read, write, calc) = &mut *state;
            let ids = ["adult1", "adult2", "child"].map(String::from);
            match page::dispatch_json(
                h,
                call.name(),
                call.is_post(),
                read,
                write,
                calc,
                APP,
                "N02",
                "approved synthetic",
                &ids,
                &bytes,
            ) {
                Ok(value) => {
                    let result: Value = serde_json::from_slice(&value).unwrap();
                    calls.lock().unwrap().push((
                        call.name().into(),
                        call.data().clone(),
                        result.clone(),
                    ));
                    call.resolve(result);
                }
                Err(error) => {
                    eprintln!("N02_HOST_DENIED {} {:?} {error}", call.name(), call.data());
                    call.reject(error);
                }
            }
        });
    }
    let bundle = Bundle::source(verified.source)
        .with_capabilities_json(Some(&ctx.arts.caps_json))
        .unwrap();
    let mut cfg = EngineConfig::new(bundle);
    cfg.ui_sets = vec![nsh_base::registry()];
    cfg.host = channel;
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("Ready").unwrap();
    state
        .lock()
        .unwrap()
        .0
        .execute(|s| s.finish_start(&st, &prepared.lease, StartupOutcome::Healthy, &t))
        .unwrap();
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert_eq!((draft(&db), writes(&db)), (initial, initial_writes));
    let child_first = top(&app, CHILD) < top(&app, ADULT);
    assert_eq!(child_first, !baseline() && !base);
    println!(
        "LAYOUT mode={mode} child_y={} adult_y={} child_first={child_first}",
        top(&app, CHILD),
        top(&app, ADULT)
    );

    let fixed_zero = (!baseline()).then_some(0);
    let equal = (30000, fixed_zero, [10; 3], [10000; 3]);
    let final_amounts = (30000, Some(0), [10, 10, 6], [11539, 11538, 6923]);
    let update = "pawko.split.update";
    let open = "pawko.split.open";

    if base {
        let defaults = if baseline() {
            equal
        } else {
            (28000, Some(0), [10; 3], [9334, 9333, 9333])
        };
        view_receipt(&app, &calls, &db, "empty_base", open, defaults);
        enter(&mut app, TOTAL, "275");
        view_receipt(
            &app,
            &calls,
            &db,
            "keyboard_275",
            update,
            (27500, fixed_zero, [10; 3], [9167, 9167, 9166]),
        );
        enter(&mut app, TOTAL, "300");
        view_receipt(&app, &calls, &db, "keyboard_300", update, equal);
        if baseline() {
            assert_eq!(app.screen().count(FARE).unwrap(), 0);
            println!("BASELINE_GAP fare_control=absent fare_field=absent");
        } else {
            enter(&mut app, FARE, "12");
            view_receipt(
                &app,
                &calls,
                &db,
                "keyboard_fare_12",
                update,
                (30000, Some(1200), [10; 3], [9600; 3]),
            );
            enter(&mut app, FARE, "0");
            view_receipt(&app, &calls, &db, "keyboard_fare_zero", update, equal);
        }
        println!("N02_BASE_OK");
    } else if mode == "n02-revision" {
        view_receipt(&app, &calls, &db, "revision_preserved", open, equal);
        assert_eq!(calls.lock().unwrap()[0].1["weights"], json!([10, 10, 5]));
        if baseline() {
            assert_eq!(app.screen().count(APPLY).unwrap(), 0);
            println!(
                "BASELINE_GAP child_half_in_package_only=true saved_weights=[10,10,10] fare_control=absent layout_changed=false"
            );
        } else {
            let before = writes(&db);
            app.press(APPLY).unwrap();
            settle(&mut app);
            view_receipt(
                &app,
                &calls,
                &db,
                "explicit_half",
                update,
                (30000, Some(0), [10, 10, 5], [12000, 12000, 6000]),
            );
            assert_eq!(writes(&db), before + 1);
            let y = top(&app, CHILD);
            let graph = app
                .screen()
                .layout("label:儿童 graph")
                .unwrap()
                .unwrap()
                .bounds
                .size
                .width;
            app.drag(
                CHILD,
                Point::new(Points(30.), Points(0.)),
                DragOptions::default(),
            )
            .unwrap();
            settle(&mut app);
            view_receipt(
                &app,
                &calls,
                &db,
                "actual_child_drag",
                update,
                final_amounts,
            );
            assert_eq!(writes(&db), before + 2);
            assert_eq!(calls.lock().unwrap().len(), 3);
            assert_eq!(top(&app, CHILD), y);
            assert_ne!(
                app.screen()
                    .layout("label:儿童 graph")
                    .unwrap()
                    .unwrap()
                    .bounds
                    .size
                    .width,
                graph
            );
        }
        println!("N02_REVISION_OK");
    } else {
        view_receipt(
            &app,
            &calls,
            &db,
            "new_process_reopen",
            open,
            if baseline() { equal } else { final_amounts },
        );
        println!("N02_REOPEN_OK");
    }
}
