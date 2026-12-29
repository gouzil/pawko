#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
old=/tmp/pawko-nsh-v08-exchange.2P0kbKov/controlled-0dc76956a827
current=/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161
check(){ [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ]; }
check "$old/plan-1.nshpkg" 4f2641bddd731c62502931b0db8932a3f0bfbf0670be1dacf153df3ffc7cc68e
check "$old/root.pub" 6e0806d538a59179aa0b968ea5fbdf1dbee26cccd41c122a8d5f58d091ad400b
check "$current/v1.nshpkg" 41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8
check "$current/v2.nshpkg" c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae
check "$current/root.pub" 2cf978ed0b2408a93b0de5c10f40be3a71b5954271728afabaea19f514fab0d5
check "$current/bundle-1.js" 6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9
check "$current/bundle-2.js" 4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc
check "$current/capabilities.json" 03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc
out=$(mktemp -d "$PWD/build/personal-2cc-android.XXXXXX")
mkdir -p "$out/source" "$out/tmp"
git archive 2cc404c27de77d43d5e37f5f142570b38fe910d0 personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$out/source"
cp androidTest/native/personal-2cc/cert_current.rs "$out/source/personal/shared/tests/cert_current.rs"
# Trim only the isolated test fixture: no synthetic healthy receipt or pre-health update.
python3 - "$out/source/personal/shared/tests/version_fence.rs" <<'PY'
import sys
p=sys.argv[1]
with open(p) as f: s=f.read()
start=s.index('    let reply = page::dispatch_json(')
end=s.index('    let st = issue(&mut h, "version.start");',start)
s=s[:start]+s[end:]
needle='    h.execute(|s| {\n        s.finish_start('
assert s.count(needle)==1
s=s[:s.index(needle)]+'''    assert_eq!(h.execute(|s|s.open_draft(&r,APP)).unwrap().unwrap().2,saved.to_string());
    println!("VERSION_FENCE_STALE_AND_PENDING_DENIED_NO_HEALTH_RECEIPT");
}
'''
with open(p,'w') as f: f.write(s)
PY
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
ndk="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
sandbox='(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
export PAWKO_CERT_OLD="$old" PAWKO_CERT_CURRENT="$current" PAWKO_FENCE_SOURCE="$current" PAWKO_FENCE_DIR="$out/fence-install"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" test --offline --locked --manifest-path "$out/source/personal/shared/Cargo.toml" --test cert_current -- --exact official_signature_and_current_time_are_distinct --nocapture
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" test --offline --locked --manifest-path "$out/source/personal/shared/Cargo.toml" --test version_fence -- --ignored --exact old_view_after_upgrade --nocapture
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" test --offline --locked --manifest-path "$out/source/personal/shared/Cargo.toml" --target aarch64-linux-android --features rusqlite/bundled --test cert_current --test version_fence --no-run
d=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-personal-2cc-XXXXXXXX | tr -d '\r')
case "$d" in /data/local/tmp/pawko-personal-2cc-????????) ;; *) exit 1;; esac
cleanup(){ adb -s "$NSH_SERIAL" shell "rm -f $d/fence-install/trust/nsh-trust.json $d/fence-install/trust/nsh-trust.json.bak $d/fence-install/state.sqlite $d/fence-install/authority.lock $d/fence-install/root.pub $d/fence-install/v1.nshpkg $d/fence-install/v2.nshpkg $d/old/plan-1.nshpkg $d/old/root.pub $d/current/root.pub $d/current/v1.nshpkg $d/current/v2.nshpkg $d/current/bundle-1.js $d/current/bundle-2.js $d/current/capabilities.json $d/cert $d/fence; rmdir $d/fence-install/trust $d/fence-install $d/old $d/current $d" >/dev/null 2>&1 || true; }
trap cleanup EXIT
adb -s "$NSH_SERIAL" shell "mkdir $d/old $d/current"
for f in plan-1.nshpkg root.pub; do adb -s "$NSH_SERIAL" push "$old/$f" "$d/old/$f" >/dev/null; done
for f in root.pub v1.nshpkg v2.nshpkg bundle-1.js bundle-2.js capabilities.json; do adb -s "$NSH_SERIAL" push "$current/$f" "$d/current/$f" >/dev/null; done
for name in cert_current version_fence; do
    binary=; count=0
    for f in "$out"/target/aarch64-linux-android/debug/deps/"$name"-*; do
        case "$f" in *.d) ;; *) if [ -f "$f" ] && [ -x "$f" ]; then binary=$f;count=$((count+1));fi;; esac
    done
    [ "$count" -eq 1 ]
    if [ "$name" = cert_current ]; then remote=cert; test=official_signature_and_current_time_are_distinct; flags=; else remote=fence; test=old_view_after_upgrade; flags=--ignored; fi
    adb -s "$NSH_SERIAL" push "$binary" "$d/$remote" >/dev/null
    adb -s "$NSH_SERIAL" shell "TMPDIR=$d PAWKO_CERT_OLD=$d/old PAWKO_CERT_CURRENT=$d/current PAWKO_FENCE_SOURCE=$d/current PAWKO_FENCE_DIR=$d/fence-install $d/$remote $flags --exact $test --nocapture --test-threads=1"
done
printf 'PERSONAL_2CC_TEST_OUTPUT %s\n' "$out"
