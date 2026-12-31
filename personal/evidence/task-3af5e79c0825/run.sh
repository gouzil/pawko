#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# == 1 ]] || { echo 'usage: run.sh /private/tmp/fresh-directory' >&2; exit 2; }
export GIT_NO_LAZY_FETCH=1 PAWKO_CHAIN_MODE=check
export PAWKO_CHAIN_FIXTURE="$root/personal/evidence/task-445a5916e7b0"
export PAWKO_OLD_GESTURE_FIXTURE="$here"
git -C "$root" show 299549fa326c:personal/evidence/task-3c50ec05437d/run.sh \
    | /usr/bin/python3 -B "$PAWKO_CHAIN_FIXTURE/wire.py" runner \
    | /usr/bin/python3 -B "$here/wire.py" runner \
    | /bin/bash -s -- "$1" "$root"
