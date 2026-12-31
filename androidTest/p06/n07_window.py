"""System touches in the P06 APK, using the guest pulse as a readiness barrier."""
import hashlib
import json
import re
import subprocess
import time

import window as p

normal = "正常有限任务"
limited = "触发运行限额"
alive = "检查受控页"
labels = {"interrupt": "打断播报", "mute": "静音", "stop": "停止语音"}


def tap(tree, label):
    assert p.app + "/" + p.ACTIVITY in p.front()
    x, y, right, bottom = map(int, re.findall(r"\d+", tree[label]))
    assert 0 <= x < right <= 1080 and 0 <= y < bottom <= 1920
    p.shell("input", "tap", str((x + right) // 2), str((y + bottom) // 2))


def private_state():
    value = p.private("sh", "-c", "'if [ -f files/state ]; then cat files/state; fi'")
    return json.loads(value) if value else {}


def events():
    value = p.private("sh", "-c", "'if [ -f files/n07-trace ]; then cat files/n07-trace; fi'")
    return [json.loads(line) for line in value.splitlines()]


def wait_for(read, ready, description):
    until = time.monotonic() + 8
    while time.monotonic() < until:
        observed = read()
        if ready(observed):
            return observed
        time.sleep(.05)
    raise RuntimeError(f"{description}: {observed}")


def sdk_limits():
    raw = subprocess.check_output(
        ["adb", "-s", p.serial, "logcat", "-d", "--pid", p.pid, "-v", "epoch"],
        text=True, timeout=12,
    )
    # Count the engine exception once. Android's view reports the same error again.
    message = "js: uncaught exception: the script was interrupted: a call into JS exceeded its budget of 2000 ms"
    return [line for line in raw.splitlines() if message in line]


def untouched(state):
    data = p.private("cat", "files/" + state["run"] + "/task")
    return (state["draft"], state["album"], state["proof"]["calls"],
            hashlib.sha256(data.encode()).hexdigest())


def row(rows, event):
    match = [entry for entry in rows if entry["event"] == event]
    assert len(match) == 1, (event, match)
    return match[0]


def exercise(number, limit, op):
    mode = "limit" if limit else "normal"
    print(f"N07_CASE case={number} mode={mode} op={op} pid={p.pid}", flush=True)
    ui = p.tree(p.app)
    tap(ui, "新建合成会话")
    before = wait_for(private_state,
                      lambda s: s.get("phase") == "active" and s["playing"] and s["op"] == "new",
                      "new active synthesis")
    assert before["draft"] == "相册先换到" and before["proof"]["calls"] == 0
    anchors = untouched(before)
    tap(ui, "启动独立清单")
    wait_for(events, lambda rows: rows and rows[0]["case"] == number, "independent checklist")
    tap(ui, "打开受控页")
    ui = p.tree(p.app)
    assert all(name in ui for name in (normal, limited, alive, labels[op]))
    previous = len(sdk_limits())
    tap(ui, limited if limit else normal)
    wait_for(events, lambda rows: any(r["event"] == "pulse" for r in rows), "first JS pulse")

    # The system touch is delivered to the outer NSH view, while the guest
    # AppView is still executing. Verify overlap below using later pulses.
    tap(ui, labels[op])
    current = wait_for(private_state,
                       lambda s: s["sequence"] > before["sequence"] and s["op"] == op,
                       "voice result")
    assert current["origin"] == "page" and current["pid"] == int(p.pid)
    assert not current["playing"]
    assert current["phase"] == {"interrupt": "active", "mute": "muted", "stop": "stopped"}[op]
    assert untouched(current) == anchors
    initial_rows = events()
    print("N07_TOUCH_PREVIEW " + json.dumps(initial_rows, ensure_ascii=False), flush=True)
    if limit:
        errors = wait_for(sdk_limits, lambda value: len(value) == previous + 1, "NSH SDK call budget")
        print("N07_SDK_LIMIT", errors[-1], flush=True)
    else:
        wait_for(events, lambda rows: any(r["event"] == "normal_returned" for r in rows),
                 "normal guest return")
        assert len(sdk_limits()) == previous

    ui = p.tree(p.app)
    assert current["text"] in ui
    print("N07_VOICE_UI", current["text"].splitlines()[0], flush=True)
    tap(ui, alive)
    wait_for(events, lambda rows: any(r["event"] == "alive" for r in rows), "fresh guest callback")
    tap(ui, "继续清单")
    assert "独立清单 3/3" in p.tree(p.app)
    tap(ui, "退出受控页")
    wait_for(events, lambda rows: any(r["event"] == "guest_close" for r in rows), "guest dropped")
    closed = p.tree(p.app)
    assert all(name not in closed for name in (normal, limited, alive))
    assert untouched(private_state()) == anchors

    rows = events()
    for entry in rows:
        print("N07_EVENT " + json.dumps(entry, ensure_ascii=False, separators=(",", ":")), flush=True)
    assert all(entry["case"] == number for entry in rows)
    opened = row(rows, "guest_open")
    assert opened["data"]["call_budget_ms"] == 2000
    begin = row(rows, mode + "_begin")["us"]
    pulses = [entry["us"] for entry in rows if entry["event"] == "pulse"]
    issued, finished = (row(rows, name) for name in ("voice_request", "voice_result"))
    assert issued["data"] == {"op": op, "origin": "page"} and finished["data"]["op"] == op
    checklist = [entry for entry in rows if entry["event"] == "checklist"]
    assert len(checklist) == 3
    assert [entry["data"]["step"] for entry in checklist] == [1, 2, 3]
    assert len({entry["data"]["id"] for entry in checklist}) == 1
    assert checklist[2]["data"]["done"]
    assert checklist[0]["us"] < begin <= pulses[0] < issued["us"] <= finished["us"] < pulses[-1]
    assert pulses[0] <= checklist[1]["us"] < pulses[-1]
    assert pulses[-1] < row(rows, "alive")["us"] < checklist[2]["us"] <= row(rows, "guest_close")["us"]
    if limit:
        sec, fraction = errors[-1].split()[0].split(".")
        cutoff = int(sec) * 1000 + int((fraction + "000")[:3])
        final_pulse = [entry for entry in rows if entry["event"] == "pulse"][-1]
        assert final_pulse["epoch_ms"] <= cutoff <= row(rows, "alive")["epoch_ms"]
        assert not any(entry["event"] == "limit_returned" for entry in rows)
    else:
        assert pulses[-1] <= row(rows, "normal_returned")["us"] < row(rows, "alive")["us"]
    if op == "interrupt":
        receipt = row(rows, "interrupt_receipt")
        assert receipt["data"] == {"route": "playback", "capture": "continued"}
        assert issued["us"] <= receipt["us"] <= finished["us"]
        assert not any(entry["event"] == "voice_ack" for entry in rows)
    else:
        acks = [entry for entry in rows if entry["event"] == "voice_ack"]
        assert [a["data"] for a in acks] == [
            {"route": "playback", "settled": False},
            {"route": "capture", "settled": True},
        ]
        assert issued["us"] <= acks[0]["us"] <= acks[1]["us"] <= finished["us"]
    print(f"N07_OVERLAP case={number} span_us={pulses[-1]-pulses[0]} "
          f"task=3/3 draft_album_sha256={anchors[-1]} draft_unchanged=1 exports=0", flush=True)

    if op != "stop":
        tap(p.tree(p.app), labels["stop"])
        wait_for(private_state, lambda s: s["phase"] == "stopped", "explicit synthetic cleanup")


def main():
    assert p.shell("getprop", "ro.kernel.qemu") == "1"
    lock = p.shell("dumpsys", "window", "policy")
    assert "showing=false" in lock and "screenState=SCREEN_STATE_ON" in lock
    p.shell("am", "start", "-W", "-n", p.app + "/" + p.ACTIVITY)
    p.pid = p.shell("pidof", p.app)
    assert p.pid.isdecimal()
    maps = p.private("cat", "/proc/" + p.pid + "/maps")
    assert all(lib in maps for lib in ("libart.so", "libnsh.so"))
    print("N07_HOST art=1 libnsh=1 same_process_expected=1 pid=" + p.pid, flush=True)
    for i, (limit, op) in enumerate(((False, "mute"), (True, "interrupt"), (True, "mute"), (True, "stop")), 1):
        exercise(i, limit, op)
    print("N07_ANDROID_APPVIEW_OVERLAP_OK", flush=True)


if __name__ == "__main__":
    main()
