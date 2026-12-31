#!/bin/bash
# Isolated signed-page test. Both phases share only their new synthetic installation.
set -euo pipefail
[[ $# == 1 && "$1" == /private/tmp/* && ! -e "$1" ]] || { echo 'expected a fresh /private/tmp path' >&2; exit 2; }
mkdir -m 700 "$1"
job=$(cd "$1" && pwd -P)
cd "$(git rev-parse --show-toplevel)"
export PAWKO_REPLAY_TARGET="$job/target" PAWKO_REPLAY_SOURCE="$job/source"
export PAWKO_CARGO_HOME=${PAWKO_CARGO_HOME:-"$PWD/build/task-f77315418bd4-cargo"}
export CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$PAWKO_REPLAY_TARGET" CARGO_HOME="$PAWKO_CARGO_HOME"
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
unset PAWKO_BUILD_GUARD PAWKO_CROSS_PHASE PAWKO_CROSS_MODE PAWKO_FAILURE_RECOVER PAWKO_START_FAILURE PAWKO_CLEANUP_CYCLES
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
manifest=personal/evidence/task-d4c94dd59161/native/Cargo.toml
mkdir "$job/source"
for n in 1 2; do
    cp "build/task-d4c94dd59161-live3/output-$n/build/bundle.js" "$job/source/bundle-$n.js"
done
# The existing locked runner verifies both fixed digests, creates a private sandbox and runs phase one.
PAWKO_RETENTION_PHASE=deny personal/evidence/task-4fa6a0097dd9/run.sh "$job/install" > "$job/deny.log" 2>&1 &
runner=$!
while kill -0 "$runner" 2>/dev/null; do
    pid=$(awk '/^REVIEW_PID / {print $2}' "$job/deny.log" 2>/dev/null || true)
    if [[ "$pid" =~ ^[0-9]+$ ]]; then
        /usr/sbin/lsof -a -p "$pid" -d txt -Fn > "$job/process.txt" || true
        break
    fi
    sleep 0.2
done
wait "$runner"
exe=$(cat "$job/install/executable")
grep -F "$exe" "$job/process.txt" >/dev/null
env HOME=/nonexistent TMPDIR="$job/install" PATH=/usr/bin:/bin PAWKO_RETENTION_PHASE=reopen \
    PAWKO_REPLAY_DIR="$job/install" /usr/bin/sandbox-exec -f "$job/install/sandbox.sb" "$exe" \
    --ignored --exact signed_pages_without_model --nocapture > "$job/reopen.log" 2>&1
for phase in deny reopen; do
    grep -qF 'test result: ok. 1 passed; 0 failed; 0 ignored;' "$job/$phase.log"
done
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|gradle|gradlew|kotlinc|kotlin|jlink|jpackage)$"))'
/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked --manifest-path "$manifest" -e normal,build,dev --prefix none | sort -u > "$job/dependencies.txt"
{
    date -u
    rustc --version
    cargo --version
    uname -msr
    file "$exe"
    shasum -a 256 "$exe" "${manifest%/*}/Cargo.lock" "$job/source/"*.js "$job/install/"*.nshpkg
    otool -L "$exe"
} > "$job/artifacts.txt"
if grep -Ei '(^|/)(libjvm|java|javac|jar|gradle|gradlew|jni|jvm|kotlin|kotlinc|libjli)([._ -]|$)' \
    "$job/dependencies.txt" "$job/artifacts.txt" "$job/process.txt"; then
    exit 1
fi
python3 - "$job" <<'PY'
import hashlib, json, pathlib, re, sqlite3, sys
job = pathlib.Path(sys.argv[1])
db = sqlite3.connect((job / 'install/state.sqlite').as_uri() + '?mode=ro', uri=True)
assert db.execute('select count(*) from write_audit').fetchone() == (2,)
assert db.execute('select build, outcome from startup_attempts order by rowid').fetchall() == [(1,'healthy')]*3
assert db.execute('select build from activations').fetchall() == [(1,)]
assert db.execute('select count(*) from candidates where build=2').fetchone() == (0,)
data = {}
for n in [1,2]:
    b = (job/f'install/v{n}.nshpkg').read_bytes()
    header = json.loads(b[12:12+int.from_bytes(b[8:12],'little')])
    assert header['files'][0]['sha256'] == hashlib.sha256((job/f'source/bundle-{n}.js').read_bytes()).hexdigest()
    data[str(n)] = {k:header[k] for k in ('app','capabilities','files')}
    data[str(n)]['file_sha256'] = hashlib.sha256(b).hexdigest()
text = (job/'deny.log').read_text() + (job/'reopen.log').read_text()
assert len(set(re.findall(r'^RE(?:VIEW|OPEN)_PID (\d+)', text, re.M))) == 2
assert 'user_decision=not_reached' in text and 'late_writes=0' in text
assert 'retained_inputs=true' in text and 'writes=1' in text
assert not any(label in text for label in ('合成的本地标题','adult1','approved test','"weights":','"inputs":','30000','300.00'))
(job/'packages.json').write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')
print('P09_OK phases=2 build1_starts=3 build2_starts=0 writes=2')
PY
