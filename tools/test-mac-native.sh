#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
base=${PAWKO_NATIVE_BUILD_ROOT:-"$root/build/native-mac-tests"}
mkdir -p "$base"
run=$(mktemp -d "$base/test.XXXXXXXX");run=$(cd "$run" && pwd -P)
profile='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
if ! PAWKO_NATIVE_BUILD_ROOT="$run" PAWKO_NATIVE_TEST_BUILD=1 /usr/bin/sandbox-exec -p "$profile" sh "$root/tools/build-mac-native.sh" > "$run/build.log" 2>&1; then
  cat "$run/build.log"; exit 1
fi
cat "$run/build.log"
formal=$(find "$run" -path '*/Pawko.app/Contents/MacOS/Pawko' -type f -print)
[ -n "$formal" ] && [ "$(printf '%s\n' "$formal" | wc -l | tr -d ' ')" = 1 ]
if strings "$formal" | grep -Eq 'PAWKO_M03_PHASE|NATIVE_M03_SAVED|NATIVE_M03_REOPEN_PASS|m03-private-install|NATIVE_M03_PASS|synthetic-chat-user|pawko_desktop_chat_test|NATIVE_TASK_VIEW_NSH_PASS|NATIVE_TASK_VIEW_PASS|pawko_desktop_test_case|pawko_desktop_test_reads|test-private-index-draft|fixture-user|NATIVE_LOCKED_SESSION_PASS|test-private-history|test-private-draft|NATIVE_NSH_RENDER_PASS|NATIVE_PANEL_CANCEL_PASS|NATIVE_PANEL_STALE_PASS|fixture-0.png|隔离相册|iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1Pe'; then
  echo 'Test fixture found in formal app' >&2; exit 1
fi
app=$(find "$run" -path '*/PawkoTest.app/Contents/MacOS/Pawko' -type f -print)
[ -n "$app" ] && [ "$(printf '%s\n' "$app" | wc -l | tr -d ' ')" = 1 ]
/usr/bin/python3 "$root/test/mac-m03-restart.py" "$app" "$run" "$profile"
printf 'Isolated native test directory: %s\n' "$run"
