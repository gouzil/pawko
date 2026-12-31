#!/bin/sh
# Test-only shared snapshot and synthetic personal data; cleans its own work.
set -eu
root=$(git rev-parse --show-toplevel)
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /tmp/pawko-p07-durable.XXXXXXXX)
trap 'rm -rf "$job"' EXIT HUP INT TERM
mkdir "$job/source" "$job/tmp"
git archive f2d4396 shared/album | tar -x -C "$job/source"
for file in src/mock_auth.rs src/vault.rs vendor/policy.rs; do
  actual=$(git hash-object "$job/source/shared/album/$file")
  expected=$(git rev-parse "f2d4396:shared/album/$file")
  [ "$actual" = "$expected" ] || { echo "snapshot mismatch: $file" >&2; exit 1; }
done
python3 - "$root" "$job/source/shared/album" <<'PY'
import json, pathlib, sys
root, album = map(pathlib.Path, sys.argv[1:])
with (album / 'Cargo.toml').open('a') as f:
    f.write('\npawko-personal-shared = { path = ' + json.dumps(str(root / 'personal/shared')) + ' }\n')
with (album / 'src/lib.rs').open('a') as f:
    f.write('\n#[cfg(test)]\n#[path = ' + json.dumps(str(root / 'personal/evidence/task-0d0add6e195d/p07.rs')) + ']\nmod personal_p07;\n')
    f.write('\n#[cfg(test)]\n#[path = ' + json.dumps(str(root / 'personal/evidence/task-e5a64a8617dd/p07_durable.rs')) + ']\nmod personal_p07_durable;\n')
PY
cp "$root/personal/evidence/task-0d0add6e195d/Cargo.lock" "$job/source/shared/album/Cargo.lock"
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job/tmp"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo test --offline --locked --manifest-path "$job/source/shared/album/Cargo.toml" --lib personal_p07 -- --nocapture --test-threads=1
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo test --offline --locked --manifest-path "$root/personal/shared/Cargo.toml" --test auth_replay -- --nocapture --test-threads=1
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo test --offline --locked --manifest-path "$root/personal/shared/Cargo.toml" --lib -- --test-threads=1
