#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$(git -C "$here" rev-parse --show-toplevel)"
[[ $# == 1 && "$1" == /private/tmp/* && ! -e "$1" && ! -L "$1" ]] ||
    { echo 'expected a fresh absolute /private/tmp output' >&2; exit 2; }
mkdir -m 700 "$1"
out=$(cd "$1" && pwd -P)
export PATH="/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export TMPDIR="$out" PYTHONDONTWRITEBYTECODE=1 CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$PWD/build/task-f77315418bd4-cargo"}
export CARGO_TARGET_DIR="$out/target" CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=4
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
policy='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|gradle|gradlew|kotlin|kotlinc)$"))'
assets=/tmp/pawko-nsh-v08-100
test "$(git -C "$assets/nsh-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85
fixture=personal/evidence/task-d4c94dd59161
manifest="$fixture/native/Cargo.toml"
printf 'base=%s\n' "$(git rev-parse HEAD)"
date -u
uname -msr
rustc --version
cargo --version
shasum -a 256 "$here/run.sh" "$fixture/native/Cargo.lock" \
    personal/shared/src/{app_lifecycle,lib,exclusive,page,recovery}.rs \
    personal/nsh_split_fixture/{app_management.rs,management_view.js} \
    "$fixture/native/tests/offline_model/app_lifecycle_case.rs"
sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' personal/evidence/task-068da8869f93/run.sh \
    | sed '1d;/^PY$/,$d' > "$out/monitor.py"
/usr/bin/python3 -B "$out/monitor.py" "$out/build.log" "$out/images" build -- \
    /usr/bin/sandbox-exec -p "$policy" cargo test --locked --offline --manifest-path "$manifest" \
    --features app-lifecycle --test offline_model --no-run --message-format=json || { tail -24 "$out/build.log"; exit 1; }
exe=$(/usr/bin/python3 -B - "$out/build.log" <<'PY'
import json, sys
for line in open(sys.argv[1]):
    if line.startswith('{'):
        record = json.loads(line)
        if record.get('executable') and record['target']['name'] == 'offline_model':
            print(record['executable'])
PY
)
test -x "$exe"

setup() {
    local job=$1
    mkdir -m 700 "$job"
    for build in 1 2; do
        mkdir -p "$job/output-$build/build"
        cp "build/task-d4c94dd59161-live3/output-$build/build/bundle.js" "$job/output-$build/build/"
    done
    for kind in create revision; do
        cp "$fixture/observed/run3-$kind.json" "$job/model-$kind.json"
    done
    cat > "$job/sandbox.sb" <<EOF
(version 1)
(allow default)
(deny network* (remote ip))
(deny process-exec (require-not (literal "$exe")))
(deny file-read* (require-all (subpath "/Users/gouzi") (require-not (subpath "$job")) (require-not (subpath "$out/target"))))
(deny file-write* (require-not (subpath "$job")))
EOF
}

phase() {
    local job=$1 stage=$2 retention=$3
    shift 3
    /usr/bin/python3 -B "$out/monitor.py" "$out/$stage.log" "$out/images" "$stage" -- \
        /usr/bin/env -i HOME=/nonexistent TMPDIR="$job" PATH=/usr/bin:/bin PAWKO_REPLAY_DIR="$job" \
        PAWKO_RETENTION_PHASE="$retention" "$@" /usr/bin/sandbox-exec -f "$job/sandbox.sb" \
        "$exe" --ignored --exact signed_pages_without_model --nocapture || { cat "$out/$stage.log"; exit 1; }
    grep -q '^test result: ok. 1 passed; 0 failed;' "$out/$stage.log"
    cat "$out/$stage.log"
}

for kind in main write-failure revoked failed control; do setup "$out/$kind"; done
phase "$out/main" disable deny PAWKO_APP_LIFECYCLE=disable
phase "$out/main" enable reopen PAWKO_APP_LIFECYCLE=enable
phase "$out/main" reopen reopen-check
for kind in write-failure revoked failed; do phase "$out/$kind" "$kind" deny PAWKO_APP_LIFECYCLE="$kind"; done
phase "$out/control" p09-deny deny
phase "$out/control" p09-reopen reopen
phase "$out/control" p09-check reopen-check

for kind in main write-failure revoked failed control; do
    printf 'VERIFY_INSTALL case=%s\n' "$kind"
    for build in 1 2; do
        /usr/bin/sandbox-exec -p "$policy" "$assets/nsh/bin/nsh" verify \
            "$out/$kind/v$build.nshpkg" --offline --root "$out/$kind/root.pub"
    done
done
file "$exe"
shasum -a 256 "$exe"
otool -L "$exe" | tee "$out/linked"
nm "$exe" > "$out/symbols"
strings "$exe" > "$out/strings"
/usr/bin/sandbox-exec -p "$policy" cargo tree --offline --locked --manifest-path "$manifest" \
    --features app-lifecycle -e normal,build,dev --prefix none > "$out/tree"
for item in images linked symbols strings tree; do
    if LC_ALL=C grep -Eiq 'libjvm|libjli|JNI_OnLoad|JNI_CreateJavaVM|JNI_GetCreatedJavaVMs|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](java|javaw|javac|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$out/$item"; then
        echo "Java runtime marker in $item" >&2
        exit 1
    fi
    echo "SCAN $item rows=$(wc -l < "$out/$item") java_runtime_hits=0"
done
test -z "$(find "$out/target" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
echo APP_LIFECYCLE_OFFLINE_NO_JAVA_OK
