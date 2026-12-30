"""Compare existing synthetic records after each isolated process exits."""
from hashlib import sha256
from pathlib import Path
import json
import re
import sqlite3
import sys


def digest(data):
    return sha256(data).hexdigest()


folder = Path(sys.argv[1])
stage = sys.argv[2]
route = folder.name
install = folder / "install"
room = install / "voice"
owner = int((folder / "owner.pid").read_text())
owner_log = (folder.parent / f"{route}-restart_owner_after_timeout-owner.log").read_text()
assert f"EXIT_POINT pid={owner} route={route} " in owner_log
journal = (room / "log").read_bytes()
assert f"log_sha256={digest(journal)}" in owner_log
rows = [json.loads(line) for line in journal.splitlines()]
# The earlier mute and cancellation reuse generation numbers. Locate this pair by request.
start, = [i for i, row in enumerate(rows) if row.get("request") == "c-across"
         and row["event"] == "capture_started"]
tail = rows[start:]
assert [(r["event"], r.get("request")) for r in tail[:4]] == [
    ("capture_started", "c-across"), ("playback_started", "p-across"),
    ("captured", "c-across"), ("played", "p-across"),
]
assert [tail[i]["sequence"] for i in (0, 1)] == [1, 2]
assert tail[0]["generation"] == tail[1]["generation"] == 1
assert tail[0]["binding"] == tail[1]["binding"]
records = tail[4:]
assert len(records) == {"none": 0, "capture": 1, "playback": 1, "both": 2}[route]
if records:
    assert records[0] == dict(event="stop_acknowledged", stop_generation=2,
                              capture=route != "playback", playback=route == "playback")
if route == "both":
    assert records[1] == dict(event="stopped", receipt=dict(
        binding=tail[0]["binding"], generation=1, stop_generation=2,
        capture_sequence=1, playback_sequence=2))
stops = sum(r["event"] == "stopped" for r in rows)
assert stops == 2 + int(route == "both")
assert not any(r["event"] == "confirmed" for r in rows)
assert not (room / "lock").exists()
files = {str(p.relative_to(room)): digest(p.read_bytes())
         for p in sorted(room.rglob("*")) if p.is_file()}
assert len(list((room / "results").iterdir())) == 4
assert not list((room / "confirmations").iterdir())
assert [r["receipt"]["request"] for r in rows if r["event"] == "result_stored"] == [
    "c-before", "p-before", "c-inside", "p-inside"]
callbacks = sum(p.read_bytes() == b"callback" for p in (room / "claims").iterdir())
assert callbacks == 3
print(f"CLAIMS route={route} phase={stage} registered_callbacks={callbacks}")

db_path = install / "state.sqlite"
db = sqlite3.connect(db_path.as_uri() + "?mode=ro", uri=True)
tables = sorted(name for name, in db.execute("SELECT name FROM sqlite_master WHERE type='table'"))
auth = {"authority", "authority_grants", "authority_gate"}
assert auth | {"drafts", "requests", "activations", "n07_audit"} <= set(tables)
business = {}
for name in tables:
    if name in auth:
        continue
    assert re.fullmatch(r"[a-zA-Z0-9_]+", name)
    data = sorted(repr(row) for row in db.execute(f'SELECT * FROM "{name}"'))
    business[name] = [len(data), digest(repr(data).encode())]
assert business["n07_audit"][0] == business["n07_by_app"][0] == 0
generation, = db.execute("SELECT generation FROM authority").fetchone()
grants, = db.execute("SELECT count(*) FROM authority_grants").fetchone()
gate, = db.execute("SELECT blocked FROM authority_gate").fetchone()
db.close()
snapshot = dict(owner=owner, inode=db_path.stat().st_ino, files=files, business=business)
mark = folder / "owner-snapshot.json"
if stage == "owner":
    mark.write_text(json.dumps(snapshot, sort_keys=True))
    print("BUSINESS", route, {k: v[0] for k, v in business.items()})
    print("TAIL", route, json.dumps(tail, separators=(",", ":")))
else:
    assert snapshot == json.loads(mark.read_text())
print(f"READBACK route={route} stage={stage} owner={owner} inode={snapshot['inode']} "
      f"gate_db={gate} generation={generation} grants={grants} "
      f"log={digest(journal)} files={len(files)} voice={digest(repr(files).encode())} "
      f"business={digest(repr(business).encode())} audit=0 results=4 confirmed=0 "
      f"all_stops={stops} across_stops={stops-2} resources=unobserved")
