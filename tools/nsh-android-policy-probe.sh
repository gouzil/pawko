#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
: "${NSH_SERIAL:?set NSH_SERIAL to the isolated emulator serial}"
case "$NSH_SERIAL" in emulator-*) ;; *) echo 'Refusing non-emulator device' >&2; exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n 1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n 1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
linker="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android30-clang"
out=build/nsh-policy
mkdir -p "$out"
git show 1ed4dcb:personal/policy.rs > "$out/policy.rs"
[ "$(shasum -a 256 "$out/policy.rs" | cut -d ' ' -f1)" = e58e16568fe5b0e8f4f7cf6dd829d2abaffa9919b352b6fb95b629bc063a305b ]
rustc --test --target aarch64-linux-android -C linker="$linker" "$out/policy.rs" -o "$out/policy-test"
adb -s "$NSH_SERIAL" push "$out/policy-test" /data/local/tmp/pawko-nsh-policy-test >/dev/null
trap 'adb -s "$NSH_SERIAL" shell rm -f /data/local/tmp/pawko-nsh-policy-test >/dev/null 2>&1 || true' EXIT
adb -s "$NSH_SERIAL" shell /data/local/tmp/pawko-nsh-policy-test
