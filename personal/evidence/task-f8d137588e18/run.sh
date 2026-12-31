#!/bin/bash
# Rerun the protected-first live generation and revision flow at the current HEAD.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
[[ $# -eq 1 && "$1" == /* && ! -e "$1" ]] ||
    { echo "usage: run.sh NEW_ABSOLUTE_EVIDENCE_DIR" >&2; exit 2; }
mkdir -p "$root/build"
runner=$(mktemp -d "$root/build/task-f8d137588e18-runner.XXXXXX")
trap 'rm -rf "$runner"' EXIT
cp -R "$root/personal/evidence/task-9db13283055d/." "$runner/"
sed -i '' 's|base=$(git rev-parse aeb0afb61bbc^{commit})|base=$(git rev-parse HEAD^{commit})|' "$runner/run.sh"
bash "$runner/run.sh" "$1" --protected-first
