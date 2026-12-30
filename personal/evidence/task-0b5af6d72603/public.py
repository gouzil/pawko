"""Bind the verified public files to both activations in this run."""

import base64
from contextlib import closing
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import re
import sqlite3
import sys
import time


def digest(value):
    return sha256(value).hexdigest()


def check(actual, expected, label):
    if actual != expected:
        raise ValueError(f"{label} mismatch")


def utc(total_seconds):
    return datetime.fromtimestamp(total_seconds, timezone.utc).isoformat()


job = Path(sys.argv[1])
activation = job / "activation"
stage = job / "public-handoff"
app = "com.example.chat-split"
files = {name: (stage / name).read_bytes()
         for name in ("v1.nshpkg", "v2.nshpkg", "root.pub", "capabilities.json")}
for name, data in files.items():
    check(data, (activation / "public" / name).read_bytes(), name)

database = activation / "created/install/state.sqlite"
with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as db:
    enabled = db.execute("""
        SELECT a.build, c.package, m.package_digest,
               (SELECT count(*) FROM startup_attempts s
                WHERE s.user=a.user AND s.app=a.app AND s.request=a.request
                  AND s.build=a.build AND s.digest=m.package_digest AND s.outcome='healthy')
          FROM activations a
          JOIN candidates c USING(user,app,request,build,identity)
          JOIN experimental_activations m USING(user,app,request,build,identity)
         WHERE a.app=?
         ORDER BY a.build
    """, (app,)).fetchall()
    current = db.execute("SELECT build,package FROM current_versions WHERE app=?", (app,)).fetchall()
check(current, [(2, files["v2.nshpkg"])], "current build and signed bytes")
check([row[0] for row in enabled], [1, 2], "activated builds")

public = {
    "app_id": app,
    "fixture": "synthetic travel split",
    "source_profile": "protected-first-live-activated-packages",
    "nsh_version": "0.11.1",
    "root_sha256": digest(files["root.pub"]),
    "capabilities_sha256": digest(files["capabilities.json"]),
    "builds": [],
}
verified_at = int(time.time())
certificate = None
page_verifications = re.findall(
    r"^VERIFY mode=(\S+) build=([12]) sha=([0-9a-f]{64}) source=([0-9a-f]{64})$",
    (job / "live.log").read_text(), flags=re.MULTILINE,
)
for build, activated_bytes, activated_digest, healthy in enabled:
    package = files[f"v{build}.nshpkg"]
    package_sha = digest(package)
    check(package, activated_bytes, "activated signed bytes")
    check(package_sha, activated_digest, "committed activation digest")
    check(healthy, 2, "healthy initial and reopen starts for the same digest")
    bundle = (activation / "public" / f"bundle-{build}.js").read_bytes()
    source_sha = digest(bundle)
    # Headless checks the verified source bytes against this bundle before loading.
    modes = ("n02-base", "n01-reopen") if build == 1 else ("n02-revision", "n02-reopen")
    check([entry for entry in page_verifications if entry[1] == str(build)],
          [(mode, str(build), package_sha, source_sha) for mode in modes],
          "opened and reopened signed package and source")
    check(package[:4], b"NSHP", "package format")
    size = int.from_bytes(package[8:12], "little")
    header = json.loads(package[12:12 + size])
    check(header["app"], {"id": app, "name": "Synthetic", "version": str(build), "build": build},
          "module version")
    check(header["capabilities"], json.loads(files["capabilities.json"]), "capabilities")
    check(header.get("extension"), None, "module extension")
    if certificate is not None:
        check(header["certificate"], certificate, "release certificate")
    certificate = header["certificate"]
    claims = json.loads(base64.b64decode(certificate["body"], validate=True))
    check(claims["apps"], [app], "certificate app scope")
    start, end, signed = claims["notBefore"], claims["notAfter"], header["createdAt"]
    if not start <= signed <= verified_at <= end:
        raise ValueError(f"build {build} is outside its current signing window")
    public["builds"].append({
        "build": build, "version": str(build), "file_sha256": package_sha,
        "source_sha256": source_sha, "signed_at_utc": utc(signed),
    })
    print(f"PUBLIC_MATCH build={build} signed_bytes={len(package)} sha256={package_sha} "
          f"activated_bytes=identical healthy_starts={healthy}")

public.update(
    certificate_not_before_utc=utc(start),
    certificate_not_after_utc=utc(end),
    verified_at_utc=utc(verified_at),
)
files["manifest.json"] = (json.dumps(public, indent=2) + "\n").encode()
(stage / "manifest.json").write_bytes(files["manifest.json"])
(stage / "SHA256SUMS").write_text("".join(f"{digest(data)}  {name}\n" for name, data in files.items()))
print(json.dumps(public, indent=2))
