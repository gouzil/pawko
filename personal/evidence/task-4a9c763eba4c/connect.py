"""Inject the voice probe in the throwaway, pinned integration test only."""
from pathlib import Path
import sys

source = Path(sys.argv[1]).read_text()
fixture = source.split("mod tests {", 1)[1].split("    use super::*;", 1)[1].split("    #[test]", 1)[0]
fixture = fixture.split("    fn result_digest(")[0].replace("        process::{Command as ProcessCommand, Stdio},", "")
# Bind the test fixture to the same synthetic actor and device as ExclusiveHost.
fixture = fixture.replace('"synthetic-user"', '"alice"').replace('"synthetic-mac"', '"isolated"')
assert "impl Journal for FileJournal" in fixture
Path("tests/fixture.inc").write_text(fixture)

test = Path("tests/resource_limit.rs")
code = test.read_text()


def inject(needle, value):
    global code
    assert code.count(needle) == 1, needle
    code = code.replace(needle, value)

# The two markers reuse the admitted update channel. They have no write path.
inject('if let Some(held) = &held {', '''if let Some(held) = &held {
                    if call.is_post() && matches!(call.data().as_str(), Some("spin" | "alive")) {
                        overlap::marker(call.data());
                        return;
                    }''')
inject('let mut cfg = EngineConfig::new(bundle(&instrumented, &caps));', """
    let instrumented = if restart {
        let spin = "if (i === 1) { for (;;) {} }";
        assert_eq!(instrumented.matches(spin).count(), 1);
        instrumented.replacen(spin, "if (i === 2) { host.post('pawko.split.update', 'alive'); return; }
            if (i === 1) { for (;;) { host.post('pawko.split.update', 'spin'); for (let n=0;n<10000;n++) {} } }", 1)
    } else { instrumented };
    if restart {
        println!("INJECTION modified_page_hash={} method=host.post writes=none",digest(instrumented.as_bytes()));
    }
    let mut cfg = EngineConfig::new(bundle(&instrumented, &caps));""")
inject('let mut limited = Headless::start(cfg).unwrap();','''if restart {
        cfg.limits.call_budget = overlap::budget();
    }
    let mut probe = restart.then(|| overlap::Probe::start(&state, &first_task, &trust));
    let mut limited = Headless::start(cfg).unwrap();''')
inject('let result = limited.drag(', 'let mut gesture = || limited.drag(')
inject('if mode == "exit" || restart {\n            assert!(started.elapsed()', '''let result = match &mut probe {
            Some(p) => p.overlap(&state, gesture),
            None => gesture(),
        };
        if mode == "exit" || restart {
            assert!(started.elapsed()''')
inject('if restart {\n        restart_finish(', '''if restart {
        overlap::returned(&mut limited, &bad_sender, &held, &install, &error);
        probe.as_mut().unwrap().before_exit(&state);
        restart_finish(
            probe.unwrap(),''')
inject('fn restart_finish(\n', 'fn restart_finish(\n    mut probe: overlap::Probe,\n')
inject('run_task(&mut g.h, &first_task, "checklist-first", trust);',
       'run_task_again(&mut g.h, &first_task, trust);')
inject("CREATE TABLE n07_audit (id INTEGER PRIMARY KEY);", """CREATE TABLE n07_audit (id INTEGER PRIMARY KEY);
        CREATE TABLE n07_by_app(app TEXT);
        CREATE TRIGGER n07_by_app_update AFTER UPDATE ON drafts BEGIN INSERT INTO n07_by_app VALUES (NEW.app); END;""")
inject('assert_eq!(result.is_err(), failed);','''assert_eq!(result.is_err(), failed);
        println!("HOST explicit_revoke=true failure_injected={failed} result={result:?}");''')
inject('drop(limited);\n    assert!(sender.lock()', '''drop(limited);
    println!("HOST explicit_drop=true");
    assert!(sender.lock()''')
inject('assert!(result.is_err() || result.unwrap().is_err());','''if failed {
                assert!(result.is_err());
            } else {
                let denial = result.unwrap().unwrap_err();
                println!("INNER denial={denial:?}");
            }
            println!("FENCE request={} denied=true host_blocked={failed}", if request == call.data() {"actual"} else {"queued"});
''')
inject('    drop(healthy);\n    let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();','''    probe.after(&state, failed);
    drop(healthy);
    let db = rusqlite::Connection::open(install.join("state.sqlite")).unwrap();''')
inject('assert!(g.h.execute(|_| Ok(())).is_err());\n        } else {\n            let Shared { h, good, .. }', """assert!(g.h.execute(|_| Ok(())).is_err());
            let blocked = conversation::open(&mut g.h, &first_task.read, TASK_APP, "checklist-first").unwrap_err();
            println!("CHECKLIST owner_read_denied={blocked:?}");
        } else {
            let Shared { h, good, .. }""")
inject("    let mut queued = held.lock().unwrap()[0].data().clone();", """    assert_eq!(held.lock().unwrap().len(),1);
    let mut queued = held.lock().unwrap()[0].data().clone();""")
inject("    assert_eq!(writes, if failed { 0 } else { 1 });", """    assert_eq!(writes, if failed { 0 } else { 1 });
    let pages: Vec<String> = db.prepare("SELECT app FROM n07_by_app ORDER BY rowid").unwrap()
        .query_map([],|r|r.get(0)).unwrap().collect::<Result<_,_>>().unwrap();
    assert_eq!(pages, if failed { Vec::<String>::new() } else { vec![GOOD.to_owned()] });
    println!("WRITES affected=0 healthy={writes} apps={pages:?} claimed_once=true input_equal=true");""")
test.write_text(code + "\nmod overlap;\n")
