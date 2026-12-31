#!/bin/sh
# Pinned independent Head snapshot, isolated test signer, offline builder.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_DIRECTORY' >&2; exit 2; }
case "$1" in /private/tmp/*) ;; *) echo 'canonical /private/tmp output required' >&2; exit 2;; esac
root=$(git rev-parse --show-toplevel)
common=/private/tmp/pawko-e8-common
[ ! -e "$common" ] || { echo 'independent snapshot path already exists' >&2; exit 2; }
job=$(mktemp -d /private/tmp/pawko-e8-binding.XXXXXXXX); job=$(cd "$job" && pwd -P)
cleanup() { status=$?; trap - EXIT HUP INT TERM; rm -rf "$common" "$job"; exit "$status"; }
trap cleanup EXIT HUP INT TERM
mkdir "$common"
git archive 11ae7d7a80f87de76c39714821f11cdd0640ecbb shared/album | tar -x -C "$common"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"} CARGO_TARGET_DIR=${PAWKO_E8_TARGET:-"$job/target"} CARGO_INCREMENTAL=0 TMPDIR="$job"
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
probe_tree=$(/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked --manifest-path "$root/personal/evidence/task-e8f0e3bf2ca3/Cargo.toml" -e features -i serde_json)
case "$probe_tree" in *preserve_order*) echo 'probe unexpectedly enables preserve_order' >&2; exit 1;; esac
native_tree=$(/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" -e features -i serde_json)
case "$native_tree" in *preserve_order*) ;; *) echo 'native preserve_order feature missing' >&2; exit 1;; esac
printf 'JSON_FEATURES probe=off native=on\n'
/usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$root/personal/evidence/task-e8f0e3bf2ca3/Cargo.toml" --no-run --message-format=json > "$job/cargo.jsonl"
PAWKO_E8_SIGNER_EXE=$(python3 - "$job/cargo.jsonl" <<'PY2'
import json,sys
rows=[json.loads(x) for x in open(sys.argv[1])]
print(next(r['executable'] for r in rows if r.get('reason')=='compiler-artifact' and r['target']['name']=='pawko_build_binding_probe' and r.get('executable')))
PY2
)
export PAWKO_E8_SIGNER_EXE
/usr/bin/file "$PAWKO_E8_SIGNER_EXE"
/usr/bin/shasum -a 256 "$PAWKO_E8_SIGNER_EXE" "$root/personal/evidence/task-e8f0e3bf2ca3/Cargo.lock"
/usr/bin/otool -L "$PAWKO_E8_SIGNER_EXE"
/usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$root/personal/evidence/task-e8f0e3bf2ca3/Cargo.toml" -- --nocapture
[ ! -e "$1" ] || { echo 'output path exists' >&2; exit 2; }
mkdir "$1"; out=$(cd "$1" && pwd -P)
export PAWKO_E8_NATIVE_TARGET=${PAWKO_E8_NATIVE_TARGET:-"$job/native-target"}
PAWKO_E8_QUEUE_MODE=nopreserve "$root/personal/evidence/task-e8f0e3bf2ca3/build-loss.sh" "$out/nopreserve"
PAWKO_E8_QUEUE_MODE=preserve "$root/personal/evidence/task-e8f0e3bf2ca3/build-loss.sh" "$out/preserve"

PAWKO_E8_QUEUE_MODE=legacy "$root/personal/evidence/task-e8f0e3bf2ca3/build-loss.sh" "$out/legacy"
