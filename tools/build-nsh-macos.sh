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
work="$root/build/nsh-host-source"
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
import json,sys
p,source,root=sys.argv[1:]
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
'pawko-album = { path = '+path(root+'/shared/album')+' }\nserde_json = "1"\nlibc = { version = "0.2", optional = true }\nbase64 = { version = "=0.22.1", optional = true }\n')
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
PAWKO_NSH_CHAT_JS="$root/build/nsh-chat/bundle.js" PAWKO_NSH_TASKS_JS="$root/build/nsh-tasks/bundle.js" PAWKO_NSH_POLICY_JS="$root/build/nsh-policy-test/bundle.js" PAWKO_NSH_ALBUM_JS="$root/build/nsh-album/bundle.js" PAWKO_NSH_SERVICES_JS="$root/build/nsh-services/bundle.js" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/build/nsh-host-target}" \
  MACOSX_DEPLOYMENT_TARGET=15.2 cargo build --offline --locked --manifest-path "$work/Cargo.toml" --release "$@"

cp "${CARGO_TARGET_DIR:-$root/build/nsh-host-target}/release/libpawko_nsh_macos_host.a" "${PAWKO_NSH_OUTPUT:-$root/build/libpawko_nsh_macos_host.a}"
