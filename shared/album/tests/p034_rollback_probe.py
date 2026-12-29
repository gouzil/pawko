"""Whole-vault-directory rollback control. Never logs frames, review values or proof bytes."""
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile

if not __debug__:
    sys.exit("Assertions required")
binary = Path(sys.argv[1]).resolve(strict=True)
label = sys.argv[2] if len(sys.argv) > 2 else "probe"


def call(role, action, **fields):
    line = json.dumps(dict(action=action, **fields), separators=(",", ":")).encode() + b"\n"
    assert len(line) <= 4096
    result = subprocess.run([binary, role, install], input=line, capture_output=True, timeout=10,
                            env=dict(os.environ, TMPDIR=tmp))
    assert len(result.stdout) <= 4096 and len(result.stderr) <= 4096
    return result


def value(result):
    if result.returncode or not result.stdout:
        return None
    return json.loads(result.stdout)


with tempfile.TemporaryDirectory(prefix="anchor-rollback-", dir=os.environ["TMPDIR"]) as tmp:
    install = secrets.token_hex(16)
    folder = Path(tmp) / f"pawko-p08-mac-{install}"
    offer = value(call("phone", "inspect"))
    sent = value(call("phone", "send"))
    received = value(call("mac", "receive", frame=sent["frame"]))
    assert offer and sent["submissions"] == 1 and received["status"] == "review"
    before = {p.name: p.read_bytes() for p in folder.iterdir() if p.is_file()}
    request = value(call("phone", "request", change="agent"))["frame"]
    switched = value(call("mac", "switch-agent", frame=request, review=received["review"]))
    assert switched and switched["revision"] == 4 and switched["exports"] == 0
    # Revert the whole vault directory, leaving any independent anchor in place.
    for path in list(folder.iterdir()):
        if path.is_file() and path.name not in before:
            path.unlink()
    for name, data in before.items():
        path = folder / name
        path.write_bytes(data)
        path.chmod(0o600)
    stats = call("mac", "stats")
    stats_value = value(stats)
    resumed = call("mac", "resume-review", revision=2)
    resumed_value = value(resumed)
    verified = call("mac", "verify-handoff")
    verified_value = value(verified)
    outputs = list(folder.glob("out_*"))
    print(f"{label} rev2_stats_rc={stats.returncode}",
          f"rev2_stats_revision={stats_value.get('revision') if stats_value else '-'}",
          f"old_review_rc={resumed.returncode}",
          f"old_review_status={resumed_value.get('status') if resumed_value else '-'}",
          f"verify_rc={verified.returncode}",
          f"verify_status={verified_value.get('status') if verified_value else '-'}",
          f"verify_conflict={verified_value.get('conflict') if verified_value else '-'}",
          f"outputs={len(outputs)}")
