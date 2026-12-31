"""Add a hot-revocation case to the existing protected first-launch runner."""
from pathlib import Path
import shutil
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


if sys.argv[1] == 'runner':
    source = edit(sys.stdin.read(), 'here=$(cd "$(dirname "$0")" && pwd -P)', 'here=$2\nprobe=$3\nset -- "$1"')
    source = edit(source, '62472a113b83^{commit}', '6df8af326e0f^{commit}')
    marker = 'python3 -B "$here/wire.py" "$tests"'
    print(edit(source, marker, marker + '''
for file in exclusive.rs page.rs recovery.rs; do
    cp "$root/personal/shared/src/$file" "$out/personal/shared/src/$file"
done
python3 -B "$probe/n01-wire.py" "$tests" "$root"
shasum -a 256 "$out/personal/shared/src/"{exclusive,page,recovery}.rs "$root/personal/nsh_split_fixture/view_revocation.rs"
'''), end='')
else:
    tests = Path(sys.argv[1])
    root = Path(sys.argv[2])
    harness = tests / 'activation_transaction.rs'
    source = edit(harness.read_text(), '        "n01-reopen" => n02::page(mode),',
                  '        "n01-reopen" | "n01-hot" | "n01-hot-denied" => n02::page(mode),')
    harness.write_text(source)
    install = tests / 'install.rs'
    source = edit(install.read_text(), 'Ok("n02-base" | "n01-reopen")',
                  'Ok("n02-base" | "n01-reopen" | "n01-hot" | "n01-hot-denied")')
    marker = '    race::verify(&sc, &db, &public_dir.join("v1.nshpkg"));'
    source = edit(source, marker, marker + '''
    let mut store = open_store(&sc.install.join("trust"), StoreAccess::Existing).unwrap();
    store.add_root(public.clone());
    let package = fs::read(public_dir.join("v1.nshpkg")).unwrap();
    let verified = store.verify(&package, "").unwrap();
    let list = nsh_package::revoke(&root, 2, &[], &[verified.sha256]);
    fs::write(public_dir.join("hot-revocations.json"), list.to_json()).unwrap();
    let before = count(&db, "draft_audit");
    live::phase("n01-hot", &sc, "N01_HOT_STOPPED");
    live::phase("n01-hot-denied", &sc, "N01_HOT_REOPEN_DENIED");
    assert_eq!(count(&db, "draft_audit"), before);
    assert_eq!(count(&db, "activations"), 1);
    assert_eq!(count(&db, "startup_attempts"), 3);
''')
    install.write_text(source)
    page = tests / 'n02.rs'
    source = edit(page.read_text(), 'use super::*;', '''use super::*;
#[path = "view_revocation.rs"]
mod view_revocation;''')
    source = edit(source, 'matches!(mode, "n02-base" | "n01-reopen")',
                  'matches!(mode, "n02-base" | "n01-reopen" | "n01-hot" | "n01-hot-denied")')
    marker = '    let prepared = h.begin_start_experimental'
    start = source.index(marker)
    source = source[:start] + '''    if mode == "n01-hot-denied" {
        let err = h.reopen_experimental(&o, APP, digest, &t, &ctx.head).unwrap_err();
        assert!(err.starts_with("revoked: package "), "{err}");
        h.recover().unwrap();
        let o = issue(&mut h, "version.open", PAGE, task);
        let st = issue(&mut h, "version.start", PAGE, task);
        assert_eq!(h.begin_start_experimental(&st, &o, APP, digest, mode, &t, &ctx.head).err().unwrap(), err);
        assert_eq!((draft(&db), writes(&db)), (initial, initial_writes));
        println!("N01_HOT_REOPEN_DENIED pid={} error={err:?} starts=0 writes=0", std::process::id());
        return;
    }
''' + source[start:]
    marker = '    let fixed_zero = (!baseline()).then_some(0);'
    source = edit(source, marker, Path(__file__).with_name('n01-observe.rs').read_text() + '\n' + marker)
    page.write_text(source)
    shutil.copyfile(root / 'personal/nsh_split_fixture/view_revocation.rs', tests / 'view_revocation.rs')
