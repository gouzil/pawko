#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
out=$(mktemp -d "$PWD/build/native-album-8d04.XXXXXX")
mkdir -p "$out/source"
git archive 8d04adcc63b115e1c328f0b5f63886bf3e734c09 shared/album | tar -x -C "$out/source"
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"};ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
rust_root=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$PWD/build/mac-cross-cargo" CARGO_TARGET_DIR="$out/target" RUSTC="$rust_root/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
"$rust_root/cargo" test --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --lib
"$rust_root/cargo" build --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --lib
clang -I "$out/source/shared/album/include" androidTest/native/album_abi_test.c "$out/target/debug/libpawko_album.a" -o "$out/host-probe"
"$out/host-probe"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang"
"$rust_root/cargo" build --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --lib --target aarch64-linux-android
"$ndk/bin/aarch64-linux-android30-clang" -I "$out/source/shared/album/include" androidTest/native/album_abi_test.c "$out/target/aarch64-linux-android/debug/libpawko_album.a" -llog -ldl -lm -o "$out/android-probe"
"$ndk/bin/llvm-readelf" -h "$out/android-probe" | grep -E 'Class:|Machine:'
device_dir=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-abi-XXXXXXXX | tr -d '\r')
case "$device_dir" in /data/local/tmp/pawko-abi-????????) ;; *) echo 'invalid test directory' >&2; exit 1;; esac
cleanup(){ adb -s "$NSH_SERIAL" shell rm -f "$device_dir/probe" >/dev/null 2>&1 || true; adb -s "$NSH_SERIAL" shell rmdir "$device_dir" >/dev/null 2>&1 || true; }
trap cleanup EXIT
adb -s "$NSH_SERIAL" push "$out/android-probe" "$device_dir/probe" >/dev/null
adb -s "$NSH_SERIAL" shell "$device_dir/probe"
printf 'NATIVE_ALBUM_ARTIFACTS %s\n' "$out"
