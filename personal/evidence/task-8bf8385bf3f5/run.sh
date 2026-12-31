#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# == 2 && ( "$2" == baseline || "$2" == check ) ]] || {
    echo 'usage: run.sh /private/tmp/fresh-directory baseline|check' >&2
    exit 2
}
export PAWKO_REMOVAL_MODE=$2
prior="$root/personal/evidence/task-33735c8c0a77"
revision="$root/personal/evidence/task-645686726445"
GIT_NO_LAZY_FETCH=1 git -C "$root" show cf56c9adb10e:personal/evidence/task-33735c8c0a77/run.sh \
    | /usr/bin/python3 -B "$revision/wire.py" runner \
    | /usr/bin/python3 -B "$here/wire.py" runner \
    | /bin/bash -s -- "$1" "$prior" "$revision" "$here"
