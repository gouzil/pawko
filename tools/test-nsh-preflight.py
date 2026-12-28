#!/usr/bin/env python3
"""Drive only the isolated packaged native host; do not execute candidate code."""
import base64
import hashlib
import os
from pathlib import Path
import selectors
import shutil
import subprocess
import sys
import time

host, fixtures, store1, store2, work = map(Path, sys.argv[1:])
kind = os.environ.get("PAWKO_TRUST_TEST_KIND", "split")
if kind not in ("split", "plan", "host-plan"):
    raise ValueError("unknown isolated fixture")
first = fixtures / ("plan-1.nshpkg" if kind != "split" else "1.nshpkg")
second = fixtures / ("plan-2.nshpkg" if kind != "split" else "2.nshpkg")
fixture = {"split": 0, "plan": 1, "host-plan": 2}[kind]
root = fixtures / "root.pub"
markers = [store / "input-marker" for store in (store1, store2)]
for marker in markers:
    marker.write_text("fixture input preserved", encoding="utf-8")
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
tracked = [store / name for store in (store1, store2) for name in ("nsh-trust.json", "nsh-trust.json.bak", "input-marker")]
before = [digest(path) for path in tracked]
tampered = work / "tampered.nshpkg"
data = bytearray(second.read_bytes())
data[-1] ^= 1
tampered.write_bytes(data)
missing = work / "missing-state"
shutil.copytree(store2, missing)
(missing / "nsh-trust.json.bak").unlink()
env = os.environ.copy()
env["PAWKO_NSH_TEST_DATA"] = str(work / "view-data")
p = subprocess.Popen([str(host)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, bufsize=1, env=env)
sel = selectors.DefaultSelector()
sel.register(p.stdout, selectors.EVENT_READ)
def receive():
    end = time.monotonic() + 15
    while time.monotonic() < end:
        if sel.select(0.25):
            line = p.stdout.readline()
            if not line:
                raise RuntimeError("host exited")
            kind, _, payload = line.rstrip("\n").partition("\t")
            return kind, base64.b64decode(payload).decode()
    raise TimeoutError("host did not respond")
def check(package, target_store, expected, mode=0):
    value = "\t".join(map(str, (root, package, target_store, mode, fixture)))
    p.stdin.write("test-preflight\t" + base64.b64encode(value.encode()).decode() + "\n")
    p.stdin.flush()
    while True:
        kind, result = receive()
        if kind == "test-report":
            assert result == expected, (package.name, result, expected)
            break
try:
    assert receive()[0] == "ready"
    check(first, store1, "verified-execution-denied")
    check(second, store1, "verified-execution-denied")
    check(second, store2, "verified-execution-denied")
    check(second, store2, "preflight-rejected", 1)
    check(second, store2, "preflight-rejected", 2)
    check(first, store2, "preflight-rejected")
    check(tampered, store2, "preflight-rejected")
    check(second, missing, "preflight-rejected")
    p.stdin.write("test-policy\t" + base64.b64encode(b"probe").decode() + "\n")
    p.stdin.flush()
    while True:
        kind, result = receive()
        if kind == "test-report":
            assert result == "policy-1", result
            break
    assert [digest(path) for path in tracked] == before, "trust or input changed"
    print("Packaged Mac preflight PASS: valid denied, identity/capability/old/tampered/missing state rejected, input and accepted state unchanged, restricted host call denied")
finally:
    p.stdin.close()
    try:
        p.wait(timeout=8)
    except subprocess.TimeoutExpired:
        p.terminate()
        p.wait(timeout=3)
    if p.returncode != 0:
        sys.stderr.write(p.stderr.read())
        raise RuntimeError("native host did not exit cleanly")
