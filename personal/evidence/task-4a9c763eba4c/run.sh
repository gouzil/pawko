#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$(git rev-parse --show-toplevel)"
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$PWD/build/task-f77315418bd4-cargo"}
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /private/tmp/pawko-n07-voice.XXXXXXXX)
trap 'rm -rf "$job"' EXIT
trap 'exit 1' INT TERM HUP
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
core=$(git rev-parse 34b46f6^{commit})
base=$(git rev-parse 44e3a64^{commit})
native=personal/evidence/task-d4c94dd59161/native
src=${PAWKO_REPLAY_SOURCE:-"$PWD/build/task-d4c94dd59161-live3"}
echo "personal=$base voice=$core"
rustc --version
cargo --version
uname -ms
git archive "$core" shared/album | tar -xf - -C "$job"
git archive "$base" "$native" personal/policy.rs personal/split.rs personal/shared personal/trust | tar -xf - -C "$job"
for p in shared/album/src/{voice_service,checklist,services}.rs shared/album/vendor/policy.rs "$native/tests/resource_limit.rs" "$native/Cargo.lock"; do
    case "$p" in shared/*) pin=$core ;; *) pin=$base ;; esac
    hash=$(git hash-object "$job/$p")
    test "$hash" = "$(git rev-parse --verify "$pin:$p")"
    echo "$hash $p"
done
git show "$base:personal/evidence/task-068da8869f93/run.sh" | sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
git show "$base:personal/evidence/task-121b7c5185e0/run.sh" | sed -n '/^python3 - .*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/exe.py"
for mode in nodes memory call spoof exit success failure success1600 failure1600; do
    mkdir "$job/$mode"
    cp "$src/output-1/build/bundle.js" "$job/$mode/bundle.js"
    cp "$src/output-1/build/capabilities.json" "$job/$mode/capabilities.json"
done
syntax=$(find "$CARGO_HOME/registry/src" -name syntaxes-fancy-newlines.bin -path '*/two-face-0.4.5/generated/*' -print -quit)
test -f "$syntax"
cd "$job/$native"
cp "$here/overlap.rs" tests/
cat >> Cargo.toml <<'TOML'

[dev-dependencies]
pawko-album = { path = "../../../../shared/album" }
base64 = "=0.22.1"
TOML
cp Cargo.lock "$job/baseline.lock"
echo "nsh_limit_source (read-only)"
shasum -a 256 /tmp/pawko-nsh-v08-100/nsh-source/crates/{nsh-js/src/{sandbox,platform_modules}.rs,nsh-engine/src/host_channel.rs,nsh-testing/src/headless/pointer.rs}
shasum -a 256 "$job"/success/{bundle.js,capabilities.json}
python3 "$here/connect.py" "$job/shared/album/src/voice_service.rs"
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
run() { /usr/bin/sandbox-exec -p "$sandbox" "$@"; }
run cargo tree --offline --edges normal,build,dev --prefix none > "$job/tree"
test "$(shasum -a 256 Cargo.lock | cut -d ' ' -f 1)" = 351ea7af289bc81efe53692acdcab4de4885975614b8215359749591ccc9294a
diff -u "$job/baseline.lock" Cargo.lock || test $? = 1
shasum -a 256 tests/fixture.inc tests/resource_limit.rs

observe() {
    local label=$1
    shift
    python3 "$job/monitor.py" "$job/$label.log" "$job/images" "$label" -- /usr/bin/sandbox-exec "$@" || {
        if [[ "$label" == build ]]; then
            grep -v '^{' "$job/$label.log" | tail -70
        else
            cat "$job/$label.log"
        fi
        return 1
    }
}
observe build -p "$sandbox" cargo test --offline --locked --test resource_limit --no-run --message-format=json-render-diagnostics
grep '^{' "$job/build.log" > "$job/cargo.jsonl"
python3 "$job/exe.py" "$job"
exe=$(cat "$job/executable")
file "$exe"
otool -L "$exe"
shasum -a 256 "$exe" Cargo.lock "$here"/{overlap.rs,connect.py,run.sh}
grep -E '^warning:|^ *[=] note: dyld' "$job/build.log" | sort -u | cut -c1-185 || true
export HOME=/nonexistent PATH=/usr/bin:/bin N07_BUDGET=800
invoke() {
    local folder=$1 name=$2
    export PAWKO_N07_DIR="$job/$folder" PAWKO_REVOKE_CASE="${folder%1600}"
    export TMPDIR="$job/$folder"
    echo "RUN case=$folder test=$name"
    observe "$folder-$name" -f "$job/sandbox.sb" "$exe" --ignored --exact "$name" --nocapture
    if grep -E 'panicked at|^thread .*panic|^error: test failed' "$job/$folder-$name.log"; then return 1; fi
    grep -Fq 'test result: ok. 1 passed; 0 failed' "$job/$folder-$name.log"
    cat "$job/$folder-$name.log"
}
invoke nodes node_limit_isolates_personal_page
invoke memory memory_limit_isolates_personal_page
invoke call call_budget_isolates_personal_page
invoke spoof forged_budget_error_is_not_a_trusted_signal
invoke exit trusted_exit_fences_timed_out_page
for mode in success failure success1600 failure1600; do
 case "$mode" in *1600) export N07_BUDGET=1600 ;; *) export N07_BUDGET=800 ;; esac
 for testname in restart_owner_after_timeout restart_recovery_after_timeout restart_verify_business_deduplication; do
  invoke "$mode" "$testname"
 done
done

nm "$exe" > "$job/symbols"
strings "$exe" > "$job/strings"
otool -L "$exe" > "$job/linked"
nm -C "$exe" > "$job/demangled"
for needle in VoiceRuntime::acknowledge_stop VoiceRuntime::play_segment Checklist::step ExclusiveHost::execute; do
    grep -E "${needle%%::*}>?::${needle##*::}" "$job/demangled" | sed -n 1p | cut -c1-240
    echo "FOUND $needle"
done
sed "s|$job|JOB|g" "$job/tree" | sort -u
# Keep generic labels visible and verify their origin before scanning for runtime markers.
python3 - "$exe" "$syntax" "$job/strings" <<'PY'
import hashlib, re, sys
from pathlib import Path
exe, table, listing = map(Path, sys.argv[1:])
binary = exe.read_bytes()
data = table.read_bytes()
assert data in binary
print("SYNTAX sha256", hashlib.sha256(data).hexdigest(), "embedded_bytes",len(data))
for line in listing.read_text(errors="replace").splitlines():
    if not re.search(r"(?i)(^|[ /])(java|javadoc|kotlin|gradle)([./_ -]|$)",line):
        continue
    if line.encode() in data:
        print("METADATA syntax",line)
    else:
        assert line.endswith("register(component:)`, Java") and line.encode() in binary,line
        print("METADATA component_doc",line)
PY
for src in tree images symbols linked strings; do
    if [[ "$src" == strings ]]; then
        if grep -Ei 'libjvm|libjli|jvm[.]dylib|JNI_OnLoad|JNI_CreateJavaVM|JNI_GetCreatedJavaVMs|jni[.]h|jni/|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](javac|java|javaw|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$job/$src"; then exit 1; fi
        echo "SCAN $src rows=$(wc -l < "$job/$src") runtime_hits=0 generic_hits_above"
        continue
    fi
    if grep -Ei '(^|[/[:space:]])(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant|libjvm|libjli|jni|jvm)([./_ -]|$)|JNI_CreateJavaVM|JNI_OnLoad|libjvm|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$' "$job/$src"; then exit 1; fi
    echo "SCAN $src rows=$(wc -l < "$job/$src") java_hits=0"
done
test -z "$(find "$job/target" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
grep -E ' TEXT .*/resource_limit-' "$job/images" | grep 'restart_owner_after_timeout' | sort -u
grep -E '^[^ ]+ PID .* COMM ' "$job/images" | cut -d ' ' -f1 | sort | uniq -c
grep -E '^(build|.*restart_owner_after_timeout) PID .* COMM ' "$job/images" | sed 's/ ARGS .*$//' | sed -n '1,5p'
grep -E '^build PID .* TEXT .*/(cargo|rustc|clang|ld)$' "$job/images" | awk '!seen[$NF]++'
shasum -a 256 "$job/images"
grep ' COMM ' "$job/images" | sed 's/ ARGS .*//;s/^.* COMM //' | sort -u
for log in "$job"/*restart_owner*.log; do
    grep -q '^WINDOW ' "$log"
    grep -q '^WRITES affected=0' "$log"
    grep -q '^JOURNAL ' "$log"
done
echo N07_OFFLINE_OK
