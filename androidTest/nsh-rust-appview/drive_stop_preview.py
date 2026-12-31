"""Read the pending-call impact on the actual Android management screen."""

import json
import os
import re

import drive_travel as travel
import window_driver as d
from drive_n06_hot import swipe
from drive_retained import (
    DETAIL,
    PREVIEW,
    REMOVE,
    act,
    events,
    no_page,
    removed_notice,
    screen,
    unchanged,
)


def preview(before, expected_count):
    assert act(PREVIEW, "ret-preview", DETAIL) == before
    marks = d.events()
    observed = [
        int(re.search(r"pending=(\d+)", line)[1])
        for line in marks
        if "P09_STOP_PREVIEW_CHANNEL" in line
    ][-1]
    receipt = [
        json.loads(line.split(" receipt=", 1)[1].split(" run=")[0])
        for line in marks
        if "P09_RETAINED_RECEIPT action=ret-preview" in line
    ][-1]
    nodes = screen(DETAIL).iter("node")
    visible = [node.get("text", "") for node in nodes if node.get("package") == d.app]
    impact = [text for text in visible if "在途分账操作" in text]
    print(
        f"P09_STOP_PREVIEW_UI pid={d.pid} channel={observed} receipt={receipt['in_flight']} "
        f"impact={impact!r} retention=visible",
        flush=True,
    )
    assert observed == expected_count
    if os.environ["NSH_P09_STOP_PREVIEW"] == "baseline":
        assert receipt["in_flight"] == 0 and not impact
        raise RuntimeError("卸载预览漏报：当前应用有实际在途调用，回执和实窗均未报告")
    expected = (
        f"受影响的在途分账操作 {observed} 项，结果待核对"
        if observed
        else "当前没有待核对的在途分账操作"
    )
    assert receipt["in_flight"] == observed
    assert len(impact) == 1 and expected in impact[0]


def stop_preview(row):
    assert row[0] == 1 and row[3]["inputs"]["weights"] != [10, 10, 10]
    before = act("查看应用状态", "ret-status", "应用已安装")
    d.control("预览联网候选")
    d.wait_for("N06_REFUSAL case=expanded")
    d.ui("候选新增联网权限未经批准，更新已拒绝")
    events("N06_REFUSAL case=expanded")
    travel.view(row)
    assert travel.receipts()[-1] == row
    row, root = travel.reopen("cached", 1, row)
    after_refusal = act("查看应用状态", "ret-status", "应用已安装")
    unchanged(before, after_refusal, "starts", "business_grants")
    assert after_refusal["starts"] == before["starts"] + 1
    d.control("保留下一更新")
    d.ui("等待在途更新")
    swipe(*d.region(root, "成人B weight"), -62)
    d.wait_for("P09_RETAINED_HELD dispatched=0")
    initial_receipts = travel.receipts()
    assert initial_receipts == [row]
    stopped = act("停用分账应用", "ret-disable", "应用已停用")
    unchanged(after_refusal, stopped, "business_grants")
    assert stopped["business_grants"] == 0 and not stopped["receipts"]
    no_page("应用已停用")
    events("P09_RETAINED_HELD", "P09_RETAINED_RECEIPT action=ret-disable")
    preview(stopped, 1)
    assert act("取消卸载", "ret-cancel", "已取消卸载") == stopped
    assert all(
        REMOVE not in (node.get("text"), node.get("content-desc"))
        for node in d.ui().iter("node")
    )
    assert act("交付在途更新", "ret-deliver", "在途和迟到回调均已拒绝") == stopped
    events("P09_RETAINED_INFLIGHT", "P09_RETAINED_LATE")
    preview(stopped, 0)
    removed = act(REMOVE, "ret-remove", "已移除当前安装")
    unchanged(stopped, removed, "registration", "receipts", "deletes")
    assert removed["registration"] is None and removed["deletes"] == 1
    (receipt,) = removed["receipts"]
    assert (
        receipt["id"] == 2 and receipt["package"] == stopped["registration"]["package"]
    )
    assert not receipt["restored"] and travel.receipts() == initial_receipts
    no_page(removed_notice(removed))
    return row, stopped, removed
