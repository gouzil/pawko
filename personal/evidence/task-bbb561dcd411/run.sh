#!/bin/bash
# Use the original audited N06 runner with two additional isolated cases.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# == 1 && "$1" == /private/tmp/* && ! -e "$1" && ! -L "$1" ]] ||
    { echo 'expected fresh absolute /private/tmp output directory' >&2; exit 2; }
git -C "$root" show e8cb8d264e92:personal/evidence/task-2fd895179ede/run.sh \
    | /usr/bin/python3 -B "$here/wire.py" runner \
    | /bin/bash -s -- "$here" "$root" "$1"
