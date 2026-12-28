#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
if adb -s "$NSH_SERIAL" shell pm path local.pawko.nshservice | grep -q '^package:'; then echo 'test installation already exists' >&2; exit 1; fi
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}; bt="$sdk/build-tools/35.0.0"; api="$sdk/platforms/android-35/android.jar"; ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"; out=build/nshservice
mkdir -p build/personal-2ce22d9 "$out/classes" "$out/dex" "$out/lib/arm64-v8a"
git archive 2ce22d996ff18cba3c61e5b3b1cb0c40840c1153 personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C build/personal-2ce22d9
CARGO_HOME="$PWD/build/personal-48b4d50-cargo" CARGO_TARGET_DIR="$PWD/build/nshservice-target" CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar" CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0 /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo build --offline --locked --manifest-path androidTest/nshservice/rust/Cargo.toml --target aarch64-linux-android
"$ndk/bin/aarch64-linux-android30-clang" -shared androidTest/nshservice/bridge.c build/nshservice-target/aarch64-linux-android/debug/libpawko_android_personal_service_probe.a -llog -ldl -lm -lz -o "$out/lib/arm64-v8a/libpawko_personal_service_probe.so"
javac --release 11 -encoding UTF-8 -cp "$api" -d "$out/classes" androidTest/nshservice/java/pawko/nshservice/ServiceProbe.java androidTest/nshservice/java/pawko/nshservice/PeerService.java
jar --create --file "$out/probe.jar" -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/probe.jar"
"$bt/aapt2" link -I "$api" --manifest androidTest/nshservice/AndroidManifest.xml -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes*.dex)
(cd "$out" && zip -q -0 -r resources.apk lib/arm64-v8a)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
"$bt/apksigner" sign --ks build/nsh-host/test.jks --ks-pass file:build/nsh-host/test.pass --out "$out/probe.apk" "$out/aligned.apk"
adb -s "$NSH_SERIAL" install "$out/probe.apk" >/dev/null
trap 'adb -s "$NSH_SERIAL" uninstall local.pawko.nshservice >/dev/null 2>&1 || true' EXIT
adb -s "$NSH_SERIAL" shell am instrument -w -e stage initial local.pawko.nshservice/pawko.nshservice.ServiceProbe | tee "$out/result.txt"
grep -q EXCLUSIVE_JNI_PASS "$out/result.txt"
adb -s "$NSH_SERIAL" shell am force-stop local.pawko.nshservice
adb -s "$NSH_SERIAL" shell am instrument -w -e stage reopen local.pawko.nshservice/pawko.nshservice.ServiceProbe | tee "$out/restart.txt"
grep -q EXCLUSIVE_JNI_RESTART_PASS "$out/restart.txt"
