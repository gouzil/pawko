#!/bin/sh
set -eu
: "${NSH_SOURCE:?Set NSH_SOURCE to the official NSH v0.11.1 checkout}"
: "${NSH_BIN:?Set NSH_BIN to the verified NSH v0.11.1 binary}"
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
[ "$(git -C "$NSH_SOURCE" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ -z "$(git -C "$NSH_SOURCE" status --porcelain)" ]
case "$("$NSH_BIN" --version)" in 'nsh 0.11.1 (9b9260c)'*) ;; *) exit 1;; esac
"$NSH_BIN" build --offline "$root/shared/album-ui/App.tsx" --release --out "$root/build/nsh-album"
"$NSH_BIN" build --offline "$root/shared/task-ui/App.tsx" --release --out "$root/build/nsh-tasks"
"$NSH_BIN" build --offline "$root/shared/conversation-ui/App.tsx" --release --out "$root/build/nsh-chat"
"$NSH_BIN" build --offline "$root/shared/services-ui/App.tsx" --release --out "$root/build/nsh-services"
test_mode=0
if [ "${PAWKO_DESKTOP_VIEW_TEST:-}" = 1 ]; then
  test_mode=1
  "$NSH_BIN" build --offline "$root/test/mac-interaction/App.tsx" --release --out "$root/build/nsh-interaction"
fi
if [ "$test_mode" = 1 ]; then
  work="$root/build/nsh-host-source-test"
  album="$work/shared/album"
else
  work="$root/build/nsh-host-source"
  album="$root/shared/album"
fi
mkdir -p "$work/src"
cp "$root/mac/nsh-host/lib.rs" "$work/src/lib.rs"
cp "$root/mac/nsh-host/tasks.rs" "$work/src/tasks.rs"
cp "$root/shared/task-ui/intent.rs" "$work/src/task_intent.rs"
cp "$root/mac/nsh-host/conversation.rs" "$work/src/conversation.rs"
cp "$root/mac/nsh-host/theme.rs" "$work/src/theme.rs"
cp "$root/shared/theme/mac.json" "$work/src/mac-theme.json"
cp "$root/mac/nsh-host/trust_audit.rs" "$work/src/trust_audit.rs"
cp "$root/mac/nsh-trust-check/trust.rs" "$work/src/trust.rs"
cp "$root/mac/nsh-host/desktop_chat.rs" "$work/src/desktop_chat.rs"
cp "$root/mac/nsh-host/desktop_view.rs" "$work/src/desktop_view.rs"
cp "$root/mac/nsh-host/desktop_fixture.rs" "$work/src/desktop_fixture.rs"
cp "$root/mac/nsh-host/desktop_chat_fixture.rs" "$work/src/desktop_chat_fixture.rs"
cp "$root/mac/nsh-host/album_entries_fixture.rs" "$work/src/album_entries_fixture.rs"
cp "$root/mac/nsh-host/services_fixture.rs" "$work/src/services_fixture.rs"
if [ "$test_mode" = 1 ]; then
  cp "$root/mac/nsh-host/interaction_fixture.rs" "$work/src/interaction_fixture.rs"
  cp "$root/mac/nsh-host/album_control_fixture.rs" "$work/src/album_control_fixture.rs"
  cp "$root/mac/nsh-host/upgrade_fixture.rs" "$work/src/upgrade_fixture.rs"
  cp "$root/mac/nsh-host/host_session.rs" "$work/src/host_session.rs"
  cp "$root/shared/album/src/mock_auth.rs" "$work/src/mock_auth.rs"
  rm -rf "$work/shared"
  mkdir -p "$work/shared"
  cp -R "$root/shared/album" "$work/shared/album"
  rm -rf "$work/shared/album/target"
fi
python3 - "$work/Cargo.toml" "$NSH_SOURCE" "$root" "$album" "$test_mode" <<'PYGEN'
import json, sys
from pathlib import Path
p, source, root, album, test_mode = sys.argv[1:]
album = Path(album)
if test_mode == "1":
    # The isolated test build activates the staged built-in and an isolated
    # fault-free file journal in the copied current album sources.
    voice_path = album / "src/voice_service.rs"
    voice = voice_path.read_text()
    marker = "#[cfg(test)]\npub(crate) mod tests {"
    if marker not in voice:
        sys.exit("unexpected voice_service test module")
    core, fixture = voice.split(marker, 1)
    if "    use super::*;" not in fixture:
        sys.exit("unexpected voice_service imports")
    _, journal = fixture.split("    use super::*;", 1)
    if "    struct Room(PathBuf);" not in journal:
        sys.exit("unexpected voice_service journal boundary")
    journal, _ = journal.split("    struct Room(PathBuf);", 1)
    journal = journal.replace("        io::{Read, Write},", "        io::Write,")
    journal = journal.replace("        path::{Path, PathBuf},", "        path::PathBuf,")
    journal = journal.replace("        process::{Command as ProcessCommand, Stdio},\n", "")
    journal = journal.replace("            atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering},", "            atomic::{AtomicU8, AtomicUsize, Ordering},")
    journal = journal.replace("        time::Duration,\n", "")
    voice_path.write_text(core + "mod isolated {\n    use super::*;\n" + journal + """
    pub(super) fn open(root: PathBuf) -> Box<dyn Journal> {
        Box::new(FileJournal::new(root, Arc::new(AtomicU8::new(FAULT_NONE)), Arc::default()))
    }
}
pub fn test_journal(root: std::path::PathBuf) -> Box<dyn Journal> { isolated::open(root) }
""")
    for name, guards in (("services", 3), ("render", 1)):
        path = album / "src" / (name + ".rs")
        body, tests = path.read_text().split("#[cfg(test)]\nmod tests", 1)
        if body.count("#[cfg(test)]") != guards:
            sys.exit("unexpected staged build gates in " + name)
        path.write_text(body.replace("#[cfg(test)]", "") + "#[cfg(test)]\nmod tests" + tests)
    with (album / "src/supervisor.rs").open("a") as out:
        out.write("\n" + (Path(root) / "mac/nsh-host/upgrade_bridge.rs").read_text())
def path(v): return json.dumps(v)
manifest = """[package]
name = "pawko-nsh-macos-host"
version = "0.1.0"
edition = "2021"
[lib]
crate-type = ["staticlib"]
[features]
trust-audit = []
task-list = []
chat-ui = []
desktop-view = []
desktop-view-test = ["desktop-view", "pawko-album/experimental-native-vault", "dep:libc", "dep:base64"]
personal-audit = []
personal65-audit = []
[dependencies]
"""
manifest += "nsh-platform-macos = { path = " + path(source + "/crates/nsh-platform-macos") + ', default-features = false, features = ["js"] }\n'
manifest += "nsh-core = { path = " + path(source + "/crates/nsh-core") + " }\n"
manifest += "nsh-package = { path = " + path(source + "/crates/nsh-package") + " }\n"
manifest += "nsh-engine = { path = " + path(source + "/crates/nsh-engine") + ', default-features = false, features = ["js-core"] }\n'
manifest += "nsh-base = { path = " + path(source + "/crates/nsh-base") + ", default-features = false }\n"
manifest += "pawko-album = { path = " + path(str(album)) + " }\n"
manifest += 'serde_json = "1"\nlibc = { version = "0.2", optional = true }\nbase64 = { version = "=0.22.1", optional = true }\n'
open(p, "w").write(manifest)
PYGEN
cp "$root/mac/nsh-host/Cargo.lock" "$work/Cargo.lock"
if [ "${PAWKO_FETCH_RUST_DEPS:-}" = 1 ]; then cargo fetch --locked --manifest-path "$work/Cargo.toml"; fi
if [ "$test_mode" = 1 ]; then
  set -- --features task-list,chat-ui,desktop-view-test
else
  set -- --features task-list,chat-ui,desktop-view
fi
if [ "${PAWKO_NSH_TRUST_TEST:-}" = 1 ]; then
  "$NSH_BIN" build --offline "$root/test/nsh-policy/App.tsx" --release --out "$root/build/nsh-policy-test"
  if [ "$test_mode" = 1 ]; then set -- --features task-list,chat-ui,desktop-view-test,trust-audit
  else set -- --features task-list,chat-ui,desktop-view,trust-audit; fi
fi
if [ "$test_mode" = 1 ]; then
  target="${CARGO_TARGET_DIR:-$root/build/nsh-host-target-test}"
  output="${PAWKO_NSH_OUTPUT:-$root/build/libpawko_nsh_macos_host_test.a}"
else
  target="${CARGO_TARGET_DIR:-$root/build/nsh-host-target}"
  output="${PAWKO_NSH_OUTPUT:-$root/build/libpawko_nsh_macos_host.a}"
fi
PAWKO_NSH_CHAT_JS="$root/build/nsh-chat/bundle.js" PAWKO_NSH_TASKS_JS="$root/build/nsh-tasks/bundle.js" PAWKO_NSH_POLICY_JS="$root/build/nsh-policy-test/bundle.js" PAWKO_NSH_ALBUM_JS="$root/build/nsh-album/bundle.js" PAWKO_NSH_SERVICES_JS="$root/build/nsh-services/bundle.js" PAWKO_NSH_INTERACTION_JS="$root/build/nsh-interaction/bundle.js" CARGO_TARGET_DIR="$target" \
  MACOSX_DEPLOYMENT_TARGET=15.2 cargo build --offline --locked --manifest-path "$work/Cargo.toml" --release "$@"

cp "$target/release/libpawko_nsh_macos_host.a" "$output"
