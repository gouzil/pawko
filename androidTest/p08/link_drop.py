"""Pinned P08 isolated relay with two real wireless-ADB link drops (no application network stack)."""
import base64
import hashlib
import json
import os
import re
import secrets
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from transport import android_command, exchange

if sys.flags.optimize:
    raise RuntimeError("link-drop checks require assertions")
serial, remote, executable = sys.argv[1:]
real = os.environ.get("PAWKO_REAL_DEVICE")
assert real == "adb-a8012cb-mG27u7"
assert serial in (real, real + "._adb-tls-connect._tcp")
source = Path(os.environ["P08_PINNED_SOURCE"]).read_text()
golden = re.search(r'const EXPECTED: &str = "([a-zA-Z0-9_-]{43})"', source)[1]
assert Path(executable).is_file() and Path(executable).name == "p08-isolated"
adb = ["adb", "-s", serial]


def reconnect(phase):
    listing = subprocess.check_output(["adb", "devices"], text=True, timeout=10)
    others = [row.split()[0] for row in listing.splitlines()[1:]
              if row.strip() and row.split()[0] != serial]
    assert not others, "refusing global adb reconnect while other devices are attached"
    subprocess.run([*adb, "reconnect"], check=True, timeout=15, capture_output=True)
    for attempt in range(1, 31):
        listing = subprocess.check_output(["adb", "devices"], text=True, timeout=10)
        state = None
        for row in listing.splitlines()[1:]:
            parts = row.split()
            if len(parts) >= 2 and parts[0] == serial:
                state = parts[1]
        if state == "device":
            subprocess.run([*adb, "shell", "input", "keyevent", "224"], timeout=10, capture_output=True)
            if subprocess.run([*adb, "shell", "true"], timeout=10, capture_output=True).returncode == 0:
                print(f"LINK_DROP phase={phase} state=device polls={attempt} reconnected=1", flush=True)
                return
        if attempt in (1, 10, 20):
            subprocess.run(["adb", "reconnect", "offline"], timeout=10, capture_output=True)
        time.sleep(1)
    raise RuntimeError(f"link did not recover after {phase}")


def outputs(vault):
    return {p.name: (p.stat().st_ino, p.stat().st_mtime_ns, hashlib.sha256(p.read_bytes()).digest())
            for p in vault.glob("out_*")}


def scenario(root):
    install = secrets.token_hex(16)
    phone = android_command(serial, remote, install)
    mac = [executable, "mac", install]
    vault = root / f"pawko-p08-mac-{install}"
    local_env = dict(os.environ, TMPDIR=str(root))
    counts = {"submissions": 0, "material": 0, "writes": 0, "queries": 0}

    def phone_call(action, **fields):
        response = exchange(phone, {"action": action, **fields})
        assert response["submissions"] == 0 and response["payload_bytes"] == 0, action
        if "query_bytes" in response:
            assert response["query_bytes"] == 109
            counts["queries"] += 1
        if action == "send":
            counts["submissions"] += response["submissions"]
            counts["material"] += response["payload_bytes"]
        print("phone", action, response["status"], flush=True)
        return response

    def mac_call(action, **fields):
        response = exchange(mac, {"action": action, **fields}, env=local_env)
        counts["writes"] += response.get("write_calls", 0)
        print("mac", action, response["status"], "write_calls=", response.get("write_calls", 0), flush=True)
        return response

    offer = exchange(phone, {"action": "inspect"})
    assert offer["status"] == "offer" and offer["executor"] == "fixture-mac"
    assert offer["required"] == ["red.png", "blue.png"] and offer["cover"] == 2
    assert offer["installed_locally"] is False and offer["version"] == "1.0.0" and offer["interface"] == 1
    home = f"{remote}/pawko-p08-phone-{install}"
    source_dir = f"{home}/source"

    submission = exchange(phone, {"action": "send"})
    assert submission["status"] == "submitted" and submission["submissions"] == 1
    assert submission["payload_bytes"] == 138 and submission["wire_bytes"] == 605
    counts["submissions"] += submission["submissions"]
    counts["material"] += submission["payload_bytes"]
    frame = submission["frame"]
    assert frame["install"] == install
    wire = json.loads(base64.b64decode(frame["wire"], validate=True))
    assert [p[0] for p in wire["photos"]] == offer["required"]
    assert sum(len(p[1]) for p in wire["photos"]) == 138 and wire["cover"] == 2
    assert b"excluded.png" not in base64.b64decode(frame["wire"], validate=True)
    print("phone send submitted payload_bytes=138 submissions=1 wire_bytes=605", flush=True)

    def originals():
        cmd = f"cd {source_dir} && stat -c '%n %i %s %a' *.png && sha256sum *.png"
        return subprocess.check_output([*adb, "shell", "-T", cmd], timeout=10)

    before = originals()
    assert len(before.splitlines()) == 6
    for name, payload in wire["photos"]:
        assert (hashlib.sha256(bytes(payload)).hexdigest() + "  " + name).encode() in before.splitlines()

    staged = mac_call("receive", frame=frame)
    assert staged["status"] == "review" and staged["write_calls"] == 0
    assert all(staged[k] == offer[k] for k in ("task", "operation", "executor", "cover", "required"))
    review = staged["review"]
    assert not outputs(vault)
    reconnect("staged")

    pending = phone_call("recover")
    assert pending["status"] == "pending" and pending["frame"]["install"] == install
    wire_q = json.loads(base64.b64decode(pending["frame"]["wire"], validate=True))
    assert wire_q == {"query": offer["operation"], "task": offer["task"], "executor": offer["executor"]}
    assert mac_call("query", frame=pending["frame"]) == {"status": "unknown", "write_calls": 0}
    assert not outputs(vault) and originals() == before

    written = mac_call("approve", review=review)
    assert written == {"status": "written", "write_calls": 1}
    initial = outputs(vault)
    assert len(initial) == 1 and counts["writes"] == 1
    subprocess.run([*adb, "shell", "-T", f"mv {source_dir} {source_dir}.offline"], check=True, timeout=10)
    reconnect("written")

    retry = phone_call("recover")
    assert retry["frame"] == pending["frame"]
    verified = mac_call("query", frame=retry["frame"])
    assert verified["status"] == "verified" and verified["write_calls"] == 0 and verified["cover"] == 2
    assert verified["frame"]["digest"] == golden and verified["frame"]["install"] == install
    assert all(verified["frame"][k] == offer[k] for k in ("task", "operation", "executor"))
    assert outputs(vault) == initial

    accepted = phone_call("accept", frame=verified["frame"])
    assert accepted["status"] == "verified" and accepted["frame"] == verified["frame"]
    assert phone_call("accept", frame=verified["frame"])["status"] == "verified"
    assert phone_call("recover")["frame"] == verified["frame"]
    assert outputs(vault) == initial
    assert subprocess.run([*adb, "shell", "-T", f"find {home} -maxdepth 1 -name 'out_*'"], timeout=10,
                          capture_output=True).stdout == b""
    print("LINK_DROP_COUNTS", counts, flush=True)
    assert counts == {"submissions": 1, "material": 138, "writes": 1, "queries": 2}
    print(
        "P08_REAL_LINK_DROP_OK submissions=1 material=138 additional=0 writes=1 outputs=1 "
        f"reconnects=2 recoveries=3 queries={counts['queries']} cover=2 digest_ok=1",
        flush=True,
    )


with tempfile.TemporaryDirectory(prefix="p08-link-drop-", dir=os.environ["TMPDIR"]) as folder:
    root = Path(folder)
    assert root.stat().st_mode & 0o777 == 0o700
    scenario(root)
