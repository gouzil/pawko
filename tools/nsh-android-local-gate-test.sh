#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_SERIAL:?isolated emulator required}" "${NSH_AAR:?official AAR required}" "${NSH_CLI:?official CLI required}"
NSH_CROSS_BUILD_ONLY=1 sh tools/nsh-android-cross-control-test.sh
python3 -B tools/nsh-android-local-gate-test.py "$NSH_SERIAL"
