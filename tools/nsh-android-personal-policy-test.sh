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
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"};bt="$sdk/build-tools/35.0.0";api="$sdk/platforms/android-35/android.jar"
ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64";out=build/nsh-personal-policy
mkdir -p "$out/classes" "$out/dex" "$out/lib/arm64-v8a" "$out/assets" build/shared-cebf314
git archive cebf314a29a046bc3defa9d77bed46cb78db90ba shared/album | tar -x -C build/shared-cebf314
"$NSH_CLI" build --offline androidTest/nshpersonal/App.tsx --release --out "$PWD/$out/assets/personal"
CARGO_TARGET_DIR="$PWD/build/nsh-personal-target" CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" \
  RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0 \
  "$HOME/.cargo/bin/cargo" build --offline --locked --manifest-path androidTest/nshpersonal/rust/Cargo.toml --target aarch64-linux-android
"$ndk/bin/aarch64-linux-android30-clang" -shared androidTest/nshpersonal/bridge.c build/nsh-personal-target/aarch64-linux-android/debug/libpawko_personal_policy_probe.a -llog -ldl -lm -o "$out/lib/arm64-v8a/libpawko_personal_probe.so"
unzip -p "$NSH_AAR" classes.jar > "$out/nsh.jar"
unzip -p "$NSH_AAR" jni/arm64-v8a/libnsh.so > "$out/lib/arm64-v8a/libnsh.so"
javac --release 11 -encoding UTF-8 -cp "$api:$out/nsh.jar" -d "$out/classes" androidTest/nshpersonal/*.java
jar --create --file "$out/probe.jar" -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/probe.jar" "$out/nsh.jar"
"$bt/aapt2" link -I "$api" --manifest androidTest/nshpersonal/AndroidManifest.xml -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes*.dex)
(cd "$out" && zip -q -0 -r resources.apk lib/arm64-v8a assets/personal)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
if [ ! -e "$out/test.jks" ]; then
  openssl rand -hex 24 > "$out/test.pass"
  keytool -genkeypair -keystore "$out/test.jks" -storepass:file "$out/test.pass" -alias test -dname 'CN=Local NSH personal policy test' -keyalg RSA -keysize 2048 -validity 1 >/dev/null 2>&1
fi
"$bt/apksigner" sign --ks "$out/test.jks" --ks-pass "file:$out/test.pass" --out "$out/probe.apk" "$out/aligned.apk"
adb -s "$NSH_SERIAL" install -r "$out/probe.apk" >/dev/null
trap 'adb -s "$NSH_SERIAL" uninstall local.pawko.nshpersonal >/dev/null 2>&1 || true' EXIT
adb -s "$NSH_SERIAL" shell am instrument -w local.pawko.nshpersonal/pawko.nshpersonal.PersonalProbe | tee "$out/result.txt"
grep -q PERSONAL_POLICY_PASS "$out/result.txt"
