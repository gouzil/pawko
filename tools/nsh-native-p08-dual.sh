#!/bin/sh
set -eu
case "${1:-all}" in
    all|mac-verify|handoff|window|window-handoff|window-pair|window-refusal) mode=${1:-all} ;;
    *) echo 'expected all, mac-verify, handoff, window, window-handoff, window-pair or window-refusal' >&2; exit 1;;
esac
[ "$#" -le 1 ]
: "${NSH_SERIAL:?isolated emulator required}"
[ "$NSH_SERIAL" = emulator-5598 ]
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
out=$(mktemp -d "$PWD/build/native-p08-dual.XXXXXX")
trap 'rm -r "$out"' EXIT
mkdir -p "$out/source" "$out/tmp"
shared=ef2b42a4f4fecb4daded63b4cf3ea54eedb59344
if [ "$mode" = handoff ] || [ "${mode%%-*}" = window ]; then
    shared=fbd0e943defa216902f3ce5cce528ebc4b3806b8
fi
git archive "$shared" shared/album | tar -x -C "$out/source"
ndk="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang"
[ "$(uname -m)" = arm64 ]
profile='(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
fixture() {
    /usr/bin/sandbox-exec -p "$profile" "$rust/cargo" build --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --features experimental-p08-fixture --example p08-isolated "$@"
}
fixture --target aarch64-linux-android
phone="$out/target/aarch64-linux-android/debug/examples/p08-isolated"
if [ "$mode" = window-pair ] || [ "$mode" = window-refusal ]; then
    sh tools/nsh-p08-review-build.sh "$out" "$shared"
    mac="$out/mac-window/PawkoReview.app/Contents/Helpers/p08-isolated"
    export P08_REVIEW_WINDOW="$out/mac-window/PawkoReview.app/Contents/MacOS/PawkoReview"
    [ -x "$P08_REVIEW_WINDOW" ]
else
    fixture --target aarch64-apple-darwin
    mac="$out/target/aarch64-apple-darwin/debug/examples/p08-isolated"
fi
file "$phone" | rg -q 'ELF 64-bit.*ARM aarch64'
file "$mac" | rg -q 'Mach-O 64-bit executable arm64'
export P08_PINNED_SOURCE="$out/source/shared/album/src/vault/p08/isolated.rs"
if [ "${mode%%-*}" = window ]; then
    sh tools/nsh-p08-window.sh "$out" "$phone" "$mac" "$mode"
    exit 0
fi
device_dir=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-p08-android-XXXXXXXX | tr -d '\r')
printf '%s\n' "$device_dir" | rg -qx '/data/local/tmp/pawko-p08-android-[A-Za-z0-9]{8}'
cleanup() {
    adb -s "$NSH_SERIAL" shell rm -r "$device_dir" >/dev/null 2>&1 || echo 'private device directory cleanup failed' >&2
    rm -r "$out"
}
trap cleanup EXIT
adb -s "$NSH_SERIAL" shell -T "test \$(stat -c %a $device_dir) = 700"
adb -s "$NSH_SERIAL" push "$phone" "$device_dir/phone" >/dev/null
[ "$(shasum -a 256 "$phone" | cut -d' ' -f1)" = "$(adb -s "$NSH_SERIAL" shell -T sha256sum "$device_dir/phone" | cut -d' ' -f1)" ]
if [ "$mode" = handoff ]; then
    relay="$out/source/shared/album/tests/p034_relay.py"
    [ "$(git hash-object "$relay")" = 4409e83ac33e208bfa9ead1ed31400d0d41da045 ]
    python3 -B androidTest/p08/handoff.py "$NSH_SERIAL" "$device_dir" "$mac" "$relay"
    exit 0
fi
if [ "$mode" = mac-verify ]; then
    verifier=38ecf564506fef3252a210578f4d6452f351df2e:tools/verify-mac-p08.py
    git show "$verifier" > "$out/verify-mac-p08.py"
    [ "$(git hash-object "$out/verify-mac-p08.py")" = b298c5ac17c1125e938937ed2c277be8018f7dc9 ]
    chmod 400 "$out/verify-mac-p08.py"
    export P08_MAC_CHECK="$out/verify-mac-p08.py"
fi
python3 -B androidTest/p08/relay.py "$NSH_SERIAL" "$device_dir" "$mac" "$mode"
