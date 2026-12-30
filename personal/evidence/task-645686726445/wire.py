"""Use the fixed protected first-launch fixture and its original upgrade steps."""
from pathlib import Path
import shutil
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


if sys.argv[1] == "runner":
    source = edit(sys.stdin.read(), 'here=$(cd "$(dirname "$0")" && pwd -P)', 'here=$2\nprobe=$3\nset -- "$1"')
    source = edit(source, '62472a113b83^{commit}', 'bcdb66c90283^{commit}')
    source = edit(source, 'PAWKO_LIVE_GENERATOR="$here/replay.py"', 'PAWKO_LIVE_GENERATOR="$probe/replay.py"')
    source = edit(source, 'wire.py,observed/model-create.json}', 'wire.py,observed/model-create.json,observed/model-revision.json}')
    marker = 'python3 -B "$here/wire.py" "$tests"'
    source = edit(source, marker, marker + '''
python3 -B "$probe/wire.py" "$tests" "$root"
shasum -a 256 "$probe/"{run.sh,wire.py,replay.py,revision.rs,upgrade.rs} "$out/$first/observed/model-revision.json" "$out/personal/shared/src/"{exclusive,page,recovery}.rs
''')
    start = source.index('python3 -B "$out/monitor.py" "$out/live.log"')
    end = source.index('/usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" cargo tree', start)
    source = source[:start] + '''for target in old current; do
    export PAWKO_ACT_JOB="$out/activation-$target" PAWKO_REVOCATION_TARGET="$target"
    log="$out/$target.log"
    python3 -B "$out/monitor.py" "$log" "$out/images" "$target" -- \\
        "$exe" --exact activation_transaction --nocapture || { cat "$log"; exit 1; }
    cat "$log"
    grep -F "REVISION_HOT_DONE target=$target " "$log"
    for version in 1 2; do
        /usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" "$assets/nsh/bin/nsh" verify \\
            "$PAWKO_ACT_JOB/public/v$version.nshpkg" --offline --root "$PAWKO_ACT_JOB/public/root.pub"
    done
done
''' + source[end:]
    sys.stdout.write(edit(source, 'FIRST_RECOVERY_OFFLINE_NO_JAVA_OK', 'REVISION_HOT_OFFLINE_NO_JAVA_OK'))
else:
    tests = Path(sys.argv[1])
    root = Path(sys.argv[2])
    probe = Path(__file__).parent
    harness = tests / 'activation_transaction.rs'
    source = edit(harness.read_text(), '        "n01-reopen" => n02::page(mode),',
                  '        "n01-reopen" | "v2-hot" | "v2-reopen" | "v2-denied" => n02::page(mode),')
    harness.write_text(source)
    install = tests / 'install.rs'
    marker = '    race::verify(&sc, &db, &public_dir.join("v1.nshpkg"));'
    install.write_text(edit(install.read_text(), marker, marker + '\n' + (probe / 'upgrade.rs').read_text().rstrip()))
    page = tests / 'n02.rs'
    source = edit(page.read_text(), 'use super::*;', '''use super::*;
#[path = "revision.rs"]
mod revision;''')
    marker = '    let o = issue(&mut h, "version.open", PAGE, task);'
    source = edit(source, marker, '''    if mode == "v2-denied" {
        revision::denied(&ctx, &mut h, &t, &db, initial, initial_writes);
        return;
    }
''' + marker)
    marker = '    let fixed_zero = (!baseline()).then_some(0);'
    source = edit(source, marker, '''    if matches!(mode, "v2-hot" | "v2-reopen") {
        revision::observe(mode, &ctx, &t, &db, &mut app, &calls, &state, &verified.sha256);
        return;
    }
''' + marker)
    page.write_text(source)
    shutil.copyfile(probe / 'revision.rs', tests / 'revision.rs')
    shutil.copyfile(root / 'personal/nsh_split_fixture/view_revocation.rs', tests / 'view_revocation.rs')
