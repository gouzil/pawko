#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
stage=$(mktemp -d /private/tmp/pawko-n05-receipt-wiring.XXXXXXXX)
trap 'rm -rf "$stage"; test ! -e "$stage" && printf "CLEAN test_wiring=%s\n" "$stage"' EXIT
export GIT_NO_LAZY_FETCH=1
for name in run.sh n05.rs album.js; do
    git -C "$root" show "19f1a301d1fd:personal/evidence/task-d607525df2d8/$name" > "$stage/$name"
done
cp "$here/durable_probe.rs" "$root/personal/nsh_album_fixture/copy_receipt.rs" "$stage/"
shasum -a 256 "$here/"{run.sh,wire.py} "$stage/"{copy_receipt.rs,durable_probe.rs}
python3 -B "$here/wire.py" "$stage"
PAWKO_N05_WORKSPACE="$root" bash "$stage/run.sh"
