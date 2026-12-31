#!/bin/sh
# One fixed synthetic page; real NSH engines, no network or model.
set -eu
root=$(git rev-parse --show-toplevel)
source=${PAWKO_REPLAY_SOURCE:-/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161}
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /tmp/pawko-n07-limits.XXXXXXXX)
trap 'rm -rf "$job"' EXIT HUP INT TERM
job=$(cd "$job" && pwd -P)
for mode in success failure; do
 mkdir "$job/$mode"
 cp "$source/bundle-1.js" "$job/$mode/bundle.js"
 cp "$source/capabilities.json" "$job/$mode/capabilities.json"
done
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo test --offline --locked --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" --test resource_limit --no-run --message-format=json > "$job/cargo.jsonl"
python3 - "$job" <<'PY'
import json, sys
job = sys.argv[1]
records = [json.loads(line) for line in open(job+'/cargo.jsonl')]
exe = next(r['executable'] for r in records if r.get('reason') == 'compiler-artifact' and r['target']['name'] == 'resource_limit' and r.get('executable'))
profile = '(version 1)\n(allow default)\n(deny network* (remote ip))\n(deny process-exec (require-not (literal '+json.dumps(exe)+')))\n(deny file-read* (subpath "/Users/gouzi"))\n(deny file-write* (require-not (subpath '+json.dumps(job)+')))\n'
open(job+'/sandbox.sb','w').write(profile)
open(job+'/executable','w').write(exe)
PY
exe=$(cat "$job/executable")
printf "RUNNER pid=%s parent=%s\n" "$$" "$PPID"
/usr/bin/file "$exe"
/usr/bin/shasum -a 256 "$exe" "$root/personal/evidence/task-d4c94dd59161/native/Cargo.lock"
/usr/bin/otool -L "$exe"
export HOME=/nonexistent PATH=/usr/bin:/bin
for mode in success failure; do
 for testname in restart_owner_after_timeout restart_recovery_after_timeout restart_verify_business_deduplication; do
  PAWKO_N07_DIR="$job/$mode" PAWKO_REVOKE_CASE="$mode" /usr/bin/sandbox-exec -f "$job/sandbox.sb" "$exe" --ignored --exact "$testname" --nocapture
 done
done
