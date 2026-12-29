"""System taps on the NSH probe. The only test bridge is a disposable run-as mailbox."""

import base64
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
from pathlib import Path

from transport import exchange

serial, app, remote, binary = sys.argv[1:]
if (
    sys.flags.optimize
    or serial != "emulator-5598"
    or app != "com.example.pawkop08window"
):
    raise RuntimeError("isolated test and assertions required")
if not re.fullmatch("/data/local/tmp/pawko-p08-ui-[A-Za-z0-9]{8}", remote):
    raise RuntimeError("invalid private UI scratch directory")
golden = re.search(
    r'const EXPECTED: &str = "([a-zA-Z0-9_-]{43})"',
    Path(os.environ["P08_PINNED_SOURCE"]).read_text(),
)[1]
adb = ["adb", "-s", serial]


def device(*args, data=None):
    return (
        subprocess.check_output([*adb, *args], input=data, timeout=15).decode().strip()
    )


def private(*args, data=None):
    return device("shell", "-T", "run-as", app, *args, data=data)


def screen(*required, absent=()):
    for _ in range(6):
        assert device("shell", "pidof", app) == pid
        device("shell", "uiautomator", "dump", remote + "/ui.xml")
        xml = ET.fromstring(device("shell", "cat", remote + "/ui.xml"))
        labels = {
            node.get("text"): node.get("bounds")
            for node in xml.iter("node")
            if node.get("package") == app and node.get("text")
        }
        if all(t in labels for t in required) and not set(labels).intersection(absent):
            return labels
        time.sleep(0.2)
    raise RuntimeError(f"missing {required}, observed isolated controls {list(labels)}")


def tap(label, *expected, absent=()):
    root = screen(label, *expected, absent=absent)
    x, y, right, bottom = map(int, re.findall(r"\d+", root[label]))
    assert 0 <= x < right <= 1080 and 0 <= y < bottom <= 1920
    assert any(
        "topResumedActivity=" in line and app + "/" in line
        for line in device("shell", "dumpsys", "activity", "activities").splitlines()
    )
    assert device("shell", "pidof", app) == pid
    device("shell", "input", "tap", str((x + right) // 2), str((y + bottom) // 2))
    print("tap", label, "x", (x + right) // 2, "y", (y + bottom) // 2, flush=True)


def read(step):
    for _ in range(60):
        if step in private("ls", folder).splitlines():
            line = private("cat", folder + "/" + step)
            assert len(line.encode()) <= 4096
            return json.loads(line)
        time.sleep(0.1)
    raise RuntimeError("missing private response " + step)


def reply(step, result):
    line = json.dumps(result, separators=(",", ":")).encode()
    assert len(line) <= 4096
    tmp = folder + "/response.tmp"
    assert private("tee", tmp, data=line).encode() == line
    private("mv", tmp, folder + "/" + step + ".reply")


def run(case, root):
    global pid, folder
    device("shell", "am", "force-stop", app)
    private("mkdir", "-p", "files")
    previous = set(private("ls", "files").splitlines())
    device("shell", "am", "start", "-W", "-n", app + "/com.longbridge.nsh.AppActivity")
    pid = device("shell", "pidof", app)
    assert pid.isdigit()
    print("CASE", case, flush=True)
    tap("查看执行位置")
    details = "画册 · fixture-mac · 仅在 Mac 执行"
    scope = "仅发送 red.png 和 blue.png，第 2 张为封面"
    choices = ("拒绝传送", "允许一次并模拟撤权", "允许仅发送这两张")
    screen(details, scope, *choices, absent=("仅核对结果",))
    (install,) = [
        name
        for name in set(private("ls", "files").splitlines()) - previous
        if re.fullmatch("[0-9a-f]{32}", name)
    ]
    folder = "files/" + install
    home = folder + "/pawko-p08-phone-" + install
    vault = root / ("pawko-p08-mac-" + install)
    assert private("stat", "-c", "%a", folder) == "700"
    assert private("stat", "-c", "%u", folder) == private("id", "-u")
    assert not vault.exists() and not private("ls", home)
    assert not {"submitted", "pending", "blocked"}.intersection(
        private("ls", folder).splitlines()
    )
    print("NSH", details, scope, "local_exporter=absent uid=app", flush=True)
    if case in ("deny", "revoked"):
        tap("拒绝传送" if case == "deny" else "允许一次并模拟撤权", details, scope)
        screen(
            "已拒绝，未发送素材" if case == "deny" else "授权已撤销，未发送素材",
            absent=(*choices, "仅核对结果"),
        )
        assert read("blocked") == {
            "status": "denied",
            "payload_bytes": 0,
            "submissions": 0,
        }
        assert not {"submitted", "pending"}.intersection(
            private("ls", folder).splitlines()
        )
        assert "dispatch" not in private("ls", home).splitlines()
        assert not private("find", home, "-name", "out_\\*") and not vault.exists()
        print("denied bytes=0 submissions=0 dispatch=absent receiver_calls=0 exports=0")
        return

    env = {"TMPDIR": str(root), "PATH": "/usr/bin:/bin"}

    def mac(action, expect=0, **fields):
        logs = []
        result = exchange(
            [binary, "mac", install],
            {"action": action, **fields},
            env=env,
            expect=expect,
            diagnostic=logs.append,
        )
        return result, logs[0]

    def stats(state, count):
        observed, _ = mac("stats")
        assert observed["state"] == state and observed["task"] == offer["task"]
        assert observed["exports"] == count and observed["cover"] == 2
        assert observed["confirmed"] == bool(count) and observed["preview"] == golden
        assert len(list(vault.glob("out_*"))) == count
        print(
            "mac",
            observed["state"],
            "checkpoints",
            observed["checkpoints"],
            "exports",
            count,
            flush=True,
        )

    tap("允许仅发送这两张", details, scope)
    submitted = read("submitted")
    assert submitted["status"] == "submitted" and submitted["submissions"] == 1
    assert (
        submitted["payload_bytes"] == 138 and submitted["frame"]["install"] == install
    )
    bundle = base64.b64decode(submitted["frame"]["wire"], validate=True)
    assert len(bundle) == submitted["wire_bytes"] == 605
    offer = json.loads(bundle)
    assert (
        offer["package"] == "画册"
        and offer["interface"] == 1
        and offer["package_version"] == "1.0.0"
    )
    assert offer["executor"] == "fixture-mac" and offer["cover"] == 2
    assert [p[0] for p in offer["photos"]] == ["red.png", "blue.png"]
    assert (
        sum(len(p[1]) for p in offer["photos"]) == 138 and b"excluded.png" not in bundle
    )
    for name, data in offer["photos"]:
        assert (
            private("sha256sum", home + "/source/" + name).split()[0]
            == hashlib.sha256(bytes(data)).hexdigest()
        )
    review, _ = mac("receive", frame=submitted["frame"])
    assert review["status"] == "review" and review["write_calls"] == 0
    assert all(
        review[k] == offer[k] for k in ("task", "operation", "executor", "cover")
    )
    stats("ready", 0)
    reply("submitted", review)
    screen("已提交两张，等待 Mac 独立确认", "仅核对结果", details, absent=choices)
    print("NSH review submissions=1 files=2 bytes=138 wire=605 cover=2")
    stats("ready", 0)
    _, log = mac("approve-loss", expect=73, review=review["review"])
    assert log.count("write_calls=1 receipt=lost") == 1
    assert log.count("P034 exports ") == 1 and log.count("P08 mac_pid=") == 1
    print("mac explicit approve-loss exit=73 stdout=empty write_calls=1")
    stats("submitted", 1)
    (only,) = vault.glob("out_*")

    def original():
        return (
            only.stat().st_ino,
            only.stat().st_mtime_ns,
            hashlib.sha256(only.read_bytes()).digest(),
        )

    before = original()
    assert before[0] > 0 and only.stat().st_nlink == 1
    private("mv", home + "/source", home + "/source.offline")
    tap("仅核对结果", "已提交两张，等待 Mac 独立确认", absent=choices)
    pending = read("pending")
    assert (
        pending["status"] == "pending"
        and pending["payload_bytes"] == pending["submissions"] == 0
    )
    query = base64.b64decode(pending["frame"]["wire"], validate=True)
    assert pending["query_bytes"] == len(query) == 109
    assert json.loads(query) == {
        "query": offer["operation"],
        "task": offer["task"],
        "executor": offer["executor"],
    }
    answer, log = mac("query", frame=pending["frame"])
    assert (
        answer["status"] == "verified"
        and answer["cover"] == 2
        and answer["write_calls"] == 0
    )
    assert answer["frame"]["digest"] == golden and answer["frame"]["install"] == install
    assert all(
        answer["frame"][k] == offer[k] for k in ("executor", "task", "operation")
    )
    assert (
        "reconcile_reads=1 delivery_reads=1 write_calls=0 cover=2" in log
        and f"P08 verified={golden}" in log
    )
    assert "P034 exports " not in log
    assert len(list(vault.glob("out_*"))) == 1 and original() == before
    reply("pending", answer)
    screen("已核实唯一结果，封面为第 2 张", details, absent=(*choices, "仅核对结果"))
    stats("verified", 1)
    assert not {"pending", "submitted"}.intersection(private("ls", folder).splitlines())
    assert original() == before and not private("find", home, "-name", "out_\\*")
    print(
        "NSH phone_accept=verified query=109 extra_material=0 delivery_reads=1 digest_ok=1 cover=2 same_export=1"
    )


with tempfile.TemporaryDirectory(
    dir=os.environ["TMPDIR"], prefix="p08-window-"
) as temp:
    directory = Path(temp)
    assert directory.stat().st_mode & 0o777 == 0o700
    for scenario in ("deny", "revoked", "approve-loss"):
        run(scenario, directory)
    print("P08_NSH_WINDOW_ANDROID_MAC_OK")
