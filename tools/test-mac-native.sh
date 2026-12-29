#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
base=${PAWKO_NATIVE_BUILD_ROOT:-"$root/build/native-mac-tests"}
mkdir -p "$base"
run=$(mktemp -d "$base/test.XXXXXXXX")
if ! PAWKO_NATIVE_BUILD_ROOT="$run" PAWKO_NATIVE_TEST_BUILD=1 sh "$root/tools/build-mac-native.sh" > "$run/build.log" 2>&1; then
  cat "$run/build.log"; exit 1
fi
cat "$run/build.log"
formal=$(find "$run" -path '*/Pawko.app/Contents/MacOS/Pawko' -type f -print)
[ -n "$formal" ] && [ "$(printf '%s\n' "$formal" | wc -l | tr -d ' ')" = 1 ]
if strings "$formal" | grep -Eq 'NATIVE_NSH_RENDER_PASS|NATIVE_PANEL_CANCEL_PASS|NATIVE_PANEL_STALE_PASS|fixture-0.png|隔离相册|iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1Pe'; then
  echo 'Test fixture found in formal app' >&2; exit 1
fi
app=$(find "$run" -path '*/PawkoTest.app/Contents/MacOS/Pawko' -type f -print)
[ -n "$app" ] && [ "$(printf '%s\n' "$app" | wc -l | tr -d ' ')" = 1 ]
python3 - "$app" "$run" <<'PY'
import os, subprocess, sys, time
app, run = (os.path.realpath(p) for p in sys.argv[1:])
env = dict(os.environ, TMPDIR=run)
with open(os.path.join(run, "test.log"), "w+") as log:
    process = subprocess.Popen([app], stdout=log, stderr=subprocess.STDOUT, env=env)
    deadline = time.monotonic() + 45
    forbidden = False
    while process.poll() is None and time.monotonic() < deadline:
        rows = subprocess.check_output(["ps", "-axo", "pid=,ppid=,comm="], text=True).splitlines()
        children = set([process.pid])
        pending = [row.strip().split(None, 2) for row in rows]
        changed = True
        while changed:
            changed = False
            for row in pending:
                if len(row) == 3 and row[0].isdigit() and row[1].isdigit() and int(row[1]) in children and int(row[0]) not in children:
                    children.add(int(row[0])); changed = True
                    if os.path.basename(row[2]).lower() in {"java", "javac", "jpackage", "gradle"}:
                        forbidden = True
        if forbidden:
            process.terminate(); break
        time.sleep(0.05)
    if process.poll() is None:
        process.terminate()
        try: process.wait(timeout=3)
        except subprocess.TimeoutExpired: process.kill(); process.wait()
        raise SystemExit("Native test timed out or found a forbidden child")
    log.seek(0); output = log.read(); print(output, end="")
    if forbidden or process.returncode != 0 or "NATIVE_WINDOW_PASS" not in output or "NATIVE_NSH_RENDER_PASS" not in output or "NATIVE_PANEL_CANCEL_PASS" not in output or "NATIVE_PANEL_STALE_PASS" not in output:
        raise SystemExit("Native test failed")
    for prefix in ("pawko-task-", "pawko-album-"):
        paths = [os.path.join(run, name) for name in os.listdir(run) if name.startswith(prefix)]
        if not paths or any(os.path.islink(path) or os.stat(path).st_mode & 0o777 != 0o700 for path in paths):
            raise SystemExit("View data directory was not private")
print("NATIVE_PROCESS_PASS: owned process tree contained no JVM tool")
print("NATIVE_STORAGE_PASS: isolated private view directories")
PY
printf 'Isolated native test directory: %s\n' "$run"
