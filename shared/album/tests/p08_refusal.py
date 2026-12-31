"""P08 isolated decisions only. Never print role frames, review values or proof bytes."""
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile

if not __debug__:
    sys.exit(2)
binary = Path(sys.argv[1]).resolve(strict=True)


def call(role, action, code=0, **fields):
    line = json.dumps(dict(action=action, **fields), separators=(",", ":")).encode() + b"\n"
    assert len(line) <= 4096
    result = subprocess.run([binary, role, run], input=line, capture_output=True, timeout=10,
                            env=dict(os.environ, TMPDIR=str(root)))
    assert result.returncode == code and len(result.stdout) <= 4096, (role, action, result.returncode)
    if code:
        assert not result.stdout
        return
    return json.loads(result.stdout)


def phone(*args, **kwargs):
    return call("phone", *args, **kwargs)


def mac(*args, **kwargs):
    return call("mac", *args, **kwargs)


def ask():
    pending = phone("recover")
    assert pending["status"] == "pending" and pending["payload_bytes"] == pending["submissions"] == 0
    return mac("query", frame=pending["frame"])


def expect_pending():
    assert ask() == {"status": "unknown", "write_calls": 0}
    assert phone("send")["submissions"] == 0


def final(frame):
    done = {"status":"rejected","payload_bytes":0,"submissions":0}
    for _ in range(2):
        assert phone("accept", frame=frame) == done
        assert phone("recover") == phone("send") == done
    phone("request", change="agent", code=2)
    phone("accept", frame=success, code=2)
    assert phone("recover") == done
    assert mac("stats")["exports"] == 0 and not list(folder.glob("out_*"))
    assert mac("stats")["checkpoints"] in (1, 3)


with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
    root = Path(tmp)
    for case in ("direct", "switch", "wrong-round", "damaged", "uncommitted", "lost", "missing", "approved"):
        run = secrets.token_hex(16)
        folder = root / f"pawko-p08-mac-{run}"
        submitted = phone("send")
        assert submitted["submissions"] == 1 and submitted["payload_bytes"] == 138
        staged = mac("receive", frame=submitted["frame"])
        assert staged["status"] == "review" and staged["cover"] == 2
        old = current = staged["review"]
        before = mac("stats")
        assert before["revision"] == 2 and before["exports"] == 0
        expect_pending()  # Inspector/window closed. No durable decision.
        if case == "switch":
            change = phone("request", change="agent")
            new = mac("switch-agent", frame=change["frame"], review=old)
            assert new["revision"] == 4
            current = new["review"]
            mac("reject", review=old, code=2)
            mac("approve", review=old, code=2)
            expect_pending()
        if case in ("lost", "missing", "approved"):
            if case == "approved":
                assert mac("approve", review=current)["write_calls"] == 1
            else:
                mac("approve-loss", review=current, code=73)
            assert mac("reject", review=current)["status"] == "unknown"
            if case == "missing":
                next(folder.glob("out_*")).unlink()
                expect_pending()
                assert mac("stats")["exports"] == 1
                print(case, "unknown no_refusal=1 writes=1 retries=0")
                continue
            received = ask()
            assert received["status"] == "verified" and received["cover"] == 2
            success = received["frame"]
            assert phone("accept", frame=success)["status"] == "verified"
            assert mac("stats")["exports"] == 1
            print(case, "verified exports=1")
            continue
        if case == "uncommitted":
            (folder / "refused").mkdir()
            mac("reject", review=current, code=2)
            mac("query", frame=phone("recover")["frame"], code=2)
            assert phone("recover")["status"] == "pending"
            assert mac("stats")["exports"] == 0
            print(case, "blocked pending exports=0")
            continue
        assert mac("reject", review=current) == {"status":"denied","write_calls":0}
        assert mac("approve", review=current) == {"status":"denied","write_calls":0}
        reply = ask()
        assert reply["status"] == "rejected" and reply["write_calls"] == 0
        assert reply == ask()
        assert mac("reject",review=current)=={"status":"denied","write_calls":0}
        assert mac("approve-loss",review=current)=={"status":"denied","write_calls":0}
        assert mac("receive",frame=submitted["frame"])=={"status":"denied","write_calls":0}
        frame = reply["frame"]
        assert not {"review","token","permit"}.intersection(frame)
        assert frame["revision"] == (4 if case == "switch" else 2)
        if case == "damaged":
            marker = folder / "refused"
            marker.write_bytes(marker.read_bytes()[:-1])
            mac("query", frame=phone("recover")["frame"], code=2)
            assert phone("recover")["status"] == "pending"
            assert mac("stats")["exports"] == 0
            print(case, "indeterminate pending exports=0")
            continue
        if case == "wrong-round":
            phone("request", change="agent")
            phone("accept",frame=frame,code=2)
            assert phone("recover")["status"] == "pending"
            print(case, "superseded receipt denied pending exports=0")
            continue
        for key in ("install", "task", "operation", "executor", "preview_digest", "decision", "revision", "proof"):
            phone("accept",frame=dict(frame,**{key:99 if key=="revision" else "wrong"}),code=2)
            assert phone("recover")["status"]=="pending"
        phone("accept",frame={k:v for k,v in frame.items() if k!="proof"},code=2)
        if case == "direct":
            other=frame
            success={k:v for k,v in frame.items() if k not in ("proof","decision","revision","preview_digest")}
            success["digest"]=frame["preview_digest"]
        else:
            phone("accept",frame=other,code=2)
            phone("accept",frame=dict(frame,proof=other["proof"]),code=2)
        if case == "direct":
            dispatch = next(root.glob("*-phone-*/dispatch"))
            backup = dispatch.read_bytes()
            dispatch.unlink()
            dispatch.mkdir()
            phone("accept", frame=frame, code=2)
            phone("recover", code=2)
            dispatch.rmdir()
            dispatch.write_bytes(backup)
            dispatch.chmod(0o600)
            assert phone("recover")["status"] == "pending"
        final(frame)
        assert mac("stats")["exports"] == 0
        print(case, "revision",frame["revision"],"rejected durable=1 duplicate=1 stale=denied sends=1 replay=0 exports=0")
    phone("accept",frame=other,code=2)
    assert phone("recover")["status"]=="verified"
    print("P08 refusal cases passed")
