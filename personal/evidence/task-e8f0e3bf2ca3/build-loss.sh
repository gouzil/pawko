#!/bin/sh
# Real isolated builder lost receipt; no model inference or experimental enable.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: build-loss.sh NEW_ABSOLUTE_OUTPUT_DIRECTORY' >&2; exit 2; }
case "$1" in /private/tmp/*) ;; *) echo 'canonical /private/tmp output required' >&2; exit 2;; esac
[ ! -e "$1" ] || exit 2
root=$(git rev-parse --show-toplevel)
fixture=${PAWKO_REPLAY_SOURCE:-/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161}
model="$root/personal/evidence/task-7acb4500b313/observed/success/model.json"
[ "$(shasum -a 256 "$model" | cut -d' ' -f1)" = ed57ada7eab3fb1e75329bbaf758ab44d46110990d5cbaa641cebef8cbeac2dd ]
[ "$(git -C /tmp/pawko-nsh-v08-100/nsh-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
/Users/gouzi/.local/bin/docker image inspect bbf0c3acf77c >/dev/null
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"} PYTHONDONTWRITEBYTECODE=1 PAWKO_PERSONAL_ROOT="$root/personal"
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
mkdir "$1"; out=$(cd "$1" && pwd -P); job=$(mktemp -d /private/tmp/pawko-e8-builder.XXXXXXXX); job=$(cd "$job" && pwd -P)
builder=''
cleanup() { status=$?; trap - EXIT HUP INT TERM; if [ -n "$builder" ]; then kill "$builder" 2>/dev/null || :; wait "$builder" 2>/dev/null || :; fi; [ ! -f "$job/builder.log" ] || cp "$job/builder.log" "$out/builder.log"; [ ! -f "$job/install-job/build-record.json" ] || cp "$job/install-job/build-record.json" "$out/build-record.json"; rm -rf "$job"; exit "$status"; }
trap cleanup EXIT HUP INT TERM
mkdir "$job/install-job" "$job/signer-only"
chmod 700 "$job/signer-only"
cp "$fixture/bundle-1.js" "$job/install-job/bundle-1.js"
cp "$fixture/capabilities.json" "$job/install-job/capabilities.json"
cp "$model" "$job/install-job/model.json"
export CARGO_TARGET_DIR=${PAWKO_E8_NATIVE_TARGET:-"$job/target"} TMPDIR="$job"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo test --offline --locked --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" --test resource_limit --no-run --message-format=json > "$job/cargo.jsonl"
python3 - "$job" <<'PY'
import json,sys
job=sys.argv[1]; rows=[json.loads(line) for line in open(job+'/cargo.jsonl')]
exe=next(r['executable'] for r in rows if r.get('reason')=='compiler-artifact' and r['target']['name']=='resource_limit' and r.get('executable'))
p='(version 1)\n(allow default)\n(deny network* (remote ip))\n(deny process-exec (require-not (literal '+json.dumps(exe)+')))\n(deny file-read* (subpath "/Users/gouzi"))\n(deny file-read* (subpath '+json.dumps(job+'/signer-only')+'))\n(deny file-write* (require-not (subpath '+json.dumps(job)+')))\n'
open(job+'/page.sb','w').write(p); open(job+'/executable','w').write(exe)
PY
exe=$(cat "$job/executable")
phase() { PAWKO_N08_DIR="$job/install-job" PAWKO_N08_MODEL=1 PAWKO_N08_INTERRUPTED=1 PAWKO_N08_PHASE="$1" /usr/bin/sandbox-exec -f "$job/page.sb" "$exe" --ignored --exact offline_n08::n08_offline_phase --nocapture; }
phase seed
mv "$job/install-job/root.secret" "$job/install-job/release.secret" "$job/signer-only/"
profile="(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #\"/(java|javac|jar|jpackage|gradle|kotlinc)$\"))(deny file-read* (subpath \"$job/signer-only\"))(deny file-write* (require-not (subpath \"$job\")))"
if /usr/bin/sandbox-exec -p "$profile" /bin/cat "$job/signer-only/root.secret" >/dev/null 2>&1; then echo 'signer key unexpectedly readable' >&2; exit 1; fi
printf 'SIGNER_ISOLATION builder sandbox denied test root read; page sandbox denies signer directory\n'
phase rename
[ -n "${PAWKO_E8_SIGNER_EXE:-}" ] || { echo 'controlled signer test executable missing' >&2; exit 1; }
if [ "${PAWKO_E8_QUEUE_MODE:-nopreserve}" = preserve ] || [ "${PAWKO_E8_QUEUE_MODE:-nopreserve}" = legacy ]; then phase queue; fi
HOME="$job" /usr/bin/sandbox-exec -p "$profile" /usr/bin/python3 "$root/personal/evidence/task-3e584a018c3b/builder.py" --job "$job/install-job" --root "$root" > "$job/builder.log" 2>&1 &
builder=$!
HOME="$job" /usr/bin/sandbox-exec -p "$profile" /usr/bin/python3 "$root/personal/evidence/task-3e584a018c3b/client.py" "$job/install-job" ready
if [ "${PAWKO_E8_QUEUE_MODE:-nopreserve}" = preserve ] || [ "${PAWKO_E8_QUEUE_MODE:-nopreserve}" = legacy ]; then
 if [ "${PAWKO_E8_QUEUE_MODE:-nopreserve}" = legacy ]; then
  fixture_profile="(version 1)(allow default)(deny network* (remote ip))(deny process-exec (require-not (literal \"$PAWKO_E8_SIGNER_EXE\")))(deny file-read* (subpath \"/Users/gouzi\"))(deny file-read* (subpath \"$job/signer-only\"))(deny file-write* (require-not (subpath \"$job\")))"
  PAWKO_E8_EXTERNAL_JOB="$job/install-job" /usr/bin/sandbox-exec -p "$fixture_profile" "$PAWKO_E8_SIGNER_EXE" --ignored --exact tests::legacy_request_fixture --nocapture
 fi
 phase claim
else
 queue_profile="(version 1)(allow default)(deny network* (remote ip))(deny process-exec (require-not (literal \"$PAWKO_E8_SIGNER_EXE\")))(deny file-read* (subpath \"/Users/gouzi\"))(deny file-read* (subpath \"$job/signer-only\"))(deny file-write* (require-not (subpath \"$job\")))"
 PAWKO_E8_EXTERNAL_JOB="$job/install-job" /usr/bin/sandbox-exec -p "$queue_profile" "$PAWKO_E8_SIGNER_EXE" --ignored --exact tests::lost_builder_queue_claim --nocapture
fi
HOME="$job" /usr/bin/sandbox-exec -p "$profile" /usr/bin/python3 "$root/personal/evidence/task-3e584a018c3b/client.py" "$job/install-job" build-unknown
rc=0; wait "$builder" || rc=$?; oldpid=$builder; builder=''
[ "$rc" -eq 73 ]
printf 'BUILDER_LOST_RECEIPT pid=%s exit=%s\n' "$oldpid" "$rc"
[ "$(cat "$job/install-job/builder-count")" = 1 ]
phase inspect-unknown
[ -n "${PAWKO_E8_SIGNER_EXE:-}" ] || { echo 'controlled signer test executable missing' >&2; exit 1; }
signer_profile="(version 1)(allow default)(deny network* (remote ip))(deny process-exec (require-not (literal \"$PAWKO_E8_SIGNER_EXE\")))(deny file-read* (subpath \"/Users/gouzi\"))(deny file-write* (require-not (subpath \"$job\")))"
PAWKO_E8_EXTERNAL_JOB="$job/install-job" PAWKO_E8_SIGNER_DIR="$job/signer-only" /usr/bin/sandbox-exec -p "$signer_profile" "$PAWKO_E8_SIGNER_EXE" --ignored --exact tests::lost_builder_controlled_signing --nocapture
reopen_profile="(version 1)(allow default)(deny network* (remote ip))(deny process-exec (require-not (literal \"$PAWKO_E8_SIGNER_EXE\")))(deny file-read* (subpath \"/Users/gouzi\"))(deny file-read* (subpath \"$job/signer-only\"))(deny file-write* (require-not (subpath \"$job\")))"
PAWKO_E8_EXTERNAL_JOB="$job/install-job" /usr/bin/sandbox-exec -p "$reopen_profile" "$PAWKO_E8_SIGNER_EXE" --ignored --exact tests::lost_builder_reopen --nocapture
printf 'BUILD_LOSS_RESULT controlled test signing and separate reopen completed; default host activation denied\n'
