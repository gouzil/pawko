#!/bin/sh
# Synthetic signed material only; never a production loader.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_IN_REPO_BUILD' >&2; exit 2; }
root=$(git rev-parse --show-toplevel)
case "$1" in "$root"/build/*) ;; *) echo 'output must be an absolute path under repository build' >&2; exit 2;; esac
job=$1
mkdir -m 700 "$job"
mkdir "$job/source" "$job/output" "$job/run"
chmod 755 "$job" "$job/source" "$job/run"
chmod 777 "$job/output"
source=${PAWKO_FIXTURE_DIR:-/tmp/pawko-nsh-v08-exchange.2P0kbKov/controlled-0dc76956a827}
check() { [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ] || { echo "hash mismatch: $1" >&2; exit 1; }; }
check "$source/App.tsx" ade20209e8e3d40bc6e2c1d4bab900c71b5139afd8259d9f424f91bec00c8abe
check "$source/nsh.json" 7d700c4c2f81d9d371c2cd559b5133dc2f965d5a8e3a9bf08e630a1fd576823a
check "$source/tsconfig.json" a00e28ba9f6cbc2449abc090d092fa2cb9b4c4a3e5d42b20fa39872c4d63007b
cp "$source/App.tsx" "$source/nsh.json" "$source/tsconfig.json" "$job/source/"
/Users/gouzi/.local/bin/docker run --rm --pull=never --network none --read-only --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m --mount type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly --mount type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly --mount type=bind,src="$job/source",dst=/input,readonly --mount type=bind,src="$job/output",dst=/output --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache --env NSH_TSC=/compiler/package/lib/tsc bbf0c3acf77c /bin/sh -c '! command -v java && ! command -v javac && test ! -e /usr/lib/jvm && cp -R /input /tmp/app && /tool/bin/nsh check /tmp/app --offline && /tool/bin/nsh build /tmp/app --offline -o /output/build'
check "$job/output/build/bundle.js" ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa
check "$job/output/build/capabilities.json" 03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_HOME="$root/build/task-f77315418bd4-cargo" CARGO_TARGET_DIR="$root/build/task-0dc76956a827-native-target" CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
[ "$(git -C /tmp/pawko-nsh-v08-100/nsh-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
for manifest in "$root/personal/plan_signer/Cargo.toml" "$root/personal/evidence/task-0dc76956a827/native/Cargo.toml"; do
 /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo build --offline --locked --manifest-path "$manifest"
done
signer="$CARGO_TARGET_DIR/debug/pawko-plan-test-signer"
/usr/bin/sandbox-exec -p "(version 1)(allow default)(deny network* (remote ip))(deny process-exec (require-not (literal \"$signer\")))" "$signer" "$job/output/build" "$job/material"
cmp "$job/output/build/bundle.js" "$job/material/verified-1.js"
cp "$job/output/build/capabilities.json" "$job/material/"
/Users/gouzi/.local/bin/docker run --rm --pull=never --network none --read-only --cap-drop ALL --security-opt no-new-privileges --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=64m --mount type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly --mount type=bind,src="$job/material",dst=/material,readonly --env HOME=/tmp bbf0c3acf77c /tool/bin/nsh verify /material/plan-1.nshpkg --root /material/root.pub
shasum -a 256 "$job/source/App.tsx" "$job/output/build/bundle.js" "$job/material/verified-1.js" "$job/material/plan-1.nshpkg" "$job/material/root.pub"
exe="$CARGO_TARGET_DIR/debug/nsh-personal-probe"
python3 - "$root" "$job" "$CARGO_TARGET_DIR" "$exe" <<'PY'
import sys,os,json
root,work,target,exe=sys.argv[1:];parents=[];p=root
while p.startswith('/Users/gouzi'):
 parents.append(p);p=os.path.dirname(p)
parents.append(root+'/build')
e=' '.join('(require-not (literal '+json.dumps(p)+'))' for p in parents)
profile='(version 1)\n(allow default)\n(deny network* (remote ip))\n(deny process-exec (require-not (literal '+json.dumps(exe)+')))\n(deny file-read* (require-all (subpath "/Users/gouzi") '+e+' (require-not (subpath '+json.dumps(work)+')) (require-not (subpath '+json.dumps(target)+'))))\n(deny file-write* (require-not (subpath '+json.dumps(work)+')))\n'
open(work+'/sandbox.sb','w').write(profile)
PY
export PATH=/usr/bin:/bin HOME=/nonexistent TMPDIR="$job" PAWKO_PROBE_DIR="$job/run/install" PAWKO_PACKAGE="$job/material/plan-1.nshpkg" PAWKO_ROOT="$job/material/root.pub" PAWKO_CAPS="$job/material/capabilities.json" PAWKO_EXPECTED_BUNDLE="$job/material/verified-1.js"
/usr/bin/sandbox-exec -f "$job/sandbox.sb" "$exe"
