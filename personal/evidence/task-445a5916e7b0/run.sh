#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# == 2 && ( "$2" == baseline || "$2" == check ) ]] || {
    echo 'usage: run.sh /private/tmp/fresh-directory baseline|check' >&2
    exit 2
}
export PAWKO_CHAIN_FIXTURE="$here" PAWKO_CHAIN_MODE=$2 GIT_NO_LAZY_FETCH=1
git -C "$root" show 03bfc8a2ebe3:personal/evidence/task-3c50ec05437d/run.sh \
    | /usr/bin/python3 -B "$here/wire.py" runner \
    | /bin/bash -s -- "$1" "$root"
