#!/bin/sh
set -eu
dest=${PAWKO_MAC_DEST:-build/mac}
identifier=${PAWKO_MAC_IDENTIFIER:-local.pawko.travel}
mkdir -p "$dest/input" "$dest/classes"
javac --release 11 -encoding UTF-8 -d "$dest/classes" core/*.java mac/*.java
jar --create --file "$dest/input/Pawko.jar" --main-class pawko.Pawko -C "$dest/classes" . -C build/resources .
# Stage a complete image before replacing our own previous build.
stage=$(mktemp -d "$dest/stage.XXXXXX")
set -- --type app-image --name Pawko --app-version 3 --mac-package-identifier "$identifier" \
  --dest "$stage" --input "$dest/input" --main-jar Pawko.jar --main-class pawko.Pawko \
  --add-modules java.desktop,java.net.http,jdk.crypto.ec,java.logging --java-options "-Dfile.encoding=UTF-8"
if [ -n "${PAWKO_MAC_DATA_HOME:-}" ]; then set -- "$@" --java-options "-Dpawko.data.home=$PAWKO_MAC_DATA_HOME"; fi
if [ "${PAWKO_MAC_DISABLE_MODEL:-}" = 1 ]; then set -- "$@" --java-options "-Dpawko.model.port=0"; fi
jpackage "$@"
app="$stage/Pawko.app"
plutil -replace CFBundleShortVersionString -string '0.3.0' "$app/Contents/Info.plist"
plutil -replace NSMicrophoneUsageDescription -string '仅在主动开启语音会话后供本机语音识别。' "$app/Contents/Info.plist"
plutil -replace NSLocalNetworkUsageDescription -string '与本人明确配对的 Android 设备加密直连。' "$app/Contents/Info.plist"
swiftc -target "$(uname -m)-apple-macosx15.2" -swift-version 5 -O -parse-as-library mac/WindowGrant.swift -o "$app/Contents/MacOS/PawkoWindow"
codesign --force --sign - "$app/Contents/MacOS/PawkoWindow"
cp build/PawkoAlbumGate "$app/Contents/MacOS/PawkoAlbumGate"
codesign --force --sign - "$app/Contents/MacOS/PawkoAlbumGate"
cp build/PawkoMain "$app/Contents/MacOS/PawkoMain"
codesign --force --sign - "$app/Contents/MacOS/PawkoMain"
cp build/PawkoCompanion "$app/Contents/MacOS/PawkoCompanion"
codesign --force --sign - "$app/Contents/MacOS/PawkoCompanion"
cp build/PawkoSpeech "$app/Contents/MacOS/PawkoSpeech"
codesign --force --sign - "$app/Contents/MacOS/PawkoSpeech"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
if [ -d "$dest/Pawko.app" ]; then mv "$dest/Pawko.app" "$stage/previous.app"; fi
mv "$app" "$dest/Pawko.app"
if [ -d "$stage/previous.app" ]; then rm -rf "$stage/previous.app"; fi
rmdir "$stage"
du -sh "$dest/Pawko.app"
