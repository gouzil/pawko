#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_SERIAL:?isolated emulator}" "${NSH_AAR:?official AAR}" "${SIGNED_DIR:?isolated signed fixtures}" "${FIXTURE:?original or candidate}"
case "$FIXTURE" in
 original) h1=4ba0e64c1625cc6c587ee264ac82b85705a0e8348ef826608f0a250e5ec5c358; h2=9968b257f98b9bfe0ca8617cdeeca3fbde4aaed465ad432767fe818cfc4f8be5; root_hash=abd0d42bb65009b35929f5fea98aca18c17725914005a6a74bd2f79dc625f16f; package=local.pawko.nshsignedoriginal ;;
 field) h1=d94e4643c56a7775db7fc9f77aef183fe7294da413b58150249d488ee3c5e81b; h2=18970b71a8cf1946dc7e84cce5e4f31bb31b767ff84029ed82ba032e53275841; root_hash=b66495f5cc7276cde988f32a029d3cf181b73581eda6962737d4b37673eca2e8; package=local.pawko.nshsignedfield ;;
 candidate) h1=e0defa33fa04a6d97e1e6f404a58f71d69053e83f0891e3c4a924ddc3f15b49b; h2=f807ec6f3316821f4401d5f0fbfffc1629b002696c1bdeb2ddd07ba709436627; root_hash=7d8d6e8ef1ff64d30b5281789712a12c9c8c6938bc2d8bee8310ad2515813b93; package=local.pawko.nshsignedcandidate ;;
 *) exit 1;; esac
case "${TEST_RUN:-}" in ''|*[!0-9]*) [ -z "${TEST_RUN:-}" ] || exit 1;; *) package="$package.run$TEST_RUN";; esac
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(shasum -a 256 "$NSH_AAR" | cut -d ' ' -f1)" = 627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6 ]
[ "$(shasum -a 256 "$SIGNED_DIR/plan-1.nshpkg" | cut -d ' ' -f1)" = "$h1" ]
[ "$(shasum -a 256 "$SIGNED_DIR/plan-2.nshpkg" | cut -d ' ' -f1)" = "$h2" ]
[ "$(shasum -a 256 "$SIGNED_DIR/root.pub" | cut -d ' ' -f1)" = "$root_hash" ]
if adb -s "$NSH_SERIAL" shell pm path "$package" | grep -q '^package:'; then echo 'test install exists' >&2; exit 1; fi
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"};bt="$sdk/build-tools/35.0.0";api="$sdk/platforms/android-35/android.jar";ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64";out="build/nshsignedservice-$FIXTURE${TEST_RUN:+-run$TEST_RUN}"
mkdir -p "$out/classes" "$out/dex" "$out/lib/arm64-v8a" build/personal-2ce22d9
git archive 2ce22d996ff18cba3c61e5b3b1cb0c40840c1153 personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C build/personal-2ce22d9
CARGO_HOME="$PWD/build/personal-48b4d50-cargo" CARGO_TARGET_DIR="$PWD/build/nshservice-target" CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar" CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0 /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo build --offline --locked --manifest-path androidTest/nshservice/rust/Cargo.toml --target aarch64-linux-android
"$ndk/bin/aarch64-linux-android30-clang" -shared androidTest/nshservice/bridge.c build/nshservice-target/aarch64-linux-android/debug/libpawko_android_personal_service_probe.a -llog -ldl -lm -lz -o "$out/lib/arm64-v8a/libpawko_personal_service_probe.so"
unzip -p "$NSH_AAR" classes.jar > "$out/nsh.jar"
unzip -p "$NSH_AAR" jni/arm64-v8a/libnsh.so > "$out/lib/arm64-v8a/libnsh.so"
javac --release 11 -encoding UTF-8 -cp "$api:$out/nsh.jar" -d "$out/classes" androidTest/nshservice/java/pawko/nshservice/*.java
jar --create --file "$out/probe.jar" -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/probe.jar" "$out/nsh.jar"
python3 - "$out/AndroidManifest.xml" "$package" <<'PYCODE'
import pathlib,sys
s=pathlib.Path('androidTest/nshservice/SignedManifest.xml').read_text()
pathlib.Path(sys.argv[1]).write_text(s.replace('local.pawko.nshsignedservice',sys.argv[2]))
PYCODE
"$bt/aapt2" link -I "$api" --manifest "$out/AndroidManifest.xml" -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes*.dex)
(cd "$out" && zip -q -0 -r resources.apk lib/arm64-v8a)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
"$bt/apksigner" sign --ks build/nsh-host/test.jks --ks-pass file:build/nsh-host/test.pass --out "$out/probe.apk" "$out/aligned.apk"
adb -s "$NSH_SERIAL" install "$out/probe.apk" >/dev/null
root=$(base64 < "$SIGNED_DIR/root.pub" | tr -d '\r\n');first=$(base64 < "$SIGNED_DIR/plan-1.nshpkg" | tr -d '\r\n');second=$(base64 < "$SIGNED_DIR/plan-2.nshpkg" | tr -d '\r\n')
adb -s "$NSH_SERIAL" shell am instrument -w -e stage import -e fixture "$FIXTURE" -e root "$root" -e first "$first" -e second "$second" "$package/pawko.nshservice.SignedPlanProbe" | tee "$out/import.txt"
grep -q SIGNED_PLAN_IMPORT_PASS "$out/import.txt"
adb -s "$NSH_SERIAL" shell am force-stop "$package"
adb -s "$NSH_SERIAL" shell am instrument -w -e stage reopen -e fixture "$FIXTURE" "$package/pawko.nshservice.SignedPlanProbe" | tee "$out/reopen.txt"
grep -q SIGNED_PLAN_REOPEN_PASS "$out/reopen.txt"
