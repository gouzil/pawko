#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
out=$(mktemp -d "$PWD/build/native-album-929.XXXXXX")
mkdir -p "$out/source" "$out/tmp"
git archive 9297ff7 shared/album | tar -x -C "$out/source"
cp androidTest/native/album_reconcile_929.rs "$out/source/shared/album/tests/android_process.rs"
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"};ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
rust_root=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" RUSTC="$rust_root/rustc" TMPDIR="$out/tmp"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
"$rust_root/cargo" test --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --test native_fd -- --exact default_descriptor_import_denies_without_reading --nocapture
"$rust_root/cargo" test --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --test android_process -- --exact android_cross_process_reconcile --nocapture
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang"
"$rust_root/cargo" test --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --target aarch64-linux-android --test android_process --test native_fd --no-run
binary=;count=0
for file in "$out"/target/aarch64-linux-android/debug/deps/android_process-*; do
    case "$file" in *.d) ;; *) if [ -f "$file" ] && [ -x "$file" ]; then binary=$file;count=$((count+1));fi;; esac
done
[ "$count" -eq 1 ]
"$ndk/bin/llvm-readelf" -h "$binary" | grep -E 'Class:|Machine:'
device_dir=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-reconcile-XXXXXXXX | tr -d '\r')
case "$device_dir" in /data/local/tmp/pawko-reconcile-????????) ;; *) echo 'invalid test directory' >&2; exit 1;; esac
cleanup(){ adb -s "$NSH_SERIAL" shell rm -f "$device_dir/probe" >/dev/null 2>&1 || true; adb -s "$NSH_SERIAL" shell rmdir "$device_dir" >/dev/null 2>&1 || true; }
trap cleanup EXIT
adb -s "$NSH_SERIAL" push "$binary" "$device_dir/probe" >/dev/null
adb -s "$NSH_SERIAL" shell "TMPDIR=$device_dir $device_dir/probe --exact android_cross_process_reconcile --nocapture --test-threads=1"
fd_binary=; count=0
for file in "$out"/target/aarch64-linux-android/debug/deps/native_fd-*; do
    case "$file" in *.d) ;; *) if [ -f "$file" ] && [ -x "$file" ]; then fd_binary=$file; count=$((count+1)); fi;; esac
done
[ "$count" -eq 1 ]
adb -s "$NSH_SERIAL" push "$fd_binary" "$device_dir/probe" >/dev/null
adb -s "$NSH_SERIAL" shell "TMPDIR=$device_dir $device_dir/probe --exact default_descriptor_import_denies_without_reading --nocapture --test-threads=1"
printf 'NATIVE_RECONCILE_ARTIFACTS %s\n' "$out"
