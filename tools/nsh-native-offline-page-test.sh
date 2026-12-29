#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
[ "$(git -C "$PWD/build/nsh-mac-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
sh tools/nsh-controlled-package-check.sh
input=/tmp/pawko-nsh-v08-exchange.2P0kbKov/controlled-0dc76956a827
out=$(mktemp -d "$PWD/build/nsh-offline-0dc.XXXXXX")
mkdir -p "$out/source" "$out/tmp" "$out/run"
git archive bb051b38b9701b04a9022791f67f0604bcc514eb personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$out/source"
consumer="$out/source/personal/evidence/task-f77315418bd4/native"
mkdir -p "$consumer/src"
cp androidTest/native/nsh_offline_page.rs "$consumer/src/main.rs"
cp androidTest/native/nsh-offline/Cargo.lock "$consumer/Cargo.lock"
python3 - "$PWD/build/nsh-mac-source" "$consumer/Cargo.toml" <<'PY'
import sys
with open('androidTest/native/nsh-offline/Cargo.toml.in') as f: data=f.read()
with open(sys.argv[2],'w') as f: f.write(data.replace('@NSH@',sys.argv[1]))
PY
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
ndk="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
for target in aarch64-apple-darwin aarch64-linux-android; do
    "$rust/cargo" tree --offline --locked --manifest-path "$consumer/Cargo.toml" --target "$target" -e normal,build > "$out/tree-$target.txt"
    if rg -i '(^|[[:space:]├─└])jni(-sys)?[[:space:]]+v' "$out/tree-$target.txt"; then exit 1; fi
done
sandbox='(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked --manifest-path "$consumer/Cargo.toml"
exe="$out/target/debug/nsh-personal-probe"
for mode in allow revoke; do
    work=$(mktemp -d /tmp/pawko-engine-run.XXXXXXXX); work=$(cd "$work" && pwd -P)
    profile="(version 1)(allow default)(deny network*)(deny file-read* (subpath \"/Users/gouzi\"))(allow file-read* (subpath \"$out/target\"))(deny file-write* (require-not (subpath \"$work\")))(deny process-exec (require-not (literal \"$exe\")))"
    HOME=/nonexistent TMPDIR="$work" /usr/bin/sandbox-exec -p "$profile" "$exe" "$input/plan-1.nshpkg" "$input/root.pub" "$work/install" "$mode"
done
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar" BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android="--target=aarch64-linux-android30 --sysroot=$ndk/sysroot"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked --manifest-path "$consumer/Cargo.toml" --target aarch64-linux-android
d=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-nsh-direct-XXXXXXXX | tr -d '\r')
case "$d" in /data/local/tmp/pawko-nsh-direct-????????) ;; *) exit 1;; esac
cleanup(){ adb -s "$NSH_SERIAL" shell "rm -f $d/install-allow/authority.lock $d/install-allow/state.sqlite $d/install-revoke/authority.lock $d/install-revoke/state.sqlite $d/probe $d/plan.nshpkg $d/root.pub $d/result-allow $d/result-revoke; rmdir $d/install-allow $d/install-revoke $d" >/dev/null 2>&1 || true; }
trap cleanup EXIT
adb -s "$NSH_SERIAL" push "$out/target/aarch64-linux-android/debug/nsh-personal-probe" "$d/probe" >/dev/null
adb -s "$NSH_SERIAL" push "$input/plan-1.nshpkg" "$d/plan.nshpkg" >/dev/null
adb -s "$NSH_SERIAL" push "$input/root.pub" "$d/root.pub" >/dev/null
for mode in allow revoke; do
    status=$(adb -s "$NSH_SERIAL" shell "TMPDIR=$d HOME=$d $d/probe $d/plan.nshpkg $d/root.pub $d/install-$mode $mode </dev/null >$d/result-$mode 2>&1; echo \$?" | tr -d '\r')
    adb -s "$NSH_SERIAL" shell "cat $d/result-$mode"
    [ "$status" = 0 ]
done
printf 'OFFLINE_TEST_OUTPUT %s\n' "$out"
