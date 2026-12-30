"""Reuse the pinned Headless fixtures with the current owner code."""
from pathlib import Path
import shutil
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


def runner(source):
    source = edit(source, 'e8cb8d264e92^{commit}', '6df8af326e0f^{commit}')
    marker = 'manifest="$job/$native/Cargo.toml"'
    return edit(source, marker, '''
for file in app_lifecycle.rs exclusive.rs lib.rs page.rs recovery.rs; do
    cp "$root/personal/shared/src/$file" "$job/personal/shared/src/$file"
done
python3 -B "$4/wire.py" "$job/$native/tests" "$root"
shasum -a 256 "$job/personal/shared/src/"{app_lifecycle,exclusive,lib,page,recovery}.rs "$root/personal/nsh_split_fixture/view_revocation.rs"
''' + marker)


def status_surface(path):
    source = edit(path.read_text(), 'pub(super) fn show(lines: &[&str]) {', '''pub(super) fn show(lines: &[&str]) {
    let _ = status_screen(lines);
}

pub(super) fn status_screen(lines: &[&str]) -> Headless {''')
    source = edit(source, 'println!("NOTICE {}", screen.screen().texts().join(" | "));',
                  'println!("NOTICE {}", screen.screen().texts().join(" | "));\n    screen')
    path.write_text(source)


if sys.argv[1] == "runner":
    sys.stdout.write(runner(sys.stdin.read()))
else:
    tests = Path(sys.argv[1])
    root = Path(sys.argv[2])
    fixture = tests / 'offline_model/n06.rs'
    source = fixture.read_text()
    source = edit(source, '        cycles::stop(page); // Only the fixture tears down after all measurements.',
                  '        if case == "hot-candidate" { cycles::stop(page); }')
    fixture.write_text(source)
    status_surface(tests / 'offline_model/retention.rs')
    diagnostic = tests / 'offline_model/hot.rs'
    source = diagnostic.read_text()
    start = source.index('    let mut store = verify_store(t);')
    end = source.index('\n}\n\npub(super) fn reopen', start)
    source = source[:start] + Path(__file__).with_name('observe.rs').read_text().rstrip() + source[end:]
    source = source.replace('    // No live receiver exists. Exercise only N06\'s existing signed-store writer.\n', '')
    diagnostic.write_text('#[path = "view_revocation.rs"]\nmod view_revocation;\n' + source)
    shutil.copyfile(root / 'personal/nsh_split_fixture/view_revocation.rs', diagnostic.parent / 'view_revocation.rs')
