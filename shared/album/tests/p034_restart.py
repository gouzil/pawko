"""Lost switch responses on a single installation. Never log frames, source bytes or review material."""
from concurrent.futures import ThreadPoolExecutor
import fcntl
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import threading

if not __debug__:
    sys.exit("Assertions required")
binary = Path(sys.argv[1]).resolve(strict=True)
scenario = sys.argv[2] if len(sys.argv) > 2 else "--lost"
submitted = scenario in ("--submitted", "--submitted-baseline")
assert submitted or scenario in ("--lost", "--interrupt", "--agent-rebind", "--agent-staged",
                    "--host-rebind", "--host-recover")
interrupt = scenario == "--interrupt"
counts = {"checkpoints": 0, "exports": 0}
roles = set()
reads = []
sends = deliveries = payload = lost = 0


def call(role, action, *, code=0, discard=False, point="", env_extra=None, race=None, **fields):
    global sends, deliveries, payload, lost
    request = json.dumps(dict(action=action, **fields), separators=(",", ":")).encode() + b"\n"
    assert len(request) <= 4096
    output = subprocess.DEVNULL if discard else subprocess.PIPE
    env = {key: value for key, value in os.environ.items()
           if not key.startswith("P034_HOST_")}
    env.update(TMPDIR=tmp, P034_EXIT_AT=point)
    if submitted:
        env.update(P034_HOST_INSTALL=install, P034_HOST_AUTH_CURRENT="1",
                   P034_HOST_REVOCATION_EPOCH="1")
    if env_extra:
        env.update(env_extra)
    if point:
        assert role == "mac" and not discard
        code = 75
    with subprocess.Popen([binary, role, install], stdin=subprocess.PIPE, stdout=output,
                          stderr=subprocess.PIPE, env=env) as child:
        if race:
            race.wait(timeout=10)
        reply, diagnostics = child.communicate(request, timeout=10)
    if race and child.returncode == 2:
        assert reply is None and child.pid not in roles
        assert b"P034 checkpoints " not in diagnostics and b"P034 exports " not in diagnostics
        roles.add(child.pid)
        return "denied"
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
        assert reply is None and not code and action in ("switch-agent", "switch-scheduler", "recover-agent")
        lost += 1
        print(role, child.pid, action, "exit=0 response=discarded", counts, flush=True)
        return
    if code:
        assert not reply
        if point:
            assert f"P034 interrupted={point}".encode() in diagnostics
            print(point, child.pid, "exit=75 stdout=empty", counts, flush=True)
        if code in (73, 75) and action == "approve-loss" and not submitted:
            assert b"stale_agent_write=denied" in diagnostics
        if code == 73:
            assert b"write_calls=1 receipt=lost" in diagnostics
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


def verify(env=None, code=0):
    return mac("verify-handoff", code=code, env_extra=env)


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
    assert before["checkpoints"] == 1 and before["revision"] == 2
    incomplete = scenario in ("--agent-rebind", "--agent-staged",
                              "--host-rebind", "--host-recover")
    host_rebind = scenario == "--host-rebind"
    host_recover = scenario == "--host-recover"
    if incomplete:
        checkpoint, = folder.glob("task_*")
        prior = checkpoint.read_bytes()
    if submitted:
        mac("approve-loss", review=old, code=73)
        print("original_agent exit=73 write_calls=1 receipt=lost")
        submitted_state = inspect("submitted_before_agent")
        assert submitted_state["state"] == "submitted" and submitted_state["confirmed"]
        assert counts == {"checkpoints": 5, "exports": 1}
        initial_file = output().stat().st_ino, output().read_bytes()
    request = phone("request", change="agent")["frame"]
    if incomplete:
        exit_point = ("agent-rebind" if host_rebind else
                      "agent-staged" if scenario in ("--agent-staged", "--host-recover")
                      else scenario[2:])
        mac("switch-agent", frame=request, review=old, point=exit_point)
        gap = inspect("agent_uncommitted")
        assert gap["revision"] == 3 and gap["agent"] == before["agent"]
        for key in ("task", "scheduler", "state", "confirmed", "cover", "progress", "draft",
                    "preview", "resource", "received_scope"):
            assert gap[key] == before[key]
        assert gap["state"] == "ready" and gap["received_scope"] == "received-selection"
        staged = scenario in ("--agent-staged", "--host-recover")
        assert (folder / "original-agent").is_file() == staged
        assert (folder / "transcript").is_file() == staged

        def sealed_files():
            return {p.name: p.read_bytes() for p in folder.iterdir() if p.is_file()}

        def blocked():
            # Each action opens a fresh executor. Check both old and proposed review generations.
            sealed = sealed_files()
            assert check() == {"status": "unknown", "write_calls": 0}
            for revision in (2, 3, 4):
                mac("resume-review", revision=revision, code=2)
            for action in ("approve", "approve-loss", "reject"):
                mac(action, review=old, code=2)
            mac("switch-agent", frame=request, review=old, code=2)
            assert sealed_files() == sealed and not list(folder.glob("out_*"))
            assert counts == {"checkpoints": 2, "exports": 0}

        blocked()
        blocked()
        assert mac("stats") == gap
        # A local denial is not a new executor grant. Recovery only sends a query.
        assert phone("revoked")["status"] == "denied"
        assert phone("send")["status"] == "pending"
        blocked()
        print("reopened checks=3 status=unknown old_approval=denied scope=equal draft=equal",
              "cover=2 progress=2 sealed_unchanged=1", counts)

        # Only the saved task is reverted. Independent evidence still describes the later handoff.
        current = checkpoint.read_bytes()
        checkpoint.write_bytes(prior)
        blocked()
        # An absent independent counter must not make the prior approval valid again.
        saved_counts = Path(tmp) / "counts"
        (folder / "counts").rename(saved_counts)
        blocked()
        saved_counts.rename(folder / "counts")
        checkpoint.write_bytes(current)
        assert mac("stats") == gap
        for name in ("counts", "received", "original-agent", "transcript"):
            path = folder / name
            if not path.exists():
                continue
            held = Path(tmp) / "withheld"
            path.rename(held)
            blocked()
            # Preserve the vault's file mode, so only the record binding conflicts.
            held.rename(path)
            saved = path.read_bytes()
            path.write_bytes((folder / "received").read_bytes() if name != "received" else current)
            blocked()
            path.write_bytes(saved)
        blocked()
        print("task_only_rollback=blocked missing_and_conflicting_records=blocked new_approval=0")
        if staged and not host_recover:
            # Separate, explicit interview action after the read-only probes.
            transcript = mac("interview")
            assert transcript["segments"] == ["a1", "b1", "a2"] and not transcript["duplicate"]
            assert transcript["revision"] == 3 and transcript["status"] == "active"
            assert mac("interview")["duplicate"]
            print("interview persisted=2 independent_append=1 duplicate_ignored=1")
        elif not staged:
            mac("interview", code=2)
            assert not (folder / "transcript").exists()
            print("interview persisted=0 fabricated=0")
        blocked()
        assert mac("stats") == gap and (sends, deliveries, payload) == (1, 1, 138)
        if host_rebind or host_recover:
            valid_auth = {"P034_HOST_AUTH_CURRENT": "1", "P034_HOST_REVOCATION_EPOCH": "1"}
            host_commit = Path(tmp) / f"pawko-p08-host-commit-{install}"
            host_interview = Path(tmp) / f"pawko-p08-host-interview-{install}"
            anchor_path = Path(tmp) / f"pawko-p08-anchor-fixture-mac-{install}"
            gap_sealed = sealed_files()
            anchor_before = anchor_path.read_bytes()
            host_blocked = []

            def restore_files(snapshot):
                for path in list(folder.iterdir()):
                    if path.is_file() and path.name not in snapshot:
                        path.unlink()
                for name, data in snapshot.items():
                    path = folder / name
                    path.write_bytes(data)
                    path.chmod(0o600)

            def assert_blocked_host(reply, missing=None, conflict=False):
                host_blocked.append(1)
                assert reply["status"] == "unknown" and reply["write_calls"] == 0, reply
                assert reply["conflict"] is conflict, reply
                if missing is not None:
                    assert reply["missing"] == missing, reply
                assert counts == {"checkpoints": 2, "exports": 0}
                assert sealed_files() == gap_sealed and not list(folder.glob("out_*"))
                assert anchor_path.read_bytes() == anchor_before

            if host_rebind:
                # This group has no host commit, interview record or retired token.
                reply = verify(env=valid_auth)
                assert_blocked_host(reply, missing=[
                    "authorization", "commit", "interview", "original-agent", "transcript"])
                print("host_rebind missing_authorization=1 missing_commit=1 missing_interview=1",
                      "old_retired_record=0 transcript=0 new_writes=0", counts)
                assert mac("stats") == gap and (sends, deliveries, payload) == (1, 1, 138)
                print("P034 incomplete review blocked", len(roles), "processes redelivery=0", counts)
                sys.exit(0)

            # --host-recover: staged group has host commit/interview files and transcript.
            assert host_commit.is_file() and host_interview.is_file() and anchor_path.is_file()
            assert_blocked_host(verify(), missing=["authorization"])
            assert_blocked_host(
                verify(env={"P034_HOST_AUTH_CURRENT": "0", "P034_HOST_REVOCATION_EPOCH": "1"}),
                missing=["authorization"])
            assert_blocked_host(
                verify(env={"P034_HOST_AUTH_CURRENT": "1", "P034_HOST_REVOCATION_EPOCH": "2"}),
                missing=[], conflict=True)
            held = Path(tmp) / "held_commit"
            host_commit.rename(held)
            assert_blocked_host(verify(env=valid_auth),
                                missing=["authorization", "commit"])
            held.rename(host_commit)
            held = Path(tmp) / "held_interview"
            host_interview.rename(held)
            assert_blocked_host(verify(env=valid_auth), missing=["interview"])
            held.rename(host_interview)
            held = Path(tmp) / "held_transcript"
            (folder / "transcript").rename(held)
            reply = verify(env=valid_auth)
            held.rename(folder / "transcript")
            assert_blocked_host(reply, missing=["transcript"])
            saved = host_commit.read_bytes()
            data = json.loads(saved)
            data["binding"]["material_scope"] = "other-selection"
            host_commit.write_bytes(json.dumps(data, separators=(",", ":")).encode())
            assert_blocked_host(verify(env=valid_auth), missing=[], conflict=True)
            host_commit.write_bytes(saved)
            saved = host_interview.read_bytes()
            data = json.loads(saved)
            data["binding"]["handoff_id"] = "0" * 64
            host_interview.write_bytes(json.dumps(data, separators=(",", ":")).encode())
            assert_blocked_host(verify(env=valid_auth), missing=[], conflict=True)
            host_interview.write_bytes(saved)
            data = json.loads(saved)
            data["prefix_digest"] = "x" * 43
            host_interview.write_bytes(json.dumps(data, separators=(",", ":")).encode())
            assert_blocked_host(verify(env=valid_auth), missing=[], conflict=True)
            host_interview.write_bytes(saved)
            assert len(host_blocked) == 9
            print("host_inputs missing_or_conflicting_blocked=%d" % len(host_blocked),
                  "checkpoints=2 exports=0 new_material=0", flush=True)

            reply = verify(env=valid_auth)
            assert reply["status"] == "review" and reply["recovered"] and not reply["replay"], reply
            assert reply["write_calls"] == 0 and reply["revision"] == 4 and reply["review"] != old
            assert reply["task"] == offer["task"] and reply["operation"] == offer["operation"]
            assert reply["executor"] == offer["executor"] and reply["cover"] == 2
            assert reply["required"] == offer["required"]
            recovered_review = reply["review"]
            assert counts == {"checkpoints": 3, "exports": 0}
            recovered = inspect("host_recovered")
            assert recovered["agent"] == "date-first" and recovered["scheduler"] == "round-robin"
            assert recovered["state"] == "ready" and recovered["revision"] == 4
            assert not recovered["confirmed"]
            for key in ("task", "cover", "progress", "draft", "preview", "resource",
                        "received_scope"):
                assert recovered[key] == before[key]
            assert (folder / "verified-handoff").is_file()
            replay = verify(env=valid_auth)
            assert replay["status"] == "review" and replay["recovered"] and replay["replay"]
            assert replay["review"] == recovered_review and replay["write_calls"] == 0
            assert counts == {"checkpoints": 3, "exports": 0} and mac("stats") == recovered
            for revision in (2, 3):
                mac("resume-review", revision=revision, code=2)
            current = mac("resume-review", revision=4)
            assert current["review"] == recovered_review and current["write_calls"] == 0
            mac("approve", review=old, code=2)
            mac("approve-loss", review=old, code=2)
            mac("switch-agent", frame=request, review=old, code=2)
            assert check() == {"status": "unknown", "write_calls": 0}
            assert mac("stats") == recovered and counts == {"checkpoints": 3, "exports": 0}
            print("host_inputs verified revision=4 old_approval=denied old_revision=denied",
                  "duplicate_checkpoint_delta=0 duplicate_export_delta=0", flush=True)

            transcript = mac("interview")
            assert transcript["segments"] == ["a1", "b1", "a2"] and not transcript["duplicate"]
            assert transcript["revision"] == 3 and transcript["status"] == "active"
            assert mac("interview")["duplicate"]
            replay_after_interview = verify(env=valid_auth)
            assert replay_after_interview["status"] == "review"
            assert replay_after_interview["replay"]
            assert replay_after_interview["review"] == recovered_review
            assert counts == {"checkpoints": 3, "exports": 0}

            # Whole-directory rollback while the independent anchor remains at revision 4.
            current_files = sealed_files()
            anchor_recovered = anchor_path.read_bytes()
            restore_files(gap_sealed)
            mac("stats", code=2)
            assert verify(env=valid_auth)["status"] == "unknown"
            assert check() == {"status": "unknown", "write_calls": 0}
            assert counts == {"checkpoints": 3, "exports": 0}
            assert not list(folder.glob("out_*"))
            assert anchor_path.read_bytes() == anchor_recovered
            restore_files(current_files)
            assert mac("stats") == recovered
            assert verify(env=valid_auth)["replay"]
            assert counts == {"checkpoints": 3, "exports": 0}
            held_anchor = Path(tmp) / "held_anchor"
            anchor_path.rename(held_anchor)
            mac("stats", code=2)
            assert verify(env=valid_auth)["status"] == "unknown"
            held_anchor.rename(anchor_path)
            assert mac("stats") == recovered
            print("anchor whole_vault_rollback=blocked missing_anchor=blocked",
                  "anchor_survives_folder_restore=1 new_writes=0", flush=True)

            mac("approve-loss", review=recovered_review, code=73)
            pending = inspect("host_export_restart")
            assert pending["state"] == "submitted" and pending["agent"] == "date-first"
            assert pending["scheduler"] == "round-robin" and pending["confirmed"]
            assert pending["revision"] == 7 and counts == {"checkpoints": 7, "exports": 1}
            for key in ("task", "agent", "resource", "received_scope", "preview",
                        "progress", "draft", "cover"):
                assert pending[key] == recovered[key]
            authorized = output()
            identity = authorized.stat().st_ino, authorized.read_bytes()
            receipt = check()
            assert receipt["status"] == "verified" and receipt["cover"] == 2
            assert receipt["write_calls"] == 0
            assert receipt["frame"]["digest"] == before["preview"]
            assert receipt["frame"]["task"] == offer["task"]
            assert receipt["frame"]["executor"] == offer["executor"]
            assert receipt["frame"]["operation"] == offer["operation"]
            assert receipt == check()
            assert phone("accept", frame=receipt["frame"])["status"] == "verified"
            done = inspect("host_done")
            assert done["state"] == "verified" and done["confirmed"]
            assert done["agent"] == "date-first" and done["cover"] == 2
            assert done["preview"] == before["preview"]
            assert counts == {"checkpoints": 10, "exports": 1}
            assert (output().stat().st_ino, output().read_bytes()) == identity
            late_verify = verify(env=valid_auth)
            assert late_verify["status"] == "unknown" and late_verify["write_calls"] == 0
            assert mac("approve", review=recovered_review)["status"] == "unknown"
            assert mac("approve-loss", review=recovered_review)["status"] == "unknown"
            mac("switch-agent", frame=request, review=old, code=2)
            assert counts == {"checkpoints": 10, "exports": 1}
            assert (output().stat().st_ino, output().read_bytes()) == identity
            assert (sends, deliveries, payload) == (1, 1, 138)
            print("explicit_approval exports=1 cover=2 digest_matches_preview=1",
                  "late_verify=unknown late_approval=unknown", flush=True)
            print("P034 host recovery passed", len(roles), "processes",
                  "sends=1 payload=138 redelivery=0 exports=1", counts)
            sys.exit(0)
        print("P034 incomplete review blocked", len(roles), "processes redelivery=0", counts)
        sys.exit(0)
    if submitted:
        mac("switch-agent", frame=request, review=old, code=2)
        if scenario == "--submitted-baseline":
            phone("request", change="recovery", code=2)
            assert mac("stats") == submitted_state
            assert (output().stat().st_ino, output().read_bytes()) == initial_file
            print("baseline submitted switch-agent exit=2 original_agent_unchanged=1 exports=1")
            sys.exit(0)
        request = phone("request", change="recovery")["frame"]
        for denied in ({"P034_HOST_AUTH_CURRENT": "0"}, {"P034_HOST_REVOCATION_EPOCH": "2"},
                       {"P034_HOST_INSTALL": "0" * 32}):
            mac("recover-agent", frame=request, env_extra=denied, code=2)
        mac("recover-agent", frame=dict(request, extra="export.write"), code=2)
        mac("recover-agent", frame=dict(request, install="0" * 32), code=2)
        mac("recover-agent", frame=phone("recover")["frame"], code=2)
        # NativeVault locks the opened directory, before restore and through publication.
        lock = os.open(folder, os.O_RDONLY)
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            for _ in range(2):
                mac("recover-agent", frame=request, code=2)
        finally:
            os.close(lock)
        assert mac("stats") == submitted_state
        # Both child processes are open before either receives its request.
        gate = threading.Barrier(2)
        with ThreadPoolExecutor(max_workers=2) as contenders:
            attempts = [contenders.submit(mac, "recover-agent", frame=request, race=gate, discard=True)
                        for _ in range(2)]
            outcomes = [attempt.result() for attempt in attempts]
        assert outcomes.count(None) == outcomes.count("denied") == 1
    elif interrupt:
        mac("switch-agent", frame=request, review=old, point="agent-checkpoint")
    else:
        mac("switch-agent", frame=request, review=old, discard=True)
    switched = inspect("after_agent_restart")
    if submitted:
        assert switched["agent"] == "date-first"
        assert switched["cover"] == switched["progress"] == 2 and switched["draft"]
        print("takeover submitted_unchanged=1 confirmed=1 cover=2 progress=2 draft=equal scope=equal preview=equal")
        for key in ("task", "cover", "confirmed", "preview", "progress", "draft", "resource",
                    "received_scope", "scheduler", "state"):
            assert switched[key] == submitted_state[key]
        assert switched["revision"] == submitted_state["revision"] + 2
        assert counts == {"checkpoints": 7, "exports": 1}
        mac("switch-agent", frame=request, review=old, code=2)
        mac("approve", review=old, code=2)
        assert mac("stats") == switched
        mac("recover-agent", frame=request, code=2)
        restricted = phone("recover")["frame"]
        for denied in ({"P034_HOST_AUTH_CURRENT": ""}, {"P034_HOST_REVOCATION_EPOCH": "2"},
                       {"P034_HOST_INSTALL": "0" * 32}):
            assert mac("query", frame=restricted, env_extra=denied)["status"] == "unknown"
        mac("query", frame=dict(restricted, install="0" * 32), code=2)
        mac("query", frame=dict(restricted, executor="phone"), code=2)
        assert mac("stats") == switched and not reads
        print("submitted takeover lock_denials=2 racing_hosts=2 published=1 retired_approval=denied",
              "auth_denials=3 revoked_queries=3 extra_writes=0 exports=1")
    else:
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

    if not submitted:
        # The retired review is unusable. Reopen the sealed local view without a second receive.
        mac("resume-review", revision=before["revision"], code=2)
        review = mac("resume-review", revision=switched["revision"])
        assert review["status"] == "review" and review["review"] and review["review"] != old
        assert review["cover"] == 2 and review["write_calls"] == 0 and review["task"] == before["task"]
        assert review["required"] == offer["required"] and review["operation"] == offer["operation"]
        replacement = review["review"]
        if interrupt:
            # Only the complete handoff has a current review. Reopening it cannot approve it.
            retired = folder / "original-agent"
            retired.rename(Path(tmp) / "retired")
            mac("resume-review", revision=switched["revision"], code=2)
            mac("approve", review=replacement, code=2)
            (Path(tmp) / "retired").rename(retired)
            assert mac("stats") == switched and not list(folder.glob("out_*"))
        assert mac("resume-review", revision=switched["revision"]) == review
        assert mac("stats") == switched
        mac("switch-agent", frame=request, review=replacement, code=2)
        assert check()["status"] == "unknown"
        assert mac("stats") == switched
        print("review_reopened new_credential=1 stale_revision=denied repeated_view_writes=0")
        if interrupt:
            mac("approve-loss", review=replacement, point="output-synced")
            print("export_synced stale_agent_write=denied before_host_readback=1")
        else:
            mac("approve-loss", review=replacement, code=73)
            print("export_loss exit=73 stale_agent_write=denied write_calls=1")
    pending = inspect("after_export_restart")
    assert pending["state"] == "submitted" and pending["scheduler"] == "round-robin"
    assert pending["confirmed"] and counts == {"checkpoints": 7, "exports": 1}
    for k in ("task", "agent", "resource", "received_scope", "preview", "progress", "draft", "cover"):
        assert pending[k] == switched[k]
    authorized = output()
    identity = authorized.stat().st_ino, authorized.read_bytes()
    scheduler = phone("request", change="scheduler")["frame"]
    if submitted:
        mac("switch-scheduler", frame=scheduler, env_extra={"P034_HOST_AUTH_CURRENT": "0"}, code=2)
        assert mac("stats") == pending
    if interrupt:
        mac("switch-scheduler", frame=scheduler, point="scheduler-rebind")
        gap = inspect("scheduler_uncommitted")
        assert gap["revision"] == pending["revision"] + 1
        assert counts == {"checkpoints": 8, "exports": 1}
        for k in ("scheduler", "agent", "confirmed", "state", "cover", "draft", "preview",
                  "resource", "received_scope", "progress"):
            assert gap[k] == pending[k]
        mac("late", frame=scheduler, code=2)
        assert not reads
        assert mac("approve", review=replacement)["status"] == "unknown"
        assert phone("recover")["status"] == "pending" and mac("stats") == gap
        assert (output().stat().st_ino, output().read_bytes()) == identity
        # Only a control request for the still-uncommitted change. No new approval or delivery.
        reply = mac("switch-scheduler", frame=scheduler)
        assert reply["dispatch"] == "blocked" and reply["old_execute"] == "denied"
    else:
        mac("switch-scheduler", frame=scheduler, discard=True)
    active = inspect("after_scheduler_restart")
    if submitted:
        mac("recover-agent", frame=request, code=2)
        assert (output().stat().st_ino, output().read_bytes()) == initial_file
    assert active["scheduler"] == "priority" and active["agent"] == switched["agent"]
    assert active["revision"] == pending["revision"] + 2 + int(interrupt)
    assert active["state"] == "submitted" and active["confirmed"]
    assert counts == {"checkpoints": 9 + int(interrupt), "exports": 1}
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
        if submitted:
            mac("approve", review=old, code=2)
        else:
            assert mac("approve", review=replacement)["status"] == "unknown"
        assert not list(folder.glob("out_*"))
        unseen = inspect("unknown")
        assert unseen["state"] == "submitted" and unseen["revision"] == active["revision"] + attempt + 1
        assert unseen["preview"] == before["preview"]
    assert counts == {"checkpoints": 11 + int(interrupt), "exports": 1}
    assert reads == [(1, 0), (1, 0)]
    print("absent checks=2 delivery=0 new_writes=0", "old_approval_denied=2" if submitted else "reapprove_unknown=2")
    hidden.rename(authorized)
    if submitted:
        # Fault injection only. Keep the original encrypted bytes for restoration.
        authorized.write_bytes(identity[1][:-1])
        assert check()["status"] == "unknown"
        assert inspect("damaged")["state"] == "submitted"
        authorized.write_bytes(identity[1])
        assert reads == [(1, 0)] * 3
        print("damaged unknown=1 writes=0")
    receipt = check()
    assert receipt["status"] == "verified" and receipt["cover"] == 2 and receipt["write_calls"] == 0
    assert receipt["frame"]["digest"] == before["preview"]
    assert receipt["frame"]["operation"] == offer["operation"]
    assert receipt["frame"]["task"] == offer["task"] and receipt["frame"]["executor"] == offer["executor"]
    if submitted:
        assert mac("query", frame=restricted, env_extra={"P034_HOST_AUTH_CURRENT": "0"}) == {
            "status": "unknown", "write_calls": 0}
    assert receipt == check()
    assert reads == [(1, 0)] * (2 + int(submitted)) + [(1, 1), (0, 1)]
    for _ in range(2):
        assert mac("late", frame=scheduler)["status"] == "stale"
        assert phone("accept", frame=receipt["frame"])["status"] == "verified"
    terminal = inspect("done")
    if submitted:
        mac("recover-agent", frame=request, code=2)
        assert (output().stat().st_ino, output().read_bytes()) == initial_file
    assert terminal["state"] == "verified" and terminal["confirmed"]
    for k in ("task", "agent", "scheduler", "cover", "preview", "progress", "draft", "resource",
              "received_scope"):
        assert terminal[k] == active[k]
    mac("switch-scheduler", frame=scheduler, code=2)
    mac("switch-agent", frame=request, review=old, code=2)
    assert mac("stats") == terminal
    print("delayed_same_requests after_verified=2 checkpoint_delta=0 export_delta=0")
    assert terminal["preview"] == before["preview"] and counts == {"checkpoints": 14 + int(interrupt) + int(submitted), "exports": 1}
    assert phone("recover")["frame"] == receipt["frame"]
    assert (output().stat().st_ino, output().read_bytes()) == identity
    final_transcript = mac("interview")
    assert final_transcript["revision"] == 3 and final_transcript["segments"] == transcript["segments"]
    assert final_transcript["duplicate"] and final_transcript["status"] == "active"
    assert (lost, sends, payload, deliveries) == (0 if interrupt else 2, 1, 138, 1)
    print("late=4 stale=4 verified_readbacks=2 ciphertext_unchanged=1",
          "receipt_matches_preview=1 agent_once=1 scheduler_once=1 interview=3 retries=0")
    print("P034", scenario, "interrupt" if interrupt else "switch loss", "passed", len(roles),
          f"processes dropped_switch_responses={lost}",
          "sends=1 payload=138 staged=1 cover=2 digest_matches=1 replay_writes=0", counts)
