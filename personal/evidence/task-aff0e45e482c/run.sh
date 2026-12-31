#!/bin/bash
set -euo pipefail
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_OUTPUT_DIRECTORY' >&2; exit 2; }
[ ! -e "$1" ] || { echo 'output already exists' >&2; exit 2; }
mkdir -p "$1"
out=$(cd "$1" && pwd -P)
root=$(git rev-parse --show-toplevel)
export CARGO_HOME=${PAWKO_CARGO_HOME:-/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo}
export CARGO_TARGET_DIR=${PAWKO_AFF_TARGET:-"$out/target"} CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
manifest="$root/personal/evidence/task-aff0e45e482c/native/Cargo.toml"
PAWKO_AFF_JOB="$out/default-job" /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" --test protected_reopen -- --nocapture 2>&1 | tee "$out/default.log"
PAWKO_AFF_JOB="$out/experimental-job" /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" --features experimental --test protected_reopen -- --nocapture 2>&1 | tee "$out/experimental.log"
/usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$root/personal/shared/Cargo.toml" --lib 2>&1 | tee "$out/shared.log"
