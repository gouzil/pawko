#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
: "${PAWKO_VERSION_TEST_ROOT:?Set a private isolated build root}"
: "${PAWKO_SPLIT_CARGO_HOME:?Set a private offline Cargo cache}"
: "${PAWKO_VERSION_SOURCE:?Set the read-only model test bundle directory}"
: "${NSH_SOURCE:?Set the official NSH 0.11.1 checkout}"
: "${NSH_BIN:?Set the official NSH 0.11.1 CLI}"
: "${RUST_TOOLCHAIN_BIN:?Set the native rustup toolchain bin directory}"
case "$PAWKO_VERSION_TEST_ROOT:$PAWKO_SPLIT_CARGO_HOME:$PAWKO_VERSION_SOURCE:$NSH_SOURCE:$NSH_BIN:$RUST_TOOLCHAIN_BIN" in /*:/*:/*:/*:/*:/*) ;; *) exit 2;; esac
[ "$(git -C "$NSH_SOURCE" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ -z "$(git -C "$NSH_SOURCE" status --porcelain)" ]
case "$("$NSH_BIN" --version)" in 'nsh 0.11.1 (9b9260c)'*) ;; *) exit 2;; esac
check() { [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ] || { echo 'Test input digest mismatch' >&2; exit 1; }; }
check "$PAWKO_VERSION_SOURCE/bundle-1.js" 6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9
check "$PAWKO_VERSION_SOURCE/bundle-2.js" 4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc
check "$PAWKO_VERSION_SOURCE/capabilities.json" 03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc
if [ "${PAWKO_DIRECT_PACKAGE_TEST:-}" = 1 ]; then
 check "$PAWKO_VERSION_SOURCE/root.pub" 2cf978ed0b2408a93b0de5c10f40be3a71b5954271728afabaea19f514fab0d5
 check "$PAWKO_VERSION_SOURCE/v1.nshpkg" 41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8
 check "$PAWKO_VERSION_SOURCE/v2.nshpkg" c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae
 export FENCE_EXPIRED_ROOT="$PAWKO_VERSION_SOURCE/root.pub" FENCE_EXPIRED1="$PAWKO_VERSION_SOURCE/v1.nshpkg" FENCE_EXPIRED2="$PAWKO_VERSION_SOURCE/v2.nshpkg"
fi
umask 077
unset CC CXX CFLAGS CXXFLAGS
mkdir -p "$PAWKO_VERSION_TEST_ROOT"
work=$(mktemp -d "$PAWKO_VERSION_TEST_ROOT/version.XXXXXXXX");work=$(cd "$work" && pwd -P)
mkdir -p "$work/source" "$work/host/src" "$work/home" "$work/cache" "$work/signer-input" "$work/outside"
git -C "$root" archive 2cc404c27de77d43d5e37f5f142570b38fe910d0 personal/shared personal/trust personal/policy.rs personal/split.rs personal/plan_signer | tar -x -C "$work/source"
cp "$root/test/mac-version-fence/signer.rs" "$work/source/personal/plan_signer/src/main.rs"
cp "$PAWKO_VERSION_SOURCE/bundle-1.js" "$PAWKO_VERSION_SOURCE/bundle-2.js" "$PAWKO_VERSION_SOURCE/capabilities.json" "$work/signer-input/"
export PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" RUSTC="$RUST_TOOLCHAIN_BIN/rustc" CARGO_HOME="$PAWKO_SPLIT_CARGO_HOME" CARGO_TARGET_DIR="$work/target" CARGO_INCREMENTAL=0 RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= MACOSX_DEPLOYMENT_TARGET=15.2 HOME="$work/home" XDG_CACHE_HOME="$work/cache" NSH_HOME="$work/home/nsh" TMPDIR="$work"
profile='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
/usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" build --offline --locked --manifest-path "$work/source/personal/plan_signer/Cargo.toml" --release
/usr/bin/sandbox-exec -p "(version 1)(allow default)(deny network* (remote ip))(deny file-write* (require-not (subpath \"$work\")))(deny process-exec (require-not (literal \"$work/target/release/pawko-plan-test-signer\")))" "$work/target/release/pawko-plan-test-signer" "$work/signer-input" "$work/material"
cmp "$work/signer-input/bundle-1.js" "$work/material/verified-1.js"
cmp "$work/signer-input/bundle-2.js" "$work/material/verified-2.js"
shasum -a 256 "$work/material/v1.nshpkg" "$work/material/v2.nshpkg" "$work/material/root.pub" > "$work/material-hashes.txt"
for n in 1 2; do
 /usr/bin/sandbox-exec -p "$profile" "$NSH_BIN" verify --offline --root "$work/material/root.pub" "$work/material/v$n.nshpkg" > "$work/verify-$n.log"
 grep -F "valid: com.example.chat-split 1 (build $n)" "$work/verify-$n.log"
done
cp "$root/test/mac-version-fence/host.rs" "$work/host/src/lib.rs"
python3 - "$work/host/Cargo.toml" "$NSH_SOURCE" "$work/source/personal/shared" <<'PY'
import json,sys
q=json.dumps
open(sys.argv[1],'w').write('''[package]\nname="pawko-mac-signed-split-probe"\nversion="0.1.0"\nedition="2024"\n[features]\ndirect-package-test=[]\n[lib]\ncrate-type=["staticlib"]\n[dependencies]\n'''+
 'nsh-platform-macos={path='+q(sys.argv[2]+'/crates/nsh-platform-macos')+',default-features=false,features=["js"]}\n'+
 'nsh-engine={path='+q(sys.argv[2]+'/crates/nsh-engine')+',default-features=false,features=["js-core"]}\n'+
 'nsh-base={path='+q(sys.argv[2]+'/crates/nsh-base')+',default-features=false}\n'+
 'pawko-personal-shared={path='+q(sys.argv[3])+'}\n'+
 'pawko-personal-trust={path='+q(sys.argv[3]+'/../trust')+'}\n'+
 'nsh-package="=0.11.1"\nserde_json="=1.0.154"\nsha2="=0.10.9"\nrusqlite="=0.32.1"\n')
PY
cp "$root/test/mac-version-fence/Cargo.lock" "$work/host/Cargo.lock"
export FENCE_ROOT="$work/material/root.pub" FENCE_CAPS="$work/material/capabilities.json" FENCE_PKG1="$work/material/v1.nshpkg" FENCE_PKG2="$work/material/v2.nshpkg" SIGNED_JS1="$work/material/verified-1.js" SIGNED_JS2="$work/material/verified-2.js"
if [ "${PAWKO_DIRECT_PACKAGE_TEST:-}" = 1 ]; then set -- --features direct-package-test; else set --; fi
/usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" build --offline --locked --manifest-path "$work/host/Cargo.toml" --release "$@"
suffix=$(basename "$work" | tr -cd '[:alnum:]')
frameworks='-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network'
printf 'synthetic' > "$work/outside/sentinel"
for mode in upgrade fresh; do
 app="$work/$mode.app";mkdir -p "$app/Contents/MacOS"
 cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>local.pawko.version.$mode.$suffix</string><key>CFBundleExecutable</key><string>VersionTest</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleName</key><string>VersionTest</string></dict></plist>
PLIST
 # shellcheck disable=SC2086
 if [ "${PAWKO_DIRECT_PACKAGE_TEST:-}" = 1 ]; then swift_define="-D DIRECT_PACKAGE_TEST"; else swift_define=""; fi
 /usr/bin/swiftc $swift_define -parse-as-library -target "$(uname -m)-apple-macosx15.2" "$root/test/mac-version-fence/App.swift" "$work/target/release/libpawko_mac_signed_split_probe.a" $frameworks -lsqlite3 -o "$app/Contents/MacOS/VersionTest"
 /usr/bin/codesign --force --sign - --entitlements "$root/test/mac-panel-sandbox/entitlements.plist" "$app"
 /usr/bin/codesign --verify --strict "$app"
 /usr/bin/codesign -d --entitlements :- "$app" > "$work/entitlements-$mode.plist" 2> "$work/codesign-$mode.log"
 python3 - "$work/entitlements-$mode.plist" <<'PY'
import plistlib,sys
with open(sys.argv[1],'rb') as f:e=plistlib.load(f)
assert e=={'com.apple.security.app-sandbox':True,'com.apple.security.files.user-selected.read-only':True}
PY
done
python3 - "$work" <<'PY'
import os,pathlib,subprocess,sys
root=pathlib.Path(sys.argv[1]);
for mode in ('upgrade','fresh'):
 env=dict(os.environ,FENCE_CASE=mode,PAWKO_SYNTHETIC_SENTINEL=str(root/'outside/sentinel'))
 try:p=subprocess.run([str(root/(mode+'.app/Contents/MacOS/VersionTest'))],cwd=root,env=env,capture_output=True,text=True,timeout=60)
 except subprocess.TimeoutExpired as e:(root/(mode+'.log')).write_bytes((e.stdout or b'')+(e.stderr or b''));raise
 (root/(mode+'.log')).write_text(p.stdout+p.stderr);print(p.stdout,end='');print(p.stderr,end='',file=sys.stderr)
 assert p.returncode==0
 required=('ISOLATION_PASS','V1_READY_HEALTH_PASS','OLD_QUEUED_AND_TICKETS_DENIED_ZERO_WRITES','V2_INHERITED_HEALTH_PASS','V2_REAL_CONTROL_SINGLE_WRITE_PASS','APPVIEW_CLOSED') if mode=='upgrade' else ('ISOLATION_PASS','FRESH_NO_DRAFT_BEFORE_OPEN','FRESH_NO_DRAFT_DEFAULT_PASS','FRESH_HEALTH_PASS')
 if os.environ.get('PAWKO_DIRECT_PACKAGE_TEST')=='1':required+=('TAMPER_AND_EXPIRED_REJECTED_BEFORE_LOAD',) + (('INFLIGHT_REVOKED_ZERO_WRITES',) if mode=='fresh' else ())
 for token in required:assert token in p.stdout
PY
printf 'Private version test output: %s\n' "$work"
