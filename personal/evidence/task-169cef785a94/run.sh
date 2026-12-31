#!/bin/bash
# Offline test host only. All mutable installation data belongs to this run.
set -euo pipefail
[[ $# == 1 && "$1" == /private/tmp/* && ! -e "$1" ]] || { echo 'expected a new /private/tmp directory' >&2; exit 2; }
mkdir -m 700 "$1"
job=$(cd "$1" && pwd -P)
root=$(git rev-parse --show-toplevel)
cd "$root"
export PAWKO_REPLAY_TARGET="$job/target" PAWKO_REPLAY_SOURCE="$job/source"
export PAWKO_CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export PAWKO_CLEANUP_CYCLES=1
export CARGO_NET_OFFLINE=true
unset PAWKO_BUILD_GUARD RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER
mkdir "$job/source"
for n in 1 2; do
  cp "$root/build/task-d4c94dd59161-live3/output-$n/build/bundle.js" "$job/source/bundle-$n.js"
done
# The existing runner checks both bundle digests before it signs or executes anything.
personal/evidence/task-aeb165eb6b57/run.sh "$job/install" > "$job/result.log" 2>&1 &
runner=$!
while kill -0 "$runner" 2>/dev/null; do
  pid=$(awk '/^CROSS_PHASE reopen pid=/ {split($3,a,"=");print a[2]}' "$job/result.log" 2>/dev/null || true)
  if [[ "$pid" =~ ^[0-9]+$ ]]; then
    /usr/sbin/lsof -p "$pid" -a -d txt -Fn > "$job/process.txt" || true
    break
  fi
  sleep 0.2
done
wait "$runner"
grep -F "$(cat "$job/install/executable")" "$job/process.txt" >/dev/null
exe=$(cat "$job/install/executable")
manifest=personal/evidence/task-d4c94dd59161/native/Cargo.toml
export CARGO_HOME="$PAWKO_CARGO_HOME" CARGO_TARGET_DIR="$PAWKO_REPLAY_TARGET"
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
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
grep -F 'CYCLES_OK' "$job/result.log"
[ "$(grep -c '^test result: ok. 1 passed;' "$job/result.log")" -eq 3 ]

if grep -Ei '(^|/)(libjvm|java|javac|gradle|gradlew|jni|jvm|kotlin|kotlinc|libjli)([._ -]|$)' "$job/dependencies.txt" "$job/artifacts.txt" "$job/process.txt"; then
  exit 1
fi
