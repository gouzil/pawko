"""Mac-only P08 UI harness. Keep frames, grant bindings and replies inside pipes."""
import json
import os
from pathlib import Path
import secrets
import select
import subprocess
import sys
import tempfile
import time

app = Path(sys.argv[1]).resolve(strict=True)
core = app.parents[1] / "Helpers" / "p08-isolated"


def expect(ok, failure):
    if not ok:
        raise SystemExit(failure)


def invoke(command, request, code=0, expected=(), at_ready=None):
    line = json.dumps(request, separators=(",", ":")).encode() + b"\n"
    expect(len(line) <= 4096, "oversize command")
    env = {"PATH": "/usr/bin:/bin", "TMPDIR": str(base / ("phone" if command[1] == "phone" else "mac"))}
    with subprocess.Popen(command, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, bufsize=0) as child:
        try:
            child.stdin.write(line)
            child.stdin.flush()
            # Do not close stdin until exit. A frame ends at LF.
            markers = []
            end = time.monotonic() + 25
            while True:
                remaining = end - time.monotonic()
                expect(remaining > 0 and select.select([child.stderr], [], [], remaining)[0], "window timed out")
                row = child.stderr.readline(1024)
                if not row:
                    break
                if row.startswith(b"P08_WINDOW_"):
                    markers.append(row.decode().strip().split("P08_WINDOW_", 1)[1])
                    if markers[-1] == "READY" and at_ready:
                        at_ready()
            child.wait(timeout=5)
            output = child.stdout.read(4098)
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
        expect(child.returncode == code, f"unexpected {command[1]} exit {child.returncode}")
        expect(markers == list(expected), "NSH callbacks or counters differ")
        if code:
            expect(not output, "unexpected output on refusal or loss")
            return
        expect(output.endswith(b"\n") and len(output) <= 4097 and output.count(b"\n") == 1, "bad response")
        return json.loads(output)


def call(role, action, code=0, **kwargs):
    return invoke([core, role, install], dict(action=action, **kwargs), code)


def stats():
    return call("mac", "stats")


def window(mode, ticket, code, events, at_ready=None):
    return invoke([app, install, mode], dict(action="receive", frame=frame, review=ticket), code, events, at_ready)


def unchanged():
    expect(stats() == before and not list((base / "mac").rglob("out_*")), "state changed before press")


for case in ("reject", "approve", "approve-loss", "handoff"):
    with tempfile.TemporaryDirectory() as scratch:
        base = Path(scratch).resolve()
        for role in ("phone", "mac"):
            (base / role).mkdir(mode=0o700)
        install = secrets.token_hex(16)
        frame = call("phone", "send")["frame"]
        # An unmounted review cannot create a task.
        window("approve", "stale", 2, ["REFUSED"])
        expect(stats()["checkpoints"] == 0, "window staged a fresh task")
        pending = call("mac", "receive", frame=frame)
        ticket = pending["review"]
        before = stats()
        window("approve", "stale", 2, ["REFUSED"])
        unchanged()
        expect(pending["status"] == "review" and pending["write_calls"] == before["exports"] == 0, "not pending")
        expect(call("mac", "receive", frame=frame) == pending, "duplicate receive changed review")
        unchanged()
        if case == "handoff":
            def switch():
                unchanged()
                request = call("phone", "request", change="agent")
                global switched
                switched = call("mac", "switch-agent", frame=request["frame"], review=ticket)
            window("approve", ticket, 2, ["READY", "PRESS approve", "REFUSED"], switch)
            before = stats()
            expect(switched["old_token"] == "stale" and switched["review"] != ticket, "stale review revived")
            window("approve", ticket, 2, ["REFUSED"])
            call("mac", "approve", 2, review=ticket)
            unchanged()
            ticket = switched["review"]
            mode = "approve-loss"
        else:
            mode = case
        window("close", ticket, 2, ["READY", "REFUSED"], unchanged)
        unchanged()
        window("inspect", ticket, 0, ["READY", "RESULT write_calls=0"], unchanged)
        unchanged()
        expect(before["checkpoints"] == (3 if case == "handoff" else 1)
               and before["revision"] == (4 if case == "handoff" else 2)
               and before["cover"] == 2 and not before["confirmed"], "unexpected checkpoint or selection")
        print("P08_WINDOW_PRECHECK", case, "checkpoints", before["checkpoints"], "exports", before["exports"],
              "revision", before["revision"], "cover", before["cover"], "duplicate_stats_equal=true", flush=True)
        events = ["READY", "PRESS " + ("reject" if mode == "reject" else "approve")]
        if mode == "approve-loss":
            window(mode, ticket, 73, events + ["RESULT write_calls=1 receipt=lost"], unchanged)
        else:
            answer = window(mode, ticket, 0, events + ["RESULT write_calls=" + str(int(mode == "approve"))], unchanged)
            expect(answer["status"] == ("written" if mode == "approve" else "denied"), "wrong result")
        after = stats()
        if case == "reject":
            expect(before == after, "rejection changed checkpoints or export counters")
        window("approve", ticket, 2, ["REFUSED"])
        expect(after == stats() and after["exports"] == int(mode != "reject"), "duplicate action wrote")
        if mode == "reject":
            expect(call("mac", "approve", review=ticket)["status"] == "denied", "refusal did not persist")
            unchanged()
        else:
            env = {"PATH": "/usr/bin:/bin"}
            pending = call("phone", "recover")
            check = subprocess.run([sys.executable, "tools/verify-mac-p08.py", core, base / "mac", install],
                                input=json.dumps(pending).encode()+b"\n", env=env, capture_output=True, timeout=15)
            expect(check.returncode == 0 and b"P08_MAC_QUERY_PASS" in check.stdout, "protected readback failed")
            expect(stats()["exports"] == 1, "query exported")
        print("P08_WINDOW_PASS", case, "close_without_press_zero=true", "exports", after["exports"], "replay_blocked=true", flush=True)
