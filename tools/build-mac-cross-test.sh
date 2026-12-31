#!/bin/sh
printf "%s\n" "Legacy Java-dependent entry disabled during native migration" >&2
exit 1
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-mac-cross.XXXXXXXX")
make core build/PawkoSpeech build/libdesktop_state.a build/libpawko_nsh_macos_host.a
frameworks='-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network'
# shellcheck disable=SC2086
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -D PAWKO_TESTING -O mac/Main.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a -o "$work/PawkoMain" $frameworks
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_TESTING -O mac/Companion.swift build/libdesktop_state.a -o "$work/PawkoCompanion"
identifier="local.pawko.cross.$(basename "$work" | tr -cd "[:alnum:]")"
PAWKO_MAC_DEST="$work/app" PAWKO_MAC_IDENTIFIER="$identifier" \
 PAWKO_MAC_DATA_HOME="$work/data" PAWKO_MAC_DISABLE_MODEL=1 PAWKO_MAC_TEST_MODE=1 PAWKO_MAC_TEST_MAIN=cross \
 PAWKO_MAC_MAIN_BINARY="$work/PawkoMain" PAWKO_MAC_COMPANION_BINARY="$work/PawkoCompanion" sh tools/mac.sh
printf 'Test bundle: %s\n' "$work/app/Pawko.app"
printf 'Synthetic images: %s\n' "$root/build/resources/travel"
if [ "${PAWKO_TEST_BUILD_ONLY:-}" = 1 ]; then exit 0; fi
mkfifo -m 600 "$work/fifo-test"
: > "$work/not-a-fifo"
PAWKO_TEST_CODE_FIFO="$work/fifo-test" PAWKO_TEST_BAD_FIFO="$work/not-a-fifo" java -cp build/classes:build/resources pawko.CooperativeChannelTest
java -cp build/classes:build/resources pawko.CoverEvidenceTest
java -cp build/classes:build/resources pawko.LinkEvidenceTest
testmode=${PAWKO_TEST_SELFTEST_MODE:-selftest}
case "$testmode" in selftest|receive-selftest|reconnect-selftest) ;; *) echo 'Invalid offline self-test mode' >&2; exit 1;; esac
PAWKO_TEST_CROSS_MODE="$testmode" PAWKO_TEST_PHOTOS="$root/build/resources/travel" "$work/app/Pawko.app/Contents/MacOS/Pawko"
