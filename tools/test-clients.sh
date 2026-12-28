#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
umask 077
mode=$1
work=$2
out=build/android
manifest=androidTest/AndroidManifest.xml
entry=ClientPeer
set -- androidTest/*.java
if [ "$mode" = field ] || [ "$mode" = phone ]; then
  manifest=field/AndroidManifest.xml
  entry=FieldPeer
  set -- "$@" field/FieldTest.java field/Cover.java
fi
mkdir "$work/classes"
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
bt="$sdk/build-tools/35.0.0"
api="$sdk/platforms/android-35/android.jar"
javac --release 11 -encoding UTF-8 -cp "$api" -d "$work/classes" "$@"
jar --create --file "$work/test.jar" -C "$work/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$work" "$work/test.jar"
"$bt/aapt2" link -I "$api" --manifest "$manifest" -o "$work/base.apk"
(cd "$work" && zip -q -0 base.apk classes.dex)
if [ -d "$work/assets" ]; then (cd "$work" && zip -qr -0 base.apk assets); fi
"$bt/zipalign" -f -p 4 "$work/base.apk" "$work/unsigned.apk"
"$bt/apksigner" sign --ks "$out/test.jks" --ks-pass "file:$out/test.pass" --out "$work/test.apk" "$work/unsigned.apk"

[ "$mode" != direct ] && [ "$mode" != phone ] || exit 0
set --
if [ "$mode" = field ]; then set -- field/FieldPeer.java field/LiveSpeech.java; fi
# Only the private copy gains a test entry point. The shipped jar and runtime stay unchanged.
ditto build/mac/Pawko.app "$work/Pawko.app"
app="$work/Pawko.app/Contents/app"
mkdir "$work/mac-classes"
javac --release 11 -encoding UTF-8 -cp "$app/Pawko.jar" -d "$work/mac-classes" \
  relay/Relay.java test/Regression.java test/MacUiTest.java test/ClientPeer.java "$@"
jar --create --file "$app/test.jar" -C "$work/mac-classes" .
sed -i '' 's|app.mainclass=pawko.Pawko|app.classpath=$APPDIR/test.jar\
app.mainclass=pawko.'"$entry"'|' "$app/Pawko.cfg"
codesign --force --sign - "$work/Pawko.app"
codesign --verify --deep --strict "$work/Pawko.app"
cmp build/mac/Pawko.app/Contents/app/Pawko.jar "$app/Pawko.jar"
