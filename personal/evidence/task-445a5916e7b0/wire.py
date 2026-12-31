"""Run the normal policy-denial, stop and retained-data removal on one signed installation."""
from pathlib import Path
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


here = Path(__file__).parent
mode = sys.argv[1]

if mode == "runner":
    source = edit(sys.stdin.read(), 'here=$(cd "$(dirname "$0")" && pwd -P)\ncd "$(git -C "$here" rev-parse --show-toplevel)"',
                  'here=$PAWKO_CHAIN_FIXTURE\ncd "$2"\nset -- "$1"')
    source = edit(source, 'manifest="$fixture/native/Cargo.toml"', '''
pinned=$(git rev-parse 03bfc8a2ebe3^{commit})
mkdir "$out/source"
git archive "$pinned" personal/{policy.rs,split.rs,shared,trust,nsh_split_fixture} "$fixture/native" \
    | tar -xf - -C "$out/source"
if [[ "$PAWKO_CHAIN_MODE" == check ]]; then
    cp personal/nsh_split_fixture/{app_management.rs,management_view.js} "$out/source/personal/nsh_split_fixture/"
fi
echo "pinned=$pinned mode=$PAWKO_CHAIN_MODE"
shasum -a 256 "$out/source/personal/nsh_split_fixture/"{app_management.rs,management_view.js} "$here/"{wire.py,stop_and_remove.rs.txt}
python3 -B "$here/wire.py" tests "$out/source/$fixture/native/tests/offline_model"
manifest="$out/source/$fixture/native/Cargo.toml"
''')
    source = edit(source, '    | sed \'1d;/^PY$/,$d\' > "$out/monitor.py"',
                  '    | sed \'1d;/^PY$/,$d\' | python3 -B "$here/wire.py" monitor > "$out/monitor.py"')
    source = edit(source, '(deny network* (remote ip))\n(deny process-exec (require-not',
                  '(deny network*)\n(deny process-exec (require-not')
    start = source.index("for kind in main write-failure")
    end = source.index('file "$exe"', start)
    source = source[:start] + '''setup "$out/chain"
phase "$out/chain" deny-stop-remove deny PAWKO_APP_REMOVAL=remove
phase "$out/chain" reinstall-gesture reopen PAWKO_APP_REMOVAL=install
phase "$out/chain" final-reopen reopen-check
python3 -B "$here/wire.py" audit "$out/chain"
for build in 1 2; do
    /usr/bin/sandbox-exec -p "$policy" "$assets/nsh/bin/nsh" verify \
        "$out/chain/v$build.nshpkg" --offline --root "$out/chain/root.pub"
done
''' + source[end:]
    sys.stdout.write(edit(source, 'APP_LIFECYCLE_OFFLINE_NO_JAVA_OK', 'P09_CHAIN_OFFLINE_NO_JAVA_OK'))
elif mode == "monitor":
    source = edit(sys.stdin.read(), 'seen = set()', 'seen = set()\nsocket_samples = 0\nsockets = set()')
    marker = '            for line in scan.stdout.splitlines():'
    source = edit(source, marker, '''            if label != "build":
                net = subprocess.run(
                    ["/usr/sbin/lsof", "-a", "-nP", "-i", "-Fn", "-p", str(pid)],
                    text=True, capture_output=True,
                )
                if net.returncode not in (0, 1) or net.stderr:
                    raise RuntimeError(f"socket sampling failed: {net.stderr}")
                socket_samples += 1
                sockets.update(line[1:] for line in net.stdout.splitlines() if line.startswith("n"))
''' + marker)
    sys.stdout.write(edit(source, 'sys.exit(code)', '''if label != "build":
    print(f"APPLY_SOCKET_SAMPLE phase={label} samples={socket_samples} endpoints={sorted(sockets)}")
    assert socket_samples > 0 and not sockets
sys.exit(code)'''))
elif mode == "tests":
    tests = Path(sys.argv[2])
    path = tests / "app_uninstall_case.rs"
    source = path.read_text()
    start = source.index('    manager.press(PREVIEW_REMOVAL).unwrap();')
    end = source.index('\n}\n\npub(crate) fn reinstall', start)
    source = source[:start] + (here / 'stop_and_remove.rs.txt').read_text().rstrip() + source[end:]
    source = edit(source, 'assert_eq!(removal(db), (1, false));', 'assert_eq!(removal(db), (2, false));')
    source = edit(source, 'assert_eq!(removal(&db), (1, true));', 'assert_eq!(removal(&db), (2, true));')
    source = edit(source, 'assert_eq!(count(&db, "SELECT generation FROM app_lifecycle"), 2);',
                  'assert_eq!(count(&db, "SELECT generation FROM app_lifecycle"), 3);')
    marker = '    status(&mut manager, REMOVED);\n    check_removed(&db, &trust);'
    source = edit(source, marker, marker + '''
    assert_eq!(count(&db, "SELECT count(*) FROM authority_grants WHERE action IN ('app.reinstall','draft.write','draft.read','split.calculate','version.start','version.open') AND resource='com.example.chat-split'"), 0);
    println!("CHAIN_REMOVAL_READ pid={} sqlite_inode={} registration=0 uninstall_receipt=2 inherited_grants=0", std::process::id(),
        std::os::unix::fs::MetadataExt::ino(&fs::metadata(d.join("state.sqlite")).unwrap()));
''')
    source = edit(source, '    status(&mut manager, REMOVED);\n    check_removed(&db, &trust);\n', '''    status(&mut manager, "应用已卸载 · 已移除当前安装 · 卸载回执 2 · 草稿和本地标题已保留");
    check_removed(&db, &trust);
''')
    path.write_text(source)
elif mode == "audit":
    import sqlite3

    job = Path(sys.argv[2])
    database = job / "state.sqlite"
    with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as db:
        assert db.execute("SELECT action FROM chain_registration ORDER BY rowid").fetchall() == [("delete",), ("insert",)]
        assert db.execute("SELECT generation,build,restored FROM app_removals").fetchall() == [(2, 1, 1)]
        assert db.execute("SELECT count(*) FROM activations").fetchone() == (1,)
        assert db.execute("SELECT count(*) FROM startup_attempts").fetchone() == (4,)
        assert db.execute("SELECT count(*) FROM write_audit").fetchone() == (2,)
        assert db.execute("SELECT generation,disabled FROM app_lifecycle").fetchall() == [(3, 0)]
        (build, package), = db.execute("SELECT build,package FROM current_versions")
        assert build == 1 and package == (job / "v1.nshpkg").read_bytes()
        (title, draft), = db.execute("SELECT title,inputs FROM drafts WHERE app='com.example.chat-split'")
        print(f"CHAIN_FINAL sqlite_inode={database.stat().st_ino} installed=1 build=1 activations=1 starts=4 registrations_deleted=1 registrations_inserted=1 uninstall_receipt=2 writesaudit=2 exact_package=true title={title!r} draft={draft}")
else:
    raise SystemExit(mode)
