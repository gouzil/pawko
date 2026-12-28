#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_SERIAL:?isolated emulator}" "${NSH_AAR:?official AAR}" "${NSH_CLI:?official CLI}" "${TEST_PHOTOS:?synthetic photos}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
if adb -s "$NSH_SERIAL" shell pm path local.pawko.crosscontrol | grep -q '^package:'; then echo 'test package already present' >&2; exit 1; fi
if adb -s "$NSH_SERIAL" shell test -e /sdcard/Download/pawko-cross-fixture; then echo 'fixture directory already exists' >&2; exit 1; fi
NSH_CROSS_BUILD_ONLY=1 sh tools/nsh-android-cross-control-test.sh
installed=; created=
cleanup(){
 [ -z "$installed" ] || adb -s "$NSH_SERIAL" uninstall local.pawko.crosscontrol >/dev/null 2>&1 || true
 if [ -n "$created" ]; then adb -s "$NSH_SERIAL" shell 'rm /sdcard/Download/pawko-cross-fixture/pawko-cross-01.png /sdcard/Download/pawko-cross-fixture/pawko-cross-02.png; rmdir /sdcard/Download/pawko-cross-fixture' >/dev/null 2>&1 || true; fi
}
trap cleanup EXIT
adb -s "$NSH_SERIAL" shell mkdir /sdcard/Download/pawko-cross-fixture; created=yes
adb -s "$NSH_SERIAL" push "$TEST_PHOTOS/1.png" /sdcard/Download/pawko-cross-fixture/pawko-cross-01.png >/dev/null
adb -s "$NSH_SERIAL" push "$TEST_PHOTOS/2.png" /sdcard/Download/pawko-cross-fixture/pawko-cross-02.png >/dev/null
listing=$(adb -s "$NSH_SERIAL" shell ls -1A /sdcard/Download/pawko-cross-fixture | tr -d '\r')
[ "$listing" = "$(printf 'pawko-cross-01.png\npawko-cross-02.png')" ] || { echo 'fixture directory differs' >&2; exit 1; }
first=$(shasum -a 256 "$TEST_PHOTOS/1.png" | cut -d ' ' -f1);second=$(shasum -a 256 "$TEST_PHOTOS/2.png" | cut -d ' ' -f1)
adb -s "$NSH_SERIAL" install build/nsh-cross-control/control.apk >/dev/null; installed=yes
adb -s "$NSH_SERIAL" shell am instrument -w -e mode picker -e expected_first "$first" -e expected_cover "$second" local.pawko.crosscontrol/pawko.CrossProbe | tee build/nsh-cross-control/picker-result.txt
grep -q PICKER_FIXTURE_PASS build/nsh-cross-control/picker-result.txt
grep -q PICKER_CANCEL_PASS build/nsh-cross-control/picker-result.txt
grep -q 'picker_callback_count=2' build/nsh-cross-control/picker-result.txt
grep -q 'picker_order=expected' build/nsh-cross-control/picker-result.txt
python3 - "$TEST_PHOTOS" <<'PYCODE'
import hashlib,json,pathlib,sys
photos=pathlib.Path(sys.argv[1]); apk=pathlib.Path('build/nsh-cross-control/control.apk')
def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()
a=digest(apk);proof={'apk':a,'first':digest(photos/'1.png'),'second':digest(photos/'2.png'),'result':'PICKER_FIXTURE_PASS'}
pathlib.Path('build/nsh-cross-control/picker-proof-'+a+'.json').write_text(json.dumps(proof,sort_keys=True))
PYCODE
