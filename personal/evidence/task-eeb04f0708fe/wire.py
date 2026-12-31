"""Add the denied successor probe to the original locked test host."""
from pathlib import Path
import shutil
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


if sys.argv[1] == "runner":
    source = edit(sys.stdin.read(), 'probe=$3\nset -- "$1"', 'probe=$3\nsuccessor=$4\nset -- "$1"')
    source = edit(source, 'bcdb66c90283^{commit}', '7f64e0f65e78^{commit}')
    source = edit(source, 'for target in old current; do', 'for target in current; do')
    source = edit(source, 'for version in 1 2; do', 'for version in 1 2 3; do')
    marker = 'python3 -B "$probe/wire.py" "$tests" "$root"'
    source = edit(source, marker, marker + '''
python3 -B "$successor/wire.py" "$tests"
shasum -a 256 "$successor/"{run.sh,wire.py,successor.rs}
''')
    sys.stdout.write(edit(source, 'REVISION_HOT_OFFLINE_NO_JAVA_OK', 'SUCCESSOR_OFFLINE_NO_JAVA_OK'))
else:
    tests = Path(sys.argv[1])
    probe = Path(__file__).parent
    install = tests / 'install.rs'
    source = edit(install.read_text(), 'use super::*;', 'use super::*;\n#[path = "successor.rs"]\nmod successor;')
    marker = '    println!("REVISION_HOT_DONE target={target} current_build=2 activations=2 head_unchanged=true total_writes={}", count(&db, "draft_audit"));'
    source = edit(source, marker, marker + '\n    successor::run(&sc, &release, &cert, &root.public());')
    marker = '    if mode == "install-init" {'
    source = edit(source, marker, '''    if mode.starts_with("install-successor-") {
        successor::child(mode, &job, &install, &head, &root);
        return;
    }
''' + marker)
    source = edit(source, '    let previous = head.pointer().unwrap();\n    let stored =', '''    let previous = head.pointer().unwrap();
    let base_build = if app_request == successor::REQUEST { 2 } else { 1 };
    let stored =''')
    source = edit(source, '            assert_eq!(previous.0, 3);\n            let request = revision(&hash(base));', '''            assert_eq!(previous.0, 3 * base_build);
            let request = if base_build == 2 { successor::request(base) } else { revision(&hash(base)) };''')
    source = edit(source, '"base":{"build":1,"sha256":hash(base)}', '"base":{"build":base_build,"sha256":hash(base)}')
    source = edit(source, '"base_build":base.map(|_| 1)', '"base_build":base.map(|_| base_build)')
    install.write_text(source)
    upgrade = tests.parents[2] / 'task-e96c89e9d370/upgrade.rs'
    upgrade.write_text(edit(upgrade.read_text(), 'if request != NEXT || self.pointer()? != prior {',
                            'if (request != NEXT && request != "recover-after-revoke") || self.pointer()? != prior {'))
    shutil.copyfile(probe / 'successor.rs', tests / 'successor.rs')
