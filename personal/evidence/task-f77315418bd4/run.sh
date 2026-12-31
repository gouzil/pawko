#!/bin/sh
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_IN_REPO_BUILD' >&2; exit 2; }
root=$(git rev-parse --show-toplevel)
case "$1" in "$root"/build/*) ;; *) echo 'output must be an absolute path under repository build' >&2; exit 2;; esac
job=$1
mkdir -m 700 "$job"
mkdir "$job/source"
source="$root/build/task-7c98347146e3-source/source-1"
[ "$(shasum -a 256 "$source/App.tsx" | cut -d' ' -f1)" = ade20209e8e3d40bc6e2c1d4bab900c71b5139afd8259d9f424f91bec00c8abe ]
cp "$source/App.tsx" "$source/nsh.json" "$source/tsconfig.json" "$job/source/"
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_HOME="$root/build/task-f77315418bd4-cargo" CARGO_TARGET_DIR="$root/build/task-f77315418bd4-target" CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
[ "$(git -C /tmp/pawko-nsh-v08-100/nsh-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo build --offline --locked --manifest-path "$root/personal/evidence/task-f77315418bd4/native/Cargo.toml"
exe="$CARGO_TARGET_DIR/debug/nsh-personal-probe"
python3 - "$root" "$job" "$CARGO_TARGET_DIR" "$exe" <<'PY'
import sys,os,json
root,work,target,exe=sys.argv[1:];parents=[];p=root
while p.startswith('/Users/gouzi'):
 parents.append(p);p=os.path.dirname(p)
parents.append(root+'/build')
excepts=' '.join('(require-not (literal '+json.dumps(p)+'))' for p in parents)
profile='(version 1)\n(allow default)\n(deny network* (remote ip))\n(deny process-exec (require-not (literal '+json.dumps(exe)+')))\n(deny file-read* (require-all (subpath "/Users/gouzi") '+excepts+' (require-not (subpath '+json.dumps(work)+')) (require-not (subpath '+json.dumps(target)+'))))\n(deny file-write* (require-not (subpath '+json.dumps(work)+')))\n'
open(work+'/sandbox.sb','w').write(profile)
PY
export PATH=/usr/bin:/bin HOME=/nonexistent TMPDIR="$job" PAWKO_PROBE_DIR="$job/install" PAWKO_PAGE_SOURCE="$job/source/App.tsx"
/usr/bin/sandbox-exec -f "$job/sandbox.sb" "$exe"
