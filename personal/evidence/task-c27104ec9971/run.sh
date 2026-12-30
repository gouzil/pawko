#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
cd "$root"
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /private/tmp/pawko-n03-same.XXXXXXXX)
trap 'rm -rf "$job"; test ! -e "$job" && printf "CLEAN temporary=%s\n" "$job"' EXIT
trap 'exit 1' INT TERM HUP
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
base=$(git rev-parse 330545c^{commit})
fixture=personal/evidence/task-d4c94dd59161
native=$fixture/native
source=${PAWKO_REPLAY_SOURCE:-"$root/build/task-d4c94dd59161-live3"}
nsh=/tmp/pawko-nsh-v08-100/nsh-source
echo "temporary=$job personal=$base"
date -u +%FT%TZ
uname -ms
rustc --version
cargo --version
echo "nsh=$(git -C "$nsh" rev-parse HEAD)"
test -z "$(git -C "$nsh" status --porcelain)"
git archive "$base" "$native" personal/policy.rs personal/split.rs personal/shared personal/trust | tar -xf - -C "$job"
for name in Cargo.lock tests/offline_model.rs tests/offline_model/view.rs; do
    hash=$(git hash-object "$job/$native/$name")
    test "$hash" = "$(git rev-parse "$base:$native/$name")"
    echo "$hash $native/$name"
done
git show "$base:personal/evidence/task-068da8869f93/run.sh" | sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
git show "$base:personal/evidence/task-121b7c5185e0/run.sh" | sed -n '/^python3 - .*<<.*PY/,$p' | sed '1d;/^PY$/,$d' | sed 's/resource_limit/offline_model/g' > "$job/exe.py"
mkdir -p "$job/output-2/build"
cp "$source/output-2/build/bundle.js" "$job/output-2/build/bundle.js"
git show "$base:$fixture/observed/run3-revision.json" > "$job/model-revision.json"
echo "4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc  $job/output-2/build/bundle.js" | shasum -a 256 -c -
shasum -a 256 "$job/model-revision.json" "$here"/{run.sh,n03.rs,wire.py}
python3 -B "$here/wire.py" "$job/$native/tests"
cd "$job/$native"

sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
observe() {
    local label=$1
    shift
    python3 -B "$job/monitor.py" "$job/$label.log" "$job/images" "$label" -- /usr/bin/sandbox-exec "$@" || {
        if [[ "$label" == build ]]; then
            grep -v '^{' "$job/$label.log" | tail -80 || true
        else
            cat "$job/$label.log"
        fi
        return 1
    }
}
/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked -e normal,build,dev --prefix none > "$job/tree"
observe build -p "$sandbox" cargo test --offline --locked --test offline_model --no-run --message-format=json-render-diagnostics
grep '^{' "$job/build.log" > "$job/cargo.jsonl"
python3 -B "$job/exe.py" "$job"
exe=$(cat "$job/executable")
file "$exe"
shasum -a 256 "$exe" Cargo.lock
grep -E '^warning:' "$job/build.log" | sort -u | cut -c1-185 || true
export HOME=/nonexistent PATH=/usr/bin:/bin PAWKO_REPLAY_DIR="$job"
for phase in sign a-edit b-edit a-reopen b-reopen; do
    export PAWKO_N03_PHASE="$phase"
    echo "RUN phase=$phase"
    observe "$phase" -f "$job/sandbox.sb" "$exe" --ignored --exact signed_pages_without_model --nocapture
    cat "$job/$phase.log"
    grep -Fq "test result: ok. 1 passed; 0 failed" "$job/$phase.log"
    if [[ "$phase" == sign ]]; then
        chmod 444 "$job"/{v2.nshpkg,v2.sha256,root.pub,bootstrap.nshpkg,model-revision.json,output-2/build/bundle.js}
        shasum -a 256 "$job"/{v2.nshpkg,v2.sha256,root.pub,bootstrap.nshpkg,model-revision.json,output-2/build/bundle.js} > "$job/inputs.sha256"
    fi
done
shasum -a 256 -c "$job/inputs.sha256"
cat "$job/inputs.sha256"
python3 -B - "$job" <<'PY'
import json
import re
import sys
from pathlib import Path
job = Path(sys.argv[1])
logs = [(job / (phase + ".log")).read_text() for phase in ("a-edit", "b-edit", "a-reopen", "b-reopen")]
processes = [re.search(r"^PROCESS .* pid=(\d+) install=(\w) db_dev=(\d+) db_ino=(\d+)$", log, re.M).groups() for log in logs]
assert len({p[0] for p in processes}) == 4
assert processes[0][1:] == processes[2][1:] and processes[1][1:] == processes[3][1:]
assert processes[0][2:] != processes[1][2:]
receipts = [json.loads(re.search(r"^DRAG event=n03-[ab]-edit .* receipt=(\{.+\})$", log, re.M)[1]) for log in logs[:2]]
assert receipts[0] == receipts[1]
stamp = [re.search(r"^VERIFY .* package=(\S+) source=(\S+) caps=(.*)$", log, re.M).groups() for log in logs]
assert len(set(stamp)) == 1
assert stamp[0][0] == (job / "inputs.sha256").read_text().split()[0]
print("CROSS_CHECK independent_db_and_new_pids=true same_signed_package=true same_receipt=" + json.dumps(receipts[0], sort_keys=True))
PY

nm "$exe" > "$job/symbols"
strings "$exe" > "$job/strings"
otool -L "$exe" | tee "$job/linked"
sed "s|$job|JOB|g" "$job/tree" | sort -u
for input in tree images symbols linked; do
    if grep -Ei '(^|[/[:space:]])(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant|libjvm|libjli|jni|jvm)([./_ -]|$)|JNI_CreateJavaVM|JNI_OnLoad|libjvm|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$' "$job/$input"; then exit 1; fi
    echo "SCAN $input rows=$(wc -l < "$job/$input") java_hits=0"
done
if grep -Ei 'libjvm|libjli|jvm[.]dylib|JNI_OnLoad|JNI_CreateJavaVM|JNI_GetCreatedJavaVMs|jni[.]h|jni/|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](javac|java|javaw|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$job/strings"; then exit 1; fi
echo "SCAN strings rows=$(wc -l < "$job/strings") java_runtime_hits=0"
test -z "$(find "$job/target" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
echo "SCAN target java_artifacts=0"
grep -E ' TEXT .*/offline_model-' "$job/images" | sort -u
grep -E '^build PID .* TEXT .*/(cargo|rustc|clang|ld)$' "$job/images" | awk '!seen[$NF]++'
grep ' COMM ' "$job/images" | sed 's/ ARGS .*//;s/^.* COMM //' | sort -u
shasum -a 256 "$job/images"
echo N03_SAME_PACKAGE_OK
