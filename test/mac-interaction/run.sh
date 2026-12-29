#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
: "${PAWKO_INTERACTION_TEST_ROOT:?Set private test root}"
: "${PAWKO_INTERACTION_CARGO_HOME:?Set private offline Cargo cache}"
: "${NSH_SOURCE:?Set official NSH source}"
: "${NSH_BIN:?Set official NSH binary}"
: "${RUST_TOOLCHAIN_BIN:?Set absolute native rustup bin}"
case "$PAWKO_INTERACTION_TEST_ROOT:$PAWKO_INTERACTION_CARGO_HOME:$NSH_SOURCE:$NSH_BIN:$RUST_TOOLCHAIN_BIN" in /*:/*:/*:/*:/*) ;; *) exit 2;; esac
[ "$(git -C "$NSH_SOURCE" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ -z "$(git -C "$NSH_SOURCE" status --porcelain)" ]
case "$("$NSH_BIN" --version)" in 'nsh 0.11.1 (9b9260c)'*) ;; *) exit 2;; esac
umask 077
mkdir -p "$PAWKO_INTERACTION_TEST_ROOT"
work=$(mktemp -d "$PAWKO_INTERACTION_TEST_ROOT/p06.XXXXXXXX");work=$(cd "$work" && pwd -P)
mkdir -p "$work/source" "$work/host/src" "$work/ui" "$work/tmp" "$work/home" "$work/cache" "$work/journal/view" "$work/race"
git -C "$root" archive 84db04e3d90fddbb2ae715d55b2df0935d876a00 shared/album | tar -x -C "$work/source"
cp "$root/test/mac-interaction/App.tsx" "$root/test/mac-interaction/nsh.json" "$work/ui/"
cp "$root/test/mac-interaction/host.rs" "$work/host/src/lib.rs"
export PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" RUSTC="$RUST_TOOLCHAIN_BIN/rustc" CARGO_HOME="$PAWKO_INTERACTION_CARGO_HOME" CARGO_TARGET_DIR="$work/target" CARGO_INCREMENTAL=0 RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= MACOSX_DEPLOYMENT_TARGET=15.2 HOME="$work/home" XDG_CACHE_HOME="$work/cache" NSH_HOME="$work/home/nsh" TMPDIR="$work/tmp"
profile='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
/usr/bin/sandbox-exec -p "$profile" "$NSH_BIN" build --offline "$work/ui/App.tsx" --release --out "$work/ui/out"
python3 - "$work/host/Cargo.toml" "$NSH_SOURCE" "$work/source/shared/album" <<'PY'
import json,sys
p,nsh,album=sys.argv[1:];q=json.dumps
open(p,'w').write('''[package]\nname="pawko-mac-interaction-test"\nversion="0.1.0"\nedition="2021"\n[lib]\ncrate-type=["staticlib"]\n[dependencies]\n'''+
 'nsh-platform-macos={path='+q(nsh+'/crates/nsh-platform-macos')+',default-features=false,features=["js"]}\n'+
 'nsh-engine={path='+q(nsh+'/crates/nsh-engine')+',default-features=false,features=["js-core"]}\n'+
 'nsh-base={path='+q(nsh+'/crates/nsh-base')+',default-features=false}\n'+
 'pawko-album={path='+q(album)+'}\n'+
 'sha2="=0.10.9"\nlibc="=0.2.192"\nserde_json="=1.0.154"\n')
PY
if [ -f "$root/test/mac-interaction/Cargo.lock" ]; then cp "$root/test/mac-interaction/Cargo.lock" "$work/host/Cargo.lock"; else /usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" generate-lockfile --offline --manifest-path "$work/host/Cargo.toml"; fi
export P06_JS="$work/ui/out/bundle.js"
/usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" build --offline --locked --manifest-path "$work/host/Cargo.toml" --release
app="$work/InteractionTest.app";mkdir -p "$app/Contents/MacOS"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>local.pawko.interaction.$(basename "$work" | tr -cd '[:alnum:]')</string><key>CFBundleExecutable</key><string>InteractionTest</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleName</key><string>InteractionTest</string></dict></plist>
PLIST
/usr/bin/swiftc -parse-as-library -target "$(uname -m)-apple-macosx15.2" "$root/test/mac-interaction/App.swift" "$work/target/release/libpawko_mac_interaction_test.a" -framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network -o "$app/Contents/MacOS/InteractionTest"
/usr/bin/codesign --force --sign - "$app"
/usr/bin/codesign --verify --strict "$app"
if /usr/bin/otool -L "$app/Contents/MacOS/InteractionTest" | /usr/bin/grep -Eiq 'libjvm|libjava'; then echo 'Unexpected JVM dependency' >&2;exit 1;fi
python3 - "$app/Contents/MacOS/InteractionTest" "$work" "$profile" <<'PY'
import os,subprocess,sys
app,work,profile=sys.argv[1:]
def run(mode,folder):
 p=subprocess.run(['/usr/bin/sandbox-exec','-p',profile,app,mode,folder],capture_output=True,text=True,timeout=45)
 with open(os.path.join(work,mode+'.log'),'w') as f:f.write(p.stdout+p.stderr)
 print(p.stdout,end='');print(p.stderr,end='',file=sys.stderr)
 if p.returncode:raise SystemExit('test failed: '+mode)
 return p.stdout
s=run('ui',os.path.join(work,'journal'))
for x in ('P06_WAIT_AND_SEPARATE_STOP_RECEIPTS_PASS','P06_CLOSED_VIEW_SYSTEM_MENU_PASS'):
 if x not in s:raise SystemExit('missing '+x)
s=run('reopen',os.path.join(work,'journal'))
if 'P06_JOURNAL_REOPEN_DEDUP_PASS' not in s:raise SystemExit('missing reopen')
args=['/usr/bin/sandbox-exec','-p',profile,app,'race',os.path.join(work,'race')]
a=subprocess.Popen(args);b=subprocess.Popen(args)
try:codes=sorted((a.wait(timeout=15),b.wait(timeout=15)))
except subprocess.TimeoutExpired:
 for child in (a,b):
  if child.poll() is None:child.terminate()
 for child in (a,b):
  try:child.wait(timeout=3)
  except subprocess.TimeoutExpired:child.kill();child.wait()
 raise
if codes!=[0,2]:raise SystemExit('journal race failure')
print('P06_JOURNAL_TWO_PROCESS_RACE_PASS')
PY
printf 'Private interaction test output: %s\n' "$work"
