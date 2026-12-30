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
if [ "${PAWKO_DESKTOP_VIEW_TEST:-}" = 1 ]; then
  "$NSH_BIN" build --offline "$root/test/mac-interaction/App.tsx" --release --out "$root/build/nsh-interaction"
fi
work="$root/build/nsh-host-source"
if [ "${PAWKO_DESKTOP_VIEW_TEST:-}" = 1 ]; then work="$work-test"; fi
mkdir -p "$work/src"
cp "$root/mac/nsh-host/lib.rs" "$work/src/lib.rs"
cp "$root/mac/nsh-host/tasks.rs" "$work/src/tasks.rs"
cp "$root/mac/nsh-host/desktop_chat.rs" "$root/mac/nsh-host/desktop_chat_fixture.rs" "$work/src/"
cp "$root/mac/nsh-host/desktop_view.rs" "$work/src/desktop_view.rs"
cp "$root/mac/nsh-host/desktop_fixture.rs" "$root/mac/nsh-host/album_entries_fixture.rs" "$root/mac/nsh-host/services_fixture.rs" "$work/src/"
cp "$root/shared/task-ui/intent.rs" "$work/src/task_intent.rs"
cp "$root/mac/nsh-host/conversation.rs" "$work/src/conversation.rs"
cp "$root/mac/nsh-host/trust_audit.rs" "$work/src/trust_audit.rs"
cp "$root/mac/nsh-trust-check/trust.rs" "$work/src/trust.rs"
python3 - "$work/Cargo.toml" "$NSH_SOURCE" "$root" <<'PY'
import json,os,subprocess,sys
from pathlib import Path
p,source,root=sys.argv[1:]
album = Path(root) / 'shared/album'
if os.getenv("PAWKO_DESKTOP_VIEW_TEST") == "1":
    # P09: only the isolated test package can select the staged built-in.
    work = Path(p).parent
    archive = subprocess.check_output(['git', '-C', os.getenv('PAWKO_MOCK_ROOT', root), 'archive',
        "999296587d54a0d8e816d330476d03c7fc400027", "shared/album"])
    subprocess.run(['tar', 'xf', '-', '-C', work], input=archive, check=True)
    album = work / 'shared/album'
    (work / 'src/interaction_fixture.rs').write_bytes((Path(root) / 'mac/nsh-host/interaction_fixture.rs').read_bytes())
    # Only the isolated host stages shared pause control and the independent executor.
    for module in ('task', 'checklist'):
        source_file = 'shared/album/src/' + module + '.rs'
        (album / 'src' / (module + '.rs')).write_bytes(subprocess.check_output(
            ['git', '-C', os.getenv('PAWKO_MOCK_ROOT', root), 'show', '023bf6d5f7fb21a6cf46738145be2a1f23364a6a:' + source_file]))
    (work / 'src/album_control_fixture.rs').write_bytes((Path(root) / 'mac/nsh-host/album_control_fixture.rs').read_bytes())
    # P06: stage only the voice module and its private, fault-free file journal.
    voice = subprocess.check_output(['git', '-C', os.getenv('PAWKO_MOCK_ROOT', root), 'show',
        '34b46f63441823e82b70566f5fb4018c965b3af1:shared/album/src/voice_service.rs']).decode()
    core, fixture = voice.split('#[cfg(test)]\nmod tests {', 1)
    journal, _ = fixture.split('    struct Room(PathBuf);', 1)
    journal = journal.replace('    mod mute;', '')
    journal = journal.replace('AtomicU64, ', '').replace('io::{Read, Write}', 'io::Write')
    journal = journal.replace('path::{Path, PathBuf}', 'path::PathBuf')
    journal = journal.replace('        process::{Command as ProcessCommand, Stdio},', '').replace('        time::Duration,', '')
    (album / 'src/voice_service.rs').write_text(core + 'mod isolated {' + journal + """
        pub(super) fn open(root: PathBuf) -> Box<dyn Journal> {
            Box::new(FileJournal::new(root, Arc::new(AtomicU8::new(FAULT_NONE)), Arc::default()))
        }
    }
    pub fn test_journal(root: std::path::PathBuf) -> Box<dyn Journal> { isolated::open(root) }
    """)
    with (album / 'src/lib.rs').open('a') as out:
        out.write('\npub mod voice_service;\npub mod checklist;\n')
    (work / 'src/upgrade_fixture.rs').write_bytes((Path(root) / 'mac/nsh-host/upgrade_fixture.rs').read_bytes())
    for name, guards in (('services', 3), ('render', 1)):
        path = album / 'src' / (name + '.rs')
        body, tests = path.read_text().split('#[cfg(test)]\nmod tests', 1)
        if body.count('#[cfg(test)]') != guards:
            sys.exit('unexpected P09 build gates')
        path.write_text(body.replace('#[cfg(test)]', '') + '#[cfg(test)]\nmod tests' + tests)
    with (album / 'src/supervisor.rs').open('a') as out:
        out.write('\n' + (Path(root) / 'mac/nsh-host/upgrade_bridge.rs').read_text())

def path(v): return json.dumps(v)
open(p,'w').write('''[package]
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
''' + 'nsh-platform-macos = { path = '+path(source+'/crates/nsh-platform-macos')+', default-features = false, features = ["js"] }\n' +
'nsh-package = { path = '+path(source+'/crates/nsh-package')+' }\n' +
'nsh-engine = { path = '+path(source+'/crates/nsh-engine')+', default-features = false, features = ["js-core"] }\n' +
'nsh-base = { path = '+path(source+'/crates/nsh-base')+', default-features = false }\n' +
'pawko-album = { path = '+path(str(album))+' }\nserde_json = "1"\nlibc = { version = "0.2", optional = true }\nbase64 = { version = "=0.22.1", optional = true }\n')
PY
cp "$root/mac/nsh-host/Cargo.lock" "$work/Cargo.lock"
if [ "${PAWKO_FETCH_RUST_DEPS:-}" = 1 ]; then cargo fetch --locked --manifest-path "$work/Cargo.toml"; fi
set -- --features task-list,chat-ui,desktop-view
if [ "${PAWKO_DESKTOP_VIEW_TEST:-}" = 1 ]; then
  git -C "${PAWKO_MOCK_ROOT:-$root}" show f2d43966d49d695b4c997965a2e3c91061f45281:shared/album/src/mock_auth.rs > "$work/src/mock_auth.rs"
  set -- --features task-list,chat-ui,desktop-view-test
fi
if [ "${PAWKO_NSH_TRUST_TEST:-}" = 1 ]; then
  "$NSH_BIN" build --offline "$root/test/nsh-policy/App.tsx" --release --out "$root/build/nsh-policy-test"
  if [ "${PAWKO_DESKTOP_VIEW_TEST:-}" = 1 ]; then set -- --features task-list,chat-ui,desktop-view-test,trust-audit
  else set -- --features task-list,chat-ui,desktop-view,trust-audit; fi
fi
PAWKO_NSH_CHAT_JS="$root/build/nsh-chat/bundle.js" PAWKO_NSH_TASKS_JS="$root/build/nsh-tasks/bundle.js" PAWKO_NSH_POLICY_JS="$root/build/nsh-policy-test/bundle.js" PAWKO_NSH_ALBUM_JS="$root/build/nsh-album/bundle.js" PAWKO_NSH_SERVICES_JS="$root/build/nsh-services/bundle.js" PAWKO_NSH_INTERACTION_JS="$root/build/nsh-interaction/bundle.js" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/build/nsh-host-target}" \
  MACOSX_DEPLOYMENT_TARGET=15.2 cargo build --offline --locked --manifest-path "$work/Cargo.toml" --release "$@"

cp "${CARGO_TARGET_DIR:-$root/build/nsh-host-target}/release/libpawko_nsh_macos_host.a" "${PAWKO_NSH_OUTPUT:-$root/build/libpawko_nsh_macos_host.a}"
