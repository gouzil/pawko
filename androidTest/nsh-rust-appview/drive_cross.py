"""System taps on the signed slider and the isolated runner's lifecycle controls."""
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

serial, app, remote, pid, run, mode = sys.argv[1:]
direct = ["adb", "-s", serial]


if serial != "emulator-5598" or app != "com.example.pawkosplitrustinflight":
    raise RuntimeError("isolated test package and serial required")
if not re.fullmatch(r"/data/local/tmp/pawko-split-window-[a-zA-Z0-9]{8}", remote):
    raise RuntimeError("invalid fixture directory")
if not re.fullmatch(r"[0-9a-fA-F]{32}", run) or not pid.isdigit():
    raise RuntimeError("invalid test process or run")
if sys.flags.optimize:
    raise RuntimeError("test assertions required")


def device(*args):
    return subprocess.check_output([*direct, *args], text=True, timeout=15).strip()


if device("emu", "avd", "name").splitlines()[0] != "pawko_nsh_test":
    raise RuntimeError("isolated emulator required")


def events():
    lines = device("logcat", "-d", "--pid", pid).splitlines()
    rows = [line.split("probe", 1)[-1] for line in lines if line.endswith(f"run={run}")]
    assert all("CROSS_UNEXPECTED" not in row for row in rows)
    if any("native component panicked" in line for line in lines):
        raise RuntimeError("native component failed during lifecycle step")
    return rows


def wait_for(marker):
    for _ in range(30):
        rows = events()
        if any(marker in row for row in rows):
            return
        time.sleep(0.25)
    raise RuntimeError(f"missing current process event {marker}")


def ui(*values):
    for _ in range(5):
        device("shell", "uiautomator", "dump", remote + "/ui.xml")
        root = ET.fromstring(device("shell", "cat", remote + "/ui.xml"))
        texts = {node.get("text") for node in root.iter("node") if node.get("package") == app}
        if all(value in texts for value in values):
            return root
        time.sleep(0.25)
    raise RuntimeError(f"expected synthetic controls absent: {values}")


def region(root, label):
    matches = [node for node in root.iter("node") if node.get("package") == app
               and label in (node.get("text"), node.get("content-desc"))]
    assert len(matches) == 1, label
    x, y, right, bottom = map(int, re.findall(r"\d+", matches[0].get("bounds")))
    assert 0 <= x < right <= 1080 and 0 <= y < bottom <= 1920
    return (x + right) // 2, (y + bottom) // 2


def tap(x, y):
    assert device("shell", "pidof", app) == pid
    assert any("topResumedActivity=" in line and app + "/" in line
               for line in device("shell", "dumpsys", "activity", "activities").splitlines())
    device("shell", "input", "tap", str(x), str(y))


def control(label):
    root = ui(label)
    x, y = region(root, label)
    assert y < 450
    tap(x, y)


def slider(root, label, x):
    _, y = region(root, label + " weight")
    tap(x, y)


saved = ("成人A 69.23", "成人B 115.39", "儿童 115.38")
wait_for("CROSS_HEALTHY build=1")
slider(ui("COMMIT", "成人A 100.00"), "成人A", 430)
wait_for("count=1 weights=[6,10,10] amounts=[6923,11539,11538]")
before = ui("COMMIT", *saved)
slider(before, "成人A", 200)
wait_for("CROSS_1_REAL_UPDATE_HELD")
pending = ui("COMMIT", *saved)
assert region(pending, "成人A weight")[0] < region(before, "成人A weight")[0]
slider(pending, "成人B", 500)
buffered = ui("COMMIT", *saved)
assert region(buffered, "成人B weight")[0] < region(pending, "成人B weight")[0]
print("OLD_PAGE_PENDING_SECOND_THUMB_MOVED", flush=True)
control("COMMIT")
wait_for("CROSS_2_V2_COMMITTED_OLD_CALL_PENDING mode=" + mode)
still_pending = ui("RELEASE", *saved)
assert "Update denied" not in [node.get("text") for node in still_pending.iter("node")]
control("RELEASE")
wait_for("CROSS_4_DUPLICATE_OLD_LEASE_DENIED_V2_ATTEMPTS_ZERO")
rejected = ui("CLOSE", "Update denied", *saved)
for person in ("成人A", "成人B"):
    assert region(rejected, person + " weight") == region(before, person + " weight")
control("CLOSE")
wait_for("CROSS_5_OLD_COMPONENT_DESTROYED_NO_REPLAY")
assert not any(node.get("text") in saved for node in ui("MOUNT").iter("node"))
control("MOUNT")
wait_for("CROSS_HEALTHY build=2")
new = ui("DONE", "Ready", *saved)
slider(new, "成人A", 280)
wait_for("CROSS_8_V2_UPDATED_ONCE_READBACK")
ui("DONE", "成人A 50.00", "成人B 125.00", "儿童 125.00")
rows = events()
expected = ["CROSS_HEALTHY build=1", "CROSS_1_", "CROSS_2_", "CROSS_3_", "CROSS_4_",
            "CROSS_5_", "CROSS_6_", "CROSS_HEALTHY build=2", "CROSS_8_"]
positions = []
for marker in expected:
    hits = [idx for idx, row in enumerate(rows) if marker in row]
    assert len(hits) == 1, marker
    positions.extend(hits)
assert positions == sorted(positions)
reason = "stale or denied" if mode == "upgrade-revoke" else "view version changed"
assert f"reason={reason} late_writes=0" in rows[positions[3]]
assert sum("count=1 weights=[4,10,10] amounts=[5000,12500,12500]" in row
           for row in rows[positions[-2]:positions[-1]]) == 1
opens = [idx for idx, row in enumerate(rows) if "CROSS_7_V2_OPEN_INHERITED" in row]
assert len(opens) == 1 and positions[6] < opens[0] < positions[-1]
assert sum("SYNTHETIC_UPDATE_READBACK" in row for row in rows) == 2
assert sum("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY" in row for row in rows) == 2
for row in rows:
    if "CROSS_" in row or "SYNTHETIC_UPDATE_READBACK" in row:
        print(row.split(" run=")[0])
print("INFLIGHT_SAME_PROCESS_SIGNED_UPGRADE_OK", mode)
