#!/bin/sh
set -eu
root=$(pwd)
[ "$(git -C "$root/build/nsh-mac-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
out=$(mktemp -d "$root/build/nsh-headless-android.XXXXXX")
mkdir -p "$out/source" "$out/tmp"
git archive bb051b38b9701b04a9022791f67f0604bcc514eb personal/shared personal/trust personal/policy.rs personal/split.rs personal/evidence/task-f77315418bd4/native | tar -x -C "$out/source"
python3 - "$out/source/personal/evidence/task-f77315418bd4/native/Cargo.toml" "$root/build/nsh-mac-source" <<'PY'
import sys
path,source=sys.argv[1:]
with open(path) as f: data=f.read()
with open(path,'w') as f: f.write(data.replace('/tmp/pawko-nsh-v08-100/nsh-source',source))
PY
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$root/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
"$rust/cargo" tree --offline --locked --manifest-path "$out/source/personal/evidence/task-f77315418bd4/native/Cargo.toml" --target aarch64-linux-android -i jni
# Separate dependency-only experiment: remove the test driver, not the source projects.
manifest="$out/source/personal/evidence/task-f77315418bd4/native/Cargo.toml"
python3 - "$manifest" <<'PY'
import sys
p=sys.argv[1]
with open(p) as f: lines=f.readlines()
with open(p,'w') as f: f.writelines(x for x in lines if not x.startswith('nsh-testing = '))
PY
# Cargo may update this disposable consumer's lock only; the official locks remain untouched.
"$rust/cargo" tree --offline --manifest-path "$manifest" --target aarch64-linux-android -e normal,build > "$out/engine-tree.txt"
if rg -i '(^|[[:space:]├─└])jni(-sys)?[[:space:]]+v' "$out/engine-tree.txt"; then
    echo 'minimal engine dependency graph contains JNI'; exit 1
fi
printf 'DEPENDENCY_ONLY_NO_JNI %s\n' "$out/engine-tree.txt"
