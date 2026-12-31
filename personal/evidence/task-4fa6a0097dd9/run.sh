#!/bin/sh
# Replays previously recorded synthetic pages; no model or network.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_DIRECTORY' >&2; exit 2; }
case "$1" in /*) ;; *) exit 2;; esac
root=$(git rev-parse --show-toplevel)
source=${PAWKO_REPLAY_SOURCE:-/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161}
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export CARGO_TARGET_DIR=${PAWKO_REPLAY_TARGET:-"$root/build/task-4fa6a0097dd9-target"}
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_INCREMENTAL=0
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
check() { [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ] || { echo "digest mismatch: $1" >&2; exit 1; }; }
check "$source/bundle-1.js" 6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9
check "$source/bundle-2.js" 4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc
mkdir -m 700 "$1"
job=$(cd "$1" && pwd -P)
mkdir -p "$job/output-1/build" "$job/output-2/build"
cp "$source/bundle-1.js" "$job/output-1/build/bundle.js"
cp "$source/bundle-2.js" "$job/output-2/build/bundle.js"
cp "$root/personal/evidence/task-d4c94dd59161/observed/run3-create.json" "$job/model-create.json"
cp "$root/personal/evidence/task-d4c94dd59161/observed/run3-revision.json" "$job/model-revision.json"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo test --offline --locked --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" --test offline_model --no-run --message-format=json > "$job/cargo.jsonl"
python3 - "$job" "$CARGO_TARGET_DIR" <<'PY'
import json, os, sys
job, target = sys.argv[1:]
records = [json.loads(x) for x in open(job+'/cargo.jsonl')]
exe = next(r['executable'] for r in records if r.get('reason') == 'compiler-artifact' and r['target']['name'] == 'offline_model' and r.get('executable'))
paths = [job, os.path.realpath(target)]
ancestors = set()
for item in paths:
    p = os.path.dirname(item)
    while p.startswith('/Users/gouzi'):
        ancestors.add(p)
        p = os.path.dirname(p)
exceptions = ' '.join('(require-not (literal '+json.dumps(p)+'))' for p in ancestors)
exceptions += ' '.join('(require-not (subpath '+json.dumps(p)+'))' for p in paths)
profile = '(version 1)\n(allow default)\n(deny network* (remote ip))\n(deny process-exec (require-not (literal '+json.dumps(exe)+')))\n(deny file-read* (require-all (subpath "/Users/gouzi") '+exceptions+'))\n(deny file-write* (require-not (subpath '+json.dumps(job)+')))\n'
open(job+'/sandbox.sb','w').write(profile)
open(job+'/executable','w').write(exe)
PY
exe=$(cat "$job/executable")
export HOME=/nonexistent TMPDIR="$job" PAWKO_REPLAY_DIR="$job" PATH=/usr/bin:/bin
/usr/bin/sandbox-exec -f "$job/sandbox.sb" "$exe" --ignored --exact signed_pages_without_model --nocapture
