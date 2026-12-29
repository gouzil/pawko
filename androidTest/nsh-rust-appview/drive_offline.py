"""One isolated install, with process death between each offline queue boundary."""
import struct
import subprocess
import window_driver as d

assert d.mode == "offline"
title = "家庭旅行本地标题"
inner = "旅行分账"
saved = ("成人A 69.23", "成人B 115.39", "儿童 115.38")
changed = ("成人A 50.00", "成人B 125.00", "儿童 125.00")
queued = ("成人A 39.13", "成人B 130.44", "儿童 130.43")


def caption_pixels(root, text):
    # Only compare the synthetic host caption, in memory, on the dedicated AVD.
    left, top, right, bottom = d.bounds(root, text)
    assert bottom < 450 and d.device("shell", "pidof", d.app) == d.pid
    assert any("topResumedActivity=" in row and d.app + "/" in row
               for row in d.device("shell", "dumpsys", "activity", "activities").splitlines())
    raw = subprocess.check_output([*d.direct, "exec-out", "screencap"], timeout=15)
    w, h, fmt, _ = struct.unpack_from("<4I", raw)
    assert (w, h) == (1080, 1920) and fmt in (1, 2) and len(raw) == 16 + w*h*4
    ink = set()
    for row in range(top, bottom):
        line = raw[16 + (w*row+left)*4:16 + (w*row+right)*4]
        for x in range(0, len(line), 4):
            if max(line[x:x+3]) < 150:
                ink.add((x // 4, row-top))
    assert len(ink) > 80
    return ink


def restart(stage):
    old = d.pid
    assert d.device("shell", "pidof", d.app) == old
    d.device("shell", "am", "force-stop", d.app)
    d.device("shell", "am", "start", "-W", "-n", d.app + "/com.longbridge.nsh.AppActivity")
    d.pid = d.device("shell", "pidof", d.app)
    assert d.pid.isdigit() and d.pid != old
    d.wait_for("N08_CACHE stage=" + stage)
    d.wait_for("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY")
    assert not any("SYNTHETIC_UPDATE_READBACK" in line for line in d.events())
    print("N08_PROCESS_REOPEN", stage, "no_replay", flush=True)


def control(name, marker):
    d.control(name)
    d.wait_for(marker)
    print(marker, flush=True)


def change(root, label, x, update, expected):
    _, y = d.region(root, label)
    d.tap(x, y)
    d.wait_for("count=" + str(update) + " weights=" + expected)
    assert sum("SYNTHETIC_UPDATE_READBACK" in row for row in d.events()) == update
    print("N08_SLIDER", label, expected, flush=True)


d.wait_for("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY")
change(d.ui("RENAME", "成人A 100.00"), "成人A weight", 430, 1, "[6,10,10]")
d.ui("Synthetic", *saved)
restart("cached")
before = d.ui("Synthetic", inner, *saved)
original = caption_pixels(before, "Synthetic")
control("RENAME", "N08_RENAMED")
after = d.ui(title, inner, *saved)
local = caption_pixels(after, title)
assert local != original
assert d.region(before, "成人A weight") == d.region(after, "成人A weight")
change(after, "成人A weight", 280, 1, "[4,10,10]")
d.ui(title, inner, *changed)
control("QUEUE", "N08_PENDING")
restart("pending")
pending = d.ui(title, inner, *changed)
assert caption_pixels(pending, title) == local
change(pending, "成人A weight", 200, 1, "[3,10,10]")
d.ui(title, *queued)
control("RESUME", "N08_MOCK_HANDOFF")
control("APPROVE", "N08_APPROVED")
restart("enabled")
page = d.ui(title, *queued)
assert caption_pixels(page, title) == local
print("N08_VISIBLE_HOST_TITLE_PIXELS_PERSISTED", flush=True)
change(page, "Quick adjust", 430, 1, "[6,10,10]")
d.ui(title, *saved)
print("N08_WINDOW_CACHED_RENAME_QUEUE_RESUME_ONCE_OK")
