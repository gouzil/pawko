"""Bounded local test pipes. All operation and replay decisions belong to shared Rust."""
import json
import os
import re
import secrets
import subprocess
import sys
from pathlib import Path

MAX_LINE = 4096


def exchange(command, request, *, env=None, expect=0, diagnostic=None, capture=None):
    line = json.dumps(request, ensure_ascii=False, separators=(",", ":")).encode() + b"\n"
    if len(line) > MAX_LINE:
        raise ValueError("request exceeds the isolated test line limit")
    # Keep stdin open while waiting. A runner that accidentally relies on EOF must time out.
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, env=env) as proc:
        try:
            proc.stdin.write(line)
            proc.stdin.flush()
            code = proc.wait(timeout=15)
        except BaseException:
            proc.kill()
            proc.wait()
            raise
        out = proc.stdout.read(MAX_LINE + 1)
        error = proc.stderr.read(MAX_LINE + 1)
    if code != expect or len(out) > MAX_LINE or len(error) > MAX_LINE:
        raise RuntimeError(f"unexpected child exit={code}, stdout={len(out)}, stderr={len(error)}")
    if diagnostic is not None:
        diagnostic(error.decode("utf-8"))
    if expect:
        if out:
            raise RuntimeError("lost-receipt process unexpectedly replied")
        return None
    if not out.endswith(b"\n") or out.count(b"\n") != 1:
        raise RuntimeError("expected a single response line")
    response = json.loads(out.decode("utf-8"))
    if not isinstance(response, dict):
        raise RuntimeError("invalid response")
    if capture is not None:
        capture(out)
    return response


def android_command(serial, directory, install):
    if not re.fullmatch("[0-9a-f]{32}", install):
        raise ValueError("invalid synthetic installation")
    adb = ["adb", "-s", serial]
    real = os.environ.get("PAWKO_REAL_DEVICE")
    if real is not None:
        # Explicit physical-device path. Only the pinned handset is accepted; AVD entries never set this.
        allowed = (real, real + "._adb-tls-connect._tcp")
        if real != "adb-a8012cb-mG27u7" or serial not in allowed:
            raise ValueError("pinned physical device required")
        if not re.fullmatch(r"/data/local/tmp/pawko-p08-android-[a-zA-Z0-9]{8}", directory):
            raise ValueError("isolated device and temporary path required")
        return [*adb, "shell", "-T", f"TMPDIR={directory} {directory}/phone phone {install}"]
    if serial != "emulator-5598" or not re.fullmatch(
            r"/data/local/tmp/pawko-p08-android-[a-zA-Z0-9]{8}", directory):
        raise ValueError("isolated device and temporary path required")
    for field, expected in (("name", "pawko_nsh_test"),
                            ("path", str(Path.cwd() / "build/nsh-avd/pawko_nsh_test.avd"))):
        if subprocess.check_output([*adb, "emu", "avd", field], text=True, timeout=8).splitlines()[0] != expected:
            raise RuntimeError("unexpected AVD")
    return [*adb, "shell", "-T", f"TMPDIR={directory} {directory}/phone phone {install}"]


if __name__ == "__main__":

    serial, directory = sys.argv[1:]
    # Shell read terminates on LF. Check a multibyte line, stderr split, restart and remote exit status.
    adb = android_command(serial, directory, secrets.token_hex(16))[:-1]
    fixture = {"probe": "合成\n"}
    size = len(json.dumps(fixture, ensure_ascii=False, separators=(",", ":")).encode()) + 1
    fixture["probe"] += "a" * (MAX_LINE - size)
    for _ in range(2):
        result = exchange([*adb, 'test ! -t 0 && test ! -t 1 && test ! -t 2 || exit 2; '
                                 'IFS= read -r line || exit 3; printf "%s\\n" "$line"; echo synthetic >&2'], fixture)
        assert result == fixture
    exchange([*adb, 'IFS= read -r line || exit 3; exit 73'], {"probe": "exit"}, expect=73)
    try:
        exchange([*adb, 'exit 4'], {"probe": fixture["probe"] + "x"})
    except ValueError:
        pass
    else:
        raise AssertionError("excess input accepted")
    print("P08_ADB_NO_TTY_UTF8_4096_STDERR_EXIT_73_OK")
