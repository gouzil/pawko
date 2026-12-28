#!/bin/sh
printf "%s\n" "Legacy Java-dependent entry disabled during native migration" >&2
exit 1
set -eu
dest=${PAWKO_MAC_DEST:-build/mac}
identifier=${PAWKO_MAC_IDENTIFIER:-local.pawko.travel}
mkdir -p "$dest"
stage=$(mktemp -d "$dest/stage.XXXXXX")
mkdir -p "$stage/input" "$stage/classes"
main_class=pawko.Pawko
if [ "${PAWKO_MAC_TEST_MODE:-}" = 1 ]; then
  case "${PAWKO_MAC_TEST_MAIN:-desktop}" in
    desktop) main_class=pawko.DesktopNativeTest ;;
    desktop-fault) main_class=pawko.DesktopFaultTest ;;
    login) main_class=pawko.PackagedLoginTest ;;
    cross) main_class=pawko.CooperativeMacTest ;;
    *) echo 'Unknown isolated test main' >&2; exit 1 ;;
  esac
  javac --release 11 -encoding UTF-8 -d "$stage/classes" core/*.java mac/*.java relay/*.java test/*.java
else
  javac --release 11 -encoding UTF-8 -d "$stage/classes" core/*.java mac/*.java
fi
jar --create --file "$stage/input/Pawko.jar" --main-class "$main_class" -C "$stage/classes" .
if [ "${PAWKO_MAC_TEST_MODE:-}" = 1 ]; then jar --update --file "$stage/input/Pawko.jar" -C build/resources .; fi
# Stage a complete image before replacing our own previous build.
set -- --type app-image --name Pawko --app-version 3 --mac-package-identifier "$identifier" \
  --dest "$stage" --input "$stage/input" --main-jar Pawko.jar --main-class "$main_class" \
  --add-modules java.desktop,java.net.http,jdk.crypto.ec,java.logging --java-options "-Dfile.encoding=UTF-8"
if [ -n "${PAWKO_MAC_DATA_HOME:-}" ]; then set -- "$@" --java-options "-Dpawko.data.home=$PAWKO_MAC_DATA_HOME"; fi
if [ "${PAWKO_MAC_DISABLE_MODEL:-}" = 1 ]; then set -- "$@" --java-options "-Dpawko.model.port=0"; fi
if [ "${PAWKO_MAC_TEST_MODE:-}" = 1 ]; then set -- "$@" --java-options "-Dpawko.testing=true"; fi
jpackage "$@"
app="$stage/Pawko.app"
plutil -replace CFBundleShortVersionString -string '0.3.0' "$app/Contents/Info.plist"
plutil -replace NSMicrophoneUsageDescription -string '仅在主动开启语音会话后供本机语音识别。' "$app/Contents/Info.plist"
plutil -replace NSLocalNetworkUsageDescription -string '与本人明确配对的 Android 设备加密直连。' "$app/Contents/Info.plist"
swiftc -target "$(uname -m)-apple-macosx15.2" -swift-version 5 -O -parse-as-library mac/WindowGrant.swift -o "$app/Contents/MacOS/PawkoWindow"
codesign --force --sign - "$app/Contents/MacOS/PawkoWindow"
cp build/PawkoAlbumGate "$app/Contents/MacOS/PawkoAlbumGate"
codesign --force --sign - "$app/Contents/MacOS/PawkoAlbumGate"
cp build/PawkoPolicy "$app/Contents/MacOS/PawkoPolicy"
codesign --force --sign - "$app/Contents/MacOS/PawkoPolicy"
if [ "${PAWKO_MAC_TEST_MODE:-}" = 1 ]; then
  cp "${PAWKO_MAC_MAIN_BINARY:?}" "$app/Contents/MacOS/PawkoMain"
else
  cp build/PawkoMain "$app/Contents/MacOS/PawkoMain"
fi
codesign --force --sign - "$app/Contents/MacOS/PawkoMain"
if [ "${PAWKO_MAC_TEST_MODE:-}" = 1 ]; then
  cp "${PAWKO_MAC_COMPANION_BINARY:?}" "$app/Contents/MacOS/PawkoCompanion"
else
  cp build/PawkoCompanion "$app/Contents/MacOS/PawkoCompanion"
fi
codesign --force --sign - "$app/Contents/MacOS/PawkoCompanion"
cp build/PawkoSpeech "$app/Contents/MacOS/PawkoSpeech"
codesign --force --sign - "$app/Contents/MacOS/PawkoSpeech"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
if [ -d "$dest/Pawko.app" ]; then mv "$dest/Pawko.app" "$stage/previous.app"; fi
mv "$app" "$dest/Pawko.app"
if [ -d "$stage/previous.app" ]; then rm -rf "$stage/previous.app"; fi
rm -rf "$stage/classes" "$stage/input"
rmdir "$stage"
du -sh "$dest/Pawko.app"
