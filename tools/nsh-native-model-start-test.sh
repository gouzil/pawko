#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
[ "$(git -C "$PWD/build/nsh-mac-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
input=/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161
check(){ [ "$(shasum -a 256 "$input/$1" | cut -d' ' -f1)" = "$2" ]; }
check v1.nshpkg 41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8
check v2.nshpkg c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae
check root.pub 2cf978ed0b2408a93b0de5c10f40be3a71b5954271728afabaea19f514fab0d5
check bundle-1.js 6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9
check bundle-2.js 4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc
check source-1.tsx 8044e10c6042ff6b210c247d58eb3705450cb67f43a815b7905e4ee60d349120
check source-2.tsx 171eceb8243e1a9b49cd877627c9aa1b748ab5468b51350406e7d71f2af8b4f1
out=$(mktemp -d "$PWD/build/nsh-model-d4c.XXXXXX")
mkdir -p "$out/source" "$out/tmp" "$out/run"
git archive c0d0609ef890afa8d994de798999c9b72d0ab82e personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$out/source"
consumer="$out/source/personal/evidence/task-f77315418bd4/native"
mkdir -p "$consumer/src"
cp androidTest/native/nsh_model_start.rs "$consumer/src/main.rs"
cp androidTest/native/nsh-model/Cargo.lock "$consumer/Cargo.lock"
python3 - "$PWD/build/nsh-mac-source" "$consumer/Cargo.toml" <<'PY'
import sys
with open('androidTest/native/nsh-model/Cargo.toml.in') as f: data=f.read()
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
for test in 1-control 1-revoke 2-normal; do
    case "$test" in
      1-control) build=1; scenario=control; hash=41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8;;
      1-revoke) build=1; scenario=revoke; hash=41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8;;
      2-normal) build=2; scenario=normal; hash=c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae;;
    esac
    work=$(mktemp -d /tmp/pawko-model-run.XXXXXXXX); work=$(cd "$work" && pwd -P)
    profile="(version 1)(allow default)(deny network*)(deny file-read* (subpath \"/Users/gouzi\"))(allow file-read* (subpath \"$out/target\"))(deny file-write* (require-not (subpath \"$work\")))(deny process-exec (require-not (literal \"$exe\")))"
    for mode in first reopen; do
        HOME=/nonexistent TMPDIR="$work" /usr/bin/sandbox-exec -p "$profile" "$exe" "$input/v$build.nshpkg" "$input/root.pub" "$input/bundle-$build.js" "$mode" "$build" "$hash" "$scenario" "$work"
    done
done
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar" BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android="--target=aarch64-linux-android30 --sysroot=$ndk/sysroot"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked --manifest-path "$consumer/Cargo.toml" --target aarch64-linux-android
d=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-model-start-XXXXXXXX | tr -d '\r')
case "$d" in /data/local/tmp/pawko-model-start-????????) ;; *) exit 1;; esac
cleanup(){
    for name in install-1-control install-1-revoked install-2-normal; do
        adb -s "$NSH_SERIAL" shell "rm -f $d/$name/trust/nsh-trust.json $d/$name/trust/nsh-trust.json.bak $d/$name/authority.lock $d/$name/state.sqlite; rmdir $d/$name/trust $d/$name" >/dev/null 2>&1 || true
    done
    adb -s "$NSH_SERIAL" shell "rm -f $d/probe $d/v1.nshpkg $d/v2.nshpkg $d/root.pub $d/bundle-1.js $d/bundle-2.js $d/out-1-control-first $d/out-1-control-reopen $d/out-1-revoke-first $d/out-1-revoke-reopen $d/out-2-normal-first $d/out-2-normal-reopen; rmdir $d" >/dev/null 2>&1 || true
}
trap cleanup EXIT
adb -s "$NSH_SERIAL" push "$out/target/aarch64-linux-android/debug/nsh-personal-probe" "$d/probe" >/dev/null
for f in v1.nshpkg v2.nshpkg root.pub bundle-1.js bundle-2.js; do adb -s "$NSH_SERIAL" push "$input/$f" "$d/$f" >/dev/null; done
for test in 1-control 1-revoke 2-normal; do
    case "$test" in
      1-control) build=1; scenario=control; hash=41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8;;
      1-revoke) build=1; scenario=revoke; hash=41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8;;
      2-normal) build=2; scenario=normal; hash=c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae;;
    esac
    for mode in first reopen; do
        status=$(adb -s "$NSH_SERIAL" shell "TMPDIR=$d HOME=$d $d/probe $d/v$build.nshpkg $d/root.pub $d/bundle-$build.js $mode $build $hash $scenario $d </dev/null >$d/out-$test-$mode 2>&1; echo \$?" | tr -d '\r')
        adb -s "$NSH_SERIAL" shell "cat $d/out-$test-$mode"
        [ "$status" = 0 ]
    done
done
printf 'OFFLINE_TEST_OUTPUT %s\n' "$out"
