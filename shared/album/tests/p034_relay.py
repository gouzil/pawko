"""P03/P04 on one synthetic operation. Supply an exchange compatible with transport.py."""
import os
import json
import secrets
import subprocess
import sys
import tempfile
from pathlib import Path


def scenario(exchange, phone, mac, *, hide_output=None):
    def call(role, action, *, code=0, **fields):
        logs = []
        answer = exchange(role, {"action": action, **fields}, expect=code, diagnostic=logs.append)
        print(action, code, answer["status"] if answer else "-", logs[0].strip() or ".", flush=True)
        return answer

    def stats():
        return call(mac, "stats")

    def change(service):
        req = call(phone, "request", change=service)
        assert req["status"] == "request" and req["payload_bytes"] == req["submissions"] == 0
        return req["frame"]

    def check():
        query = call(phone, "recover")
        assert query["status"] == "pending" and query["payload_bytes"] == query["submissions"] == 0
        return call(mac, "query", frame=query["frame"])

    offer = call(phone, "inspect")
    submitted = call(phone, "send")
    assert submitted["submissions"] == 1 and submitted["payload_bytes"] == 138
    staged = call(mac, "receive", frame=submitted["frame"])
    old = staged["review"]
    before = stats()
    assert before["agent"] == "original-first" and before["scheduler"] == "round-robin"
    assert before["exports"] == 0 and not before["confirmed"] and before["draft"]
    agent = change("agent")
    switched = call(mac, "switch-agent", review=old, frame=agent)
    print("P03", switched, flush=True)
    assert switched["status"] == "review" and switched["review"] != old
    assert switched["old_token"] == "stale" and switched["interview"] == 2
    assert not switched["extra_permissions"] and switched["preview"] and switched["received_scope"]
    assert switched["before"] != switched["after"] and switched["draft"] in switched["after"]
    assert switched["agent"] == "date-first" and switched["exports"] == 0
    assert switched["cover"] == 2 and switched["progress"] == 2 and not switched["confirmed"]
    for key in ("cover", "draft", "progress", "confirmed", "resource", "scheduler", "task", "state", "preview", "received_scope"):
        assert switched[key] == before[key]
    call(mac, "approve", review=old, code=2)
    assert stats()["revision"] == switched["revision"]
    assert stats()["exports"] == 0 and check()["status"] == "unknown"
    transcript = call(mac, "interview")
    assert transcript["segments"] == ["a1", "b1", "a2"] and not transcript["duplicate"]
    assert call(mac, "interview")["duplicate"]
    print("P03 interview", transcript, flush=True)
    call(mac, "approve-loss", review=switched["review"], code=73)
    pending = stats()
    assert pending["state"] == "submitted" and pending["exports"] == 1
    assert pending["agent"] == "date-first" and pending["scheduler"] == "round-robin"
    scheduler = change("scheduler")
    call(mac, "switch-scheduler", frame=agent, code=2)
    current = call(mac, "switch-scheduler", frame=scheduler)
    assert current["scheduler"] == "priority" and current["agent"] == pending["agent"]
    assert current["dispatch"] == "blocked" and current["state"] == "submitted"
    assert current["old_dispatch"] == "stale" and current["old_execute"] == "denied"
    assert current["exports"] == 1 and current["checkpoints"] > pending["checkpoints"]
    assert current["operation"] == offer["operation"] and current["task"] == offer["task"]
    print("P04", current, flush=True)

    def late():
        assert call(mac, "late", frame=scheduler)["status"] == "stale"
        assert call(mac, "late", frame=scheduler)["status"] == "stale"

    checkpoint = stats()
    late()
    assert stats() == checkpoint
    if hide_output:
        hide_output()
        for _ in range(2):
            assert check() == {"status": "unknown", "write_calls": 0}
            assert call(mac, "approve", review=switched["review"])["status"] == "unknown"
            blocked = stats()
            assert blocked["state"] == "submitted" and blocked["exports"] == 1
        hide_output()
    receipt = check()
    assert receipt["status"] == "verified" and receipt["cover"] == 2 and receipt["write_calls"] == 0
    assert receipt == check()
    late()
    for _ in range(2):
        assert call(phone, "accept", frame=receipt["frame"])["status"] == "verified"
    assert call(phone, "recover")["frame"] == receipt["frame"]
    final = stats()
    assert final["state"] == "verified" and final["exports"] == 1
    assert final["checkpoints"] > current["checkpoints"]
    assert call(mac, "interview")["revision"] == 3
    print("P034 verified", final, flush=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Assertions required")
    binary = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="relay-", dir=os.environ["TMPDIR"]) as temp:
        root = Path(temp)
        run = secrets.token_hex(16)
        counts = {"checkpoints": 0, "exports": 0}

        def exchange(cmd, request, *, expect, diagnostic):
            line = json.dumps(request, separators=(",", ":")).encode() + b"\n"
            assert len(line) <= 4096
            with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, env=dict(os.environ, TMPDIR=temp)) as process:
                try:
                    process.stdin.write(line)
                    process.stdin.flush()
                    process.wait(timeout=10)
                    result = process.stdout.read(4097)
                    log = process.stderr.read(4097).decode()
                finally:
                    if process.poll() is None:
                        process.kill()
                        process.wait()
            assert process.returncode == expect, (cmd[1], request["action"], process.returncode, log)
            assert len(result) <= 4096 and len(log) <= 4096
            diagnostic(log)
            print("pid", process.pid, cmd[1], "stdin", len(line), "stdout", len(result), end=" ")
            counts["exports"] += log.count("P034 exports ")
            counts["checkpoints"] += log.count("P034 checkpoints ")
            if expect:
                assert not result
                if expect == 73:
                    assert "write_calls=1 receipt=lost" in log and "stale_agent_write=denied" in log
                return
            assert result.endswith(b"\n") and result.count(b"\n") == 1
            data = json.loads(result)
            if request["action"] == "stats":
                for key in counts:
                    assert data[key] == counts[key]
            return data

        def output():
            folder = root / f"pawko-p08-mac-{run}"
            return list(folder.glob("out_*"))

        saved = []
        archived = root / "unavailable"

        def toggle():
            if archived.exists():
                archived.rename(saved.pop())
            else:
                original, = output()
                saved.append(original)
                original.rename(archived)

        scenario(exchange, [binary, "phone", run], [binary, "mac", run], hide_output=toggle)
        assert counts["exports"] == len(output()) == 1
        print("P034 independent roles passed", counts)
