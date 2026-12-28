#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_SERIAL:?isolated emulator}" "${NSH_AAR:?official AAR}" "${NSH_CLI:?official CLI}"
if adb -s "$NSH_SERIAL" shell pm path local.pawko.crosscontrol | grep -q '^package:'; then echo 'test package already installed' >&2; exit 1; fi
NSH_CROSS_BUILD_ONLY=1 sh tools/nsh-android-cross-control-test.sh
adb -s "$NSH_SERIAL" install build/nsh-cross-control/control.apk >/dev/null
trap 'adb -s "$NSH_SERIAL" uninstall local.pawko.crosscontrol >/dev/null 2>&1 || true' EXIT
adb -s "$NSH_SERIAL" shell am instrument -w -e mode page local.pawko.crosscontrol/pawko.CrossProbe | tee build/nsh-cross-control/page-result.txt
grep -q PAGE_DIAGNOSTIC_PASS build/nsh-cross-control/page-result.txt
