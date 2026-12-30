#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
cd "$root"
public_out=${3:-}
[[ $# -ge 1 && $# -le 3 && "$1" == /* && ! -e "$1" && ! -L "$1" &&
    ( $# == 1 || "${2:-}" == --first-conversation || "${2:-}" == --protected-first ) &&
    ( $# != 3 || ( "${2:-}" == --protected-first && "$public_out" == /* &&
        ! -e "$public_out" && ! -L "$public_out" && -d "$(dirname "$public_out")" &&
        "$public_out" != "$1" ) ) ]] ||
    { echo "usage: run.sh NEW_ABSOLUTE_EVIDENCE_DIR [--first-conversation|--protected-first [NEW_ABSOLUTE_PUBLIC_DIR]]" >&2; exit 2; }
mkdir -m 700 "$1"
evidence=$(cd "$1" && pwd -P)
job=$(mktemp -d /private/tmp/pawko-n01-live.XXXXXXXX)
finish() {
    local status=$?
    trap - EXIT
    for turn in create revision; do
        for name in "model-$turn.json" "server-$turn.log"; do
            if [[ -f "$job/activation/$name" ]]; then cp "$job/activation/$name" "$evidence/"; fi
        done
    done
    if [[ -f "$job/live.log" ]]; then cp "$job/live.log" "$evidence/host.txt"; fi
    rm -rf "$job"
    test ! -e "$job" && echo "CLEAN temporary=$job"
    exit "$status"
}
trap finish EXIT
trap 'exit 1' INT TERM HUP
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX PAWKO_ACT_CHILD
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
export PAWKO_LIVE_SERVER="$HOME/.cache/lm-studio/extensions/backends/llama.cpp-mac-arm64-apple-metal-advsimd-2.86.1/llama-server"
export PAWKO_LIVE_MODEL=/private/tmp/pawko-minicpmo45.ozo6uq8m/weights/MiniCPM-o-4_5-Q4_0.gguf
export PAWKO_LIVE_DOCKER="$HOME/.local/bin/docker"
export PAWKO_LIVE_PERSONAL="$root/personal" PAWKO_LIVE_GENERATOR="$here/generate.py"
export PAWKO_LIVE_TOOL_SANDBOX='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
base=$(git rev-parse 499c5dfc61de^{commit})
first_fixture="$root/personal/evidence/task-18e56fb133fe/first.rs"
protected_fixture="$root/personal/evidence/task-824e719fbdc2"
prior=personal/evidence/task-55f340075e9f
activation=personal/evidence/task-80615a95d31b/native
features=experimental
source_paths=(personal/policy.rs personal/split.rs personal/shared personal/trust)
result_marker=LIVE_COMPLETE
if [[ "${2:-}" == --first-conversation ]]; then
    base=$(git rev-parse 0bbc265365e9^{commit})
    result_marker=FIRST_CONVERSATION_COMPLETE
elif [[ "${2:-}" == --protected-first ]]; then
    base=$(git rev-parse aeb0afb61bbc^{commit})
    activation=personal/evidence/task-a0b854a2883a/native
    source_paths+=(personal/evidence/task-e96c89e9d370/upgrade.rs personal/evidence/task-0b7ffcbd7bd7/receipt.rs)
    features=receipts
    result_marker=PROTECTED_FIRST_COMPLETE
fi
echo "temporary=$job personal=$base"
date -u +%FT%TZ
uname -ms
rustc --version
cargo --version
assets=/tmp/pawko-nsh-v08-100
test "$(git -C "$assets/nsh-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85
test -z "$(git -C "$assets/nsh-source" status --porcelain)"
/usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" "$PAWKO_LIVE_DOCKER" image inspect bbf0c3acf77c --format '{{.Id}} {{.Architecture}}'
free=$(memory_pressure | awk '/System-wide memory free percentage/{gsub(/%/,"",$NF);print $NF}')
echo "memory_free_percent=$free"
[[ -n "$free" && "$free" -ge 30 ]]
printf '%s\n' \
  "fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19  $PAWKO_LIVE_SERVER" \
  "0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947  $PAWKO_LIVE_MODEL" | tee "$evidence/model-inputs.sha256" | shasum -a 256 -c -
git archive "$base" "$activation" "$prior/n02.rs" "${source_paths[@]}" | tar -xf - -C "$job"
git show "$base:personal/evidence/task-068da8869f93/run.sh" | sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
git show "$base:personal/evidence/task-121b7c5185e0/run.sh" | sed -n '/^python3 - .*<<.*PY/,$p' | sed '1d;/^PY$/,$d' | sed 's/resource_limit/activation_transaction/g' > "$job/exe.py"
cp "$job/$prior/n02.rs" "$job/$activation/tests/"
cp "$here/live.rs" "$job/$activation/tests/"
if [[ "${2:-}" == --first-conversation ]]; then
    cp "$first_fixture" "$job/$activation/tests/first.rs"
    shasum -a 256 "$first_fixture"
fi
if [[ "${2:-}" == --protected-first ]]; then
    cp "$root/personal/shared/src/experimental_activation.rs" "$job/personal/shared/src/"
    cp "$protected_fixture/install.rs" "$job/$activation/tests/"
    shasum -a 256 "$protected_fixture"/{install.rs,wire.py} "$job/personal/shared/src/experimental_activation.rs"
fi
shasum -a 256 "$job/$activation"/{Cargo.lock,tests/{activation_transaction,n02}.rs} \
    "$here"/{run.sh,wire.py,generate.py,build.sh,live.rs} personal/{offline_real_worker.py,compile_chat_plan.py,plan_host_compile.py}
python3 -B "$here/wire.py" "$job/$activation/tests"
if [[ "${2:-}" == --protected-first ]]; then
    python3 -B "$protected_fixture/wire.py" "$job/$activation/tests"
fi
cd "$job/$activation"
export PAWKO_ACT_JOB="$job/activation"
export PAWKO_LIVE_PAGE_SANDBOX="$job/sandbox.sb"
python3 -B "$job/monitor.py" "$job/build.log" "$job/images" build -- \
    /usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" cargo test --locked --offline --features "$features" --test activation_transaction --no-run --message-format=json-render-diagnostics \
    || { grep -v '^{' "$job/build.log" | tail -90; exit 1; }
grep '^{' "$job/build.log" > "$job/cargo.jsonl"
python3 -B "$job/exe.py" "$job"
exe=$(cat "$job/executable")
# The controller launches separate sandboxed builders, model clients and page processes.
python3 -B "$job/monitor.py" "$job/live.log" "$job/images" live -- \
    "$exe" --exact activation_transaction --nocapture || { cat "$job/live.log"; exit 1; }
cat "$job/live.log"
grep "^$result_marker " "$job/live.log"
if [[ -n "$public_out" ]]; then
    exporter="$root/personal/evidence/task-0b5af6d72603/public.py"
    nsh="$assets/nsh/bin/nsh"
    mkdir "$job/public-handoff"
    for name in v1.nshpkg v2.nshpkg root.pub capabilities.json; do
        cp "$job/activation/public/$name" "$job/public-handoff/$name"
    done
    shasum -a 256 "$nsh" "$exporter"
    for build in 1 2; do
        python3 -B "$job/monitor.py" "$job/verify-$build.log" "$job/images" "public-verify-$build" -- \
            /usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" /usr/bin/time -p "$nsh" verify \
            "$job/public-handoff/v$build.nshpkg" --offline --root "$job/public-handoff/root.pub" \
            || { cat "$job/verify-$build.log"; exit 1; }
        cat "$job/verify-$build.log"
    done
    /usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" python3 -B "$exporter" "$job"
fi
/usr/bin/sandbox-exec -p "$PAWKO_LIVE_TOOL_SANDBOX" cargo tree --offline --locked --features "$features" -e normal,build,dev --prefix none > "$job/tree"
sed "s|$job|JOB|g" "$job/tree" | sort -u
file "$exe" "$PAWKO_LIVE_SERVER"
shasum -a 256 "$exe"
otool -L "$exe" "$PAWKO_LIVE_SERVER" | tee "$job/linked"
nm "$exe" > "$job/symbols"
strings "$exe" > "$job/strings"
for entry in tree linked images symbols strings; do
    if LC_ALL=C grep -Ei 'libjvm|libjli|JNI_OnLoad|JNI_CreateJavaVM|JNI_GetCreatedJavaVMs|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](java|javaw|javac|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$job/$entry"; then exit 1; fi
    echo "SCAN $entry rows=$(wc -l < "$job/$entry") java_runtime_hits=0"
done
test -z "$(find "$job/target" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
grep -E ' TEXT .*/(cargo|rustc|clang|ld|nsh|activation_transaction-[0-9a-f]+|llama-ser(ver|v[^/ ]*))$' "$job/images" | awk '!seen[$1,$NF]++'
shasum -a 256 "$job/images"
echo OFFLINE_LIVE_NO_JAVA_OK
if [[ -n "$public_out" ]]; then
    mkdir -m 700 "$public_out"
    for name in v1.nshpkg v2.nshpkg root.pub capabilities.json manifest.json SHA256SUMS; do
        install -m 444 "$job/public-handoff/$name" "$public_out/$name"
        cmp "$job/public-handoff/$name" "$public_out/$name"
    done
    (cd "$public_out" && shasum -a 256 -c SHA256SUMS)
    echo "PUBLIC_HANDOFF_OK output=$public_out"
fi
