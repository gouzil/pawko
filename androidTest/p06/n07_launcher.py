"""Time real Launcher touches and the retained N07 AppActivity on one AVD."""

import hashlib
import json
import os
import re
import struct
import subprocess
import time

import n07_window as n
import window as p

ADB = ["adb", "-s", p.serial]
TAG = "PawkoN07Touch"
COMPONENT = p.app + "/" + p.ACTIVITY
MODE = os.environ["NSH_N07_PROBE"]
WARNING = "js: uncaught exception: the script was interrupted: a call into JS exceeded its budget of 2000 ms"


def position(bounds):
    a, b, c, d = map(int, re.findall(r"\d+", bounds))
    assert 0 <= a < c <= 1080 and 0 <= b < d <= 1920
    return a, b, c, d


def centre(bounds):
    a, b, c, d = position(bounds)
    return (a + c) // 2, (b + d) // 2


def launcher():
    top = p.front()
    assert p.launcher + "/" in top, top


def pixels(rectangles):
    first = min(rect[1] for rect in rectangles)
    last = max(rect[3] for rect in rectangles)
    stride = 1080 * 4
    crop = f"screencap | (head -c 16; tail -c +{first * stride + 1} | head -c {(last - first) * stride})"
    raw = subprocess.check_output([*ADB, "exec-out", crop], timeout=4)
    w, h, fmt, _ = struct.unpack_from("<4I", raw)
    assert (
        (w, h) == (1080, 1920)
        and fmt in (1, 2)
        and len(raw) == 16 + (last - first) * stride
    )
    result = []
    for l, t, r, b in rectangles:
        digest = hashlib.sha256()
        for y in range(t, b, 2):
            line = 16 + (y - first) * stride
            digest.update(raw[line + l * 4 : line + r * 4])
        result.append(digest.hexdigest())
    return result


def verify_pixels(rect, expected, stage):
    # Home reports Launcher resumed before the old Activity's exit transition ends.
    deadline = time.monotonic() + 0.95
    while time.monotonic() < deadline:
        if pixels([rect])[0] == expected:
            return
    raise RuntimeError("Launcher pixels did not match the sampled " + stage)


def own_activity(rows):
    marker = re.escape(COMPONENT)
    return set(
        re.findall(
            r"\* Hist\s+#\d+:(?:\s+)ActivityRecord\{(\w+) u0 " + marker + r" t\d+", rows
        )
    )


def foreground():
    top = p.front()
    token = re.search(r"ActivityRecord\{(\w+) u0", top)
    assert COMPONENT in top and token, top
    return token[1]


def show_activity():
    p.shell("am", "start", "-W", "--activity-reorder-to-front", "-n", COMPONENT)
    return foreground()


def workspace_nodes():
    nodes = p.tree(p.launcher, nodes=True)
    (workspace,) = (
        node
        for node in nodes
        if node.get("resource-id") == p.launcher + ":id/workspace"
    )
    return list(workspace.iter("node"))


def pin_shortcuts():
    # Pin existing system shortcuts on empty cells of the temporary workspace.
    pinned = {}
    for op, x in zip(("interrupt", "mute", "stop"), (180, 540, 900), strict=True):
        label = p.NATIVE[op]
        nodes = workspace_nodes()
        y = 900
        for node in nodes:
            if node.get("clickable") == "true" and node.get("text"):
                l, t, r, b = position(node.get("bounds"))
                assert not (l <= x < r and t <= y < b), "workspace cell occupied"
        icon, _ = p.drawer(launcher)
        p.point(icon, True)
        left, top, right, bottom = position(p.tree(p.launcher)[label])
        a, b = (left + right) // 2, (top + bottom) // 2
        p.shell("input", "draganddrop", str(a), str(b), str(x), str(y), "800")
        matches = [
            node.get("bounds")
            for node in workspace_nodes()
            if node.get("text") == label
        ]
        assert len(matches) == 1, (label, matches)
        pinned[op] = matches[0]
        print(f"N07_LAUNCHER_PIN op={op} bounds={matches[0]}", flush=True)

    screenshots = {}
    for op, bounds in pinned.items():
        x, y = centre(bounds)
        crop = (x - 22, y - 38, x + 22, y + 6)
        screenshots[op] = (crop, pixels([crop])[0])
    return pinned, screenshots


def mark(case, stage):
    return f"log -t {TAG} 'case={case} {stage}'"


def shortcut(case, op, plan):
    p.shell(
        f"set -e; {mark(case, 'home_begin')}; input keyevent KEYCODE_HOME; {mark(case, 'home_end')}"
    )
    launcher()
    readiness = "tree_ready"
    if plan is None:
        icon, _ = p.drawer(launcher)
        x, y = centre(icon)
        p.shell(
            f"set -e; {mark(case, 'hold_begin')}; input swipe {x} {y} {x} {y} 750; {mark(case, 'hold_end')}"
        )
        bounds = p.tree(p.launcher)[p.NATIVE[op]]
    else:
        pinned, screenshots = plan
        bounds = pinned[op]
        try:
            verify_pixels(*screenshots[op], "pinned shortcut")
            readiness = "pixels_ready"
        except RuntimeError:
            # Re-observation can cost the limit window. Never replay a touch.
            matches = [
                node.get("bounds")
                for node in workspace_nodes()
                if node.get("text") == p.NATIVE[op]
            ]
            assert len(matches) == 1
            bounds = matches[0]
            print(f"N07_LAUNCHER_REOBSERVE case={case} stage=pinned", flush=True)
    background = p.shell("dumpsys", "activity", "activities")
    assert any(
        p.launcher + "/" in line and "topResumedActivity=" in line
        for line in background.splitlines()
    )
    x, y = centre(bounds)
    p.shell(
        f"set -e; {mark(case, readiness)}; {mark(case, 'click_begin')}; "
        f"input tap {x} {y}; {mark(case, 'click_end')}"
    )
    return own_activity(background)


def timestamp(line):
    sec, frac = line.split()[0].split(".")
    return int(sec) * 1_000_000 + int((frac + "000000")[:6])


def timeline(case, start, token):
    raw = subprocess.check_output(
        [
            *ADB,
            "logcat",
            "-d",
            "-v",
            "epoch",
            "-v",
            "usec",
            "-b",
            "main",
            "-b",
            "system",
            "-b",
            "events",
            "-s",
            TAG,
            "nsh",
            "wm_on_paused_called",
            "wm_on_stop_called",
            "wm_on_resume_called",
            "wm_on_destroy_called",
            "wm_set_resumed_activity",
            "wm_finish_activity",
        ],
        text=True,
        timeout=10,
    )
    marks, limits = {}, []
    for line in raw.splitlines():
        if not re.match(r"^\s*\d+\.\d+", line):
            continue
        when = timestamp(line)
        if when < start:
            continue
        if f"{TAG}: case={case} " in line:
            name = line.rsplit(" ", 1)[-1]
            marks[name] = when
            print(
                f"N07_LAUNCHER_TOUCH case={case} event={name} epoch_us={when}",
                flush=True,
            )
        elif WARNING in line and line.split()[1] == p.pid:
            limits.append(when)
            print(
                f"N07_LAUNCHER_LIMIT case={case} epoch_us={when} pid={p.pid} budget_ms=2000",
                flush=True,
            )
        elif p.ACTIVITY in line and any(
            tag in line
            for tag in (
                "wm_on_paused_called",
                "wm_on_stop_called",
                "wm_on_resume_called",
                "wm_on_destroy_called",
                "wm_set_resumed_activity",
                "wm_finish_activity",
            )
        ):
            match = re.search(r"\b(wm_[a-z_]+)\s*:", line)
            if match:
                print(
                    f"N07_LIFECYCLE case={case} epoch_us={when} event={match[1]} "
                    f"activity={token} source_pid={line.split()[1]}",
                    flush=True,
                )
    assert len(limits) <= 1, limits
    return marks, limits[0] if limits else None


def safe_album(state):
    a = state["album"]
    assert (
        a["cover"] == 2
        and a["status"] == "review"
        and not a["confirmed"]
        and a["receipt"] is None
    )
    assert state["proof"]["calls"] == state["proof"]["confirms"] == 0
    assert "album.html" not in p.private("ls", "files/" + state["run"]).splitlines()
    return n.untouched(state)


def inspect_result(state, op):
    assert state["origin"] == "launcher" and state["pid"] == int(p.pid)
    assert not state["playing"] and not state["continued"]
    assert (
        state["phase"]
        == {"interrupt": "active", "mute": "muted", "stop": "stopped"}[op]
    )
    p.current_stage, p.current_op = "before", op
    p.audit(state)


def exercise(case, op, plan):
    print(
        f"N07_LAUNCHER_CASE case={case} op={op} pid={p.pid} manifest={MODE}", flush=True
    )
    token = foreground()
    ui = p.tree(p.app)
    n.tap(ui, "新建合成会话")
    before = n.wait_for(
        n.private_state,
        lambda s: s.get("op") == "new" and s.get("playing"),
        "new synthesis",
    )
    anchors = safe_album(before)
    n.tap(ui, "启动独立清单")
    n.wait_for(
        n.events, lambda rows: rows and rows[0]["case"] == case, "independent checklist"
    )
    n.tap(ui, "打开受控页")
    ui = p.tree(p.app)
    n.tap(ui, n.limited)
    running = n.wait_for(
        n.events,
        lambda rows: any(r["event"] == "pulse" for r in rows),
        "first JS pulse",
    )
    begin = n.row(running, "limit_begin")["data"]["js_epoch_ms"] * 1000
    try:
        activity = shortcut(case, op, plan)
        state = n.wait_for(
            n.private_state,
            lambda s: (
                s.get("origin") == "launcher"
                and s.get("op") == op
                and s["sequence"] > before["sequence"]
            ),
            "native launcher reply",
        )
        if token in activity:
            # The native reply can arrive before the SDK logs the interruption.
            n.wait_for(
                lambda: (
                    any(timestamp(line) >= begin for line in n.sdk_limits())
                    or any(
                        row["event"] in ("guest_close", "limit_returned")
                        for row in n.events()
                    )
                ),
                bool,
                "guest call end",
            )
    except (AssertionError, RuntimeError, subprocess.CalledProcessError):
        timeline(case, begin, token)
        for entry in n.events():
            print(
                "N07_LAUNCHER_EVENT " + json.dumps(entry, ensure_ascii=False),
                flush=True,
            )
        raise
    inspect_result(state, op)
    assert safe_album(state) == anchors
    after = n.wait_for(
        p.front,
        lambda line: p.launcher + "/" in line or COMPONENT in line,
        "system shortcut returned",
    )
    if COMPONENT in after:
        assert foreground() == token
    marks, cutoff = timeline(case, begin, token)
    rows = n.events()
    for entry in rows:
        print(
            "N07_LAUNCHER_EVENT "
            + json.dumps(entry, ensure_ascii=False, separators=(",", ":")),
            flush=True,
        )
    print(
        f"N07_BACKGROUND case={case} launcher_top=1 app_activity_retained={int(token in activity)} "
        f"activity={token} pid={p.pid}",
        flush=True,
    )

    if token not in activity or any(row["event"] == "guest_close" for row in rows):
        raise RuntimeError("AppActivity was discarded instead of backgrounded")

    assert cutoff and not any(row["event"] == "limit_returned" for row in rows)
    received, handling, result, finished = (
        n.row(rows, name)
        for name in (
            "launcher_received",
            "voice_processing",
            "voice_result",
            "launcher_finished",
        )
    )
    assert received["data"] == finished["data"] == {"op": op}
    assert handling["data"] == {"op": op, "origin": "launcher"}
    assert result["data"]["op"] == op
    if op == "interrupt":
        ack = [n.row(rows, "interrupt_receipt")]
        assert ack[0]["data"] == {"route": "playback", "capture": "continued"}
    else:
        ack = [row for row in rows if row["event"] == "voice_ack"]
        assert [row["data"] for row in ack] == [
            {"route": "playback", "settled": False},
            {"route": "capture", "settled": True},
        ]
    assert (
        marks["click_begin"]
        <= received["epoch_us"]
        <= handling["epoch_us"]
        <= ack[0]["epoch_us"]
    )
    assert ack[-1]["epoch_us"] <= result["epoch_us"] <= finished["epoch_us"]
    deadline = min(begin + 2_000_000, cutoff)
    click = (
        "inside"
        if min(marks["click_end"], received["epoch_us"]) < deadline
        else "after"
        if marks["click_begin"] >= cutoff
        else "straddled"
    )
    processing = (
        "inside"
        if result["epoch_us"] < deadline
        else "after"
        if handling["epoch_us"] >= cutoff
        else "straddled"
    )
    during = [
        row for row in rows if row["event"] == "checklist" and row["data"]["step"] == 2
    ]
    assert len(during) == 1 and begin <= during[0]["epoch_us"] <= cutoff
    assert all(entry["case"] == case and entry["pid"] == int(p.pid) for entry in rows)
    assert len([line for line in n.sdk_limits() if timestamp(line) >= begin]) == 1
    last_pulse = max(
        row["data"]["js_epoch_ms"] for row in rows if row["event"] == "pulse"
    )
    print(
        f"N07_LAUNCHER_TIMING case={case} op={op} pid={p.pid} begin={begin} cutoff={cutoff} "
        f"click={click} processing={processing} recv={received['epoch_us']} "
        f"process_begin={handling['epoch_us']} result={result['epoch_us']} "
        f"last_pulse_ms={last_pulse} checklist_2={during[0]['epoch_us']} budget_ms=2000",
        flush=True,
    )

    assert (foreground() if COMPONENT in after else show_activity()) == token
    ui = p.tree(p.app)
    assert n.limited in ui and n.alive in ui
    n.tap(ui, "查看会话")
    state = n.wait_for(
        n.private_state, lambda s: s["op"] == "show", "returned voice state"
    )
    assert (
        state["phase"]
        == {"interrupt": "active", "mute": "muted", "stop": "stopped"}[op]
    )
    assert not state["playing"] and not state["continued"]
    ui = p.tree(p.app)
    assert state["text"] in ui and safe_album(state) == anchors
    n.tap(ui, n.alive)
    n.wait_for(
        n.events, lambda rows: any(r["event"] == "alive" for r in rows), "resumed guest"
    )
    n.tap(ui, "继续清单")
    assert "独立清单 3/3" in p.tree(p.app)
    assert not any(r["event"] == "guest_close" for r in n.events())
    n.tap(ui, "退出受控页")
    n.wait_for(
        n.events,
        lambda rows: any(r["event"] == "guest_close" for r in rows),
        "explicit guest close",
    )
    for entry in n.events():
        if entry["event"] in ("alive", "guest_close") or (
            entry["event"] == "checklist" and entry["data"]["step"] == 3
        ):
            print(
                "N07_LAUNCHER_EVENT " + json.dumps(entry, ensure_ascii=False),
                flush=True,
            )
    returned = n.private_state()
    assert safe_album(returned) == anchors
    p.audit(returned)
    print(
        f"N07_LAUNCHER_RESUMED case={case} pid={p.pid} same_activity=1 task=3/3 "
        f"draft_unchanged=1 cover=2 album_sha256={anchors[-1]} exports=0",
        flush=True,
    )
    if op != "stop":
        # Out-of-window cleanup of the synthetic session before starting another.
        n.tap(p.tree(p.app), n.labels["stop"])
        n.wait_for(n.private_state, lambda s: s["phase"] == "stopped", "test cleanup")


assert MODE in ("launcher", "launcher-no-history")
assert p.shell("getprop", "ro.kernel.qemu") == "1"
locked = p.shell("dumpsys", "window", "policy")
assert "showing=false" in locked and "screenState=SCREEN_STATE_ON" in locked
p.shell("am", "start", "-W", "-n", COMPONENT)
p.pid = p.shell("pidof", p.app)
assert p.pid.isdecimal()
maps = p.private("cat", "/proc/" + p.pid + "/maps")
assert all(lib in maps for lib in ("libart.so", "libnsh.so"))
print(f"N07_LAUNCHER_HOST art=1 libnsh=1 pid={p.pid} mode={MODE}", flush=True)
plan = None
if MODE == "launcher":
    token = foreground()
    p.shell("input", "keyevent", "KEYCODE_HOME")
    n.wait_for(p.front, lambda line: p.launcher + "/" in line, "Launcher foreground")
    plan = pin_shortcuts()
    assert show_activity() == token
for case, op in enumerate(
    ("interrupt",) if MODE == "launcher-no-history" else ("interrupt", "mute", "stop"),
    1,
):
    exercise(case, op, plan)
print("N07_LAUNCHER_MEASURED_OK cases=3 same_process=1", flush=True)
