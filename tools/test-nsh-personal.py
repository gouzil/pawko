#!/usr/bin/env python3
"""Drive the isolated native host's hand-written NSH page only."""
import base64
import os
from pathlib import Path
import selectors
import subprocess
import sys
import time

host, work = map(Path, sys.argv[1:])
env = os.environ.copy()
env["PAWKO_NSH_TEST_DATA"] = str(work / "view-data")
p = subprocess.Popen([str(host)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
sel = selectors.DefaultSelector()
sel.register(p.stdout, selectors.EVENT_READ)
buffer = b""
pending = []
def send(kind, value=""):
    p.stdin.write(kind.encode() + b"\t" + base64.b64encode(value.encode()) + b"\n")
    p.stdin.flush()
def receive(deadline):
    global buffer
    while time.monotonic() < deadline:
        if b"\n" in buffer:
            line, buffer = buffer.split(b"\n", 1)
            kind, _, payload = line.partition(b"\t")
            return kind.decode(), base64.b64decode(payload).decode()
        if sel.select(.25):
            chunk = os.read(p.stdout.fileno(), 65536)
            if not chunk:
                raise RuntimeError("test host exited")
            buffer += chunk
    raise TimeoutError("test host did not respond")
def expect(value):
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        for i, item in enumerate(pending):
            if item == value:
                pending.pop(i)
                return
        kind, result = receive(deadline)
        if kind == "test-report":
            if result == value:
                return
            if result in ("personal-create-failed", "personal-error", "personal-result:0"):
                raise AssertionError(result)
            pending.append(result)
    raise TimeoutError(value)
def open_view(db, user, defaults, result):
    send("test-personal-open", f"{db}\t{user}\t{defaults}")
    expect(f"personal-result:{result}")
def press(result, label="调整测试分账"):
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        send("test-personal-press", label)
        kind, value = receive(deadline)
        if kind == "test-report" and value == "personal-pressed":
            expect(f"personal-result:{result}")
            return
        if kind == "test-report" and value.startswith("personal-result:"):
            pending.append(value)
        time.sleep(.15)
    raise TimeoutError("personal button unavailable")
def close():
    send("test-personal-close")
    expect("personal-closed")
try:
    assert receive(time.monotonic()+20)[0] == "ready"
    db = work / "synthetic.sqlite"
    open_view(db, 0, 0, 1)
    press(3)  # 5/5/7 -> 88.24/88.23/123.53, saved by the shared adapter
    close()
    open_view(db, 0, 1, 3)  # new defaults do not replace saved inputs
    send("test-personal-revoke"); expect("personal-revoked")
    press(4)  # the old write callback is rejected
    close()
    open_view(db, 0, 0, 3)
    send("test-personal-switch"); expect("personal-switched")
    press(4)  # the old identity's tickets are rejected
    close()
    open_view(db, 1, 1, 2)  # separate identity gets its own defaults
    press(1, "保存另一组")
    close()
    open_view(db, 1, 1, 1)  # Bob's own saved input survives reopen
    close()
    open_view(db, 0, 1, 3)  # Alice's saved input remains unchanged
    close()
finally:
    p.stdin.close()
    try:
        p.wait(timeout=8)
    except subprocess.TimeoutExpired:
        p.terminate(); p.wait(timeout=3)
    if p.returncode != 0:
        sys.stderr.write(p.stderr.read().decode(errors="replace")[-3000:])
        raise RuntimeError("test host did not exit cleanly")

# A second host process must read the same synthetic inputs from disk.
p = subprocess.Popen([str(host)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
sel = selectors.DefaultSelector()
sel.register(p.stdout, selectors.EVENT_READ)
buffer = b""
pending = []
try:
    assert receive(time.monotonic()+20)[0] == "ready"
    open_view(db, 0, 1, 3)
    close()
    print("Controlled AppView + shared Rust PASS: calculation, process restart, identity isolation, revoked and switched callbacks")
finally:
    p.stdin.close()
    try:
        p.wait(timeout=8)
    except subprocess.TimeoutExpired:
        p.terminate(); p.wait(timeout=3)
    if p.returncode != 0:
        sys.stderr.write(p.stderr.read().decode(errors="replace")[-3000:])
        raise RuntimeError("reopened test host did not exit cleanly")
