"""Run against the original and gated Mac bundles with synthetic Rust phone processes."""

import json
import secrets
import subprocess
import sys
import tempfile
from pathlib import Path

from review_window import show
from transport import exchange


def scenario(bundle, case, root):
    view = bundle / "Contents/MacOS/PawkoReview"
    helper = bundle / "Contents/Helpers/p08-isolated"
    install = secrets.token_hex(16)
    env = {"TMPDIR": str(root), "PATH": "/usr/bin:/bin"}
    vault = root / ("pawko-p08-mac-" + install)

    def call(role, action, code=0, **fields):
        logs = []
        result = exchange(
            [helper, role, install],
            dict(action=action, **fields),
            env=env,
            expect=code,
            diagnostic=logs.append,
        )
        if code:
            assert len(logs[0].encode()) == 50
        return result

    def stats(count):
        state = call("mac", "stats")
        assert state["exports"] == count == len(list(vault.glob("out_*")))
        assert state["cover"] == 2 and state["confirmed"] == bool(count)
        return state

    call("phone", "inspect")
    sent = call("phone", "send")
    assert sent["submissions"] == 1 and sent["payload_bytes"] == 138
    frame = sent["frame"]
    old = call("mac", "receive", frame=frame)["review"]
    prior = stats(0)

    def switch(code=0):
        change = call("phone", "request", change="agent")
        assert change["submissions"] == change["payload_bytes"] == 0
        return call("mac", "switch-agent", code, review=old, frame=change["frame"])

    if case == "early":
        # Observe the original press and completed write before delivering the switch.
        show(
            view,
            install,
            env,
            "approve",
            frame,
            old,
            0,
            ["READY", "PRESS approve", "RESULT write_calls=1"],
            ready=lambda: stats(0),
        )
        stats(1)
        switch(2)
        stats(1)
        print("original press_before_switch=1 switch_exit=2 exports=1")
        return

    if case == "close":
        show(
            view,
            install,
            env,
            "inspect",
            frame,
            old,
            0,
            ["READY", "RESULT write_calls=0"],
        )
        show(view, install, env, "close", frame, old, 2, ["READY", "REFUSED"])
        assert stats(0) == prior
        return

    if case == "reject":
        show(
            view,
            install,
            env,
            "reject",
            frame,
            old,
            0,
            ["READY", "PRESS reject", "RESULT write_calls=0"],
        )
        show(view, install, env, "approve", frame, old, 2, ["REFUSED"])
        assert stats(0) == prior
        return

    if case == "premature":
        request = {"action": "receive", "frame": frame, "review": old}
        result = subprocess.run(
            [view, install, "approve-gated"],
            env=env,
            timeout=20,
            capture_output=True,
            check=False,
            input=json.dumps(request).encode() + b"\n\x01",
        )
        assert result.returncode == 2 and not result.stdout
        assert b"P08_WINDOW_REFUSED" in result.stderr
        assert b"P08_WINDOW_PRESS" not in result.stderr
        assert stats(0) == prior
        print("premature release refused exports=0")
        return

    if case == "timeout":
        show(view, install, env, "approve-gated", frame, old, 2, ["READY", "REFUSED"])
        assert stats(0) == prior
        return

    def replace():
        nonlocal new
        assert stats(0) == prior
        new = switch()
        assert new["review"] != old and new["old_token"] == "stale"
        assert new["extra_permissions"] is False and new["agent"] == "date-first"
        state = stats(0)
        assert state["revision"] == 4 and state["checkpoints"] == 3
        assert all(new[k] == state[k] for k in state if k != "status")
        print("switch revision=4 old_token=stale exports=0")

    new = None
    if case == "interrupt":
        show(view, install, env, "manual", frame, old, -9, ["READY"], interrupt=True)
        for _ in range(2):
            pending = call("phone", "recover")
            assert pending["submissions"] == pending["payload_bytes"] == 0
            assert call("mac", "query", frame=pending["frame"]) == {
                "status": "unknown",
                "write_calls": 0,
            }
        assert stats(0) == prior
        ticket = old
    else:
        show(
            view,
            install,
            env,
            case,
            frame,
            old,
            2,
            ["READY", "PRESS approve", "REFUSED"],
            ready=replace,
        )
        stats(0)
        ticket = new["review"]
    show(
        view,
        install,
        env,
        "approve-loss",
        frame,
        ticket,
        73,
        ["READY", "PRESS approve", "RESULT write_calls=1 receipt=lost"],
    )
    stats(1)
    (output,) = vault.glob("out_*")

    def snapshot():
        return output.stat().st_ino, output.stat().st_mtime_ns, output.read_bytes()

    before = snapshot()
    for _ in range(2):
        pending = call("phone", "recover")
        assert pending["submissions"] == pending["payload_bytes"] == 0
        answer = call("mac", "query", frame=pending["frame"])
        assert (
            answer["status"] == "verified"
            and answer["cover"] == 2
            and answer["write_calls"] == 0
        )
        assert answer["frame"]["digest"] == prior["preview"]
        assert snapshot() == before
    assert call("phone", "accept", frame=answer["frame"])["status"] == "verified"
    stats(1)
    print(case, "exports=1 cover=2 reads=2")


if not __debug__:
    sys.exit("P08 host checks require assertions")

original, gated = (Path(arg).resolve(strict=True) for arg in sys.argv[1:])
assert original != gated
for bundle, cases in (
    (original, ("early", "approve", "interrupt", "close", "reject")),
    (gated, ("premature", "timeout", "approve-gated", "reject", "close")),
):
    for case in cases:
        with tempfile.TemporaryDirectory(dir=original.parent) as tmp:
            scenario(bundle, case, Path(tmp))
