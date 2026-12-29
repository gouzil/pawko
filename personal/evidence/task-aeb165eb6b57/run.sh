#!/bin/sh
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_DIRECTORY' >&2; exit 2; }
case "$1" in /private/tmp/*) ;; *) echo 'use a canonical /private/tmp path' >&2; exit 2;; esac
root=$(git rev-parse --show-toplevel)
export PAWKO_CROSS_PHASE=failed PAWKO_FAILURE_RECOVER=1 PAWKO_START_FAILURE=1 PAWKO_CROSS_MODE=upgrade
"$root/personal/evidence/task-4fa6a0097dd9/run.sh" "$1"
job=$(cd "$1" && pwd -P)
exe=$(cat "$job/executable")
export HOME=/nonexistent TMPDIR="$job" PAWKO_REPLAY_DIR="$job" PATH=/usr/bin:/bin
for phase in recover reopen; do
  PAWKO_CROSS_PHASE="$phase" /usr/bin/sandbox-exec -f "$job/sandbox.sb" "$exe" --ignored --exact signed_pages_without_model --nocapture
done
