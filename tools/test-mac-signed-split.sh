#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
: "${PAWKO_SIGNED_TEST_ROOT:?Set a private isolated build root}"
: "${PAWKO_SPLIT_CARGO_HOME:?Set a private offline Cargo cache}"
: "${NSH_SOURCE:?Set the official NSH 0.11.1 checkout}"
: "${NSH_BIN:?Set the official NSH 0.11.1 CLI}"
: "${RUST_TOOLCHAIN_BIN:?Set the native rustup toolchain bin directory}"
: "${PAWKO_SIGNED_MATERIAL:?Set the fixed read-only test material directory}"
case "$PAWKO_SIGNED_TEST_ROOT:$PAWKO_SPLIT_CARGO_HOME:$NSH_SOURCE:$NSH_BIN:$RUST_TOOLCHAIN_BIN:$PAWKO_SIGNED_MATERIAL" in /*:/*:/*:/*:/*:/*) ;; *) exit 2;; esac
[ "$(git -C "$NSH_SOURCE" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ -z "$(git -C "$NSH_SOURCE" status --porcelain)" ]
case "$("$NSH_BIN" --version)" in 'nsh 0.11.1 (9b9260c)'*) ;; *) exit 2;; esac
check() { [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ] || { echo 'Fixed test input digest mismatch' >&2; exit 1; }; }
case "${PAWKO_SPLIT_CASE:-controlled}" in
  controlled)
    PAWKO_SPLIT_CASE=controlled; package=plan-1.nshpkg; js=bundle.js; PAWKO_CERT_CUTOFF=1798509689
    package_hash=4f2641bddd731c62502931b0db8932a3f0bfbf0670be1dacf153df3ffc7cc68e
    root_hash=6e0806d538a59179aa0b968ea5fbdf1dbee26cccd41c122a8d5f58d091ad400b
    js_hash=ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa
    expected_identity='valid: com.example.pawko.planexperiment 1.0.0 (build 1)'
    check "$PAWKO_SIGNED_MATERIAL/App.tsx" ade20209e8e3d40bc6e2c1d4bab900c71b5139afd8259d9f424f91bec00c8abe
    check "$PAWKO_SIGNED_MATERIAL/nsh.json" 7d700c4c2f81d9d371c2cd559b5133dc2f965d5a8e3a9bf08e630a1fd576823a
    check "$PAWKO_SIGNED_MATERIAL/tsconfig.json" a00e28ba9f6cbc2449abc090d092fa2cb9b4c4a3e5d42b20fa39872c4d63007b
    check "$PAWKO_SIGNED_MATERIAL/verified-1.js" "$js_hash"
    cmp "$PAWKO_SIGNED_MATERIAL/verified-1.js" "$PAWKO_SIGNED_MATERIAL/$js" ;;
  fresh-controlled)
    PAWKO_SPLIT_CASE=fresh-controlled; package=plan-1.nshpkg; js=bundle.js
    PAWKO_CERT_CUTOFF=$(( $(/bin/date -u +%s) + 3500 ))
    js_hash=ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa
    expected_identity='valid: com.example.pawko.planexperiment 1.0.0 (build 1)'
    check "$PAWKO_SIGNED_MATERIAL/App.tsx" ade20209e8e3d40bc6e2c1d4bab900c71b5139afd8259d9f424f91bec00c8abe
    check "$PAWKO_SIGNED_MATERIAL/nsh.json" 7d700c4c2f81d9d371c2cd559b5133dc2f965d5a8e3a9bf08e630a1fd576823a
    check "$PAWKO_SIGNED_MATERIAL/tsconfig.json" a00e28ba9f6cbc2449abc090d092fa2cb9b4c4a3e5d42b20fa39872c4d63007b ;;
  model1|model2)
    PAWKO_SPLIT_CASE=${PAWKO_SPLIT_CASE}; PAWKO_CERT_CUTOFF=1798511395; root_hash=2cf978ed0b2408a93b0de5c10f40be3a71b5954271728afabaea19f514fab0d5
    if [ "$PAWKO_SPLIT_CASE" = model1 ]; then
      package=v1.nshpkg; js=bundle-1.js; package_hash=41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8
      js_hash=6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9; expected_identity='valid: com.example.chat-split 1 (build 1)'
      check "$PAWKO_SIGNED_MATERIAL/source-1.tsx" 8044e10c6042ff6b210c247d58eb3705450cb67f43a815b7905e4ee60d349120
    else
      package=v2.nshpkg; js=bundle-2.js; package_hash=c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae
      js_hash=4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc; expected_identity='valid: com.example.chat-split 1 (build 2)'
      check "$PAWKO_SIGNED_MATERIAL/source-2.tsx" 171eceb8243e1a9b49cd877627c9aa1b748ab5468b51350406e7d71f2af8b4f1
    fi ;;
  *) exit 2 ;;
esac
export PAWKO_SPLIT_CASE PAWKO_CERT_CUTOFF
guard_time() {
  now=$(/bin/date -u +%s)
  if [ "$now" -ge "$PAWKO_CERT_CUTOFF" ]; then echo 'Test material expired; fresh independent test root and installation required' >&2; exit 1; fi
}
guard_time
if [ "$PAWKO_SPLIT_CASE" != fresh-controlled ]; then
  check "$PAWKO_SIGNED_MATERIAL/$package" "$package_hash"
  check "$PAWKO_SIGNED_MATERIAL/root.pub" "$root_hash"
fi
check "$PAWKO_SIGNED_MATERIAL/$js" "$js_hash"
check "$PAWKO_SIGNED_MATERIAL/capabilities.json" 03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc
umask 077
unset CC CXX CFLAGS CXXFLAGS
mkdir -p "$PAWKO_SIGNED_TEST_ROOT"
work=$(mktemp -d "$PAWKO_SIGNED_TEST_ROOT/run.XXXXXXXX")
work=$(cd "$work" && pwd -P)
printf '%s\n' "$PAWKO_CERT_CUTOFF" > "$work/test-cutoff-utc-seconds.txt"
mkdir -p "$work/source" "$work/host/src" "$work/home" "$work/cache" "$work/app/SplitTest.app/Contents/MacOS" "$work/app/SplitTest.app/Contents/Resources" "$work/outside"
git -C "$root" archive c0d0609ef890afa8d994de798999c9b72d0ab82e personal/shared personal/trust personal/policy.rs personal/split.rs personal/plan_signer | tar -x -C "$work/source"
if [ "$PAWKO_SPLIT_CASE" = fresh-controlled ]; then
  mkdir -p "$work/signer-input" "$work/signer-home" "$work/signer-target"
  cp "$PAWKO_SIGNED_MATERIAL/bundle.js" "$PAWKO_SIGNED_MATERIAL/capabilities.json" "$work/signer-input/"
  printf '%s\n' '{"id":"com.example.pawko.planexperiment"}' > "$work/signer-input/app.json"
  env PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" RUSTC="$RUST_TOOLCHAIN_BIN/rustc" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0 CARGO_HOME="$PAWKO_SPLIT_CARGO_HOME" CARGO_TARGET_DIR="$work/signer-target" HOME="$work/signer-home" /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' "$RUST_TOOLCHAIN_BIN/cargo" build --offline --locked --manifest-path "$work/source/personal/plan_signer/Cargo.toml" --release
  /usr/bin/sandbox-exec -p "(version 1)(allow default)(deny network* (remote ip))(deny file-write* (require-not (subpath \"$work\")))(deny process-exec (require-not (literal \"$work/signer-target/release/pawko-plan-test-signer\")))" "$work/signer-target/release/pawko-plan-test-signer" "$work/signer-input" "$work/material"
  cp "$work/signer-input/bundle.js" "$work/signer-input/capabilities.json" "$work/material/"
  cmp "$work/material/bundle.js" "$work/material/verified-1.js"
  PAWKO_SIGNED_MATERIAL="$work/material"
  shasum -a 256 "$PAWKO_SIGNED_MATERIAL/plan-1.nshpkg" "$PAWKO_SIGNED_MATERIAL/root.pub" "$PAWKO_SIGNED_MATERIAL/verified-1.js" > "$work/fresh-hashes.txt"
fi
git -C "$root" show c0d0609ef890afa8d994de798999c9b72d0ab82e:personal/evidence/task-0dc76956a827/native/src/main.rs > "$work/original.rs"
python3 - "$work/original.rs" "$work/host/src/lib.rs" "$root/test/mac-split-signed/host.rs" "$work/host/Cargo.toml" "$NSH_SOURCE" "$work/source/personal/shared" "$PAWKO_SPLIT_CASE" "$js_hash" <<'PY'
import json,sys
source=open(sys.argv[1]).read().split('fn app(bundle:',1)[0]
source=source.replace('use nsh_core::{Point, Points};\n','').replace('use nsh_engine::{Bundle, EngineConfig, HostCall, HostChannel};','use nsh_engine::{Bundle, HostCall, HostChannel};').replace('use nsh_testing::{DragOptions, Headless};\n','')
source=source[:source.index('fn channel(')]+source[source.index('fn digest('):]
source=source.replace('fn answer(state: Arc<Mutex<State>>, call: HostCall) {\n    let mut s = state.lock().unwrap();', 'fn answer(state: Arc<Mutex<State>>, call: HostCall, alive: Arc<AtomicBool>) {\n    let mut s = state.lock().unwrap();\n    if !alive.load(Ordering::SeqCst) { call.reject(\"view closed\"); return; }')
source += '\n'+open(sys.argv[3]).read()
if sys.argv[7] in ('model1','model2'):
    source=source.replace('com.example.pawko.planexperiment','com.example.chat-split').replace('ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa',sys.argv[8])
    source=source.replace('["alice".into(), "bob".into(), "child".into()]','["adult1".into(), "adult2".into(), "child".into()]').replace('["alice".into(),"bob".into(),"child".into()]','["adult1".into(),"adult2".into(),"child".into()]').replace('["alice","bob","child"]','["adult1","adult2","child"]')
    if sys.argv[7] == 'model2':
        source=source.replace('[10000,10000,10000]','[12000,12000,6000]').replace('[10,10,10]','[10,10,5]')
open(sys.argv[2],'w').write(source)
q=json.dumps
open(sys.argv[4],'w').write('''[package]\nname="pawko-mac-signed-split-probe"\nversion="0.1.0"\nedition="2024"\n[lib]\ncrate-type=["staticlib"]\n[dependencies]\n'''+
 'nsh-platform-macos={path='+q(sys.argv[5]+'/crates/nsh-platform-macos')+',default-features=false,features=["js"]}\n'+
 'nsh-engine={path='+q(sys.argv[5]+'/crates/nsh-engine')+',default-features=false,features=["js-core"]}\n'+
 'nsh-base={path='+q(sys.argv[5]+'/crates/nsh-base')+',default-features=false}\n'+
 'pawko-personal-shared={path='+q(sys.argv[6])+'}\n'+
 'pawko-personal-trust={path='+q(sys.argv[6]+'/../trust')+'}\n'+
 'nsh-package="=0.11.1"\nserde_json="=1.0.154"\nsha2="=0.10.9"\n')
PY
cp "$PAWKO_SIGNED_MATERIAL/$package" "$work/app/SplitTest.app/Contents/Resources/plan-1.nshpkg"
cp "$PAWKO_SIGNED_MATERIAL/$js" "$work/app/SplitTest.app/Contents/Resources/verified-1.js"
cp "$PAWKO_SIGNED_MATERIAL/root.pub" "$PAWKO_SIGNED_MATERIAL/capabilities.json" "$work/app/SplitTest.app/Contents/Resources/"
printf 'synthetic' > "$work/outside/sentinel"
unset CC CXX CFLAGS CXXFLAGS
export PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" RUSTC="$RUST_TOOLCHAIN_BIN/rustc" CARGO_HOME="$PAWKO_SPLIT_CARGO_HOME" CARGO_TARGET_DIR="$work/target" CARGO_INCREMENTAL=0 RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= MACOSX_DEPLOYMENT_TARGET=15.2 HOME="$work/home" XDG_CACHE_HOME="$work/cache" NSH_HOME="$work/home/nsh" TMPDIR="$work"
export PAWKO_SIGNED_PACKAGE="$work/app/SplitTest.app/Contents/Resources/plan-1.nshpkg" PAWKO_SIGNED_ROOT="$work/app/SplitTest.app/Contents/Resources/root.pub" PAWKO_SIGNED_CAPS="$work/app/SplitTest.app/Contents/Resources/capabilities.json"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' "$NSH_BIN" verify --offline --root "$PAWKO_SIGNED_ROOT" "$PAWKO_SIGNED_PACKAGE" > "$work/preflight-verify.log"
grep -F "$expected_identity" "$work/preflight-verify.log"
cp "$root/test/mac-split-signed/Cargo.lock" "$work/host/Cargo.lock"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' "$RUST_TOOLCHAIN_BIN/cargo" build --offline --locked --manifest-path "$work/host/Cargo.toml" --release
suffix=$(basename "$work" | tr -cd '[:alnum:]')
cat > "$work/app/SplitTest.app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>local.pawko.signedsplit.$suffix</string><key>CFBundleExecutable</key><string>SplitTest</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleName</key><string>SplitTest</string></dict></plist>
PLIST
frameworks='-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network'
# shellcheck disable=SC2086
/usr/bin/swiftc -parse-as-library -target "$(uname -m)-apple-macosx15.2" "$root/test/mac-split-signed/App.swift" "$work/target/release/libpawko_mac_signed_split_probe.a" $frameworks -lsqlite3 -o "$work/app/SplitTest.app/Contents/MacOS/SplitTest"
/usr/bin/codesign --force --sign - --entitlements "$root/test/mac-panel-sandbox/entitlements.plist" "$work/app/SplitTest.app"
/usr/bin/codesign --verify --strict "$work/app/SplitTest.app"
/usr/bin/codesign -d --entitlements :- "$work/app/SplitTest.app" > "$work/entitlements.plist" 2> "$work/codesign.log"
python3 - "$work/entitlements.plist" <<'PY'
import plistlib,sys
with open(sys.argv[1],'rb') as f: e=plistlib.load(f)
assert e=={'com.apple.security.app-sandbox':True,'com.apple.security.files.user-selected.read-only':True}
PY
guard_time
HOME="$work/home" XDG_CACHE_HOME="$work/cache" /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' "$NSH_BIN" verify --offline --root "$PAWKO_SIGNED_ROOT" "$PAWKO_SIGNED_PACKAGE" > "$work/verify.log"
grep -F "$expected_identity" "$work/verify.log"
python3 - "$work" <<'PY'
import os,pathlib,subprocess,sys
root=pathlib.Path(sys.argv[1]); app=root/'app/SplitTest.app/Contents/MacOS/SplitTest'
env=dict(os.environ,PAWKO_SYNTHETIC_SENTINEL=str(root/'outside/sentinel'))
try:
 p=subprocess.run([str(app)],cwd=root,env=env,capture_output=True,text=True,timeout=55)
except subprocess.TimeoutExpired as e:
 (root/'app.log').write_bytes((e.stdout or b'')+(e.stderr or b''));raise
(root/'app.log').write_text(p.stdout+p.stderr)
print(p.stdout,end='');print(p.stderr,end='',file=sys.stderr)
assert p.returncode==0
for token in ('ISOLATION_PASS','APPVIEW_CREATED','SINGLE_VIEW_PASS','REAL_OPEN_AND_RENDER_PASS','SAME_SESSION_HEALTHY_RECEIPT_PASS','REAL_PENDING_REVOKE_PASS','APPVIEW_CLOSED'):
 assert token in p.stdout
PY
printf 'Private signed split output: %s\n' "$work"
