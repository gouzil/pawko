# Sourced by isolated official NSH Android probes after the Rust library build.
unzip -p build/nsh-official/extracted/nsh-embed-android/nsh.aar classes.jar > "$out/classes.jar"
[ "$(hash "$out/classes.jar")" = 062a8f5f3a62d3e92074879a1c5a4ff888379e2786a9ba71d1ee61e87b80b1bf ]
JAVA_HOME="$jdk" "$sdk/build-tools/35.0.0/d8" --min-api 24 --output "$out/dex" "$out/classes.jar"
cp "$out/dex/classes.dex" "$out/runtime/android/release/classes.dex"
"$jdk/bin/keytool" -genkeypair -keystore "$out/test.keystore" -storepass android -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 1 -dname 'CN=Isolated NSH AppView' >/dev/null 2>&1
env NSH_RUNTIME="$out/runtime" ANDROID_HOME="$sdk" JAVA_HOME="$jdk" PATH="$jdk/bin:/usr/bin:/bin:/usr/sbin:/sbin" NSH_KEYSTORE_PASSWORD=android /usr/bin/sandbox-exec -p "$sandbox" \
  build/nsh-official/nsh/bin/nsh package "$out/outer" --offline --target android --abi arm64-v8a --id "$app" --name PawkoSplitWindow \
  --keystore "$out/test.keystore" --key-alias androiddebugkey --out "$out/pkg"
p06_resources=
if [ "$app" = com.example.pawkop06voice ]; then
  if [ "${NSH_N07_PROBE:-0}" = launcher ]; then
    # A Launcher shortcut clears its target task. Keep that transient task separate.
    sed -e '/android:name="com.longbridge.nsh.AppActivity"/s/android:noHistory="true"/android:noHistory="false"/' \
      -e '/android:name="android.app.NativeActivity"/s/android:exported="false"/& android:taskAffinity="com.example.pawkop06voice.shortcuts"/' \
      androidTest/p06/AndroidManifest.xml > "$out/manifest.xml"
  else
    cp androidTest/p06/AndroidManifest.xml "$out/manifest.xml"
  fi
  "$sdk/build-tools/35.0.0/aapt2" compile --dir androidTest/p06/res -o "$out/shortcuts.zip"
  p06_resources="$out/shortcuts.zip"
elif [ "$app" = com.example.pawkosplitrustn03a ] || [ "$app" = com.example.pawkosplitrustn03b ]; then
  sed "s/com.example.pawkosplitrustprobe2/$app/; s/Pawko Split Isolated Test/Pawko N03 Isolated/; s/<application /<application android:debuggable=\"true\" android:allowBackup=\"false\" /" androidTest/nsh-rust-appview/AndroidManifest.xml > "$out/manifest.xml"
elif [ "$app" = com.example.pawkom05map ] || [ "$app" = com.example.pawkop08window ] || [ "$app" = com.example.pawkop01catalog ]; then
  sed "s/com.example.pawkosplitrustprobe2/$app/; s/Pawko Split Isolated Test/Pawko P08 Isolated/; s/<application /<application android:debuggable=\"true\" android:allowBackup=\"false\" /" androidTest/nsh-rust-appview/AndroidManifest.xml > "$out/manifest.xml"
else
  sed "s/com.example.pawkosplitrustprobe2/$app/" androidTest/nsh-rust-appview/AndroidManifest.xml > "$out/manifest.xml"
fi
"$sdk/build-tools/35.0.0/aapt2" link -I "$sdk/platforms/android-35/android.jar" --manifest "$out/manifest.xml" -o "$out/unsigned.apk" ${p06_resources:+"$p06_resources"}
python3 - "$out/pkg/PawkoSplitWindow.apk" "$out/unsigned.apk" "$app" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as source, zipfile.ZipFile(sys.argv[2], 'a', compression=zipfile.ZIP_DEFLATED) as target:
    for name in ('classes.dex', 'lib/arm64-v8a/libnsh.so', 'assets/nsh/bundle.nshc', 'assets/nsh/app.json'):
        target.writestr(name, source.read(name))
    if sys.argv[3] in ("com.example.pawkop08window", "com.example.pawkop01catalog"):
        from pathlib import Path
        target.write(Path(sys.argv[2]).parent / "libphone.so", "lib/arm64-v8a/libphone.so")
PY
JAVA_HOME="$jdk" "$sdk/build-tools/35.0.0/apksigner" sign --ks "$out/test.keystore" --ks-pass pass:android --ks-key-alias androiddebugkey --out "$out/test.apk" "$out/unsigned.apk"
JAVA_HOME="$jdk" "$sdk/build-tools/35.0.0/apksigner" verify --verbose "$out/test.apk"
"$sdk/build-tools/35.0.0/aapt2" dump permissions "$out/test.apk" > "$out/permissions"
if rg -q '^uses-permission[^:]*:' "$out/permissions"; then cat "$out/permissions"; exit 1; fi
