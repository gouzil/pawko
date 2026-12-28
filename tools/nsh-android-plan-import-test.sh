#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_AAR:?official v0.11.1 release nsh.aar required}"
: "${NSH_PLAN:?independently verified plan package directory required}"
: "${NSH_SERIAL:?isolated emulator serial required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(shasum -a 256 "$NSH_AAR" | cut -d ' ' -f1)" = 627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6 ]
[ "$(shasum -a 256 "$NSH_PLAN/plan-1.nshpkg" | cut -d ' ' -f1)" = 21b608f77f8434a511cda509d2815876078776ce5679022f643ce0defacce0f8 ]
[ "$(shasum -a 256 "$NSH_PLAN/plan-2.nshpkg" | cut -d ' ' -f1)" = e6420463386c408a8499fd741bb95068ff28999922a5036f09e67b94a89f8156 ]
[ "$(shasum -a 256 "$NSH_PLAN/root.pub" | cut -d ' ' -f1)" = dd6b39dd003018dd27c8cc3316f1a3505ecbbe770e5425f8bf42b0f83bf09aca ]
if adb -s "$NSH_SERIAL" shell pm path local.pawko.nshplan2 | grep -q '^package:'; then
  echo 'test package already present; refusing to replace or clear trust state' >&2; exit 1
fi
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"};bt="$sdk/build-tools/35.0.0";api="$sdk/platforms/android-35/android.jar";out=build/nsh-plan-import
mkdir -p "$out/classes" "$out/dex" "$out/lib/arm64-v8a"
unzip -p "$NSH_AAR" classes.jar > "$out/nsh.jar"
unzip -p "$NSH_AAR" jni/arm64-v8a/libnsh.so > "$out/lib/arm64-v8a/libnsh.so"
javac --release 11 -encoding UTF-8 -cp "$api:$out/nsh.jar" -d "$out/classes" androidTest/nshplan/*.java
jar --create --file "$out/probe.jar" -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/probe.jar" "$out/nsh.jar"
"$bt/aapt2" link -I "$api" --manifest androidTest/nshplan/AndroidManifest.xml -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes*.dex)
(cd "$out" && zip -q -0 -r resources.apk lib/arm64-v8a)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
if [ ! -e "$out/test.jks" ]; then
  openssl rand -hex 24 > "$out/test.pass"
  keytool -genkeypair -keystore "$out/test.jks" -storepass:file "$out/test.pass" -alias test -dname 'CN=Local NSH plan test' -keyalg RSA -keysize 2048 -validity 1 >/dev/null 2>&1
fi
"$bt/apksigner" sign --ks "$out/test.jks" --ks-pass "file:$out/test.pass" --out "$out/plan.apk" "$out/aligned.apk"
if unzip -l "$out/plan.apk" | grep -q '\.nshpkg'; then echo 'unexpected preloaded package' >&2; exit 1; fi
"$bt/aapt" dump permissions "$out/plan.apk"
adb -s "$NSH_SERIAL" install "$out/plan.apk" >/dev/null
root=$(base64 < "$NSH_PLAN/root.pub" | tr -d '\r\n')
first=$(base64 < "$NSH_PLAN/plan-1.nshpkg" | tr -d '\r\n')
second=$(base64 < "$NSH_PLAN/plan-2.nshpkg" | tr -d '\r\n')
adb -s "$NSH_SERIAL" shell am instrument -w -e stage import -e root "$root" -e first "$first" -e second "$second" local.pawko.nshplan2/pawko.nshplan.PlanProbe | tee "$out/import.txt"
grep -q PLAN_IMPORT_PASS "$out/import.txt"
adb -s "$NSH_SERIAL" shell am force-stop local.pawko.nshplan2
# Restart receives no package or root bytes; both must come from private storage.
adb -s "$NSH_SERIAL" shell am instrument -w -e stage reopen local.pawko.nshplan2/pawko.nshplan.PlanProbe | tee "$out/reopen.txt"
grep -q PLAN_REOPEN_PASS "$out/reopen.txt"
