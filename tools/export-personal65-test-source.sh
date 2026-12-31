#!/bin/sh
set -eu
[ "$#" -eq 1 ] || { echo 'Pass a new empty output directory' >&2; exit 2; }
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=$1
[ ! -e "$out" ] || { echo 'Output already exists' >&2; exit 1; }
mkdir -p "$out/personal/shared/src" "$out/personal/trust/src"
for file in personal/policy.rs personal/split.rs personal/shared/Cargo.toml personal/shared/Cargo.lock personal/shared/src/lib.rs personal/shared/src/page.rs personal/shared/src/recovery.rs personal/trust/Cargo.toml personal/trust/src/lib.rs; do
  git -C "$root" show "65c49a7ecba2a1e3335a2d6fde7d4d6f61588967:$file" > "$out/$file"
done
printf 'Read-only test input: %s/personal\n' "$out"
