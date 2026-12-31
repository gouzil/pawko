#!/bin/bash
# Replay the fixed first-creation response and exercise protected hot revocation.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
prior="$root/personal/evidence/task-33735c8c0a77"
GIT_NO_LAZY_FETCH=1 git -C "$root" show 6df8af326e0f:personal/evidence/task-33735c8c0a77/run.sh \
    | /usr/bin/python3 -B "$here/n01-wire.py" runner \
    | /bin/bash -s -- "$1" "$prior" "$here"
