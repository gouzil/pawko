#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
cd "$root"
[[ $# == 1 && "$1" == /private/tmp/* && ! -e "$1" && ! -L "$1" ]] ||
    { echo 'expected fresh absolute /private/tmp output directory' >&2; exit 2; }
out=$1
mkdir -m 700 "$out"
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX PAWKO_ACT_CHILD
export CARGO_TARGET_DIR="$out/target" TMPDIR="$out"
export PAWKO_LIVE_DOCKER="$HOME/.local/bin/docker"
export PAWKO_LIVE_PERSONAL="$out/personal" PAWKO_LIVE_GENERATOR="$here/replay.py"
export PAWKO_LIVE_TOOL_SANDBOX='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
export PAWKO_ACT_JOB="$out/activation" PAWKO_LIVE_PAGE_SANDBOX="$out/sandbox.sb"
base=$(git rev-parse 62472a113b83^{commit})
live=personal/evidence/task-9db13283055d
first=personal/evidence/task-824e719fbdc2
activation=personal/evidence/task-a0b854a2883a/native
page=personal/evidence/task-55f340075e9f/n02.rs
assets=/tmp/pawko-nsh-v08-100
echo "source=$base temporary=$out"
date -u +%FT%TZ
uname -ms
rustc --version
cargo --version
test "$(git -C "$assets/nsh-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85
/usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" "$PAWKO_LIVE_DOCKER" image inspect bbf0c3acf77c \
    --format '{{.Id}} {{.Architecture}}'
git archive "$base" "$activation" "$page" "$live"/{live.rs,wire.py,build.sh} \
    "$first"/{install.rs,wire.py,observed/model-create.json} personal/policy.rs personal/split.rs \
    personal/shared personal/trust personal/compile_chat_plan.py personal/plan_host_compile.py \
    personal/plan_compile.py personal/plan_probe.py \
    personal/evidence/task-e96c89e9d370/upgrade.rs personal/evidence/task-0b7ffcbd7bd7/receipt.rs \
    | tar -xf - -C "$out"
git show "$base:personal/evidence/task-068da8869f93/run.sh" \
    | sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$out/monitor.py"
git show "$base:personal/evidence/task-121b7c5185e0/run.sh" \
    | sed -n '/^python3 - .*<<.*PY/,$p' | sed '1d;/^PY$/,$d' | sed 's/resource_limit/activation_transaction/g' > "$out/exe.py"
tests="$out/$activation/tests"
cp "$out/$page" "$tests/n02.rs"
cp "$out/$live/live.rs" "$tests/"
cp "$out/$first/install.rs" "$tests/"
cp "$here/race.rs" "$tests/"
python3 -B "$out/$live/wire.py" "$tests"
python3 -B "$out/$first/wire.py" "$tests"
python3 -B "$here/wire.py" "$tests"
shasum -a 256 "$here"/{run.sh,race.rs,replay.py,wire.py} "$out/$activation/Cargo.lock" \
    "$out/personal/shared/src/experimental_activation.rs" "$out/personal/shared/src/recovery.rs" \
    "$out/$first/observed/model-create.json"
cd "$out/$activation"
python3 -B "$out/monitor.py" "$out/build.log" "$out/images" build -- \
    /usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" cargo test --locked --offline --features receipts \
    --test activation_transaction --no-run --message-format=json-render-diagnostics \
    || { grep -v '^{' "$out/build.log" | tail -90; exit 1; }
grep '^{' "$out/build.log" > "$out/cargo.jsonl"
python3 -B "$out/exe.py" "$out"
exe=$(cat "$out/executable")
python3 -B "$out/monitor.py" "$out/live.log" "$out/images" recovery -- \
    "$exe" --exact activation_transaction --nocapture || { cat "$out/live.log"; exit 1; }
cat "$out/live.log"
grep '^FIRST_RECOVERY_RACE_OK ' "$out/live.log"
/usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" "$assets/nsh/bin/nsh" verify \
    "$PAWKO_ACT_JOB/public/v1.nshpkg" --offline --root "$PAWKO_ACT_JOB/public/root.pub"
/usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" cargo tree --offline --locked --features receipts \
    -e normal,build,dev --prefix none > "$out/tree"
file "$exe"
shasum -a 256 "$exe"
otool -L "$exe" | tee "$out/linked"
nm "$exe" > "$out/symbols"
strings "$exe" > "$out/strings"
for entry in tree linked images symbols strings; do
    if LC_ALL=C grep -Ei 'libjvm|libjli|JNI_OnLoad|JNI_CreateJavaVM|JNI_GetCreatedJavaVMs|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](java|javaw|javac|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$out/$entry"; then exit 1; fi
    echo "SCAN $entry rows=$(wc -l < "$out/$entry") java_runtime_hits=0"
done
test -z "$(find "$CARGO_TARGET_DIR" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
grep -E ' TEXT .*/(cargo|rustc|clang|ld|activation_transaction-[0-9a-f]+)$' "$out/images" | awk '!seen[$1,$NF]++'
echo FIRST_RECOVERY_OFFLINE_NO_JAVA_OK
