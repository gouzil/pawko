"""System taps on the signed slider and the isolated runner's lifecycle controls."""
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

serial, app, remote, pid, run, mode = sys.argv[1:]
direct = ["adb", "-s", serial]

real = os.environ.get("PAWKO_REAL_DEVICE")
if real is not None:
    allowed = (real, real + "._adb-tls-connect._tcp")
    physical_apps = {
        "offline": (
            "com.example.pawkorealoffline",
            "com.example.pawkosplitrustoffline",
        ),
        "equal": (
            "com.example.pawkosplitrustequal",
            "com.example.pawkosplitrustequalfresh",
        ),
        "upgrade": ("com.example.pawkosplitrustinflight",),
        "upgrade-revoke": ("com.example.pawkosplitrustinflight",),
    }
    if (
        real != "adb-a8012cb-mG27u7"
        or serial not in allowed
        or mode not in physical_apps
        or app not in physical_apps[mode]
    ):
        raise RuntimeError("pinned physical device and isolated package required")
    SCREEN = (1080, 2400)
else:
    target = {"upgrade": "inflight", "upgrade-revoke": "inflight", "offline": "offline", "equal": "equal", "travel": "travel"}[mode]
    packages = {"com.example.pawkosplitrust" + target}
    if mode == "travel" and os.environ.get("NSH_N01_FIRST") == "1":
        packages = {"com.example.pawkosplitrustfirst"}
    if mode == "travel" and os.environ.get("NSH_N03_PROBE") == "1":
        packages = {"com.example.pawkosplitrustn03a", "com.example.pawkosplitrustn03b"}
    if mode == "equal":
        packages.add("com.example.pawkosplitrustequalfresh")
    if serial != "emulator-5598" or app not in packages:
        raise RuntimeError("isolated test package and serial required")
    SCREEN = (1080, 1920)
if not re.fullmatch(r"/data/local/tmp/pawko-split-window-[a-zA-Z0-9]{8}", remote):
    raise RuntimeError("invalid fixture directory")
if not re.fullmatch(r"[0-9a-fA-F]{32}", run) or not pid.isdigit():
    raise RuntimeError("invalid test process or run")
if sys.flags.optimize:
    raise RuntimeError("test assertions required")


def device(*args):
    return subprocess.check_output([*direct, *args], text=True, timeout=15).strip()


if real is None and device("emu", "avd", "name").splitlines()[0] != "pawko_nsh_test":
    raise RuntimeError("isolated emulator required")


def events():
    lines = device("logcat", "-d", "--pid", pid).splitlines()
    rows = [line.split("probe", 1)[-1] for line in lines if line.endswith(f"run={run}")]
    assert all("CROSS_UNEXPECTED" not in row for row in rows)
    if any("native component panicked" in line for line in lines):
        panic = [line for line in lines if "panic" in line.lower() or "nsh" in line.lower()]
        print("PANIC_DETAIL " + " | ".join(panic[-20:]), file=sys.stderr, flush=True)
        raise RuntimeError("native component failed during lifecycle step")
    return rows


def wait_for(marker):
    for _ in range(30):
        rows = events()
        if any(marker in row for row in rows):
            return
        time.sleep(0.25)
    raise RuntimeError(f"missing current process event {marker}, observed={rows}")


def keyguard_clear():
    raw = subprocess.check_output([*direct, "shell", "dumpsys", "window", "policy"], text=True, timeout=15)
    return "showing=false" in raw and "screenState=SCREEN_STATE_ON" in raw


def foreground():
    ready = device("shell", "pidof", app) == pid and any(
        "topResumedActivity=" in line and app + "/" in line
        for line in device("shell", "dumpsys", "activity", "activities").splitlines())
    if not ready:
        return False
    return keyguard_clear()


def ui(*values):
    for _ in range(5):
        assert foreground()
        try:
            device("shell", "uiautomator", "dump", remote + "/ui.xml")
        except subprocess.CalledProcessError as error:
            if error.returncode != 255:
                raise
            # Retry the observation only, and never read the prior XML on failure.
            print("SIGNED_UI_DUMP_REOBSERVE status=255", flush=True)
            continue
        root = ET.fromstring(device("shell", "cat", remote + "/ui.xml"))
        texts = {node.get("text") for node in root.iter("node") if node.get("package") == app}
        if all(value in texts for value in values):
            return root
        time.sleep(0.25)
    raise RuntimeError(f"expected synthetic controls absent: {values}")


def bounds(root, label, *, attribute=None):
    matches = [node for node in root.iter("node") if node.get("package") == app
               and label in ((node.get(attribute),) if attribute
                             else (node.get("text"), node.get("content-desc")))]
    assert len(matches) == 1, label
    x, y, right, bottom = map(int, re.findall(r"\d+", matches[0].get("bounds")))
    assert 0 <= x < right <= SCREEN[0] and 0 <= y < bottom <= SCREEN[1]
    return x, y, right, bottom


def region(root, label, *, attribute=None):
    x, y, right, bottom = bounds(root, label, attribute=attribute)
    return (x + right) // 2, (y + bottom) // 2


def tap(x, y):
    assert foreground()
    device("shell", "input", "tap", str(x), str(y))


def control(label):
    root = ui(label)
    x, y = region(root, label)
    assert y < 450
    tap(x, y)


def slider(root, label, x):
    _, y = region(root, label + " weight")
    tap(x, y)
