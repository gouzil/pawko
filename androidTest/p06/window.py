"""Touch only this package and its Android launcher shortcuts on the named AVD."""

import json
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


def tree(package):
    shell("uiautomator", "dump", remote + "/ui.xml")
    root = ET.fromstring(shell("cat", remote + "/ui.xml"))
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


def drawer():
    wait_closed()
    shell("input", "swipe", "540", "1740", "540", "300", "330")
    time.sleep(0.6)
    apps = tree(launcher)
    if icon not in apps or int(re.findall(r"\d+", apps[icon])[1]) > 1350:
        shell("input", "swipe", "540", "1510", "540", "350", "300")
        time.sleep(0.6)
        apps = tree(launcher)
    return apps[icon]


def shortcuts():
    point(drawer(), True)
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
    for _ in range(50):
        files = private("ls", "files").splitlines()
        if "fixture-error" in files:
            raise RuntimeError(private("cat", "files/fixture-error"))
        if "state" in files:
            snap = json.loads(private("cat", "files/state"))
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
    assert (
        album["cover"] == 2
        and album["status"] == "review"
        and not album["confirmed"]
        and album["receipt"] is None
    )
    assert album["revision"] == 2 and album["task_id"] == "conversation"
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
        "log",
        "claims",
        "results",
        "confirmations",
    }
    assert len(
        {e["request"] for e in events if e["event"] == "playback_started"}
    ) == len(active)
    assert json.loads(private("cat", root + "/review")) == s["album"]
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
    return private("cat", root + "/log")


def launch():
    global labels, pid
    point(drawer())
    pid = shell("pidof", app)
    assert pid.isdecimal() and app + "/" + ACTIVITY in front()
    labels = tree(app)
    assert all(label in labels for label in PAGE.values())


def restart(mode, op):
    global number, pid, sequence, current_op, current_stage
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
    for command in ("show", "resume", "capture", "playback"):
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
        "logs=equal review=2 draft=1 results=0 confirmations=0",
        flush=True,
    )
    number += 1
    return state, log


shell("am", "start", "-W", "-n", app + "/" + ACTIVITY)
pid = shell("pidof", app)
assert pid.isdecimal()
maps = private("cat", "/proc/" + pid + "/maps")
assert all(lib in maps for lib in ("libart.so", "libnsh.so"))
del maps
labels = tree(app)
print("P06_HOST art=1 libnsh=1 warm_pid=" + pid, flush=True)
sequence = 0
number = 0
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
assert click("new")["phase"] == "active"
assert evidence(prior) == journal
assert native("stop")["phase"] == "stopped"
print("P06_RESTART_OK cases=8 explicit_new_separate=1")
