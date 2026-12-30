use super::*;
use rusqlite::{OpenFlags, OptionalExtension};
use std::{collections::BTreeMap, os::unix::fs::MetadataExt, time::Duration};

const OPEN: &str = "pawko.split.open";
const UPDATE: &str = "pawko.split.update";
const NAMES: [&str; 3] = ["成人A", "成人B", "儿童"];
const DEFAULT: [u64; 3] = [10, 10, 5];
const SAME: [u64; 3] = [9, 10, 5];
const DIFFERENT: [u64; 3] = [9, 10, 6];
const DEFAULT_CENTS: [u64; 3] = [12000, 12000, 6000];
const SAME_CENTS: [u64; 3] = [11250, 12500, 6250];
const DIFFERENT_CENTS: [u64; 3] = [10800, 12000, 7200];
const TITLE_A: &str = "合成安装 A 的本地标题";
const TITLE_B: &str = "合成安装 B 的本地标题";

fn inputs(weights: [u64; 3]) -> Value {
    json!({"total":30000,"ids":["adult1","adult2","child"],"weights":weights})
}

fn db(dir: &Path) -> Connection {
    Connection::open_with_flags(dir.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn draft(db: &Connection) -> Option<(String, Value)> {
    db.query_row(
        "SELECT title,inputs FROM drafts WHERE user='alice' AND app=?1",
        [APP],
        |r| Ok((r.get(0)?, r.get::<_, String>(1)?)),
    )
    .optional()
    .unwrap()
    .map(|(title, data)| (title, serde_json::from_str(&data).unwrap()))
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, String> {
    let mut files = BTreeMap::new();
    if dir.exists() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                for (name, hash) in snapshot(&path) {
                    files.insert(Path::new(path.file_name().unwrap()).join(name), hash);
                }
            } else {
                files.insert(
                    path.file_name().unwrap().into(),
                    digest(&fs::read(path).unwrap()),
                );
            }
        }
    }
    files
}

pub(crate) fn stage_install_request(dir: &Path) {
    // Shortcut: fixture-only request metadata for empty installations, until a trusted
    // installer can stage an ordinary request without saving a personal draft.
    let db = Connection::open(dir.join("state.sqlite")).unwrap();
    assert_eq!(count(&db, "drafts"), 0);
    assert_eq!(count(&db, "requests"), 0);
    let source = "synthetic prebuilt package";
    assert_eq!(
        db.execute(
            "INSERT INTO requests VALUES ('alice',?1,'fresh',?2,?3,'pending')",
            rusqlite::params![APP, source, digest(source.as_bytes())],
        )
        .unwrap(),
        1,
    );
}

pub(crate) fn phase(job: &Path, phase: &str) {
    let (own, peer, edit) = match phase {
        "a-edit" => ("A", "B", true),
        "b-edit" => ("B", "A", true),
        "a-reopen" => ("A", "B", false),
        "b-reopen" => ("B", "A", false),
        _ => panic!("unknown N03 phase"),
    };
    let own = job.join(own);
    let peer = job.join(peer);
    let peer_before = snapshot(&peer);
    if phase == "a-edit" {
        assert!(!peer.exists());
    } else {
        assert!(!peer_before.is_empty());
    }
    if phase == "b-edit" {
        let a = db(&peer);
        assert_eq!(draft(&a), Some((TITLE_A.into(), inputs(SAME))));
        assert_eq!(count(&a, "draft_audit"), 3);
        assert!(count(&a, "authority_grants") > 0);
    }
    if edit {
        install_fresh(job, &own);
        let state = Connection::open(own.join("state.sqlite")).unwrap();
        assert_eq!(count(&state, "drafts"), 0);
        assert_eq!(count(&state, "activations"), 1);
        state
            .execute_batch(
                "CREATE TABLE draft_audit(kind TEXT, title TEXT, inputs TEXT);
             CREATE TRIGGER audit_insert AFTER INSERT ON drafts BEGIN
               INSERT INTO draft_audit VALUES ('insert',new.title,new.inputs); END;
             CREATE TRIGGER audit_update AFTER UPDATE ON drafts BEGIN
               INSERT INTO draft_audit VALUES ('update',new.title,new.inputs); END;
             CREATE TRIGGER audit_delete AFTER DELETE ON drafts BEGIN
               INSERT INTO draft_audit VALUES ('delete',old.title,old.inputs); END;",
            )
            .unwrap();
        println!("EMPTY phase={phase} activations=1 drafts=0 writes=0");
    }
    let meta = fs::metadata(own.join("state.sqlite")).unwrap();
    println!(
        "PROCESS phase={phase} pid={} install={} db_dev={} db_ino={}",
        std::process::id(),
        own.file_name().unwrap().to_str().unwrap(),
        meta.dev(),
        meta.ino()
    );
    run(job, &own, 2, &format!("n03-{phase}"));
    assert_eq!(snapshot(&peer), peer_before);
    if phase == "a-edit" {
        assert!(!peer.exists());
    }
    println!(
        "PEER phase={phase} peer={} unchanged=true files={}",
        peer.file_name().unwrap().to_str().unwrap(),
        json!(peer_before)
    );
}

pub(super) fn open_host(installation: &Path, mode: &str) -> ExclusiveHost {
    let mut h = ExclusiveHost::acquire(installation, "alice", "test-device").unwrap();
    let db = db(installation);
    let grants_before = count(&db, "authority_grants");
    assert!(grants_before > 0);
    assert_eq!(
        h.execute(|s| s.authorize(scope("view", "draft.read")))
            .err()
            .unwrap(),
        "host recovery required"
    );
    h.recover().unwrap();
    assert_eq!(count(&db, "authority_grants"), 0);
    for action in [
        "version.start",
        "version.open",
        "draft.read",
        "draft.write",
        "split.calculate",
    ] {
        assert!(
            h.execute(|s| Ok(s.authorize(scope("view", action)).is_err()))
                .unwrap()
        );
    }
    println!(
        "AUTH mode={mode} blocked_before_recover=true grants={grants_before}->0 denied_before_new_grant=5"
    );
    if mode == "n03-a-edit" {
        let w = issue(&mut h, "rename", "draft.write");
        h.execute(|s| {
            s.save_draft(
                &w,
                APP,
                "合成初始标题",
                "approved test",
                &inputs(DEFAULT).to_string(),
            )
        })
        .unwrap();
        h.execute(|s| s.rename_draft(&w, APP, TITLE_A)).unwrap();
        assert_eq!(draft(&db), Some((TITLE_A.into(), inputs(DEFAULT))));
        assert_eq!(count(&db, "draft_audit"), 2);
        println!("RENAME mode={mode} prior_to_drag=true synthetic_seed=1 rename=1");
    }
    h
}

fn receipt(app: &Headless, result: &Value, weights: [u64; 3], cents: [u64; 3]) {
    assert_eq!(result["inputs"], inputs(weights));
    assert_eq!(result["amounts"], json!(cents));
    assert_eq!(cents.iter().sum::<u64>(), 30000);
    let texts = app.screen().texts();
    assert!(texts.contains(&"旅行费用分摊"));
    for (name, amount) in NAMES.into_iter().zip(cents) {
        assert!(texts.contains(&format!("{name} {}.{:02}", amount / 100, amount % 100).as_str()));
    }
}

fn drag(
    app: &mut Headless,
    shared: &Arc<Mutex<ViewHost>>,
    db: &Connection,
    event: &str,
    member: &str,
    dx: f32,
    expected: ([u64; 3], [u64; 3]),
) {
    let before = count(db, "draft_audit");
    let calls = shared.lock().unwrap().calls.len();
    let answers = app.host().calls_answered();
    let graph = format!("label:{member} graph");
    let bounds = format!("{:?}", app.screen().layout(&graph).unwrap().unwrap().bounds);
    app.drag(
        &format!("label:{member} weight"),
        Point::new(Points(dx), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    app.wait_for("Ready").unwrap();
    app.wait(Duration::from_millis(250)).unwrap();
    let state = shared.lock().unwrap();
    assert_eq!(state.calls.len(), calls + 1);
    assert_eq!(app.host().calls_answered(), answers + 1);
    assert_eq!(app.host().calls_in_flight(), 0);
    let (method, result) = &state.calls[calls];
    assert_eq!(method, UPDATE);
    receipt(app, result, expected.0, expected.1);
    assert_eq!(draft(db).unwrap().1, result["inputs"]);
    assert_eq!(count(db, "draft_audit"), before + 1);
    let after = format!("{:?}", app.screen().layout(&graph).unwrap().unwrap().bounds);
    assert_ne!(bounds, after);
    println!(
        "DRAG event={event} method={method} callback_delta=1 draft_delta=1 writes={before}->{} graph={bounds}->{after} receipt={result}",
        before + 1
    );
}

pub(super) fn exercise(
    installation: &Path,
    mode: &str,
    app: &mut Headless,
    shared: &Arc<Mutex<ViewHost>>,
) {
    let db = db(installation);
    let (writes, expected_draft, weights, cents) = match mode {
        "n03-a-edit" => (2, Some(TITLE_A), DEFAULT, DEFAULT_CENTS),
        "n03-b-edit" => (0, None, DEFAULT, DEFAULT_CENTS),
        "n03-a-reopen" => (3, Some(TITLE_A), SAME, SAME_CENTS),
        "n03-b-reopen" => (3, Some(TITLE_B), DIFFERENT, DIFFERENT_CENTS),
        _ => panic!("unknown N03 mode"),
    };
    let initial_draft = expected_draft.map(|title| (title.into(), inputs(weights)));
    let count_after_open = count(&db, "draft_audit");
    assert_eq!(count_after_open, writes);
    assert_eq!(draft(&db), initial_draft);
    assert_eq!(count(&db, "activations"), 1);
    {
        let state = shared.lock().unwrap();
        assert_eq!(state.calls.len(), 1);
        assert_eq!(app.host().calls_answered(), 1);
        assert_eq!(app.host().calls_in_flight(), 0);
        let (method, result) = &state.calls[0];
        assert_eq!(method, OPEN);
        receipt(app, result, weights, cents);
        println!(
            "OPEN mode={mode} method={method} callbacks=1 draft_delta=0 writes={writes} local_title={expected_draft:?} page_title=旅行费用分摊 receipt={result}"
        );
    }

    if mode.ends_with("-edit") {
        drag(app, shared, &db, mode, NAMES[0], -30., (SAME, SAME_CENTS));
    }
    if mode == "n03-b-edit" {
        let mut state = shared.lock().unwrap();
        assert_eq!(draft(&db), Some(("synthetic".into(), inputs(SAME))));
        let w = issue(&mut state.h, "rename", "draft.write");
        state
            .h
            .execute(|s| s.rename_draft(&w, APP, TITLE_B))
            .unwrap();
        assert_eq!(draft(&db), Some((TITLE_B.into(), inputs(SAME))));
        assert_eq!(count(&db, "draft_audit"), 2);
        println!("RENAME mode={mode} synthetic_seed=0 rename=1");
        drop(state);
        drag(
            app,
            shared,
            &db,
            "n03-b-different",
            NAMES[2],
            30.,
            (DIFFERENT, DIFFERENT_CENTS),
        );
    }

    let (title, final_weights) = if mode.starts_with("n03-a-") {
        (TITLE_A, SAME)
    } else {
        (TITLE_B, DIFFERENT)
    };
    let mut state = shared.lock().unwrap();
    let ViewHost { h, read, .. } = &mut *state;
    let stored = h.execute(|s| s.open_draft(read, APP)).unwrap().unwrap();
    assert_eq!(stored.0, title);
    assert_eq!(
        serde_json::from_str::<Value>(&stored.2).unwrap(),
        inputs(final_weights)
    );
    assert_eq!(draft(&db), Some((title.into(), inputs(final_weights))));
    let audit: Vec<(String, String, String)> = db
        .prepare("SELECT kind,title,inputs FROM draft_audit ORDER BY rowid")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(audit.len(), 3);
    assert_eq!(
        audit.iter().map(|row| row.0.as_str()).collect::<Vec<_>>(),
        ["insert", "update", "update"]
    );
    println!(
        "DURABLE mode={mode} title={title:?} grants={} audit={audit:?}",
        count(&db, "authority_grants")
    );
}
