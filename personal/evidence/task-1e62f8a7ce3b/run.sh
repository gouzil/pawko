#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
stage=$(mktemp -d /private/tmp/pawko-n05-copy-replay.XXXXXXXX)
trap 'rm -rf "$stage"; test ! -e "$stage" && printf "CLEAN test_wiring=%s\n" "$stage"' EXIT
trap 'exit 1' INT TERM HUP
base=19f1a301d1fdea9ccc405ddfd5e11b4d99287026
previous=personal/evidence/task-d607525df2d8
for name in run.sh n05.rs album.js; do
    git -C "$root" show "$base:$previous/$name" > "$stage/$name"
done
shasum -a 256 "$here/"{run.sh,wire.py,copy_probe.rs}
python3 -B "$here/wire.py" "$stage"
PAWKO_N05_WORKSPACE="$root" bash "$stage/run.sh"
