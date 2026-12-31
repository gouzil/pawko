#!/bin/sh
set -eu
root=$(pwd)
out=$(mktemp -d "$root/build/personal-dispatch-600.XXXXXX")
mkdir -p "$out/source" "$out/tmp"
git archive 600effcfd41ecc181ccfc694a28f25e41741cad0 personal | tar -x -C "$out/source"
cp androidTest/native/personal_dispatch.rs "$out/source/personal/shared/tests/android_dispatch.rs"
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$root/build/personal-48b4d50-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
"$rust/cargo" test --offline --locked --manifest-path "$out/source/personal/shared/Cargo.toml" --test android_dispatch -- --exact bounded_dispatch_and_revocation
printf 'TEST_OUTPUT %s\n' "$out"
if [ "${NSH_SERIAL:-}" ]; then
    case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
    [ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
    [ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$root/build/nsh-avd/pawko_nsh_test.avd" ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
    ndk="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
    export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang"
    export CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar"
    "$rust/cargo" test --offline --locked --manifest-path "$out/source/personal/shared/Cargo.toml" --target aarch64-linux-android --features rusqlite/bundled --test android_dispatch --no-run
    binary=; count=0
    for file in "$out"/target/aarch64-linux-android/debug/deps/android_dispatch-*; do
        case "$file" in *.d) ;; *) if [ -f "$file" ] && [ -x "$file" ]; then binary=$file; count=$((count+1)); fi;; esac
    done
    [ "$count" -eq 1 ]
    device_dir=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-dispatch-XXXXXXXX | tr -d '\r')
    case "$device_dir" in /data/local/tmp/pawko-dispatch-????????) ;; *) exit 1;; esac
    cleanup(){ adb -s "$NSH_SERIAL" shell rm -f "$device_dir/probe" >/dev/null 2>&1 || true; adb -s "$NSH_SERIAL" shell rmdir "$device_dir" >/dev/null 2>&1 || true; }
    trap cleanup EXIT
    adb -s "$NSH_SERIAL" push "$binary" "$device_dir/probe" >/dev/null
    adb -s "$NSH_SERIAL" shell "TMPDIR=$device_dir $device_dir/probe --exact bounded_dispatch_and_revocation --nocapture --test-threads=1"
fi
