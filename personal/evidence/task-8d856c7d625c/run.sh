#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$(git rev-parse --show-toplevel)"
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
tmp=$(mktemp -d /private/tmp/pawko-emergency.XXXXXXXX)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 1' INT TERM HUP
legacy=personal/evidence/task-4a9c763eba4c
git archive f9017ae "$legacy" | tar -xf - -C "$tmp"
cd "$tmp/$legacy"
patch -F 0 -p0 < "$here/host.patch"
cp "$here/emergency.rs" .
cd - >/dev/null
shasum -a 256 "$here"/{emergency.rs,host.patch,run.sh}
bash "$tmp/$legacy/run.sh"
