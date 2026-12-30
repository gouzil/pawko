#!/bin/bash
# Regenerate the same source and package it for a new isolated Android installation.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# == 1 && "$1" == /* && ! -e "$1" && ! -L "$1" ]] || {
    echo "usage: run.sh NEW_ABSOLUTE_OUTPUT_DIR" >&2
    exit 2
}
out=$1
test -d "$(dirname "$out")"
job=$(mktemp -d /private/tmp/pawko-android-handoff.XXXXXXXX)
cleanup() {
    if [[ -d "$job/signed" ]]; then chmod u+w "$job/signed"; fi
    rm -rf "$job"
    test ! -e "$job" && printf 'CLEAN temporary=%s\n' "$job"
}
trap cleanup EXIT
trap 'exit 1' INT TERM HUP
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_DEV_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
export PAWKO_LIVE_DOCKER="$HOME/.local/bin/docker"
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
assets=/tmp/pawko-nsh-v08-100
nsh=$assets/nsh/bin/nsh
live=personal/evidence/task-9db13283055d
signer=personal/evidence/task-e5a64a8617dd/android_signer
base=$(git -C "$root" rev-parse 1c7e129fe647^{commit})
echo "temporary=$job base=$base"
date -u +%FT%TZ
uname -ms
rustc --version
cargo --version
test "$(git -C "$assets/nsh-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85
/usr/bin/sandbox-exec -p "$sandbox" "$PAWKO_LIVE_DOCKER" image inspect bbf0c3acf77c --format '{{.Id}} {{.Architecture}}'
shasum -a 256 "$nsh" "$assets/linux/nsh/bin/nsh" "$assets/typescript-linux-arm64/package/lib/tsc" "$here/"{run.sh,handoff.py,reference.json}
git -C "$root" archive "$base" "$live/build.sh" "$live/observed/verified/model-create.json" \
    "$live/observed/verified/model-revision.json" "$signer" personal/{compile_chat_plan.py,plan_host_compile.py,plan_compile.py,plan_probe.py} | tar -xf - -C "$job"
git -C "$root" show "$base:personal/evidence/task-068da8869f93/run.sh" | \
    sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
shasum -a 256 "$job/$signer/Cargo.lock"
echo STAGE_VALIDATE_AND_TRANSLATE
/usr/bin/sandbox-exec -p "$sandbox" python3 -B "$here/handoff.py" prepare "$job"
mkdir "$job/source"
check_hash() {
    local expected=$1 file=$2 observed
    observed=$(shasum -a 256 "$file" | cut -d ' ' -f1)
    test "$expected" = "$observed" || { echo "source mismatch: $file expected=$expected got=$observed" >&2; exit 1; }
}
for build in 1 2; do
    echo "STAGE_OFFLINE_BUILD build=$build"
    /usr/bin/sandbox-exec -p "$sandbox" /bin/bash "$job/$live/build.sh" "$job/source-$build" "$job/build-$build"
    cp "$job/build-$build/build/bundle.js" "$job/source/bundle-$build.js"
done
cmp "$job/build-1/build/capabilities.json" "$job/build-2/build/capabilities.json"
cp "$job/build-1/build/capabilities.json" "$job/source/capabilities.json"
check_hash d0246f57d71a856ad3e276396780037c0e1abf8f63e6e08cd6d9ee2f200b7c06 "$job/source/bundle-1.js"
check_hash e211fe3815eeb167bfd98af708ca596b1f275f30725223255a480ac790540794 "$job/source/bundle-2.js"
check_hash 03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc "$job/source/capabilities.json"
echo SAME_JS_AND_CAPABILITIES

manifest="$job/$signer/Cargo.toml"
/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked --manifest-path "$manifest" -e normal,build,dev --prefix none > "$job/tree"
observe() {
    local label=$1
    shift
    if ! python3 -B "$job/monitor.py" "$job/$label.log" "$job/images" "$label" -- /usr/bin/sandbox-exec "$@"; then
        cat "$job/$label.log"
        return 1
    fi
    cat "$job/$label.log"
}
echo STAGE_SIGN
observe cargo -p "$sandbox" cargo build --offline --locked --manifest-path "$manifest"
exe="$job/target/debug/pawko-handoff-signer"
profile="$sandbox(deny process-exec (require-not (literal \"$exe\")))"
observe signer -p "$profile" "$exe" "$job/source" "$job/signed"
for build in 1 2; do
    echo "STAGE_VERIFY build=$build"
    observe "verify-$build" -p "$sandbox" "$nsh" verify "$job/signed/v$build.nshpkg" --offline --root "$job/signed/root.pub"
done
/usr/bin/sandbox-exec -p "$sandbox" python3 -B "$here/handoff.py" verify "$job"

file "$exe" "$nsh"
otool -L "$exe" "$nsh" | tee "$job/linked"
nm "$exe" > "$job/symbols"
strings "$exe" > "$job/strings"
sed "s|$job|JOB|g" "$job/tree" | sort -u
for entry in tree linked images symbols strings; do
    if LC_ALL=C grep -Ei 'libjvm|libjli|JNI_OnLoad|JNI_CreateJavaVM|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](java|javaw|javac|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$job/$entry"; then exit 1; fi
    echo "SCAN $entry rows=$(wc -l < "$job/$entry") java_runtime_hits=0"
done
test -z "$(find "$job" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
grep -E ' TEXT .*/(cargo|rustc|clang|ld|nsh|pawko-handoff-signer)$' "$job/images" | awk '!seen[$1,$NF]++'
shasum -a 256 "$job/images"

mkdir -m 700 "$out"
for file in v1.nshpkg v2.nshpkg root.pub capabilities.json; do
    install -m 444 "$job/signed/$file" "$out/$file"
done
install -m 444 "$job/manifest.json" "$out/manifest.json"
(
    cd "$out"
    shasum -a 256 v1.nshpkg v2.nshpkg root.pub capabilities.json manifest.json | tee SHA256SUMS
    shasum -a 256 -c SHA256SUMS
    chmod 444 SHA256SUMS
)
echo "HANDOFF_OK output=$out"
