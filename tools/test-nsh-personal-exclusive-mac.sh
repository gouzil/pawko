#!/bin/sh
printf "%s\n" "Legacy Java-dependent entry disabled during native migration" >&2
exit 1
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-personal-exclusive-host.XXXXXXXX")
PAWKO_NSH_PERSONAL_PROVISION="$work/provision" PAWKO_NSH_PERSONAL65_OUTPUT="$work/libpersonal.a" sh tools/build-nsh-personal-exclusive-test.sh
make core build/PawkoSpeech build/libdesktop_state.a
frameworks='-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network -lsqlite3'
# shellcheck disable=SC2086
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_TESTING -D PAWKO_NSH_PERSONAL_TEST -D PAWKO_NSH_PERSONAL65_TEST -D PAWKO_NSH_PERSONAL_EXCLUSIVE_TEST -O mac/Main.swift build/libdesktop_state.a "$work/libpersonal.a" -o "$work/PawkoMain" $frameworks
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_TESTING -O mac/Companion.swift build/libdesktop_state.a -o "$work/PawkoCompanion"
PAWKO_MAC_DEST="$work/app" PAWKO_MAC_IDENTIFIER=local.pawko.personalexclusivehosttest \
 PAWKO_MAC_DATA_HOME="$work/data" PAWKO_MAC_DISABLE_MODEL=1 PAWKO_MAC_TEST_MODE=1 \
 PAWKO_MAC_MAIN_BINARY="$work/PawkoMain" PAWKO_MAC_COMPANION_BINARY="$work/PawkoCompanion" sh tools/mac.sh
python3 "${PAWKO_PERSONAL_TEST_SCRIPT:-tools/test-nsh-personal-exclusive.py}" "$work/app/Pawko.app/Contents/MacOS/PawkoMain" "$work" "$work/provision"
printf 'Isolated personal exclusive host test directory: %s\n' "$work"
