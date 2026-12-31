#!/bin/sh
# Synthetic only; uses already-authorized model and offline build assets.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_EVIDENCE_DIRECTORY' >&2; exit 2; }
case "$1" in /*) ;; *) echo 'absolute evidence directory required' >&2; exit 2;; esac
[ ! -e "$1" ] || { echo 'evidence path exists' >&2; exit 1; }
root=$(git rev-parse --show-toplevel)
model=/private/tmp/pawko-minicpmo45.ozo6uq8m/weights/MiniCPM-o-4_5-Q4_0.gguf
server=/Users/gouzi/.cache/lm-studio/extensions/backends/llama.cpp-mac-arm64-apple-metal-advsimd-2.86.1/llama-server
fixture=${PAWKO_REPLAY_SOURCE:-/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161}
prior="$root/personal/evidence/task-d4c94dd59161/observed/run3-create.json"
export PAWKO_PERSONAL_ROOT="$root/personal" PYTHONDONTWRITEBYTECODE=1
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
free=$(memory_pressure | awk '/System-wide memory free percentage/{gsub(/%/,"",$NF);print $NF}')
[ -n "$free" ] && [ "$free" -ge 30 ] || { echo 'insufficient measured model headroom' >&2; exit 1; }
check() { [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ] || { echo "input digest mismatch: $1" >&2; exit 1; }; }
check "$server" fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19
check "$model" 0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947
[ "$(git -C /tmp/pawko-nsh-v08-100/nsh-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
/Users/gouzi/.local/bin/docker image inspect bbf0c3acf77c >/dev/null
mkdir "$1"; out=$(cd "$1" && pwd -P); job=$(mktemp -d /tmp/pawko-n08-model.XXXXXXXX); job=$(cd "$job" && pwd -P)
claimed=0; activated=0; exe=''
phase() { PAWKO_N08_DIR="$job/install-job" PAWKO_N08_MODEL=1 PAWKO_N08_PHASE="$1" /usr/bin/sandbox-exec -f "$job/page.sb" "$exe" --ignored --exact offline_n08::n08_offline_phase --nocapture; }
cleanup() {
 status=$?; trap - EXIT HUP INT TERM
 if [ "$status" -ne 0 ] && [ -f "$job/cargo.jsonl" ]; then cp "$job/cargo.jsonl" "$out/cargo.jsonl"; fi
 if [ "$status" -ne 0 ] && [ "$claimed" -eq 1 ] && [ "$activated" -eq 0 ] && [ -n "$exe" ]; then phase failure || echo 'failure-state check also failed' >&2; fi
 if [ "$status" -ne 0 ] && [ -d "$job/install-job/install/trust" ]; then
  cp -R "$job/install-job/install/trust" "$out/trust"
  for suffix in '' -wal -shm; do
   [ ! -f "$job/install-job/install/state.sqlite$suffix" ] || cp "$job/install-job/install/state.sqlite$suffix" "$out/failure-state.sqlite$suffix"
  done
 fi
 for item in model.json model.log model-request.json server.log v1.nshpkg v2.nshpkg root.pub; do [ ! -f "$job/install-job/$item" ] || cp "$job/install-job/$item" "$out/$item"; done
 [ ! -f "$job/source/App.tsx" ] || cp "$job/source/App.tsx" "$out/translated-App.tsx"
 [ ! -f "$job/install-job/built/build/bundle.js" ] || cp "$job/install-job/built/build/bundle.js" "$out/generated-bundle.js"
 [ ! -f "$job/install-job/v1.sha256" ] || cp "$job/install-job/v1.sha256" "$out/v1.sha256"
 [ ! -f "$job/install-job/v2.nshpkg" ] || shasum -a 256 "$job/install-job/v2.nshpkg" > "$out/v2.sha256"
 rm -rf "$job"
 exit "$status"
}
trap cleanup EXIT HUP INT TERM
mkdir "$job/install-job"; cp "$fixture/bundle-1.js" "$job/install-job/bundle-1.js"; cp "$fixture/capabilities.json" "$job/install-job/capabilities.json"
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo test --offline --locked --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" --test resource_limit --no-run --message-format=json > "$job/cargo.jsonl"
python3 - "$job" <<'PY'
import glob,json,os,sys
job=sys.argv[1]
records=[json.loads(line) for line in open(job+'/cargo.jsonl')]
matches=[r['executable'] for r in records if r.get('reason')=='compiler-artifact' and r['target']['name']=='resource_limit' and r.get('executable')]
if not matches:
    matches=[p for p in glob.glob(job+'/target/debug/deps/resource_limit-*') if os.path.isfile(p) and os.access(p,os.X_OK)]
    print('cargo executable fallback candidates:',len(matches),file=sys.stderr)
if len(matches)!=1: raise SystemExit('expected exactly one resource_limit test executable')
exe=matches[0]
profile='(version 1)\n(allow default)\n(deny network* (remote ip))\n(deny process-exec (require-not (literal '+json.dumps(exe)+')))\n(deny file-read* (subpath "/Users/gouzi"))\n(deny file-write* (require-not (subpath '+json.dumps(job)+')))\n'
open(job+'/page.sb','w').write(profile); open(job+'/executable','w').write(exe)
PY
exe=$(cat "$job/executable")
for stage in seed rename queue claim; do phase "$stage"; done
claimed=1
# Only localhost sockets are allowed; all other network operations are denied by default.
model_profile="(version 1)(deny default)(allow file-read*)(allow file-write* (subpath \"$job\"))(allow process*)(deny process-exec (regex #\"/(java|javac|jar|jpackage|gradle|kotlinc)$\"))(allow sysctl-read)(allow mach-lookup)(allow signal)(allow ipc-posix-shm*)(allow network-inbound (local ip \"localhost:*\"))(allow network-outbound (remote ip \"localhost:*\"))"
HOME="$job" /usr/bin/sandbox-exec -p "$model_profile" /usr/bin/python3 "$root/personal/evidence/task-7acb4500b313/model_revision.py" --server "$server" --model "$model" --prior "$prior" --job "$job/install-job" > "$job/install-job/model.log" 2>&1
cat "$job/install-job/model.log"
/usr/bin/sandbox-exec -p "(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #\"/(java|javac|jar|jpackage|gradle|kotlinc)$\"))(deny file-write* (require-not (subpath \"$job\")))" /usr/bin/python3 "$root/personal/evidence/task-7acb4500b313/compile_revision.py" "$job/install-job/model.json" "$job/source"
mkdir "$job/install-job/built"; chmod 777 "$job/install-job/built"
/Users/gouzi/.local/bin/docker run --rm --pull=never --network none --read-only --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m --mount "type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly" --mount "type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly" --mount "type=bind,src=$job/source,dst=/input,readonly" --mount "type=bind,src=$job/install-job/built,dst=/output" --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache --env NSH_TSC=/compiler/package/lib/tsc bbf0c3acf77c /bin/sh -c 'cp -R /input /tmp/app && /tool/bin/nsh check /tmp/app --offline && /tool/bin/nsh build /tmp/app --offline -o /output/build'
phase sign
phase resume
activated=1
phase final
printf 'MODEL_REVISION completed; memory free before model %s%%\n' "$free"
