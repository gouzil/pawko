#!/bin/sh
set -eu
: "${NSH_SOURCE:?Set NSH_SOURCE to the official NSH v0.11.1 checkout}"
: "${NSH_BIN:?Set NSH_BIN to the verified NSH v0.11.1 binary}"
: "${PAWKO_PERSONAL_SOURCE:?Set PAWKO_PERSONAL_SOURCE to the read-only 6f2afd2 personal snapshot}"
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
[ "$(git -C "$NSH_SOURCE" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ -z "$(git -C "$NSH_SOURCE" status --porcelain)" ]
case "$("$NSH_BIN" --version)" in 'nsh 0.11.1 (9b9260c)'*) ;; *) exit 1;; esac
for file in policy.rs split.rs shared/Cargo.toml shared/Cargo.lock shared/src/lib.rs shared/src/page.rs shared/src/recovery.rs shared/src/exclusive.rs shared/src/cross_process.rs trust/Cargo.toml trust/src/lib.rs; do
  expected=$(git -C "$root" rev-parse "6f2afd2ada482c87462a531c29c3415c37826852:personal/$file")
  [ "$(git hash-object "$PAWKO_PERSONAL_SOURCE/$file")" = "$expected" ]
done
"$NSH_BIN" build --offline "$root/shared/album-ui/App.tsx" --release --out "$root/build/nsh-album"
"$NSH_BIN" build --offline "$root/test/nsh-personal/App.tsx" --release --out "$root/build/nsh-personal-test"
work="$root/build/nsh-personal-exclusive-source"
mkdir -p "$work/src"
cp "$root/mac/nsh-host/lib.rs" "$work/src/lib.rs"
cp "$root/mac/nsh-host/theme.rs" "$work/src/theme.rs"
cp "$root/shared/theme/mac.json" "$work/src/mac-theme.json"
cp "$root/mac/nsh-host/personal_exclusive_audit.rs" "$work/src/personal65_audit.rs"
cp "$root/mac/nsh-host/personal_exclusive_provision.rs" "$work/src/main.rs"
cp "$root/mac/nsh-host/Cargo.personal-exclusive.lock" "$work/Cargo.lock"
python3 - "$work/Cargo.toml" "$NSH_SOURCE" "$root" "$PAWKO_PERSONAL_SOURCE" <<'PY'
import json,sys
p,nsh,root,personal=sys.argv[1:]
q=json.dumps
open(p,'w').write('[package]\nname="pawko-nsh-personal65-host"\nversion="0.1.0"\nedition="2021"\n[lib]\ncrate-type=["staticlib"]\n[features]\npersonal65-audit=[]\npersonal-audit=[]\ntrust-audit=[]\n[dependencies]\nnsh-platform-macos={path='+q(nsh+'/crates/nsh-platform-macos')+',default-features=false,features=["js"]}\nnsh-core={path='+q(nsh+'/crates/nsh-core')+'}\nnsh-engine={path='+q(nsh+'/crates/nsh-engine')+',default-features=false,features=["js-core"]}\nnsh-base={path='+q(nsh+'/crates/nsh-base')+',default-features=false}\npawko-album={path='+q(root+'/shared/album')+'}\npawko-personal-shared={path='+q(personal+'/shared')+'}\nserde_json="=1.0.154"\n')
PY
PAWKO_NSH_ALBUM_JS="$root/build/nsh-album/bundle.js" PAWKO_NSH_PERSONAL_JS="$root/build/nsh-personal-test/bundle.js" \
 CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/build/nsh-personal65-target}" MACOSX_DEPLOYMENT_TARGET=15.2 \
 "$HOME/.cargo/bin/cargo" build --offline --locked --manifest-path "$work/Cargo.toml" --release --features personal65-audit
cp "${CARGO_TARGET_DIR:-$root/build/nsh-personal65-target}/release/pawko-nsh-personal65-host" "${PAWKO_NSH_PERSONAL_PROVISION:?Set test provision binary path}"
cp "${CARGO_TARGET_DIR:-$root/build/nsh-personal65-target}/release/libpawko_nsh_personal65_host.a" "${PAWKO_NSH_PERSONAL65_OUTPUT:?Set PAWKO_NSH_PERSONAL65_OUTPUT to an isolated library path}"
