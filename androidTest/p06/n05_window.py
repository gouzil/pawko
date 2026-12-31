"""Exercise local export and directory-copy outcomes in the installed NSH window."""

import base64
import json
import os
import re
import time

import window as p

ROOT = "files/n05"
TARGETS = ("positive", "revoked", "late", "lost")
COPY = "Pawko-00000000-0000-4000-8000-000000000005.html"
DENIED = "目标目录许可不可用，未导出"
PENDING = "另存结果待核实，暂未重发"
COPIED = "目标目录另存已回读"
HISTORY = "已核实当次另存历史回执，未检查当前副本"
NO_GRANT = "当前目录许可不可用，另存结果仍待核实"
case = os.environ.get("NSH_N05_CASE")
p.PAGE = {
    "preview": "预览合成相册",
    "approve": "确认私有导出",
    "export": "执行私有导出",
    "positive": "预览正常目录",
    "revoked": "预览受限目录",
    "revoke": "模拟撤销目录许可",
    "late": "预览迟到目录",
    "lost": "预览丢回执目录",
    "submit": "提交到目录",
    "query": "核对原结果",
    "deliver": "模拟交付原回执",
    "status": "查看状态",
}
if case:
    assert case in {"positive", "lost", "late"}
    for legacy in ("revoked", "deliver"):
        del p.PAGE[legacy]
    p.PAGE.update(
        late="预览确认未落盘目录",
        bind="重绑另存核对视图",
        allow="模拟提供当前目录许可",
        mismatch="核对不匹配证据",
    )


def installation():
    path = p.shell("pm", "path", p.app)
    assert re.fullmatch(r"package:/data/app/[-\w.~+=/]+/base\.apk", path)
    return p.shell("sha256sum", path.removeprefix("package:")).split()[0]


def process():
    assert p.pid.isdecimal() and p.app + "/" + p.ACTIVITY in p.front()
    maps = p.private("cat", "/proc/" + p.pid + "/maps")
    assert "libart.so" in maps and "libnsh.so" in maps
    assert installation() == apk
    print(f"N05_HOST pid={p.pid} art=1 libnsh=1 apk={apk}", flush=True)


def click(op, outcome, count, text=None):
    global step, last
    assert p.app + "/" + p.ACTIVITY in p.front()
    bounds = p.tree(p.app)[p.PAGE[op]]
    x, y, right, bottom = map(int, re.findall(r"\d+", bounds))
    assert 0 <= x < right <= 1080 and 0 <= y < bottom <= 1920
    p.point(bounds)
    wait = time.monotonic() + 6
    while time.monotonic() < wait:
        if "observation" in p.private("ls", ROOT).splitlines():
            row = json.loads(p.private("cat", ROOT + "/observation"))
            if (row["pid"], row["step"]) == (int(p.pid), step + 1):
                break
        time.sleep(0.1)
    else:
        raise AssertionError(f"no current host response to {op}")
    step += 1
    assert (
        row["op"] == op and row["outcome"] == outcome and row["dispatches"] == count
    ), row
    assert text is None or row["notice"] == text
    assert row["notice"] in p.tree(p.app)
    assert p.app + "/" + p.ACTIVITY in p.front()
    last = row
    print(
        "N05_WINDOW " + json.dumps(row, ensure_ascii=False, separators=(",", ":")),
        flush=True,
    )
    return row["source"]


def stamp(path):
    details = p.private("stat", "-c", "%d:%i:%s:%y", path)
    digest = p.private("sha256sum", path).split()[0]
    return details, digest


def targets(detached=None):
    rows = {}
    for key in TARGETS:
        dir_ = f"{ROOT}/{key if key != detached else 'detached-target'}"
        names = p.private("ls", "-1", dir_).splitlines()
        assert set(names) <= {"sentinel", COPY} and "sentinel" in names
        rows[key] = {name: stamp(f"{dir_}/{name}") for name in names}
    return rows


def compare(before, after, stage, added=()):
    for key in TARGETS:
        new = after[key].keys() - before[key].keys()
        assert new == ({COPY} if key in added else set())
        assert all(after[key][name] == mark for name, mark in before[key].items())
    assert (stamp(f"{ROOT}/album.html"), stamp(f"{ROOT}/task")) == original
    print(
        f"N05_DISK phase={stage} new={len(added)} modified=0 private_artifact_and_task_unchanged=1",
        flush=True,
    )


def read_copy(key):
    path = f"{ROOT}/{key}/{COPY}"
    assert base64.b64decode(p.private("base64", path)) == html
    assert stamp(path)[1] == original[0][1]
    print(
        f"N05_DISK_READBACK target={key} sha256={original[0][1]} bytes={len(html)} "
        "second_cover=1 used_for_business_receipt=0",
        flush=True,
    )


def restart(stage):
    global step
    old = p.pid
    p.back()
    p.shell("am", "force-stop", "--user", "0", p.app)
    assert not p.shell("pidof " + p.app + " || true")
    p.pid = ""
    p.closed()
    assert "stopped=true" in p.shell("dumpsys", "package", p.app)
    p.launch()
    assert p.pid != old
    step = 0
    process()
    assert "查看本机相册与另存状态" in p.tree(p.app)
    print(
        f"N05_COLD phase={stage} pid={old}->{p.pid} launcher=1 same_install=1 no_mutating_callback=1",
        flush=True,
    )


def durable_case():
    click(case, "copy_preview", 0)
    expected = {
        "positive": ("copy_confirmed", COPIED),
        "lost": ("confirmed_reply_withheld", PENDING),
        "late": ("pending", PENDING),
    }[case]
    click("submit", expected[0], 1, expected[1])
    audit = last["audit"]
    record = audit["record"]
    assert record["request"] == record["rows"] == 1
    assert record["name"] == COPY and record["digest"] == digest
    assert record["confirmed"] == (case != "late")
    assert audit["adapter"] == {
        "request": 1,
        "reply": "written",
        "registered_before_dispatch": True,
    }
    receipt = {key: record[key] for key in ("request", "resource", "name", "digest")}
    assert audit["receipt"] == (None if case == "late" else receipt)
    saved = targets()
    compare(initial, saved, case + "-adapter-copy", added=(case,))
    read_copy(case)
    click("submit", "no_new_dispatch", 1, PENDING)
    db = stamp(f"{ROOT}/copy.sqlite")

    def inspect(op, outcome, notice, found=None):
        click(op, outcome, 0, notice)
        audit = last["audit"]
        assert audit["record"] == record and audit["inode"] == last_inode
        assert audit["directory_lookups"] == 0 and audit["adapter"] is None
        assert audit["receipt"] == found and isinstance(
            audit["unchanged_data_version"], int
        )
        assert audit["view"] and audit["view_revision"] > record["revision"]
        assert stamp(f"{ROOT}/copy.sqlite")[1] == db[1]

    if case == "positive":
        click("positive", "copy_preview", 1)
        click("submit", "already_registered", 1)
        assert last["audit"]["record"] == record and last["audit"]["adapter"] is None
        click("query", "history_confirmed", 1, HISTORY)
        assert last["audit"]["receipt"] == receipt
        compare(saved, targets(), "positive-duplicate-and-query")
    else:
        last_inode = audit["inode"]
        restart(case)
        click("status", "no_page_receipt", 0, PENDING)
        click("bind", "view_rebound", 0, PENDING)
        inspect("query", "permission_unavailable", NO_GRANT)
        click("allow", "current_permission", 0)
        if case == "lost":
            p.private("mv", f"{ROOT}/lost", f"{ROOT}/detached-target")
            assert "lost" not in p.private("ls", "-1", ROOT).splitlines()
            print(
                "N05_DISK current_target_path_absent=1 moved_original=1 used_for_business_receipt=0",
                flush=True,
            )
            inspect("query", "history_confirmed", HISTORY, receipt)
            inspect("mismatch", "evidence_mismatch", "另存回执与原请求不符，结果待核实")
            inspect("query", "history_confirmed", HISTORY, receipt)
            click("revoke", "revoked", 0, NO_GRANT)
            inspect("query", "permission_unavailable", NO_GRANT)
            compare(saved, targets(detached=case), "revoked-current-view")
            restart("revoked-confirmed")
            click("bind", "view_rebound", 0, PENDING)
            inspect("query", "permission_unavailable", NO_GRANT)
            click("submit", "no_new_dispatch", 0, PENDING)
            compare(saved, targets(detached=case), "revoked-cold")
            p.private("mv", f"{ROOT}/detached-target", f"{ROOT}/lost")
        else:
            inspect("query", "pending", PENDING)
            inspect("query", "pending", PENDING)
            click("submit", "no_new_dispatch", 0, PENDING)
        compare(saved, targets(), case + "-final")
    print(
        f"N05_DURABLE_OK case={case} requests=1 dispatches=1 copies=1 modified=0 "
        f"confirmed={int(record['confirmed'])}",
        flush=True,
    )


assert p.shell("getprop", "ro.kernel.qemu") == "1"
flags = p.shell("dumpsys", "window", "policy")
assert "showing=false" in flags and "screenState=SCREEN_STATE_ON" in flags
apk = installation()
p.shell("am", "start", "-W", "-n", p.app + "/" + p.ACTIVITY)
p.pid = p.shell("pidof", p.app)
process()
step = 0
click("preview", "preview", 0, "私有相册预览 · 封面二")
initial = targets()
assert all(set(items) == {"sentinel"} for items in initial.values())
click("approve", "private_confirm", 0)
done = click("export", "private_written", 0)
digest = done["receipt"]["digest"]
html = p.file_check(ROOT, {"proof": {"digest": digest}, "album": done})
original = stamp(f"{ROOT}/album.html"), stamp(f"{ROOT}/task")
compare(initial, targets(), "private-only")

if case:
    durable_case()
    raise SystemExit(0)

click("positive", "copy_preview", 0)
click("submit", "written", 1, COPIED)
known = targets()
compare(initial, known, "positive", added=("positive",))
read_copy("positive")

click("revoked", "copy_preview", 1)
compare(known, targets(), "revoked-preview")
click("revoke", "revoked", 1)
click("submit", "Revoked", 1, DENIED)
compare(known, targets(), "same-page-revoked")
restart("revoked")
click("status", "no_restored_grant", 0, DENIED)
click("submit", "NotAuthorized", 0, DENIED)
compare(known, targets(), "cold-revoked")

copies = known
for index, key in enumerate(("late", "lost")):
    click(key, "copy_preview", index)
    click("submit", "reply_held", index + 1, PENDING)
    after = targets()
    compare(copies, after, key + "-issued", added=(key,))
    read_copy(key)
    click("submit", "already_issued", index + 1, PENDING)
    click("query", "no_external_query", index + 1)
    compare(after, targets(), key + "-pending")
    if key == "late":
        click("deliver", "original_reply_delivered", index + 1, COPIED)
        click("submit", "already_confirmed", index + 1, COPIED)
        compare(after, targets(), "late-confirmed")
    copies = after

restart("lost")
click("status", "observed_issued", 0, PENDING)
click("submit", "already_issued", 0, PENDING)
click("query", "no_external_query", 0)
click("deliver", "no_current_reply", 0, PENDING)
compare(copies, targets(), "cold-unconfirmed")
print(
    "N05_ANDROID_OK private=1 copies=3 unconfirmed=1 hosts=3 revoked_writes=0",
    flush=True,
)
