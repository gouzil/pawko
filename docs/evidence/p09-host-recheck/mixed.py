# Reuse the original scenario and change only which native executable runs each role.
import contextlib
import io
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path("shared/album/tests").resolve()))
from p034_relay import scenario


def run_pair(phone, mac, restart):
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        run = secrets.token_hex(16)
        folder = Path(tmp) / f"pawko-p08-mac-{run}"
        counts = {"checkpoints": 0, "exports": 0}
        product = holder = digest = None
        pids = set()

        def output():
            item, = folder.glob("out_*")
            return item

        def fingerprint():
            file = output()
            return file.stat().st_ino, file.read_bytes()

        def exchange(cmd, request, *, expect, diagnostic):
            nonlocal product, digest
            action, role = request["action"], cmd[1]
            binary = restart if restart and product else cmd[0]
            line = json.dumps(request, separators=(",", ":")).encode() + b"\n"
            assert len(line) <= 4096
            with subprocess.Popen([binary, role, run], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, env=dict(os.environ, TMPDIR=tmp)) as child:
                reply, raw = child.communicate(line, timeout=10)
            assert child.pid not in pids and child.returncode == expect, (role, action, child.returncode)
            pids.add(child.pid)
            assert max(len(reply), len(raw)) <= 4096
            trace = raw.decode()
            diagnostic(trace)
            counts["exports"] += trace.count("P034 exports ")
            counts["checkpoints"] += trace.count("P034 checkpoints ")
            if expect:
                assert not reply
                if expect == 73:
                    assert "stale_agent_write=denied" in trace and "write_calls=1 receipt=lost" in trace
                    product = fingerprint()
                return None
            assert reply.endswith(b"\n") and reply.count(b"\n") == 1
            answer = json.loads(reply)
            if action == "stats":
                for k, n in counts.items():
                    assert answer[k] == n
            if action == "switch-agent":
                digest = answer["preview"]
            if action == "query" and answer["status"] == "verified":
                assert answer["frame"]["digest"] == digest and fingerprint() == product
            return answer

        def toggle():
            nonlocal holder
            saved = Path(tmp) / "unavailable"
            if holder is None:
                holder = output()
                holder.rename(saved)
            else:
                saved.rename(holder)
                holder = None

        with contextlib.redirect_stdout(io.StringIO()):
            scenario(exchange, [phone, "phone", run], [mac, "mac", run], hide_output=toggle)
        assert counts == {"checkpoints": 14, "exports": 1}
        assert fingerprint() == product and holder is None
        print("phone", phone.parents[3].name, "mac", mac.parents[3].name,
              "post_loss", restart.parents[3].name if restart else "unchanged",
              "roles", len(pids), counts, "digest_match=1 cover=2 immutable_output=1")


if __name__ == "__main__":
    if not __debug__:
        sys.exit(2)
    old, new = [Path(p).resolve(strict=True) for p in sys.argv[1:]]
    for args in [(old, new, None), (new, old, None), (new, new, old), (old, old, new)]:
        run_pair(*args)
