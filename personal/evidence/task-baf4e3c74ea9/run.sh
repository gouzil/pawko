#!/bin/sh
# Synthetic test fixture only. Does not start a platform host or use real data.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_DIRECTORY' >&2; exit 2; }
case "$1" in /*) ;; *) echo 'absolute output required' >&2; exit 2;; esac
root=$(git rev-parse --show-toplevel)
mkdir -m 700 "$1"
job=$(cd "$1" && pwd)
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_TARGET_DIR="$root/build/task-baf4e3c74ea9-target" CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
mkdir "$job/source" "$job/output";chmod 755 "$job" "$job/source";chmod 777 "$job/output"
cp "$root/personal/nsh_split_fixture/App.tsx" "$root/personal/nsh_split_fixture/Revised.tsx" "$root/personal/nsh_split_fixture/App.test.tsx" "$root/personal/nsh_split_fixture/split.ts" "$root/personal/nsh_split_fixture/page.tsx" "$root/personal/nsh_split_fixture/tsconfig.json" "$job/source/"
python3 - "$root/personal/nsh_split_fixture/nsh.json" "$job/source/nsh.json" <<'PY'
import json,sys
x=json.load(open(sys.argv[1]));x['id']='com.example.startup-recovery';open(sys.argv[2],'w').write(json.dumps(x))
PY
/Users/gouzi/.local/bin/docker run --rm --pull=never --network none --read-only --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m --mount type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly --mount type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly --mount type=bind,src="$job/source",dst=/input,readonly --mount type=bind,src="$job/output",dst=/output --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache --env NSH_TSC=/compiler/package/lib/tsc bbf0c3acf77c /bin/sh -c 'cp -R /input /tmp/app && /tool/bin/nsh check /tmp/app --offline && /tool/bin/nsh test /tmp/app --offline && /tool/bin/nsh build /tmp/app --offline -o /output/build'
export PAWKO_STARTUP_DIR="$job/installations" PAWKO_SAFE_BUNDLE="$job/output/build/bundle.js" PAWKO_SAFE_CAPABILITIES="$job/output/build/capabilities.json"
cd "$root"
/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo test --offline --manifest-path personal/shared/Cargo.toml --features startup-test --test startup_failures -- --ignored --exact startup_failures_and_recovery --test-threads=1 --nocapture
