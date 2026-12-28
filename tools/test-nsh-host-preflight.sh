#!/bin/sh
printf "%s\n" "Legacy Java-dependent entry disabled during native migration" >&2
exit 1
set -eu
: "${NSH_SOURCE:?Set NSH_SOURCE to the official NSH v0.11.1 checkout}"
: "${NSH_BIN:?Set NSH_BIN to the verified NSH v0.11.1 binary}"
: "${PAWKO_SIGNED_FIXTURES:?Set PAWKO_SIGNED_FIXTURES to the isolated split test directory}"
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-nsh-preflight.XXXXXXXX")
PAWKO_TEST_KEEP_STORE=1 PAWKO_TEST_FLOOR=1 sh tools/test-nsh-trust-mac.sh > "$work/trust1.log"
PAWKO_TEST_KEEP_STORE=1 sh tools/test-nsh-trust-mac.sh > "$work/trust2.log"
trust1=$(sed -n 's/^Isolated trust audit directory: //p' "$work/trust1.log")
trust2=$(sed -n 's/^Isolated trust audit directory: //p' "$work/trust2.log")
[ -d "$trust1/store" ] && [ -d "$trust2/store" ]
PAWKO_NSH_TRUST_TEST=1 PAWKO_NSH_OUTPUT="$work/libhost.a" sh tools/build-nsh-macos.sh
make core build/PawkoSpeech build/libdesktop_state.a
frameworks='-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network'
# shellcheck disable=SC2086
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_TESTING -D PAWKO_NSH_TRUST_TEST -O mac/Main.swift build/libdesktop_state.a "$work/libhost.a" -o "$work/PawkoMain" $frameworks
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_TESTING -O mac/Companion.swift build/libdesktop_state.a -o "$work/PawkoCompanion"
PAWKO_MAC_DEST="$work/app" PAWKO_MAC_IDENTIFIER=local.pawko.nshpreflighttest \
 PAWKO_MAC_DATA_HOME="$work/data" PAWKO_MAC_DISABLE_MODEL=1 PAWKO_MAC_TEST_MODE=1 \
 PAWKO_MAC_MAIN_BINARY="$work/PawkoMain" PAWKO_MAC_COMPANION_BINARY="$work/PawkoCompanion" sh tools/mac.sh
python3 tools/test-nsh-preflight.py "$work/app/Pawko.app/Contents/MacOS/PawkoMain" "$PAWKO_SIGNED_FIXTURES" "$trust1/store" "$trust2/store" "$work"
printf 'Isolated packaged host test directory: %s\n' "$work"
