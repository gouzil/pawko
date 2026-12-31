"""Isolated AVD → native Mac fixture. Forward frames, never synthesize a business reply."""
import base64
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import tempfile

from transport import android_command, exchange

if sys.flags.optimize:
    raise RuntimeError("relay checks require assertions")
serial, remote, executable, mode = sys.argv[1:]
assert mode in ("all", "mac-verify")
source = Path(os.environ["P08_PINNED_SOURCE"]).read_text()
golden = re.search(r'const EXPECTED: &str = "([a-zA-Z0-9_-]{43})"', source)[1]
assert Path(executable).is_file() and Path(executable).name == "p08-isolated"
adb = ["adb", "-s", serial]


def outputs(folder):
    return {p.name: (p.stat().st_ino, p.stat().st_mtime_ns, hashlib.sha256(p.read_bytes()).digest())
            for p in folder.glob("out_*")}


def scenario(case, root):
    install = secrets.token_hex(16)
    phone = android_command(serial, remote, install)
    mac = [executable, "mac", install]
    vault = root / f"pawko-p08-mac-{install}"
    local_env = dict(os.environ, TMPDIR=str(root))
    sent = total = probes = writes = 0
    counts = Counter()
    print("CASE", case, flush=True)

    def call(role, action, *, exit_code=0, capture=None, **fields):
        nonlocal sent, total, probes, writes
        counts[role, action] += 1
        print(f"{sum(counts.values()):02d}", end=" ", flush=True)
        diagnostics = []
        result = exchange(phone if role == "phone" else mac, {"action": action, **fields},
                          env=None if role == "phone" else local_env,
                          expect=exit_code, diagnostic=diagnostics.append, capture=capture)
        error, = diagnostics
        if exit_code == 2:
            print(role, action, "rejected exit=2")
            return
        if exit_code == 73:
            assert role == "mac" and action == "approve-loss"
            assert error.count("write_calls=1 receipt=lost") == 1 and offer["operation"] in error
            writes += 1
            print("mac approve-loss exit=73 stdout=empty write_calls=1 receipt=lost")
            return
        status = result["status"]
        if role == "mac" and action == "query" and status == "unknown":
            assert "delivery_reads=1" not in error and "write_calls=1" not in error
        if role == "phone":
            if action == "inspect":
                print("phone inspect", status, "mac_only=true required=2 cover=2")
                return result
            sent += result["submissions"]
            total += result["payload_bytes"]
            if status == "submitted":
                assert action == "send" and result["submissions"] == 1
            else:
                assert result["submissions"] == result["payload_bytes"] == 0
            print("phone", action, status, "payload_bytes=", result["payload_bytes"],
                  "submissions=", result["submissions"])
        else:
            assert result["write_calls"] == int(status == "written" and action == "approve")
            writes += result["write_calls"]
            if action == "query":
                probes += 1
            if status == "verified":
                assert result["cover"] == 2 and result["frame"]["digest"] == golden
                assert f"P08 verified={golden}" in error
                assert "delivery_reads=1 write_calls=0 cover=2" in error
                assert f"operation={offer['operation']} " in error
                assert all(result["frame"][k] == offer[k] for k in ("task", "operation", "executor"))
                assert result["frame"]["install"] == install
                print("mac query verified cover=2 delivery_reads=1 write_calls=0 digest_ok=1",
                      "reconcile_reads=" + re.search(r"reconcile_reads=(\d+)", error)[1])
            else:
                print("mac", action, status, "write_calls=", result["write_calls"])
        return result

    def phone_call(action, **fields):
        return call("phone", action, **fields)

    def mac_call(action, **fields):
        return call("mac", action, **fields)

    def recover(expected):
        lines = []
        pending = phone_call("recover", capture=lines.append)
        assert pending["status"] == "pending" and pending["frame"]["install"] == install
        wire = base64.b64decode(pending["frame"]["wire"], validate=True)
        assert len(wire) == pending["query_bytes"]
        assert json.loads(wire) == {"query": offer["operation"], "task": offer["task"],
                                    "executor": offer["executor"]}
        print("query_bytes=", len(wire))
        if mode == "mac-verify" and expected and probes == 1:
            # The pinned script reopens this installation, twice, before any receipt is forwarded.
            helper = Path(os.environ["P08_MAC_CHECK"])
            assert helper.stat().st_mode & 0o777 == 0o400
            check = subprocess.run(
                ["/usr/bin/python3", "-B", str(helper), executable, str(root), install],
                input=lines[0], capture_output=True, timeout=30, check=True,
                env={"PATH": "/usr/bin:/bin", "TMPDIR": str(root)})
            report = check.stdout.decode().splitlines()
            assert len(report) == 3 and report[-1] == (
                "P08_MAC_QUERY_PASS queries=2 new_exports=0 cover=2 encrypted_output_unchanged=true")
            for label, row in enumerate(report[:2], 1):
                assert row.endswith("cover=2 delivery_reads=1 write_calls=0")
                print("independent", label, "mac query verified delivery_reads=1 write_calls=0 cover=2")
            assert outputs(vault) == expected
            print(report[-1])
        answer = mac_call("query", frame=pending["frame"])
        assert outputs(vault) == expected
        return answer

    offer = phone_call("inspect")
    assert offer["status"] == "offer" and offer["executor"] == "fixture-mac"
    assert offer["required"] == ["red.png", "blue.png"] and offer["cover"] == 2
    assert offer["installed_locally"] is False and offer["version"] == "1.0.0" and offer["interface"] == 1
    home = f"{remote}/pawko-p08-phone-{install}"

    def no_phone_export():
        listing = subprocess.check_output(
            [*adb, "shell", "-T", f"find {home} -maxdepth 1 -name 'out_*'"], timeout=10)
        assert not listing

    if case in ("deny", "revoked"):
        assert phone_call(case) == {"status": "denied", "payload_bytes": 0, "submissions": 0}
        assert not vault.exists() and sent == total == writes == 0
        subprocess.run([*adb, "shell", "-T", f"test ! -e {home}/dispatch"], check=True, timeout=10)
        no_phone_export()
        print("receiver_invocations=0 exports=0 dispatch=absent")
        return

    submission = phone_call("send")
    assert submission["status"] == "submitted" and sent == 1 and total == 138
    frame = submission["frame"]
    assert frame["install"] == install
    wire = base64.b64decode(frame["wire"], validate=True)
    assert len(wire) == submission["wire_bytes"]
    data = json.loads(wire)
    assert [p[0] for p in data["photos"]] == offer["required"]
    assert sum(len(p[1]) for p in data["photos"]) == total and data["cover"] == 2
    assert all(data[k] == offer[k] for k in ("executor", "task", "operation", "interface", "package"))
    print("wire_bytes=", len(wire))
    assert b"excluded.png" not in wire and data["package_version"] == offer["version"]
    source_dir = f"{home}/source"

    def originals():
        cmd = f"cd {source_dir} && stat -c '%n %i %s %a' *.png && sha256sum *.png"
        return subprocess.check_output([*adb, "shell", "-T", cmd], timeout=10)

    before = originals()
    assert len(before.splitlines()) == 6
    for name, payload in data["photos"]:
        # Check the two original device bytes without logging source records or PNGs.
        assert (hashlib.sha256(bytes(payload)).hexdigest() + "  " + name).encode() in before.splitlines()
    if case == "interrupted":
        assert recover({})["status"] == "unknown" and not outputs(vault)
        assert originals() == before
        return

    if case == "duplicate":
        mac_call("receive", frame=dict(frame, install="0" * 32), exit_code=2)
        mac_call("receive", frame=dict(frame, wire="AA == "), exit_code=2)
        assert not outputs(vault)
    staged = mac_call("receive", frame=frame)
    assert staged["status"] == "review" and not outputs(vault)
    assert all(staged[k] == offer[k] for k in ("task", "operation", "executor", "cover", "required"))
    review = staged["review"]
    assert review and isinstance(review, str)
    mac_call("approve", review="wrong", exit_code=2)
    assert not outputs(vault)
    assert recover({}) == {"status": "unknown", "write_calls": 0}
    if case == "reject":
        assert mac_call("reject", review=review)["status"] == "denied"
        assert mac_call("approve", review=review)["status"] == "denied"
        assert not outputs(vault) and writes == 0 and originals() == before
        return
    if case == "approve":
        assert mac_call("approve", review=review) == {"status": "written", "write_calls": 1}
    else:
        mac_call("approve-loss", review=review, exit_code=73)
    initial = outputs(vault)
    assert len(initial) == 1 and writes == 1 and originals() == before
    no_phone_export()
    print("sources_unchanged=3 source_exports=0 encrypted_bytes=", next(vault.glob("out_*")).stat().st_size)
    assert mac_call("approve", review=review)["status"] == "unknown"
    if case == "duplicate":
        # Deliberate relay injection from memory, never part of a phone recovery.
        print("injected_delivery_bytes=", len(wire))
        assert mac_call("receive", frame=frame)["status"] == "unknown"
    assert outputs(vault) == initial
    # Make the synthetic originals unavailable after durable dispatch.
    subprocess.run([*adb, "shell", "-T", f"mv {source_dir} {source_dir}.offline"], check=True, timeout=10)
    if case == "missing":
        next(vault.glob("out_*")).unlink()
        for _ in range(2):
            assert recover({}) == {"status": "unknown", "write_calls": 0}
            assert not outputs(vault)
    else:
        first = recover(initial)
        assert first["status"] == "verified" and recover(initial) == first
        receipt = first["frame"]
        phone_call("accept", frame=dict(receipt, digest="wrong"), exit_code=2)
        for _ in range(2):
            assert phone_call("accept", frame=receipt)["status"] == "verified"
        assert phone_call("recover")["frame"] == receipt
        assert outputs(vault) == initial
    no_phone_export()
    assert counts["phone", "send"] == 1
    assert counts["mac", "receive"] == (4 if case == "duplicate" else 1)
    assert (sent, total, probes, writes) == (1, 138, 3, 1)
    print("submissions=1 additional_material=0 writes=1 outputs=", len(outputs(vault)))


with tempfile.TemporaryDirectory(prefix="p08-mac-", dir=os.environ["TMPDIR"]) as folder:
    root = Path(folder)
    assert root.stat().st_mode & 0o777 == 0o700
    cases = ("deny", "revoked", "reject", "approve-loss", "approve", "missing", "interrupted", "duplicate")
    for case in cases if mode == "all" else ("approve-loss",):
        scenario(case, root)
    print("P08_ANDROID_MAC_ISOLATED_OK")
