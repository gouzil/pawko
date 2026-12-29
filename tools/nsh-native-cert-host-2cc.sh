#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
[ "$(git -C "$PWD/build/nsh-mac-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
input=/tmp/pawko-nsh-v08-exchange.2P0kbKov/controlled-0dc76956a827
[ "$(shasum -a 256 "$input/plan-1.nshpkg" | cut -d' ' -f1)" = 4f2641bddd731c62502931b0db8932a3f0bfbf0670be1dacf153df3ffc7cc68e ]
[ "$(shasum -a 256 "$input/root.pub" | cut -d' ' -f1)" = 6e0806d538a59179aa0b968ea5fbdf1dbee26cccd41c122a8d5f58d091ad400b ]
out=$(mktemp -d "$PWD/build/nsh-cert-host-2cc.XXXXXX")
mkdir -p "$out/source" "$out/tmp"
git archive 2cc404c27de77d43d5e37f5f142570b38fe910d0 personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$out/source"
consumer="$out/source/personal/evidence/task-f77315418bd4/native"
mkdir -p "$consumer/src"
cp androidTest/native/nsh_expiry_host.rs "$consumer/src/main.rs"
cp androidTest/native/nsh-offline/Cargo.lock "$consumer/Cargo.lock"
python3 - "$PWD/build/nsh-mac-source" "$consumer/Cargo.toml" <<'PY'
import sys
with open('androidTest/native/nsh-offline/Cargo.toml.in') as f: data=f.read()
with open(sys.argv[2],'w') as f: f.write(data.replace('@NSH@',sys.argv[1]))
PY
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
ndk="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
target=${PAWKO_CERT_TARGET:-$out/target}
case "$target" in "$PWD"/build/*) ;; *) echo 'target must be task-owned under build' >&2; exit 1;; esac
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
sandbox='(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" metadata --offline --format-version 1 --filter-platform aarch64-linux-android --manifest-path "$consumer/Cargo.toml" > "$out/metadata.json"
for platform in aarch64-apple-darwin aarch64-linux-android; do
    "$rust/cargo" tree --offline --locked --manifest-path "$consumer/Cargo.toml" --target "$platform" -e normal,build > "$out/tree-$platform.txt"
    if rg -i '(^|[[:space:]├─└])jni(-sys)?[[:space:]]+v' "$out/tree-$platform.txt"; then exit 1; fi
done
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked --manifest-path "$consumer/Cargo.toml"
work=$(mktemp -d /tmp/pawko-cert-host.XXXXXXXX); work=$(cd "$work" && pwd -P)
exe="$target/debug/nsh-personal-probe"
profile="(version 1)(allow default)(deny network*)(deny file-read* (subpath \"/Users/gouzi\"))(allow file-read* (subpath \"$target\"))(deny file-write* (require-not (subpath \"$work\")))(deny process-exec (require-not (literal \"$exe\")))"
HOME=/nonexistent TMPDIR="$work" /usr/bin/sandbox-exec -p "$profile" "$exe" "$input/plan-1.nshpkg" "$input/root.pub" "$work/install" expired-control
[ ! -e "$work/install" ]
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar" BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android="--target=aarch64-linux-android30 --sysroot=$ndk/sysroot"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked --manifest-path "$consumer/Cargo.toml" --target aarch64-linux-android
d=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-cert-host-XXXXXXXX | tr -d '\r')
case "$d" in /data/local/tmp/pawko-cert-host-????????) ;; *) exit 1;; esac
cleanup(){ adb -s "$NSH_SERIAL" shell "rm -f $d/install-2-normal/trust/nsh-trust.json $d/install-2-normal/trust/nsh-trust.json.bak $d/install-2-normal/authority.lock $d/install-2-normal/state.sqlite $d/probe $d/plan.nshpkg $d/root.pub $d/result $d/model.nshpkg $d/model-root.pub $d/model.js $d/model-first $d/model-reopen; rmdir $d/install-2-normal/trust $d/install-2-normal $d" >/dev/null 2>&1 || true; }
trap cleanup EXIT
adb -s "$NSH_SERIAL" push "$target/aarch64-linux-android/debug/nsh-personal-probe" "$d/probe" >/dev/null
adb -s "$NSH_SERIAL" push "$input/plan-1.nshpkg" "$d/plan.nshpkg" >/dev/null
adb -s "$NSH_SERIAL" push "$input/root.pub" "$d/root.pub" >/dev/null
status=$(adb -s "$NSH_SERIAL" shell "TMPDIR=$d HOME=$d $d/probe $d/plan.nshpkg $d/root.pub $d/install expired-control </dev/null >$d/result 2>&1; echo \$?" | tr -d '\r')
adb -s "$NSH_SERIAL" shell "cat $d/result; [ ! -e $d/install ] && echo NO_INSTALL_OR_ENGINE_START"
[ "$status" = 0 ]
model=/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161
[ "$(shasum -a 256 "$model/v2.nshpkg" | cut -d' ' -f1)" = c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae ]
[ "$(shasum -a 256 "$model/root.pub" | cut -d' ' -f1)" = 2cf978ed0b2408a93b0de5c10f40be3a71b5954271728afabaea19f514fab0d5 ]
[ "$(shasum -a 256 "$model/bundle-2.js" | cut -d' ' -f1)" = 4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc ]
cp androidTest/native/nsh_model_start.rs "$consumer/src/main.rs"
printf '%s\n' 'sha2 = "=0.10.9"' >> "$consumer/Cargo.toml"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" metadata --offline --format-version 1 --filter-platform aarch64-linux-android --manifest-path "$consumer/Cargo.toml" > "$out/model-metadata.json"
for platform in aarch64-apple-darwin aarch64-linux-android; do
    "$rust/cargo" tree --offline --locked --manifest-path "$consumer/Cargo.toml" --target "$platform" -e normal,build > "$out/model-tree-$platform.txt"
    if rg -i '(^|[[:space:]├─└])jni(-sys)?[[:space:]]+v' "$out/model-tree-$platform.txt"; then exit 1; fi
done
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked --manifest-path "$consumer/Cargo.toml" --target aarch64-linux-android
adb -s "$NSH_SERIAL" push "$target/aarch64-linux-android/debug/nsh-personal-probe" "$d/probe" >/dev/null
adb -s "$NSH_SERIAL" push "$model/v2.nshpkg" "$d/model.nshpkg" >/dev/null
adb -s "$NSH_SERIAL" push "$model/root.pub" "$d/model-root.pub" >/dev/null
adb -s "$NSH_SERIAL" push "$model/bundle-2.js" "$d/model.js" >/dev/null
for mode in first reopen; do
    status=$(adb -s "$NSH_SERIAL" shell "TMPDIR=$d HOME=$d $d/probe $d/model.nshpkg $d/model-root.pub $d/model.js $mode 2 c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae normal $d </dev/null >$d/model-$mode 2>&1; echo \$?" | tr -d '\r')
    adb -s "$NSH_SERIAL" shell "cat $d/model-$mode"
    [ "$status" = 0 ]
done
printf 'CERT_HOST_2CC_OUTPUT %s\n' "$out"
