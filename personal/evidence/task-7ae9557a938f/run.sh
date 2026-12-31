#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# == 2 && ( "$2" == protected || "$2" == ordinary ) ]] || {
    echo 'usage: run.sh /private/tmp/fresh-directory protected|ordinary' >&2
    exit 2
}
cd "$root"
export GIT_NO_LAZY_FETCH=1
export PAWKO_POSTCOMMIT_TESTS="$here"
if [[ $2 == protected ]]; then
    export PAWKO_REMOVAL_MODE=check
    git show 86aaa5aad032:personal/evidence/task-33735c8c0a77/run.sh \
        | /usr/bin/python3 -B personal/evidence/task-645686726445/wire.py runner \
        | /usr/bin/python3 -B personal/evidence/task-8bf8385bf3f5/wire.py runner \
        | /usr/bin/python3 -B "$here/wire.py" protected-runner \
        | /bin/bash -s -- "$1" "$root/personal/evidence/task-33735c8c0a77" \
            "$root/personal/evidence/task-645686726445" "$root/personal/evidence/task-8bf8385bf3f5"
else
    git show cf56c9adb10e:personal/evidence/task-3c50ec05437d/run.sh \
        | /usr/bin/python3 -B personal/evidence/task-f932b7730a5a/wire.py \
        | /usr/bin/python3 -B "$here/wire.py" ordinary-runner \
        | /bin/bash -s -- "$1" "$root/personal/evidence/task-f932b7730a5a"
fi
