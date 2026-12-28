#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_SERIAL:?isolated emulator required}" "${NSH_AAR:?official AAR required}" "${NSH_CLI:?official CLI required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
if adb -s "$NSH_SERIAL" shell pm path local.pawko.crosscontrol | grep -q '^package:'; then echo 'test package already installed' >&2; exit 1; fi
NSH_BUILD_ONLY=1 NSH_TEST_CROSS=1 NSH_SHARED_COMMIT="${NSH_SHARED_COMMIT:-82c71507b829c9f6c930b4868e336f9ac48cc33f}" sh tools/nsh-android-host-test.sh
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}; bt="$sdk/build-tools/35.0.0"; api="$sdk/platforms/android-35/android.jar"; out=build/nsh-cross-control
mkdir -p "$out/classes" "$out/dex"
javac --release 11 -encoding UTF-8 -cp "$api:build/nsh-cross-host/nsh.jar:build/nsh-cross-host/classes" -d "$out/classes" androidTest/nshcross/CrossProbe.java androidTest/nshcross/ReadEvidence.java androidTest/nshcross/ReviewSafety.java androidTest/nshcross/ReviewGate.java androidTest/nshcross/LinkObservation.java androidTest/nshcross/SyntheticHash.java androidTest/nsh/BridgeProbe.java
jar --create --file "$out/cross.jar" -C build/nsh-cross-host/classes . -C "$out/classes" .
"$bt/d8" --lib "$api" --min-api 30 --output "$out/dex" "$out/cross.jar" build/nsh-cross-host/nsh.jar
python3 - "$out/AndroidManifest.xml" <<'PY'
import pathlib,sys
s=pathlib.Path('android/AndroidManifest.xml').read_text().replace('local.pawko.travel','local.pawko.crosscontrol').replace('<application ','<application android:debuggable="true" ').replace('</manifest>','<instrumentation android:name="pawko.CrossProbe" android:targetPackage="local.pawko.crosscontrol"/></manifest>')
pathlib.Path(sys.argv[1]).write_text(s)
PY
"$bt/aapt2" link -I "$api" --manifest "$out/AndroidManifest.xml" -o "$out/resources.apk"
(cd "$out/dex" && zip -q -0 ../resources.apk classes*.dex)
(cd build/nsh-cross-host && zip -q -0 -r ../nsh-cross-control/resources.apk lib/arm64-v8a assets/album assets/tasks)
"$bt/zipalign" -f -p 4 "$out/resources.apk" "$out/aligned.apk"
"$bt/apksigner" sign --ks build/nsh-cross-host/test.jks --ks-pass file:build/nsh-cross-host/test.pass --out "$out/control.apk" "$out/aligned.apk"
[ "${NSH_CROSS_BUILD_ONLY:-}" != 1 ] || exit 0
adb -s "$NSH_SERIAL" install "$out/control.apk" >/dev/null
trap 'adb -s "$NSH_SERIAL" uninstall local.pawko.crosscontrol >/dev/null 2>&1 || true' EXIT
adb -s "$NSH_SERIAL" shell "run-as local.pawko.crosscontrol sh -c 'umask 077; mkdir cross-probe && mkfifo cross-probe/code && stat -c \"%a %F\" cross-probe cross-probe/code'"
python3 - "$NSH_SERIAL" <<'PY'
import os,subprocess,sys
base=['adb','-s',sys.argv[1],'shell']
probe=subprocess.Popen(base+['am','instrument','-w','local.pawko.crosscontrol/pawko.CrossProbe'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
writer=subprocess.Popen(base+["run-as local.pawko.crosscontrol sh -c 'cat > cross-probe/code'"],stdin=subprocess.PIPE,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE)
try:
    try: _,err=writer.communicate(os.urandom(24).hex().encode()+b'\n',timeout=45)
    except subprocess.TimeoutExpired:
        if probe.poll() is not None: print(probe.communicate()[0])
        raise
    output,_=probe.communicate(timeout=60)
    print(output)
    if writer.returncode or probe.returncode or any(x not in output for x in ('CROSS_CONTROL_PASS','REVIEW_GATE_SELFTEST_PASS','EVIDENCE_SELFTEST_PASS','stage=preconfirm state=review writes=0','stage=exit state=done writes=1','readback=true second=true','stage=exit state=unknown writes=unknown')): raise RuntimeError('control test failed')
finally:
    for proc in (writer,probe):
        if proc.poll() is None: proc.kill();proc.wait()
PY
adb -s "$NSH_SERIAL" shell "run-as local.pawko.crosscontrol sh -c 'rm cross-probe/code && rmdir cross-probe'"
