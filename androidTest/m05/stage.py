"""Prepare a private git archive of the pinned Mac test application only."""

import os
import re
import subprocess
import sys
from pathlib import Path

PIN = "81f171b392f67a6bcc0032c1254064003ccb9162"
root = Path(sys.argv[1]).resolve()
assert (
    __debug__ and root.parent == Path("/private/tmp") and root.name.startswith("pawko-android-m05.")
)
assert root.stat().st_mode & 0o777 == 0o700
src = root / "mac-source"
src.mkdir(mode=0o700)
paths = [
    "mac/nsh-host",
    "mac/nsh-trust-check",
    "mac/Main.swift",
    "mac/Companion.swift",
    "mac/NativeAlbum.swift",
    "mac/NativeEntrypoint.swift",
    "desktop/state.rs",
    "test/mac-interaction",
    "test/mac-m03-restart.py",
    "tools/test-mac-native.sh",
    "tools/build-nsh-macos.sh",
    "tools/build-mac-native.sh",
    "shared/task-ui/intent.rs",
]
for page in ("task", "services", "album", "conversation"):
    paths.extend(["shared/" + page + "-ui/" + name for name in ("App.tsx", "nsh.json")])
subprocess.run(
    ["tar", "xf", "-", "-C", src],
    input=subprocess.check_output(["git", "archive", PIN, *paths]),
    check=True,
)
for name in ("Main.swift", "Companion.swift", "NativeEntrypoint.swift"):
    path = src / "mac" / name
    body = path.read_text().replace("window.makeKeyAndOrderFront(nil)", "window.orderBack(nil)")
    body = body.replace(
        "NSApp.activate(ignoringOtherApps: true)", "/* isolated background fixture */"
    )
    body = body.replace("app.setActivationPolicy(.regular)", "app.setActivationPolicy(.accessory)")
    assert not re.search(
        r"makeKeyAndOrderFront|NSApp\.activate\(|setActivationPolicy\(\.regular", body
    )
    path.write_text(body)
# Only replace the source of the offline surrogate. Wait for the phone's durable bytes.
path = src / "mac/nsh-host/interaction_fixture.rs"
body = path.read_text()
line = "        run.map.write_all(chunk)"
assert body.count(line) == 1
bridge = """
        let path = std::env::temp_dir();
        let key = format!("m05-{}",run.offset);
        let file = |suffix: &str| path.join(format!("{key}.{suffix}"));
        let demand = format!("{event} {INTERVIEW_TASK} {revision} {count} {phase} {}", self.ticket.generation());
        std::fs::write(file("block"),chunk).map_err(|_| Error::Journal)?;
        std::fs::write(file("tmp"), demand).map_err(|_| Error::Journal)?;
        std::fs::rename(file("tmp"),file("need")).map_err(|_| Error::Journal)?;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(4);
        let actual = loop {
            match std::fs::read(file("reply")) {
                Ok(bytes) => break bytes,
                Err(e) if e.kind()==std::io::ErrorKind::NotFound && std::time::Instant::now() < until =>
                    std::thread::sleep(std::time::Duration::from_millis(4)),
                _ => return Err(Error::Journal),
            }
        };
        check(actual == chunk)?;
        let chunk = actual.as_slice();
"""
path.write_text(body.replace(line, bridge + line))
print(
    "M05_MAC_TEMP accessory_order_back=1 original_deadlines=1 payload_guard=1 unchanged_ui_checks=1"
)
# git archive/show still resolve exact commit IDs in the local object database.
build = src / "tools/build-mac-native.sh"
code = build.read_text()
assert code.count('git -C "$root" archive') == 1
build.write_text(
    code.replace('git -C "$root" archive', 'git -C "$PAWKO_FIXTURE_GIT" archive').replace(
        'PAWKO_MOCK_ROOT="$root"', 'PAWKO_MOCK_ROOT="$PAWKO_FIXTURE_GIT"'
    )
)
cache = root / "cargo" / "registry"
for home in [
    Path.home() / ".cargo",
    Path("build/mac-cross-cargo"),
    Path("build/pawko-native-929-cargo"),
]:
    for kind in ["cache", "index"]:
        target = cache / kind
        target.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            [
                "/usr/bin/ditto",
                "--norsrc",
                "--noextattr",
                home / "registry" / kind,
                target,
            ],
            check=True,
        )
os.environ.update(
    PAWKO_FIXTURE_GIT=str(Path.cwd()),
    NSH_SOURCE=str(Path("build/nsh-mac-source").resolve()),
    NSH_BIN=str(Path("build/nsh-official/nsh/bin/nsh").resolve()),
    CARGO_HOME=str(cache.parent),
    RUST_TOOLCHAIN_BIN=str(Path.home() / ".rustup/toolchains/1.98.1-aarch64-apple-darwin/bin"),
    HOME=str(root / "home"),
    PAWKO_NATIVE_BUILD_ROOT=str(root / "runs"),
    PAWKO_NATIVE_TEST_BUILD="1",
    PAWKO_M05_ONLY="1",
    PAWKO_SKIP_PANEL="1",
    PAWKO_TEST_ENTRIES="1",
    CARGO_NET_OFFLINE="true",
    CARGO_INCREMENTAL="0",
    CARGO_PROFILE_RELEASE_STRIP="none",
    CARGO_BUILD_JOBS="4",
)
(root / "home").mkdir(mode=0o700)
profile = next(
    l.split("'", 2)[1]
    for l in (src / "tools/test-mac-native.sh").read_text().splitlines()
    if l.startswith("profile=")
)
subprocess.run(
    ["/usr/bin/sandbox-exec", "-p", profile, "sh", "tools/build-mac-native.sh"],
    cwd=src,
    check=True,
)

(app,) = (root / "runs").glob("*/PawkoTest.app")
work = app.parent
for name in ("Pawko", "PawkoTest"):
    bundle = work / (name + ".app")
    subprocess.run(["codesign", "--verify", "--deep", "--strict", bundle], check=True)
    needed = subprocess.check_output(
        ["otool", "-L", bundle / "Contents/MacOS/Pawko"], text=True
    ).splitlines()[1:]
    assert not any("libjava" in dep or "libjvm" in dep for dep in needed)
    print("M05_MAC_SIGN", name, "adhoc=verified linked=", len(needed))
for project, feature in [
    ("nsh-host-source", "desktop-view"),
    ("nsh-host-source-test", "desktop-view-test"),
]:
    tree = subprocess.check_output(
        [
            "/usr/bin/sandbox-exec",
            "-p",
            profile,
            os.environ["RUST_TOOLCHAIN_BIN"] + "/cargo",
            "tree",
            "--offline",
            "--locked",
            "--manifest-path",
            work / "source/build" / project / "Cargo.toml",
            "--features",
            "task-list,chat-ui," + feature,
            "-e",
            "normal,build",
            "--prefix",
            "none",
        ],
        text=True,
        env=dict(
            os.environ,
            RUSTC=os.environ["RUST_TOOLCHAIN_BIN"] + "/rustc",
            RUSTC_WRAPPER="",
            RUSTC_WORKSPACE_WRAPPER="",
        ),
    )
    deps = {l.split()[0] for l in tree.splitlines() if l.strip()}
    assert "jni" not in deps and "jni-sys" not in deps
    print("M05_MAC_TREE", feature, "unique_names=", len(deps), "jni=0 offline=1")
