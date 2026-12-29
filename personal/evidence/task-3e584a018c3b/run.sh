#!/bin/sh
# Synthetic build-completed/no-receipt interruption; no model inference.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_EVIDENCE_DIRECTORY' >&2; exit 2; }
case "$1" in /*) ;; *) echo 'absolute evidence directory required' >&2; exit 2;; esac
[ ! -e "$1" ] || { echo 'evidence path exists' >&2; exit 1; }
root=$(git rev-parse --show-toplevel)
fixture=${PAWKO_REPLAY_SOURCE:-/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161}
model="$root/personal/evidence/task-7acb4500b313/observed/success/model.json"
[ "$(shasum -a 256 "$model" | cut -d' ' -f1)" = ed57ada7eab3fb1e75329bbaf758ab44d46110990d5cbaa641cebef8cbeac2dd ]
[ "$(git -C /tmp/pawko-nsh-v08-100/nsh-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
/Users/gouzi/.local/bin/docker image inspect bbf0c3acf77c >/dev/null
export PAWKO_PERSONAL_ROOT="$root/personal" PYTHONDONTWRITEBYTECODE=1
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
mkdir "$1"; out=$(cd "$1" && pwd -P); job=$(mktemp -d /tmp/pawko-n08-uncertain.XXXXXXXX); job=$(cd "$job" && pwd -P)
builder=''; exe=''; claimed=0; activated=0
phase() { PAWKO_N08_DIR="$job/install-job" PAWKO_N08_MODEL=1 PAWKO_N08_INTERRUPTED=1 PAWKO_N08_PHASE="$1" /usr/bin/sandbox-exec -f "$job/page.sb" "$exe" --ignored --exact offline_n08::n08_offline_phase --nocapture; }
cleanup() {
 status=$?; trap - EXIT HUP INT TERM
 if [ -n "$builder" ]; then kill "$builder" 2>/dev/null || :; wait "$builder" 2>/dev/null || :; fi
 if [ "$status" -ne 0 ] && [ "$claimed" -eq 1 ] && [ "$activated" -eq 0 ] && [ -n "$exe" ]; then phase failure || echo 'failure-state check also failed' >&2; fi
 for item in builder-crashed.txt builder-restarted.txt preapproval.txt; do [ ! -f "$job/$item" ] || cp "$job/$item" "$out/$item"; done
 for item in root.pub v1.nshpkg v2.nshpkg v1.sha256 builder-count build-record.json reconciled.json counts.json; do [ ! -f "$job/install-job/$item" ] || cp "$job/install-job/$item" "$out/$item"; done
 [ ! -f "$job/install-job/source/App.tsx" ] || cp "$job/install-job/source/App.tsx" "$out/translated-App.tsx"
 [ ! -f "$job/install-job/built/build/bundle.js" ] || cp "$job/install-job/built/build/bundle.js" "$out/generated-bundle.js"
 rm -rf "$job"; exit "$status"
}
trap cleanup EXIT HUP INT TERM
mkdir "$job/install-job"
cp "$fixture/bundle-1.js" "$job/install-job/bundle-1.js"
cp "$fixture/capabilities.json" "$job/install-job/capabilities.json"
cp "$model" "$job/install-job/model.json"
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo test --offline --locked --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" --test resource_limit --no-run --message-format=json > "$job/cargo.jsonl"
python3 - "$job" <<'PY'
import glob,json,os,sys
job=sys.argv[1]; rows=[json.loads(x) for x in open(job+'/cargo.jsonl')]
paths=[r['executable'] for r in rows if r.get('reason')=='compiler-artifact' and r['target']['name']=='resource_limit' and r.get('executable')]
if not paths: paths=[p for p in glob.glob(job+'/target/debug/deps/resource_limit-*') if os.path.isfile(p) and os.access(p,os.X_OK)]
if len(paths)!=1: raise SystemExit('expected exactly one test executable')
exe=paths[0]; profile='(version 1)\n(allow default)\n(deny network* (remote ip))\n(deny process-exec (require-not (literal '+json.dumps(exe)+')))\n(deny file-read* (subpath "/Users/gouzi"))\n(deny file-write* (require-not (subpath '+json.dumps(job)+')))\n'
open(job+'/page.sb','w').write(profile); open(job+'/executable','w').write(exe)
PY
exe=$(cat "$job/executable")
profile="(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #\"/(java|javac|jar|jpackage|gradle|kotlinc)$\"))(deny file-write* (require-not (subpath \"$job\")))"
client() { HOME="$job" /usr/bin/sandbox-exec -p "$profile" /usr/bin/python3 "$root/personal/evidence/task-3e584a018c3b/client.py" "$job/install-job" "$1"; }
start_builder() {
 HOME="$job" /usr/bin/sandbox-exec -p "$profile" /usr/bin/python3 "$root/personal/evidence/task-3e584a018c3b/builder.py" --job "$job/install-job" --root "$root" > "$job/$1" 2>&1 &
 builder=$!
 client ready
}
for stage in seed rename queue; do phase "$stage"; done
start_builder builder-crashed.txt
crashpid=$builder
phase claim
claimed=1
client build-unknown
rc=0; wait "$builder" || rc=$?; builder=''
[ "$rc" -eq 73 ]
printf 'BUILDER_CRASHED pid=%s exit=%s before receipt\n' "$crashpid" "$rc"
[ "$(cat "$job/install-job/builder-count")" = 1 ]
phase inspect-unknown
rm "$job/install-job/builder.sock"
start_builder builder-restarted.txt
[ "$builder" != "$crashpid" ]
printf 'BUILDER_RESTARTED pid=%s no request redelivered\n' "$builder"
phase inspect-unknown
if phase sign > "$job/preapproval.txt" 2>&1; then echo 'unapproved result was signed' >&2; exit 1; fi
printf 'PREAPPROVAL_BLOCKED unknown result not signed\n'
phase inspect-unknown
HOME="$job" /usr/bin/sandbox-exec -p "$profile" /usr/bin/python3 "$root/personal/evidence/task-3e584a018c3b/reconcile.py" "$job/install-job"
printf 'approved-after-reconciliation' > "$job/install-job/synthetic-approval"
printf '%s' "$$" > "$job/install-job/approval.pid"
printf 'TEST_APPROVAL pid=%s count=1 after reconciliation\n' "$$"
phase sign
phase resume
activated=1
phase final
phase late
HOME="$job" /usr/bin/sandbox-exec -p "$profile" /usr/bin/python3 "$root/personal/evidence/task-3e584a018c3b/audit.py" "$job/install-job"
kill "$builder"; wait "$builder" 2>/dev/null || :; builder=''
[ "$(cat "$job/install-job/builder-count")" = 1 ]
cat "$job/builder-crashed.txt"
printf 'N08 interrupted build result reconciled and enabled once\n'
