#!/usr/bin/env python3
"""Exercise only the packaged test window with synthetic task cards."""
import base64
import os
import selectors
import subprocess
import sys
import time

p = subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
selector = selectors.DefaultSelector()
selector.register(p.stdout, selectors.EVENT_READ)
buffer = b""
def send(kind, value=""):
    p.stdin.write(kind.encode() + b"\t" + base64.b64encode(value.encode()) + b"\n")
    p.stdin.flush()
def expect(kind, value):
    global buffer
    end = time.monotonic() + 20
    while time.monotonic() < end:
        if b"\n" in buffer:
            line, buffer = buffer.split(b"\n", 1)
            name, _, encoded = line.partition(b"\t")
            if name.decode() == kind and base64.b64decode(encoded).decode() == value:
                return
        elif selector.select(.2):
            chunk = os.read(p.stdout.fileno(), 65536)
            if not chunk:
                raise RuntimeError("test window exited")
            buffer += chunk
    raise TimeoutError(kind + ":" + value)
def card(title, identity):
    send("card", "|".join(base64.b64encode(v.encode()).decode() for v in (title, "synthetic", "", identity)))
def cards(page, generation, values, selected):
    send("page", str(page)); send("begin", str(generation))
    for title, identity in values:
        card(title, identity)
    send("end")
    expect("select", f"{generation},{selected}")
try:
    expect("ready", "")
    cards(0, 1, [("first", "task-a"), ("second", "task-b")], 0)
    send("test-input-visible"); expect("test-report", "input-hidden")
    send("test-select", "1,1"); expect("select", "1,1")
    cards(0, 2, [("second", "task-b"), ("first", "task-a")], 0)
    cards(2, 3, [("other", "task-c")], 0)
    cards(0, 4, [("first", "task-a"), ("second", "task-b")], 1)
    send("test-select", "2,0")  # obsolete generation cannot change current selection
    send("test-sync"); expect("test-report", "generation:4")
    cards(0, 5, [("first", "task-a"), ("second", "task-b")], 1)
    cards(0, 6, [("first", "task-a")], 0)
    print("Packaged native selection PASS: reorder, pages, stale view, removal, home input")
finally:
    p.stdin.close()
    try:
        p.wait(timeout=8)
    except subprocess.TimeoutExpired:
        p.terminate(); p.wait(timeout=3)
    if p.returncode:
        sys.stderr.write(p.stderr.read().decode(errors="replace")[-2000:])
        raise RuntimeError("test window failed")
