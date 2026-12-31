"""Recreate the two accepted plans and check the independently verified public files."""
import base64
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import time

reference = json.loads(Path(__file__).with_name("reference.json").read_text())
builds = reference["builds"]
app = reference["app_id"]
mode = sys.argv[1]
job = Path(sys.argv[2])


def digest(data):
    return sha256(data).hexdigest()


def check(value, expected, description):
    if value != expected:
        raise ValueError(f"{description}: expected {expected!r}, got {value!r}")


def utc(seconds):
    return datetime.fromtimestamp(seconds, timezone.utc).isoformat()


if mode == "prepare":
    personal = job / "personal"
    sys.path.insert(0, str(personal))
    from plan_probe import check_travel, validate_id

    previous = None
    for item in builds:
        turn, build = item["turn"], item["build"]
        record = personal / "evidence/task-9db13283055d/observed/verified" / f"model-{turn}.json"
        contents = record.read_bytes()
        check(digest(contents), item["record_sha256"], f"{turn} recorded model response")
        data = json.loads(contents)
        last = data["attempts"][-1]
        check((data["accepted"], last["error"], last["finish_reason"]), (True, None, "stop"), f"{turn} acceptance")
        check(digest(last["raw"].encode()), item["raw_reply_sha256"], f"{turn} raw reply")
        raw = json.loads(last["raw"])
        check(raw, data["raw_plan"], f"{turn} stored raw plan")
        check(check_travel(validate_id(raw), build == 2), data["plan"], f"{turn} validated plan")
        ids = [member["id"] for member in raw["members"]]
        weights = [member["weight"] for member in raw["members"]]
        layout = [node["ref"] for node in raw["layout"]]
        check(ids, ["adult1", "adult2", "child"], f"{turn} member data order")
        check(weights, [10, 10, 10 if build == 1 else 5], f"{turn} weights")
        check(layout, ["", "adult1", "adult2", "child"] if build == 1 else ["", "child", "adult1", "adult2"], f"{turn} layout")
        if previous is not None:
            check([(m["id"], m["name"]) for m in raw["members"]], previous, "revision member names and IDs")
        previous = [(m["id"], m["name"]) for m in raw["members"]]
        directory = job / f"source-{build}"
        subprocess.run([sys.executable, "-B", str(personal / "compile_chat_plan.py"), "--output",
                        str(directory), "--app", app, "--build", str(build), "--travel"],
                       input=json.dumps(data["plan"]), text=True, check=True)
        check(digest((directory / "App.tsx").read_bytes()), item["tsx_sha256"], f"build {build} generated TSX")
        print(f"PLAN build={build} title={raw['title']} ids={ids} weights={weights} layout={layout} TSX_IDENTICAL", flush=True)

    # Reuse the previous Android test signer in the disposable archived copy.
    signer = personal / "evidence/task-e5a64a8617dd/android_signer/src/main.rs"
    source = signer.read_text()
    old_digests = [
        "6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9",
        "4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc",
    ]
    replacements = [(old, item["source_sha256"]) for old, item in zip(old_digests, builds)]
    replacements.extend([
        ('name: "Synthetic split".into()', 'name: "Synthetic".into()'),
        ('version: "1".into()', 'version: i.to_string()'),
        ('now + 86400', 'now + 3600'),
        ('"not_after_unix":now+86400', '"not_after_unix":now+3600'),
        ('run3 model-produced structure translated to checked TSX; package has no personal draft; defaults 10/10/10 and 10/10/5',
         'accepted live 1c7e129 plans translated to identical NSH source; isolated synthetic Android handoff'),
        ('    let root = SecretKey::generate()?;', '    println!("SIGNER_PROCESS pid={}", std::process::id());\n    let root = SecretKey::generate()?;'),
    ])
    for before, after in replacements:
        check(source.count(before), 1, f"archived signer edit {before}")
        source = source.replace(before, after, 1)
    signer.write_text(source)
elif mode == "verify":
    # The caller has already independently verified both signatures with the
    # official CLI against this output's public root.
    stage = job / "signed"
    signed = json.loads((stage / "manifest.json").read_text())
    root = digest((stage / "root.pub").read_bytes())
    check(root, signed["root_sha256"], "public root")
    if root == reference["original_root_sha256"]:
        raise ValueError("new test signing unexpectedly reused the original root")
    caps = (stage / "capabilities.json").read_bytes()
    check(digest(caps), reference["capabilities_sha256"], "capability bytes")
    results = []
    verified_at = int(time.time())
    cert = None
    for item in builds:
        build = item["build"]
        pkg = (stage / f"v{build}.nshpkg").read_bytes()
        current = digest(pkg)
        check(current, signed[f"package{build}_sha256"], f"package {build} digest")
        if current == item["original_package_sha256"]:
            raise ValueError(f"build {build} package unexpectedly retained the previous signature")
        check(digest((stage / f"verified-{build}.js").read_bytes()), item["source_sha256"], f"build {build} verified source")
        length = int.from_bytes(pkg[8:12], "little")
        header = json.loads(pkg[12:12 + length])
        check(header["app"], {"id": app, "name": "Synthetic", "version": item["version"], "build": build}, f"build {build} app header")
        check(header["capabilities"], json.loads(caps), f"build {build} approved capabilities")
        check(header.get("extension"), None, f"build {build} extension")
        if cert is not None:
            check(header["certificate"], cert, "same release certificate for both builds")
        cert = header["certificate"]
        body = json.loads(base64.b64decode(cert["body"], validate=True))
        check(body["apps"], [app], f"build {build} certificate app scope")
        lower, upper = body["notBefore"], body["notAfter"]
        check((lower, upper), (signed["not_before_unix"], signed["not_after_unix"]), f"build {build} certificate dates")
        if not (lower <= verified_at <= upper and lower <= header["createdAt"] <= upper):
            raise ValueError(f"build {build}: certificate not valid at signing or current time")
        results.append({**item, "file_sha256": current, "signed_at_utc": utc(header["createdAt"]),
                        "comparison": "identical-source-fresh-signature"})
    receipt = {
        **signed,
        "app_name": "Synthetic",
        "base_commit": reference["base_commit"],
        "source_comparison": "identical",
        "certificate_not_before_utc": utc(lower),
        "certificate_not_after_utc": utc(upper),
        "verified_at_utc": utc(verified_at),
        "capabilities_sha256": digest(caps),
        "builds": results,
    }
    (job / "manifest.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(json.dumps(receipt, indent=2))
else:
    raise ValueError(f"unknown handoff mode {mode}")
