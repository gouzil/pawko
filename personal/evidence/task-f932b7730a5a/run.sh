#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
GIT_NO_LAZY_FETCH=1 git -C "$root" show 15eca78825c7:personal/evidence/task-3c50ec05437d/run.sh \
    | /usr/bin/python3 -B "$here/wire.py" \
    | /bin/bash -s -- "$@" "$here"
