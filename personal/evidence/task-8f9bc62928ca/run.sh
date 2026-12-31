#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$(git rev-parse --show-toplevel)"
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$PWD/build/task-f77315418bd4-cargo"}
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
unset PAWKO_RETENTION_PHASE PAWKO_QUEUE_PHASE PAWKO_BUILD_GUARD PAWKO_CLEANUP_CYCLES
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /private/tmp/pawko-p07-script.XXXXXXXX)
trap 'rm -rf "$job"' EXIT
trap 'exit 1' INT TERM HUP
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
core=$(git rev-parse f2d4396^{commit})
base=$(git rev-parse a2cfd27^{commit})
fixture=personal/evidence/task-030812f8e2e8
voice=$(git rev-parse 34b46f6^{commit})
echo "temporary=$job voice=$voice"
git archive fcd5d11 "$fixture" | tar -xf - -C "$job"
git archive "$voice" shared/album | tar -xf - -C "$job"
for name in vendor/policy.rs src/mock_auth.rs; do
    test "$(git rev-parse "$core:shared/album/$name")" = "$(git rev-parse "$voice:shared/album/$name")"
done
for name in src/{voice_service,commands,d_scenarios,mock_auth}.rs vendor/policy.rs; do
    hash=$(git hash-object "$job/shared/album/$name")
    test "$hash" = "$(git rev-parse "$voice:shared/album/$name")"
    echo "$hash $name"
done
native=personal/evidence/task-d4c94dd59161/native
src=${PAWKO_REPLAY_SOURCE:-"$PWD/build/task-d4c94dd59161-live3"}
echo "personal=$base mock=$core"
rustc --version
cargo --version
uname -ms

git archive "$base" "personal/evidence/task-e5a64a8617dd/p07_durable.rs" "$native" personal/policy.rs personal/split.rs personal/shared personal/trust | tar -xf - -C "$job"
for p in shared/album/{src/mock_auth,vendor/policy}.rs "$native/tests/offline_model.rs" "$native/tests/offline_model/"{view,cycles}.rs personal/shared/tests/support/auth_anchor.rs "$native/Cargo.lock"; do
    case "$p" in shared/*) pin=$core ;; *) pin=$base ;; esac
    hash=$(git hash-object "$job/$p")
    test "$hash" = "$(git rev-parse --verify "$pin:$p")"
    echo "$hash $p"
done
git show "$base:personal/evidence/task-068da8869f93/run.sh" | sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
git show "$base:personal/evidence/task-121b7c5185e0/run.sh" | sed -n '/^python3 - .*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/exe.py"
syntax=$(find "$CARGO_HOME/registry/src" -name syntaxes-fancy-newlines.bin -path '*/two-face-0.4.5/generated/*' -print -quit)
test -f "$syntax"
root=$PWD
cd "$job/$native"

for n in 1 2; do
    mkdir -p "$job/output-$n/build"
    cp "$src/output-$n/build/bundle.js" "$job/output-$n/build/bundle.js"
done
git -C "$root" show "$base:${native%/native}/observed/run3-create.json" > "$job/model-create.json"
git -C "$root" show "$base:${native%/native}/observed/run3-revision.json" > "$job/model-revision.json"
echo "6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9  $job/output-1/build/bundle.js
4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc  $job/output-2/build/bundle.js" | shasum -a 256 -c -
shasum -a 256 "$job"/output-*/build/bundle.js "$here"/{wire.py,voice.rs,run.sh} "$job/$fixture"/{connect.py,p07.rs}
python3 -B "$job/$fixture/connect.py" "$job"
python3 -B "$here/wire.py" "$job"
cat >> Cargo.toml <<'TOML'

[dev-dependencies]
pawko-album = { path = "../../../../shared/album" }
base64 = "=0.22.1"
TOML
cp Cargo.lock "$job/consumer.lock"

sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
run() { /usr/bin/sandbox-exec -p "$sandbox" "$@"; }
run cargo tree --offline -e normal,build,dev --prefix none > "$job/tree"
test "$(shasum -a 256 Cargo.lock | cut -d" " -f1)" = "351ea7af289bc81efe53692acdcab4de4885975614b8215359749591ccc9294a"
diff -u "$job/consumer.lock" Cargo.lock || test $? = 1
shasum -a 256 Cargo.lock tests/{mock_auth,offline_model}.rs tests/offline_model/{view,p07,voice}.rs tests/{fixture,scene}.inc
observe() {
    local label=$1
    shift
    python3 "$job/monitor.py" "$job/$label.log" "$job/images" "$label" -- /usr/bin/sandbox-exec "$@" || {
        if [[ "$label" == build ]]; then
            grep -v '^{' "$job/$label.log" | tail -70 || true
        else
            cat "$job/$label.log"
        fi
        return 1
    }
}
observe build -p "$sandbox" cargo test --offline --locked --test offline_model --no-run --message-format=json-render-diagnostics
grep '^{' "$job/build.log" > "$job/cargo.jsonl"
sed -i '' s/resource_limit/offline_model/g "$job/exe.py"
python3 "$job/exe.py" "$job"
exe=$(cat "$job/executable")
file "$exe"
otool -L "$exe"
shasum -a 256 "$exe" Cargo.lock tests/offline_model/durable.inc tests/auth_anchor.rs
grep -E '^warning:|^ *[=] note: dyld' "$job/build.log" | sort -u | cut -c1-185 || true
export HOME=/nonexistent PATH=/usr/bin:/bin PAWKO_REPLAY_DIR="$job"
export PAWKO_CROSS_MODE=upgrade PAWKO_FAILURE_RECOVER=1 PAWKO_START_FAILURE=1
for mode in failed recover reopen fresh verify; do
    export PAWKO_CROSS_PHASE="$mode"
    echo "RUN phase=$mode"
    observe "$mode" -f "$job/sandbox.sb" "$exe" --ignored --exact signed_pages_without_model --nocapture
    cat "$job/$mode.log"
    grep -Fq "test result: ok. 1 passed; 0 failed" "$job/$mode.log"
    if grep -E "panicked at|^thread .*panic|^error: test failed" "$job/$mode.log"; then exit 1; fi
done
shasum -a 256 "$job"/{*.nshpkg,root.pub,state.sqlite,restricted/*,protected/anchor.json}
nm "$exe" > "$job/symbols"
strings "$exe" > "$job/strings"
otool -L "$exe" > "$job/linked"
nm -C "$exe" > "$job/demangled"
for needle in MockAuth::challenge Grant::current VoiceRuntime::complete_capture VoiceRuntime::dispatch_callback VoiceRuntime::emergency_stop VoiceRuntime::acknowledge_stop ExclusiveHost::execute; do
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
grep -E ' TEXT .*/offline_model-' "$job/images" | grep -E '(reopen|fresh|verify)' | sort -u
grep -E '^[^ ]+ PID .* COMM ' "$job/images" | cut -d ' ' -f1 | sort | uniq -c
grep -E '^(build|reopen|fresh|verify) PID .* COMM ' "$job/images" | sed 's/ ARGS .*$//' | sed -n '1,5p'
grep -E '^build PID .* TEXT .*/(cargo|rustc|clang|ld)$' "$job/images" | awk '!seen[$NF]++'
shasum -a 256 "$job/images"
grep ' COMM ' "$job/images" | sed 's/ ARGS .*//;s/^.* COMM //' | sort -u
test "$(grep -c '^ACTION ' "$job/reopen.log")" = 12
test "$(grep -c '^DRAG ' "$job/reopen.log")" = 6
grep -q '^EMERGENCY .*settled=1' "$job/verify.log"
echo P07_SYNTHETIC_COMMANDS_OK
