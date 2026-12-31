#!/bin/sh
# Offline synthetic signer; private keys only live in the signer process.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: sign_android.sh NEW_ABSOLUTE_OUTPUT_DIR' >&2; exit 2; }
case "$1" in /*) ;; *) exit 2;; esac
root=$(git rev-parse --show-toplevel)
source=${PAWKO_REPLAY_SOURCE:-/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161}
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /tmp/pawko-android-signer.XXXXXXXX)
trap 'rm -rf "$job"' EXIT HUP INT TERM
export CARGO_TARGET_DIR="$job/target"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo build --offline --locked --manifest-path "$root/personal/evidence/task-e5a64a8617dd/android_signer/Cargo.toml"
exe=$(cd "$job" && pwd -P)/target/debug/pawko-handoff-signer
/usr/bin/sandbox-exec -p "(version 1)(allow default)(deny network* (remote ip))(deny process-exec (require-not (literal \"$exe\")))" "$exe" "$source" "$1"
