#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_SERIAL:?isolated emulator required}" "${NSH_AAR:?official AAR required}" "${NSH_CLI:?official CLI required}"
NSH_CROSS_BUILD_ONLY=1 sh tools/nsh-android-cross-control-test.sh
adb -s "$NSH_SERIAL" install build/nsh-cross-control/control.apk >/dev/null
trap 'adb -s "$NSH_SERIAL" uninstall local.pawko.crosscontrol >/dev/null 2>&1 || true' EXIT
adb -s "$NSH_SERIAL" shell am instrument -w -e mode exporter local.pawko.crosscontrol/pawko.CrossProbe | tee build/nsh-cross-control/exporter-result.txt
grep -q EXPORTER_BINDING_PASS build/nsh-cross-control/exporter-result.txt
