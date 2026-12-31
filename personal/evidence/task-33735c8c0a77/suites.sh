#!/bin/bash
# Reuse the fixture signer and exact-name library matrix against the current personal source.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
[[ $# == 1 && "$1" == /private/tmp/* && ! -e "$1" && ! -L "$1" ]] ||
    { echo 'expected fresh absolute /private/tmp output directory' >&2; exit 2; }
root=$PWD
out=$1
export PYTHONDONTWRITEBYTECODE=1
bash personal/evidence/task-068da8869f93/run.sh "$out"

export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_NET_OFFLINE=true
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" PAWKO_FENCE_SOURCE="$out/fence-input"
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|jlink|javadoc|javap|javaw|ant|gradle|gradlew|kotlinc|kotlin)$"))'
input=build/task-d4c94dd59161-live3
mkdir "$PAWKO_FENCE_SOURCE"
cp "$input/output-1/build/bundle.js" "$PAWKO_FENCE_SOURCE/bundle-1.js"
cp "$input/output-2/build/bundle.js" "$PAWKO_FENCE_SOURCE/bundle-2.js"
cp "$input/output-1/build/capabilities.json" "$PAWKO_FENCE_SOURCE/"
(cd "$PAWKO_FENCE_SOURCE" && shasum -a 256 bundle-1.js bundle-2.js capabilities.json) > "$out/fence-input.txt"
cmp "$out/fence-input.txt" personal/evidence/task-914e5052f3d6/observed/fixed.txt
for mode in default experimental; do
    export PAWKO_FENCE_DIR="$out/fence-$mode"
    args=(--test version_fence)
    if [[ $mode == experimental ]]; then args+=(--features experimental-build-activation); fi
    python3 -B "$out/run_logged.py" "$out/fence-$mode.log" "$out/process-images.txt" "fence-$mode" -- \
        /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
        --manifest-path personal/shared/Cargo.toml "${args[@]}" \
        old_view_after_upgrade -- --ignored --exact --nocapture --test-threads=1
    grep -F 'test result: ok. 1 passed; 0 failed; 0 ignored' "$out/fence-$mode.log"
    exe=$(sed -n 's/.*Running tests\/version_fence.rs (\(.*\))$/\1/p' "$out/fence-$mode.log")
    test -x "$exe"
    { file "$exe"; shasum -a 256 "$exe"; otool -L "$exe"; } >> "$out/fence-images.txt"
done
if grep -Ei '(^|/)(java|javac|jvm|jni|jar|gradle|kotlinc|libjvm|libjli|gradlew)([._ -]|$)' \
        "$out"/{process-images,fence-images}.txt; then
    exit 1
fi
test -z "$(find "$CARGO_TARGET_DIR" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
echo FIRST_RECOVERY_SIGNED_MATRIX_OK
