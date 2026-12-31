#!/bin/sh
# Read-only shared source snapshot, no merge or platform activity.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run-registry.sh NEW_ABSOLUTE_OUTPUT_DIRECTORY' >&2; exit 2; }
case "$1" in /*) ;; *) echo 'absolute output required' >&2; exit 2;; esac
root=$(git rev-parse --show-toplevel)
[ "$(git rev-parse 408a834)" = 408a834d08a3692ddb4300f018ebc10963811d94 ] || { echo 'unexpected shared revision' >&2; exit 1; }
mkdir -m 700 "$1"
git archive 408a834d08a3692ddb4300f018ebc10963811d94 shared/album/src/services.rs | tar -x -C "$1"
chmod a-w "$1/shared/album/src/services.rs"
cp "$root/personal/evidence/task-85453bb3a675/registry_probe.rs" "$1/probe.rs"
ln -s "$1/shared/album/src/services.rs" "$1/services.rs"
ln -s "$root/personal/policy.rs" "$1/policy.rs"
env -u RUSTC_WRAPPER -u RUSTC_WORKSPACE_WRAPPER -u CARGO_BUILD_RUSTC_WRAPPER -u CC -u CXX CARGO_INCREMENTAL=0 /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc --edition 2024 --test "$1/probe.rs" -o "$1/probe"
"$1/probe"
