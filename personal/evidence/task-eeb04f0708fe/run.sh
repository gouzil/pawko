#!/bin/bash
# Extend the fixed current-version revocation case through the next handoff gate.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# == 1 ]] || { echo 'expected one fresh absolute /private/tmp output' >&2; exit 2; }
prior="$root/personal/evidence/task-645686726445"
first="$root/personal/evidence/task-33735c8c0a77"
GIT_NO_LAZY_FETCH=1 git -C "$root" show 7f64e0f65e78:personal/evidence/task-33735c8c0a77/run.sh \
    | /usr/bin/python3 -B "$prior/wire.py" runner \
    | /usr/bin/python3 -B "$here/wire.py" runner \
    | /bin/bash -s -- "$1" "$first" "$prior" "$here"
