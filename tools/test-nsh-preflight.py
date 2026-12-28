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

host, fixtures, store, work = map(Path, sys.argv[1:])
root = fixtures / "root.pub"
marker = store / "input-marker"
marker.write_text("fixture input preserved", encoding="utf-8")
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
tracked = [store / "nsh-trust.json", store / "nsh-trust.json.bak", marker]
before = [digest(path) for path in tracked]
tampered = work / "tampered.nshpkg"
data = bytearray((fixtures / "2.nshpkg").read_bytes())
data[-1] ^= 1
tampered.write_bytes(data)
missing = work / "missing-state"
shutil.copytree(store, missing)
(missing / "nsh-trust.json.bak").unlink()
p = subprocess.Popen([str(host)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, bufsize=1)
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
    value = "\t".join(map(str, (root, package, target_store, mode)))
    p.stdin.write("test-preflight\t" + base64.b64encode(value.encode()).decode() + "\n")
    p.stdin.flush()
    while True:
        kind, result = receive()
        if kind == "test-report":
            assert result == expected, (package.name, result, expected)
            break
try:
    assert receive()[0] == "ready"
    check(fixtures / "2.nshpkg", store, "verified-execution-denied")
    check(fixtures / "2.nshpkg", store, "preflight-rejected", 1)
    check(fixtures / "2.nshpkg", store, "preflight-rejected", 2)
    check(fixtures / "1.nshpkg", store, "preflight-rejected")
    check(tampered, store, "preflight-rejected")
    check(fixtures / "2.nshpkg", missing, "preflight-rejected")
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
