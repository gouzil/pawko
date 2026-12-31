#!/bin/sh
set -eu
: "${NSH_SOURCE:?Set NSH_SOURCE to the official NSH v0.11.1 checkout}"
: "${NSH_BIN:?Set NSH_BIN to the verified NSH v0.11.1 binary}"
: "${PAWKO_PERSONAL_SOURCE:?Set PAWKO_PERSONAL_SOURCE to the read-only 1190124 personal snapshot}"
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
[ "$(git -C "$NSH_SOURCE" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ -z "$(git -C "$NSH_SOURCE" status --porcelain)" ]
case "$("$NSH_BIN" --version)" in 'nsh 0.11.1 (9b9260c)'*) ;; *) exit 1;; esac
check() { [ "$(shasum -a 256 "$PAWKO_PERSONAL_SOURCE/$1" | cut -d ' ' -f 1)" = "$2" ]; }
check policy.rs e58e16568fe5b0e8f4f7cf6dd829d2abaffa9919b352b6fb95b629bc063a305b
check split.rs fc4f66a5cc81db270189c2de47231f41db49185bd2a259ae9c1e76338afd62ac
check shared/Cargo.toml 5ed54fcae353a71221537c7f028f35ccdfe64b802f90ee629543d4705fac82f5
check shared/Cargo.lock 6876487d8bb3143cedfae865a6f22de3385742691896d4e2fc98b5d4b8235745
check shared/src/lib.rs bc9cfb871ee88a3b36269fb35a2859379c5ed3ee517ca68d6e055abed363051d
check shared/src/page.rs f604eec47cf7139ceb6e4a2b59fb85b0e7fcb4dae09f41d4d59df586b6a45a7c
"$NSH_BIN" build --offline "$root/shared/album-ui/App.tsx" --release --out "$root/build/nsh-album"
"$NSH_BIN" build --offline "$root/test/nsh-personal/App.tsx" --release --out "$root/build/nsh-personal-test"
work="$root/build/nsh-personal-source"
mkdir -p "$work/src"
cp "$root/mac/nsh-host/lib.rs" "$work/src/lib.rs"
cp "$root/mac/nsh-host/theme.rs" "$work/src/theme.rs"
cp "$root/shared/theme/mac.json" "$work/src/mac-theme.json"
cp "$root/mac/nsh-host/personal_audit.rs" "$work/src/personal_audit.rs"
cp "$root/mac/nsh-host/Cargo.personal.lock" "$work/Cargo.lock"
python3 - "$work/Cargo.toml" "$NSH_SOURCE" "$root" "$PAWKO_PERSONAL_SOURCE" <<'PY'
import json,sys
p,nsh,root,personal=sys.argv[1:]
q=json.dumps
open(p,'w').write('[package]\nname="pawko-nsh-personal-host"\nversion="0.1.0"\nedition="2021"\n[lib]\ncrate-type=["staticlib"]\n[features]\npersonal-audit=[]\npersonal65-audit=[]\ntrust-audit=[]\n[dependencies]\nnsh-platform-macos={path='+q(nsh+'/crates/nsh-platform-macos')+',default-features=false,features=["js"]}\nnsh-core={path='+q(nsh+'/crates/nsh-core')+'}\nnsh-engine={path='+q(nsh+'/crates/nsh-engine')+',default-features=false,features=["js-core"]}\nnsh-base={path='+q(nsh+'/crates/nsh-base')+',default-features=false}\npawko-album={path='+q(root+'/shared/album')+'}\npawko-personal-shared={path='+q(personal+'/shared')+'}\nserde_json="=1.0.154"\n')
PY
PAWKO_NSH_ALBUM_JS="$root/build/nsh-album/bundle.js" PAWKO_NSH_PERSONAL_JS="$root/build/nsh-personal-test/bundle.js" \
 CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/build/nsh-personal-target}" MACOSX_DEPLOYMENT_TARGET=15.2 \
 "$HOME/.cargo/bin/cargo" build --offline --locked --manifest-path "$work/Cargo.toml" --release --features personal-audit
cp "${CARGO_TARGET_DIR:-$root/build/nsh-personal-target}/release/libpawko_nsh_personal_host.a" "${PAWKO_NSH_PERSONAL_OUTPUT:?Set PAWKO_NSH_PERSONAL_OUTPUT to an isolated library path}"
