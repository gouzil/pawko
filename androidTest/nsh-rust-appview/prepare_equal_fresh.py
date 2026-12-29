"""Prepare a fresh independent signing round for the fixed N08 Equal-weight sources.

The original 8fbe619d round is expired and remains rejected by prepare_equal.py.
This round reuses only the public source bytes and capabilities, creates a new
ephemeral test root and release key, and never reuses the old root.
"""
from pathlib import Path
import hashlib
import subprocess
import sys

out = Path(sys.argv[1])
assert out.is_dir()
assert not (out / "signer").exists()

fixed = [
    (
        Path("/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161/bundle-1.js"),
        "6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9",
        "bundle-1.js",
    ),
    (
        Path(
            "/tmp/pawko-task-4fa6a0097dd9/personal/evidence/task-7acb4500b313/observed/success/generated-bundle.js"
        ),
        "f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5",
        "bundle-2.js",
    ),
    (
        Path("/tmp/pawko-android-split-handoff-e5a64a/capabilities.json"),
        "03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc",
        "capabilities.json",
    ),
]
for source, expected, name in fixed:
    data = source.read_bytes()
    actual = hashlib.sha256(data).hexdigest()
    if actual != expected:
        raise ValueError(f"fixed source digest mismatch: {source}")
    (out / name).write_bytes(data)
    print(f"EQUAL_FRESH_SOURCE {name} sha256={actual}")

signer = out / "signer"
(signer / "src").mkdir(parents=True)
handoff = "948c31b805f19afca1cd2b7b3e1804d352992c41:personal/evidence/task-e5a64a8617dd/android_signer/"


def git_show(ref):
    return subprocess.check_output(["git", "show", ref])


(signer / "Cargo.toml").write_bytes(git_show(handoff + "Cargo.toml"))
(signer / "Cargo.lock").write_bytes(git_show(handoff + "Cargo.lock"))
(signer / "src/main.rs").write_bytes(
    Path("androidTest/nsh-rust-appview/equal_fresh_signer.rs").read_bytes()
)
print("EQUAL_FRESH_PREPARED signer=pawko-handoff-signer fresh_root_not_created_yet=1")
