"""Run the pinned restart assertions with the phone process and its source on Android."""

import contextlib
import io
import runpy
import subprocess
import sys
from collections import Counter
from pathlib import Path

from transport import android_command

serial, remote, binary, script, *options = sys.argv[1:]
if not __debug__:
    sys.exit("Assertions required")
source = Path(script).read_text()
calls = Counter()
phone_pids = set()
traffic = Counter()


def launch(role, install):
    if role == "mac":
        return [binary, role, install]
    assert role == "phone"
    adb = android_command(serial, remote, install)
    adb[-1] = 'echo "ANDROID_PID=$$" >&2; exec env ' + adb[-1]
    return adb


def offline(install):
    command = android_command(serial, remote, install)[:-1]
    folder = f"{remote}/pawko-p08-phone-{install}"
    subprocess.run(
        [
            *command,
            f"cd {folder} && test -d source && mv source offline && test ! -e source",
        ],
        check=True,
        timeout=10,
        capture_output=True,
    )


def observe(role, action, data):
    if role == "phone":
        traffic["submissions"] += data.get("submissions", 0)
        traffic["material"] += data.get("payload_bytes", 0)
        traffic["queries_prepared"] += "query_bytes" in data
        if action == "send":
            traffic["initial_wire"] = data["wire_bytes"]
        if "query_bytes" in data:
            assert data["query_bytes"] == 109
    if action == "query":
        print("query", data["status"], "write_calls", data["write_calls"])
        traffic["queries_sent"] += 1
        if data["status"] == "verified":
            assert data["cover"] == 2
    if action == "late":
        assert data["status"] == "stale"
    if action == "stats":
        print(
            "snapshot",
            data["revision"],
            data["state"],
            data["agent"],
            data["scheduler"],
            "cover",
            data["cover"],
            "progress",
            data["progress"],
            "checkpoints",
            data["checkpoints"],
            "exports",
            data["exports"],
        )


def adapt(old, new):
    global source
    assert source.count(old) == 1
    source = source.replace(old, new)


# Only change process placement, source parking and observations in the hash-pinned runner.
adapt("[binary, role, install]", "launch(role, install)")
adapt(
    '    private = next(Path(tmp).glob("*-phone-*/source"))\n    private.rename(Path(tmp) / "offline")',
    "    offline(install)",
)
adapt(
    "    roles.add(child.pid)",
    """    roles.add(child.pid)
    calls[role, action, code] += 1
    if discard or code:
        print("boundary", role, action, "exit", code, "discard", int(discard))
    if role == "phone":
        marker, diagnostics = diagnostics.split(b"\\n", 1)
        assert marker.startswith(b"ANDROID_PID=")
        pid = int(marker.split(b"=")[1])
        assert pid > 1 and pid not in phone_pids
        phone_pids.add(pid)""",
)
adapt(
    "    data = json.loads(reply)",
    "    data = json.loads(reply)\n    observe(role, action, data)",
)
if options:
    assert options in (["--agent-rebind"], ["--agent-staged"], ["--interrupt"])
    adapt(
        '    if point:\n        assert role == "mac" and not discard',
        '    if point:\n        print("injected", point)\n        assert role == "mac" and not discard',
    )
runner = Path(script).parents[3] / ("android_restart" + "".join(options) + ".py")
with runner.open("x") as out:
    out.write(source)
sys.argv = [str(runner), binary, *options]
events = io.StringIO()
with contextlib.redirect_stdout(events):
    try:
        runpy.run_path(
            str(runner),
            init_globals={
                "launch": launch,
                "offline": offline,
                "calls": calls,
                "phone_pids": phone_pids,
                "observe": observe,
            },
        )
    except SystemExit as stop:
        if stop.code != 0:
            raise
assert len(phone_pids) == sum(n for (role, _, _), n in calls.items() if role == "phone")
assert (
    traffic["submissions"]
    == calls["phone", "send", 0]
    == calls["mac", "receive", 0]
    == 1
)
assert traffic["material"] == 138 and traffic["initial_wire"] == 605
if options:
    expected = 3 if options == ["--interrupt"] else 1
    assert calls["mac", "switch-agent", 75] == 1
    if expected == 3:
        assert calls["mac", "approve-loss", 75] == calls["mac", "switch-scheduler", 75] == 1
    else:
        assert calls["mac", "approve", 2] == calls["mac", "reject", 2] == 1
        assert calls["mac", "resume-review", 2] == 2
    assert sum(n for (_, _, code), n in calls.items() if code == 75) == expected
for line in events.getvalue().splitlines():
    if line.startswith(
        (
            "injected ",
            "export_synced ",
            "boundary ",
            "snapshot ",
            "query ",
            "P034 ",
            "preserved ",
            "agent replay=",
            "export_loss ",
            "scheduler submitted",
            "absent ",
            "late=",
            "same_request_replays ",
            "delayed_same_requests ",
        )
    ):
        print(line)
for (role, action, code), n in calls.items():
    print(role, action, f"exit={code} calls={n}")
assert traffic["queries_sent"] == calls["mac", "query", 0]
print(
    "P034_ANDROID_MAC_OK",
    *options,
    "android_processes",
    len(phone_pids),
    "mac_processes",
    sum(calls.values()) - len(phone_pids),
    dict(traffic),
)
