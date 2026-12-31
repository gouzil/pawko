"""Supervise only the isolated, signed native test build. One app process at a time."""
import hashlib
import json
import os
import secrets
import select
import socket
import time
import sqlite3
import stat
import subprocess
import sys
from pathlib import Path

APP, RUN, PROFILE = sys.argv[1:]
ROOT = Path(RUN) / "m03-private-install"
ROOT.mkdir(mode=0o700)
# The controller alone keeps these simulated platform values across child exits.
KEY = secrets.token_bytes(32)
EMPTY = bytes(41)
old_callbacks = bytes(16)
# One serialized, independent test anchor. Never derive it from the encrypted book.
os.umask(0o077)


def anchor(path):
    database = sqlite3.connect(str(path), isolation_level=None)
    database.execute("CREATE TABLE anchor(slot INTEGER PRIMARY KEY, head BLOB NOT NULL)")
    database.execute("INSERT INTO anchor VALUES(1, ?)", (EMPTY,))
    return database


HEAD = anchor(Path(RUN) / "m03-anchor.sqlite")


def current_head(database=HEAD):
    return database.execute("SELECT head FROM anchor WHERE slot=1").fetchone()[0]


def require(ok, description):
    if not ok:
        raise SystemExit(description)


def receive(sock, size):
    data = bytearray()
    while len(data) < size:
        part = sock.recv(size - len(data))
        require(part, "truncated M03 mock authority frame")
        data.extend(part)
    return bytes(data)


def sample_children(process):
    rows = subprocess.check_output(["/bin/ps", "-axo", "pid=,ppid=,comm="], text=True).splitlines()
    children = {process.pid}
    names = set()
    pending = [row.strip().split(None, 2) for row in rows]
    changed = True
    while changed:
        changed = False
        for row in pending:
            if len(row) == 3 and row[0].isdigit() and row[1].isdigit() and int(row[1]) in children and int(row[0]) not in children:
                children.add(int(row[0])); changed = True
                name = os.path.basename(row[2]).strip("()").lower()
                names.add(name)
                if name in {"java", "javac", "jar", "jpackage", "gradle", "gradlew", "kotlinc", "jlink", "jarsigner"}:
                    raise SystemExit("forbidden native process")
    return names


def check_process(process):
    sample_children(process)


def serve(sock, phase, process, database=HEAD):
    global old_callbacks
    deadline = time.monotonic() + 45
    sample = 0
    keys = reads = 0
    frozen = False
    # No key or message in arguments, environment or logs.
    sock.sendall(old_callbacks)
    advances = 0
    while True:
        now = time.monotonic()
        require(now < deadline, "M03 process timeout")
        if now >= sample:
            check_process(process)
            sample = now + 0.08
        if not select.select([sock], [], [], 0.08)[0]:
            continue
        op = sock.recv(1)
        if not op:
            if phase in ("expired", "locked", "task-only", "other-user", "revoked"):
                require(keys == reads == 0, "unauthorized vault IO")
            else:
                require(keys and reads, "test missed key or head")
            require(phase not in ("reopen", "verify") or frozen, "missing write fence")
            return advances
        current = current_head(database)
        if op == b"F":
            require(not frozen and phase in ("reopen", "verify"), "unexpected freeze")
            frozen = True
            sock.sendall(b"=")
        elif op == b"K":
            keys += 1
            require(phase not in ("task-only", "other-user", "revoked", "locked", "expired"), "key requested without grant")
            sock.sendall(secrets.token_bytes(32) if phase == "wrong-key" else KEY)
        elif op == b"R":
            reads += 1
            if phase == "missing-head":
                sock.sendall(b"!")
            elif phase == "pending":
                sock.sendall(b"=" + b"P" + current[1:9] + bytes(32))
            else:
                sock.sendall(b"=" + current)
        elif op == b"C":
            expected = receive(sock, 41)
            proposed = receive(sock, 41)
            require(not frozen and phase in ("create", "reopen", "verify", "voice-switch", "voice-cross", "voice-interview", "agent-switch") and expected == current, "unexpected anchor change")
            version = int.from_bytes(current[1:9], "big")
            if current[:1] == b"P":
                require(proposed[:1] == b"V" and proposed[1:9] == current[1:9], "invalid publish")
            else:
                require(proposed[:1] == b"P" and int.from_bytes(proposed[1:9], "big") == version + 1,
                        "invalid pending generation")
            changed = database.execute("UPDATE anchor SET head=? WHERE slot=1 AND head=?", (proposed, expected))
            require(changed.rowcount == 1, "anchor conflict")
            advances += 1
            sock.sendall(b"=")
        elif op == b"T":
            require(phase == "create" and old_callbacks == bytes(16), "duplicate old callback seed")
            old_callbacks = receive(sock, 16)
            require(all(old_callbacks[i:i+8] != bytes(8) for i in (0, 8)), "empty callback ticket")
            sock.sendall(b"=")
        else:
            raise RuntimeError("unrecognized test authority event")


def check_private_text():
    markers = ("合成半句保留在原会话", "拆出合成相册", "合成迟到转写", "合成访谈第一段", "合成访谈第二段", "合成访谈第三段", "第二句合成安排", "子对话追加",
               "主草稿一", "旧草稿", "旧消息", "主草稿末次编辑", "第一份子草稿", "第二份子草稿", "test-private-index-draft", "封面 · 第 2 张")
    forbidden = [message.encode(codec) for message in markers for codec in ("utf-8", "utf-16-le")]
    for path in Path(RUN).rglob("*"):
        if path.is_symlink() or not path.is_file():
            continue
        # The checked source, build output, and test binary intentionally embed the inputs.
        if path.relative_to(RUN).parts[0].startswith("run.") or path.name == "build.log":
            continue
        data = path.read_bytes()
        require(not any(m in data for m in forbidden), "cleartext fixture found in runtime output")


def fingerprints(install=ROOT):
    result = {}
    for path in install.rglob("*"):
        info = path.lstat()
        require(info.st_uid == os.getuid() and info.st_mode & 0o077 == 0, "non-private fixture")
        if stat.S_ISDIR(info.st_mode):
            continue
        require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1, "unexpected fixture type")
        result[path.relative_to(install)] = (info.st_ino, info.st_mtime_ns, path.read_bytes())
    return result


def check_directories(run):
    for prefix in ("pawko-task-", "pawko-album-", "pawko-chat-", "pawko-service-"):
        paths = [os.path.join(run, name) for name in os.listdir(run) if name.startswith(prefix)]
        if not paths or any(os.path.islink(path) or os.stat(path).st_mode & 0o777 != 0o700 for path in paths):
            raise SystemExit("View data directory was not private")


def run(phase, marker, album_dir=None, voice_anchor=None, old_ticket=None):
    env = dict(os.environ, TMPDIR=str(album_dir or RUN))
    env.pop("PAWKO_M03_PHASE", None)
    env.pop("PAWKO_M02_PHASE", None)
    env.pop("PAWKO_SERVICES_PHASE", None)
    if album_dir is None:
        env["PAWKO_M03_PHASE"] = phase
    else:
        env["PAWKO_M02_PHASE"] = phase
    if old_ticket is not None:
        env["PAWKO_P07_OLD_TICKET"] = str(old_ticket)
    initialize = phase in ("voice-switch", "voice-cross", "voice-interview", "agent-switch")
    if voice_anchor is not None:
        env["PAWKO_M03_PHASE"] = "create" if initialize else "voice-reopen"
    profile = PROFILE
    if phase in ("auth-audit", "agent-audit", "scheduler-offline", "scheduler-query", "scheduler-audit"):
        if phase == "scheduler-offline":
            # Emulate loss of the result endpoint, not loss of the task vault.
            result, = album_dir.glob("m02-*/body/out_*")
            profile += f'(deny file-read-data (literal {json.dumps(str(result))}))'
        # Session binding may checkpoint the view. The delivered file itself is immutable.
        for output in album_dir.glob("m02-*/body/out_*"):
            profile += f'(deny file-write* (literal {json.dumps(str(output))}))'
    if album_dir is not None and phase == "verify":
        # Deny access to both bodies at the OS boundary, including their encrypted outputs.
        for root in album_dir.glob("m02-*"):
            profile += f'(deny file-write* (subpath {json.dumps(str(root))}))'
            profile += f'(deny file-read* (subpath {json.dumps(str(root / "body"))}))'
        discovery = album_dir / "pawko-album-discovery"
        if discovery.exists():
            profile += f'(deny file-write* (subpath {json.dumps(str(discovery))}))'
    broker, channel = socket.socketpair()
    with broker, channel, (Path(RUN) / (phase + ".log")).open("w+") as log:
        process = subprocess.Popen(["/usr/bin/sandbox-exec", "-p", profile, APP], stdin=channel,
                                   stdout=log, stderr=subprocess.STDOUT, env=env)
        channel.close()
        try:
            # Guard each IPC exchange and the complete UI pass.
            if album_dir is None or voice_anchor is not None:
                broker.settimeout(30)
                changes = serve(broker, phase, process, voice_anchor if voice_anchor is not None else HEAD)
                if voice_anchor is not None:
                    require(changes > 0 if initialize else changes == 0, "P06 draft publication")
            else:
                changes = 0
                descendants = set()
                deadline = time.monotonic() + 36
                while process.poll() is None:
                    require(time.monotonic() < deadline, "M02 deadline")
                    descendants |= sample_children(process)
                    time.sleep(0.08)
            process.wait(timeout=6)
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
        log.seek(0)
        lines = log.read().splitlines()
        if phase in ("voice-interview", "agent-switch"):
            check_executor(lines, process.pid, phase)
        if album_dir is None:
            print("M03", phase, "pid", process.pid, "exit", process.returncode, "anchor_transitions", changes, flush=True)
        else:
            print("M02", phase, "pid", process.pid, "exit", process.returncode, flush=True)
        for line in lines:
            if line.startswith(("NATIVE_", "M03_")):
                print(line, flush=True)
        require(process.returncode == 0 and any(row.startswith(marker) for row in lines), "Native test failed: " + phase)
        if phase.startswith("scheduler-"):
            print("NATIVE_P04_TIME", phase, "unix_ms", time.time_ns() // 1_000_000, flush=True)
        if album_dir is not None:
            if phase in ("upgrade", "rollback", "reconcile"):
                print("NATIVE_P09_PROCESS", phase, sorted(descendants), flush=True)
                require(("sleep" in descendants) == (phase == "upgrade"), "P09 sentinel lifecycle")
            evidence = {
                "upgrade": ("NATIVE_P09_REINSTALL", "NATIVE_P09_FAILURE"),
                "rollback": ("NATIVE_P09_REVIEW", "NATIVE_P09_UNKNOWN"),
                "reconcile": ("NATIVE_P09_QUERY",),
            }
            for tag in evidence.get(phase, ()):
                require(sum(line.startswith(tag) for line in lines) == 1, "P09 marker " + tag)
            if phase == "resume":
                require(any(line.startswith("NATIVE_M02_MENU_PASS") for line in lines), "callback checks")
            return process.pid, lines
        if phase == "verify":
            panel = ("NATIVE_PANEL_SKIPPED",) if os.environ.get("PAWKO_SKIP_PANEL") == "1" else (
                "NATIVE_PANEL_CANCEL_PASS", "NATIVE_PANEL_STALE_PASS")
            for tag in ("NATIVE_ALBUM_SELECT_PASS", "NATIVE_ENTRIES_PASS", "NATIVE_M03_PASS", "NATIVE_WINDOW_PASS", "NATIVE_TASK_VIEW_PASS", "NATIVE_TASK_VIEW_NSH_PASS",
                        "NATIVE_LOCKED_SESSION_PASS", "NATIVE_NSH_RENDER_PASS", *panel):
                require(any(row.startswith(tag) for row in lines), "missing marker: " + tag)
        return changes


if not any(os.environ.get(key) == "1" for key in ("PAWKO_M05_ONLY", "PAWKO_P03_ONLY", "PAWKO_P04_ONLY", "PAWKO_P07_ONLY")):
    require(run("create", "NATIVE_M03_SAVED") > 0 and current_head()[:1] == b"V" and old_callbacks != bytes(16),
            "missing protected publication")
    saved = fingerprints()
    require(saved, "expected sealed state")
    check_private_text()
    for phase in ("task-only", "other-user", "revoked", "locked", "expired", "no-transcript",
                  "wrong-key", "missing-head", "pending"):
        require(run(phase, "NATIVE_M03_DENIED") == 0 and fingerprints() == saved, "negative phase modified vault")
    # A real Send clears only the selected draft in the same publication.
    require(run("reopen", "NATIVE_M03_REOPEN_PASS") == 8, "unexpected selection or send commit count")
    delivered = fingerprints()
    require(saved.keys() == delivered.keys() and len(saved) == 1, "unexpected sealed files")
    book = ROOT / next(iter(saved))
    book.write_bytes(next(iter(saved.values()))[2])
    old_book = fingerprints()
    require(run("rollback", "NATIVE_M03_DENIED") == 0 and fingerprints() == old_book, "rollback modified vault")
    book.write_bytes(next(iter(delivered.values()))[2])
    require(run("verify", "NATIVE_M03_REOPEN_PASS") == 6, "missing readback controls")
HEAD.close()


def album_files(root):
    # Compare file identity and ciphertext without decoding vault records.
    files = {}
    for path in root.glob("m02-*/**/*"):
        details = path.lstat()
        require(details.st_uid == os.getuid() and not details.st_mode & 0o077, "non-private album state")
        if stat.S_ISDIR(details.st_mode):
            continue
        require(stat.S_ISREG(details.st_mode) and details.st_nlink == 1, "unexpected album file")
        files[path.relative_to(root)] = (details.st_ino, details.st_mtime_ns, path.read_bytes())
    return files


def check_executor(lines, parent, phase):
    def fields(line):
        return dict(item.split("=", 1) for item in line.split()[1:])
    def matching(tag):
        return [line for line in lines if line.startswith("NATIVE_M05_" + tag + " ")]

    workers = [json.loads(line.split(" ", 1)[1]) for line in matching("WORKER")]
    require(len(workers) == 3, "missing interview executor evidence")
    child = workers[0]["pid"]
    require(child > 1 and child != parent and all(row["pid"] == child and row["parent"] == parent
            and row["task"] == "sub-1" for row in workers), "interview executor identity")
    reaped, = matching("REAP")
    require(int(fields(reaped)["child"]) == child and fields(reaped)["status"] == "0", "interview executor exit")
    if phase == "agent-switch":
        require(not matching("RECEIPT") and not matching("DENY"), "P03 unexpected pause receipt")
        order = [line.split()[1] if line.startswith("NATIVE_P03_FENCE ") else "segment" for line in lines
                 if line.startswith(("NATIVE_P03_FENCE ", "NATIVE_M05_WORKER "))]
        require(order == ["segment", "begin", "segment", "published", "segment", "ready"]
                and [fields(row.split(" ", 1)[1])["head"] for row in lines if row.startswith("NATIVE_P03_FENCE ")] == ["3", "4", "5"],
                "P03 missing handoff fence")
        require(all(row["op"] == "segment" and row["base"] == i and row["result"] == [i+1, i+1, False]
                    and not row["input_closed"] and not row["blocked"] for i, row in enumerate(workers)), "P03 writer paused")
        spawned, = matching("SPAWN")
        require(int(fields(spawned)["child"]) == child and int(fields(spawned)["parent"]) == parent,
                "P03 spawn identity")
        print(f"NATIVE_P03_PID parent={parent} child={child} segments=3 pauses=0")
        return
    require([row["op"] for row in workers] == ["segment", "segment", "pause"]
            and [row["base"] for row in workers] == [0, 1, 2]
            and [row["result"] for row in workers] == [[1, 1, False], [2, 2, False], [3, 2, True]]
            and [row["input_closed"] for row in workers] == [False, False, True]
            and [row["blocked"] for row in workers] == [0, 0, 1], "M05 not drained")
    receipts = [fields(line) for line in matching("RECEIPT")]
    require([(r["event"], r["task"], r["prior"], r["accepted"]) for r in receipts] ==
            [("wrong", "map", "2", "false"), ("stale", "sub-1", "1", "false"),
             ("deliver", "sub-1", "2", "true"), ("repeat", "sub-1", "2", "false")]
            and all(int(r["child"]) == child for r in receipts), "M05 receipt gate")
    require(matching("DENY") == ["NATIVE_M05_DENY input=closed transcript=denied source_order=3"], "M05 late input")
    print(f"NATIVE_M05_CHILD_PASS parent={parent} child={child} accepted=2 executor_denied=1 host_denied=1 exit=0")


def test_interview():
    folder = Path(RUN) / "interview"
    folder.mkdir(mode=0o700)
    (folder / ROOT.name).mkdir(mode=0o700)
    database = anchor(folder / "interview.sqlite")
    try:
        run("voice-interview", "NATIVE_M05_PASS", folder, database)
        require(current_head(database)[:1] == b"V" and int.from_bytes(current_head(database)[1:9], "big") == 5,
                "M05 interview publication")
    finally:
        database.close()
    lines = (folder.parent / "voice-interview.log").read_text().splitlines()
    rows = [json.loads(row.split(" ", 1)[1]) for row in lines if row.startswith("NATIVE_M05_STEP ")]
    require(len(rows) == 8, "M05 incomplete sequence")
    require([row["event"] for row in rows] == ["begin", "barge", "target", "wrong", "stale", "deliver", "repeat", "late"]
            and {row["target"] for row in rows} == {"sub-1"}
            and [row["revision"] for row in rows] == [1, 2, 2, 3, 3, 3, 3, 3]
            and [row["segments"] for row in rows] == [1] + [2] * 7
            and [row["phase"] for row in rows] == ["进行中"] * 2 + ["暂停中"] * 3 + ["已暂停"] * 3
            and [row["bytes"] for row in rows] == list(range(7, 57, 7))
            and len({row["generation"] for row in rows}) == 1, "M05 independent activity")
    require((folder / "map.offline").read_bytes() == b"tile-A_tile-B_tile-C_tile-D_tile-E_tile-F_tile-G_tile-H_",
            "M05 offline map blocks")
    events = [json.loads(line) for line in (folder / "pawko-p06-interview/log").read_text().splitlines()]
    require([e["event"] for e in events] == ["activated", "capture_started", "playback_started", "captured",
            "played", "played", "captured", "result_stored", "captured", "captured", "captured"]
            and [e["segment"] for e in events if "segment" in e] ==
            ["old", "old", "answer", "barge", "continued", "target", "after"]
            and {e["request"] for e in events if e["event"] == "captured"} == {"old-capture"}
            and events[7]["receipt"]["kind"] == "playback" and events[7]["receipt"]["request"] == "old-play",
            "M05 playback stop order")
    results = list((folder / "pawko-p06-interview/results").iterdir())
    require(len(results) == 1 and results[0].read_text() == "合成播报：sample\n合成播报：地图进度",
            "M05 old playback content")
    files = [k for k in album_files(folder) if k.name.startswith("out_")]
    require(len(files) == 1 and files[0].name == "out_" + files[0].parts[0][4:], "M05 unrelated album")
    require([line.split()[1] for line in lines if line.startswith("NATIVE_M05_UI ")] ==
            ["status", "m05-barge", "m05-target", "m05-wrong", "m05-stale", "m05-deliver", "m05-repeat", "m05-late"]
            and sum(line.startswith("NATIVE_M05_CONFIRM ") for line in lines) == 1
            and sum(line.startswith("NATIVE_M05_EXPORT ") for line in lines) == 1
            and sum(line.startswith("NATIVE_M02_PASS M05-interview checkpoints=6 other=2 writes=1") for line in lines) == 1,
            "M05 native controls")
    markers = [line.split()[1] for line in lines if line.startswith(("NATIVE_M05_UI ", "NATIVE_M05_CONFIRM ", "NATIVE_M05_EXPORT "))]
    require(markers[2:8] == ["m05-target", "head=4", "m05-wrong", "m05-stale", "m05-deliver", "head=6"],
            "M05 album ordering")
    controls = [line for line in lines if line.startswith("NATIVE_M05_UI ")]
    require(all(line.endswith(" A={0} B={0} C={0}".format(row["label"])) for line, row in zip(controls, rows)),
            "M05 three control readbacks")
    require([r["elapsed_us"] for r in rows] == sorted(r["elapsed_us"] for r in rows), "M05 event order")
    timeline = {line.split()[1]: i for i, line in enumerate(lines) if line.startswith("NATIVE_M05_UI ")}
    require(timeline["m05-target"] < lines.index(next(line for line in lines if line.startswith("NATIVE_M05_REAP ")))
            < timeline["m05-wrong"] < timeline["m05-stale"] < timeline["m05-deliver"], "M05 stop fence")
    print("NATIVE_M05_DISK_PASS segments=2 late_denied=1 offline_bytes=56 outputs=1")


def test_agent_switch():
    folder = Path(RUN) / "handoff"
    folder.mkdir(mode=0o700)
    install = folder / ROOT.name
    install.mkdir(mode=0o700)
    database = anchor(folder / "interview.sqlite")
    try:
        run("agent-switch", "NATIVE_M02_PASS export-one-result-cover-2 checkpoints=8 other=2 writes=1", folder, database)
        lines = (folder.parent / "agent-switch.log").read_text().splitlines()
        require(sum(row.startswith("NATIVE_P03_MENU_PASS ") for row in lines) == 1, "P03 menu confirmation")
        saved = album_files(folder)
        events = fingerprints(install)
        outputs = [k for k in saved if k.name.startswith("out_")]
        require(len(saved) == 7 and len(outputs) == 1 and outputs[0].name == "out_" + outputs[0].parts[0][4:]
                and outputs[0].parts[1] == "body" and saved[outputs[0]][2] and len(events) == 1, "P03 single output")
        require(current_head(database)[:1] == b"V" and int.from_bytes(current_head(database)[1:9], "big") == 5,
                "P03 transcript publication")
        run("agent-audit", "NATIVE_M02_PASS export-one-result-cover-2 checkpoints=9 other=2 writes=0", folder, database)
        reopened = album_files(folder)
        restored = (folder.parent / "agent-audit.log").read_text().splitlines()
        first, = [row for row in lines if row.startswith("NATIVE_P03_RESULT ")]
        require([row for row in restored if row.startswith("NATIVE_P03_RESULT ")] == [first],
                "P03 export digest changed")
        require(saved.keys() == reopened.keys() and saved[outputs[0]] == reopened[outputs[0]]
                and all(saved[k] == reopened[k] for k in saved if k.parts[0] != outputs[0].parts[0])
                and fingerprints(install) == events, "P03 recovery rewrote export or peer")
        run("verify", "NATIVE_M02_PASS metadata-only-reopen checkpoints=9 other=2 writes=0", folder)
        require(album_files(folder) == reopened, "P03 summary rewrote data")
        print(f"NATIVE_P03_DISK_PASS events=3 cover=2 outputs=1 same_inode_time_bytes=1 bytes={len(saved[outputs[0]][2])}")
    finally:
        database.close()


def test_album_control():
    folder = Path(RUN) / "live"
    folder.mkdir(mode=0o700)
    install = folder / ROOT.name
    install.mkdir(mode=0o700)
    chat = anchor(folder / "cross.sqlite")
    journal = folder / "pawko-p06-cross"

    def dispatches(phase, signal):
        run(phase, signal, folder, chat)
        lines = (folder.parent / (phase + ".log")).read_text().splitlines()
        prefix = "NATIVE_M04_DISPATCH "
        return [json.loads(line[len(prefix):]) for line in lines if line.startswith(prefix)]

    rows = dispatches("voice-cross", "NATIVE_M02_PASS M04-paused checkpoints=6 other=2 writes=0")
    drafts = fingerprints(install)
    before = album_files(folder)
    require(len(drafts) == 1 and len(before) == 6 and not list(folder.glob("m02-*/body/out_*")),
            "M04 paused export or missing draft")
    require([r["op"] for r in rows] == ["tick", "pause", "tick", "ack"] + ["tick"] * 5 + ["hold"],
            "M04 pause command and execution acknowledgement order")
    require([r["voice"] for r in rows] == ["active"] * 5 + ["stopping", "muted", "active", "active", "stopped"],
            "M04 menu interleaving")
    require([r["generation"] for r in rows] == [1] * 7 + [3] * 3, "M04 unexpected voice epoch")
    require([r["status"] for r in rows] == ["running", "pause_pending", "pause_pending"] + ["paused"] * 7,
            "M04 missing executor pause")
    require([r["peer"] for r in rows] == [1, 1, 2, 2, 3, 4, 5, 6, 7, 7], "M04 peer progress")
    require([r["head"] for r in rows] == [4, 5, 5] + [6] * 7 and
            [r["revision"] for r in rows] == [5, 6, 6] + [7] * 7, "M04 album advanced")
    require([r["selected"] for r in rows] == [0] + [None] * 9 and
            [r["denied"] for r in rows] == [False] + [True] * 9, "M04 scheduler or direct write")
    require(all(r["writes"] == 0 and r["confirmed"] for r in rows), "M04 review or write")
    receipts = [r["step"] for r in rows if r["step"]]
    require(len(receipts) == len(list(journal.glob("peer-*"))) == 7, "M04 peer duplicates")
    for n, receipt in enumerate(receipts, 1):
        path = journal / f"peer-{n}"
        peer = receipt["task"]
        require(peer["task_id"] == "peer" and peer["progress"] == n and peer["revision"] == n + 1 and
                peer["state"] == ("done" if n == 7 else "running") and
                receipt["step"] == {"number": n, "item": path.name, "done": n == 7} and
                json.loads(path.read_bytes()) == receipt, "M04 peer receipt mismatch")

    # Compare each scheduler sample against the voice journal prefix that existed at dispatch.
    raw = (journal / "log").read_bytes().splitlines(keepends=True)
    events = [json.loads(line) for line in raw]
    cycle = ["activated", "capture_started", "playback_started", "captured", "played", "stop_acknowledged", "stopped"]
    require([r["event"] for r in events] == cycle * 2 and
            [r["offset"] for r in rows] == [sum(map(len, raw[:n])) for n in [5]*5 + [6, 7, 8, 12, 14]],
            "M04 playback, mute or activation crossed a dispatch")
    for kind in ("captured", "played"):
        require([(r["request"], r["segment"]) for r in events if r["event"] == kind] ==
                [(tag + ("-capture" if kind == "captured" else "-play"), tag) for tag in ("old", "fresh")],
                "M04 old segment replay")
    require(not any((journal / "results").iterdir()), "M04 unexpected audio delivery")
    frozen = fingerprints(journal)
    cold = dispatches("voice-cold", "NATIVE_M02_PASS M04-explicit checkpoints=13 other=2 writes=1")
    chat.close()
    require(fingerprints(install) == drafts and fingerprints(journal) == frozen, "M04 auto-send or replay")
    require([r["op"] for r in cold] == ["restore", "resume", "tick", "review", "dispatch", "verify"] and
            [r["status"] for r in cold] == ["paused", "running", "running", "review", "done", "done"] and
            [r["head"] for r in cold] == [7, 8, 8, 10, 13, 13] and
            [r["selected"] for r in cold] == [None, 0, 0, None, None, None] and
            [r["writes"] for r in cold] == [0, 0, 0, 0, 1, 1] and
            all(r["peer"] == 7 and r["step"] is None for r in cold), "M04 explicit restart or replay")
    require(len({r["task"] for r in rows + cold}) == 1 and
            all(r["cover"] == r["progress"] == 2 for r in rows + cold), "M04 target changed")
    after = album_files(folder)
    added = set(after) - set(before)
    require(len(added) == 1 and before.keys() <= after.keys(), "M04 output count")
    output = added.pop()
    require(output.name == "out_" + rows[0]["task"] and output.parts[1] == "body" and after[output][2] and
            output.parts[0] == "m02-" + rows[0]["task"] and
            all(before[path] == after[path] for path in before if path.parts[0] != output.parts[0]),
            "M04 output identity or unrelated album changed")
    print("NATIVE_M04_ALBUM_DISK_PASS initial=1 blocked=9 peer=7 queued=denied resumed=explicit exports=1")


def test_voice():
    folder = Path(RUN) / "p06"
    folder.mkdir(mode=0o700)
    install = folder / ROOT.name
    install.mkdir(mode=0o700)
    voice_anchor = anchor(folder / "voice-draft.sqlite")
    run("voice-switch", "NATIVE_M02_PASS P06-pending checkpoints=3 other=2 writes=0", folder, voice_anchor)
    saved_draft = fingerprints(install)
    require(len(saved_draft) == 1, "P06 sealed draft")
    before = album_files(folder)
    require(len(before) == 6 and not list(folder.glob("m02-*/body/out_*")), "P06 pending export")
    journal = folder / "pawko-p06-switch"
    lines = (folder.parent / "voice-switch.log").read_text().splitlines()
    for stage in ("before", "during", "after"):
        for action in ("interrupt", "mute", "emergency"):
            marker = f"NATIVE_P06_MENU_PASS stage={stage} action={action} hidden=1 writes=0"
            require(lines.count(marker) == 1, "P06 menu " + marker)
    for tag in ("NATIVE_M06_PASS", "NATIVE_P06_SWITCH_PASS", "NATIVE_P06_REVOKE_PASS", "NATIVE_P06_REVIEW_PASS"):
        require(sum(line.startswith(tag) for line in lines) == 1, "P06 marker " + tag)

    def records(root=journal):
        return [json.loads(line) for line in (root / "log").read_text().splitlines()]

    for stage in ("before", "during", "after"):
        require(sum(line.startswith(f"NATIVE_M04_RESUME_PASS stage={stage} ") for line in lines) == 1,
                "M04 explicit resume " + stage)
        root = folder / f"pawko-p06-{stage}-mute"
        rows = records(root)
        prefixes = ["old", "new", "fresh"] if stage == "after" else ["old", "fresh"]
        for event, suffix in (("capture_started", "-capture"), ("playback_started", "-play"),
                              ("captured", "-capture"), ("played", "-play")):
            require([row["request"] for row in rows if row["event"] == event] ==
                    [prefix + suffix for prefix in prefixes], "M04 duplicate or missing " + event)
        stops = [i for i, row in enumerate(rows) if row["event"] == "stopped"]
        activations = [row for row in rows if row["event"] == "activated"]
        require(len(activations) == 2 and len(stops) == len(prefixes) and stops[-1] == len(rows) - 1,
                "M04 stop or activation count " + stage)
        for index in stops:
            receipt = rows[index]["receipt"]
            require(receipt["capture_sequence"] and receipt["playback_sequence"] and
                    rows[index - 1]["event"] == "stop_acknowledged", "M04 separate receipts")
        source = rows[stops[-2]]["receipt"]
        require(activations[-1]["binding"] == source["binding"] and
                activations[-1]["generation"] > source["stop_generation"] and
                rows[stops[-2] + 1] == activations[-1], "M04 generation or binding " + stage)
        require(not list((root / "results").iterdir()), "M04 unexpected delivery")
    for action in ("end", "emergency", "revoke", "replace-grant"):
        root = folder / ("pawko-p06-muted-" + action)
        require(sum(line.startswith(f"NATIVE_M04_CANCEL_PASS action={action} ") for line in lines) == 1 and
                [row["event"] for row in records(root)] ==
                ["activated", "capture_started", "playback_started", "captured", "played", "stop_acknowledged", "stopped"],
                "M04 cancelled resume " + action)
    print("NATIVE_M04_DISK_PASS same_runtime=3 cancelled=4 fresh_capture=3 fresh_playback=3 exports=0")

    events = records()
    for name in ("capture_started", "playback_started", "captured", "played"):
        require(sum(row["event"] == name for row in events) == 2, "P06 count " + name)
    require([x["event"] for x in events if x["event"].startswith("stop")] == ["stop_acknowledged", "stopped"],
            "P06 missing separate receipts")
    require(not list((journal / "results").iterdir()), "P06 cancelled result")
    claims = {path.name: path.read_bytes() for path in (journal / "claims").iterdir()}
    require(len(claims) == 10, "P06 unique claims")
    run("voice-reopen", "NATIVE_M02_PASS P06-reopen checkpoints=5 other=2 writes=0", folder, voice_anchor)
    voice_anchor.close()
    require(fingerprints(install) == saved_draft, "P06 reopened draft changed")
    after = album_files(folder)
    require(before.keys() == after.keys() and not list(folder.glob("m02-*/body/out_*")), "P06 replay exported")
    changed = {path.parts[0] for path in before if before[path] != after[path]}
    require(len(changed) == 1 and len({path.parts[0] for path in before}) == 2, "P06 peer changed")
    require(records()[:len(events)] == events, "P06 journal changed")
    require([x["event"] for x in records()[len(events):]] == ["activated", "capture_started", "playback_started"],
            "P06 unexpected replay")
    require(all((journal / "claims" / name).read_bytes() == data for name, data in claims.items()), "P06 claim lost")
    print("NATIVE_P06_DISK_PASS pending=1 cover=2 claims=10 replay_segments=0 exports=0")


def test_auth_restart():
    for phase in ("auth-before", "auth-after"):
        root = Path(RUN) / phase
        root.mkdir(mode=0o700)
        pids = []

        def launch(mode, signal, head, writes, ticket=None):
            pid, events = run(mode, f"NATIVE_M02_PASS {signal} checkpoints={head} other=2 writes={writes}",
                              root, old_ticket=ticket)
            require(pid not in pids, "P07 same process")
            pids.append(pid)
            return [line for line in events if line.startswith("NATIVE_P07_")]

        first = launch(phase, "revoked-pending", 3, 0)
        require(len(first) == 1 and first[0].startswith(f"NATIVE_P07_STOP {phase} "), "P07 order")
        old = int(first[0].split("ticket=")[1].split()[0])
        saved = album_files(root)
        require(len(saved) == 6 and not any(p.name.startswith("out_") for p in saved), "P07 before exit")
        resumed = launch("auth-reopen", "export-one-result-cover-2", 8, 1, old)
        require([s.split()[0] for s in resumed] == ["NATIVE_P07_REVIEW", "NATIVE_P07_RECOVER",
                "NATIVE_P07_CONFIRM", "NATIVE_P07_READ"], "P07 event order")
        sealed = album_files(root)
        outputs = [k for k in sealed if k.name.startswith("out_")]
        require(len(outputs) == 1 and sum(k.name.startswith("task_") for k in sealed) == 2,
                "P07 export and independent task")
        result, = outputs
        owner = result.parts[0]
        require(result.name == "out_" + owner[4:] and result.parts[1] == "body" and sealed[result][2]
                and all(saved[k] == sealed[k] for k in saved if k.parts[0] != owner), "P07 wrong output")
        audit = launch("auth-audit", "export-one-result-cover-2", 9, 0, old)
        require(audit == [resumed[-1]], "P07 independent digest or cover")
        checked = album_files(root)
        require(sealed.keys() == checked.keys() and checked[result] == sealed[result]
                and all(checked[k] == sealed[k] for k in sealed if k.parts[0] != owner), "P07 audit wrote")
        launch("verify", "metadata-only-reopen", 9, 0)
        require(album_files(root) == checked, "P07 metadata changed state")
        print("NATIVE_P07_COLD_PASS", phase, "pids", pids, "outputs=1 same_inode_mtime_bytes=1",
              "size", len(checked[result][2]), "sha256", hashlib.sha256(checked[result][2]).hexdigest())


def test_scheduler():
    root = Path(RUN) / "p04"
    started = time.monotonic_ns()
    trace = []

    def launch(phase, signal):
        run(phase, signal, root)
        lines = (root.parent / (phase + ".log")).read_text().splitlines()
        trace.extend(line for line in lines if line.startswith("NATIVE_P04_"))

    root.mkdir(mode=0o700)
    launch("scheduler-switch", "NATIVE_M02_PASS P04-pending checkpoints=7 other=2 writes=1")
    first = album_files(root)
    outputs = [k for k in first if k.name.startswith("out_")]
    require(len(outputs) == 1, "P04 output count")
    output, = outputs
    require(output.parts[1] == "body" and output.name == "out_" + output.parts[0][4:]
            and first[output][2], "P04 output identity")
    initial = (root / output).stat()
    for phase, head in (("scheduler-offline", 8), ("scheduler-query", 10), ("scheduler-audit", 11)):
        signal = "P04-unknown" if phase == "scheduler-offline" else "export-one-result-cover-2"
        launch(phase, f"NATIVE_M02_PASS {signal} checkpoints={head} other=2 writes=0")
        current = album_files(root)
        require(first.keys() == current.keys() and first[output] == current[output]
                and all(first[key] == current[key] for key in first if key.parts[0] != output.parts[0]),
                "P04 rewritten export or peer")
    rows = [json.loads(line.split(" ", 1)[1]) for line in trace if line.startswith("NATIVE_P04_STATE ")]
    require([e["head"] for e in rows] == [4, 5, 6, 7, 8, 9, 10, 10, 10, 11]
            and [e["revision"] for e in rows] == [5] + [e["head"] for e in rows[1:]],
            "P04 checkpoint order")
    require([e["scheduler"] for e in rows] == ["round-robin"] * 3 + ["priority"] * 7
            and [e["rr"] for e in rows] == [0] + [None] * 9 and all(e["priority"] is None for e in rows),
            "P04 candidate selection or replay")
    require([e["token"]["scheduler_epoch"] for e in rows] == [1, 1, 2, 3, 4, 5, 5, 5, 5, 6]
            and [e["token"]["agent_epoch"] for e in rows] == [1, 1, 2, 2, 3, 4, 4, 4, 4, 5]
            and {e["task"] for e in rows} == {output.parts[0][4:]}
            and len({e["device"] for e in rows}) == 1 and all(e["token"]["task"] == e["task"] for e in rows),
            "P04 task or scheduler identity")
    require([e["view"] for e in rows] == ["view-first", "view-first", "mac-handoff", "mac-handoff",
                                            "offline-check", "query-only", "query-only", "query-only",
                                            "query-only", "receipt-readback"], "P04 unexpected view change")
    require([e["write"]["state"] for e in rows] == ["ready"] + ["submitted"] * 5 + ["verified"] * 4
            and all(e["write"] == rows[1]["write"] for e in rows[1:6])
            and len({e["write"]["operation"] for e in rows[1:]}) == 1, "P04 operation changed")
    digest, = {e["write"]["digest"] for e in rows[1:]}
    checks = ("NATIVE_P04_WRITER ", "NATIVE_P04_CHECK ", "NATIVE_P04_MATCH ", "NATIVE_P04_RESULT ")
    require([line.split()[1] for line in trace if line.startswith(checks)] ==
            ["head=5", "matched=false", "matched=true", "head=10", "digest=" + digest, "digest=" + digest],
            "P04 delivery before readback or duplicate query")
    require([row.split()[0] for row in trace if not row.startswith("NATIVE_P04_STATE ")] ==
            ["NATIVE_P04_WRITER", "NATIVE_P04_MENU", "NATIVE_P04_CHOICE", "NATIVE_P04_HANDOFF",
             "NATIVE_P04_CHECK", "NATIVE_P04_OFFLINE", "NATIVE_P04_PENDING",
             "NATIVE_P04_CHECK", "NATIVE_P04_MATCH", "NATIVE_P04_AUDIT", "NATIVE_P04_RESULT",
             "NATIVE_P04_AUDIT", "NATIVE_P04_RESULT"], "P04 missing control or repeated callback")
    require(trace.count("NATIVE_P04_CHECK matched=false reads=1 writes=0") == 1
            and trace.count("NATIVE_P04_CHECK matched=true reads=1 writes=0") == 1
            and sum(line.startswith(f"NATIVE_P04_WRITER head=5 digest={digest} ") for line in trace) == 1,
            "P04 dispatched twice or wrong operation")
    run("verify", "NATIVE_M02_PASS metadata-only-reopen checkpoints=11 other=2 writes=0", root)
    require(current == album_files(root), "P04 summary mutated state")
    meta = (root / output).stat()
    require((initial.st_size, initial.st_ctime_ns, initial.st_mode, initial.st_dev) ==
            (meta.st_size, meta.st_ctime_ns, meta.st_mode, meta.st_dev), "P04 export metadata changed")
    print(f"NATIVE_P04_DISK_PASS outputs=1 same_inode_mtime_bytes=1 size={meta.st_size} inode={meta.st_ino} "
          f"mtime_ns={meta.st_mtime_ns} ctime_ns={meta.st_ctime_ns} mode={stat.S_IMODE(meta.st_mode):o} sha256={hashlib.sha256(first[output][2]).hexdigest()} "
          f"elapsed_ms={(time.monotonic_ns()-started)//1_000_000}")


def test_upgrade():
    folder = Path(RUN) / "p09"
    folder.mkdir(mode=0o700)
    run("upgrade", "NATIVE_M02_PASS P09-blocked checkpoints=3 other=2 writes=0", folder)
    pending = album_files(folder)
    states = [v for k, v in pending.items() if k.name == "state.json"]
    require(len(pending) == 7 and len(states) == 1 and b"RestartFailed" in states[0][2]
            and not list(folder.glob("m02-*/body/out_*")), "P09 quarantine or blocked export")
    run("rollback", "NATIVE_M02_PASS P09-unknown checkpoints=7 other=2 writes=1", folder)
    submitted = album_files(folder)
    additions = set(submitted) - set(pending)
    require(len(additions) == 1, "P09 unexpected output count")
    result = next(iter(additions))
    owner = result.parts[0]
    require(result.name == "out_" + owner[4:] and result.parts[1] == "body"
            and submitted[result][2], "P09 output owner or ciphertext")
    run("reconcile", "NATIVE_M02_PASS export-one-result-cover-2 checkpoints=9 other=2 writes=0", folder)
    verified = album_files(folder)
    require(verified.keys() == submitted.keys() and verified[result] == submitted[result], "P09 replayed export")
    require(all(pending[k] == submitted[k] == verified[k] for k in pending if k.parts[0] != owner),
            "P09 peer changed")
    print("NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2")


def test_entries():
    for name in ("refusal", "approval"):
        folder = Path(RUN) / ("m02-" + name)
        folder.mkdir(mode=0o700)
        phase, marker = ("denied", "revoked-zero") if name == "refusal" else ("create", "cover-2-pending")
        run(phase, f"NATIVE_M02_PASS {marker} checkpoints=3 other=2 writes=0", folder)
        before = album_files(folder)
        require(len(before) == 6 and not list(folder.glob("m02-*/body/out_*")), "export before approval")
        require(sum(path.name.startswith("view_") for path in before) == 2
                and sum(path.name.startswith("task_") for path in before) == 2, "missing encrypted projections")
        if name == "refusal":
            continue
        manifest = folder / "pawko-album-discovery" / "manifest"
        manifest_details = manifest.lstat()
        require(manifest_details.st_uid == os.getuid() and not manifest_details.st_mode & 0o077,
                "non-private discovery manifest")
        manifest_before = (manifest_details.st_ino, manifest_details.st_mtime_ns, manifest.read_bytes())
        run("resume", "NATIVE_M02_PASS export-one-result-cover-2 checkpoints=8 other=2 writes=1", folder)
        committed = album_files(folder)
        additions = set(committed) - set(before)
        require(len(additions) == 1 and next(iter(additions)).name.startswith("out_"), "export count")
        result = next(iter(additions))
        owner = result.parts[0]
        require(result.name == "out_" + owner[4:] and result.parts[1] == "body", "wrong output owner")
        require(all(committed[k] == before[k] for k in before if k.parts[0] != owner), "other task changed")
        run("verify", "NATIVE_M02_PASS metadata-only-reopen checkpoints=8 other=2 writes=0", folder)
        require(album_files(folder) == committed, "summary reader changed the installation")
        require((manifest.lstat().st_ino, manifest.lstat().st_mtime_ns, manifest.read_bytes()) == manifest_before,
                "summary reader changed discovery")
    auth = Path(RUN) / "p07"
    auth.mkdir(mode=0o700)
    run("auth", "NATIVE_M02_PASS export-one-result-cover-2 checkpoints=6 other=2 writes=1", auth)
    sealed = album_files(auth)
    outputs = [path for path in sealed if path.name.startswith("out_")]
    require(len(outputs) == 1 and outputs[0].name == "out_" + outputs[0].parts[0][4:]
            and outputs[0].parts[1] == "body" and sealed[outputs[0]][2], "P07 unique output")
    require(sum(path.name.startswith("task_") for path in sealed) == 3, "P07 peer checkpoint")
    print("NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2")
    multi = Path(RUN) / "m02-multi"
    multi.mkdir(mode=0o700)
    run("multi", "NATIVE_M02_DISCOVERY_PASS", multi)
    require(not list(multi.glob("m02-*/body/out_*")), "discovery test exported")
    manifest = multi / "pawko-album-discovery" / "manifest"
    details = manifest.lstat()
    require(details.st_uid == os.getuid() and not details.st_mode & 0o077 and stat.S_ISREG(details.st_mode),
            "non-private discovery manifest")
    data = json.loads(manifest.read_text())
    require(data["version"] == 9 and len(data["tasks"]) == 2
            and all({"id", "resource", "metadata"} <= set(task) for task in data["tasks"]),
            "unexpected discovery state")
    print("NATIVE_M02_RESTART_PASS: revoked=0 exported=1 metadata_reopen=unchanged discovery=atomic")


def run_services(phase, marker):
    env = dict(os.environ, TMPDIR=str(RUN))
    for key in ("PAWKO_M03_PHASE", "PAWKO_M02_PHASE", "PAWKO_SERVICES_PHASE"):
        env.pop(key, None)
    env["PAWKO_SERVICES_PHASE"] = phase
    log_path = Path(RUN) / ("services-" + phase + ".log")
    with log_path.open("w+") as log:
        process = subprocess.Popen(["/usr/bin/sandbox-exec", "-p", PROFILE, APP], stdin=subprocess.DEVNULL,
                                   stdout=log, stderr=subprocess.STDOUT, env=env)
        samples = 0
        observed = set()
        deadline = time.monotonic() + 45
        try:
            while process.poll() is None:
                require(time.monotonic() < deadline, "services deadline " + phase)
                observed |= sample_children(process)
                samples += 1
                time.sleep(0.05)
            process.wait(timeout=6)
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
        log.seek(0)
        lines = log.read().splitlines()
    print("SERVICES", phase, "pid", process.pid, "exit", process.returncode,
          "samples", samples, "children", ",".join(sorted(observed)) or "none", flush=True)
    for line in lines:
        if line.startswith("NATIVE_"):
            print(line, flush=True)
    require(process.returncode == 0 and any(row.startswith(marker) for row in lines), "Services test failed: " + phase)
    return observed, lines


def p10_store():
    path = Path(RUN) / "pawko-service-p10"
    info = path.lstat()
    require(not path.is_symlink() and stat.S_ISDIR(info.st_mode) and info.st_mode & 0o777 == 0o700,
            "p10 store not private")
    return path


def p10_file(path):
    info = path.lstat()
    require(not path.is_symlink() and stat.S_ISREG(info.st_mode) and info.st_nlink == 1
            and info.st_mode & 0o077 == 0 and info.st_uid == os.getuid(), "p10 file not private")
    return (info.st_ino, info.st_mtime_ns, path.read_bytes())


def test_services_fault():
    crash_children, crash_lines = run_services("fault-crash", "NATIVE_P10_DISABLE_PASS")
    require("sh" in crash_children or "sleep" in crash_children, "fault crash child was not sampled")
    for tag in ("NATIVE_P10_CRASH_PASS", "NATIVE_P10_DISABLE_PASS"):
        require(any(row.startswith(tag) for row in crash_lines), "missing p10 marker: " + tag)
    store = p10_store()
    personal = p10_file(store / "personal.json")
    peer = p10_file(store / "peer.json")
    require(personal[2] == "{\"note\":\"合成个人数据\",\"version\":1}\n".encode(), "unexpected personal fixture")
    require(peer[2] == "{\"note\":\"无关任务合成数据\",\"version\":1}\n".encode(), "unexpected peer fixture")
    state = p10_file(store / "state.json")
    require(b'"RestartFailed"' in state[2] and b'"DisabledByUser"' in state[2], "p10 state lost decisions")
    require((store / "crash-1.txt").read_text() == "73", "crash child exit code missing")
    recover_children, recover_lines = run_services("fault-recover", "NATIVE_P10_RECOVER_PASS")
    require("sh" in recover_children or "sleep" in recover_children, "recover child was not sampled")
    for tag in ("NATIVE_P10_REOPEN_PASS", "NATIVE_P10_RECOVER_PASS"):
        require(any(row.startswith(tag) for row in recover_lines), "missing p10 marker: " + tag)
    require((store / "crash-2.txt").read_text() == "73", "second crash child exit code missing")
    require(p10_file(store / "personal.json") == personal, "personal data changed after recover")
    require(p10_file(store / "peer.json") == peer, "peer data changed after recover")
    state = p10_file(store / "state.json")
    require(b'"RestartFailed"' in state[2] and b'"DisabledByUser"' in state[2], "p10 decisions lost after recover")
    restart_children, restart_lines = run_services("fault-restart", "NATIVE_P10_RESTART_PASS")
    require(not restart_children, "restart phase started a service child")
    require(any(row.startswith("NATIVE_P10_RESTART_PASS") for row in restart_lines), "missing restart marker")
    require(p10_file(store / "personal.json") == personal, "personal data changed after restart")
    require(p10_file(store / "peer.json") == peer, "peer data changed after restart")
    leftovers = subprocess.check_output(["/bin/ps", "-axo", "pid=,args="], text=True)
    require("pawko-service-p10" not in leftovers and "crash-2.flag" not in leftovers, "supervised child left running")
    print("NATIVE_SERVICES_FAULT_PASS: crash_exit=73 old_ticket=invalid old_callback=rejected pending=not_redispatched recovered=画册 second_failure=isolated personal=unchanged")


def test_services():
    read_children, read_lines = run_services("read", "NATIVE_SERVICES_READ_PASS")
    require("sleep" not in read_children, "catalog read started a service process")
    observe_children, observe_lines = run_services("observe", "NATIVE_SERVICES_READ_WINDOW_PASS")
    require("sleep" in observe_children, "supervised service process was not sampled")
    for tag in ("NATIVE_SERVICES_CATALOG_PASS", "NATIVE_SERVICES_OBSERVE_PASS",
                "NATIVE_SERVICES_DEPENDENCY_PASS", "NATIVE_SERVICES_READ_WINDOW_PASS"):
        require(any(row.startswith(tag) for row in observe_lines), "missing services marker: " + tag)
    print("NATIVE_SERVICES_RESTART_PASS: catalog snapshot consistent across two fresh processes; sampling observed supervised child only in observation phase")
    test_services_fault()


if os.environ.get("PAWKO_P07_ONLY") == "1":
    test_auth_restart()
    check_private_text()
    sys.exit(0)
if os.environ.get("PAWKO_P04_ONLY") == "1":
    test_scheduler()
    check_private_text()
    sys.exit(0)
if os.environ.get("PAWKO_P03_ONLY") == "1":
    test_agent_switch()
    check_private_text()
    sys.exit(0)
if os.environ.get("PAWKO_M05_ONLY") == "1":
    test_interview()
    print("NATIVE_M05_ONLY_PASS")
    sys.exit(0)
if os.environ.get("PAWKO_TEST_ENTRIES") == "1":
    test_entries()
    test_voice()
    test_album_control()
    test_agent_switch()
    test_scheduler()
    test_auth_restart()
    test_interview()
    test_upgrade()
    test_services()
check_private_text()
check_directories(RUN)
print("NATIVE_PROCESS_PASS: owned process tree contained no JVM tool")
print("NATIVE_STORAGE_PASS: isolated private view directories")
print("NATIVE_M03_RESTART_PASS: independent processes, private encrypted state, simulated anchor")
