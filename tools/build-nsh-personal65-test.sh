#!/bin/sh
set -eu
: "${NSH_SOURCE:?Set NSH_SOURCE to the official NSH v0.11.1 checkout}"
: "${NSH_BIN:?Set NSH_BIN to the verified NSH v0.11.1 binary}"
: "${PAWKO_PERSONAL_SOURCE:?Set PAWKO_PERSONAL_SOURCE to the read-only 65c49a7 personal snapshot}"
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
[ "$(git -C "$NSH_SOURCE" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ -z "$(git -C "$NSH_SOURCE" status --porcelain)" ]
case "$("$NSH_BIN" --version)" in 'nsh 0.11.1 (9b9260c)'*) ;; *) exit 1;; esac
check() { [ "$(shasum -a 256 "$PAWKO_PERSONAL_SOURCE/$1" | cut -d ' ' -f 1)" = "$2" ]; }
check policy.rs e58e16568fe5b0e8f4f7cf6dd829d2abaffa9919b352b6fb95b629bc063a305b
check split.rs fc4f66a5cc81db270189c2de47231f41db49185bd2a259ae9c1e76338afd62ac
check shared/Cargo.toml ad23c55e6ce7898302ce1da3b4762f8254172c249537ceefa2ff87b9f4897822
check shared/Cargo.lock ff88ab88da7b1b7c237caa7efbd0b6671d530d8d9733fa4488e7cf8619a3464c
check shared/src/lib.rs c09f068d16499253fc5ee5353986909ffef2ea2e16cb31bbf89a15fa9f51e1f5
check shared/src/page.rs 8f8f8ada45b0de9813aa909e1b798c9c13d956a1b8334be486586007d0a15c6d
check shared/src/recovery.rs 80c60e7ae604de213c65e93b87686b51c17e62dfe81c222936f50757f8b9cd39
check trust/Cargo.toml 40a75f94239f11950819bfaaf911c2c9e325aad620a087576327d32c468151fb
check trust/src/lib.rs 0a92db5bfa3cb4eef39623df3f301bb681095fe11363d9cc4d242ef0133eec56
"$NSH_BIN" build --offline "$root/shared/album-ui/App.tsx" --release --out "$root/build/nsh-album"
"$NSH_BIN" build --offline "$root/test/nsh-personal/App.tsx" --release --out "$root/build/nsh-personal-test"
work="$root/build/nsh-personal65-source"
mkdir -p "$work/src"
cp "$root/mac/nsh-host/lib.rs" "$work/src/lib.rs"
cp "$root/mac/nsh-host/theme.rs" "$work/src/theme.rs"
cp "$root/shared/theme/mac.json" "$work/src/mac-theme.json"
cp "$root/mac/nsh-host/personal65_audit.rs" "$work/src/personal65_audit.rs"
cp "$root/mac/nsh-host/Cargo.personal65.lock" "$work/Cargo.lock"
python3 - "$work/Cargo.toml" "$NSH_SOURCE" "$root" "$PAWKO_PERSONAL_SOURCE" <<'PY'
import json,sys
p,nsh,root,personal=sys.argv[1:]
q=json.dumps
open(p,'w').write('[package]\nname="pawko-nsh-personal65-host"\nversion="0.1.0"\nedition="2021"\n[lib]\ncrate-type=["staticlib"]\n[features]\npersonal65-audit=[]\npersonal-audit=[]\ntrust-audit=[]\n[dependencies]\nnsh-platform-macos={path='+q(nsh+'/crates/nsh-platform-macos')+',default-features=false,features=["js"]}\nnsh-core={path='+q(nsh+'/crates/nsh-core')+'}\nnsh-engine={path='+q(nsh+'/crates/nsh-engine')+',default-features=false,features=["js-core"]}\nnsh-base={path='+q(nsh+'/crates/nsh-base')+',default-features=false}\npawko-album={path='+q(root+'/shared/album')+'}\npawko-personal-shared={path='+q(personal+'/shared')+'}\nserde_json="=1.0.154"\n')
PY
PAWKO_NSH_ALBUM_JS="$root/build/nsh-album/bundle.js" PAWKO_NSH_PERSONAL_JS="$root/build/nsh-personal-test/bundle.js" \
 CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/build/nsh-personal65-target}" MACOSX_DEPLOYMENT_TARGET=15.2 \
 "$HOME/.cargo/bin/cargo" build --offline --locked --manifest-path "$work/Cargo.toml" --release --features personal65-audit
cp "${CARGO_TARGET_DIR:-$root/build/nsh-personal65-target}/release/libpawko_nsh_personal65_host.a" "${PAWKO_NSH_PERSONAL65_OUTPUT:?Set PAWKO_NSH_PERSONAL65_OUTPUT to an isolated library path}"
