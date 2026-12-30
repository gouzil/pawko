#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
: "${NSH_SOURCE:?Set NSH_SOURCE to the clean official NSH 0.11.1 source}"
: "${NSH_BIN:?Set NSH_BIN to the verified official NSH 0.11.1 binary}"
: "${RUST_TOOLCHAIN_BIN:?Set RUST_TOOLCHAIN_BIN to an absolute rustup toolchain bin directory}"
: "${CARGO_HOME:?Set CARGO_HOME to an isolated offline dependency cache}"
case "$RUST_TOOLCHAIN_BIN" in /*) ;; *) exit 1;; esac
export PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin"
export RUSTC="$RUST_TOOLCHAIN_BIN/rustc" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0 PAWKO_FETCH_RUST_DEPS=
base=${PAWKO_NATIVE_BUILD_ROOT:-"$root/build/native-mac"}
mkdir -p "$base"
work=$(mktemp -d "$base/run.XXXXXXXX")
bundle_suffix=$(basename "$work" | tr -cd '[:alnum:]')
mkdir -p "$work/source/mac" "$work/source/shared" "$work/source/tools" "$work/tmp" "$work/cache" "$work/nsh-home"
git -C "$root" archive 6d8991e6627706b19ecbe181d4f4f166d59130f0 shared/album | tar -x -C "$work/source"
cp -R "$root/mac/nsh-host" "$root/mac/nsh-trust-check" "$work/source/mac/"
for page in album-ui task-ui conversation-ui services-ui; do
  mkdir -p "$work/source/shared/$page"
  cp "$root/shared/$page/App.tsx" "$root/shared/$page/nsh.json" "$work/source/shared/$page/"
done
cp "$root/shared/task-ui/intent.rs" "$work/source/shared/task-ui/intent.rs"
cp "$root/tools/build-nsh-macos.sh" "$work/source/tools/"
export CARGO_TARGET_DIR="$work/rust-target" NSH_HOME="$work/nsh-home" XDG_CACHE_HOME="$work/cache" TMPDIR="$work/tmp"
PAWKO_DESKTOP_VIEW_TEST=0 PAWKO_NSH_OUTPUT="$work/libnsh.a" sh "$work/source/tools/build-nsh-macos.sh"
"$RUSTC" --crate-type staticlib -O "$root/desktop/state.rs" -o "$work/libstate.a"
frameworks='-framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network'
build_app() {
  name=$1; shift
  app="$work/$name.app"
  mkdir -p "$app/Contents/MacOS"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>local.pawko.native.$name.$bundle_suffix</string><key>CFBundleName</key><string>Pawko</string><key>CFBundleExecutable</key><string>Pawko</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>0.9.0</string><key>LSMinimumSystemVersion</key><string>15.2</string></dict></plist>
PLIST
  # shellcheck disable=SC2086
  swiftc -parse-as-library -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -D PAWKO_NATIVE_STANDALONE "$@" \
    -import-objc-header "$work/source/shared/album/include/pawko_album.h" \
    "$root/mac/Main.swift" "$root/mac/Companion.swift" "$root/mac/NativeAlbum.swift" "$root/mac/NativeEntrypoint.swift" \
    "$work/libstate.a" "$work/libnsh.a" -o "$app/Contents/MacOS/Pawko" $frameworks
  codesign --force --sign - "$app"
  codesign --verify --deep --strict "$app"
}
build_app Pawko
if [ "${PAWKO_NATIVE_TEST_BUILD:-}" = 1 ]; then
  mkdir -p "$work/source/test/mac-interaction"
  cp "$root/test/mac-interaction/App.tsx" "$root/test/mac-interaction/nsh.json" "$work/source/test/mac-interaction/"
  PAWKO_MOCK_ROOT="$root" PAWKO_NSH_OUTPUT="$work/libnsh-test.a" PAWKO_DESKTOP_VIEW_TEST=1 sh "$work/source/tools/build-nsh-macos.sh"
  mv "$work/libnsh-test.a" "$work/libnsh.a"
  build_app PawkoTest -D PAWKO_NATIVE_TESTING
fi
if find "$work/Pawko.app" \( -iname '*.jar' -o -name 'java' -o -name 'libjvm.dylib' \) -print | grep -q .; then
  echo 'Unexpected runtime in native app' >&2; exit 1
fi
if otool -L "$work/Pawko.app/Contents/MacOS/Pawko" | grep -Eiq 'libjvm|libjava'; then
  echo 'Unexpected runtime dependency' >&2; exit 1
fi
printf 'Native app: %s/Pawko.app\n' "$work"
if [ "${PAWKO_NATIVE_TEST_BUILD:-}" = 1 ]; then printf 'Native test app: %s/PawkoTest.app\n' "$work"; fi
