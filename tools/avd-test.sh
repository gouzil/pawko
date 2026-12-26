#!/bin/sh
set -eu
umask 077
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
bt="$sdk/build-tools/35.0.0"
api="$sdk/platforms/android-35/android.jar"
avd() { adb -s emulator-5596 "$@"; }
avd emu avd name | tr -d '\r' | grep -qx Pawko_local_test
avd emu avd path | tr -d '\r' | grep -Fqx "$PWD/build/avd/Pawko_local_test.avd"
work=$(mktemp -d "$PWD/build/peer.XXXXXX")
out=build/android
mkdir "$work/classes"
mode=${1:-direct}
peer= direct= tls= installed=
cleanup() {
  if [ -n "$peer" ]; then kill "$peer" 2>/dev/null || :; fi
  if [ -n "$direct" ]; then avd reverse --remove tcp:42615 >/dev/null || :; fi
  if [ -n "$tls" ]; then avd reverse --remove tcp:42617 >/dev/null || :; fi
  if [ -n "$installed" ]; then avd uninstall local.pawko.verify >/dev/null || :; fi
  rm -f "$work/assets/test.token" "$work/tls.p12" "$work/trust.p12" "$work/invite" \
    "$work/base.apk" "$work/unsigned.apk" "$work/test.apk"
  if [ "$mode" = speech ]; then rm -f "$work/assets/"*.raw; fi
  if [ -d "$work/Pawko.app" ]; then rm -rf "$work/Pawko.app"; fi
}
trap cleanup EXIT
avd shell 'ls /sdcard/Download/Pawko/Pawko-*.html 2>/dev/null || true' > "$work/before"
if [ "$mode" != direct ]; then
  mkdir "$work/assets"
  if [ "$mode" = speech ]; then
    for n in 0 1 2 3 4 5 6 7 8; do cp "$2/$n.raw" "$work/assets/$n.raw"; done
  fi
  PAWKO_STORE_PASSWORD=$(openssl rand -hex 18)
  PAWKO_RELAY_TOKEN=$(openssl rand -hex 24)
  export PAWKO_STORE_PASSWORD PAWKO_RELAY_TOKEN
  printf '%s\n' "$PAWKO_RELAY_TOKEN" > "$work/assets/test.token"
  keytool -genkeypair -alias local -storetype PKCS12 -keystore "$work/tls.p12" \
    -storepass:env PAWKO_STORE_PASSWORD -keyalg EC -dname CN=localhost -ext SAN=ip:127.0.0.1 -validity 1
  keytool -exportcert -alias local -keystore "$work/tls.p12" -storepass:env PAWKO_STORE_PASSWORD -file "$work/assets/test.crt"
  keytool -importcert -alias local -keystore "$work/trust.p12" -storepass:env PAWKO_STORE_PASSWORD -file "$work/assets/test.crt" -noprompt
fi
javac --release 11 -encoding UTF-8 -cp "$api" -d "$work/classes" androidTest/*.java
jar --create --file "$work/test.jar" -C "$work/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$work" "$work/test.jar"
"$bt/aapt2" link -I "$api" --manifest androidTest/AndroidManifest.xml -o "$work/base.apk"
(cd "$work" && zip -q -0 base.apk classes.dex)
if [ "$mode" != direct ]; then (cd "$work" && zip -qr -0 base.apk assets); fi
"$bt/zipalign" -f -p 4 "$work/base.apk" "$work/unsigned.apk"
"$bt/apksigner" sign --ks "$out/test.jks" --ks-pass "file:$out/test.pass" --out "$work/test.apk" "$work/unsigned.apk"
avd install --no-incremental -r "$out/Pawko.apk"
avd install --no-incremental -r "$work/test.apk"
installed=yes
avd reverse --no-rebind tcp:42615 tcp:42615
direct=yes
if [ "$mode" != direct ]; then
  avd reverse --no-rebind tcp:42617 tcp:42617
  tls=yes
  # Only the private copy gains a test entry point. The shipped jar and runtime stay unchanged.
  ditto build/mac/Pawko.app "$work/Pawko.app"
  app="$work/Pawko.app/Contents/app"
  mkdir "$work/mac-classes"
  javac --release 11 -encoding UTF-8 -cp "$app/Pawko.jar" -d "$work/mac-classes" \
    relay/Relay.java test/Regression.java test/MacUiTest.java test/ClientPeer.java
  jar --create --file "$app/test.jar" -C "$work/mac-classes" .
  sed -i '' 's|app.mainclass=pawko.Pawko|app.classpath=$APPDIR/test.jar\
app.mainclass=pawko.ClientPeer|' "$app/Pawko.cfg"
  codesign --force --sign - "$work/Pawko.app"
  codesign --verify --deep --strict "$work/Pawko.app"
  cmp build/mac/Pawko.app/Contents/app/Pawko.jar "$app/Pawko.jar"
  "$work/Pawko.app/Contents/MacOS/Pawko" "$work" "$mode" > "$work/mac.log" 2>&1 &
  peer=$!
  set -- -e clients "$mode"
else
  java -cp build/classes:build/resources pawko.MacPeer "$work" > "$work/mac.log" 2>&1 &
  peer=$!
  set --
fi
for i in $(seq 1 100); do [ ! -s "$work/invite" ] || break; sleep .2; done
if [ ! -s "$work/invite" ]; then cat "$work/mac.log"; exit 1; fi
avd shell am instrument -w -e invite "$(cat "$work/invite")" "$@" local.pawko.verify/verify.TravelTest > "$work/device.log"
cat "$work/device.log"
if ! grep -q 'Android AVD PASS' "$work/device.log"; then cat "$work/mac.log"; exit 1; fi
result=0
wait "$peer" || result=$?
cat "$work/mac.log"
if [ "$result" -ne 0 ]; then exit "$result"; fi
peer=
python3 - "$work" "$mode" <<'PY'
import base64,hashlib,pathlib,subprocess,sys
root=pathlib.Path(sys.argv[1])
adb=["adb","-s","emulator-5596"]
paths=subprocess.check_output(adb+["shell","ls /sdcard/Download/Pawko/Pawko-*.html 2>/dev/null || true"],text=True).splitlines()
paths=sorted(set(paths)-set((root/"before").read_text().splitlines()))
if sys.argv[2]=="speech":
    assert not paths
    print("AVD 仅预览，Download/Pawko 新增副本 0")
    sys.exit(0)
assert len(paths)==1, "expected exactly one new external copy"
if (root/"album").exists():
    assert paths[0].endswith("/Pawko-"+(root/"album").read_text()+".html")
doc=subprocess.check_output(adb+["exec-out","cat",paths[0]])
digest=base64.urlsafe_b64encode(hashlib.sha256(doc).digest()).decode().rstrip("=")
assert digest==(root/"sha").read_text()
assert doc.count(b"<img ")==12 and doc.split(b"<img ",1)[1].startswith('alt="第 2 张"'.encode())
print("AVD 新增副本 1，落盘回读 12/12，第二张封面，摘要一致",digest)
PY
