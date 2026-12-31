"""System touches and current process receipts for the protected travel installation."""

import os
import re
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
    extra = {
        "批准首版": "N01_DECISION ",
        "批准改版": "N01_DECISION ",
        "模拟丢升级批准回执": "N01_DECISION ",
        "核验旧版冷开": "N01_UPGRADE_OLD_OPEN ",
        "核对升级启用": "N01_UPGRADE_RECEIPT ",
    }.get(label)
    for line in d.events():
        if marker in line or (extra and extra in line):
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


def durable(stage):
    marker = f"N01_RECOVERY_PHASE stage={stage} "
    row, = (line for line in d.events() if marker in line)
    state = re.search(r" state=([0-9a-f]{64}) ", row)
    assert state
    return state[1]


def interrupted_restart(stage):
    old = travel.restart()
    d.ui("对话首发 · 恢复测试")
    no_page(stage)
    print(f"N01_RECOVERY_RESTART stage={stage} pid={old}->{d.pid} "
          "force_stop_old_absent=1 same_apk=1", flush=True)


recovery = os.environ.get("NSH_N01_RECOVERY", "off")
hot = os.environ.get("NSH_N06_HOT", "off")
management = os.environ.get("NSH_P09_MANAGEMENT") == "1"
retained = os.environ.get("NSH_P09_RETAINED") == "protected"
assert recovery in ("off", "approval", "activation", "upgrade-approval", "upgrade-activation")
d.ui("对话首发 · 测试安装" if recovery == "off" else "对话首发 · 恢复测试")
no_page("initial")
control("初始化测试信任", "N01_FIRST_INIT", "信任已初始化 · 零已安装版本")
control("领取对话构建", "N01_FIRST_CLAIM", "已关联构建 · 缺本机批准")
no_page("not_approved")
control("批准首版", "N01_FIRST_AWAIT_CONFIRM", "手机已模拟批准 · 尚未确认")
no_page("not_confirmed")
if recovery == "approval":
    notice = "已有批准回执 · 等待显式确认"
    check = "N01_RECOVERY_PHASE stage=approval_accepted "
    control("核对批准回执", check, notice)
    before = durable("approval_accepted")
    interrupted_restart("approval_pending")
    control("核对批准回执", check, notice)
    assert durable("approval_accepted") == before
    no_page("approval_receipt_only")
    control("确认并启用首版", "N01_FIRST_CONFIRMED", "首版已确认并启用一次")
elif recovery == "activation":
    control("启用并模拟丢回执", "N01_RECOVERY_PHASE stage=activation_reply_lost ", "启用结果待核实")
    before = durable("activation_reply_lost")
    no_page("activation_reply_missing")
    interrupted_restart("activation_reply_missing")
    d.wait_for(f"N01_RECOVERY_BOOT_BLOCK state={before} fence=started")
    control("模拟回执暂不可查", "N01_RECOVERY_PHASE stage=activation_unknown ", "启用结果待核实")
    assert durable("activation_unknown") == before
    no_page("activation_unknown_after_restart")
    control("核对原启用回执", "N01_RECOVERY_PHASE stage=activation_confirmed_readonly ",
            "已核对原启用回执 · 等待恢复")
    assert durable("activation_confirmed_readonly") == before
    no_page("activation_receipt_only")
    control("恢复原首版", "N01_RECOVERY_PHASE stage=activation_fence_recovered ", "已恢复原首版 · 可以重开")
else:
    control("确认并启用首版", "N01_FIRST_CONFIRMED", "首版已确认并启用一次")
no_page("enabled_before_open")
row, _ = opened(1)
if recovery in ("approval", "activation"):
    d.wait_for("activations=1 starts_before=0 writes=0")
    print(f"N01_FIRST_RECOVERY_OK case={recovery} approvals=1 activations=1 "
          "starts=1 draft_writes=0 same_install=1", flush=True)
    raise SystemExit(0)
for label, digits, total, fixed in (
    ("Total", "275", 27500, 0), ("Total", "300", 30000, 0),
    ("车费", "1", 30000, 100), ("车费", "0", 30000, 0),
):
    travel.system_text(row, label, digits)
    row, _, _ = travel.updates(f"type-{label}-{digits}", row, total=total, fixed=fixed,
                               weights=[10, 10, 10])

def upgrade_step(label, stage, notice):
    marker = f"N01_UPGRADE_PHASE stage={stage} "
    control(label, marker, notice)
    event, = (line for line in d.events() if marker in line)
    fields = dict(re.findall(r"\b(draft|state|writes|approval)=([0-9a-f]+)\b", event))
    assert len(fields) == 4 and int(fields["writes"]) == row[2]
    return fields


if recovery.startswith("upgrade-") or hot.startswith("after-upgrade-") or management or retained:
    x, y = d.region(travel.view(row), "成人A weight")
    assert d.foreground() and x > 135
    d.device("shell", "input", "swipe", str(x), str(y), str(x - 135), str(y), "340")
    row, _, _ = travel.updates("base-adult-swipe", row, total=30000, fixed=0)
    weights = row[3]["inputs"]["weights"]
    assert weights[0] < 10 and weights[1:] == [10, 10]

row, _ = opened(1, row)
if recovery == "upgrade-approval":
    before = upgrade_step("模拟丢升级批准回执", "approval_reply_lost", "改版批准待核实")
    interrupted_restart("upgrade_approval_pending")
    d.wait_for(f"N01_UPGRADE_BOOT_BLOCK current=1 acknowledged=0 state={before['state']}")
    assert upgrade_step("核对升级批准", "approval_readonly", "已核对升级批准 · 等待显式确认") == before
    no_page("upgrade_approval_readonly")
    after = upgrade_step("核验旧版冷开", "old_blocked_approval", "旧版冷开被保护校验拒绝")
    assert after["draft"] == before["draft"] and after["approval"] == before["approval"]
    after = upgrade_step("确认升级批准", "approval_confirmed", "升级批准已确认 · 新版未启用")
    assert after["draft"] == before["draft"] and after["approval"] == before["approval"]
    no_page("upgrade_confirm_only")
    after = upgrade_step("启用已确认新版", "activation_enabled", "新版已启用一次")
    assert after["draft"] == before["draft"] and after["approval"] == before["approval"]
elif recovery == "upgrade-activation":
    control("批准改版", "N01_PROTECTED_REVISION", "改版已模拟批准 · 未启用")
    assert travel.receipts() == [row]
    before = upgrade_step("模拟丢升级启用回执", "activation_reply_lost", "改版启用结果待核实")
    interrupted_restart("upgrade_activation_pending")
    d.wait_for(f"N01_RECOVERY_BOOT_BLOCK state={before['state']} fence=started")
    assert upgrade_step("模拟升级回执不可查", "activation_unknown", "改版启用结果待核实") == before
    no_page("upgrade_activation_unknown")
    assert upgrade_step("核对升级启用", "activation_readonly", "已核对原升级启用回执 · 等待恢复") == before
    no_page("upgrade_activation_readonly")
    after = upgrade_step("核验旧版冷开", "old_blocked_activation", "旧版冷开被保护校验拒绝")
    assert after["draft"] == before["draft"] and after["approval"] == before["approval"]
    after = upgrade_step("恢复原新版", "activation_recovered", "已恢复原新版 · 可以重开")
    assert after["draft"] == before["draft"] and after["approval"] == before["approval"]
else:
    control("批准改版", "N01_PROTECTED_REVISION", "改版已模拟批准 · 未启用")
    assert travel.receipts() == [row]
    control("启用改版", "N01_PROTECTED_ENABLED", "新版已启用一次")
if recovery.startswith("upgrade-"):
    no_page("upgrade_recovered_before_open")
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
if hot.startswith("after-upgrade-"):
    from drive_n06_hot import run_upgrade

    run_upgrade(row, hot, opened)
    raise SystemExit(0)
if management:
    from drive_management import run

    run(row)
    raise SystemExit(0)
if retained:
    from drive_retained import run

    run(row, "protected")
    raise SystemExit(0)
opened(2, row)
print(f"N01_PROTECTED_ANDROID_OK builds=2 activations=2 same_install=1 case={recovery}", flush=True)
