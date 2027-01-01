#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
mkdir -p build

if [ ! -f build/libpawko_nsh_macos_host.a ] || [ mac/nsh-host/lib.rs -nt build/libpawko_nsh_macos_host.a ] || [ tools/build-nsh-macos.sh -nt build/libpawko_nsh_macos_host.a ]; then
    sh tools/build-nsh-macos.sh
fi
if [ ! -f build/libpawko_nsh_macos_host_test.a ] || [ ! -f build/nsh-host-source-test/Cargo.toml ] \
    || [ mac/nsh-host/lib.rs -nt build/libpawko_nsh_macos_host_test.a ] \
    || [ mac/nsh-host/desktop_view.rs -nt build/libpawko_nsh_macos_host_test.a ] \
    || [ mac/nsh-host/desktop_fixture.rs -nt build/libpawko_nsh_macos_host_test.a ] \
    || [ mac/nsh-host/desktop_chat_fixture.rs -nt build/libpawko_nsh_macos_host_test.a ] \
    || [ tools/build-nsh-macos.sh -nt build/libpawko_nsh_macos_host_test.a ]; then
    PAWKO_DESKTOP_VIEW_TEST=1 sh tools/build-nsh-macos.sh
fi

just build-pawko-main
just build-pawko-companion
[ -f build/libdesktop_state.a ] || just build-libdesktop-state

frameworks="-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network"

# shell
# shellcheck disable=SC2086
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -D PAWKO_TESTING -D PAWKO_DESKTOP_TEST -O \
    mac/Main.swift mac/PawkoTheme.swift mac/PawkoShellViews.swift build/libdesktop_state.a build/libpawko_nsh_macos_host_test.a \
    -o build/PawkoMainDesktopTest $frameworks

# chat probe (C ABI only)
# shellcheck disable=SC2086
swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -O test/mac-v07-host/probe.swift build/libpawko_nsh_macos_host_test.a \
    -o build/desktop-probe $frameworks

python3 test/mac-v07-host/host_test.py build/PawkoMainDesktopTest build/PawkoMain build/desktop-probe build/PawkoCompanion build/libpawko_nsh_macos_host.a
