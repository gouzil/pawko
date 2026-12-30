#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$(git rev-parse --show-toplevel)"
export PYTHONDONTWRITEBYTECODE=1
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
job=$(mktemp -d /private/tmp/pawko-n07-exit.XXXXXXXX)
trap 'rm -rf "$job"' EXIT
trap 'exit 1' INT TERM HUP
echo "temporary=$job"
base=$(git rev-parse 8e1934e^{commit})
legacy=personal/evidence/task-4a9c763eba4c
control=personal/evidence/task-8d856c7d625c
git archive "$base" "$control" | tar -xf - -C "$job"
git archive f9017ae "$legacy" | tar -xf - -C "$job"
shasum -a 256 "$here"/{run.sh,exit.patch,audit.py}
(
  cd "$job/$legacy"
  patch -F 0 -p0 < "$job/$control/host.patch"
  cp "$job/$control/emergency.rs" "$here/audit.py" .
  patch -F 0 -p0 < "$here/exit.patch"
)
bash "$job/$legacy/run.sh"
