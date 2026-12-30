"""Lost switch responses on a single installation. Never log frames, source bytes or review material."""
from concurrent.futures import ThreadPoolExecutor
import fcntl
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import tempfile
import threading

if not __debug__:
    sys.exit("Assertions required")
binary = Path(sys.argv[1]).resolve(strict=True)
scenario = sys.argv[2] if len(sys.argv) > 2 else "--lost"
fence = scenario in ("--writer-before", "--writer")
submitted = fence or scenario in ("--submitted", "--submitted-baseline")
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
        env.update(P034_HOST_ROOT=str(host_root), P034_HOST_REVOCATION_EPOCH=str(generation))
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


def host_record(path, document):
    staged = path.with_suffix(".new")
    with staged.open("x", encoding="utf-8") as file:
        os.fchmod(file.fileno(), 0o600)
        json.dump(document, file, separators=(",", ":"))
        file.flush()
        os.fsync(file.fileno())
    # The simulated issuer serializes regrant/revocation with the executor.
    with writer_lock.open("a+b") as lock:
        os.fchmod(lock.fileno(), 0o600)
        fcntl.flock(lock, fcntl.LOCK_EX)
        staged.replace(path)


def grant(directory, epoch):
    stat = directory.stat()
    return dict(binding=dict(handoff_id=f"{stat.st_dev:032x}{stat.st_ino:032x}",
                             material_scope=before["received_scope"], material_digest=before["preview"],
                             revocation_epoch=epoch),
                session_id=install, grant_id=offer["operation"], grant_source="fixture-host-simulated",
                grant_generation=epoch, expires_at=20, now=10, user="fixture-user",
                device=offer["executor"], task=offer["task"], resource=before["resource"],
                page="album", action="export.reconcile")


def snapshot(directory):
    return {p.name: p.read_bytes() for p in directory.iterdir() if p.is_file()}


def deny_snapshot(env):
    previous = snapshot(folder)
    observations = len(reads)
    assert mac("query", frame=lookup, env_extra=env) == {"status": "unknown", "write_calls": 0}
    mac("switch-scheduler", frame=change, env_extra=env, code=2)
    assert snapshot(folder) == previous and len(reads) == observations
    assert counts["exports"] == 1


with tempfile.TemporaryDirectory(prefix="handoff-loss-", dir=os.environ["TMPDIR"]) as tmp:
    install = secrets.token_hex(16)
    folder = Path(tmp) / f"pawko-p08-mac-{install}"
    generation = 1
    host_root = Path(tmp) / "host"
    host_root.mkdir(mode=0o700)
    authority = host_root / f"pawko-p08-host-current-{install}"
    writer_lock = host_root / f"pawko-p08-writer-lock-{install}"
    offer = phone("inspect")
    sent = phone("send")
    old = mac("receive", frame=sent["frame"])["review"]
    if fence:
        review_copy = snapshot(folder)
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
        host_record(authority, grant(folder, generation))
        mac("approve-loss", review=old, code=73)
        print("original_agent exit=73 write_calls=1 receipt=lost")
        submitted_state = inspect("submitted_before_agent")
        assert submitted_state["state"] == "submitted" and submitted_state["confirmed"]
        assert counts == {"checkpoints": 5, "exports": 1}
        initial_file = output().stat().st_ino, output().read_bytes()
    if fence:
        # Copy only pre-takeover executor inputs. Keep the sole result at its original location.
        peer_root = Path(tmp) / "peer"
        peer_root.mkdir(mode=0o700)
        peer = peer_root / folder.name
        shutil.copytree(folder, peer, ignore=shutil.ignore_patterns("out_*"))
        peer_env = {"TMPDIR": str(peer_root)}
        submitted_copy = snapshot(peer)
        anchor_name = f"pawko-p08-anchor-fixture-mac-{install}"
        host_anchor = host_root / anchor_name
        if scenario == "--writer-before":
            # The old fixture selects its independent evidence by the executor TMPDIR.
            shutil.copy2(Path(tmp) / anchor_name, peer_root / anchor_name)
        lookup = phone("recover")["frame"]
        change = phone("request", change="scheduler")["frame"]
        takeover = phone("request", change="recovery")["frame"]
        if scenario == "--writer-before":
            host_record(authority, dict(grant(folder, 1), expires_at=10))
            initial = dict(counts)
            assert mac("recover-agent", frame=takeover)["agent"] == "date-first"
            incumbent = dict(counts)
            counts.update(initial)
            assert mac("recover-agent", frame=takeover, env_extra=peer_env)["agent"] == "date-first"
            assert counts == incumbent and not list(peer.glob("out_*"))
            counts.update(incumbent)
            assert check()["status"] == "verified"
            assert (output().stat().st_ino, output().read_bytes()) == initial_file
            print("baseline expired_external_grant_ignored=1 two_directories_published=2 peer_outputs=0",
                  "obsolete_session_delivered=1 exports=1", flush=True)
            sys.exit(0)
        assert host_anchor.is_file()
        assert not list(folder.glob("*anchor*")) and not list(folder.glob("*current*"))
        assert not list(peer.glob("out_*"))
        assert grant(folder, 1)["binding"] == json.loads(host_anchor.read_bytes())["writer"]
        # Missing, expired, revoked or inconsistent inputs must not rebind even once.
        current = grant(folder, generation)
        previous_anchor = host_anchor.read_bytes()
        authority.unlink()
        deny_snapshot({})
        for bad in (dict(current, expires_at=current["now"]), dict(current, task="other"),
                    dict(current, action="export.write"), dict(current, grant_id="different"),
                    dict(current, grant_generation=2), dict(current, device="phone"),
                    dict(current, binding=dict(current["binding"], material_digest="z" * 43)),
                    dict(current, binding=dict(current["binding"], material_scope="all"))):
            host_record(authority, bad)
            deny_snapshot({})
        host_record(authority, grant(peer, 1))
        deny_snapshot(peer_env)  # Equal generation, different executor directory.
        host_record(authority, current)
        assert host_anchor.read_bytes() == previous_anchor
        held = host_root / "held-anchor"
        host_anchor.rename(held)
        deny_snapshot({})
        held.rename(host_anchor)
        marker = json.loads(previous_anchor)
        del marker["writer"]
        host_record(host_anchor, marker)
        deny_snapshot({})
        host_anchor.write_bytes(previous_anchor)
        assert not reads and mac("stats") == submitted_state
        print("host blocked missing=1 invalid=8 conflicting_owner=1 missing_anchor=1 missing_writer_binding=1 task_writes=0 delivery=0")
        # Identical task and counts, independent directory locks, one host publication.
        assert folder.stat().st_ino != peer.stat().st_ino
        gate = threading.Barrier(2)
        with ThreadPoolExecutor(max_workers=2) as contenders:
            attempts = [contenders.submit(mac, "recover-agent", frame=takeover, race=gate,
                                           discard=True, env_extra=target) for target in ({}, peer_env)]
            outcomes = [attempt.result() for attempt in attempts]
        assert outcomes[1] == "denied" and outcomes[0] in (None, "denied")
        if outcomes[0] == "denied":
            # Nonblocking flock can reject both if the stale contender gets the lock first.
            assert mac("stats") == submitted_state
            mac("recover-agent", frame=takeover, discard=True)
        assert counts == {"checkpoints": 7, "exports": 1}
        assert snapshot(peer) == submitted_copy
        deny_snapshot(peer_env)
        assert not list(peer.glob("out_*"))
        print("two_vaults checkpoints_delta=2 owner_published=1 peer_published=0 exports=1")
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
        if not fence:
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
        if not fence:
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
        if not fence:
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
    if fence:
        # Restore all old metadata in the original directory (so inode alone still matches).
        live = snapshot(folder)
        def restore_task(files):
            for item in folder.iterdir():
                if item.is_file() and not item.name.startswith("out_") and item.name not in files:
                    item.unlink()
            for name, contents in files.items():
                if not name.startswith("out_"):
                    (folder / name).write_bytes(contents)
                    (folder / name).chmod(0o600)

        restore_task(review_copy)
        mac("approve-loss", review=old, code=2)
        assert snapshot(folder) == {**review_copy, output().name: initial_file[1]}
        restore_task(submitted_copy)
        deny_snapshot({})
        mac("recover-agent", frame=takeover, code=2)
        mac("approve", review=old, code=2)
        restore_task(live)
        assert mac("stats") == pending and mac("interview")["duplicate"]
        assert counts == {"checkpoints": 7, "exports": 1}
        # Host-side revocation survives reopening from an old client environment.
        retired = grant(folder, 1)
        host_record(authority, dict(retired, expires_at=retired["now"]))
        deny_snapshot({})
        assert mac("interview")["duplicate"]
        assert phone("recover")["status"] == "pending"
        host_record(authority, dict(retired, grant_generation=0))
        deny_snapshot({})
        print("independent_authority expired=blocked revoked=blocked duplicate_interview=active")
        generation = 2
        host_record(authority, grant(folder, generation))
        deny_snapshot({"P034_HOST_REVOCATION_EPOCH": "1"})
        # Serialize the CAS and output publication outside the task vault.
        with writer_lock.open("rb") as held:
            fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
            for env in ({}, peer_env):
                mac("switch-scheduler", frame=scheduler, env_extra=env, code=2)
            assert mac("interview")["duplicate"]
            # An unrelated installation uses its own task and lock.
            unrelated = secrets.token_hex(16)
            env = {k: val for k, val in os.environ.items() if not k.startswith("P034_HOST_")}
            env.update(TMPDIR=tmp, P034_HOST_ROOT=str(host_root))
            other = subprocess.run([binary, "mac", unrelated], input=b'{"action":"stats"}\n',
                                   env=env, timeout=10, capture_output=True, check=True)
            assert json.loads(other.stdout)["exports"] == 0 and not other.stderr
        assert (output().stat().st_ino, output().read_bytes()) == initial_file
        print("restore ready_snapshot=denied submitted_snapshot=denied revoked=denied stale_client=denied shared_lock_denials=2",
              "interview=active independent_install=ok submissions=1 exports=1")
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
    if fence:
        approved_host = host_anchor.read_bytes()
        host_record(authority, retired)
        deny_snapshot({"P034_HOST_REVOCATION_EPOCH": "1"})
        host_record(authority, grant(folder, generation))
        assert host_anchor.read_bytes() == approved_host
        assert json.loads(approved_host)["writer"]["revocation_epoch"] == generation
        assert mac("stats") == active
        print("regrant epoch=2 retired_grant_replay=blocked unchanged_operation=1 checkpoint_delta=0")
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
        if fence:
            deny_snapshot(peer_env)
            authority.unlink()
            deny_snapshot({})
            host_record(authority, grant(folder, generation))
            assert not list(peer.glob("out_*"))
            assert snapshot(peer) == submitted_copy
            print("verified restart missing_grant_no_delivery=1 obsolete_directory_no_delivery=1 peer_exports=0")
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
