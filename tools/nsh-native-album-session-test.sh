#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
out=$(mktemp -d "$PWD/build/native-album-session.XXXXXX")
mkdir -p "$out/source" "$out/tmp"
git archive a25c87ebc6e6263e31d34e771d63dcedfbe162d9 shared/album | tar -x -C "$out/source"
cp androidTest/native/album_session_denial.rs "$out/source/shared/album/tests/android_session.rs"
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"};ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
rust_root=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" RUSTC="$rust_root/rustc" TMPDIR="$out/tmp"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
"$rust_root/cargo" test --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --test android_session -- --exact denied_before_any_source_read_or_write --nocapture
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang"
"$rust_root/cargo" test --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --target aarch64-linux-android --test android_session --no-run
binary=;count=0
for file in "$out"/target/aarch64-linux-android/debug/deps/android_session-*; do
    case "$file" in *.d) ;; *) if [ -f "$file" ] && [ -x "$file" ]; then binary=$file;count=$((count+1));fi;; esac
done
[ "$count" -eq 1 ]
"$ndk/bin/llvm-readelf" -h "$binary" | grep -E 'Class:|Machine:'
device_dir=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-reconcile-XXXXXXXX | tr -d '\r')
case "$device_dir" in /data/local/tmp/pawko-reconcile-????????) ;; *) echo 'invalid test directory' >&2; exit 1;; esac
cleanup(){ adb -s "$NSH_SERIAL" shell rm -f "$device_dir/probe" >/dev/null 2>&1 || true; adb -s "$NSH_SERIAL" shell rmdir "$device_dir" >/dev/null 2>&1 || true; }
trap cleanup EXIT
adb -s "$NSH_SERIAL" push "$binary" "$device_dir/probe" >/dev/null
adb -s "$NSH_SERIAL" shell "TMPDIR=$device_dir $device_dir/probe --exact denied_before_any_source_read_or_write --nocapture --test-threads=1"
printf 'NATIVE_RECONCILE_ARTIFACTS %s\n' "$out"
