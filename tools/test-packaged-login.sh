#!/bin/sh
printf "%s\n" "Legacy Java-dependent entry disabled during native migration" >&2
exit 1
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-login-check.XXXXXXXX")
echo "Isolated login test directory: $work"
make core
PAWKO_MAC_DEST="$work/normal" PAWKO_MAC_IDENTIFIER=local.pawko.loginnormaltest \
 PAWKO_MAC_DATA_HOME="$work/normal-data" PAWKO_MAC_DISABLE_MODEL=1 make mac
swiftc tools/own-window.swift -o "$work/own-window"
python3 tools/test-packaged-login.py "$work/normal/Pawko.app/Contents/MacOS/Pawko" "$work/own-window"
PAWKO_MAC_DEST="$work/ui-test" PAWKO_MAC_IDENTIFIER=local.pawko.loginuitest \
 PAWKO_MAC_DATA_HOME="$work/ui-data" PAWKO_MAC_DISABLE_MODEL=1 PAWKO_MAC_TEST_MODE=1 PAWKO_MAC_TEST_MAIN=login \
 PAWKO_MAC_MAIN_BINARY="$root/build/PawkoMain" PAWKO_MAC_COMPANION_BINARY="$root/build/PawkoCompanion" sh tools/mac.sh
"$work/ui-test/Pawko.app/Contents/MacOS/Pawko"
