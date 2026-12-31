"""Signed travel fixture. Use Android input and observe independent Rust receipts."""
import json
import os
import re
from subprocess import CalledProcessError

import window_driver as d

assert d.mode == "travel" and d.real is None
people = ("成人A", "成人B", "儿童")
titles = {1: "旅行分账", 2: "旅行分账（新版）"}
apply = "应用新版分账比例"
apk = d.device("shell", "pm", "path", d.app).removeprefix("package:")
assert re.fullmatch(r"/data/app/[\w.~+=/-]+/base\.apk", apk)


def same_install():
    assert d.device("shell", "pm", "path", d.app) == "package:" + apk
    assert d.device("shell", "sha256sum", apk).split()[0] == os.environ["PAWKO_TRAVEL_APK_SHA"]


def receipts():
    rows = []
    for event in d.events():
        if "N01_RECEIPT " not in event:
            continue
        row = event.split("N01_RECEIPT ", 1)[1].split(f" run={d.run}")[0]
        match = re.fullmatch(r"build=(\d) op=(open|update) rows=(\d+) value=(.*)", row)
        assert match, row
        build, method, writes, value = match.groups()
        rows.append((int(build), method, int(writes), json.loads(value)))
    return rows


def money(cents):
    return f"{cents // 100}.{cents % 100:02}"


def view(row):
    build, _, _, value = row
    inputs = value["inputs"]
    root = d.ui(titles[build], "Ready", "Total " + money(inputs["total"]),
                "车费 " + money(inputs["fixed"]),
                *(f"{label} {money(n)}" for label, n in zip(people, value["amounts"], strict=True)))
    ys = [d.region(root, label + " weight")[1] for label in people]
    assert ys[0] < ys[1]
    assert (ys[1] < ys[2]) if build == 1 else (ys[2] < ys[0])
    assert any(apply in (n.get("text"), n.get("content-desc")) for n in root.iter("node")) == (build == 2)
    return root


def updates(label, before, *, total, fixed, weights=None, amounts=None):
    build, _, count, _ = before
    d.wait_for(f"N01_RECEIPT build={build} op=update rows={count + 1} ")
    changed = [r for r in receipts() if r[1] == "update" and r[2] > count]
    assert [r[2] for r in changed] == list(range(count + 1, changed[-1][2] + 1))
    root = view(changed[-1])
    assert changed == [r for r in receipts() if r[1] == "update" and r[2] > count]
    actual = changed[-1][3]
    assert (actual["inputs"]["total"], actual["inputs"]["fixed"]) == (total, fixed)
    if weights is not None:
        assert actual["inputs"]["weights"] == weights
    if amounts is not None:
        assert actual["amounts"] == amounts
    for b, method, writes, value in changed:
        print(f"N01_INPUT action={label} build={b} op={method} rows={writes} "
              f"value={json.dumps(value, separators=(',', ':'))}", flush=True)
    return changed[-1], root, changed


def system_text(row, label, digits):
    root = view(row)
    d.tap(*d.region(root, label))
    assert d.foreground()
    d.device("shell", "input", "keycombination", "113", "29")  # Ctrl+A
    d.device("shell", "input", "text", digits)
    try:
        ime = d.device("shell", "dumpsys", "input_method")
    except CalledProcessError as error:
        if error.returncode != 255:
            raise
        print("SIGNED_IME_REOBSERVE status=255", flush=True)
        ime = d.device("shell", "dumpsys", "input_method")
    if re.search(r"mInputShown=true\b", ime):
        d.device("shell", "input", "keyevent", "KEYCODE_BACK")
    assert d.foreground()


def control(label, marker):
    d.control(label)
    d.wait_for(marker)
    print(marker, flush=True)


def restart():
    old = d.pid
    assert d.foreground()
    d.device("shell", "am", "force-stop", d.app)
    assert not d.device("shell", "sh", "-c", f"'pidof {d.app} || true'")
    d.device("shell", "am", "start", "-W", "-n", d.app + "/com.longbridge.nsh.AppActivity")
    d.pid = d.device("shell", "pidof", d.app)
    assert d.pid.isdigit() and d.pid != old and d.foreground()
    same_install()
    return old


def reopen(stage, build, before):
    old = restart()
    d.wait_for(f"N08_CACHE stage={stage} build={build}")
    d.wait_for("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY")
    after = (build, "open", *before[2:])
    root = view(after)
    assert receipts() == [after], receipts()
    for event in d.events():
        if any(marker in event for marker in ("N01_VERIFIED_BUNDLE ", "N01_DRAFT ")):
            print(event.strip().split(" run=")[0], flush=True)
    print(f"N01_REOPEN stage={stage} pid={old}->{d.pid} same_apk=1 draft_writes={after[2]} "
          f"value={json.dumps(after[3], separators=(',', ':'))}", flush=True)
    return after, root


if __name__ == "__main__":
    same_install()
    d.wait_for("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY")
    row, = receipts()
    assert row == (1, "open", 0, {"inputs": {"total": 30000, "fixed": 0,
                                            "ids": ["adult1", "adult2", "child"], "weights": [10, 10, 10]},
                                 "amounts": [10000, 10000, 10000]})
    for line in d.events():
        if "N01_VERIFIED_BUNDLE " in line:
            print(line.strip().split(" run=")[0], flush=True)
    print(f"N01_INITIAL pid={d.pid} same_apk=1 draft_writes=0 default_only=1", flush=True)
    for label, digits, total, fixed in (
        ("Total", "275", 27500, 0),
        ("Total", "300", 30000, 0),
        ("车费", "1", 30000, 100),
        ("车费", "0", 30000, 0),
    ):
        system_text(row, label, digits)
        row, _, _ = updates(f"type-{label}-{digits}", row, total=total, fixed=fixed, weights=[10, 10, 10])

    if os.environ.get("NSH_P09_RETAINED") == "ordinary":
        from drive_retained import run

        x, y = d.region(view(row), "成人A weight")
        d.device("shell", "input", "swipe", str(x), str(y), str(x - 62), str(y), "320")
        row, _, _ = updates("retained-base-drag", row, total=30000, fixed=0)
        run(row, "ordinary")
        raise SystemExit(0)

    if os.environ.get("NSH_N06_PROBE") == "1":
        def n06_events(*markers):
            for event in d.events():
                if any(marker in event for marker in markers):
                    print(event.strip().split(" run=")[0], flush=True)

        def drag(before):
            root = view(before)
            prior = before[3]["inputs"]["weights"]
            x, y = d.region(root, "成人A weight")
            end = x - 70 if prior[0] == 10 else x + 70
            assert d.foreground() and 0 <= end < d.SCREEN[0]
            d.device("shell", "input", "swipe", str(x), str(y), str(end), str(y), "340")
            after, _, changes = updates("adultA-swipe", before, total=30000, fixed=0)
            assert all(r[3]["inputs"]["weights"][1:] == prior[1:] for r in changes)
            assert after[3]["inputs"]["weights"][0] != prior[0]
            return after

        row = drag(row)
        for case, label, notice in (
            ("content", "内容不符", "候选内容与构建记录不符，更新已拒绝"),
            ("version", "版本不兼容", "候选需要 NSH 0.11.1，目标配置为 0.11.0"),
            ("expanded", "新增权限", "候选新增联网权限未经批准，更新已拒绝"),
            ("next", "仅候选吊销", "候选已吊销，更新已拒绝"),
        ):
            count = len(receipts())
            d.control(label)
            d.wait_for(f"N06_REFUSAL case={case}")
            d.ui(notice)
            assert receipts()[-1] == row and len(receipts()) == count
            assert sum("N06_APPVIEW_LOAD" in event for event in d.events()) == 1
            print(f"N06_UI case={case} visible=1 text={notice} draft_writes={row[2]}", flush=True)
            n06_events("N06_REFUSAL", "N06_TAMPER_VERIFY", "N06_REVOCATIONS")
            row, _ = reopen("cached", 1, row)
            assert sum("N06_APPVIEW_LOAD" in event for event in d.events()) == 1
            row = drag(row)

        d.control("安排双吊销")
        d.wait_for("N06_BOTH_STAGED")
        d.ui("双吊销待冷启动核对")
        assert receipts()[-1] == row
        n06_events("N06_BOTH_STAGED")
        old = restart()
        d.wait_for("N06_BOTH_DENIED")
        assert not receipts() and not any("N06_APPVIEW_LOAD" in event for event in d.events())
        d.control("查看重开状态")
        notice = "旧版已吊销，分账页保持停用，原草稿保留"
        denied = d.ui(notice)
        assert all(titles[1] not in (n.get("text"), n.get("content-desc")) for n in denied.iter("node"))
        n06_events("N06_REVOCATIONS", "N06_BOTH_DENIED")
        print(f"N06_BOTH_UI pid={old}->{d.pid} same_apk=1 visible=1 text={notice}", flush=True)
        print("N06_SIGNED_APPVIEW_WINDOW_OK", flush=True)
        raise SystemExit(0)

    if os.environ.get("NSH_N04_PROBE") == "1":
        root = view(row)
        x, y = d.region(root, "成人A weight")
        assert d.foreground() and x > 70
        d.device("shell", "input", "swipe", str(x), str(y), str(x - 70), str(y), "340")
        row, _, changes = updates("adultA-swipe", row, total=30000, fixed=0)
        assert all(r[3]["inputs"]["weights"][1:] == [10, 10] for r in changes)
        assert row[3]["inputs"]["weights"][0] < 10
        for label, marker, notice in (
            ("检查授权配置", "N04_CONFIG_DENIED", "授权配置失败，目标页未启动，原草稿保留"),
            ("预览增权候选", "N04_PREVIEW_DENIED", "联网与账单读取声明被拒绝，候选未启用"),
        ):
            count = len(receipts())
            d.control(label)
            d.wait_for(marker)
            d.ui(notice)
            assert receipts()[-1] == row and len(receipts()) == count
            assert sum("N04_APPVIEW_LOAD" in event for event in d.events()) == 1
            print(f"N04_UI text={notice} visible=1 draft_writes={row[2]}", flush=True)
            for event in d.events():
                if marker in event or marker == "N04_PREVIEW_DENIED" and "N04_SIGNED_EXPANDED" in event:
                    print(event.strip().split(" run=")[0], flush=True)
        reopen("cached", 1, row)
        assert sum("N04_APPVIEW_LOAD" in event for event in d.events()) == 1
        print("N04_SIGNED_APPVIEW_WINDOW_OK", flush=True)
        raise SystemExit(0)

    control("QUEUE", "N01_PENDING candidates=0 activations=0")
    row, _ = reopen("pending", 1, row)
    control("RESUME", "N01_PREVIEW prebuilt=1 candidates=1 activations=0")
    control("APPROVE", "N01_APPROVED candidates=1 activations=1 repeat=0")
    row, root = reopen("enabled", 2, row)
    assert row[3]["amounts"] == [10000, 10000, 10000]
    print("N01_LAYOUT child_before_adults=1 proposal_not_yet_applied=1", flush=True)
    d.tap(*d.region(root, apply, attribute="content-desc"))
    count = row[2]
    row, root, _ = updates("apply", row, total=30000, fixed=0, weights=[10, 10, 5],
                           amounts=[12000, 12000, 6000])
    assert row[2] == count + 1

    for delta in (135, -70):
        x, y = d.region(root, "儿童 weight")
        end = x + delta
        assert 0 <= end < d.SCREEN[0] and d.foreground()
        prior = row[3]["inputs"]["weights"][2]
        d.device("shell", "input", "swipe", str(x), str(y), str(end), str(y), "340")
        row, root, changes = updates(f"child-swipe-{delta:+}", row, total=30000, fixed=0)
        assert all(r[3]["inputs"]["weights"][:2] == [10, 10] for r in changes)
        assert (row[3]["inputs"]["weights"][2] - prior) * delta > 0

    assert row[3]["inputs"]["weights"] != [10, 10, 5]
    reopen("reopened", 2, row)
    print("N01_N02_SIGNED_TRAVEL_WINDOW_OK", flush=True)
