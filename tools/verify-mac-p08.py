"""Check an existing synthetic P08 result on Mac. Never dispatch or approve."""
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def outputs(root):
    files = list(root.glob("out_*"))
    require(len(files) == 1, "expected a single existing encrypted output")
    f = files[0]
    info = f.lstat()
    require(stat.S_ISREG(info.st_mode) and info.st_uid == os.geteuid() and info.st_nlink == 1,
            "unexpected export file")
    return f.name, info.st_ino, hashlib.sha256(f.read_bytes()).digest()


def query(binary, temp, run, line):
    with subprocess.Popen([binary, "mac", run], env={"PATH": "/usr/bin:/bin", "TMPDIR": str(temp)},
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
        try:
            child.stdin.write(line)
            child.stdin.flush()
            child.wait(timeout=10)
            out, log = child.stdout.read(4098), child.stderr.read().decode()
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
        require(child.returncode == 0 and out.endswith(b"\n") and out.count(b"\n") == 1
                and len(out) <= 4097, "missing query reply")
        result = json.loads(out)
        require(result.get("status") == "verified" and result["cover"] == 2 and result["write_calls"] == 0,
                "output remains unverified")
        frame = result["frame"]
        require(frame["install"] == run and frame["executor"] == "fixture-mac"
                and frame["operation"] == "p08-synthetic-second-cover"
                and frame["task"] == "01234567-89ab-cdef-0123-456789abcdef"
                and frame["digest"] == "9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20",
                "different operation or result")
        require(f"P08 mac_pid={child.pid} operation={frame['operation']} " in log
                and "delivery_reads=1 write_calls=0 cover=2" in log
                and "P08 verified=" + frame["digest"] in log, "missing protected readback evidence")
        print("mac_pid", child.pid, "cover=2 delivery_reads=1 write_calls=0")
        return frame


def main(binary, temp, run):
    require(re.fullmatch("[a-f0-9]{32}", run), "invalid installation")
    base = Path(temp)
    require(base.is_absolute(), "private TMPDIR must be absolute")
    root = base / ("pawko-p08-mac-" + run)
    for path in (base, root):
        info = path.lstat()
        require(stat.S_ISDIR(info.st_mode) and info.st_uid == os.geteuid()
                and stat.S_IMODE(info.st_mode) == 0o700, "private installation required")
    request = json.loads(sys.stdin.buffer.readline(4098))
    require(request["status"] == "pending" and request["submissions"] == request["payload_bytes"] == 0
            and request["frame"]["install"] == run, "expected original pending query")
    line = json.dumps({"action": "query", "frame": request["frame"]}, separators=(",", ":")).encode() + b"\n"
    require(len(line) <= 4096, "query too large")
    before = outputs(root)
    first = query(binary, base, run, line)
    require(outputs(root) == before, "output changed during recovery")
    require(query(binary, base, run, line) == first and outputs(root) == before, "repeat result changed")
    print("P08_MAC_QUERY_PASS queries=2 new_exports=0 cover=2 encrypted_output_unchanged=true")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit("usage: verify-mac-p08.py BIN MAC_PRIVATE RUN < pending.json")
    main(*sys.argv[1:])
