"""Observe unmodified isolated roles over fresh local pipes, without selecting a receiver for them."""
import base64
import json
import os
from pathlib import Path
import secrets
import sys
import tempfile
from collections import Counter

from transport import exchange

(binary,) = sys.argv[1:]
if not __debug__ or not Path(binary).is_absolute():
    raise RuntimeError("Requires assertions and a private absolute fixture path")


def check(case, root, late=None):
    install = secrets.token_hex(16)
    calls = Counter()
    routed = Counter()
    env = {"TMPDIR": str(root), "PATH": "/usr/bin:/bin"}

    def call(role, action, expect=0, **fields):
        calls[role, action] += 1
        logs = []
        result = exchange(
            [binary, role, install], {"action": action, **fields},
            env=env, expect=expect, diagnostic=logs.append,
        )
        if expect:
            assert result is None
            if expect == 73:
                assert logs[0].count("write_calls=1 receipt=lost") == 1
            return
        if role == "phone":
            if result["status"] in ("submitted", "pending"):
                frame = result["frame"]
                assert frame["install"] == install
                data = base64.b64decode(frame["wire"], validate=True)
                body = json.loads(data)
                target = body["executor"]
                print("FRAME", case, action, target, len(data))
                assert target == offer["executor"]
                if "photos" in body:
                    assert [name for name, _ in body["photos"]] == offer["required"]
                    size = sum(len(raw) for _, raw in body["photos"])
                    assert size == result["payload_bytes"] == 138
                    assert len(data) == result["wire_bytes"] == 605
                    routed["submit_body"] += len(data)
                    routed["payload"] += size
                    routed["submissions"] += 1
                    return call("mac", "receive", frame=frame)
                assert body == {"query": offer["operation"], "task": offer["task"], "executor": target}
                assert len(data) == result["query_bytes"] == 109
                routed["query"] += len(data)
                return call("mac", "query", frame=frame)
            assert "wire" not in result.get("frame", {})
            if result["status"] != "offer":
                assert result["submissions"] == result["payload_bytes"] == 0
        return result

    def phone(action, **fields):
        return call("phone", action, **fields)

    offer = phone("inspect")
    assert offer["executor"] == "fixture-mac" and not offer["installed_locally"]
    if case in ("deny", "revoked"):
        assert phone(case)["status"] == "denied"
        assert phone("inspect") == offer
        assert late["install"] != install
        phone("accept", frame=late, expect=2)
        for action in ("recover", "send"):
            phone(action, expect=2)
        assert phone("inspect") == offer
        assert not list(root.rglob("dispatch")) and not list(root.rglob("received"))
        assert len(list(root.rglob("source"))) == 1
        assert all("-mac-" not in entry.name for entry in root.iterdir())
        assert not routed and not any(role == "mac" for role, _ in calls)
        print("REOPEN", case, "late_foreign=blocked recover=blocked send=blocked dispatch=absent")
    else:
        staged = phone("send")
        assert staged["status"] == "review" and staged["executor"] == offer["executor"]
        ticket = staged["review"]
        if case == "reject":
            assert call("mac", "reject", review=ticket)["status"] == "denied"
            assert call("mac", "approve", review=ticket)["status"] == "denied"
        else:
            call("mac", "approve-loss", review=ticket, expect=73)
        # Reopen the same private phone store. Even Send must now emit only a query.
        assert phone("inspect") == offer
        reply = phone("send")
        expected = "rejected" if case == "reject" else "verified"
        assert reply["status"] == expected and reply["write_calls"] == 0
        frame = reply["frame"]
        assert frame["executor"] == offer["executor"] and frame["install"] == install
        assert phone("accept", frame=frame)["status"] == expected
        (seal,) = root.rglob("dispatch")
        before = seal.read_bytes()
        for action in ["recover", "send", "accept"]:
            args = {"frame": frame} if action == "accept" else {}
            assert phone(action, **args)["status"] == expected
            assert seal.read_bytes() == before
        if case == "reject":
            phone("accept", frame=late, expect=2)
            assert seal.read_bytes() == before
            assert phone("recover")["status"] == "rejected"
        stats = call("mac", "stats")
        assert stats["exports"] == int(case == "approve-loss")
        assert (routed["submissions"], routed["query"]) == (1, 109)
        print("TERMINAL", case, expected, "late_duplicate=checked sealed_unchanged=1")
    exports = len(list(root.rglob("out_*")))
    assert exports == int(case == "approve-loss")
    processes = sum(n for (role, _), n in calls.items() if role == "phone")
    print(
        f"ROLE {case} offer={offer['executor']} phone_processes={processes}"
        f" receiver={calls['mac', 'receive']} queries={calls['mac', 'query']}"
        f" material={routed['payload']} control={routed['query']}"
        f" submit_body={routed['submit_body']} submissions={routed['submissions']} exports={exports}"
    )
    if case == "approve-loss":
        return frame


with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as work:
    for case in ("approve-loss", "deny", "revoked", "reject"):
        root = Path(work) / case
        root.mkdir(mode=0o700)
        if case == "approve-loss":
            late = check(case, root)
        else:
            check(case, root, late)
print("P08_REOPEN_AUDIT_OK")
