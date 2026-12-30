"""System touches and current process receipts for the protected travel installation."""

import time

import drive_travel as travel
import window_driver as d

assert d.app == "com.example.pawkosplitrustfirst" and d.real is None
travel.same_install()


def control(label, marker, notice):
    begun = time.monotonic()
    d.control(label)
    d.wait_for(marker)
    d.ui(notice)
    for line in d.events():
        if marker in line or (label in ("批准首版", "批准改版") and "N01_DECISION " in line):
            print(line.split(" run=")[0].strip(), flush=True)
    print(f"N01_ANDROID_TIME action={marker} ui_checked_ms={round((time.monotonic()-begun)*1000)}", flush=True)


def no_page(stage):
    root = d.ui()
    texts = {node.get("text") for node in root.iter("node") if node.get("package") == d.app}
    assert not set(travel.titles.values()) & texts and not travel.receipts()
    assert not any("N01_PROTECTED_APPVIEW_LOAD" in event for event in d.events())
    print(f"N01_FIRST_NO_LOAD stage={stage} pid={d.pid} inner_page=0 receipts=0", flush=True)


def opened(build, before=None):
    begun = time.monotonic()
    old = travel.restart()
    d.wait_for(f"N01_PROTECTED_OPEN build={build}")
    d.wait_for("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY")
    row, = travel.receipts()
    assert (row[0], row[1]) == (build, "open")
    if before:
        assert row[2:] == before[2:]
    else:
        assert row[2] == 0 and row[3]["amounts"] == [10000, 10000, 10000]
        assert row[3]["inputs"]["total"] == 30000 and row[3]["inputs"]["fixed"] == 0
    root = travel.view(row)
    assert travel.receipts() == [row]
    for line in d.events():
        if any(marker in line for marker in ("N01_PROTECTED_OPEN", "N01_VERIFIED_BUNDLE",
                                             "N01_DRAFT", "N01_PROTECTED_APPVIEW_LOAD")):
            print(line.split(" run=")[0].strip(), flush=True)
    print(f"N01_FIRST_REOPEN build={build} pid={old}->{d.pid} same_apk=1 only_open=1 "
          f"draft_writes={row[2]} value={row[3]}", flush=True)
    print(f"N01_ANDROID_TIME action=cold_open build={build} "
          f"healthy_ui_checked_ms={round((time.monotonic()-begun)*1000)}", flush=True)
    return row, root


d.ui("对话首发 · 测试安装")
no_page("initial")
control("初始化测试信任", "N01_FIRST_INIT", "信任已初始化 · 零已安装版本")
control("领取对话构建", "N01_FIRST_CLAIM", "已关联构建 · 缺本机批准")
no_page("not_approved")
control("批准首版", "N01_FIRST_AWAIT_CONFIRM", "手机已模拟批准 · 尚未确认")
no_page("not_confirmed")
control("确认并启用首版", "N01_FIRST_CONFIRMED", "首版已确认并启用一次")
no_page("enabled_before_open")
row, _ = opened(1)
for label, digits, total, fixed in (
    ("Total", "275", 27500, 0), ("Total", "300", 30000, 0),
    ("车费", "1", 30000, 100), ("车费", "0", 30000, 0),
):
    travel.system_text(row, label, digits)
    row, _, _ = travel.updates(f"type-{label}-{digits}", row, total=total, fixed=fixed,
                               weights=[10, 10, 10])

row, _ = opened(1, row)
control("批准改版", "N01_PROTECTED_REVISION", "改版已模拟批准 · 未启用")
assert travel.receipts() == [row]
control("启用改版", "N01_PROTECTED_ENABLED", "新版已启用一次")
row, root = opened(2, row)
d.tap(*d.region(root, travel.apply, attribute="content-desc"))
row, root, _ = travel.updates("apply", row, total=30000, fixed=0, weights=[10, 10, 5],
                              amounts=[12000, 12000, 6000])
x, y = d.region(root, "儿童 weight")
assert d.foreground() and x + 135 < d.SCREEN[0]
d.device("shell", "input", "swipe", str(x), str(y), str(x + 135), str(y), "340")
row, _, changes = travel.updates("child-swipe", row, total=30000, fixed=0)
assert all(receipt[3]["inputs"]["weights"][:2] == [10, 10] for receipt in changes)
assert row[3]["inputs"]["weights"][2] > 5
opened(2, row)
print("N01_PROTECTED_ANDROID_OK builds=2 activations=2 same_install=1", flush=True)
