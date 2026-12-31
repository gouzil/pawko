"""Retained-data uninstall and exact reinstall within one isolated Android APK."""

import json
import os
import re
import time

import drive_travel as travel
import window_driver as d
from drive_n06_hot import swipe, without_page

DETAIL = "保留本机草稿、标题、信任下限和回执"
PREVIEW = "查看分账应用卸载影响"
REMOVE = "保留本机数据并卸载"
REINSTALL = "重装分账应用"
COLD_STATUS = "已移除当前安装 · 卸载回执 1"
ERROR = "操作结果未确认，请核对应用状态"
AUTH = "模拟授权并打开分账页"
REPLY_LOSS = os.environ.get("NSH_P09_REPLY_LOSS", "off")


def removed_notice(snapshot):
    (receipt,) = snapshot["receipts"]
    return f"已移除当前安装 · 卸载回执 {receipt['id']}"


def events(*markers):
    for line in d.events():
        if any(marker in line for marker in markers):
            print(line.strip().split(" run=")[0], flush=True)


def snapshots(stage):
    marker = f"P09_RETAINED stage={stage} "
    return [
        line.strip().split(marker, 1)[1].split(" run=")[0]
        for line in d.events()
        if marker in line
    ]


def observe(stage, count=0):
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        observed = snapshots(stage)
        if len(observed) > count:
            assert len(observed) == count + 1
            fields, data = observed[-1].split(" snapshot=", 1)
            assert fields == f"pid={d.pid}"
            print(f"P09_RETAINED stage={stage} {observed[-1]}", flush=True)
            return json.loads(data)
        time.sleep(0.1)
    raise RuntimeError(f"missing retained-state evidence for {stage}")


def act(label, stage, notice=None):
    count = len(snapshots(stage))
    d.control(label)
    snap = observe(stage, count)
    if notice:
        screen(notice)
    return snap


def unchanged(expected, found, *except_keys):
    assert expected.keys() == found.keys()
    assert {
        key: value for key, value in expected.items() if key not in except_keys
    } == {key: value for key, value in found.items() if key not in except_keys}


def screen(notice):
    for _ in range(3):
        root = d.ui()
        if any(
            notice in (node.get("text") or "")
            for node in root.iter("node")
            if node.get("package") == d.app
        ):
            return root
    raise RuntimeError(f"missing retained-app notice {notice!r}")


def no_page(notice=None, *, cold=False):
    without_page(screen(notice) if notice else d.ui())
    if cold:
        assert not travel.receipts()
        assert not any("N01_PROTECTED_APPVIEW_LOAD" in line for line in d.events())


def parked(label, stage, notice):
    count = len(snapshots(stage))
    committed = act(label, stage, notice)
    d.control(label)
    screen(notice)
    assert len(snapshots(stage)) == count + 1
    assert not any(
        f"P09_RETAINED_RECEIPT action={stage} " in line for line in d.events()
    )
    events(f"P09_REPLY_PARKED action={stage}", f"P09_REPLY_REPEAT action={stage}")
    print(
        f"P09_REPLY_UI action={stage} pid={d.pid} taps=2 commits=1 success_visible=0 prior={notice!r}",
        flush=True,
    )
    return committed


def read_and_late(expected):
    installed = bool(expected["registration"])
    if installed:
        status = f"应用已安装 · 保留已安装版本 {expected['floor']}"
        old = "已重新安装，打开须重新授权"
    else:
        status = f"应用已卸载 · {removed_notice(expected)}"
        old = status + " · 草稿和本地标题已保留 · 在途结果待核对"
    status += " · 草稿和本地标题已保留"
    assert act("查看应用状态", "ret-status", status) == expected
    assert act("交付迟到管理回执", "ret-late-reply") == expected
    events("P09_REPLY_READ", "P09_REPLY_LATE")
    if REPLY_LOSS == "baseline":
        screen(old)
        print(f"P09_REPLY_STALE_UI pid={d.pid} caption={old!r}", flush=True)
        raise RuntimeError("迟到的旧管理回执覆盖了同页刚核对的状态")
    action = "ret-reinstall" if installed else "ret-remove"
    assert any(
        f"P09_REPLY_LATE action={action} status_checked=true forwarded=0 db_delta=0"
        in line
        for line in d.events()
    )
    screen(status)
    print(
        f"P09_REPLY_SAME_PAGE pid={d.pid} stale_applied=0 current={status!r}",
        flush=True,
    )


def cold_removed(before):
    old = travel.restart()
    no_page(cold=True)
    notice = removed_notice(before)
    state = act("查看应用状态", "ret-status", notice)
    unchanged(before, state, "reinstall_grants")
    assert state["business_grants"] == state["reinstall_grants"] == 0
    assert observe("cold") == state
    no_page(notice, cold=True)
    if REPLY_LOSS != "off":
        events("P09_REPLY_READ")
    print(
        f"P09_RETAINED_COLD_REMOVED pid={old}->{d.pid} registrations=0 receipts=1 starts=0 writes=0 same_apk=1",
        flush=True,
    )
    return state


def exact_open(expected, row):
    authorized = act(AUTH, "ret-authorize")
    unchanged(expected, authorized, "business_grants", "reinstall_grants")
    assert authorized["business_grants"] == 6
    d.wait_for("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY")
    opened = (row[0], "open", *row[2:])
    root = travel.view(opened)
    assert travel.receipts() == [opened]
    d.ui(expected["title"])
    events("N01_PROTECTED_OPEN", "N01_VERIFIED_BUNDLE")
    print(
        f"P09_RETAINED_OPEN pid={d.pid} build={row[0]} only_open=1 rows={row[2]}",
        flush=True,
    )
    return root


def remove(row, mode):
    build = 2 if mode == "protected" else 1
    assert row[0] == build and row[3]["inputs"]["weights"] != [10, 10, 10]
    travel.same_install()
    pid = d.pid
    before = act(PREVIEW, "ret-preview", DETAIL)
    assert before["registration"]["build"] == build and before["floor"] == build
    assert before["inputs"] == row[3]["inputs"] and before["writes"] == row[2]
    assert not before["receipts"] and before["deletes"] == before["inserts"] == 0
    assert bool(before["head"]) == (mode == "protected")
    cancel = act("取消卸载", "ret-cancel", "已取消卸载")
    assert cancel == before
    root = travel.view(row)
    assert all(
        REMOVE not in (node.get("text"), node.get("content-desc"))
        for node in root.iter("node")
    )
    d.control("保留下一更新")
    d.ui("等待在途更新")
    swipe(*d.region(root, "成人B weight"), -62)
    d.wait_for("P09_RETAINED_HELD dispatched=0")
    receipts = travel.receipts()
    assert receipts[-1] == row
    assert act(PREVIEW, "ret-preview", DETAIL) == before

    if REPLY_LOSS != "off":
        removed = parked(REMOVE, "ret-remove", DETAIL)
    else:
        removed = act(
            REMOVE,
            "ret-remove",
            COLD_STATUS + " · 草稿和本地标题已保留 · 在途结果待核对",
        )
    unchanged(
        before,
        removed,
        "registration",
        "receipts",
        "protected_receipt",
        "deletes",
        "business_grants",
    )
    (receipt,) = removed["receipts"]
    assert removed["registration"] is None and removed["deletes"] == 1
    assert removed["business_grants"] == 0 and receipt["id"] == 1
    assert (
        receipt["package"] == before["registration"]["package"]
        and not receipt["restored"]
    )
    assert bool(removed["protected_receipt"]) == (mode == "protected")
    if mode == "protected":
        assert removed["head"]["version"] == 6 and len(removed["activations"]) == 2
        assert re.fullmatch(r"[0-9a-f]{64}", removed["protected_receipt"])
    no_page(DETAIL if REPLY_LOSS != "off" else COLD_STATUS)
    after = act("交付在途更新", "ret-deliver", "在途和迟到回调均已拒绝")
    assert after == removed and travel.receipts() == receipts
    if REPLY_LOSS != "off":
        read_and_late(removed)
    else:
        assert act(PREVIEW, "ret-preview", DETAIL) == removed
        assert act(REMOVE, "ret-remove", COLD_STATUS) == removed
    assert d.pid == pid and d.foreground() and travel.receipts() == receipts
    events(
        "P09_RETAINED_RECEIPT",
        "P09_RETAINED_HELD",
        "P09_RETAINED_INFLIGHT",
        "P09_RETAINED_LATE",
    )
    return row, before, removed


def run(row, mode):
    chain = os.environ.get("NSH_P09_STOP_PREVIEW", "off") != "off"
    build = row[0]
    if chain:
        from drive_stop_preview import stop_preview

        row, before, removed = stop_preview(row)
    else:
        row, before, removed = remove(row, mode)
    (receipt,) = removed["receipts"]
    removed = cold_removed(removed)
    assert act(REINSTALL, "ret-reinstall", ERROR) == removed
    events("P09_RETAINED_DENIED")
    assert any('action=ret-reinstall reason="denied"' in line for line in d.events())
    no_page(cold=True)
    approved = act("模拟批准原包重装", "ret-approve", "本机已模拟批准原包重装")
    unchanged(removed, approved, "reinstall_grants")
    assert approved["reinstall_grants"] == 1
    if mode == "ordinary" and not chain and REPLY_LOSS == "off":
        assert act("提交不同签名包", "ret-wrong", ERROR) == approved
        events("P09_RETAINED_DENIED")
        assert any(
            "reinstall package differs from uninstall receipt" in line
            for line in d.events()
        )
        removed = cold_removed(approved)
        approved = act("模拟批准原包重装", "ret-approve", "本机已模拟批准原包重装")
        unchanged(removed, approved, "reinstall_grants")
        assert approved["reinstall_grants"] == 1

    if REPLY_LOSS != "off":
        restored = parked(REINSTALL, "ret-reinstall", "本机已模拟批准原包重装")
    else:
        restored = act(REINSTALL, "ret-reinstall", "已重新安装，打开须重新授权")
    unchanged(approved, restored, "registration", "receipts", "inserts")
    assert restored["registration"] == before["registration"]
    assert (
        restored["receipts"] == [receipt | {"restored": True}]
        and restored["inserts"] == 1
    )
    assert restored["business_grants"] == 0
    if REPLY_LOSS != "off":
        no_page("本机已模拟批准原包重装", cold=True)
        read_and_late(restored)
        old = travel.restart()
        no_page(cold=True)
        state = act("查看应用状态", "ret-status", "应用已安装")
        assert state == restored | {"reinstall_grants": 0}
        restored = state
        no_page("应用已安装", cold=True)
        events("P09_REPLY_READ")
        print(
            f"P09_REPLY_COLD_RESTORED pid={old}->{d.pid} starts_delta=0 writes_delta=0 "
            "business_grants=0 registrations=1 same_apk=1",
            flush=True,
        )
    else:
        no_page("已重新安装，打开须重新授权", cold=True)
        assert act("查看应用状态", "ret-status", "应用已安装") == restored
        assert act(REINSTALL, "ret-reinstall", "已重新安装，打开须重新授权") == restored
    no_page(cold=True)
    events("P09_RETAINED_RECEIPT", "P09_RETAINED_DENIED")

    root = exact_open(restored, row)
    swipe(*d.region(root, "成人A weight"), -62)
    updated, _, changes = travel.updates(
        "retained-after-grant", row, total=30000, fixed=0
    )
    assert len(changes) == 1 and updated[2] == row[2] + 1
    assert sum(updated[3]["amounts"]) == 30000
    saved = restored | {
        "inputs": updated[3]["inputs"],
        "writes": updated[2],
        "starts": restored["starts"] + 1,
    }
    old = travel.restart()
    no_page(cold=True)
    status = act("查看应用状态", "ret-status", "应用已安装")
    assert status == saved | {"reinstall_grants": 0}
    exact_open(status, updated)
    final = act("查看应用状态", "ret-status", "应用已安装")
    assert final == status | {"business_grants": 6, "starts": status["starts"] + 1}
    print(
        f"P09_RETAINED_OK mode={mode} pid={old}->{d.pid} build={build} removals=1 restorations=1 "
        f"activations={build} writes={row[2]}->{updated[2]} reload_writes=0 same_install=1",
        flush=True,
    )
