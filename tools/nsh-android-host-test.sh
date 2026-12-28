#!/bin/sh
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
mkdir -p "$out/classes" "$out/dex" "$out/lib/arm64-v8a" "$out/assets" build/shared-c41c279
git archive c41c279e70feec3f16222474fd75d0516c43be10 core shared/album shared/album-ui | tar -x -C build/shared-c41c279
"$NSH_CLI" build --offline build/shared-c41c279/shared/album-ui/App.tsx --release --out "$PWD/$out/assets/album"
CARGO_TARGET_DIR="$PWD/build/nsh-bridge-target" CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" cargo build --offline --locked --manifest-path android/nsh-bridge/Cargo.toml --target aarch64-linux-android
"$ndk/bin/aarch64-linux-android30-clang" -shared android/nsh-bridge/bridge.c build/nsh-bridge-target/aarch64-linux-android/debug/libpawko_android_album_bridge.a -llog -ldl -lm -o "$out/lib/arm64-v8a/libpawko_album_bridge.so"
unzip -p "$NSH_AAR" classes.jar > "$out/nsh.jar"
unzip -p "$NSH_AAR" jni/arm64-v8a/libnsh.so > "$out/lib/arm64-v8a/libnsh.so"
javac --release 11 -encoding UTF-8 -cp "$api:$out/nsh.jar" -d "$out/classes" build/shared-c41c279/core/*.java android/*.java android/nsh-bridge/*.java androidTest/nshhost/HostProbe.java
jar --create --file "$out/app.jar" -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/app.jar" "$out/nsh.jar"
python3 - "$out/AndroidManifest.xml" <<'PY'
import pathlib,sys
s=pathlib.Path('android/AndroidManifest.xml').read_text().replace('local.pawko.travel','local.pawko.nshhost').replace('</manifest>','<instrumentation android:name="pawko.HostProbe" android:targetPackage="local.pawko.nshhost"/></manifest>')
pathlib.Path(sys.argv[1]).write_text(s)
PY
"$bt/aapt2" link -I "$api" --manifest "$out/AndroidManifest.xml" -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes*.dex)
(cd "$out" && zip -q -0 -r resources.apk lib/arm64-v8a assets/album)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
if [ ! -e "$out/test.jks" ]; then
  openssl rand -hex 24 > "$out/test.pass"
  keytool -genkeypair -keystore "$out/test.jks" -storepass:file "$out/test.pass" -alias test -dname 'CN=Local NSH host test' -keyalg RSA -keysize 2048 -validity 1 >/dev/null 2>&1
fi
"$bt/apksigner" sign --ks "$out/test.jks" --ks-pass "file:$out/test.pass" --out "$out/host.apk" "$out/aligned.apk"
adb -s "$NSH_SERIAL" install -r "$out/host.apk" >/dev/null
trap 'adb -s "$NSH_SERIAL" uninstall local.pawko.nshhost >/dev/null 2>&1 || true' EXIT
adb -s "$NSH_SERIAL" shell am instrument -w local.pawko.nshhost/pawko.HostProbe | tee "$out/result.txt"
grep -q ANDROID_HOST_ALBUM_PASS "$out/result.txt"
