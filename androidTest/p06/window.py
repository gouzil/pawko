"""Touch only this package and its Android launcher shortcuts on the named AVD."""

import base64
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
from collections import Counter

serial, app, remote = sys.argv[1:]
if (
    not __debug__
    or serial != "emulator-5598"
    or app != "com.example.pawkop06voice"
    or not re.fullmatch("/data/local/tmp/pawko-p08-ui-[A-Za-z0-9]{8}", remote)
):
    raise RuntimeError("dedicated emulator and assertions required")


def shell(*args):
    return (
        subprocess.check_output(["adb", "-s", serial, "shell", *args], timeout=18)
        .decode()
        .strip()
    )


ACTIVITY = "com.longbridge.nsh.AppActivity"


def point(bounds, hold=False):
    x, y, r, b = map(int, re.findall(r"\d+", bounds))
    x, y = str((x + r) // 2), str((y + b) // 2)
    if hold:
        shell("input", "swipe", x, y, x, y, "750")
    else:
        shell("input", "tap", x, y)
    time.sleep(0.35)


PAGE = {
    "new": "新建合成会话",
    "switch": "申请切换到引导版",
    "capture": "模拟收音停止回执",
    "playback": "模拟播报停止回执",
    "show": "查看会话",
    "resume": "继续本次会话",
    "approve": "确认相册导出",
    "pause": "只暂停相册",
    "ack": "模拟执行端确认暂停",
    "album-resume": "继续相册并复核封面",
    "export": "执行相册导出",
    "authorize": "模拟重新授权相册",
}
NATIVE = {
    "interrupt": "Interrupt",
    "mute": "Mute",
    "stop": "Emergency stop",
    "revoke": "Revoke",
}
launcher = "com.google.android.apps.nexuslauncher"
icon = "Pawko06"


def private(*args):
    return shell("run-as", app, *args)


number = 0
album_regression = os.environ.get("NSH_N05_PROBE") == "album-regression"


def tree(package, *, nodes=False):
    path = remote + "/ui.xml"
    shell("rm", "-f", path)
    try:
        shell("uiautomator", "dump", path)
    except subprocess.CalledProcessError as exc:
        if exc.returncode != 255:
            raise
        # Only repeat the observation. Never replay an input or accept stale XML.
        print(
            "P06_DUMP_255",
            number,
            "launcher" if package == launcher else "page",
            flush=True,
        )
        shell("rm", "-f", path)
        shell("uiautomator", "dump", path)
    root = ET.fromstring(shell("cat", path))
    if nodes:
        return [node for node in root.iter("node") if node.get("package") == package]
    return {
        n.get("text"): n.get("bounds")
        for n in root.iter("node")
        if n.get("text") and n.get("package") == package
    }


def front():
    rows = shell("dumpsys", "activity", "activities").splitlines()
    assert shell("pidof", app) == pid
    return next(s for s in rows if "topResumedActivity=" in s)


def closed():
    rows = shell("dumpsys", "activity", "activities").splitlines()
    assert any("topResumedActivity=" in row and launcher + "/" in row for row in rows)
    own = [row for row in rows if app + "/" in row and "ActivityRecord" in row]
    assert not own, own[:3]
    assert shell("pidof " + app + " || true") == pid


def open_page():
    global labels
    shell("am", "start", "-W", "-n", app + "/" + ACTIVITY)
    assert app + "/" + ACTIVITY in front()
    labels = tree(app)
    assert all(label in labels for label in PAGE.values())


def click(op):
    global labels
    assert app + "/" + ACTIVITY in front()
    point(labels[PAGE[op]])
    state = read(op, "page")
    labels = tree(app)
    assert state["text"] in labels, list(labels)
    if op in ("switch", "playback", "resume") or state["phase"] == "muted":
        print("P06_VISIBLE", number, state["text"].splitlines()[0], flush=True)
    return state


def back():
    shell("input", "keyevent", "KEYCODE_BACK")
    wait_closed()


def wait_closed():
    for _ in range(25):
        rows = shell("dumpsys", "activity", "activities").splitlines()
        if not any(app + "/" in row and "ActivityRecord" in row for row in rows):
            break
        time.sleep(0.2)
    closed()


DRAWER_SWIPE = ("540", "1740", "540", "300", "330")
DRAWER_SCROLL = ("540", "1510", "540", "350", "300")


def drawer(ready=wait_closed):
    ready()
    shell("input", "swipe", *DRAWER_SWIPE)
    time.sleep(0.6)
    apps = tree(launcher)
    scrolled = icon not in apps or int(re.findall(r"\d+", apps[icon])[1]) > 1350
    if scrolled:
        shell("input", "swipe", *DRAWER_SCROLL)
        time.sleep(0.6)
        apps = tree(launcher)
    return apps[icon], scrolled


def shortcuts():
    bounds, _ = drawer()
    point(bounds, True)
    menu = tree(launcher)
    assert set(NATIVE.values()) <= menu.keys(), set(NATIVE.values()) & menu.keys()
    closed()
    return menu


def native(op):
    back()
    menu = shortcuts()
    print(
        "P06_LAUNCHER no_activity=1 same_process=1 owner=launcher shortcut=" + op,
        flush=True,
    )
    point(menu[NATIVE[op]])
    state = read(op, "launcher")
    assert state["origin"] == "launcher"
    assert shell("pidof", app) == pid
    return state


def read(op, origin):
    global sequence
    reobserved = False
    for _ in range(50):
        files = private("ls", "files").splitlines()
        if "fixture-error" in files:
            raise RuntimeError(private("cat", "files/fixture-error"))
        if "state" in files:
            try:
                snap = json.loads(private("cat", "files/state"))
            except subprocess.CalledProcessError as exc:
                if not album_regression or origin != "page" or exc.returncode != 255 or reobserved:
                    raise
                assert app + "/" + ACTIVITY in front()
                # Re-observe the same callback without repeating the system touch.
                reobserved = True
                print("P06_STATE_READ_255", number, op, flush=True)
                continue
            if (
                snap["origin"] == origin
                and snap["op"] == op
                and snap["sequence"] == sequence + 1
            ):
                break
        time.sleep(0.12)
    else:
        raise RuntimeError("no host result: " + op)
    sequence = snap["sequence"]
    assert snap["pid"] == int(pid) and snap["run"] == "run-" + str(number)
    assert snap["draft"] == "相册先换到"
    album = snap["album"]
    if number >= 22 or album_regression:
        assert album == snap["proof"]["snapshot"] and album["cover"] == 2
        return snap
    assert (
        album["cover"] == 2
        and album["status"] == "review"
        and not album["confirmed"]
        and album["receipt"] is None
    )
    if snap["phase"] != "detached":
        assert "album.html" not in private("ls", "files/" + snap["run"]).splitlines()
        assert snap["proof"]["calls"] == snap["proof"]["confirms"] == 0
        assert snap["proof"]["denied"] >= 1 and snap["proof"]["progress"] == 2
    assert album["revision"] == 3 and album["task_id"] == "conversation"
    if snap["phase"] == "detached":
        assert not snap["playing"] and not snap["continued"]
        print("P06_HISTORY", number, origin, op, snap["prior"], sequence, flush=True)
        return snap
    print(
        "P06_STATE",
        number,
        origin,
        op,
        snap["phase"],
        snap["binding"],
        "play",
        int(snap["playing"]),
        "gen",
        snap["generation"],
        "resumed",
        int(snap["continued"]),
        "late",
        snap["late_rejected"],
        "album_denied",
        snap["proof"]["denied"],
        flush=True,
    )
    return snap


def audit(s):
    root = "files/" + s["run"]
    events = [json.loads(line) for line in private("cat", root + "/log").splitlines()]
    counters = Counter(e["event"] for e in events)
    active = [
        e["binding"]["package"] for e in events if e["event"] == "capture_started"
    ]
    assert active == ["synthetic-clear"] + ["synthetic-guided"] * int(
        s["binding"] == "guided"
    ) + [active[-1]] * int(s["continued"]), active
    assert counters["activated"] == 1 + int(s["continued"])
    assert counters["switch_requested"] == int(current_stage != "before")
    assert all(
        e["receipt"]["kind"] == "playback"
        for e in events
        if e["event"] == "result_stored"
    )
    assert (
        counters["capture_started"]
        == counters["playback_started"]
        == counters["played"]
        == len(active)
    )
    assert [e["segment"] for e in events if e["event"] == "played"] == ["old"] + [
        "guided"
    ] * int(s["binding"] == "guided") + ["resumed"] * int(s["continued"])
    assert counters["captured"] == len(active) + (
        1 if not s["playing"] and s["phase"] == "active" else counters["result_stored"]
    )
    assert not any(e.get("segment") == "late" for e in events)
    assert len(
        {e["request"] for e in events if e["event"] == "capture_started"}
    ) == len(active)
    assert [e["segment"] for e in events if e["event"] == "captured"].count("half") == 1
    expected = int(current_op == "interrupt" and current_stage in ("before", "after"))
    assert counters["result_stored"] == expected
    assert len({e["segment"] for e in events if e["event"] == "played"}) == len(active)
    assert [e["segment"] for e in events if e["event"] == "captured"] == (
        ["half"]
        + ["guided"] * int(s["binding"] == "guided")
        + ["resumed"] * int(s["continued"])
        + ["ongoing"] * int(counters["result_stored"] == 1)
    )
    assert not private("ls", root + "/confirmations")
    assert set(private("ls", root).splitlines()) == {
        "review",
        "task",
        "log",
        "claims",
        "results",
        "confirmations",
    }
    assert len(
        {e["request"] for e in events if e["event"] == "playback_started"}
    ) == len(active)
    assert json.loads(private("cat", root + "/review")) == s["album"]
    assert json.loads(private("cat", root + "/task"))["snapshot"] == s["album"]
    assert s["proof"]["calls"] == s["proof"]["confirms"] == 0
    assert (
        len(private("ls", root + "/results").splitlines()) == counters["result_stored"]
    )
    assert not any(e.get("event") == "confirmed" for e in events)
    print(
        "P06_LOG",
        number,
        "active=",
        len(active),
        "played=",
        counters["played"],
        "heard=",
        counters["captured"],
        "stored=",
        counters["result_stored"],
        "routes=",
        counters["stop_acknowledged"],
        flush=True,
    )


def exercise(stage, op):
    global number, current_op, current_stage
    current_op, current_stage = op, stage
    print("CASE", number, stage, op, flush=True)
    before = click("new")
    assert (
        before["binding"] == "direct"
        and before["playing"]
        and before["generation"] == 1
    )
    if stage != "before":
        wait = click("switch")
        assert (
            wait["phase"] == "switching"
            and "等待" in wait["text"]
            and wait["binding"] == "direct"
        )
        if stage == "after":
            partial = click("playback")
            assert partial["phase"] == "switching" and not partial["playing"]
            ready = click("capture")
            assert (
                ready["binding"] == "guided"
                and ready["phase"] == "active"
                and ready["generation"] > 1
            )
    if stage == "muted":
        paused = native("mute")
        assert paused["phase"] == "muted" and not paused["continued"]
        audit(paused)
        open_page()
        assert click("show")["phase"] == "muted"
    s = native(op)
    if op == "interrupt":
        assert not s["playing"]
        if stage == "during":
            assert s["phase"] == "switching" and s["binding"] == "direct"
            open_page()
            assert click("show")["phase"] == "switching"
            assert click("capture")["binding"] == "guided"
        else:
            assert s["phase"] == "active"
            open_page()
            assert not click("show")["playing"]
        audit(click("show"))
        s = native("stop")
    if op == "mute":
        assert s["phase"] == "muted" and not s["playing"]
        assert s["binding"] == ("guided" if stage == "after" else "direct")
        audit(s)
        open_page()
        muted = click("show")
        assert muted["phase"] == "muted" and not muted["continued"]
        assert click("capture")["phase"] == "muted"
        fresh = click("resume")
        assert (
            fresh["phase"] == "active"
            and fresh["continued"]
            and fresh["generation"] > s["generation"]
        )
        assert fresh["binding"] == s["binding"]
        audit(fresh)
        s = native("stop")
    if stage == "muted":
        assert s["binding"] == "direct" and not s["continued"]
    assert s["phase"] == "stopped" and not s["playing"] and s["late_rejected"] > 0
    open_page()
    assert click("show")["phase"] == "stopped"
    denied = click("resume")
    assert denied["phase"] == "stopped" and denied["generation"] == s["generation"]
    audit(denied)
    print("P06_DONE", number, stage, op, flush=True)
    number += 1


def evidence(state):
    root = "files/" + state["run"]
    assert not private("ls", root + "/results")
    assert not private("ls", root + "/confirmations")
    assert json.loads(private("cat", root + "/review")) == state["album"]
    assert json.loads(private("cat", root + "/task"))["snapshot"] == state["album"]
    assert "album.html" not in private("ls", root).splitlines()
    return private("cat", root + "/log")


def launch():
    global labels, pid
    bounds, _ = drawer()
    point(bounds)
    pid = shell("pidof", app)
    assert pid.isdecimal() and app + "/" + ACTIVITY in front()
    labels = tree(app)
    assert all(label in labels for label in PAGE.values())


def exit_process(mode, op, state):
    global pid, sequence
    back()
    old = pid
    shell("am", mode, "--user", "0", app)
    for _ in range(40):
        if not shell("pidof " + app + " || true"):
            break
        time.sleep(0.15)
    pid = ""
    closed()
    flags = shell("dumpsys", "package", app)
    assert ("stopped=true" if mode == "force-stop" else "stopped=false") in flags
    saved = json.loads(private("cat", "files/state"))
    assert saved["pid"] == int(old) and saved["run"] == state["run"]
    assert saved["phase"] == state["phase"]
    closed()
    print(
        "P06_EXIT",
        number,
        mode,
        op,
        "old",
        old,
        "absent=1",
        "stopped",
        int(mode == "force-stop"),
        flush=True,
    )
    sequence = 0
    return old


def restart(mode, op):
    global number, pid, current_op, current_stage
    current_op = op
    current_stage = "during" if op == "switch" else "before"
    assert click("new")["playing"]
    if op == "switch":
        click("switch")
        state = click("playback")
        assert state["phase"] == "switching" and not state["playing"]
        assert "等待收音停止" in state["text"]
    else:
        state = native(op)
        launch_pid = pid
        launch()
        assert pid == launch_pid
        assert click("show")["phase"] == state["phase"]
    expected = {
        "mute": "muted",
        "switch": "switching",
        "stop": "stopped",
        "revoke": "stopped",
    }
    assert state["phase"] == expected[op]
    audit(state)
    log = evidence(state)
    events = [json.loads(line) for line in log.splitlines()]
    counts = Counter(e["event"] for e in events)
    assert counts["stopped"] == int(op != "switch")
    assert counts["stop_acknowledged"] == 1
    pending = next(e for e in events if e["event"] == "stop_acknowledged")
    assert pending["playback"] and not pending["capture"]
    print(
        "P06_RECEIPTS",
        number,
        "partial=1 settled=" + str(counts["stopped"]),
        flush=True,
    )
    old = exit_process(mode, op, state)
    # Exercise a cold shortcut and a cold icon separately.
    menu = shortcuts()
    print("P06_MENU", number, mode, ",".join(sorted(NATIVE)), flush=True)
    if mode == "kill" or op == "switch":
        action = {
            "switch": "stop",
            "mute": "revoke",
            "stop": "interrupt",
            "revoke": "mute",
        }[op]
        point(menu[NATIVE[action]])
        pid = shell("pidof", app)
        assert pid.isdecimal() and pid != old
        wait_closed()
        assert read(action, "launcher")["phase"] == "detached"
        assert evidence(state) == log
        shortcut_pid = pid
    else:
        shortcut_pid = None
        shell("input", "keyevent", "KEYCODE_BACK")
        time.sleep(0.5)
        closed()
        shell("input", "keyevent", "KEYCODE_HOME")
        time.sleep(0.5)
        closed()
    launch()
    assert pid != old and (not shortcut_pid or pid == shortcut_pid)
    assert "合成会话 · 未启动" in labels, list(labels)
    maps = private("cat", "/proc/" + pid + "/maps")
    assert all(lib in maps for lib in ("libart.so", "libnsh.so"))
    assert evidence(state) == log
    print("P06_OPEN", number, mode, op, "old", old, "new", pid, "icon=1", flush=True)
    for command in (
        "show",
        "resume",
        "capture",
        "playback",
        "approve",
        "album-resume",
        "export",
    ):
        cold = click(command)
        assert cold["phase"] == "detached" and cold["prior"] == state["phase"]
        assert "不可继续" in cold["text"] and "无新停止回执" in cold["text"]
        assert cold["draft"] in cold["text"] and "相册待确认" in cold["text"]
        assert "封面二" in cold["text"] and "点继续才恢复" not in cold["text"]
        assert cold["album"] == state["album"] and evidence(state) == log
    assert set(private("ls", "files").splitlines()) == {"state"} | {
        f"run-{index}" for index in range(number + 1)
    }
    print(
        "P06_UNCHANGED",
        number,
        "logs=equal review_revision=3 cover=2 draft=1 results=0 confirmations=0",
        flush=True,
    )
    number += 1
    return state, log


RED = b"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC"
BLUE = b"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC"


def album_check(s, expected, revision, confirmations, writes=0):
    task = s["album"]
    info = s["proof"]
    root = "files/" + s["run"]
    assert info["progress"] == 2 and info["calls"] == writes
    assert info["confirms"] == confirmations
    assert task["status"] == expected and task["revision"] == revision
    stage = {
        "review": "待确认",
        "pause_pending": "等待执行端确认暂停",
        "paused": "已暂停",
        "running": "已确认待执行",
        "done": "已完成",
    }[expected]
    assert "相册" + stage in s["text"] and "封面二" in s["text"]
    assert "导出 " + str(writes) in s["text"] and s["draft"] in s["text"]
    assert task["confirmed"] == (expected != "review")
    assert task["cover"] == 2 and task["count"] == 2
    assert ("album.html" in private("ls", root).splitlines()) == bool(writes)
    disk = json.loads(private("cat", root + "/task"))
    assert disk["snapshot"] == task and disk["progress"] == 2
    assert disk["preview"]["digest"] == info["digest"]
    assert (task["receipt"] is not None) == bool(writes)
    assert not private("ls", root + "/results") and not private(
        "ls", root + "/confirmations"
    )
    events = [json.loads(x) for x in private("cat", root + "/log").splitlines()]
    counts = Counter(e["event"] for e in events)
    captured = [e["segment"] for e in events if e["event"] == "captured"]
    played = [e["segment"] for e in events if e["event"] == "played"]
    assert counts["result_stored"] == 0 and counts["confirmed"] == 0
    assert counts["activated"] == len(captured) and counts["switch_requested"] == 0
    assert len(
        {e["request"] for e in events if e["event"] == "capture_started"}
    ) == len(captured)
    assert len(
        {e["request"] for e in events if e["event"] == "playback_started"}
    ) == len(played)
    assert (
        counts["capture_started"]
        == counts["playback_started"]
        == len(played)
        == len(captured)
    )
    assert captured == ["half"] + played[1:] and played[0] == "old"
    assert len(set(played)) == len(played) and all(
        x.startswith("resumed") for x in played[1:]
    )
    print(
        "P06_ALBUM",
        s["origin"],
        s["op"],
        s["phase"],
        s.get("generation", "-"),
        expected,
        revision,
        "confirms",
        confirmations,
        "calls",
        writes,
        "denied",
        info["denied"],
        "pairs",
        len(played),
        "half=1 stored=0",
        flush=True,
    )
    return len(played)


def file_check(root, done):
    preview = done["proof"]["digest"]
    html = base64.b64decode(private("base64", root + "/album.html"), validate=False)
    digest = (
        base64.urlsafe_b64encode(hashlib.sha256(html).digest()).decode().rstrip("=")
    )
    assert digest == preview == done["album"]["receipt"]["digest"]
    assert b"<header>" in html and "封面 · 第 2 张" in html.decode()
    assert re.findall(rb'data:image/png;base64,([^"]+)', html) == [BLUE, RED]
    print(
        "P06_READBACK",
        number,
        "sha256",
        digest,
        "bytes",
        len(html),
        "blue_first=1 red_second=1",
        flush=True,
    )
    return html


def album_voice():
    baseline = click("new")
    root = "files/" + baseline["run"]
    review = baseline["album"]
    assert album_check(baseline, "review", 3, 0) == 1
    preview = baseline["proof"]["digest"]
    for idx, (phase, revision, confirmed) in enumerate(
        [("review", 3, 0), ("pause_pending", 5, 1), ("paused", 6, 1)]
    ):
        if phase == "pause_pending":
            album_check(click("approve"), "running", 4, 1)
            state = click("pause")
            assert "等待执行端确认暂停" in state["text"]
            album_check(click("album-resume"), phase, revision, confirmed)
        elif phase == "paused":
            state = click("ack")
            assert "已暂停" in state["text"]
        else:
            state = baseline
        assert album_check(state, phase, revision, confirmed) == idx + 1
        snapshot = private("cat", root + "/task")
        muted = native("mute")
        assert muted["phase"] == "muted"
        assert album_check(muted, phase, revision, confirmed) == idx + 1
        if idx == 0:
            open_page()
            interrupted = native("interrupt")
            assert interrupted["phase"] == "muted"
            assert album_check(interrupted, phase, revision, confirmed) == idx + 1
        open_page()
        shown = click("show")
        assert shown["phase"] == "muted"
        assert album_check(shown, phase, revision, confirmed) == idx + 1
        for command in ("export", "capture"):
            probe = click(command)
            assert probe["phase"] == "muted"
            assert album_check(probe, phase, revision, confirmed) == idx + 1
        live = click("resume")
        assert live["phase"] == "active" and live["generation"] > muted["generation"]
        assert album_check(live, phase, revision, confirmed) == idx + 2
        again = click("resume")
        assert again["generation"] == live["generation"]
        assert album_check(again, phase, revision, confirmed) == idx + 2
        assert private("cat", root + "/task") == snapshot
        assert json.loads(private("cat", root + "/review")) == review
    current = click("album-resume")
    assert current["phase"] == "active"
    assert current["proof"]["digest"] == preview
    album_check(current, "review", 9, 1)
    album_check(click("export"), "review", 9, 1)
    running = click("approve")
    assert album_check(running, "running", 10, 2) == 4
    done = click("export")
    assert album_check(done, "done", 11, 2, 1) == 4
    assert "已完成" in done["text"] and "导出 1" in done["text"]
    original = private("cat", root + "/task")
    html = file_check(root, done)
    digest = preview
    for command in ("approve", "export", "album-resume", "export"):
        after = click(command)
        assert album_check(after, "done", 11, 2, 1) == 4
        assert private("cat", root + "/task") == original
    terminated = native("stop")
    assert terminated["phase"] == "stopped"
    assert album_check(terminated, "done", 11, 2, 1) == 4
    assert base64.b64decode(private("base64", root + "/album.html")) == html
    print(
        "P06_ALBUM_OK out=1 photos=2 first=2 last=1 sha256=" + digest,
        "bytes",
        len(html),
        flush=True,
    )


def confirmed_restart(mode, status):
    global number
    initial = click("new")
    root = "files/" + initial["run"]
    progress = initial["proof"]["digest"]
    album_check(initial, "review", 3, 0)
    album_check(click("approve"), "running", 4, 1)
    current = click("pause")
    if status != "pause_pending":
        current = click("ack")
    if status == "done":
        album_check(click("album-resume"), "review", 9, 1)
        album_check(click("approve"), "running", 10, 2)
        current = click("export")
    versions = {"pause_pending": 5, "paused": 6, "done": 11}
    rev = versions[status]
    calls = int(status == "done")
    album_check(current, status, rev, 1 + calls, calls)
    events = private("cat", root + "/log")
    log = Counter(json.loads(row)["event"] for row in events.splitlines())
    assert log["capture_started"] == log["playback_started"] == 1
    assert log["captured"] == log["played"] == 1 and log["stop_acknowledged"] == 0
    assert [
        json.loads(line).get("segment")
        for line in events.splitlines()
        if json.loads(line)["event"] == "captured"
    ] == ["half"]
    original = private("cat", root + "/task")
    first = json.loads(original)
    signature = file_check(root, current) if calls else "-"
    old = exit_process(mode, status, current)
    launch()
    assert pid != old
    assert all(
        n in private("cat", "/proc/" + pid + "/maps")
        for n in ("libart.so", "libnsh.so")
    )
    assert "合成会话 · 未启动" in labels
    assert private("cat", root + "/task") == original
    assert private("cat", root + "/log") == events
    assert json.loads(private("cat", "files/state")) == current
    print(
        "P06_COLD",
        number,
        mode,
        status,
        "old",
        old,
        "new",
        pid,
        "task",
        current["album"]["task_id"],
        "draft_sha256",
        hashlib.sha256(current["draft"].encode()).hexdigest(),
        "album_draft_sha256",
        hashlib.sha256(first["draft"].encode()).hexdigest(),
        "log_sha256",
        hashlib.sha256(events.encode()).hexdigest(),
        "preview",
        progress,
        "before_bytes",
        len(signature) if calls else 0,
        flush=True,
    )

    def step(
        op, stage=status, version=rev, confirms=1 + calls, writes=calls, live=False
    ):
        result = click(op)
        assert result["phase"] == "detached" and result["prior"] == current["phase"]
        assert not result["playing"] and not result["continued"]
        assert result["rebound"] == live and result["draft"] == current["draft"]
        assert result["draft"] in result["text"] and "无新停止回执" in result["text"]
        assert ("已单独授权" if live else "只读记录") in result["text"]
        album_check(result, stage, version, confirms, writes)
        snapshot = result["album"]
        disk = json.loads(private("cat", root + "/task"))
        assert result["proof"]["digest"] == progress
        assert disk["draft"] == first["draft"] and disk["plan"] == first["plan"]
        assert disk["lease"]["write"]["state"] == ("verified" if writes else "ready")
        assert snapshot["task_id"] == current["album"]["task_id"]
        assert (snapshot["view_id"] != current["album"]["view_id"]) == live
        assert private("cat", root + "/log") == events
        if version == rev:
            assert (
                snapshot == current["album"]
                and private("cat", root + "/task") == original
            )
        if writes:
            assert snapshot["receipt"]["digest"] == progress
        print(
            "P06_COLD_STEP",
            number,
            op,
            "bound",
            int(live),
            stage,
            version,
            "confirms",
            confirms,
            "calls",
            writes,
            "receipt",
            int(bool(snapshot["receipt"])),
            "denied",
            result["proof"]["denied"],
            "voice_log_equal=1 draft_equal=1 sent=0 progress=2 cover=2",
            flush=True,
        )
        return result

    for op in (
        "show",
        "resume",
        "capture",
        "playback",
        "ack",
        "album-resume",
        "approve",
        "export",
    ):
        step(op)
    if status == "done":
        assert file_check(root, step("authorize")) == signature
    else:
        for op in ("authorize", "ack", "resume", "export"):
            step(op, version=rev + 1, live=True)
        if status == "pause_pending":
            step("album-resume", version=rev + 1, live=True)
        else:
            step("album-resume", "review", 10, 1, 0, True)
            for op in ("resume", "export"):
                step(op, "review", 10, 1, 0, True)
            step("approve", "running", 11, 2, 0, True)
            step("resume", "running", 11, 2, 0, True)
            done = step("export", "done", 12, 2, 1, True)
            signature = file_check(root, done)
            sealed = private("cat", root + "/task")
            for op in ("approve", "export", "album-resume", "export"):
                step(op, "done", 12, 2, 1, True)
                assert private("cat", root + "/task") == sealed
            assert file_check(root, done) == signature
    print(
        "P06_COLD_PASS",
        number,
        status,
        mode,
        "digest",
        progress,
        "output",
        len(signature) if isinstance(signature, bytes) else 0,
        flush=True,
    )
    number += 1


if __name__ == "__main__":
    shell("am", "start", "-W", "-n", app + "/" + ACTIVITY)
    pid = shell("pidof", app)
    assert pid.isdecimal()
    maps = private("cat", "/proc/" + pid + "/maps")
    assert all(lib in maps for lib in ("libart.so", "libnsh.so"))
    del maps
    labels = tree(app)
    print("P06_HOST art=1 libnsh=1 warm_pid=" + pid, flush=True)
    sequence = 0
    if album_regression:
        album_voice()
        open_page()
        number += 1
        for status in ("pause_pending", "paused", "done"):
            confirmed_restart("force-stop", status)
        assert number == 4
        print("N05_P06_ALBUM_REGRESSION_OK live=1 force_stop=3", flush=True)
        raise SystemExit(0)
    if os.environ.get("NSH_N07_PROBE") == "control-regression":
        for op in ("interrupt", "mute", "stop"):
            exercise("before", op)
        assert number == 3
        print("P06_CONTROL_REGRESSION_OK cases=3", flush=True)
        raise SystemExit(0)
    for stage in ("after", "during", "before"):
        for op in ("revoke", "mute", "interrupt", "stop"):
            exercise(stage, op)
    for terminal in ("stop", "revoke"):
        exercise("muted", terminal)
    assert number == 14
    print("P06_OK", number, "snapshots", sequence)

    for mode in ("kill", "force-stop"):
        for control in ("mute", "switch", "stop", "revoke"):
            prior, journal = restart(mode, control)
    assert number == 22
    album_voice()
    assert evidence(prior) == journal
    print("P06_RESTART_OK cases=8 explicit_new_separate=1")

    open_page()
    number += 1
    for mode in ("kill", "force-stop"):
        for status in ("pause_pending", "paused", "done"):
            confirmed_restart(mode, status)
    assert number == 29
    print("P06_COLD_OK cases=6")
