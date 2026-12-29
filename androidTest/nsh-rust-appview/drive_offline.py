"""One isolated install, with process death between each offline queue boundary."""
import struct
import subprocess
import window_driver as d

assert d.mode in ("offline", "equal")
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
    if d.mode == "equal":
        rows = [line.split(" run=")[0] for line in d.events() if "N08_MODEL_OPEN" in line]
        assert len(rows) == 1
        print(rows[0], flush=True)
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
last_v1 = d.ui(title, *queued)
control("RESUME", "N08_MOCK_HANDOFF")
control("APPROVE", "N08_APPROVED")
restart("enabled")
page = d.ui(title, *queued)
assert caption_pixels(page, title) == local
print("N08_VISIBLE_HOST_TITLE_PIXELS_PERSISTED", flush=True)
if d.mode == "equal":

    def graphs(root):
        sizes = []
        for person in ("成人A", "成人B", "儿童"):
            left, _, right, _ = d.bounds(root, person + " graph")
            sizes.append(right-left)
        return sizes

    initial = d.region(page, "Equal weights")
    assert not any("Equal weights" in str(n.attrib) for n in pending.iter("node"))
    print("N08_V1_LAST_AND_V2_OPEN_WIDTHS", graphs(last_v1), graphs(page), flush=True)
    assert graphs(last_v1) == graphs(page)
    assert graphs(page)[0] < graphs(page)[1] == graphs(page)[2]
    assert all(d.region(page, person + " weight")[1] > initial[1] for person in ("成人A", "成人B", "儿童"))
    assert not any("Quick adjust" in str(node.attrib) for node in page.iter("node"))
    assert d.device("shell", "pidof", d.app) == d.pid
    assert any("topResumedActivity=" in row and d.app + "/" in row
               for row in d.device("shell", "dumpsys", "activity", "activities").splitlines())
    x, y = initial
    d.device("shell", "input", "swipe", str(x), str(y), "430", str(y), "380")
    d.wait_for("weights=[6,6,6] amounts=[10000,10000,10000]")
    values = (title, inner, "成人A 100.00", "成人B 100.00", "儿童 100.00", "Total 300.00")
    final = d.ui(*values)
    assert max(graphs(final)) - min(graphs(final)) <= 1 and graphs(final)[0] > graphs(page)[0]
    print("N08_GRAPH_WIDTHS", graphs(page), "to", graphs(final), flush=True)
    assert d.region(final, "Equal weights")[0] > x
    for label in ("成人A weight", "成人B weight", "儿童 weight"):
        assert d.region(final, label)[0] == d.region(final, "Equal weights")[0]
    rows = [r.split(" run=")[0] for r in d.events() if "SYNTHETIC_UPDATE_READBACK" in r]
    assert rows and "weights=[6,6,6] amounts=[10000,10000,10000]" in rows[-1]
    assert all("amounts=[10000,10000,10000]" in row for row in rows)
    print("N08_MODEL_ONE_SWIPE_CALLBACKS",len(rows), flush=True)
    for row in rows:
        print(row, flush=True)
    restart("equal-reopened")
    reopened = d.ui(*values)
    assert caption_pixels(reopened, title) == local
    assert graphs(reopened) == graphs(final)
    for label in ("Equal weights", "成人A weight", "成人B weight", "儿童 weight"):
        assert d.region(reopened, label) == d.region(final, label)
    print("N08_EQUAL_MODEL_ORIGINAL_SIGNED_TOTAL_30000_REOPEN_OK")
else:
    change(page, "Quick adjust", 430, 1, "[6,10,10]")
    d.ui(title, *saved)
    print("N08_WINDOW_CACHED_RENAME_QUEUE_RESUME_ONCE_OK")
