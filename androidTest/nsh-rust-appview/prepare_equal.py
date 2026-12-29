"""Read-only preflight for the original, time-limited N08 signed model candidate."""
import base64
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import time

out = Path(sys.argv[1])
evidence = Path("/tmp/pawko-task-4fa6a0097dd9/personal/evidence/task-7acb4500b313/observed/success")
cli = Path("/tmp/pawko-nsh-v08-100/nsh/bin/nsh")
offline = ["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)(deny network*)"]


def pinned(file, expected):
    data = file.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"wrong public material {file.name}")
    return data


pinned(cli, "92ede7a7885812d9f72a05cbb8e9a5d8b34c41f95c77c15f8bd6551caea065eb")
root = pinned(evidence / "root.pub", "e747cdde2af121e8b30aeaaae98d66fed83ed659e2f3dc8a80616001ef7ef8bd")
(out / "root.pub").write_bytes(root)
fixtures = [
    ("3c00b24a51b040e88467d0d720b5ec36ce5040870961e4a191f63ed1062a08ec", 1798517981, 1798521641),
    ("d1aaa7ce70968447b1ec94810ca0fd6f23e9f885bffd7c4b69182f0ce5fb1b53", 1798518005, 1798521665),
]
sources = [
    pinned(Path("/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161/bundle-1.js"),
           os.environ["PAWKO_FIXTURE_SOURCE"]),
    pinned(evidence / "generated-bundle.js", "f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5"),
]
for build, (digest, start, end) in enumerate(fixtures, 1):
    name = f"v{build}.nshpkg"
    raw = pinned(evidence / name, digest)
    target = out / name
    target.write_bytes(raw)
    subprocess.run([*offline, cli, "verify", target, "--root", out / "root.pub"], check=True)
    size, = struct.unpack_from("<I", raw, 8)
    header = json.loads(raw[12:12+size])
    cert = json.loads(base64.b64decode(header["certificate"]["body"], validate=True))
    app = header["app"]
    if (app["id"], app["build"], app["version"]) != ("com.example.n07.healthy", build, str(build)):
        raise ValueError("incorrect candidate identity")
    if (cert["notBefore"], cert["notAfter"]) != (start, end) or not start <= time.time() <= end:
        raise ValueError("synthetic certificate interval invalid or expired, fresh round required")
    if header["capabilities"]["host"] != ["pawko.split.open", "pawko.split.update"]:
        raise ValueError("unexpected host calls")
    (out / f"verified-{build}.js").write_bytes(sources[build-1])
    print(f"N08_ORIGINAL_SIGNED build={build} not_before={start} not_after={end} host_unix={int(time.time())}")
