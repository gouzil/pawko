"""Run the fixed disable controls and add retained-data removal cases."""
import sys


def replace(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)


source = replace(sys.stdin.read(), 'here=$(cd "$(dirname "$0")" && pwd -P)', 'here=$2\nset -- "$1"')
source = replace(source, 'shasum -a 256 "$here/run.sh"', 'shasum -a 256 "$here/"{run.sh,wire.py}')
source = replace(source, '"$fixture/native/tests/offline_model/app_lifecycle_case.rs"',
                 '"$fixture/native/tests/offline_model/"{app_lifecycle_case,app_uninstall_case}.rs')
source = replace(source, 'for kind in main write-failure revoked failed control; do setup "$out/$kind"; done',
                 'cases="main write-failure revoked failed control uninstall uninstall-failure reinstall-failure mismatch"\n'
                 'for kind in $cases; do setup "$out/$kind"; done')
marker = 'phase "$out/control" p09-check reopen-check'
source = replace(source, marker, marker + '''
phase "$out/uninstall" uninstall deny PAWKO_APP_REMOVAL=remove
phase "$out/uninstall" reinstall reopen PAWKO_APP_REMOVAL=install
phase "$out/uninstall" reinstall-reopen reopen-check
phase "$out/uninstall-failure" uninstall-failure deny PAWKO_APP_REMOVAL=remove-failure
phase "$out/reinstall-failure" remove-before-write-failure deny PAWKO_APP_REMOVAL=remove
phase "$out/reinstall-failure" reinstall-failure reopen PAWKO_APP_REMOVAL=install-failure
phase "$out/mismatch" remove-before-mismatch deny PAWKO_APP_REMOVAL=remove
phase "$out/mismatch" wrong-package reopen PAWKO_APP_REMOVAL=wrong-package
''')
source = replace(source, 'for kind in main write-failure revoked failed control; do\n', 'for kind in $cases; do\n')
sys.stdout.write(replace(source, 'APP_LIFECYCLE_OFFLINE_NO_JAVA_OK', 'APP_UNINSTALL_OFFLINE_NO_JAVA_OK'))
