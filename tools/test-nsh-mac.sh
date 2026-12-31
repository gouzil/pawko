#!/bin/sh
printf "%s\n" "Legacy Java-dependent entry disabled during native migration" >&2
exit 1
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
case "$(uname -s)" in Darwin) ;; *) echo 'macOS is required' >&2; exit 1;; esac
work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-nsh-isolated.XXXXXXXX")
echo "Isolated test directory: $work"
make core build/PawkoSpeech build/libdesktop_state.a build/libpawko_nsh_macos_host.a
frameworks='-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network'
# The framework names are a fixed list, intentionally split into arguments.
# shellcheck disable=SC2086
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -D PAWKO_TESTING -O mac/Main.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a -o "$work/PawkoMain" $frameworks
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_TESTING -O mac/Companion.swift build/libdesktop_state.a -o "$work/PawkoCompanion"
PAWKO_MAC_DEST="$work/app" PAWKO_MAC_IDENTIFIER=local.pawko.nshisolatedtest \
 PAWKO_MAC_DATA_HOME="$work/data" PAWKO_MAC_DISABLE_MODEL=1 PAWKO_MAC_TEST_MODE=1 \
 PAWKO_MAC_MAIN_BINARY="$work/PawkoMain" PAWKO_MAC_COMPANION_BINARY="$work/PawkoCompanion" sh tools/mac.sh
python3 tools/test-native-selection.py "$work/app/Pawko.app/Contents/MacOS/PawkoMain"
"$work/app/Pawko.app/Contents/MacOS/Pawko"
JAVA_TOOL_OPTIONS=-Dpawko.reopen.check=true "$work/app/Pawko.app/Contents/MacOS/Pawko"
