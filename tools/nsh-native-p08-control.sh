#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
[ "$NSH_SERIAL" = emulator-5598 ]
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
out=$(mktemp -d "$PWD/build/native-album-p08.XXXXXX")
trap 'rm -r "$out"' EXIT
mkdir -p "$out/source" "$out/tmp"
git archive 9eab52116dbfd06c82de24f635a3223249259128 shared/album | tar -x -C "$out/source"
ndk="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' "$rust/cargo" test --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --target aarch64-linux-android --lib --no-run
binary=; count=0
for file in "$out"/target/aarch64-linux-android/debug/deps/pawko_album-*; do
    case "$file" in *.d) ;; *) if [ -f "$file" ] && [ -x "$file" ]; then binary=$file; count=$((count+1)); fi;; esac
done
[ "$count" -eq 1 ]
device_dir=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-p08-android-XXXXXXXX | tr -d '\r')
case "$device_dir" in /data/local/tmp/pawko-p08-android-????????) ;; *) exit 1;; esac
cleanup() {
    adb -s "$NSH_SERIAL" shell rm -r "$device_dir" >/dev/null 2>&1 || echo 'private device directory cleanup failed' >&2
    rm -r "$out"
}
trap cleanup EXIT
adb -s "$NSH_SERIAL" push "$binary" "$device_dir/probe" >/dev/null
python3 -B androidTest/p08/transport.py "$NSH_SERIAL" "$device_dir"
for name in pairing_online_and_partial_or_revoked_grants_move_nothing missing_output_stays_unknown_without_retransmission approved_handoff_reopens_and_reconciles_one_encrypted_second_cover; do
    adb -s "$NSH_SERIAL" shell -T "TMPDIR=$device_dir $device_dir/probe --exact vault::p08::tests::$name --nocapture --test-threads=1" >"$out/result" 2>&1 || { cat "$out/result"; exit 1; }
    rg -q 'test result: ok. 1 passed; 0 failed' "$out/result"
    rg 'P08 |test result:' "$out/result"
done
