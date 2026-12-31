"""Connect the diagnostic only in the temporary N06 fixture."""
from pathlib import Path
import sys


def replace(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


def runner(source):
    start = source.index('here=$(cd ')
    end = source.index("trap 'exit 1'", start)
    source = source[:start] + 'here=$1\nroot=$2\njob=$3\nmkdir -m 700 "$job"\n' + source[end:]
    edits = (
        ('8659e6fff8e5^{commit}', 'e8cb8d264e92^{commit}'),
        ('"$here/"{run.sh,n06.rs,wire.py}', '"$here/"{run.sh,hot.rs,wire.py}'),
        ('python3 -B "$here/wire.py" "$job/$native/tests"',
         'python3 -B "$root/personal/evidence/task-2fd895179ede/wire.py" "$job/$native/tests"\n'
         '/usr/bin/sandbox-exec -p "$sandbox" python3 -B "$here/wire.py" "$job/$native/tests"'),
        ('content revoked-next version expanded revoked-both;',
         'hot-candidate hot-current content revoked-next version expanded revoked-both;'),
        ('= 10\n', '= 14\n'),
    )
    for old, new in edits:
        source = replace(source, old, new)
    return source


if sys.argv[1] == "runner":
    sys.stdout.write(runner(sys.stdin.read()))
else:
    fixture = Path(sys.argv[1]) / "offline_model/n06.rs"
    source = replace(fixture.read_text(), "use super::*;", 'use super::*;\n\n#[path = "hot.rs"]\nmod hot;')
    source = replace(source,
                     '    let saved = retention::exercise(&mut page, &shared, 30.);',
                     '''    if case.starts_with("hot-") {
        hot::observe(d, case, &db, &t, &signer, old, next, &mut page, &shared);
        cycles::stop(page); // Only the fixture tears down after all measurements.
        return;
    }
    let saved = retention::exercise(&mut page, &shared, 30.);''')
    source = replace(source, '    match phase {', '''    if phase == "reopen" && case.starts_with("hot-") {
        hot::reopen(&d, &case);
        return;
    }
    match phase {''')
    fixture.write_text(source)
    (fixture.parent / "hot.rs").write_bytes(Path(__file__).with_name("hot.rs").read_bytes())
