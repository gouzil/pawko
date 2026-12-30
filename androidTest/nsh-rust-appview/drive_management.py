"""Protected v2, trusted Android controls, real HostCall and durable lifecycle."""

import json
import re

import drive_travel as travel
import window_driver as d
from drive_n06_hot import controls, swipe, without_page

PRESERVED = "保留已安装版本 2 · 草稿和本地标题已保留"
DISABLED = "应用已停用 · " + PRESERVED
ENABLED = "打开应用须按现有规则授权 · " + PRESERVED
IMPACT = "停用将停止该应用的分账调用，保留本机草稿和安装版本"


def evidence(stage, generation, disabled, grants):
    marker = f"P09_LIFECYCLE stage={stage} "
    d.wait_for(marker)
    (event,) = (
        line.split(marker, 1)[1].split(" run=")[0]
        for line in d.events()
        if marker in line
    )
    fields, snapshot = event.split(" snapshot=", 1)
    actual = dict(re.findall(r"(\w+)=(\w+)", fields))
    assert actual == {
        "pid": d.pid,
        "generation": str(generation),
        "disabled": str(disabled).lower(),
        "business_grants": str(grants),
    }
    print(marker + event, flush=True)
    return json.loads(snapshot)


def print_events(*markers):
    for line in d.events():
        if any(marker in line for marker in markers):
            print(line.strip().split(" run=")[0], flush=True)


def no_start(caption=None):
    without_page(d.ui(caption) if caption else d.ui())
    assert not travel.receipts()
    assert not any("N01_PROTECTED_APPVIEW_LOAD" in line for line in d.events())


def restart_paused(stage, generation, disabled, before):
    old = travel.restart()
    assert evidence(stage, generation, disabled, 0) == before
    no_start()
    print(
        f"P09_LIFECYCLE_RESTART stage={stage} pid={old}->{d.pid} force_stop_old_absent=1 "
        "same_install=1 launches=0 callbacks=0",
        flush=True,
    )


def grant_and_open(before, row):
    d.control("模拟授权并打开分账页")
    assert evidence("authorized", 1, False, 6) == before
    d.wait_for("N01_PROTECTED_OPEN build=2 ")
    d.wait_for("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY")
    current = (2, "open", *row[2:])
    root = travel.view(current)
    assert travel.receipts() == [current] and d.foreground()
    print_events(
        "N01_PROTECTED_OPEN ", "N01_VERIFIED_BUNDLE ", "N01_PROTECTED_APPVIEW_LOAD"
    )
    print(
        f"P09_OPEN pid={d.pid} build=2 only_open=1 writes={current[2]} value={current[3]}",
        flush=True,
    )
    return current, root


def run(row):
    assert row[0] == 2 and row[3]["inputs"]["weights"] != [10, 10, 10]
    root = travel.view(row)
    assert any(node.get("text") == IMPACT for node in root.iter("node"))
    d.control("保留下一更新")
    d.ui("等待在途更新")
    swipe(*d.region(root, "成人B weight"), -62)
    d.wait_for("N06_HOT_HELD dispatched=0 ")
    d.ui(travel.titles[2])
    original_receipts = travel.receipts()
    assert original_receipts[-1] == row
    pid = d.pid

    without_page(
        controls(
            "停用分账应用",
            "P09_LIFECYCLE stage=disabled ",
            DISABLED + " · 在途结果待核对",
        )
    )
    before = evidence("disabled", 1, True, 0)
    assert before["writes"] == row[2] and before["inputs"] == row[3]["inputs"]
    assert d.pid == pid and d.foreground() and travel.receipts() == original_receipts
    without_page(controls("交付在途更新", "P09_LATE", "在途和迟到回调均已拒绝"))
    assert evidence("after_callbacks", 1, True, 0) == before
    without_page(
        controls("停用分账应用", "P09_LIFECYCLE stage=disable_repeat ", DISABLED)
    )
    assert evidence("disable_repeat", 1, True, 0) == before
    assert d.pid == pid and d.foreground() and travel.receipts() == original_receipts
    print_events("N06_HOT_HELD", "P09_MANAGEMENT_RECEIPT", "P09_INFLIGHT", "P09_LATE")

    restart_paused("cold_disabled", 1, True, before)
    print_events("P09_START_DENIED")
    without_page(controls("查看应用状态", "P09_LIFECYCLE stage=status ", DISABLED))
    assert evidence("status", 1, True, 0) == before
    without_page(
        controls("重新启用分账应用", "P09_LIFECYCLE stage=reenabled ", ENABLED)
    )
    assert evidence("reenabled", 1, False, 0) == before
    no_start(ENABLED)
    print_events("P09_MANAGEMENT_RECEIPT")

    restart_paused("cold_needs_grant", 1, False, before)
    row, root = grant_and_open(before, row)
    swipe(*d.region(root, "成人A weight"), -62)
    updated, _, changes = travel.updates(
        "after-explicit-grant", row, total=30000, fixed=0
    )
    assert len(changes) == 1 and updated[2] == row[2] + 1
    assert sum(updated[3]["amounts"]) == 30000
    after = before | {
        "writes": updated[2],
        "inputs": updated[3]["inputs"],
        "starts": before["starts"] + 1,
    }
    restart_paused("cold_needs_grant", 1, False, after)
    row, _ = grant_and_open(after, updated)

    without_page(controls("停用分账应用", "P09_LIFECYCLE stage=disabled ", DISABLED))
    stopped = evidence("disabled", 2, True, 0)
    assert stopped["writes"] == row[2] and stopped["inputs"] == row[3]["inputs"]
    assert stopped["activated"] == before["activated"]
    assert stopped["head_sha256"] == before["head_sha256"]
    without_page(controls("吊销当前包", "P09_REVOCATION ", "当前包吊销清单已核验"))
    assert evidence("revoked", 2, True, 0) == stopped
    without_page(
        controls(
            "重新启用分账应用", "P09_REENABLE_DENIED ", "当前包已吊销 · 应用保持停用"
        )
    )
    assert evidence("reenable_denied", 2, True, 0) == stopped
    assert [r[1] for r in travel.receipts()] == ["open"]
    print_events("P09_MANAGEMENT_RECEIPT", "P09_REVOCATION ", "P09_REENABLE_DENIED ")
    restart_paused("cold_disabled", 2, True, stopped)
    print(
        f"P09_ANDROID_MANAGEMENT_OK build=2 activations=2 head_unchanged=1 "
        f"writes_before={before['writes']} writes_after={row[2]} same_install=1",
        flush=True,
    )
