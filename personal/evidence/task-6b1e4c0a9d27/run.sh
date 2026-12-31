#!/bin/sh
# Continuous N08 acceptance: real local model + official NSH tools + synthetic
# keys/installation only. Output must be a new absolute path under build/.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_IN_REPO_BUILD' >&2; exit 2; }
root=$(git rev-parse --show-toplevel)
case "$1" in "$root"/build/*) ;; *) echo 'output must be an absolute path under repository build' >&2; exit 2;; esac
[ ! -e "$1" ] || { echo 'output already exists' >&2; exit 1; }
PAWKO_DOCKER=$(command -v docker)
toolchain=$(dirname "$(rustup which --toolchain stable rustc)")
export PAWKO_DOCKER
export PATH="$toolchain:/usr/bin:/bin:/usr/sbin:/sbin" RUSTC="$toolchain/rustc"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"${CARGO_HOME:-$HOME/.cargo}"}
export CARGO_TARGET_DIR=${PAWKO_ACT_TARGET:-"$root/build/task-6b1e4c0a9d27-target"}
export CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
[ -d "$CARGO_HOME/registry" ] || { echo "offline cargo cache missing: $CARGO_HOME (set PAWKO_CARGO_HOME)" >&2; exit 1; }
free=$(memory_pressure | awk '/System-wide memory free percentage/{gsub(/%/,"",$NF);print $NF}')
[ -n "$free" ] && [ "$free" -ge 30 ] || { echo 'insufficient measured model headroom' >&2; exit 1; }
: "${PAWKO_OFFLINE_SERVER:?set the fixed local llama-server path}"
: "${PAWKO_OFFLINE_MODEL:?set the fixed local MiniCPM-o GGUF path}"
export PAWKO_OFFLINE_SERVER PAWKO_OFFLINE_MODEL
export NO_PROXY=127.0.0.1,localhost no_proxy=127.0.0.1,localhost
export PAWKO_OFFLINE_DIR="$1" PAWKO_PERSONAL_ROOT="$root/personal" PYTHONDONTWRITEBYTECODE=1
check() { [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ] || { echo "input digest mismatch: $1" >&2; exit 1; }; }
check "$PAWKO_OFFLINE_SERVER" fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19
check "$PAWKO_OFFLINE_MODEL" 0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947
[ "$(git -C /tmp/pawko-nsh-v08-100/nsh-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ] || { echo 'NSH source revision mismatch' >&2; exit 1; }
[ -x /tmp/pawko-nsh-v08-100/linux/nsh/bin/nsh ] || { echo 'NSH tool missing' >&2; exit 1; }
[ -d /tmp/pawko-nsh-v08-100/typescript-linux-arm64/package/lib ] || { echo 'NSH compiler missing' >&2; exit 1; }
out=$1
logdir=$(mktemp -d "${TMPDIR:-/tmp}/pawko-n08-logs.XXXXXX")
trap 'rm -rf "$logdir"' EXIT
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|jlink|javadoc|javap|javaw|ant|gradle|gradlew|kotlinc|kotlin)$"))'
manifest="$root/personal/evidence/task-6b1e4c0a9d27/native/Cargo.toml"
# Compile offline first; the test itself launches the fixed local model worker,
# isolated docker NSH build, and sandboxed Headless page phases.
/usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" \
  --features experimental --test n08_flow --no-run >"$logdir/compile.log" 2>&1 || { cat "$logdir/compile.log"; exit 1; }
cat "$logdir/compile.log"
# The model worker needs its own loopback socket; it starts the fixed local
# llama-server on 127.0.0.1. Page phases are separately re-executed by the test
# under sandbox-exec with IP denied.
cargo test --offline --locked --manifest-path "$manifest" \
  --features experimental --test n08_flow -- --ignored --exact continuous_offline_recovery --test-threads=1 --nocapture >"$logdir/flow.log" 2>&1 || { cat "$logdir/flow.log"; [ -d "$out" ] && cp "$logdir/flow.log" "$out/flow.log" || true; exit 1; }
cat "$logdir/flow.log"
cp "$logdir/compile.log" "$out/compile.log"
cp "$logdir/flow.log" "$out/flow.log"
echo "N08_FLOW_OK $out"
