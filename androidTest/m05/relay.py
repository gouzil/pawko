"""Drive one disposable emulator package, observing the host independently of the page."""

import hashlib
import json
import os
import re
import signal
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
from pathlib import Path

serial, app, remote = sys.argv[1:]
if (
    not __debug__
    or serial != "emulator-5598"
    or app != "com.example.pawkom05map"
    or not re.fullmatch("/data/local/tmp/pawko-p08-ui-[A-Za-z0-9]{8}", remote)
):
    raise RuntimeError("dedicated AVD and assertions required")
adb = ["adb", "-s", serial]


def device(*args, data=None):
    return subprocess.check_output([*adb, *args], input=data, timeout=15).decode().strip()


def private(*args, data=None):
    return device("shell", "-T", "run-as", app, *args, data=data)


def start():
    policy = device("shell", "dumpsys", "window", "policy")
    assert "showing=false" in policy and "screenState=SCREEN_STATE_ON" in policy
    device("shell", "am", "start", "-W", "-n", app + "/com.longbridge.nsh.AppActivity")
    pid = device("shell", "pidof", app)
    assert pid.isdigit()
    return pid


def labels():
    assert device("shell", "pidof", app) == pid
    assert any(
        "topResumedActivity=" in line and app + "/" in line
        for line in device("shell", "dumpsys", "activity", "activities").splitlines()
    )
    policy = device("shell", "dumpsys", "window", "policy")
    assert "showing=false" in policy and "screenState=SCREEN_STATE_ON" in policy
    # One dump returned 255 after the final tap. Reobserve once without replaying input.
    for attempt in range(2):
        try:
            device("shell", "uiautomator", "dump", remote + "/ui.xml")
            break
        except subprocess.CalledProcessError as error:
            if attempt or error.returncode != 255 or device("shell", "pidof", app) != pid:
                raise
            print("M05_DUMP rc=255 observe_again=1 tap_repeated=0", flush=True)
    tree = ET.fromstring(device("shell", "cat", remote + "/ui.xml"))
    assert {n.get("package") for n in tree.iter("node") if n.get("package")} == {app}
    return [(n.get("text"), n.get("bounds")) for n in tree.iter("node") if n.get("text")]


def tap(label):
    (bounds,) = [box for text, box in labels() if text == label]
    x, y, right, bottom = map(int, re.findall(r"\d+", bounds))
    assert 0 <= x < right <= 1080 and 0 <= y < bottom <= 1920
    device("shell", "input", "tap", str((x + right) // 2), str((y + bottom) // 2))
    print("TAP", label, bounds, flush=True)


def sha(content):
    return hashlib.sha256(content).hexdigest()


def wait_for(test, limit=5):
    end = time.monotonic() + limit
    while time.monotonic() < end:
        if test():
            return
        time.sleep(0.01)
    raise RuntimeError("missing test barrier")


def phone(name):
    return subprocess.check_output(
        [*adb, "exec-out", "run-as", app, "cat", "files/" + name], timeout=4
    )


def idle_mac():
    # Test controller and executable must not overlap another background Mac pass.
    names = subprocess.check_output(["ps", "-axo", "comm="], text=True).splitlines()
    assert not any("/PawkoTest.app/" in name for name in names)
    # Restrict the overlap check to test controllers, without printing command lines.
    assert (
        subprocess.run(
            ["pgrep", "-f", r"[/ ]mac-m03-restart[.]py( |$)"],
            stdout=subprocess.DEVNULL,
            check=False,
        ).returncode
        == 1
    )


def relay():
    root = Path(os.environ["PAWKO_M05_BASE"]).resolve()
    assert (
        root.parent == Path("/private/tmp")
        and root.name.startswith("pawko-android-m05.")
        and root.stat().st_mode & 0o777 == 0o700
    )
    src = root / "mac-source"
    (package,) = (root / "runs").glob("*/PawkoTest.app")
    prog = package / "Contents/MacOS/Pawko"
    assert prog.resolve().is_relative_to(root)
    assert (
        "app.setActivationPolicy(.accessory)"
        in next((src / "mac").glob("NativeEntry*.swift")).read_text()
    )
    profile = next(
        x.split("'", 2)[1]
        for x in (src / "tools/test-mac-native.sh").read_text().splitlines()
        if x.startswith("profile=")
    )
    assert "(deny network* (remote ip))" in profile
    main = (src / "mac/Main.swift").read_text()
    assert (
        "window.makeKeyAndOrderFront" not in main
        and "NSApp.activate(" not in main
        and "!NSApp.isActive" in main
    )
    subprocess.run(["codesign", "--verify", "--deep", "--strict", package], check=True)
    data = (src / "mac/nsh-host/interaction_fixture.rs").read_text()
    payload = re.search(rb'let bytes = b"(tile-A_.+?)";', data.encode())[1]
    assert len(payload) == 56 and sha(payload) in Path("androidTest/m05/map.rs").read_text()
    run = root / "check"
    run.mkdir(mode=0o700)
    folder = run / "interview"
    idle_mac()
    global pid
    pid = start()
    if "files" in private("ls").splitlines():
        assert "task" not in private("ls", "files").splitlines()
    tap("下载本地样例")
    wait_for(lambda: "request-0" in private("ls", "files").splitlines())
    job = private("cat", "files/task")
    assert re.fullmatch(r"map-[a-f0-9]{32}", job)
    assert "下载中 · 地图 0/56" in dict(labels())
    libs = private("cat", f"/proc/{pid}/maps")
    assert "libnsh.so" in libs and "libart.so" in libs
    print("M05_PROCESS rust_nsh=1 system_art=1", flush=True)
    before = time.time_ns() // 1_000_000
    avd = int(device("shell", "date", "+%s%3N"))
    after = time.time_ns() // 1_000_000
    print(
        "M05_CLOCK emulator_minus_host_ms",
        avd - after - 1,
        avd - before + 1,
        flush=True,
    )
    print(
        "M05_PHONE started task=" + job,
        "pid=" + pid,
        "synthetic_data_sha256=" + sha(payload),
        flush=True,
    )
    idle_mac()
    env = {
        "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
        "HOME": str(root / "home"),
        "TMPDIR": str(run),
        "PAWKO_M05_ONLY": "1",
        "PAWKO_SKIP_PANEL": "1",
        "PAWKO_TEST_ENTRIES": "1",
        "PYTHONDONTWRITEBYTECODE": "1",
    }
    report = run / "voice-interview.log"
    steps = ("begin", "barge", "target", "wrong", "stale", "deliver", "repeat", "late")
    events = ["status"] + ["m05-" + name for name in steps[1:]]
    with (run / "controller.log").open("xb") as out:
        proc = subprocess.Popen(
            ["/usr/bin/python3", "test/mac-m03-restart.py", prog, run, profile],
            cwd=src,
            stdout=out,
            stderr=subprocess.STDOUT,
            env=env,
            start_new_session=True,
        )
        try:
            started = time.monotonic_ns()
            for i, op in enumerate(steps):
                offset = i * 7
                demand = folder / f"m05-{offset}.need"
                wait_for(lambda demand=demand: demand.exists() or proc.poll() is not None, 15)
                assert demand.is_file() and proc.poll() is None, op
                entry = demand.read_text().split()
                assert entry[:2] == [op, "sub-1"] and len(entry) == 6, entry
                assert entry[4] == (["进行中"] * 2 + ["暂停中"] * 3 + ["已暂停"] * 3)[i]
                at = time.monotonic_ns()
                if i:
                    lines = report.read_text().splitlines()
                    assert sum(x.startswith("NATIVE_M05_UI ") for x in lines) == i
                    assert (
                        next(x for x in reversed(lines) if x.startswith("NATIVE_M05_UI ")).split()[
                            1
                        ]
                        == events[i - 1]
                    )
                    assert (folder / "map.offline").read_bytes() == payload[:offset]
                # Prove a missing Android response cannot advance the Mac on its own.
                assert f"saved-{i}" not in private("ls", "files").splitlines()
                assert phone("map.part") == payload[:offset]
                assert private("cat", f"files/request-{i}") == f"{job} {offset} 7"
                assert device("shell", "pidof", app) == pid
                assert not demand.with_suffix(".reply").exists()
                part = demand.with_suffix(".block").read_bytes()
                assert part == payload[offset : offset + 7]
                reply = f"files/request-{i}.reply"
                assert private("tee", reply + ".tmp", data=part) == part.decode()
                private("mv", reply + ".tmp", reply)
                wait_for(lambda i=i: f"saved-{i}" in private("ls", "files").splitlines(), 2)
                receipt = json.loads(phone(f"saved-{i}"))
                assert (
                    receipt["task"],
                    receipt["pid"],
                    receipt["seq"],
                    receipt["bytes"],
                    receipt["done"],
                ) == (job, int(pid), i, offset + 7, i == 7)
                saved = phone("map.offline" if i == 7 else "map.part")
                assert len(saved) == offset + 7 and saved == payload[: len(saved)]
                assert sha(part) == receipt["block"] and sha(saved) == receipt["digest"]
                # Only the range read back from the Android output may release this Mac turn.
                temp = demand.with_suffix(".incoming")
                temp.write_bytes(saved[offset:])
                temp.rename(demand.with_suffix(".reply"))
                print(
                    "M05_SYNC",
                    i,
                    "event=" + op,
                    "request=" + ",".join(entry[1:]),
                    "phone=" + job,
                    "block=" + sha(part),
                    "stored=" + str(len(saved)),
                    "digest=" + sha(saved),
                    "device_ms=" + str(receipt["utc_ms"]),
                    "need_us=" + str((at - started) // 1000),
                    "relay_us=" + str((time.monotonic_ns() - started) // 1000),
                    flush=True,
                )
            assert proc.wait(timeout=15) == 0
        finally:
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGTERM)
                proc.wait(timeout=6)
    results = (run / "controller.log").read_text().splitlines()
    assert "NATIVE_M05_ONLY_PASS" in results
    assert sum(l.startswith("NATIVE_M05_UI ") for l in results) == 8
    assert any(x.startswith("NATIVE_M05_CHILD_PASS ") for x in results)
    for line in results:
        if line.startswith(("NATIVE_M05_", "NATIVE_M02_")):
            print(line)
    logs = report.read_text().splitlines()
    rows = [json.loads(x.split(" ", 1)[1]) for x in logs if x.startswith("NATIVE_M05_STEP ")]
    for i, row in enumerate(rows):
        request = (folder / f"m05-{7*i}.need").read_text()
        expected = " ".join(
            str(row[k]) for k in ("event", "target", "revision", "segments", "phase", "generation")
        )
        assert request == expected
        assert row["bytes"] == 7 * (i + 1)
        assert row["label"].endswith(f"地图 {row['bytes']}/56")
    assert len(rows) == 8
    assert [r["event"] for r in rows] == list(steps)
    assert (folder / "map.offline").read_bytes() == phone("map.offline") == payload
    assert "map.part" not in private("ls", "files").splitlines()
    print(
        "M05_MAP_READBACK bytes=56 partial_removed=1 phone_sha256=" + sha(phone("map.offline")),
        flush=True,
    )
    tap("回读下载进度")
    final = "地图 56/56 · 本机回读通过"
    assert final in dict(labels())
    print("M05_AVD_UI", final)
    assert device("shell", "pidof", app) == pid
    (out,) = [f for f in folder.glob("m02-*/**/out_*") if f.is_file()]
    assert out.stat().st_size > 0 and out.name == "out_" + out.parents[1].name[4:]
    print(
        "M05_PAIRED_TEST job=" + job,
        "same_pid=1 real_pair=0 transport=p08_run_as digest=" + sha(payload),
        "phone=56 executor=sub-1 file_count=1 sealed_sha256=" + sha(out.read_bytes()),
        flush=True,
    )


relay()
