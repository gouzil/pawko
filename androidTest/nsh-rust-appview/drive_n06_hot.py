"""Drive one same-process N06 interruption on the isolated Android window."""

import json
import os

import drive_travel as travel
import window_driver as d


def swipe(x, y, move):
    assert d.foreground() and 0 < x + move < d.SCREEN[0]
    d.device("shell", "input", "swipe", str(x), str(y), str(x + move), str(y), "320")


def controls(label, event, caption):
    d.control(label)
    d.wait_for(event)
    return d.ui(caption)


def without_page(root):
    values = {value for node in root.iter("node") if node.get("package") == d.app
              for value in (node.get("text"), node.get("content-desc"))}
    assert not set(travel.titles.values()) & values
    assert not {f"{person} weight" for person in travel.people} & values


def main():
    mode = os.environ["NSH_N06_HOT"]
    assert mode in ("before-candidate", "before-current", "after-candidate", "after-current")
    assert d.app == "com.example.pawkosplitrusttravel" and d.real is None
    current = mode.endswith("-current")
    stopped = mode == "after-current"
    travel.same_install()
    d.wait_for("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY")
    row, = travel.receipts()
    assert row[:3] == (1, "open", 0)

    travel.system_text(row, "Total", "320")
    row, root, _ = travel.updates("hot-total-320", row, total=32000, fixed=0)
    swipe(*d.region(root, "成人A weight"), -62)
    row, root, changed = travel.updates("hot-base-drag", row, total=32000, fixed=0)
    assert len(changed) == 1 and row[3]["inputs"]["weights"][0] < 10
    before = row
    old_child = d.region(root, "儿童 weight")

    controls("预览新版", "N06_HOT_PREVIEW", "新版仅预览")
    d.control("保留下一更新")
    d.ui("等待在途更新")
    swipe(*d.region(root, "成人B weight"), -62)
    d.wait_for("N06_HOT_HELD")
    receipts = travel.receipts()
    assert receipts[-1] == row
    d.ui(travel.titles[1])

    pid = d.pid
    controls("吊销当前页" if current else "吊销候选", "N06_HOT_ACCEPTED", "吊销清单已核验")
    assert d.foreground() and d.pid == pid and travel.receipts() == receipts
    if stopped:
        d.wait_for("N06_HOT_FENCED")
        without_page(d.ui("分账页已停用"))
    else:
        d.ui(travel.titles[1], "Ready")
    print(f"N06_HOT_WINDOW mode={mode} pid={pid} original_gesture_held=1 stopped={int(stopped)} "
          f"writes_at_accept={row[2]}", flush=True)

    d.control("交付在途更新")
    d.wait_for(f"N06_HOT_DELIVER rejected={str(stopped).lower()}")
    if stopped:
        without_page(d.ui("分账页已停用"))
        swipe(*old_child, -62)
        without_page(d.ui("分账页已停用"))
        assert travel.receipts() == receipts
        print("N06_HOT_NEW_GESTURE old_coordinates=1 control_absent=1 new_receipts=0", flush=True)
    else:
        row, root, changed = travel.updates("hot-delayed-real-gesture", row, total=32000, fixed=0)
        assert len(changed) == 1
        assert row[3]["inputs"]["weights"][1] < before[3]["inputs"]["weights"][1]
        swipe(*d.region(root, "儿童 weight"), -62)
        row, _, changed = travel.updates("hot-new-drag", row, total=32000, fixed=0)
        assert len(changed) == 1 and row[2] == before[2] + 2
        assert row[3]["inputs"]["weights"][2] < before[3]["inputs"]["weights"][2]

    controls("复核运行结果", "N06_HOT_FINAL", "已核对回调与草稿")
    assert d.foreground() and d.pid == pid and travel.receipts()[-1] == row
    for line in d.events():
        if any(marker in line for marker in ("N06_HOT_", "N01_VERIFIED_BUNDLE", "N06_APPVIEW_LOAD")):
            print(line.split(" run=")[0].strip(), flush=True)

    if current:
        old = travel.restart()
        d.wait_for("N06_HOT_COLD")
        d.control("查看重开状态")
        without_page(d.ui("旧版已吊销，分账页保持停用，原草稿保留"))
        assert not travel.receipts() and not any("N06_APPVIEW_LOAD" in line for line in d.events())
        for line in d.events():
            if "N06_HOT_COLD" in line or "N06_BOTH_DENIED" in line:
                print(line.split(" run=")[0].strip(), flush=True)
        print(f"N06_HOT_COLD_WINDOW pid={old}->{d.pid} same_apk=1 starts=0 callbacks=0 "
              f"draft_writes={row[2]}", flush=True)
    else:
        travel.reopen("cached", 1, row)
        d.wait_for("N06_HOT_CANDIDATE_COLD")
        print("N06_HOT_CANDIDATE_COLD revocation_persisted=1 candidate_enabled=0", flush=True)

    print(f"N06_HOT_OK mode={mode} live_delta={row[2] - before[2]} same_install=1", flush=True)


def run_upgrade(row, mode, reopened):
    assert mode in ("after-upgrade-base", "after-upgrade-current")
    current = mode.endswith("-current")
    assert row[0] == 2 and row[3]["inputs"]["weights"] != [10, 10, 10]
    begin = row
    root = travel.view(row)
    old_child = d.region(root, "儿童 weight")
    before = travel.receipts()
    pid = d.pid
    if current:
        d.control("保留下一更新")
        d.ui("等待在途更新")
        swipe(*d.region(root, "成人B weight"), -62)
        d.wait_for("N06_HOT_HELD")
        assert travel.receipts() == before
        d.ui(travel.titles[2])

    controls("吊销当前新版" if current else "吊销首版", "N06_HOT_ACCEPTED", "吊销清单已核验")
    assert d.foreground() and d.pid == pid and travel.receipts() == before
    if current:
        d.wait_for("N06_HOT_FENCED")
        without_page(d.ui("分账页已停用"))
        d.control("交付在途更新")
        d.wait_for("N06_HOT_DELIVER rejected=true")
        without_page(d.ui("分账页已停用"))
        swipe(*old_child, -62)
        without_page(d.ui("分账页已停用"))
        assert travel.receipts() == before
        print("N06_UPGRADE_NEW_GESTURE build=2 control_absent=1 new_receipts=0", flush=True)
    else:
        root = travel.view(row)
        swipe(*d.region(root, "成人A weight"), -62)
        row, _, changed = travel.updates("upgrade-hot-new-drag", row, total=30000, fixed=0)
        assert len(changed) == 1 and row[2] == begin[2] + 1 and row[0] == 2

    controls("复核运行结果", "N06_HOT_FINAL", "已核对回调与草稿")
    assert d.foreground() and d.pid == pid and travel.receipts()[-1] == row
    events = d.events()
    for line in events:
        if "N06_HOT_" in line:
            print(line.split(" run=")[0].strip(), flush=True)

    if current:
        old = travel.restart()
        d.wait_for("N06_UPGRADE_COLD_STOPPED")
        d.control("查看重开状态")
        without_page(d.ui("分账页已停用，原草稿保留"))
        assert not travel.receipts() and not any("N01_PROTECTED_APPVIEW_LOAD" in line for line in d.events())
        for line in d.events():
            if "N06_UPGRADE_" in line:
                print(line.split(" run=")[0].strip(), flush=True)
        print(f"N06_UPGRADE_COLD_WINDOW pid={old}->{d.pid} same_apk=1 starts=0 callbacks=0 "
              f"draft_writes={row[2]}", flush=True)
    else:
        snapshot, = (line.split(" snapshot=")[1].split(" run=")[0]
                     for line in events if "N06_HOT_FINAL " in line)
        reopened(2, row)
        d.wait_for("N06_UPGRADE_COLD_OLD_REVOKED")
        for line in d.events():
            if "N06_UPGRADE_COLD_OLD_REVOKED" in line:
                assert json.loads(line.split(" snapshot=")[1].split(" run=")[0]) == json.loads(snapshot)
                print(line.split(" run=")[0].strip(), flush=True)

    print(f"N06_UPGRADE_WINDOW_OK mode={mode} pid={pid}->{d.pid} same_install=1 "
          f"live_delta={row[2]-begin[2]}", flush=True)


if __name__ == "__main__":
    main()
