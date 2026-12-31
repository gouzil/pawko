"""Extend the fixed protected revision fixture with the trusted management panel."""
from pathlib import Path
import shutil
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


if sys.argv[1] == "runner":
    source = edit(sys.stdin.read(), 'probe=$3\nset -- "$1"', 'probe=$3\nremoval=$4\nset -- "$1"')
    source = edit(source, 'bcdb66c90283^{commit}', 'cf56c9adb10e^{commit}')
    source = edit(source, 'personal/shared personal/trust', 'personal/shared personal/trust personal/nsh_split_fixture')
    marker = 'python3 -B "$probe/wire.py" "$tests" "$root"'
    source = edit(source, marker, marker + '''
if [[ "$PAWKO_REMOVAL_MODE" == check ]]; then
    for path in personal/shared/src/{app_lifecycle,exclusive}.rs personal/nsh_split_fixture/app_management.rs; do
        cp "$root/$path" "$out/$path"
    done
fi
python3 -B "$removal/wire.py" "$tests" "$out"
shasum -a 256 "$removal/"{run.sh,wire.py,protected_removal.rs,scenario.rs.txt} "$out/personal/shared/src/"{app_lifecycle,exclusive}.rs "$out/personal/nsh_split_fixture/"{app_management.rs,management_view.js}
''')
    source = edit(source, 'for target in old current; do', 'for target in "$PAWKO_REMOVAL_MODE"; do')
    source = edit(source, 'grep -F "REVISION_HOT_DONE target=$target " "$log"', 'grep -F "PROTECTED_REMOVAL_DONE mode=$target " "$log"')
    sys.stdout.write(edit(source, 'REVISION_HOT_OFFLINE_NO_JAVA_OK', 'PROTECTED_REMOVAL_OFFLINE_NO_JAVA_OK'))
else:
    tests, out = map(Path, sys.argv[1:])
    probe = Path(__file__).parent
    install = tests / "install.rs"
    source = install.read_text()
    start = source.index('    let target = env::var("PAWKO_REVOCATION_TARGET")')
    end = source.index('\n}', start)
    source = source[:start] + (probe / 'scenario.rs.txt').read_text().rstrip() + source[end:]
    install.write_text(source)
    page = tests / "n02.rs"
    source = edit(page.read_text(), '#[path = "revision.rs"]\nmod revision;',
                  '#[path = "protected_removal.rs"]\nmod removal;')
    start = source.index('    if mode == "v2-denied"')
    end = source.index('    let o = issue', start)
    source = source[:start] + '''    if mode.starts_with("p09-") && !matches!(mode, "p09-remove" | "p09-reopen" | "p09-final") {
        removal::manage_only(mode, &ctx, h, &t, &db);
        return;
    }
''' + source[end:]
    start = source.index('    if matches!(mode, "v2-hot"')
    end = source.index('    let fixed_zero', start)
    source = source[:start] + '''    if mode.starts_with("p09-") {
        removal::with_page(mode, &ctx, &t, &db, &mut app, &calls, &state);
        return;
    }
''' + source[end:]
    page.write_text(source)
    harness = tests / "activation_transaction.rs"
    source = edit(harness.read_text(), '        "n01-reopen" | "v2-hot" | "v2-reopen" | "v2-denied" => n02::page(mode),',
                  '        "n01-reopen" => n02::page(mode),\n        mode if mode.starts_with("p09-") => n02::page(mode),')
    harness.write_text(source)
    shutil.copyfile(probe / 'protected_removal.rs', tests / 'protected_removal.rs')
    manager = (out / 'personal/nsh_split_fixture/app_management.rs').read_text()
    (tests / 'app_management.rs').write_text(edit(manager, 'Err(error) => call.reject(error),',
        'Err(error) => { eprintln!("P09_MANAGER_DENIED method={method} error={error:?}"); call.reject(error); },'))
    shutil.copyfile(out / 'personal/nsh_split_fixture/management_view.js', tests / 'management_view.js')
