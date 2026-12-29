"""Lost switch responses on a single installation. Never log frames, source bytes or review material."""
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
counts = {"checkpoints": 0, "exports": 0}
roles = set()
reads = []
sends = deliveries = payload = lost = 0


def call(role, action, *, code=0, discard=False, **fields):
    global sends, deliveries, payload, lost
    request = json.dumps(dict(action=action, **fields), separators=(",", ":")).encode() + b"\n"
    assert len(request) <= 4096
    output = subprocess.DEVNULL if discard else subprocess.PIPE
    with subprocess.Popen([binary, role, install], stdin=subprocess.PIPE, stdout=output,
                          stderr=subprocess.PIPE, env=dict(os.environ, TMPDIR=tmp)) as child:
        reply, diagnostics = child.communicate(request, timeout=10)
    assert child.pid not in roles and child.returncode == code, (role, action, child.returncode)
    roles.add(child.pid)
    assert len(diagnostics) <= 4096
    for name in counts:
        counts[name] += diagnostics.count(f"P034 {name} ".encode())
    if b"reconcile_reads=" in diagnostics:
        counters = dict(item.split(b"=", 1) for item in diagnostics.split() if b"=" in item)
        assert counters[b"write_calls"] == b"0"
        reads.append((int(counters[b"reconcile_reads"]), int(counters[b"delivery_reads"])))
    if discard:
        assert reply is None and not code and action in ("switch-agent", "switch-scheduler")
        lost += 1
        print(role, child.pid, action, "exit=0 response=discarded", counts, flush=True)
        return
    if code:
        assert not reply
        if code == 73:
            assert b"write_calls=1 receipt=lost" in diagnostics and b"stale_agent_write=denied" in diagnostics
        return
    assert len(reply) <= 4096 and reply.endswith(b"\n") and reply.count(b"\n") == 1
    data = json.loads(reply)
    if action == "stats":
        assert "review" not in data
        for key in counts:
            assert data[key] == counts[key]
    if role == "phone":
        sends += data.get("submissions", 0)
        payload += data.get("payload_bytes", 0)
        if action not in ("send", "inspect"):
            assert data["payload_bytes"] == data["submissions"] == 0
    if action == "receive":
        deliveries += 1
    if action == "query":
        assert not any(key in data for key in ("review", "proof"))
    return data


def phone(action, **fields):
    return call("phone", action, **fields)


def mac(action, **fields):
    return call("mac", action, **fields)


def inspect(label):
    data = mac("stats")
    assert data["cover"] == data["progress"] == 2 and data["draft"] and data["preview"]
    assert data["task"] == offer["task"] and data["write_calls"] == 0
    print(label, data["agent"], data["scheduler"], data["state"], data["revision"], counts, flush=True)
    return data


def check():
    pending = phone("recover")
    assert pending["status"] == "pending"
    reply = mac("query", frame=pending["frame"])
    assert reply["write_calls"] == 0
    return reply


def output():
    item, = folder.glob("out_*")
    return item


with tempfile.TemporaryDirectory(prefix="handoff-loss-", dir=os.environ["TMPDIR"]) as tmp:
    install = secrets.token_hex(16)
    folder = Path(tmp) / f"pawko-p08-mac-{install}"
    offer = phone("inspect")
    sent = phone("send")
    old = mac("receive", frame=sent["frame"])["review"]
    assert sent["payload_bytes"] == 138 and sent["submissions"] == 1
    del sent
    # Reopening can use only the protected executor copy and control messages.
    private = next(Path(tmp).glob("*-phone-*/source"))
    private.rename(Path(tmp) / "offline")
    before = inspect("before")
    assert before["agent"] == "original-first" and before["scheduler"] == "round-robin"
    assert before["progress"] == 2 and not before["confirmed"] and not before["exports"]
    assert before["checkpoints"] == 1
    request = phone("request", change="agent")["frame"]
    mac("switch-agent", frame=request, review=old, discard=True)
    switched = inspect("after_agent_restart")
    assert switched["agent"] == "date-first" and switched["state"] == "ready"
    for k in ("task", "cover", "confirmed", "preview", "progress", "draft", "resource",
              "received_scope", "scheduler", "state"):
        assert switched[k] == before[k]
    assert switched["revision"] == before["revision"] + 2
    assert switched["received_scope"] == "received-selection" and switched["resource"] == "private-album"
    print("preserved cover=2 progress=2 draft=equal confirmed=0 scope=equal preview=equal")
    assert counts == {"checkpoints": 3, "exports": 0}
    assert check() == {"status": "unknown", "write_calls":0}
    mac("switch-agent", frame=request, review=old, code=2)
    mac("approve", review=old, code=2)
    assert mac("stats") == switched
    transcript = mac("interview")
    assert transcript["segments"] == ["a1", "b1", "a2"] and not transcript["duplicate"]
    assert mac("interview")["duplicate"]
    print("agent replay=denied old_approve=denied segments=3 extra_submissions=0", flush=True)

    # The retired review is unusable. Reopen the sealed local view without a second receive.
    mac("resume-review", revision=before["revision"], code=2)
    review = mac("resume-review", revision=switched["revision"])
    assert review["status"] == "review" and review["review"] and review["review"] != old
    assert review["cover"] == 2 and review["write_calls"] == 0 and review["task"] == before["task"]
    assert review["required"] == offer["required"] and review["operation"] == offer["operation"]
    replacement = review["review"]
    assert mac("resume-review", revision=switched["revision"]) == review
    assert mac("stats") == switched
    mac("switch-agent", frame=request, review=replacement, code=2)
    assert check()["status"] == "unknown"
    assert mac("stats") == switched
    print("review_reopened new_credential=1 stale_revision=denied repeated_view_writes=0")
    mac("approve-loss", review=replacement, code=73)
    print("export_loss exit=73 stale_agent_write=denied write_calls=1")
    pending = inspect("after_export_restart")
    assert pending["state"] == "submitted" and pending["scheduler"] == "round-robin"
    assert pending["confirmed"] and counts == {"checkpoints": 7, "exports": 1}
    assert pending["preview"] == before["preview"]
    authorized = output()
    identity = authorized.stat().st_ino, authorized.read_bytes()
    scheduler = phone("request", change="scheduler")["frame"]
    mac("switch-scheduler", frame=scheduler, discard=True)
    active = inspect("after_scheduler_restart")
    assert active["scheduler"] == "priority" and active["agent"] == switched["agent"]
    assert active["revision"] == pending["revision"] + 2
    assert active["state"] == "submitted" and active["confirmed"]
    assert counts == {"checkpoints": 9, "exports": 1}
    for k in ("task", "agent", "resource", "received_scope", "preview", "progress", "draft", "cover", "confirmed", "state"):
        assert active[k] == pending[k]
    assert active["preview"] == before["preview"]
    assert active["cover"] == 2
    assert phone("recover")["status"] == "pending"
    assert not reads
    print("scheduler submitted_unchanged=1 original_dispatch=stale old_execute=denied dispatch=blocked")
    mac("resume-review", revision=active["revision"], code=2)
    mac("switch-agent", frame=request, review=old, code=2)
    mac("switch-scheduler", frame=scheduler, code=2)
    assert mac("stats") == active
    print("same_request_replays agent=2 scheduler=1 checkpoint_delta=0 export_delta=0")
    hidden = Path(tmp) / "missing"
    authorized.rename(hidden)
    for attempt in range(2):
        assert mac("late", frame=scheduler)["status"] == "stale"
        assert check() == {"status": "unknown", "write_calls": 0}
        assert mac("approve", review=replacement)["status"] == "unknown"
        assert not list(folder.glob("out_*"))
        unseen = inspect("unknown")
        assert unseen["state"] == "submitted" and unseen["revision"] == active["revision"] + attempt + 1
        assert unseen["preview"] == before["preview"]
    assert counts == {"checkpoints": 11, "exports": 1}
    assert reads == [(1, 0), (1, 0)]
    print("absent checks=2 reapprove_unknown=2 delivery=0 new_writes=0")
    hidden.rename(authorized)
    receipt = check()
    assert receipt["status"] == "verified" and receipt["cover"] == 2 and receipt["write_calls"] == 0
    assert receipt["frame"]["digest"] == before["preview"]
    assert receipt["frame"]["operation"] == offer["operation"]
    assert receipt["frame"]["task"] == offer["task"] and receipt["frame"]["executor"] == offer["executor"]
    assert receipt == check()
    assert reads == [(1, 0), (1, 0), (1, 1), (0, 1)]
    for _ in range(2):
        assert mac("late", frame=scheduler)["status"] == "stale"
        assert phone("accept", frame=receipt["frame"])["status"] == "verified"
    terminal = inspect("done")
    assert terminal["state"] == "verified" and terminal["confirmed"]
    mac("switch-scheduler", frame=scheduler, code=2)
    mac("switch-agent", frame=request, review=old, code=2)
    assert mac("stats") == terminal
    print("delayed_same_requests after_verified=2 checkpoint_delta=0 export_delta=0")
    assert terminal["preview"] == before["preview"] and counts == {"checkpoints": 14, "exports": 1}
    assert phone("recover")["frame"] == receipt["frame"]
    assert (output().stat().st_ino, output().read_bytes()) == identity
    final_transcript = mac("interview")
    assert final_transcript["revision"] == 3 and final_transcript["segments"] == transcript["segments"]
    assert final_transcript["duplicate"] and final_transcript["status"] == "active"
    assert (lost, sends, payload, deliveries) == (2, 1, 138, 1)
    print("late=4 stale=4 readbacks=2 ciphertext_unchanged=1",
          "receipt_matches_preview=1 agent_once=1 scheduler_once=1 interview=3 retries=0")
    print("P034 switch loss passed", len(roles), "processes dropped_switch_responses=2",
          "sends=1 payload=138 staged=1 cover=2 digest_matches=1 replay_writes=0", counts)
