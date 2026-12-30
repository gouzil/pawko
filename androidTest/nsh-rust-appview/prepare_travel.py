"""Bind the confirmed N01/N02 public handoff to one isolated Android build."""

import base64
import hashlib
import json
import subprocess
import sys
import time
from datetime import UTC, datetime
from pathlib import Path

PIN = "6a87eae56ce4996c3bf22d82186f81567d4ade77"
REFERENCE = "personal/evidence/task-7584ee6e8fef/reference.json"
LIVE_PIN = "62472a113b832f3505740f452db23b872e1b4e2e"
LIVE_REFERENCE = "personal/evidence/task-0b5af6d72603/observed/manifest.json"
source, out = map(Path, sys.argv[1:])
if not __debug__ or not source.is_absolute() or not source.is_dir():
    raise ValueError("absolute locally generated handoff directory required")
reference = json.loads(subprocess.check_output(["git", "show", f"{PIN}:{REFERENCE}"]))


def digest(data):
    return hashlib.sha256(data).hexdigest()


names = ("v1.nshpkg", "v2.nshpkg", "root.pub", "capabilities.json", "manifest.json")
assert {path.name for path in source.iterdir()} == {*names, "SHA256SUMS"}
assert not (source / "SHA256SUMS").is_symlink()
listed = dict(line.split(maxsplit=1)[::-1] for line in (source / "SHA256SUMS").read_text().splitlines())
assert set(listed) == set(names)
public = {}
for name in names:
    path = source / name
    assert path.is_file() and not path.is_symlink()
    public[name] = path.read_bytes()
    assert digest(public[name]) == listed[name], name
    (out / name).write_bytes(public[name])

manifest = json.loads(public["manifest.json"])
live = manifest.get("source_profile") == "protected-first-live-activated-packages"
if live:
    fixed = json.loads(subprocess.check_output(["git", "show", f"{LIVE_PIN}:{LIVE_REFERENCE}"]))
    assert manifest.keys() == fixed.keys()
    for key in ("source_profile", "app_id", "fixture", "nsh_version", "capabilities_sha256"):
        assert manifest[key] == fixed[key]
    print(f"N01_HANDOFF profile=live_activated_exact producer={LIVE_PIN}")
else:
    assert manifest["base_commit"] == reference["base_commit"]
    assert manifest["source_comparison"] == "identical"
    print(f"N01_HANDOFF profile=same_source_new_signing producer={PIN}")
assert manifest["app_id"] == reference["app_id"] == "com.example.chat-split"
root = digest(public["root.pub"])
caps = digest(public["capabilities.json"])
assert root == manifest["root_sha256"] and root != reference["original_root_sha256"]
assert caps == manifest["capabilities_sha256"] == reference["capabilities_sha256"]
certificate = None
for ref, entry in zip(reference["builds"], manifest["builds"], strict=True):
    build = ref["build"]
    name = f"v{build}.nshpkg"
    raw = public[name]
    sha = digest(raw)
    assert sha == entry["file_sha256"]
    js = ref["source_sha256"]
    if live:
        assert set(entry) == {"build", "version", "file_sha256", "source_sha256", "signed_at_utc"}
        assert (entry["build"], entry["version"], entry["source_sha256"]) == (build, ref["version"], js)
    else:
        assert sha == manifest[f"package{build}_sha256"] and sha != ref["original_package_sha256"]
        assert all(entry[k] == v for k, v in ref.items())
        assert js == manifest[f"source{build}_sha256"]
    subprocess.run(
        ["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)(deny network*)",
         "build/nsh-official/nsh/bin/nsh", "verify", out / name, "--offline", "--root", out / "root.pub"],
        check=True,
    )
    assert raw[:4] == b"NSHP"
    size = int.from_bytes(raw[8:12], "little")
    header = json.loads(raw[12 : 12 + size])
    assert header["app"] == {"id": reference["app_id"], "name": "Synthetic",
                             "version": ref["version"], "build": build}
    assert header["capabilities"] == json.loads(public["capabilities.json"])
    assert header.get("extension") is None
    if certificate is not None:
        assert certificate == header["certificate"]
    certificate = header["certificate"]
    cert = json.loads(base64.b64decode(certificate["body"], validate=True))
    assert cert["apps"] == [reference["app_id"]]
    start, end = cert["notBefore"], cert["notAfter"]
    created = header["createdAt"]
    assert entry["signed_at_utc"] == datetime.fromtimestamp(created, UTC).isoformat()
    now = int(time.time())
    if live:
        assert manifest["certificate_not_before_utc"] == datetime.fromtimestamp(start, UTC).isoformat()
        assert manifest["certificate_not_after_utc"] == datetime.fromtimestamp(end, UTC).isoformat()
        verified = datetime.fromisoformat(manifest["verified_at_utc"])
        assert verified.utcoffset() == UTC.utcoffset(verified) and created <= verified.timestamp() <= now
    else:
        assert (start, end) == (manifest["not_before_unix"], manifest["not_after_unix"])
    if not start <= created <= now <= end:
        raise ValueError(f"build {build} requires a current signing window")
    tsx = "" if live else f" tsx={ref['tsx_sha256']}"
    print(f"N01_SIGNED build={build}{tsx} source={js} file={sha} "
          f"root={root} caps={caps} signed_at={created} not_before={start} not_after={end} now={now}")
    (out / f"source-{build}.sha256").write_text(js + "\n")
