#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# == 1 ]] || { echo 'expected one fresh absolute /private/tmp output' >&2; exit 2; }
first="$root/personal/evidence/task-33735c8c0a77"
revision="$root/personal/evidence/task-645686726445"
revoked="$root/personal/evidence/task-eeb04f0708fe"
GIT_NO_LAZY_FETCH=1 git -C "$root" show 917fccc89700:personal/evidence/task-33735c8c0a77/run.sh \
    | /usr/bin/python3 -B "$revision/wire.py" runner \
    | /usr/bin/python3 -B "$revoked/wire.py" runner \
    | /usr/bin/python3 -B "$here/wire.py" runner \
    | /bin/bash -s -- "$1" "$first" "$revision" "$revoked" "$here"
