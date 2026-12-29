#!/bin/sh
# Fixed shared source plus synthetic personal host; remove this run's build/data.
set -eu
root=$(git rev-parse --show-toplevel)
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_INCREMENTAL=0
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /tmp/pawko-p05-personal.XXXXXXXX)
trap 'rm -rf "$job"' EXIT HUP INT TERM
mkdir "$job/source" "$job/tmp"
git archive 950cd0b918169e6ed9a0352ac88a6a9c036c89de shared/album | tar -x -C "$job/source"
for file in src/memory.rs src/memory/durable.rs src/services.rs vendor/policy.rs; do
 actual=$(git hash-object "$job/source/shared/album/$file")
 expected=$(git rev-parse "950cd0b918169e6ed9a0352ac88a6a9c036c89de:shared/album/$file")
 [ "$actual" = "$expected" ] || { echo "snapshot mismatch: $file" >&2; exit 1; }
done
python3 - "$root" "$job/source/shared/album" <<'PY'
import json, pathlib, sys
root, album = map(pathlib.Path, sys.argv[1:])
with (album / 'Cargo.toml').open('a') as f:
    f.write('\npawko-personal-shared = { path = ' + json.dumps(str(root / 'personal/shared')) + ' }\n')
with (album / 'src/lib.rs').open('a') as f:
    f.write('\n#[cfg(test)]\n#[path = ' + json.dumps(str(root / 'personal/evidence/task-51a2f6b7c8dd/p05.rs')) + ']\nmod personal_p05;\n')
PY
cp "$root/personal/evidence/task-0d0add6e195d/Cargo.lock" "$job/source/shared/album/Cargo.lock"
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job/tmp"
manifest="$job/source/shared/album/Cargo.toml"
profile='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
/usr/bin/sandbox-exec -p "$profile" cargo test --offline --locked --manifest-path "$manifest" --features experimental-memory --lib personal_p05 -- --nocapture --test-threads=1
/usr/bin/sandbox-exec -p "$profile" cargo test --offline --locked --manifest-path "$manifest" --features experimental-memory --lib memory:: -- --nocapture --test-threads=1
/usr/bin/sandbox-exec -p "$profile" cargo check --offline --locked --manifest-path "$manifest" --features experimental-memory --lib
