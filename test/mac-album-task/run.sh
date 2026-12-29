#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
: "${PAWKO_ALBUM_TEST_ROOT:?Set private test root}"
: "${PAWKO_ALBUM_CARGO_HOME:?Set private offline Cargo cache}"
: "${NSH_SOURCE:?Set official NSH source}"
: "${NSH_BIN:?Set official NSH binary}"
: "${RUST_TOOLCHAIN_BIN:?Set absolute native rustup bin}"
case "$PAWKO_ALBUM_TEST_ROOT:$PAWKO_ALBUM_CARGO_HOME:$NSH_SOURCE:$NSH_BIN:$RUST_TOOLCHAIN_BIN" in /*:/*:/*:/*:/*) ;; *) exit 2;; esac
[ "$(git -C "$NSH_SOURCE" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ -z "$(git -C "$NSH_SOURCE" status --porcelain)" ]
case "$("$NSH_BIN" --version)" in 'nsh 0.11.1 (9b9260c)'*) ;; *) exit 2;; esac
umask 077
mkdir -p "$PAWKO_ALBUM_TEST_ROOT"
work=$(mktemp -d "$PAWKO_ALBUM_TEST_ROOT/core.XXXXXXXX");work=$(cd "$work" && pwd -P)
mkdir -p "$work/source" "$work/host/src" "$work/ui" "$work/tmp" "$work/home" "$work/cache" "$work/normal" "$work/crash" "$work/reopen"
git -C "$root" archive 8b7dc22b99a067dd018eea7a449da7509d90f9fe shared/album | tar -x -C "$work/source"
cp "$root/shared/album-ui/App.tsx" "$root/shared/album-ui/nsh.json" "$work/ui/"
cp "$root/test/mac-album-task/host.rs" "$work/host/src/lib.rs"
export PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" RUSTC="$RUST_TOOLCHAIN_BIN/rustc" CARGO_HOME="$PAWKO_ALBUM_CARGO_HOME" CARGO_TARGET_DIR="$work/target" CARGO_INCREMENTAL=0 RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= MACOSX_DEPLOYMENT_TARGET=15.2 HOME="$work/home" XDG_CACHE_HOME="$work/cache" NSH_HOME="$work/home/nsh" TMPDIR="$work/tmp"
profile='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
/usr/bin/sandbox-exec -p "$profile" "$NSH_BIN" build --offline "$work/ui/App.tsx" --release --out "$work/ui/out"
python3 - "$work/host/Cargo.toml" "$NSH_SOURCE" "$work/source/shared/album" <<'PY'
import json,sys
p,nsh,album=sys.argv[1:];q=json.dumps
open(p,'w').write('''[package]\nname="pawko-mac-album-task-test"\nversion="0.1.0"\nedition="2021"\n[lib]\ncrate-type=["staticlib"]\n[dependencies]\n'''+
 'nsh-platform-macos={path='+q(nsh+'/crates/nsh-platform-macos')+',default-features=false,features=["js"]}\n'+
 'nsh-engine={path='+q(nsh+'/crates/nsh-engine')+',default-features=false,features=["js-core"]}\n'+
 'nsh-base={path='+q(nsh+'/crates/nsh-base')+',default-features=false}\n'+
 'pawko-album={path='+q(album)+',features=["experimental-native-vault"]}\n'+
 'base64="=0.22.1"\nserde_json="=1.0.154"\n')
PY
if [ -f "$root/test/mac-album-task/Cargo.lock" ]; then cp "$root/test/mac-album-task/Cargo.lock" "$work/host/Cargo.lock"; else /usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" generate-lockfile --offline --manifest-path "$work/host/Cargo.toml"; fi
export ALBUM_JS="$work/ui/out/bundle.js"
/usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" build --offline --locked --manifest-path "$work/host/Cargo.toml" --release
/usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" tree --offline --locked --manifest-path "$work/host/Cargo.toml" > "$work/dependencies.log"
grep -F 'pawko-album v0.3.0' "$work/dependencies.log" >/dev/null
grep -F 'nsh-engine v0.11.1' "$work/dependencies.log" >/dev/null
printf 'ALBUM_PINNED_DEPENDENCIES_PASS\n'
app="$work/AlbumTaskTest.app";mkdir -p "$app/Contents/MacOS"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>local.pawko.albumtask.$(basename "$work" | tr -cd '[:alnum:]')</string><key>CFBundleExecutable</key><string>AlbumTaskTest</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleName</key><string>AlbumTaskTest</string></dict></plist>
PLIST
/usr/bin/swiftc -parse-as-library -target "$(uname -m)-apple-macosx15.2" "$root/test/mac-album-task/App.swift" "$work/target/release/libpawko_mac_album_task_test.a" -framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network -o "$app/Contents/MacOS/AlbumTaskTest"
/usr/bin/codesign --force --sign - "$app"
/usr/bin/codesign --verify --strict "$app"
if /usr/bin/otool -L "$app/Contents/MacOS/AlbumTaskTest" | /usr/bin/grep -Eiq 'libjvm|libjava'; then
 echo 'Unexpected JVM dependency in test bundle' >&2;exit 1
fi
if find "$app" \( -iname '*.jar' -o -name java -o -name libjvm.dylib \) -print | grep -q .; then echo 'Unexpected JVM artifact' >&2;exit 1;fi
printf 'ALBUM_NO_JVM_ARTIFACT_PASS\n'
for d in normal crash reopen; do mkdir "$work/$d/view"; done
python3 - "$app/Contents/MacOS/AlbumTaskTest" "$work" "$profile" <<'PYRUN'
import os,subprocess,sys,time
app,work,profile=sys.argv[1:]
required={
 'normal':('P03_AGENT_SWITCH_INTERVIEW_PASS','NSH_B_SELECT_MENU_A_SINGLE_EXPORT_PASS'),
 'crash':('P03_AGENT_SWITCH_INTERVIEW_PASS','TEST_PROCESS_EXIT_AFTER_WRITE'),
 'recover':('READPERMIT_RECOVERY_AND_RESULT_PASS',),
 'prepare':('P03_AGENT_SWITCH_INTERVIEW_PASS','INTERVIEW_REVIEW_SAVED_FOR_REOPEN'),
 'resume':('INTERVIEW_REOPEN_REVIEW_AND_STALE_PASS','INTERVIEW_REOPEN_MENU_A_SINGLE_EXPORT_PASS'),
}
pids={}
for mode,signals in required.items():
 folder='normal' if mode=='normal' else 'crash' if mode in ('crash','recover') else 'reopen'
 with open(os.path.join(work,mode+'.log'),'w+') as log:
  proc=subprocess.Popen(['/usr/bin/sandbox-exec','-p',profile,app,mode,os.path.join(work,folder)],stdout=log,stderr=subprocess.STDOUT)
  pids[mode]=proc.pid
  deadline=time.monotonic()+45;forbidden=False;observed=set()
  while proc.poll() is None and time.monotonic()<deadline:
   rows=subprocess.check_output(['/bin/ps','-axo','pid=,ppid=,comm='],text=True).splitlines()
   parsed=[r.strip().split(None,2) for r in rows];owned={proc.pid};changed=True
   while changed:
    changed=False
    for r in parsed:
     if len(r)==3 and r[0].isdigit() and r[1].isdigit() and (int(r[0])==proc.pid or int(r[1]) in owned):
      pid=int(r[0]);name=os.path.basename(r[2]).strip("()");observed.add(name)
      if name.lower() in {'java','javac','jpackage','gradle','kotlinc'}:forbidden=True
      if pid not in owned:owned.add(pid);changed=True
   if forbidden:break
   time.sleep(0.05)
  if proc.poll() is None:
   proc.terminate()
   try:proc.wait(timeout=3)
   except subprocess.TimeoutExpired:proc.kill();proc.wait()
   raise SystemExit('owned test process timed out or forbidden descendant observed')
  log.seek(0);output=log.read();print(output,end='')
  if forbidden or proc.returncode!=0 or any(x not in output for x in signals):raise SystemExit('test failed: '+mode)
  print('ALBUM_PROCESS_AUDIT_PASS '+mode+': '+','.join(sorted(observed)))
if pids['prepare']==pids['resume']:raise SystemExit('reopen did not use a distinct process')
print('INTERVIEW_DISTINCT_PROCESS_REOPEN_PASS')
PYRUN
printf 'Private album test output: %s\n' "$work"
