#!/usr/bin/env python3
"""Wait for a visible window owned only by the process started here."""
import re
import subprocess
import sys
import time

app, inspector = sys.argv[1:]
process = subprocess.Popen([app], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
started = time.monotonic()
try:
    deadline = started + 30
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError("packaged app exited before its own window appeared")
        result = subprocess.run([inspector, str(process.pid)], capture_output=True, text=True, check=True)
        for line in result.stdout.splitlines():
            match = re.fullmatch(r"pid=(\d+) layer=(\-?\d+) visible=(true|false) width=(\d+) height=(\d+)", line)
            if match and int(match[1]) == process.pid and match[2] == "0" and match[3] == "true" and int(match[4]) >= 820 and int(match[5]) >= 640:
                print(f"Packaged login window PASS: own PID, visible {match[4]}x{match[5]}, ready after {time.monotonic()-started:.2f}s")
                sys.exit(0)
        time.sleep(.25)
    raise TimeoutError("own visible login window not observed within 30 seconds")
finally:
    if process.poll() is None:
        process.terminate()
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()
