#!/bin/sh
set -eu
[ "$#" -eq 1 ] || { echo 'Pass a new empty output directory' >&2; exit 2; }
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=$1
[ ! -e "$out" ] || { echo 'Output already exists' >&2; exit 1; }
mkdir -p "$out/personal/shared/src"
for file in personal/policy.rs personal/split.rs personal/shared/Cargo.toml personal/shared/Cargo.lock personal/shared/src/lib.rs personal/shared/src/page.rs; do
  git -C "$root" show "1190124d5dda6a93bd1f563bd46f8e6cf3e1b160:$file" > "$out/$file"
done
printf 'Read-only test input: %s/personal\n' "$out"
