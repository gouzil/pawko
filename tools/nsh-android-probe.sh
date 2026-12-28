#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
# Run only on the explicitly selected isolated emulator. The AAR is an external, checksum-verified input.
: "${NSH_AAR:?set NSH_AAR to the official v0.11.1 release nsh.aar}"
: "${NSH_CLI:?set NSH_CLI to the official v0.11.1 CLI}"
: "${NSH_FIXTURE:?set NSH_FIXTURE to the local signed test fixture directory}"
: "${NSH_SERIAL:?set NSH_SERIAL to the isolated emulator serial}"
case "$NSH_SERIAL" in emulator-*) ;; *) echo 'Refusing non-emulator device' >&2; exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n 1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n 1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(shasum -a 256 "$NSH_FIXTURE/sample.nshpkg" | cut -d ' ' -f1)" = 0c469e2022f08cfea37e0b15a29f616e1a32bb33b40d80a5df9ac76fb5e9d39b ]
[ "$(shasum -a 256 "$NSH_FIXTURE/root.pub" | cut -d ' ' -f1)" = b0a37baa0dc0edbb341a7e185a9b058dfa5d418d793b1b407c1c531c59bb1f7d ]
[ "$(shasum -a 256 "$NSH_AAR" | cut -d ' ' -f1)" = 627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6 ]
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
bt="$sdk/build-tools/35.0.0"
api="$sdk/platforms/android-35/android.jar"
out=build/nsh-probe
mkdir -p "$out/classes" "$out/dex" "$out/lib/arm64-v8a" build/shared-82c7150 build/shared-fb44f49
git archive 82c71507b829c9f6c930b4868e336f9ac48cc33f shared/album shared/album-ui core/AlbumGuard.java | tar -x -C build/shared-82c7150
git archive fb44f497e5a13c0626d8c83c43efd4c7d91b8556 shared/task-ui | tar -x -C build/shared-fb44f49
[ "$("$NSH_CLI" --version)" = 'nsh 0.11.1 (9b9260c)' ]
"$NSH_CLI" build --offline build/shared-82c7150/shared/album-ui/App.tsx --release --out "$PWD/$out/assets/album"
ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
CARGO_TARGET_DIR="$PWD/build/nsh-bridge-target" CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" \
  RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0 /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo build --offline --locked --manifest-path android/nsh-bridge/Cargo.toml --target aarch64-linux-android
"$ndk/bin/aarch64-linux-android30-clang" -shared android/nsh-bridge/bridge.c \
  build/nsh-bridge-target/aarch64-linux-android/debug/libpawko_android_album_bridge.a \
  -llog -ldl -lm -o "$out/lib/arm64-v8a/libpawko_album_bridge.so"
unzip -p "$NSH_AAR" classes.jar > "$out/nsh.jar"
unzip -p "$NSH_AAR" jni/arm64-v8a/libnsh.so > "$out/lib/arm64-v8a/libnsh.so"
javac --release 11 -encoding UTF-8 -cp "$api:$out/nsh.jar" -d "$out/classes" androidTest/nsh/Probe.java androidTest/nsh/ProbeActivity.java androidTest/nsh/BridgeProbe.java android/nsh-bridge/NshAlbumBridge.java android/nsh-bridge/AlbumGuardImpl.java core/Row.java build/shared-82c7150/core/AlbumGuard.java
jar --create --file "$out/probe.jar" -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/probe.jar" "$out/nsh.jar"
"$bt/aapt2" link -I "$api" --manifest androidTest/nsh/AndroidManifest.xml -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes*.dex)
mkdir -p "$out/assets"
cp "$NSH_FIXTURE/sample.nshpkg" "$NSH_FIXTURE/root.pub" "$out/assets/"
(cd "$out" && zip -q -0 -r resources.apk lib/arm64-v8a/libnsh.so lib/arm64-v8a/libpawko_album_bridge.so assets/sample.nshpkg assets/root.pub assets/album)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
if [ ! -e "$out/test.jks" ]; then
  openssl rand -hex 24 > "$out/test.pass"
  keytool -genkeypair -keystore "$out/test.jks" -storepass:file "$out/test.pass" -alias test -dname 'CN=Local NSH probe' -keyalg RSA -keysize 2048 -validity 1 >/dev/null 2>&1
fi
"$bt/apksigner" sign --ks "$out/test.jks" --ks-pass "file:$out/test.pass" --out "$out/probe.apk" "$out/aligned.apk"
adb -s "$NSH_SERIAL" install -r "$out/probe.apk" >/dev/null
trap 'adb -s "$NSH_SERIAL" uninstall local.pawko.nshprobe >/dev/null 2>&1 || true' EXIT
adb -s "$NSH_SERIAL" shell am instrument -w local.pawko.nshprobe/pawko.nshprobe.Probe | tee "$out/result.txt"
grep -q NSH_PROBE_PASS "$out/result.txt"
