#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_AAR:?official v0.11.1 release nsh.aar required}"
: "${NSH_CLI:?official v0.11.1 CLI required}"
: "${NSH_SERIAL:?isolated emulator serial required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(shasum -a 256 "$NSH_AAR" | cut -d ' ' -f1)" = 627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6 ]
[ "$("$NSH_CLI" --version)" = 'nsh 0.11.1 (9b9260c)' ]
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}; bt="$sdk/build-tools/35.0.0"; api="$sdk/platforms/android-35/android.jar"
ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"; out=build/nsh-host
[ "${NSH_TEST_CROSS:-}" != 1 ] || out=build/nsh-cross-host
commit=${NSH_SHARED_COMMIT:-82c71507b829c9f6c930b4868e336f9ac48cc33f}; [ "$commit" = 82c71507b829c9f6c930b4868e336f9ac48cc33f ] || { echo "unsupported shared snapshot" >&2; exit 1; }
shared="build/shared-$commit"
mkdir -p "$out/classes" "$out/dex" "$out/lib/arm64-v8a" "$out/assets" "$shared" build/shared-fb44f49 build/shared-82c7150
git archive "$commit" core shared/album shared/album-ui mac/AlbumGuardImpl.java | tar -x -C "$shared"
git archive 82c71507b829c9f6c930b4868e336f9ac48cc33f shared/album | tar -x -C build/shared-82c7150
git archive fb44f497e5a13c0626d8c83c43efd4c7d91b8556 shared/task-ui | tar -x -C build/shared-fb44f49
"$NSH_CLI" build --offline build/shared-fb44f49/shared/task-ui/App.tsx --release --out "$PWD/$out/assets/tasks"
"$NSH_CLI" build --offline "$shared/shared/album-ui/App.tsx" --release --out "$PWD/$out/assets/album"
CARGO_TARGET_DIR="$PWD/build/nsh-bridge-target" CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0 /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo build --offline --locked --manifest-path android/nsh-bridge/Cargo.toml --target aarch64-linux-android
"$ndk/bin/aarch64-linux-android30-clang" -shared android/nsh-bridge/bridge.c build/nsh-bridge-target/aarch64-linux-android/debug/libpawko_android_album_bridge.a -llog -ldl -lm -o "$out/lib/arm64-v8a/libpawko_album_bridge.so"
unzip -p "$NSH_AAR" classes.jar > "$out/nsh.jar"
unzip -p "$NSH_AAR" jni/arm64-v8a/libnsh.so > "$out/lib/arm64-v8a/libnsh.so"
if [ "${NSH_TEST_CROSS:-}" = 1 ]; then
  mkdir -p "$out/test-source"
  python3 - "$out/test-source/PawkoActivity.java" <<'PYCODE'
import pathlib,sys
s=pathlib.Path('android/PawkoActivity.java').read_text()
needle='super.onActivityResult(code,result,data);'
assert s.count(needle)==1
s=s.replace(needle,needle+' PickerCallbackEvidence.record(code,result,data);')
start='picking=d;startActivityForResult(intent,photos?PHOTO:TEXT);'
assert s.count(start)==1
s=s.replace(start,'picking=d;PickerCallbackEvidence.observe(intent);startActivityForResult(intent,photos?PHOTO:TEXT);')
pathlib.Path(sys.argv[1]).write_text(s)
PYCODE
  set --; for source in android/*.java; do [ "$source" = android/PawkoActivity.java ] || set -- "$@" "$source"; done
  javac --release 11 -encoding UTF-8 -cp "$api:$out/nsh.jar" -d "$out/classes" "$shared"/core/*.java "$@" "$out/test-source/PawkoActivity.java" android/nsh-bridge/*.java androidTest/nshhost/HostProbe.java androidTest/nshcross/PickerCallbackEvidence.java
else
  javac --release 11 -encoding UTF-8 -cp "$api:$out/nsh.jar" -d "$out/classes" "$shared"/core/*.java android/*.java android/nsh-bridge/*.java androidTest/nshhost/HostProbe.java
fi
jar --create --file "$out/app.jar" -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/app.jar" "$out/nsh.jar"
python3 - "$out/AndroidManifest.xml" <<'PY'
import pathlib,sys
s=pathlib.Path('android/AndroidManifest.xml').read_text().replace('local.pawko.travel','local.pawko.nshhost').replace('</manifest>','<instrumentation android:name="pawko.HostProbe" android:targetPackage="local.pawko.nshhost"/></manifest>')
pathlib.Path(sys.argv[1]).write_text(s)
PY
"$bt/aapt2" link -I "$api" --manifest "$out/AndroidManifest.xml" -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes*.dex)
(cd "$out" && zip -q -0 -r resources.apk lib/arm64-v8a assets/album assets/tasks)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
if [ ! -e "$out/test.jks" ]; then
  openssl rand -hex 24 > "$out/test.pass"
  keytool -genkeypair -keystore "$out/test.jks" -storepass:file "$out/test.pass" -alias test -dname 'CN=Local NSH host test' -keyalg RSA -keysize 2048 -validity 1 >/dev/null 2>&1
fi
"$bt/apksigner" sign --ks "$out/test.jks" --ks-pass "file:$out/test.pass" --out "$out/host.apk" "$out/aligned.apk"
if [ "${NSH_BUILD_ONLY:-}" = 1 ]; then
  "$bt/apksigner" verify "$out/host.apk"
  "$bt/aapt" dump badging "$out/host.apk" | head -n 3
  exit 0
fi
# Independent Mac JVM Engine peer and loopback relay; never use the live service port.
if lsof -nP -iTCP:42785 -sTCP:LISTEN >/dev/null 2>&1; then echo 'test port occupied' >&2; exit 1; fi
if [ -e build/PawkoAlbumGate ]; then echo 'test gate path already occupied' >&2; exit 1; fi
peer=; reverse=; installed=; work=$(mktemp -d "$PWD/build/nsh-socket.XXXXXX")
cleanup(){
  [ -z "$peer" ] || kill "$peer" 2>/dev/null || true
  [ -z "$reverse" ] || adb -s "$NSH_SERIAL" reverse --remove tcp:42785 >/dev/null 2>&1 || true
  [ -z "$installed" ] || adb -s "$NSH_SERIAL" uninstall local.pawko.nshhost >/dev/null 2>&1 || true
  rm -f build/PawkoAlbumGate
  rm -rf "$work"
}
trap cleanup EXIT
CARGO_TARGET_DIR="$PWD/build/nsh-peer-target" RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0 /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo build --offline --locked --manifest-path "$shared/shared/album/Cargo.toml" --bin pawko-album-gate
cp build/nsh-peer-target/debug/pawko-album-gate build/PawkoAlbumGate
mkdir -p "$work/classes"
javac --release 11 -encoding UTF-8 -d "$work/classes" "$shared"/core/*.java "$shared/mac/AlbumGuardImpl.java" androidTest/nshhost/MacSocketPeer.java
adb -s "$NSH_SERIAL" install -r "$out/host.apk" >/dev/null
installed=yes
adb -s "$NSH_SERIAL" reverse --no-rebind tcp:42785 tcp:42785
reverse=yes
java -Djava.awt.headless=true -cp "$work/classes" pawko.MacSocketPeer "$work" > "$work/peer.log" 2>&1 &
peer=$!
for i in $(seq 1 100); do [ ! -s "$work/invite" ] || break; sleep .1; done
if [ ! -s "$work/invite" ]; then cat "$work/peer.log"; exit 1; fi
adb -s "$NSH_SERIAL" shell am instrument -w -e invite "$(cat "$work/invite")" -e expected "$(cat "$work/second-sha")" local.pawko.nshhost/pawko.HostProbe | tee "$out/result.txt"
grep -q ANDROID_HOST_ALBUM_PASS "$out/result.txt"
for i in $(seq 1 100); do [ ! -s "$work/peer-pass" ] || break; sleep .1; done
if [ ! -s "$work/peer-pass" ]; then cat "$work/peer.log"; exit 1; fi
wait "$peer"; peer=
expected=$(sed -n 's/^INSTRUMENTATION_RESULT: reverse_expected=//p' "$out/result.txt" | tr -d '\r')
[ -n "$expected" ] && [ "$expected" = "$(cat "$work/reverse-sha")" ]
cat "$work/peer-pass"
