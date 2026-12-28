#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_AAR:?official v0.11.1 release nsh.aar required}"
: "${NSH_SPLIT:?directory with independently verified split packages required}"
: "${NSH_SERIAL:?isolated emulator serial required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(shasum -a 256 "$NSH_AAR" | cut -d ' ' -f1)" = 627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6 ]
[ "$(shasum -a 256 "$NSH_SPLIT/2.nshpkg" | cut -d ' ' -f1)" = 909a9c3d635d6955c7f3c29b5e45867af564bb5d6a1a3c8c410fc7b387b995b7 ]
[ "$(shasum -a 256 "$NSH_SPLIT/root.pub" | cut -d ' ' -f1)" = 8c1aeba473be9135e4a5e1ee9a3aea4cdd8ee7da862c4b3087a5f377ebcd40f1 ]
if adb -s "$NSH_SERIAL" shell pm path local.pawko.nshsplit | grep -q '^package:'; then
  echo 'test package already present; refusing to replace or clear trust state' >&2; exit 1
fi
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"};bt="$sdk/build-tools/35.0.0";api="$sdk/platforms/android-35/android.jar";out=build/nsh-offline-import
mkdir -p "$out/classes" "$out/dex" "$out/lib/arm64-v8a"
unzip -p "$NSH_AAR" classes.jar > "$out/nsh.jar"
unzip -p "$NSH_AAR" jni/arm64-v8a/libnsh.so > "$out/lib/arm64-v8a/libnsh.so"
javac --release 11 -encoding UTF-8 -cp "$api:$out/nsh.jar" -d "$out/classes" androidTest/nshsplit/SplitProbe.java androidTest/nshsplit/SplitActivity.java androidTest/nshoffline/OfflineProbe.java
jar --create --file "$out/probe.jar" -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/probe.jar" "$out/nsh.jar"
"$bt/aapt2" link -I "$api" --manifest androidTest/nshoffline/AndroidManifest.xml -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes*.dex)
(cd "$out" && zip -q -0 -r resources.apk lib/arm64-v8a)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
if [ ! -e "$out/test.jks" ]; then
  openssl rand -hex 24 > "$out/test.pass"
  keytool -genkeypair -keystore "$out/test.jks" -storepass:file "$out/test.pass" -alias test -dname 'CN=Local NSH offline import test' -keyalg RSA -keysize 2048 -validity 1 >/dev/null 2>&1
fi
"$bt/apksigner" sign --ks "$out/test.jks" --ks-pass "file:$out/test.pass" --out "$out/offline.apk" "$out/aligned.apk"
if unzip -l "$out/offline.apk" | grep -q '\.nshpkg'; then echo 'unexpected preloaded package' >&2; exit 1; fi
"$bt/aapt" dump permissions "$out/offline.apk"
adb -s "$NSH_SERIAL" install "$out/offline.apk" >/dev/null
root=$(base64 < "$NSH_SPLIT/root.pub" | tr -d '\r\n')
package=$(base64 < "$NSH_SPLIT/2.nshpkg" | tr -d '\r\n')
adb -s "$NSH_SERIAL" shell am instrument -w -e stage import -e root "$root" -e package "$package" local.pawko.nshsplit/pawko.nshsplit.OfflineProbe | tee "$out/import.txt"
grep -q OFFLINE_IMPORT_PASS "$out/import.txt"
adb -s "$NSH_SERIAL" shell am force-stop local.pawko.nshsplit
# Only the public trust root is provided on restart; the module must come from private storage.
adb -s "$NSH_SERIAL" shell am instrument -w -e stage reopen -e root "$root" local.pawko.nshsplit/pawko.nshsplit.OfflineProbe | tee "$out/reopen.txt"
grep -q OFFLINE_REOPEN_PASS "$out/reopen.txt"
adb -s "$NSH_SERIAL" shell am force-stop local.pawko.nshsplit
adb -s "$NSH_SERIAL" shell am instrument -w -e stage reopen -e root "$root" local.pawko.nshsplit/pawko.nshsplit.OfflineProbe | tee "$out/reopen-again.txt"
grep -q OFFLINE_REOPEN_PASS "$out/reopen-again.txt"
