#!/bin/sh
printf "%s\n" "Legacy Java-dependent entry disabled during native migration" >&2
exit 1
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
: "${RUST_TOOLCHAIN_BIN:?Set RUST_TOOLCHAIN_BIN to an absolute rustup toolchain bin directory}"
case "$RUST_TOOLCHAIN_BIN" in /*) ;; *) exit 1;; esac
export PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin"
export RUSTC="$RUST_TOOLCHAIN_BIN/rustc" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0
: "${CARGO_TARGET_DIR:?Set a private Cargo target directory}"
work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-mac-fault.XXXXXXXX")
"$RUSTC" --crate-type staticlib -O desktop/state.rs -o build/libdesktop_state.a
make core build/PawkoSpeech build/libpawko_nsh_macos_host.a
frameworks='-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network'
# shellcheck disable=SC2086
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -D PAWKO_TESTING -O mac/Main.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a -o "$work/PawkoMain" $frameworks
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_TESTING -O mac/Companion.swift build/libdesktop_state.a -o "$work/PawkoCompanion"
PAWKO_MAC_DEST="$work/app" PAWKO_MAC_IDENTIFIER=local.pawko.nativefault \
 PAWKO_MAC_DATA_HOME="$work/data" PAWKO_MAC_DISABLE_MODEL=1 PAWKO_MAC_TEST_MODE=1 PAWKO_MAC_TEST_MAIN=desktop-fault \
 PAWKO_MAC_MAIN_BINARY="$work/PawkoMain" PAWKO_MAC_COMPANION_BINARY="$work/PawkoCompanion" sh tools/mac.sh
"$work/app/Pawko.app/Contents/MacOS/Pawko"
printf 'Isolated fault test directory: %s\n' "$work"
