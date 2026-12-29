#!/bin/sh
set -eu
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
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
umask 077
unset CC CXX CFLAGS CXXFLAGS JAVA_HOME JDK_HOME CLASSPATH JAVA_TOOL_OPTIONS
export CARGO_PROFILE_RELEASE_STRIP=none CARGO_NET_OFFLINE=true
mkdir -p "$PAWKO_VERSION_TEST_ROOT"
work=$(mktemp -d "$PAWKO_VERSION_TEST_ROOT/version.XXXXXXXX");work=$(cd "$work" && pwd -P)
mkdir -p "$work/source" "$work/host/src" "$work/home" "$work/cache" "$work/outside"
git -C "$root" archive 8fbe619d3108151d3fc119102bb8379cc75bfb9c personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$work/source"
export PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" RUSTC="$RUST_TOOLCHAIN_BIN/rustc" CARGO_HOME="$PAWKO_SPLIT_CARGO_HOME" CARGO_TARGET_DIR="$work/target" CARGO_INCREMENTAL=0 RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= MACOSX_DEPLOYMENT_TARGET=15.2 HOME="$work/home" XDG_CACHE_HOME="$work/cache" NSH_HOME="$work/home/nsh" TMPDIR="$work"
profile='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
mkdir "$work/material"
cp "$PAWKO_VERSION_SOURCE/root.pub" "$PAWKO_VERSION_SOURCE/v1.nshpkg" "$PAWKO_VERSION_SOURCE/v2.nshpkg" "$work/material/"
check "$work/material/root.pub" e747cdde2af121e8b30aeaaae98d66fed83ed659e2f3dc8a80616001ef7ef8bd
check "$work/material/v1.nshpkg" 3c00b24a51b040e88467d0d720b5ec36ce5040870961e4a191f63ed1062a08ec
check "$work/material/v2.nshpkg" d1aaa7ce70968447b1ec94810ca0fd6f23e9f885bffd7c4b69182f0ce5fb1b53

python3 - "$work/material" <<'PY'
import base64, datetime, json, pathlib, sys, time
now=time.time()
for n,interval in [(1,("04:19:41","05:20:41")),(2,("04:20:05","05:21:05"))]:
    raw=(pathlib.Path(sys.argv[1])/f"v{n}.nshpkg").read_bytes()
    header=json.loads(raw[12:12+int.from_bytes(raw[8:12],"little")])
    body=json.loads(base64.b64decode(header["certificate"]["body"],validate=True))
    first,last=body["notBefore"],body["notAfter"]
    stamps=tuple(datetime.datetime.fromtimestamp(t,datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ") for t in (first,last))
    print("N08_CLOCK",n,*stamps,int(now))
    if stamps!=tuple("2026-12-29T"+h+"Z" for h in interval) or not first<=now<=last:
        sys.exit("N08 certificate outside pinned interval, refusing launch")
PY
cat > "$work/material/capabilities.json" <<'CAPS'
{"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false}
CAPS
for n in 1 2; do
 /usr/bin/sandbox-exec -p "$profile" "$NSH_BIN" verify --root "$work/material/root.pub" "$work/material/v$n.nshpkg" > "$work/verify-$n.log"
 grep -F "valid: com.example.n07.healthy $n (build $n)" "$work/verify-$n.log"
done
cp "$root/test/mac-version-fence/host.rs" "$work/host/src/lib.rs"
cp "$root/test/mac-n08/probe.rs" "$work/host/src/probe.rs"
python3 - "$work/host/Cargo.toml" "$NSH_SOURCE" "$work/source/personal/shared" <<'PY'
import json,sys
q=json.dumps
open(sys.argv[1],'w').write('''[package]\nname="pawko-mac-signed-split-probe"\nversion="0.1.0"\nedition="2024"\n[features]\nmodel-n08=[]\ndirect-package-test=[]\n[lib]\ncrate-type=["staticlib"]\n[dependencies]\n'''+
 'nsh-platform-macos={path='+q(sys.argv[2]+'/crates/nsh-platform-macos')+',default-features=false,features=["js"]}\n'+
 'nsh-engine={path='+q(sys.argv[2]+'/crates/nsh-engine')+',default-features=false,features=["js-core"]}\n'+
 'nsh-base={path='+q(sys.argv[2]+'/crates/nsh-base')+',default-features=false}\n'+
 'pawko-personal-shared={path='+q(sys.argv[3])+'}\n'+
 'pawko-personal-trust={path='+q(sys.argv[3]+'/../trust')+'}\n'+
 'nsh-package="=0.11.1"\nserde_json="=1.0.154"\nsha2="=0.10.9"\nrusqlite="=0.32.1"\n')
PY
cp "$root/test/mac-version-fence/Cargo.lock" "$work/host/Cargo.lock"
export FENCE_ROOT="$work/material/root.pub" FENCE_CAPS="$work/material/capabilities.json" FENCE_PKG1="$work/material/v1.nshpkg" FENCE_PKG2="$work/material/v2.nshpkg"
set -- --features direct-package-test,model-n08
/usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" build --offline --locked --manifest-path "$work/host/Cargo.toml" --release "$@"
suffix=$(basename "$work" | tr -cd '[:alnum:]')
frameworks='-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network'
printf 'synthetic' > "$work/outside/sentinel"
mode=model
 app="$work/$mode.app";mkdir -p "$app/Contents/MacOS"
 cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>local.pawko.n08.$mode.$suffix</string><key>CFBundleExecutable</key><string>VersionTest</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleName</key><string>VersionTest</string></dict></plist>
PLIST
 # shellcheck disable=SC2086
 /usr/bin/swiftc -parse-as-library -target "$(uname -m)-apple-macosx15.2" "$root/test/mac-n08/App.swift" "$work/target/release/libpawko_mac_signed_split_probe.a" $frameworks -lsqlite3 -o "$app/Contents/MacOS/VersionTest"
 /usr/bin/codesign --force --sign - --entitlements "$root/test/mac-panel-sandbox/entitlements.plist" "$app"
 /usr/bin/codesign --verify --strict "$app"
 /usr/bin/codesign -d --entitlements :- "$app" > "$work/entitlements-$mode.plist" 2> "$work/codesign-$mode.log"
 python3 - "$work/entitlements-$mode.plist" <<'PY'
import plistlib,sys
with open(sys.argv[1],'rb') as f:e=plistlib.load(f)
assert e=={'com.apple.security.app-sandbox':True,'com.apple.security.files.user-selected.read-only':True}
PY
printf 'N08 isolated build %s\n' "$work"
/usr/bin/otool -L "$app/Contents/MacOS/VersionTest" > "$work/deps.log"
if grep -Eiq 'libjvm|libjava|libjli' "$work/deps.log"; then exit 1; fi
python3 - "$work" <<'PY'
import os,pathlib,secrets,subprocess,sys
base=pathlib.Path(sys.argv[1])
exe=base/'model.app/Contents/MacOS/VersionTest'
install=secrets.token_hex(16)
for step,token in [('first','N08_V1_RENAME_PASS'),('upgrade','N08_EQUAL_SLIDER_PASS'),('reopen','N08_REOPEN_PASS')]:
    env=dict(PATH="/usr/bin:/bin",N08_INSTALL=install,N08_STEP=step,PAWKO_SYNTHETIC_SENTINEL=str(base/'outside/sentinel'))
    p=subprocess.run([str(exe)],env=env,cwd=base,capture_output=True,timeout=50)
    (base/(step+'.log')).write_bytes(p.stdout+p.stderr)
    print('phase',step,'exit',p.returncode,flush=True)
    print(p.stdout.decode(),flush=True)
    if p.returncode or any(marker not in p.stdout.decode() for marker in ('ISOLATION_PASS','N08_APPVIEW_HEALTH',token,'N08_PROCESS_CLOSED')):
        print(p.stderr.decode()[-1200:],file=sys.stderr)
        raise SystemExit(1)
PY
