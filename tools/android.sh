#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
umask 077
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
bt="$sdk/build-tools/35.0.0"
api="$sdk/platforms/android-35/android.jar"
out=build/android
mkdir -p "$out/classes" "$out/dex"
javac --release 11 -encoding UTF-8 -cp "$api" -d "$out/classes" core/*.java android/*.java
jar --create --file "$out/app.jar" -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/app.jar"
"$bt/aapt2" link -I "$api" --manifest android/AndroidManifest.xml -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes.dex)
(cd build/resources && zip -qr -0 ../android/resources.apk travel)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
if [ ! -e "$out/test.jks" ]; then
  openssl rand -hex 24 > "$out/test.pass"
  keytool -genkeypair -keystore "$out/test.jks" -storepass:file "$out/test.pass" -alias pawko \
    -dname "CN=Pawko local testing" -keyalg RSA -keysize 3072 -validity 3650
fi
"$bt/apksigner" sign --ks "$out/test.jks" --ks-pass "file:$out/test.pass" --out "$out/Pawko.apk" "$out/aligned.apk"
"$bt/apksigner" verify --verbose "$out/Pawko.apk"
"$bt/aapt" dump badging "$out/Pawko.apk" | head -n 5
