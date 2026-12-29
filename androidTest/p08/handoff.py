"""Run the unchanged shared P03/P04 scenario over private, one-shot ADB and Mac pipes."""
from collections import Counter
from contextlib import redirect_stdout
import hashlib
import io
import os
from pathlib import Path
import re
import runpy
import secrets
import sys
import tempfile

from transport import android_command, exchange

if sys.flags.optimize:
    raise RuntimeError("the shared scenario requires assertions")
serial, remote, binary, script = sys.argv[1:]
scenario = runpy.run_path(script)["scenario"]
install = secrets.token_hex(16)
phone = android_command(serial, remote, install)
mac = [binary, "mac", install]
golden = re.search(r'const EXPECTED: &str = "([a-zA-Z0-9_-]{43})"',
                   Path(os.environ["P08_PINNED_SOURCE"]).read_text())[1]
counts = Counter()
traffic = Counter()
receipt = None
offer = before = original = None
late = 0
steps = []


def artifact():
    files = list(vault.glob("out_*"))
    if not files:
        return None
    assert len(files) == 1 and not files[0].is_symlink()
    info = files[0].stat()
    assert info.st_nlink == 1 and info.st_uid == os.geteuid()
    return info.st_ino, info.st_mtime_ns, info.st_size, hashlib.sha256(files[0].read_bytes()).digest()


def toggle():
    if parked.exists():
        assert artifact() is None
        parked.rename(only)
        assert artifact() == original
        steps.append("RESTORE same_export=1")
    else:
        assert original and artifact() == original
        only.rename(parked)
        steps.append("HIDE synthetic_export_only=1")


def relay(command, request, *, expect, diagnostic):
    global offer, before, original, only, receipt, late
    action = request["action"]
    assert command in (phone, mac)
    role = "phone" if command == phone else "mac"
    logs = []
    result = exchange(command, request, env=mac_env if role == "mac" else None,
                      expect=expect, diagnostic=logs.append)
    log, = logs
    diagnostic(log)
    summary = [role, action, f"exit={expect}"]
    if result:
        summary.append(result["status"])
    if role == "mac":
        for line in log.splitlines():
            if line.startswith("P034 "):
                counts["checkpoints"] += line.startswith("P034 checkpoints ")
                counts["exports"] += line.startswith("P034 exports ")
                assert f"checkpoints={counts['checkpoints']} exports={counts['exports']}" in line
        assert counts["exports"] <= 1
        summary.extend([f"checkpoints={counts['checkpoints']}", f"exports={counts['exports']}"])
        if action == "receive":
            assert result["status"] == "review" and result["write_calls"] == 0
            assert all(result[k] == offer[k] for k in ("task", "operation", "executor", "cover", "required"))
        if expect == 73:
            assert action == "approve-loss" and "stale_agent_write=denied" in log
            assert "write_calls=1 receipt=lost" in log and counts["exports"] == 1
            original = artifact()
            assert original
            only, = vault.glob("out_*")
            summary.append("stale_agent_write=denied write_calls=1 receipt=lost stdout=empty")
        if action in ("stats", "switch-agent", "switch-scheduler") and result:
            for name in ("checkpoints", "exports"):
                assert counts[name] == result[name]
            assert result["task"] == offer["task"]
            assert result["cover"] == 2 and result["progress"] == 2
            assert result["confirmed"] == (counts["exports"] == 1)
            if before is None:
                before = result
            for name in ("task", "cover", "progress", "resource", "draft", "received_scope", "preview"):
                assert result[name] == before[name], name
            assert before["preview"] == golden
            summary.extend(f"{k}={result[k]}" for k in ("revision", "agent", "scheduler", "state", "confirmed",
                                                          "progress", "cover"))
            summary.append("same_task_draft_scope_preview=1")
        if action == "switch-agent":
            assert result["before"] != result["after"] and result["interview"] == 2
            summary.append("old_lease=stale changed_response=1 extra_permissions=0 interview=2")
        if action == "interview":
            assert result["segments"] == ["a1", "b1", "a2"]
            summary.append(f"segments=a1,b1,a2 duplicate={result['duplicate']}")
        if action == "switch-scheduler" and result:
            summary.append("old_dispatch=stale old_execute=denied dispatch=blocked")
        if action == "late":
            assert result == {"status": "stale", "write_calls": 0}
            late += 1
        if action == "query":
            assert result["write_calls"] == 0
            reads = re.search(r"reconcile_reads=(\d+)", log)
            if reads:
                summary.append("reconcile_reads=" + reads[1])
            if result["status"] == "verified":
                assert result["cover"] == 2 and result["frame"]["digest"] == golden
                assert result["frame"]["install"] == install
                assert all(result["frame"][k] == offer[k] for k in ("operation", "task", "executor"))
                assert "delivery_reads=1 write_calls=0 cover=2" in log
                assert f"P08 verified={golden}" in log
                receipt = result["frame"]
                summary.append("delivery_reads=1 cover=2 digest_ok=1")
            else:
                assert result["status"] == "unknown" and artifact() is None
            if result["status"] == "unknown" and parked.exists():
                assert "delivery_reads=0 write_calls=0 unresolved=true" in log
                summary.append("delivery_reads=0 unresolved=1")
            summary.append("write_calls=0")
        assert artifact() == (None if parked.exists() or not original else original)
    elif action == "inspect":
        offer = result
        assert offer["executor"] == "fixture-mac" and offer["installed_locally"] is False
        assert offer["cover"] == 2 and offer["required"] == ["red.png", "blue.png"]
    else:
        assert result["frame"]["install"] == install
        traffic["submissions"] += result["submissions"]
        traffic["payload"] += result["payload_bytes"]
        if action == "send":
            assert result["submissions"] == 1 and result["payload_bytes"] == 138
            summary.append(f"wire_bytes={result['wire_bytes']}")
            assert result["wire_bytes"] == 605
        else:
            assert result["submissions"] == result["payload_bytes"] == 0
        if result["status"] == "verified":
            assert receipt and result["frame"] == receipt
        if action == "request":
            summary.append(request["change"])
        if "query_bytes" in result:
            traffic["query"] += result["query_bytes"]
            summary.append(f"query_bytes={result['query_bytes']}")
        summary.append(f"payload_bytes={result['payload_bytes']} submissions={result['submissions']}")
    steps.append(" ".join(summary))
    return result


with tempfile.TemporaryDirectory(prefix="p034-", dir=os.environ["TMPDIR"]) as temp:
    root = Path(temp)
    assert root.stat().st_mode & 0o777 == 0o700
    vault = root / f"pawko-p08-mac-{install}"
    parked = root / "unavailable"
    mac_env = {"TMPDIR": temp, "PATH": "/usr/bin:/bin"}
    try:
        # The reference runner prints review handles. Retain only checked public facts.
        with redirect_stdout(io.StringIO()):
            scenario(relay, phone, mac, hide_output=toggle)
        assert traffic["submissions"] == 1 and traffic["payload"] == 138
        assert counts["exports"] == 1 and receipt and late == 4
        assert counts["checkpoints"] == 14
        assert traffic["query"] == 5 * 109
        assert not parked.exists() and artifact() == original
    finally:
        for index, item in enumerate(steps, 1):
            print(f"{index:02d}", item, flush=True)
    print("P034_ANDROID_MAC_OK", dict(counts), dict(traffic), "late=4 cover=2")
