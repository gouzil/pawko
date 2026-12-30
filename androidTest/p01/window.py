"""Drive one disposable emulator package, observing the host independently of the page."""
from collections import Counter
import json
from pathlib import Path
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

serial, app, remote = sys.argv[1:]
if (not __debug__ or serial != "emulator-5598" or app != "com.example.pawkop01catalog"
        or not re.fullmatch("/data/local/tmp/pawko-p08-ui-[A-Za-z0-9]{8}", remote)):
    raise RuntimeError("dedicated AVD and assertions required")
adb = ["adb", "-s", serial]


def device(*args, data=None):
    return subprocess.check_output([*adb, *args], input=data, timeout=15).decode().strip()


def private(*args, data=None):
    return device("shell", "-T", "run-as", app, *args, data=data)


def profile(name):
    assert name in ("normal", "disabled", "incompatible", "only-mac", "offline")
    private("mkdir", "-p", "files")
    assert private("tee", "files/profile", data=name.encode()) == name


def start():
    policy = device("shell", "dumpsys", "window", "policy")
    assert "showing=false" in policy and "screenState=SCREEN_STATE_ON" in policy
    device("shell", "am", "start", "-W", "-n", app + "/com.longbridge.nsh.AppActivity")
    pid = device("shell", "pidof", app)
    assert pid.isdigit()
    return pid


def labels():
    assert device("shell", "pidof", app) == pid
    assert any("topResumedActivity=" in line and app + "/" in line
               for line in device("shell", "dumpsys", "activity", "activities").splitlines())
    policy = device("shell", "dumpsys", "window", "policy")
    assert "showing=false" in policy and "screenState=SCREEN_STATE_ON" in policy
    device("shell", "uiautomator", "dump", remote + "/ui.xml")
    tree = ET.fromstring(device("shell", "cat", remote + "/ui.xml"))
    assert {n.get("package") for n in tree.iter("node") if n.get("package")} == {app}
    return [(n.get("text"), n.get("bounds")) for n in tree.iter("node") if n.get("text")]


def tap(label):
    (bounds,) = [box for text, box in labels() if text == label]
    x, y, right, bottom = map(int, re.findall(r"\d+", bounds))
    assert 0 <= x < right <= 1080 and 0 <= y < bottom <= 1920
    device("shell", "input", "tap", str((x+right)//2), str((y+bottom)//2))
    print("TAP", label, bounds, flush=True)


def effects():
    if "effects" not in private("ls", "files").splitlines():
        return Counter()
    return Counter(private("cat", "files/effects").splitlines())


def verify(button, selected, actor, mode, local, mac, checked=True):
    tap(button)
    for _ in range(40):
        if "observation" in private("ls", "files").splitlines():
            snap = json.loads(private("cat", "files/observation"))
            if snap["revision"] == revision + 1:
                break
        time.sleep(.12)
    else:
        raise RuntimeError("no fresh native snapshot")
    for _ in range(3):
        tree = labels()
        visible = [label for label, _ in tree]
        if len([s for s in visible if " · " in s]) == 2 + 3 * len(snap["rows"]):
            break
    print("SCREEN", snap["revision"], *visible, sep=" | ", flush=True)
    assert "宿主快照 " + str(snap["revision"]) in visible
    assert snap["profile"] == mode and snap["probed"] == checked
    assert snap["ticket_current"] == actor
    assert snap["provider"] == ("画册" if actor else None)
    assert [row["id"] for row in snap["rows"] if row["selected"]] == ([selected] if selected else [])
    print("HOST", "profile="+mode, "chosen="+str(selected), "ticket="+str(snap["ticket_current"]),
          "effective="+str(snap["provider"]), flush=True)
    states = {"本机/紧凑": ("未启用", False if checked else None),
              "Alt/紧凑": ("平台不兼容", None), "Mac/画册": mac}
    if local:
        states["本机/画册"] = local
    assert {row["id"] for row in snap["rows"]} == states.keys()
    expected = []
    for row in snap["rows"]:
        name = row["id"]
        state, actual = states[name]
        assert row["actual"] is actual
        assert row["installed"] == name.startswith("本机/")
        loc = "本机已装" if row["installed"] else "本机未装"
        title = f"{name} · 内置 · 1.0.0 · {loc}"
        deps = "必需 album.auth@1 · 可选 album.notes@1" if name.endswith("画册") else "必需 无 · 可选 无"
        observed = "未观测" if actual is None else "未生效" if not actual else "本机生效" if row["installed"] else "远端报告生效"
        pick = "已选" if name == selected else "未选"
        expected.extend([title, deps, f"{pick} · {state} · {observed}"])
    assert [s for s in visible if " · " in s][2:] == expected, expected
    assert all(0 <= y < b <= 1920 for _, box in tree for _, y, _, b in [map(int,re.findall(r"\d+",box))])
    return snap["revision"]


profile("normal")
pid = start()
uid = private("id", "-u")
assert uid.isdigit() and int(uid) >= 10000
revision = 0
mac_up = ("仅远端", True)
local_unknown = ("已启用", None)
revision = verify("读取清单", None, False, "normal", local_unknown, mac_up, False)
local = "本机/画册"
remote_mac = "Mac/画册"
idle = ("已启用", False)
active = ("已启用", True)
refresh = "读取清单"
revision = verify(local + " · 内置 · 1.0.0 · 本机已装", local, False, "normal", local_unknown, mac_up, False)
revision = verify("观测本机", local, False, "normal", idle, mac_up)
revision = verify(refresh, local, False, "normal", idle, mac_up)
assert effects() == Counter()
print("READ_SELECT effects=empty")
revision = verify("启动观测对照", local, True, "normal", active, mac_up)
live = effects()
assert live == Counter({"export.reconcile":1, "activate":1})
revision = verify(refresh, local, True, "normal", active, mac_up)
revision = verify(remote_mac + " · 内置 · 1.0.0 · 本机未装", remote_mac, True, "normal", active, mac_up)
assert effects() == live
profile("offline")
revision = verify(refresh, None, True, "offline", active, ("离线", None))
revision = verify(remote_mac + " · 内置 · 1.0.0 · 本机未装", None, True, "offline", active, ("离线", None))
profile("normal")
revision = verify(refresh, None, True, "normal", active, mac_up)
revision = verify(local + " · 内置 · 1.0.0 · 本机已装", local, True, "normal", active, mac_up)
revision = verify("停止观测对照", local, False, "normal", idle, mac_up)
assert effects() == live
revision = verify("启动观测对照", local, True, "normal", active, mac_up)
live = effects()
assert live == Counter({"export.reconcile": 2, "activate": 2})
profile("disabled")
revision = verify(refresh, None, False, "disabled", ("未启用", False), mac_up)
revision = verify(local + " · 内置 · 1.0.0 · 本机已装", None, False, "disabled", ("未启用", False), mac_up)
profile("normal")
revision = verify(refresh, None, False, "normal", idle, mac_up)
revision = verify(local + " · 内置 · 1.0.0 · 本机已装", local, False, "normal", idle, mac_up)
profile("incompatible")
revision = verify(local + " · 内置 · 1.0.0 · 本机已装", None, False, "incompatible", ("平台不兼容", False), mac_up)
profile("only-mac")
revision = verify(refresh, None, False, "only-mac", None, mac_up)
revision = verify("本机/紧凑 · 内置 · 1.0.0 · 本机已装", None, False, "only-mac", None, mac_up)
revision = verify("Alt/紧凑 · 内置 · 1.0.0 · 本机未装", None, False, "only-mac", None, mac_up)
revision = verify(remote_mac + " · 内置 · 1.0.0 · 本机未装", remote_mac, False, "only-mac", None, mac_up)
assert effects() == live
assert "libnsh.so" in private("cat", f"/proc/{pid}/maps")
assert "libart.so" in private("cat", f"/proc/{pid}/maps")
print("P01 process art=1 libnsh=1")
old_pid = pid
profile("offline")
device("shell", "am", "force-stop", app)
private("rm", "files/observation")
pid = start()
assert old_pid != pid and private("id", "-u") == uid
revision = 0
revision = verify(refresh, None, False, "offline", local_unknown, ("离线", None), False)
profile("normal")
revision = verify(refresh, None, False, "normal", local_unknown, mac_up, False)
assert effects() == live
assert set(private("ls", "files").splitlines()) == {"effects","profile","observation"}
print("P01_REOPEN same_uid=1 new_pid=1 no_selection=1",dict(live),flush=True)

# Deliberately outside the page. Use the already consent-gated P08 phone and receiver
# on two private synthetic stores in the same disposable package.
def positive():
    import secrets
    from base64 import b64decode

    package_path = device("shell", "pm", "path", app).removeprefix("package:")
    assert package_path.endswith("/base.apk") and "/" + app + "-" in package_path
    binary = str(Path(package_path).parent / "lib/arm64/libphone.so")
    directory = "/data/user/0/" + app + "/files/control"
    private("mkdir", "-m", "700", directory)
    run = secrets.token_hex(16)

    def host(role, action, **fields):
        command = json.dumps({"action": action, **fields}, separators=(",", ":")).encode()
        import shlex
        args = shlex.join(["sh", "-c", 'export TMPDIR="$1"; exec "$2" "$3" "$4"',
                           "control", directory, binary, role, run])
        return json.loads(private(args, data=command+b"\n"))

    sent = host("phone", "send")
    assert sent["status"] == "submitted" and sent["submissions"] == 1
    raw = b64decode(sent["frame"]["wire"], validate=True)
    task = json.loads(raw)
    assert len(raw) == sent["wire_bytes"] and sent["payload_bytes"] == 138
    review = host("mac", "receive", frame=sent["frame"])
    assert review["status"]=="review" and review["write_calls"] == 0
    done = host("mac", "approve", review=review["review"])
    assert done == {"status":"written","write_calls":1}
    stats = host("mac", "stats")
    assert stats["exports"] == 1 and stats["cover"] == 2
    after = effects()
    print("P01_POSITIVE", "executor="+task["executor"], "material=",sent["payload_bytes"],
          "wire=",len(raw),"exports=",stats["exports"],"events=",dict(after),flush=True)
    assert after["album.read"] >= 3 and after["album.transfer"] == 2
    assert after["activate"] > live["activate"] and after["export"] >= 2
    assert after["submit"] == 1 and after["read_png"] == 2
    assert after["export.write"]>0 and after["export.confirm"]>0


positive()
print("P01_NSH_CATALOG_OK")
