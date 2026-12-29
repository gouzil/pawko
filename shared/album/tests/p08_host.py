"""Run two independent one-shot processes, never a library call or socket."""
import base64
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1]).resolve(strict=True)


def call(role, action, *, code=0, **fields):
    data = json.dumps(dict(action=action, **fields), separators=(",", ":")).encode() + b"\n"
    assert len(data) <= 4096
    with subprocess.Popen([binary, role, run], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, env=dict(os.environ, TMPDIR=str(root))) as p:
        try:
            p.stdin.write(data)
            p.stdin.flush()
            # Keep stdin open until exit. Waiting for EOF here would deadlock the relay.
            p.wait(timeout=10)
            out = p.stdout.read(4098)
            log = p.stderr.read()
            assert p.returncode == code, (action, p.returncode, log)
        finally:
            if p.poll() is None:
                p.kill()
                p.wait()
        print(role, p.pid, action, "exit", p.returncode, "stdin", len(data), "stdout", len(out),
              log.decode().strip(), flush=True)
        if code:
            assert not out
            return
        assert len(out) <= 4097 and out.endswith(b"\n") and out.count(b"\n") == 1
        return json.loads(out)


def query():
    pending = call("phone", "recover")
    assert pending["status"] == "pending" and pending["submissions"] == pending["payload_bytes"] == 0
    assert len(base64.b64decode(pending["frame"]["wire"])) == pending["query_bytes"]
    return call("mac", "query", frame=pending["frame"])


def outputs():
    return {p.name: (p.stat().st_ino, p.read_bytes()) for p in mac.glob("out_*")}


with tempfile.TemporaryDirectory(prefix="p08-host-", dir=os.environ["TMPDIR"]) as tmp:
    root = Path(tmp)
    for case in ("deny", "revoked", "reject", "approve-loss", "approve", "missing", "interrupted"):
        run = secrets.token_hex(16)
        mac = root / f"pawko-p08-mac-{run}"
        phone = root / f"pawko-p08-phone-{run}"
        print("case", case)
        offer = call("phone", "inspect")
        assert offer["executor"] == "fixture-mac" and offer["required"] == ["red.png", "blue.png"]
        assert offer["cover"] == 2 and not offer["installed_locally"]
        if case in ("deny", "revoked"):
            result = call("phone", case)
            assert result == {"status":"denied", "payload_bytes":0, "submissions":0}
            assert not mac.exists()
            continue
        submitted = call("phone", "send")
        assert submitted["submissions"] == 1 and submitted["payload_bytes"] == 138
        frame = submitted["frame"]
        wire = base64.b64decode(frame["wire"])
        assert len(wire) == submitted["wire_bytes"] and b"excluded.png" not in wire
        assert [p[0] for p in json.loads(wire)["photos"]] == offer["required"]
        print("submissions=1 png_bytes=138 wire_bytes=", len(wire))
        before = {p.name: (p.stat().st_ino,p.read_bytes()) for p in (phone/"source").iterdir()}
        if case == "interrupted":
            assert query()["status"] == "unknown"
            assert call("phone", "send")["status"] == "pending" and not outputs()
            continue
        call("mac", "receive", frame=dict(frame,install="0"*32),code=2)
        received = call("mac", "receive", frame=frame)
        assert received["status"] == "review" and not outputs()
        review = received["review"]
        call("mac", "approve", review="wrong",code=2)
        assert query()["status"] == "unknown" and not outputs()
        if case == "reject":
            assert call("mac", "reject", review=review)["status"] == "denied"
            assert call("mac", "approve", review=review)["status"] == "denied" and not outputs()
            continue
        if case == "approve":
            assert call("mac","approve",review=review)["status"] == "written"
        else:
            call("mac","approve-loss",review=review,code=73)
        initial = outputs()
        assert len(initial) == 1 and b"<figure>" not in next(iter(initial.values()))[1]
        assert call("mac","approve",review=review)["status"]=="unknown"
        assert call("mac","receive",frame=frame)["status"]=="unknown"
        assert before == {p.name:(p.stat().st_ino,p.read_bytes()) for p in (phone/"source").iterdir()}
        (phone/"source").rename(phone/"offline")
        if case == "missing":
            next(mac.glob("out_*")).unlink()
            for _ in range(2):
                assert query()["status"]=="unknown" and not outputs()
                assert call("phone","send")["status"]=="pending"
            continue
        first=query()
        assert first["status"]=="verified" and first["cover"]==2 and first["write_calls"]==0
        assert first==query() and outputs()==initial
        frame=first["frame"]
        call("phone","accept",frame=dict(frame,digest="bad"),code=2)
        for _ in range(2):
            assert call("phone","accept",frame=frame)["status"]=="verified"
        assert call("phone","recover")["frame"]==frame and outputs()==initial
        print("outputs=1 encrypted_bytes=",len(next(iter(initial.values()))[1]),"source_unchanged=true digest=",frame["digest"])
