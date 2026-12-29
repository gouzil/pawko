#!/bin/sh
# Isolated, synthetic NSH review only. No platform app is built or installed.
set -eu
# Run the entire build under the offline/native profile, even when invoked directly.
if [ "${1:-}" != --isolated ]; then
  exec /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' /bin/sh "$0" --isolated "$@"
fi
shift
umask 077
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
: "${CARGO_HOME:?private offline cargo cache required}"
: "${RUST_TOOLCHAIN_BIN:?absolute native toolchain path required}"
case "$RUST_TOOLCHAIN_BIN" in /*) ;; *) exit 2;; esac
# Use separate installs. The legacy role has no transferable refusal.
core=fbd0e943defa216902f3ce5cce528ebc4b3806b8
if [ "${1:-}" = --refusal ]; then
  core=fef753bf31a8c7f1991a2ff43215d4f4de7d36e2
  shift
fi
[ "$#" -eq 1 ]
[ -d "$1" ]
[ ! -L "$1" ]
[ "$(stat -f '%u:%Lp' "$1")" = "$(id -u):700" ]
base=$(cd "$1" && pwd -P)
app="$base/PawkoReview.app"
mkdir "$app" "$app/Contents" "$app/Contents/MacOS" "$app/Contents/Helpers"
work=$(mktemp -d "$base/window.XXXXXXXX")
mkdir "$work/source" "$work/tmp" "$work/cache" "$work/nsh-home"
export PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 RUSTC="$RUST_TOOLCHAIN_BIN/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= PAWKO_FETCH_RUST_DEPS=
export TMPDIR="$work/tmp" NSH_HOME="$work/nsh-home" XDG_CACHE_HOME="$work/cache" CARGO_TARGET_DIR="$work/target"
git -C "$root" archive "$core" shared/album | tar -x -C "$work/source"
git -C "$root" archive 9d3d1fc3ea11a8f179df3e1828b4b545610c351d mac/nsh-host mac/nsh-trust-check shared/album-ui shared/task-ui shared/conversation-ui tools/build-nsh-macos.sh | tar -x -C "$work/source"
cargo build --locked --offline --manifest-path "$work/source/shared/album/Cargo.toml" \
  --features experimental-p08-fixture --example p08-isolated
cp "$work/target/debug/examples/p08-isolated" "$app/Contents/Helpers/"
PAWKO_NSH_OUTPUT="$work/libnsh.a" sh "$work/source/tools/build-nsh-macos.sh"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>local.pawko.synthetic.p08review</string>
<key>CFBundleExecutable</key><string>PawkoReview</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleName</key><string>PawkoReview</string>
<key>LSMinimumSystemVersion</key><string>15.2</string>
</dict></plist>
PLIST
swiftc -parse-as-library -swift-version 5 -target "$(uname -m)-apple-macosx15.2" \
  "$root/test/mac-p08-window/Review.swift" "$work/libnsh.a" -o "$app/Contents/MacOS/PawkoReview" \
  -framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics \
  -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security \
  -framework SystemConfiguration -framework Carbon -framework Network
codesign --force --sign - "$app/Contents/Helpers/p08-isolated"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
if find "$app" \( -iname '*.jar' -o -iname '*.class' -o -iname '*.jmod' -o -iname '*jvm*' \) | grep -q .; then exit 1; fi
for exe in "$app/Contents/Helpers/p08-isolated" "$app/Contents/MacOS/PawkoReview"; do
  otool -L "$exe" > "$work/dependencies.txt"
  if grep -Ei 'libjava|libjli|libjvm|jni' "$work/dependencies.txt"; then exit 1; fi
done
printf 'P08_WINDOW_CORE %s\n' "$core"
printf 'P08_WINDOW_BUILT\n'
