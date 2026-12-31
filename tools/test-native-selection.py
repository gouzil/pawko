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
def event(end):
    global buffer
    while time.monotonic() < end:
        if b"\n" in buffer:
            line, buffer = buffer.split(b"\n", 1)
            name, _, encoded = line.partition(b"\t")
            return name.decode(), base64.b64decode(encoded).decode()
        if selector.select(.2):
            chunk = os.read(p.stdout.fileno(), 65536)
            if not chunk:
                raise RuntimeError("test window exited")
            buffer += chunk
    raise TimeoutError("test window did not respond")
def expect(kind, value):
    end = time.monotonic() + 20
    while time.monotonic() < end:
        if event(end) == (kind, value):
            return
    raise TimeoutError(kind + ":" + value)
def press_list(label, expected):
    end = time.monotonic() + 20
    selected = False
    while time.monotonic() < end:
        send("test-list-press", label)
        while True:
            kind, value = event(end)
            if (kind, value) == ("select", expected):
                selected = True
            if (kind, value) == ("test-report", "list-pressed"):
                if not selected:
                    expect("select", expected)
                return
            if (kind, value) == ("test-report", "list-not-found"):
                time.sleep(.15)
                break
    raise TimeoutError("task list button")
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
    press_list("任务 second", "1,1")
    cards(0, 2, [("second", "task-b"), ("first", "task-a")], 0)
    cards(2, 3, [("other", "task-c")], 0)
    cards(0, 4, [("first", "task-a"), ("second", "task-b")], 1)
    send("test-select", "2,0")  # obsolete generation cannot change current selection
    send("test-sync"); expect("test-report", "generation:4")
    cards(0, 5, [("first", "task-a"), ("second", "task-b")], 1)
    cards(0, 6, [("first", "task-a")], 0)
    cards(0, 7, [("item-" + str(i), "fallback-" + str(i)) for i in range(513)], 0)
    send("test-list-press", "任务 item-512"); expect("test-report", "list-not-found")
    send("test-select", "7,512"); expect("select", "7,512")
    print("Packaged native selection PASS: reorder, pages, stale view, removal, home input and large-list fallback")
finally:
    p.stdin.close()
    try:
        p.wait(timeout=8)
    except subprocess.TimeoutExpired:
        p.terminate(); p.wait(timeout=3)
    if p.returncode:
        sys.stderr.write(p.stderr.read().decode(errors="replace")[-2000:])
        raise RuntimeError("test window failed")
