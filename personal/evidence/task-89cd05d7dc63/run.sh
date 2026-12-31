#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$(git -C "$here" rev-parse --show-toplevel)"
[[ $# == 1 && "$1" == /private/tmp/* && ! -e "$1" && ! -L "$1" ]] ||
    { echo 'expected a fresh absolute /private/tmp output' >&2; exit 2; }
mkdir -m 700 "$1"
out=$(cd "$1" && pwd -P)
export PATH="/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export TMPDIR="$out" PYTHONDONTWRITEBYTECODE=1 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0
unset PAWKO_QUEUE_PHASE PAWKO_QUEUE_FIXTURE
assets=/tmp/pawko-nsh-v08-100
test "$(git -C "$assets/nsh-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85
probe=personal/evidence/task-d4c94dd59161/native/tests
shasum -a 256 "$here/run.sh" "$probe/offline_model.rs" "$probe/offline_model/retention.rs"
sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' personal/evidence/task-068da8869f93/run.sh \
    | sed '1d;/^PY$/,$d' > "$out/monitor.py"

old=personal/evidence/task-85badbc87ee3/run.sh
/usr/bin/python3 -B "$out/monitor.py" "$out/proof.log" "$out/images" replay -- \
    /bin/bash "$old" "$out/proof" || { cat "$out/proof.log"; exit 1; }
cat "$out/proof.log"
job="$out/proof/install"
exe=$(cat "$job/executable")
inode=$(/usr/bin/stat -f %i "$job/state.sqlite")
/usr/bin/python3 -B "$out/monitor.py" "$out/reopen-check.log" "$out/images" reopen-check -- \
    /usr/bin/env HOME=/nonexistent TMPDIR="$job" PATH=/usr/bin:/bin PAWKO_RETENTION_PHASE=reopen-check \
    PAWKO_REPLAY_DIR="$job" /usr/bin/sandbox-exec -f "$job/sandbox.sb" "$exe" \
    --ignored --exact signed_pages_without_model --nocapture || { cat "$out/reopen-check.log"; exit 1; }
test "$inode" = "$(/usr/bin/stat -f %i "$job/state.sqlite")"

policy='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|gradle|gradlew|kotlin|kotlinc)$"))'
for build in 1 2; do
    /usr/bin/sandbox-exec -p "$policy" "$assets/nsh/bin/nsh" verify \
        "$job/v$build.nshpkg" --offline --root "$job/root.pub"
done
nm "$exe" > "$out/symbols"
strings "$exe" > "$out/strings"
for file in "$out"/{images,symbols,strings} "$out/proof"/{artifacts,dependencies,process}.txt; do
    if LC_ALL=C grep -Eiq 'libjvm|libjli|JNI_OnLoad|JNI_CreateJavaVM|JNI_GetCreatedJavaVMs|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](java|javaw|javac|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$file"; then
        echo "Java runtime marker in $file" >&2
        exit 1
    fi
    echo "SCAN ${file#"$out/"} rows=$(wc -l < "$file") java_runtime_hits=0"
done
test -z "$(find "$out/proof/target" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"

/usr/bin/python3 -B - "$out" <<'PY'
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
import time

out = Path(sys.argv[1])
log = '\n'.join(p.read_text() for p in (out/'proof/deny.log', out/'proof/reopen.log', out/'reopen-check.log'))
pids = set(re.findall(r'^RE(?:VIEW|OPEN)_PID (\d+)', log, re.M))
assert len(pids) == 3, pids
observed = set(subprocess.check_output(['/bin/ps','-axo','pid='], text=True).split())
assert pids.isdisjoint(observed), pids & observed
assert log.count('test result: ok. 1 passed; 0 failed; 0 ignored;') == 3
for event in ('BEFORE_PREVIEW open=1 update=1 writes=1', 'user_decision=not_reached',
              'VIEW_CLOSED installed=1', 'late_writes=0', 'open=1 update=0 writes_delta=0'):
    assert event in log, event
store = out / 'proof/install'
not_before, not_after = map(int, re.search(r'^P09_CERT not_before=(\d+) not_after=(\d+)', log, re.M).groups())
assert not_before <= time.time() <= not_after
for build in (1, 2):
    assert not_before <= (store/f'v{build}.nshpkg').stat().st_mtime <= not_after
print(f"P09_CERT_WINDOW not_before={not_before} not_after={not_after} local_now_valid=1")
db = sqlite3.connect((store / 'state.sqlite').as_uri() + '?mode=ro', uri=True)
assert db.execute('SELECT build,outcome FROM startup_attempts ORDER BY rowid').fetchall() == [(1,'healthy')]*4
assert db.execute('SELECT count(*) FROM write_audit').fetchone() == (2,)
assert db.execute('SELECT build FROM activations').fetchall() == [(1,)]
assert db.execute('SELECT build,package FROM current_versions').fetchone() == (1, (store/'v1.nshpkg').read_bytes())
assert db.execute("SELECT status FROM requests WHERE request='network-preview'").fetchone() == ('pending',)
assert db.execute('SELECT count(*) FROM candidates WHERE build=2').fetchone() == (0,)
print(f"P09_BOUNDARY_OK processes={','.join(sorted(pids))} same_install=1 installed=1 healthy_starts=4 activations=1 candidate2=0 writes=2")
PY
