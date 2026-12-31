#!/bin/sh
set -eu
[ "$#" -eq 1 ] || { echo 'Pass a new empty output directory' >&2; exit 2; }
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=$1
[ ! -e "$out" ] || { echo 'Output already exists' >&2; exit 1; }
mkdir -p "$out/personal/shared/src" "$out/personal/trust/src"
for file in personal/policy.rs personal/split.rs personal/shared/Cargo.toml personal/shared/Cargo.lock personal/shared/src/lib.rs personal/shared/src/page.rs personal/shared/src/recovery.rs personal/shared/src/exclusive.rs personal/shared/src/cross_process.rs personal/trust/Cargo.toml personal/trust/src/lib.rs; do
  git -C "$root" show "6f2afd2ada482c87462a531c29c3415c37826852:$file" > "$out/$file"
done
printf 'Read-only test input: %s/personal\n' "$out"
