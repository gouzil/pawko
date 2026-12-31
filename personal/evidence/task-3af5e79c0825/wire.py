"""Exercise real drag input on the retired view without adding a subscription."""
from pathlib import Path
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


here = Path(__file__).parent

if sys.argv[1] == "runner":
    source = edit(sys.stdin.read(), '03bfc8a2ebe3^{commit}', '299549fa326c^{commit}')
    start = source.index('if [[ "$PAWKO_CHAIN_MODE" == check ]]; then')
    end = source.index('\nfi', start) + len('\nfi')
    source = source[:start] + source[end:]
    marker = 'python3 -B "$here/wire.py" tests "$out/source/$fixture/native/tests/offline_model"'
    source = edit(source, marker, marker + '''
python3 -B "$PAWKO_OLD_GESTURE_FIXTURE/wire.py" tests "$out/source/$fixture/native/tests/offline_model"
shasum -a 256 "$PAWKO_OLD_GESTURE_FIXTURE/"{run.sh,wire.py,old_gesture.rs.txt}
''')
    start = source.index('phase "$out/chain" deny-stop-remove')
    end = source.index('\nfor build in 1 2; do', start)
    source = source[:start] + 'phase "$out/chain" old-gesture deny PAWKO_APP_REMOVAL=old-gesture' + source[end:]
    sys.stdout.write(edit(source, 'P09_CHAIN_OFFLINE_NO_JAVA_OK', 'P09_OLD_GESTURE_OFFLINE_NO_JAVA_OK'))
else:
    tests = Path(sys.argv[2])
    retention = tests / "retention.rs"
    marker = '    let held = Arc::new(Mutex::new(None));'
    retention.write_text(edit(retention.read_text(), marker, '''
    #[cfg(feature = "app-lifecycle")]
    if env::var("PAWKO_APP_REMOVAL").as_deref() == Ok("old-gesture") {
        app_uninstall_case::old_gesture(d, page, shared, t, old);
        return;
    }
''' + marker))
    removal = tests / "app_uninstall_case.rs"
    removal.write_text(removal.read_text() + '\n' + (here / "old_gesture.rs.txt").read_text())
