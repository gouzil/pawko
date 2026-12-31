"""Independent Versions database. The two old IDs remain pending on disk."""
from pathlib import Path
import hashlib
import json
import sys
from versions import Versions

job, phase = Path(sys.argv[1]), sys.argv[2]
fixture = job / "install"
packages = [(fixture / f"v{i}.nshpkg").read_bytes() for i in (1, 2, 3, 4)]
base, _, held, revision = packages
header = json.loads(base[12:12 + int.from_bytes(base[8:12], "little")])
app, caps = header["app"]["id"], header["capabilities"]
old = ["network-preview", "preview-withdrawn"]
fresh = "separate-revision"
expected = dict(zip(["replay-1", *old, fresh], packages))
# Match the prior synthetic host's independent approval for build 4 only.
actions = {"open", "preview"}
def verify(user, resource, request, package):
    return user == "alice" and resource == app and expected[request] == package

def connect():
    return Versions(job / "ordinary.sqlite", "alice", job / "target/debug/verify",
                    (fixture / "root.pub").read_text().strip(), "0.11.1",
                    lambda user, resource, action: user == "alice" and resource == app and action in actions,
                    verify)

def entries():
    rows = service.pending(app)
    assert all(hashlib.sha256(source.encode()).hexdigest() == digest for _, source, digest in rows)
    return [row[0] for row in rows]

service = connect()
if phase == "offline":
    service.save(app, "Demo", "approved test", {"total": 30000, "weights": [2, 3, 4]})
    for rid in [*old, fresh]:
        service.enqueue(app, rid)
        assert service.resume(app, rid, None, caps, False) == "waiting"
    assert entries() == [*old, fresh]
    assert service.db.execute("select count(*) from candidates").fetchone() == (0,)
    print("OFFLINE", entries(), "waiting=3 previews=0")
elif phase == "restore":
    assert entries() == [*old, fresh]
    assert service.resume(app, fresh, None, caps, False) == "waiting"
    # Explicit negative controls at the host boundary, no queue worker.
    for rid in old:
        try:
            service.resume(app, rid, expected[rid], caps, True)
        except (PermissionError, ValueError) as error:
            assert ("capability approval mismatch" in str(error) if rid == old[0] else str(error) == "enable denied")
            print("EXPLICIT", rid, str(error))
        else:
            raise AssertionError(rid)
    assert entries() == [*old, fresh]
    assert service.db.execute("select count(*) from activations").fetchone() == (0,)
    assert service.db.execute("select request from candidates").fetchall() == [(old[1],)]
    try:
        service.resume(app, fresh, held, caps, True)
    except PermissionError as error:
        assert str(error) == "isolated build attestation missing"
    else:
        raise AssertionError("old result reused")
    # The legacy grant callback has no request parameter. Scope this fixture to the
    # exact selected package and close it before any other call.
    actions.add("enable")
    selected = entries().index(fresh)
    assert selected == 2
    assert service.resume(app, entries()[selected], revision, caps, True) == "enabled"
    actions.remove("enable")
elif phase == "repeat":
    assert entries() == old
    assert service.reopen(app, caps) == revision
    actions.add("enable")
    assert service.resume(app, fresh, revision, caps, True) == "already_enabled"
    print("RECEIPT confirmed=true repeat=already_enabled")
    actions.remove("enable")
else:
    raise AssertionError(phase)
assert service.open(app) == ("Demo", "approved test", {"total":30000,"weights":[2,3,4]})
active = service.db.execute("select request,build from activations").fetchall()
assert active == ([] if phase == "offline" else [(fresh,4)])
print(f"LEGACY phase={phase} visible={entries()} activations={active} draft_equal=true")
service.close()
