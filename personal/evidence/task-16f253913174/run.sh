#!/bin/bash
# Run the existing isolated N06 matrix against the current host sources.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# == 1 && "$1" == /private/tmp/* && ! -e "$1" && ! -L "$1" ]] ||
    { echo 'expected fresh absolute /private/tmp output directory' >&2; exit 2; }
prior="$root/personal/evidence/task-bbb561dcd411"
GIT_NO_LAZY_FETCH=1 git -C "$root" show 6df8af326e0f:personal/evidence/task-2fd895179ede/run.sh \
    | /usr/bin/python3 -B "$prior/wire.py" runner \
    | /usr/bin/python3 -B "$here/wire.py" runner \
    | /bin/bash -s -- "$prior" "$root" "$1" "$here"
