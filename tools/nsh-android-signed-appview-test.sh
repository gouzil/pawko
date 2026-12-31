#!/bin/sh
set -eu
real=${PAWKO_REAL_DEVICE:-}
fresh_u=${NSH_FRESH_INFLIGHT:-0}
n03=${NSH_N03_PROBE:-0}
n04=${NSH_N04_PROBE:-0}
first=${NSH_N01_FIRST:-0}
first_recovery=${NSH_N01_RECOVERY:-off}
management=${NSH_P09_MANAGEMENT:-0}
retained=${NSH_P09_RETAINED:-off}
stop_preview=${NSH_P09_STOP_PREVIEW:-off}
reply_loss=${NSH_P09_REPLY_LOSS:-off}
peer=
case "$first" in
  0) ;;
  1) [ "${NSH_CROSS_TEST:-off}:$n03:$n04:${NSH_N06_PROBE:-0}:$real" = travel:0:0:0: ] || exit 1 ;;
  *) exit 1 ;;
esac
case "$first_recovery" in
  off) ;;
  approval|activation|upgrade-approval|upgrade-activation) [ "$first" = 1 ] || exit 1 ;;
  *) exit 1 ;;
esac
case "$management" in
  0) ;;
  1) [ "$first:$first_recovery:${NSH_N06_HOT:-off}" = 1:off:off ] || exit 1 ;;
  *) exit 1 ;;
esac
case "$retained" in
  off) ;;
  ordinary|protected)
    [ "${NSH_CROSS_TEST:-off}:$real:$management:$first_recovery:$n03:$n04:${NSH_N06_PROBE:-0}:${NSH_N06_HOT:-off}" = travel::0:off:0:0:0:off ] || exit 1
    case "$retained:$first" in ordinary:0|protected:1) ;; *) exit 1 ;; esac ;;
  *) exit 1 ;;
esac
case "$stop_preview" in
  off) ;;
  baseline|fixed) [ "$retained" = ordinary ] || exit 1 ;;
  *) exit 1 ;;
esac
case "$reply_loss" in
  off) ;;
  baseline|check) [ "$retained" != off ] && [ "$stop_preview" = off ] || exit 1 ;;
  *) exit 1 ;;
esac
case "$n03" in
  0) ;;
  1) [ "${NSH_CROSS_TEST:-off}" = travel ] && [ "$n04" = 0 ] && [ "${NSH_N06_PROBE:-0}" = 0 ] || exit 1 ;;
  *) exit 1 ;;
esac
n06=${NSH_N06_PROBE:-0}
n06_hot=${NSH_N06_HOT:-off}
n06_live=0
upgrade_hot=0
case "$n06" in
  0) ;;
  1) [ "${NSH_CROSS_TEST:-off}" = travel ] && [ "$n04" = 0 ] || exit 1 ;;
  *) exit 1 ;;
esac
case "$n06_hot" in
  off) ;;
  before-candidate|before-current|after-candidate|after-current) [ "$n06" = 1 ] || exit 1; n06_live=1 ;;
  after-n06) [ "$n06" = 1 ] || exit 1 ;;
  after-travel) [ "${NSH_CROSS_TEST:-off}:$n06:$first:$n03:$n04:$real" = travel:0:0:0:0: ] || exit 1 ;;
  after-upgrade-base|after-upgrade-current)
    [ "$first:$n06:$first_recovery" = 1:0:off ] || exit 1
    upgrade_hot=1 ;;
  *) exit 1 ;;
esac
case "$n04" in
  0) ;;
  1) [ "${NSH_CROSS_TEST:-off}" = travel ] || exit 1 ;;
  *) exit 1 ;;
esac
if [ "${NSH_CROSS_TEST:-off}" = travel ]; then
  [ -z "$real" ] && [ "${NSH_SERIAL:-}" = emulator-5598 ] || exit 1
fi
case "$fresh_u" in
  0) ;;
  1) [ -z "$real" ] || exit 1
     case "${NSH_CROSS_TEST:-}" in upgrade|upgrade-revoke) ;; *) exit 1 ;; esac ;;
  *) exit 1 ;;
esac
if [ -n "$real" ]; then
  [ "$real" = adb-a8012cb-mG27u7 ]
  : "${NSH_SERIAL:?pinned physical serial required}"
  case "$NSH_SERIAL" in
    "$real"|"$real._adb-tls-connect._tcp") ;;
    *) echo 'signed appview real entry accepts only the pinned Redmi serial' >&2; exit 1 ;;
  esac
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.model | tr -d '\r')" = 'Redmi K30 5G' ]
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.device | tr -d '\r')" = picasso ]
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.build.version.sdk | tr -d '\r')" = 35 ]
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.build.type | tr -d '\r')" = user ]
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.build.tags | tr -d '\r')" = release-keys ]
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.kernel.qemu | tr -d '\r')" != 1 ]
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.boot.qemu | tr -d '\r')" != 1 ]
  [ "$(git -C build/nsh-mac-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
  cross=${NSH_CROSS_TEST:-off}
  case "$cross" in
    equal) app=com.example.pawkosplitrustequal ;;
    equal-fresh) app=com.example.pawkosplitrustequalfresh ;;
    offline) app=com.example.pawkosplitrustoffline ;;
    upgrade|upgrade-revoke) app=com.example.pawkosplitrustinflight ;;
    off) echo 'signed appview real entry refuses off mode' >&2; exit 1 ;;
    *) exit 1 ;;
  esac
else
  : "${NSH_SERIAL:?isolated emulator required}"
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.build.version.sdk | tr -d '\r')" = 35 ]
  [ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
  [ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
  [ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
  [ "$(git -C build/nsh-mac-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
  cross=${NSH_CROSS_TEST:-off}
  case "$cross" in
    travel) [ "$NSH_SERIAL" = emulator-5598 ]; app=com.example.pawkosplitrusttravel
      if [ "$first" = 1 ]; then app=com.example.pawkosplitrustfirst; fi
      if [ "$n03" = 1 ]; then
        app=com.example.pawkosplitrustn03a
        peer=com.example.pawkosplitrustn03b
      fi
      [ "$(adb -s "$NSH_SERIAL" shell getprop ro.kernel.qemu | tr -d '\r')" = 1 ]
      ps -ww -axo args= | awk '/qemu-system-.* -avd pawko_nsh_test -port 5598 / && / -read-only / && / -no-snapshot / && !/awk / {n++} END {exit n != 1}'
      ;;
    equal) [ "$NSH_SERIAL" = emulator-5598 ]; app=com.example.pawkosplitrustequal ;;
    equal-fresh) [ "$NSH_SERIAL" = emulator-5598 ]; app=com.example.pawkosplitrustequalfresh ;;
    offline) [ "$NSH_SERIAL" = emulator-5598 ]; app=com.example.pawkosplitrustoffline ;;
    off) app=com.example.pawkosplitrustprobe3 ;;
    upgrade|upgrade-revoke) [ "$NSH_SERIAL" = emulator-5598 ]; app=com.example.pawkosplitrustinflight ;;
    *) exit 1 ;;
  esac
fi
keyguard_clear() {
  raw=$(adb -s "$NSH_SERIAL" shell 'dumpsys window policy' 2>/dev/null) || return 1
  printf '%s\n' "$raw" | tr -d '\r' | grep -q 'showing=false' || return 1
  printf '%s\n' "$raw" | tr -d '\r' | grep -q 'screenState=SCREEN_STATE_ON' || return 1
  return 0
}
ui_guard() {
  [ -z "$real" ] && [ "$cross" = off ] && return 0
  if ! keyguard_clear; then
    echo 'SIGNED_APPVIEW_FLOW skipped keyguard_showing_before_ui' >&2
    exit 70
  fi
  adb -s "$NSH_SERIAL" shell dumpsys activity activities | rg -q "topResumedActivity=.*$app" || {
    echo 'test app not foreground before UI read' >&2
    exit 1
  }
}
package_absent() {
  listed_raw=$(adb -s "$NSH_SERIAL" shell pm list packages -u "$1") || return 1
  [ -z "$(printf '%s' "$listed_raw" | tr -d '\r')" ]
}
for package in "$app" ${peer:+"$peer"}; do
  package_absent "$package" || { echo 'test package already installed or query failed' >&2; exit 1; }
done
input=/tmp/pawko-android-split-handoff-e5a64a
build=${NSH_BUILD:-1}
case "$build" in
  1) PAWKO_FIXTURE_PACKAGE=1afdea3f03a0cc74d57929d00f9c687b2ae09f0cd6fdaa4f9e4ea625c4d1abb3; PAWKO_FIXTURE_SOURCE=6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9; amount_a='成人A 100.00'; amount_b='成人B 100.00'; amount_c='儿童 100.00';;
  2) PAWKO_FIXTURE_PACKAGE=0641842e9c794cdbdf2426fd5733efa22a2c7436b813f0d6279e4d2494166cf2; PAWKO_FIXTURE_SOURCE=4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc; amount_a='成人A 120.00'; amount_b='成人B 120.00'; amount_c='儿童 60.00';;
  *) echo 'NSH_BUILD must be 1 or 2' >&2; exit 1;;
esac
PAWKO_FIXTURE_BUILD=$build
PAWKO_HEALTH_MODE=${NSH_HEALTH:-deny}
PAWKO_REVOKE_AFTER_FIRST=${NSH_REVOKE_TEST:-0}
PAWKO_UPGRADE_TEST=${NSH_UPGRADE_TEST:-0}
FOCUS_TEST=${NSH_FOCUS_TEST:-0}
[ "$FOCUS_TEST" = 0 ] || [ "$PAWKO_HEALTH_MODE:$PAWKO_REVOKE_AFTER_FIRST:$PAWKO_UPGRADE_TEST:$build:$FOCUS_TEST" = observe:0:0:1:1 ]
PAWKO_RUN_ID=$(/usr/bin/uuidgen | tr -d '-')
[ "${#PAWKO_RUN_ID}" = 32 ]
case "$PAWKO_HEALTH_MODE:$PAWKO_REVOKE_AFTER_FIRST:$PAWKO_UPGRADE_TEST:$build" in
  deny:0:0:*|observe:0:0:*|observe:1:0:*|revoke:0:0:*|badpixel:0:0:*|observe:0:1:1) ;;
  *) echo 'invalid health/revoke/upgrade test mode' >&2; exit 1;;
esac
export PAWKO_FIXTURE_PACKAGE PAWKO_FIXTURE_SOURCE PAWKO_FIXTURE_BUILD PAWKO_HEALTH_MODE PAWKO_REVOKE_AFTER_FIRST PAWKO_UPGRADE_TEST PAWKO_RUN_ID
if [ "$cross" != off ]; then
  [ "$PAWKO_HEALTH_MODE:$PAWKO_REVOKE_AFTER_FIRST:$PAWKO_UPGRADE_TEST:$build:$FOCUS_TEST" = observe:0:0:1:0 ]
  export PAWKO_CROSS_MODE="$cross"
fi
if [ "$cross" = equal ]; then
  PAWKO_FIXTURE_PACKAGE=3c00b24a51b040e88467d0d720b5ec36ce5040870961e4a191f63ed1062a08ec
  export PAWKO_FIXTURE_ROOT=e747cdde2af121e8b30aeaaae98d66fed83ed659e2f3dc8a80616001ef7ef8bd
  export PAWKO_N08_V2=d1aaa7ce70968447b1ec94810ca0fd6f23e9f885bffd7c4b69182f0ce5fb1b53
fi
hash() { shasum -a 256 "$1" | cut -d' ' -f1; }
if [ "$cross" != equal ] && [ "$cross" != equal-fresh ] && [ "$cross" != travel ]; then
  [ "$(hash "$input/root.pub")" = bccb3b5293f840b3482bb855cb595e57dac2aadcfcb73d297dcd1a19cffd6306 ]
  [ "$(hash "$input/v$build.nshpkg")" = "$PAWKO_FIXTURE_PACKAGE" ]
  [ "$(hash "$input/verified-$build.js")" = "$PAWKO_FIXTURE_SOURCE" ]
fi
[ "$(hash build/nsh-official/nsh-embed-android.zip)" = 9102f125ad1effbe613f8ba07bb566d066819c179c7f1775907211337ca4e2c8 ]
out=$(mktemp -d "$PWD/build/nsh-split-window.XXXXXXXX")
remote=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-split-window-XXXXXXXX | tr -d '\r')
case "$remote" in /data/local/tmp/pawko-split-window-????????) ;; *) exit 1;; esac
installed=0
peer_installed=0
remove_install() {
  if ! adb -s "$NSH_SERIAL" uninstall "$1" >/dev/null 2>&1; then
    echo 'test uninstall failed' >&2
    [ "$status" -ne 0 ] || status=1
  fi
  if ! package_absent "$1"; then
    echo 'test package remained after uninstall or query failed' >&2
    [ "$status" -ne 0 ] || status=1
  fi
}
cleanup() {
  status=$?
  trap - EXIT HUP INT TERM
  if [ "$peer_installed" = 1 ]; then remove_install "$peer"; fi
  if [ "$installed" = 1 ]; then remove_install "$app"; fi
  if ! adb -s "$NSH_SERIAL" shell rm -r "$remote" >/dev/null 2>&1; then
    echo 'remote scratch cleanup failed' >&2
    [ "$status" -ne 0 ] || status=1
  fi
  if ! rm -r "$out" 2>/dev/null; then
    echo 'host scratch cleanup failed' >&2
    [ "$status" -ne 0 ] || status=1
  fi
  exit "$status"
}
trap cleanup EXIT HUP INT TERM
mkdir -p "$out/src" "$out/runtime/android/release/lib/arm64-v8a" "$out/dex" "$out/outer"
shared=2cc404c27de77d43d5e37f5f142570b38fe910d0
if [ "$cross" = travel ]; then shared=6a87eae56ce4996c3bf22d82186f81567d4ade77; fi
if [ "$first" = 1 ]; then shared=ca6ab0fa5c629dfb0adc177b17061932a2bb2070; fi
if [ "$management" = 1 ]; then shared=15eca78825c745b0ae390bc9236a227ca64041f9; fi
case "$retained" in
  ordinary) shared=cf56c9adb10e36307484cfbd1f02e6d6186beaf5 ;;
  protected) shared=86aaa5aad03254c174354520322292efaaf796cd ;;
esac
if [ "$cross" = offline ]; then shared=6c9e73ce710decaf9355f5781c3033a01e7c0af2; fi
if [ "$cross" = equal ] || [ "$cross" = equal-fresh ]; then shared=8fbe619d3108151d3fc119102bb8379cc75bfb9c; fi
git archive "$shared" personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$out"
if [ "${n06_hot#after-}" != "$n06_hot" ]; then
  hot_pin=bcdb66c90283beec78816dfdaed79ab579787e4a
  [ "$upgrade_hot" = 0 ] || hot_pin=$(git rev-parse '7f64e0f65e78^{commit}')
  echo "N06_HOT_OWNER pin=$hot_pin"
  for source in exclusive.rs page.rs recovery.rs; do
    target="$out/personal/shared/src/$source"
    git show "$hot_pin:personal/shared/src/$source" > "$target"
    echo "N06_HOT_SOURCE name=$source sha256=$(hash "$target")"
  done
fi
cp androidTest/nsh-rust-appview/split.rs "$out/src/lib.rs"
cp androidTest/nsh-rust-appview/health.rs "$out/src/health.rs"
cp androidTest/nsh-rust-appview/outer/App.tsx androidTest/nsh-rust-appview/outer/nsh.json "$out/outer/"
if [ "$cross" = equal ]; then
  python3 -B androidTest/nsh-rust-appview/prepare_equal.py "$out"
elif [ "$cross" = travel ]; then
  : "${NSH_TRAVEL_HANDOFF:?provide the new signed handoff directory}"
  python3 -B androidTest/nsh-rust-appview/prepare_travel.py "$NSH_TRAVEL_HANDOFF" "$out"
  export PAWKO_FIXTURE_ROOT="$(hash "$out/root.pub")" PAWKO_FIXTURE_PACKAGE="$(hash "$out/v1.nshpkg")"
  export PAWKO_N08_V2="$(hash "$out/v2.nshpkg")"
  export PAWKO_FIXTURE_SOURCE="$(cat "$out/source-1.sha256")" PAWKO_TRAVEL_SOURCE_TWO="$(cat "$out/source-2.sha256")"
elif [ "$cross" = equal-fresh ]; then
  python3 -B androidTest/nsh-rust-appview/prepare_equal_fresh.py "$out"
else
  cp "$input/root.pub" "$out/root.pub"
  if [ "$fresh_u" = 0 ]; then cp "$input/v$build.nshpkg" "$out/v1.nshpkg"; fi
  cp "$input/verified-$build.js" "$out/verified-1.js"
fi
if [ "$cross" = offline ] || [ "$cross" = equal ] || [ "$cross" = equal-fresh ] || [ "$cross" = travel ]; then
  cp androidTest/nsh-rust-appview/offline.rs "$out/src/"
  if [ "$cross" = travel ]; then cp androidTest/nsh-rust-appview/travel.rs "$out/src/"; fi
  cp androidTest/nsh-rust-appview/outer/Offline.tsx "$out/outer/App.tsx"
  if [ "$first" = 1 ]; then
    cp androidTest/nsh-rust-appview/first.rs "$out/src/"
    cp androidTest/nsh-rust-appview/outer/First.tsx "$out/outer/App.tsx"
    if [ "$first_recovery" != off ]; then
      cp androidTest/nsh-rust-appview/first_recovery.rs "$out/src/"
      sed "s/__RECOVERY_MODE__/$first_recovery/" androidTest/nsh-rust-appview/outer/FirstRecovery.tsx > "$out/outer/App.tsx"
    fi
    if [ "$upgrade_hot" = 1 ] || [ "$management" = 1 ]; then
      cp androidTest/nsh-rust-appview/n06.rs androidTest/nsh-rust-appview/n06_hot.rs "$out/src/"
      if [ "$management" = 1 ]; then
        cp androidTest/nsh-rust-appview/first_management.rs "$out/src/"
        cp androidTest/nsh-rust-appview/outer/FirstManagement.tsx "$out/outer/App.tsx"
        hot_pin=$shared
        echo "P09_MANAGEMENT_OWNER pin=$shared"
      else
        sed "s/__UPGRADE_HOT_MODE__/$n06_hot/" androidTest/nsh-rust-appview/outer/FirstHot.tsx > "$out/outer/App.tsx"
      fi
      git show "$hot_pin:personal/nsh_split_fixture/view_revocation.rs" > "$out/src/view_revocation.rs"
      echo "N06_HOT_SOURCE name=view_revocation.rs sha256=$(hash "$out/src/view_revocation.rs")"
    fi
    if [ "$management" = 1 ]; then
      git show "$shared:personal/nsh_split_fixture/app_management.rs" > "$out/app_management.rs"
      echo "P09_MANAGEMENT_SOURCE sha256=$(hash "$out/app_management.rs")"
    fi
    python3 -B androidTest/nsh-rust-appview/prepare_first.py "$out"
  elif [ "$n04" = 1 ]; then
    cp androidTest/nsh-rust-appview/n04.rs "$out/src/"
    cp androidTest/nsh-rust-appview/outer/N04.tsx "$out/outer/App.tsx"
  elif [ "$n06" = 1 ]; then
    cp androidTest/nsh-rust-appview/n06.rs "$out/src/"
    cp androidTest/nsh-rust-appview/outer/N06.tsx "$out/outer/App.tsx"
    if [ "$n06_live" = 1 ]; then
      cp androidTest/nsh-rust-appview/n06_hot.rs "$out/src/"
      cp androidTest/nsh-rust-appview/outer/N06Hot.tsx "$out/outer/App.tsx"
      if [ "${n06_hot#after-}" != "$n06_hot" ]; then
        git show "$hot_pin:personal/nsh_split_fixture/view_revocation.rs" > "$out/src/view_revocation.rs"
        echo "N06_HOT_SOURCE name=view_revocation.rs sha256=$(hash "$out/src/view_revocation.rs")"
      fi
    fi
  fi
elif [ "$cross" != off ]; then
  [ "$(hash "$input/v2.nshpkg")" = 0641842e9c794cdbdf2426fd5733efa22a2c7436b813f0d6279e4d2494166cf2 ]
  [ "$(hash "$input/verified-2.js")" = 4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc ]
  if [ "$fresh_u" = 0 ]; then cp "$input/v2.nshpkg" "$out/"; fi
  cp "$input/verified-2.js" "$out/"
  cp androidTest/nsh-rust-appview/cross.rs "$out/src/"
  cp androidTest/nsh-rust-appview/outer/Cross.tsx "$out/outer/App.tsx"
fi
if [ "$retained" != off ]; then
  cp androidTest/nsh-rust-appview/retained.rs "$out/src/"
  sed -e "s/__RETAINED_MODE__/$retained/" -e "s/__STOP_PREVIEW_MODE__/$stop_preview/" \
    -e "s/__REPLY_LOSS_MODE__/$reply_loss/" \
    androidTest/nsh-rust-appview/outer/Retained.tsx > "$out/outer/App.tsx"
  if [ "$stop_preview" != off ]; then
    cp androidTest/nsh-rust-appview/n06.rs "$out/src/"
  fi
  retained_adapter=299549fa326c05e486f74fe01ab9c7a25e488a1c
  git show "$shared:personal/nsh_split_fixture/app_management.rs" > "$out/app_retained.rs"
  if [ "$stop_preview" = fixed ]; then
    git diff "$retained_adapter^" "$retained_adapter" -- personal/nsh_split_fixture/app_management.rs > "$out/preview.patch"
    patch -s -t -F 0 "$out/app_retained.rs" "$out/preview.patch"
    echo "P09_STOP_PREVIEW_FIX pin=$retained_adapter"
  fi
  echo "P09_RETAINED_OWNER mode=$retained pin=$shared adapter_sha256=$(hash "$out/app_retained.rs")"
  python3 -B androidTest/nsh-rust-appview/prepare_retained.py "$out"
fi
cp build/nsh-mac-source/Cargo.lock "$out/Cargo.lock"
cat > "$out/Cargo.toml" <<MANIFEST
[package]
name = "pawko-official-appview-probe"
version = "0.1.0"
edition = "2024"
[lib]
crate-type = ["cdylib"]
[features]
cross = []
fresh-cross = ["cross"]
offline = []
equal = ["offline"]
travel = ["offline"]
protected-first = ["travel", "pawko-personal-shared/experimental-build-activation"]
first-recovery = ["protected-first"]
n04 = ["travel"]
n06 = ["travel"]
n06-hot = ["n06"]
n06-hot-fixed = ["n06-hot"]
protected-hot = ["protected-first", "n06-hot-fixed"]
protected-management = ["protected-hot"]
retained-app = ["travel", "pawko-personal-shared/experimental-build-activation"]
retained-protected = ["retained-app", "protected-first"]
retained-preview = ["retained-app", "n06"]
[dependencies]
nsh = { package = "nsh-platform-android", path = "$PWD/build/nsh-mac-source/crates/nsh-platform-android", default-features = false, features = ["js"] }
nsh-core = { path = "$PWD/build/nsh-mac-source/crates/nsh-core" }
nsh-engine = { path = "$PWD/build/nsh-mac-source/crates/nsh-engine", default-features = false, features = ["js-core"] }
pawko-personal-shared = { path = "personal/shared" }
pawko-personal-trust = { path = "personal/trust" }
nsh-package = "=0.11.1"
serde_json = "1"
sha2 = "=0.10.9"
rusqlite = { version = "=0.32.1", features = ["bundled"] }
log = "0.4"
MANIFEST
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
sdk=/Users/gouzi/Library/Android/sdk
ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
jdk=/Library/Java/JavaVirtualMachines/jdk-17.0.5.jdk/Contents/Home
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$PWD/build/nsh-headless-android.hNf9t8/target" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang" CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android="--target=aarch64-linux-android30 --sysroot=$ndk/sysroot"
sandbox='(version 1)(allow default)(deny network*)'
if [ "$n06" = 1 ] || [ "$upgrade_hot" = 1 ] || [ "$management" = 1 ] || [ "$stop_preview" != off ]; then
  signer=personal/evidence/task-e5a64a8617dd/android_signer
  git archive "$shared" "$signer/Cargo.toml" "$signer/Cargo.lock" | tar -xf - -C "$out"
  mkdir "$out/$signer/src"
  cp androidTest/nsh-rust-appview/sign_n06.rs "$out/$signer/src/main.rs"
  /usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked \
    --manifest-path "$out/$signer/Cargo.toml" --target-dir "$out/host-target"
  /usr/bin/sandbox-exec -p "$sandbox" "$out/host-target/debug/pawko-handoff-signer" "$out" "$out/n06"
  cp "$out/n06/"* "$out/"
  export PAWKO_FIXTURE_ROOT="$(hash "$out/root.pub")" PAWKO_FIXTURE_PACKAGE="$(hash "$out/v1.nshpkg")"
  export PAWKO_N08_V2="$(hash "$out/v2.nshpkg")" PAWKO_N06_EXPANDED="$(hash "$out/expanded.nshpkg")"
  /usr/bin/sandbox-exec -p "$sandbox" build/nsh-official/nsh/bin/nsh verify "$out/expanded.nshpkg" --offline --root "$out/root.pub"
fi
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" metadata --offline --format-version 1 --filter-platform aarch64-linux-android --manifest-path "$out/Cargo.toml" > "$out/metadata.json"
features=
if [ "$cross" = travel ]; then
  features=travel
  [ "$first" = 0 ] || features=protected-first
  [ "$first_recovery" = off ] || features=first-recovery
  [ "$n04" = 0 ] || features=n04
  [ "$n06" = 0 ] || features=n06
  [ "$upgrade_hot" = 0 ] || features=protected-hot
  [ "$management" = 0 ] || features=protected-management
  case "$retained" in
    ordinary) features=retained-app ;;
    protected) features=retained-protected ;;
  esac
  [ "$stop_preview" = off ] || features=retained-preview
  if [ "$n06_live" = 1 ]; then
    case "$n06_hot" in before-*) features=n06-hot ;; after-*) features=n06-hot-fixed ;; esac
  fi
elif [ "$cross" = offline ]; then
  features=offline
  python3 androidTest/nsh-rust-appview/prepare_offline.py "$input" "$out"
elif [ "$fresh_u" = 1 ]; then
  features=fresh-cross
  python3 -B androidTest/nsh-rust-appview/prepare_offline.py "$input" "$out" --inflight
elif [ "$cross" = equal-fresh ]; then
  features=equal
fi
if [ "$cross" = offline ] || [ "$cross" = equal-fresh ] || [ "$fresh_u" = 1 ]; then
  /usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --manifest-path "$out/signer/Cargo.toml" --target-dir "$out/host-target"
  /usr/bin/sandbox-exec -p "$sandbox" "$out/host-target/debug/pawko-handoff-signer" "$out" "$out/round"
  chmod u+w "$out/round"
  cp -f "$out/round/"* "$out/"
  export PAWKO_FIXTURE_ROOT="$(hash "$out/root.pub")" PAWKO_FIXTURE_PACKAGE="$(hash "$out/v1.nshpkg")" PAWKO_N08_V2="$(hash "$out/v2.nshpkg")"
  if [ "$fresh_u" = 1 ]; then
    export PAWKO_INFLIGHT_V2="$PAWKO_N08_V2"
    [ "$(hash "$out/verified-1.js")" = "$PAWKO_FIXTURE_SOURCE" ]
    [ "$(hash "$out/verified-2.js")" = "$(hash "$input/verified-2.js")" ]
  fi
  echo "FRESH_SIGNED_ROUND root=$PAWKO_FIXTURE_ROOT package1=$PAWKO_FIXTURE_PACKAGE package2=$PAWKO_N08_V2"
elif [ "$cross" = equal ]; then features=equal
elif [ "$cross" != off ] && [ "$cross" != travel ]; then features=cross; fi
export NSH_P09_STOP_PREVIEW="$stop_preview"
export NSH_P09_REPLY_LOSS="$reply_loss"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked --features "$features" --target aarch64-linux-android --manifest-path "$out/Cargo.toml"
"$ndk/bin/llvm-strip" --strip-debug -o "$out/runtime/android/release/lib/arm64-v8a/libnsh.so" "$CARGO_TARGET_DIR/aarch64-linux-android/debug/libpawko_official_appview_probe.so"
. tools/nsh-test-apk.inc.sh
if [ "$n03" = 1 ]; then
  mkdir -p "$out/peer/dex"
  cp -R "$out/outer" "$out/runtime" "$out/peer/"
  (out="$out/peer"; app="$peer"; . tools/nsh-test-apk.inc.sh)
fi
if [ "$cross" != off ]; then
  /usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" tree --locked --offline --features "$features" --target aarch64-linux-android --manifest-path "$out/Cargo.toml" -e normal,build --prefix none > "$out/selected.tree"
  rg '^(jni|jni-sys|nsh-platform-android|nsh-core|nsh-engine|nsh-package|pawko-personal-trust|pawko-personal-shared) v' "$out/selected.tree" | cut -d' ' -f1,2 | sort -u
  "$ndk/bin/llvm-readelf" -d "$out/runtime/android/release/lib/arm64-v8a/libnsh.so" | rg 'NEEDED'
  for pkg in "$out/v1.nshpkg" "$out/v2.nshpkg"; do
    /usr/bin/sandbox-exec -p "$sandbox" build/nsh-official/nsh/bin/nsh verify "$pkg" --root "$out/root.pub"
  done
  echo "SIGNED_APPVIEW_APK sha256=$(hash "$out/test.apk") size=$(stat -f %z "$out/test.apk") permissions=$(tr '\n' ' ' < "$out/permissions")"
  audit_apk() {
    python3 -B - "$1" <<'PYAUDIT'
import hashlib, sys, zipfile
from pathlib import Path
out = Path(sys.argv[1])
files = {"classes.dex": out / "dex/classes.dex", "lib/arm64-v8a/libnsh.so": out / "runtime/android/release/lib/arm64-v8a/libnsh.so"}
with zipfile.ZipFile(out / "test.apk") as apk:
    code = [n for n in apk.namelist() if n.endswith((".dex", ".so", ".class", ".jar"))]
    if sorted(code) != sorted(files) or any(apk.read(k) != v.read_bytes() for k, v in files.items()):
        raise SystemExit("unexpected signed probe executable contents")
    for name in [*files, "assets/nsh/bundle.nshc"]:
        print("SIGNED_ARTIFACT", name, hashlib.sha256(apk.read(name)).hexdigest())
PYAUDIT
  }
  audit_apk "$out"
  if [ "$n03" = 1 ]; then
    audit_apk "$out/peer"
    cmp "$out/dex/classes.dex" "$out/peer/dex/classes.dex"
    cmp "$out/runtime/android/release/lib/arm64-v8a/libnsh.so" "$out/peer/runtime/android/release/lib/arm64-v8a/libnsh.so"
    echo "N03_APKS DEX_equal=1 native_host_equal=1 A=$(hash "$out/test.apk") B=$(hash "$out/peer/test.apk")"
  fi
  phone_now=$(adb -s "$NSH_SERIAL" shell date +%s 2>/dev/null | tr -d '\r') || { echo 'device time query failed' >&2; exit 1; }
  case "$phone_now" in
    ''|*[!0-9]*) echo 'invalid device time' >&2; exit 1 ;;
  esac
  set -- "$out/v1.nshpkg" "$out/v2.nshpkg"
  if [ "$n06" = 1 ] || [ "$upgrade_hot" = 1 ] || [ "$management" = 1 ] || [ "$stop_preview" != off ]; then set -- "$@" "$out/expanded.nshpkg"; fi
  python3 -B - "$phone_now" "$@" <<'PYCERT'
import base64, json, struct, sys, time
phone_now = int(sys.argv[1])
for name in sys.argv[2:]:
    raw = open(name, "rb").read()
    size, = struct.unpack_from("<I", raw, 8)
    header = json.loads(raw[12:12 + size])
    cert = json.loads(base64.b64decode(header["certificate"]["body"]))
    start, end = int(cert["notBefore"]), int(cert["notAfter"])
    host_now = int(time.time())
    if not (start <= host_now <= end):
        raise SystemExit(f"certificate expired or not yet valid on host: {name} not_before={start} not_after={end} host_unix={host_now}")
    if not (start <= phone_now <= end):
        raise SystemExit(f"certificate expired or not yet valid on device: {name} not_before={start} not_after={end} phone_unix={phone_now}")
    print(f"SIGNED_CERT {name.rsplit('/', 1)[-1]} not_before={start} not_after={end} host_unix={host_now} phone_unix={phone_now} app={header['app']['id']} build={header['app']['build']}")
PYCERT
  if [ -n "$real" ]; then
    adb -s "$NSH_SERIAL" shell input keyevent 224 >/dev/null 2>&1 || true
    sleep 1
  fi
  if ! keyguard_clear; then echo 'SIGNED_APPVIEW_FLOW skipped keyguard_showing_before_install'; exit 70; fi
  echo "SIGNED_APPVIEW_KEYGUARD clear=1 screen_on=1"
fi
for package in "$app" ${peer:+"$peer"}; do
  package_absent "$package" || { echo 'test package appeared before install or query failed' >&2; exit 1; }
done
adb -s "$NSH_SERIAL" install --no-incremental "$out/test.apk"
installed=1
if [ "$n03" = 1 ]; then
  adb -s "$NSH_SERIAL" install --no-incremental "$out/peer/test.apk"
  peer_installed=1
fi
echo "SIGNED_APPVIEW_INSTALL $(adb -s "$NSH_SERIAL" shell dumpsys package "$app" | grep -E 'versionName=|versionCode=|minSdk=|targetSdk=|userId=|codePath=' | head -8 | tr -d '\r' | tr '\n' ' ')"
echo "SIGNED_APPVIEW_GRANTS $(adb -s "$NSH_SERIAL" shell dumpsys package "$app" | grep -E 'android.permission|grantedPermissions' | head -8 | tr -d '\r' | tr '\n' ' ')"
if [ "$cross" != off ] && ! keyguard_clear; then echo 'SIGNED_APPVIEW_FLOW skipped keyguard_showing_before_start'; exit 70; fi
adb -s "$NSH_SERIAL" shell am start -n "$app/com.longbridge.nsh.AppActivity"
if [ "$cross" != off ]; then
  j=0
  while :; do
    j=$((j+1)); [ "$j" -le 30 ] || { echo 'SIGNED_APPVIEW_FOREGROUND_TIMEOUT'; exit 1; }
    if [ -n "$(adb -s "$NSH_SERIAL" shell pidof "$app" | tr -d '\r')" ] && adb -s "$NSH_SERIAL" shell dumpsys activity activities | rg -q "topResumedActivity=.*$app" && keyguard_clear; then break; fi
    sleep 0.5
  done
  echo "SIGNED_APPVIEW_FOREGROUND app=$app pid=$(adb -s "$NSH_SERIAL" shell pidof "$app" | tr -d '\r') keyguard=clear top_resumed=1"
fi
if [ "$first" = 1 ]; then
  export NSH_N01_FIRST=1 NSH_N01_RECOVERY="$first_recovery" NSH_N06_HOT="$n06_hot" PAWKO_TRAVEL_APK_SHA="$(hash "$out/test.apk")"
  export NSH_P09_MANAGEMENT="$management"
  export NSH_P09_RETAINED="$retained"
  pid=$(adb -s "$NSH_SERIAL" shell pidof "$app" | tr -d '\r')
  python3 -B androidTest/nsh-rust-appview/drive_first.py "$NSH_SERIAL" "$app" "$remote" "$pid" "$PAWKO_RUN_ID" "$cross"
  exit 0
fi
export NSH_P09_RETAINED="$retained"
i=0
while :; do
  i=$((i+1)); [ "$i" -le 15 ] || { echo 'PAGE_TIMEOUT'; exit 1; }
  if [ "$cross" = travel ]; then
    travel_pid=$(adb -s "$NSH_SERIAL" shell pidof "$app" | tr -d '\r')
    case "$travel_pid" in ''|*[!0-9]*) exit 1 ;; esac
    travel_panic=$(adb -s "$NSH_SERIAL" logcat -d --pid "$travel_pid" | rg "N01_PANIC .*run=$PAWKO_RUN_ID" || :)
    if [ -n "$travel_panic" ]; then printf '%s\n' "$travel_panic"; exit 1; fi
  fi
  ui_guard
  adb -s "$NSH_SERIAL" shell uiautomator dump "$remote/ui.xml" >/dev/null
  adb -s "$NSH_SERIAL" shell cat "$remote/ui.xml" > "$out/ui.xml"
  if [ "$PAWKO_HEALTH_MODE" = revoke ]; then
    if rg -q '旅行分账' "$out/ui.xml"; then break; fi
  elif rg -q "$amount_a" "$out/ui.xml" && rg -q "$amount_b" "$out/ui.xml" && rg -q "$amount_c" "$out/ui.xml"; then break; fi
  sleep 1
done
if [ "$PAWKO_HEALTH_MODE" != revoke ]; then
  if [ "$cross" = offline ] || [ "$cross" = equal ] || [ "$cross" = equal-fresh ] || [ "$cross" = travel ]; then
    :
  elif [ -n "$real" ]; then
    rg -q 'content-desc="成人A weight"[^>]*bounds="\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]"' "$out/ui.xml"
  else
    rg -q 'content-desc="成人A weight"[^>]*bounds="\[735,676\]\[761,697\]"' "$out/ui.xml"
  fi
fi
adb -s "$NSH_SERIAL" shell dumpsys activity activities | rg -q "topResumedActivity=.*$app"
adb -s "$NSH_SERIAL" shell dumpsys window windows > "$out/window.txt"
python3 - "$out/window.txt" "$app" <<'PYWINDOW'
import re, sys
text = open(sys.argv[1]).read()
match = re.search(r"Window #\d+ Window\{[^}]*" + re.escape(sys.argv[2]) + r"/[^\n]*.*?(?=\n  Window #|\Z)", text, re.S)
assert match, "test Activity window absent"
for value in ("mViewVisibility=0x0", "mHasSurface=true", "mDrawState=HAS_DRAWN", "isOnScreen=true"):
    assert value in match.group(), "test Activity window missing " + value
print("SYSTEM_ACTIVITY_WINDOW_VISIBLE_AND_DRAWN")
PYWINDOW
pid=$(adb -s "$NSH_SERIAL" shell pidof "$app" | tr -d '\r')
if [ "$cross" = travel ]; then
  apk_path=$(adb -s "$NSH_SERIAL" shell pm path "$app" | tr -d '\r')
  case "$apk_path" in package:/data/app/*/base.apk) ;; *) exit 1 ;; esac
  apk_sha=$(hash "$out/test.apk")
  export PAWKO_TRAVEL_APK_SHA="$apk_sha"
  echo "N01_INSTALLED_APK sha256=$apk_sha"
  if [ "$n03" = 1 ]; then
    export NSH_N03_PROBE=1 PAWKO_N03_PEER_SHA="$(hash "$out/peer/test.apk")"
    python3 -B androidTest/nsh-rust-appview/drive_n03.py "$NSH_SERIAL" "$app" "$remote" "$pid" "$PAWKO_RUN_ID" "$cross"
  elif [ "$n06_live" = 1 ]; then
    NSH_N06_HOT="$n06_hot" python3 -B androidTest/nsh-rust-appview/drive_n06_hot.py "$NSH_SERIAL" "$app" "$remote" "$pid" "$PAWKO_RUN_ID" "$cross"
  else
    python3 -B androidTest/nsh-rust-appview/drive_travel.py "$NSH_SERIAL" "$app" "$remote" "$pid" "$PAWKO_RUN_ID" "$cross"
  fi
  exit 0
elif [ "$cross" = offline ] || [ "$cross" = equal ] || [ "$cross" = equal-fresh ]; then
  driver_mode=equal
  [ "$cross" = offline ] && driver_mode=offline
  python3 -B androidTest/nsh-rust-appview/drive_offline.py "$NSH_SERIAL" "$app" "$remote" "$pid" "$PAWKO_RUN_ID" "$driver_mode"
  if [ "$cross" = equal-fresh ]; then
    echo "FRESH_SIGNED_EQUAL_ROUND_OK root=$PAWKO_FIXTURE_ROOT package1=$PAWKO_FIXTURE_PACKAGE package2=$PAWKO_N08_V2"
  fi
  exit 0
elif [ "$cross" != off ]; then
  python3 -B androidTest/nsh-rust-appview/drive_cross.py "$NSH_SERIAL" "$app" "$remote" "$pid" "$PAWKO_RUN_ID" "$cross"
elif [ "$PAWKO_HEALTH_MODE" = badpixel ]; then
  i=0
  while :; do
    i=$((i+1)); [ "$i" -le 20 ] || { echo PIXEL_FAILURE_TIMEOUT; exit 1; }
    if adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_PIXEL_FAILURE_UNCONFIRMED_NO_DRAFT' | rg -q "run=$PAWKO_RUN_ID"; then break; fi
    sleep 1
  done
  adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_PIXEL_(REQUEST_DENIED|FAILURE_UNCONFIRMED_NO_DRAFT)' | rg "run=$PAWKO_RUN_ID"
  if adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY|SYNTHETIC_UPDATE_READBACK' | rg -q "run=$PAWKO_RUN_ID"; then exit 1; fi
elif [ "$PAWKO_HEALTH_MODE" = revoke ]; then
  i=0
  while :; do
    i=$((i+1)); [ "$i" -le 20 ] || { echo REVOKED_HEALTH_TIMEOUT; exit 1; }
    if adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_REVOKED_START_ZERO_DRAFT' | rg -q "run=$PAWKO_RUN_ID"; then break; fi
    sleep 1
  done
  adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_(START_REVOKED_BEFORE_PIXEL|HEALTH_DENIED|REVOKED_START_ZERO_DRAFT)'
  if adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg -q 'SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY|SYNTHETIC_UPDATE_READBACK'; then exit 1; fi
elif [ "$PAWKO_HEALTH_MODE" = observe ]; then
  i=0
  while :; do
    i=$((i+1)); [ "$i" -le 20 ] || { echo VIEW_HEALTH_TIMEOUT; exit 1; }
    if adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY' | rg -q "run=$PAWKO_RUN_ID"; then break; fi
    sleep 1
  done
  adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY'
  adb -s "$NSH_SERIAL" shell input tap 430 686
  i=0
  while :; do
    i=$((i+1)); [ "$i" -le 15 ] || { echo UPDATE_TIMEOUT; exit 1; }
    adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_UPDATE_READBACK' | rg "run=$PAWKO_RUN_ID" > "$out/updates" || true
    if [ -s "$out/updates" ]; then break; fi
    sleep 1
  done
  cat "$out/updates"
  [ "$(wc -l < "$out/updates" | tr -d ' ')" = 1 ]
  rg -q 'count=1' "$out/updates"
  ui_guard
  adb -s "$NSH_SERIAL" shell uiautomator dump "$remote/ui.xml" >/dev/null
  adb -s "$NSH_SERIAL" shell cat "$remote/ui.xml" > "$out/ui-after.xml"
  if rg -q 'Update denied' "$out/ui-after.xml"; then echo UPDATE_DENIED; exit 1; fi
  if [ "$build" = 1 ]; then
    rg -q 'weights=\[6,10,10\] amounts=\[6923,11539,11538\]' "$out/updates"
    for value in '成人A 69.23' '成人B 115.39' '儿童 115.38'; do rg -q "$value" "$out/ui-after.xml"; done
    python3 - "$out/ui.xml" "$out/ui-after.xml" <<'PYGRAPH'
import re, sys, xml.etree.ElementTree as ET
def width(path):
    nodes = [n for n in ET.parse(path).iter('node') if n.get('content-desc') == '成人A graph']
    assert len(nodes) == 1
    nums = [int(n) for n in re.findall(r'\d+', nodes[0].get('bounds', ''))]
    assert len(nums) == 4
    return nums[2] - nums[0]
before, after = map(width, sys.argv[1:])
assert before > 0 and after > 0 and before != after
print(f'SYNTHETIC_GRAPH_WIDTH {before}->{after}')
PYGRAPH
  fi
  if [ "$FOCUS_TEST" = 1 ]; then
    adb -s "$NSH_SERIAL" shell input keyevent KEYCODE_HOME
    i=0
    while :; do
      i=$((i+1)); [ "$i" -le 15 ] || { echo FOCUS_LOSS_TIMEOUT; exit 1; }
      if adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_FOCUS_LOSS_DISABLED' | rg -q "run=$PAWKO_RUN_ID"; then break; fi
      sleep 1
    done
    adb -s "$NSH_SERIAL" shell am start --activity-reorder-to-front -n "$app/com.longbridge.nsh.AppActivity"
    [ "$(adb -s "$NSH_SERIAL" shell pidof "$app" | tr -d '\r')" = "$pid" ]
    i=0
    while :; do
      i=$((i+1)); [ "$i" -le 15 ] || { echo FOCUS_RETURN_TIMEOUT; exit 1; }
      ui_guard
      adb -s "$NSH_SERIAL" shell uiautomator dump "$remote/ui.xml" >/dev/null
      adb -s "$NSH_SERIAL" shell cat "$remote/ui.xml" > "$out/ui-focus.xml"
      if rg -q '成人A 69.23' "$out/ui-focus.xml"; then break; fi
      sleep 1
    done
    adb -s "$NSH_SERIAL" shell input tap 200 686
    ui_guard
    adb -s "$NSH_SERIAL" shell uiautomator dump "$remote/ui.xml" >/dev/null
    adb -s "$NSH_SERIAL" shell cat "$remote/ui.xml" > "$out/ui-focus-denied.xml"
    rg -q 'Update denied' "$out/ui-focus-denied.xml"
    for value in '成人A 69.23' '成人B 115.39' '儿童 115.38'; do rg -q "$value" "$out/ui-focus-denied.xml"; done
    [ "$(adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_UPDATE_READBACK' | rg -c "run=$PAWKO_RUN_ID")" = 1 ]
    printf '%s\n' 'SYNTHETIC_FOCUS_LOSS_OLD_VIEW_DENIED_NO_EXTRA_WRITE'
  fi
  if [ "$PAWKO_REVOKE_AFTER_FIRST" = 1 ]; then
    adb -s "$NSH_SERIAL" shell input tap 200 686
    i=0
    while :; do
      i=$((i+1)); [ "$i" -le 15 ] || { echo REVOKE_TIMEOUT; exit 1; }
      if adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_INFLIGHT_REVOKE_DENIED_SAVED_UNCHANGED' | rg -q "run=$PAWKO_RUN_ID"; then break; fi
      sleep 1
    done
    ui_guard
    adb -s "$NSH_SERIAL" shell uiautomator dump "$remote/ui.xml" >/dev/null
    adb -s "$NSH_SERIAL" shell cat "$remote/ui.xml" > "$out/ui-revoked.xml"
    rg -q 'Update denied' "$out/ui-revoked.xml"
    adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_INFLIGHT_REVOKE_DENIED_SAVED_UNCHANGED'
    [ "$(adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg -c 'SYNTHETIC_UPDATE_READBACK')" = 1 ]
  fi
else
  if [ -n "$real" ]; then
    ui_guard
  fi
  adb -s "$NSH_SERIAL" shell input swipe 748 686 430 686 500
  ui_guard
  adb -s "$NSH_SERIAL" shell uiautomator dump "$remote/ui.xml" >/dev/null
  adb -s "$NSH_SERIAL" shell cat "$remote/ui.xml" > "$out/ui-after.xml"
  rg -q 'Update denied' "$out/ui-after.xml"
  for value in "$amount_a" "$amount_b" "$amount_c"; do rg -q "$value" "$out/ui-after.xml"; done
  adb -s "$NSH_SERIAL" logcat -d --pid "$pid" | rg 'SYNTHETIC_UNCONFIRMED_UPDATE_REJECTED_NO_DRAFT'
fi
if [ "$PAWKO_UPGRADE_TEST" = 1 ]; then
  adb -s "$NSH_SERIAL" shell am force-stop "$app"
  [ -z "$(adb -s "$NSH_SERIAL" shell pidof "$app" | tr -d '\r')" ]
  PAWKO_FIXTURE_BUILD=2
  PAWKO_FIXTURE_PACKAGE=0641842e9c794cdbdf2426fd5733efa22a2c7436b813f0d6279e4d2494166cf2
  PAWKO_FIXTURE_SOURCE=4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc
  export PAWKO_FIXTURE_BUILD PAWKO_FIXTURE_PACKAGE PAWKO_FIXTURE_SOURCE
  [ "$(hash "$input/v2.nshpkg")" = "$PAWKO_FIXTURE_PACKAGE" ]
  [ "$(hash "$input/verified-2.js")" = "$PAWKO_FIXTURE_SOURCE" ]
  rm "$out/v1.nshpkg" "$out/verified-1.js"
  cp "$input/v2.nshpkg" "$out/v1.nshpkg"
  cp "$input/verified-2.js" "$out/verified-1.js"
  /usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked --target aarch64-linux-android --manifest-path "$out/Cargo.toml"
  cp "$CARGO_TARGET_DIR/aarch64-linux-android/debug/libpawko_official_appview_probe.so" "$out/runtime/android/release/lib/arm64-v8a/libnsh.so"
  env NSH_RUNTIME="$out/runtime" ANDROID_HOME="$sdk" JAVA_HOME="$jdk" PATH="$jdk/bin:/usr/bin:/bin:/usr/sbin:/sbin" NSH_KEYSTORE_PASSWORD=android /usr/bin/sandbox-exec -p "$sandbox" \
    build/nsh-official/nsh/bin/nsh package "$out/outer" --offline --target android --abi arm64-v8a --id "$app" --name PawkoSplitUpgrade \
    --keystore "$out/test.keystore" --key-alias androiddebugkey --out "$out/pkg"
  sed -e "s/com.example.pawkosplitrustprobe2/$app/" -e 's/android:versionCode="1"/android:versionCode="2"/' androidTest/nsh-rust-appview/AndroidManifest.xml > "$out/manifest2.xml"
  "$sdk/build-tools/35.0.0/aapt2" link -I "$sdk/platforms/android-35/android.jar" --manifest "$out/manifest2.xml" -o "$out/unsigned2.apk"
  python3 - "$out/pkg/PawkoSplitUpgrade.apk" "$out/unsigned2.apk" <<'PYUPGRADE'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as source, zipfile.ZipFile(sys.argv[2], 'a', compression=zipfile.ZIP_DEFLATED) as target:
    for name in ('classes.dex', 'lib/arm64-v8a/libnsh.so', 'assets/nsh/bundle.nshc', 'assets/nsh/app.json'):
        target.writestr(name, source.read(name))
PYUPGRADE
  JAVA_HOME="$jdk" "$sdk/build-tools/35.0.0/apksigner" sign --ks "$out/test.keystore" --ks-pass pass:android --ks-key-alias androiddebugkey --out "$out/test2.apk" "$out/unsigned2.apk"
  JAVA_HOME="$jdk" "$sdk/build-tools/35.0.0/apksigner" verify --verbose "$out/test2.apk"
  "$sdk/build-tools/35.0.0/aapt2" dump permissions "$out/test2.apk" > "$out/permissions2"
  if rg -q '^uses-permission:' "$out/permissions2"; then exit 1; fi
  adb -s "$NSH_SERIAL" install -r "$out/test2.apk"
  adb -s "$NSH_SERIAL" shell am start -n "$app/com.longbridge.nsh.AppActivity"
  i=0
  while :; do
    i=$((i+1)); [ "$i" -le 20 ] || { echo UPGRADE_PAGE_TIMEOUT; exit 1; }
    newpid=$(adb -s "$NSH_SERIAL" shell pidof "$app" | tr -d '\r')
    if [ -n "$newpid" ] && [ "$newpid" != "$pid" ] && adb -s "$NSH_SERIAL" logcat -d --pid "$newpid" | rg 'SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY' | rg -q "run=$PAWKO_RUN_ID"; then break; fi
    sleep 1
  done
  adb -s "$NSH_SERIAL" logcat -d --pid "$newpid" | rg 'SYNTHETIC_UPGRADE_EXISTING_INPUT_VERIFIED|SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY'
  ui_guard
  adb -s "$NSH_SERIAL" shell uiautomator dump "$remote/ui.xml" >/dev/null
  adb -s "$NSH_SERIAL" shell cat "$remote/ui.xml" > "$out/ui-upgrade.xml"
  for value in '成人A 69.23' '成人B 115.39' '儿童 115.38'; do rg -q "$value" "$out/ui-upgrade.xml"; done
  adb -s "$NSH_SERIAL" shell input tap 200 686
  i=0
  while :; do
    i=$((i+1)); [ "$i" -le 15 ] || { echo UPGRADE_UPDATE_TIMEOUT; exit 1; }
    adb -s "$NSH_SERIAL" logcat -d --pid "$newpid" | rg 'SYNTHETIC_UPDATE_READBACK' | rg "run=$PAWKO_RUN_ID" > "$out/updates2" || true
    if [ -s "$out/updates2" ]; then break; fi
    sleep 1
  done
  cat "$out/updates2"
  [ "$(wc -l < "$out/updates2" | tr -d ' ')" = 1 ]
  rg -q 'count=1' "$out/updates2"
  pid=$newpid
  printf '%s\n' 'SYNTHETIC_SAME_INSTALL_UPGRADE_RETAINED_AND_WROTE_ONCE'
fi
adb -s "$NSH_SERIAL" shell am force-stop "$app"
if [ "$cross" != off ] && ! keyguard_clear; then echo 'SIGNED_APPVIEW_FLOW skipped keyguard_showing_before_restart'; exit 70; fi
adb -s "$NSH_SERIAL" shell am start -n "$app/com.longbridge.nsh.AppActivity"
i=0
while :; do
  i=$((i+1)); [ "$i" -le 15 ] || { echo 'RESTART_TIMEOUT'; exit 1; }
  newpid=$(adb -s "$NSH_SERIAL" shell pidof "$app" | tr -d '\r')
  if [ -n "$newpid" ] && [ "$newpid" != "$pid" ] && adb -s "$NSH_SERIAL" logcat -d --pid "$newpid" | rg 'SYNTHETIC_EXISTING_INSTALL_START_DENIED' | rg -q "run=$PAWKO_RUN_ID"; then break; fi
  sleep 1
done
if [ "$cross" != off ]; then
  j=0
  while :; do
    j=$((j+1)); [ "$j" -le 30 ] || { echo 'SIGNED_APPVIEW_RESTART_FOREGROUND_TIMEOUT'; exit 1; }
    if adb -s "$NSH_SERIAL" shell dumpsys activity activities | rg -q "topResumedActivity=.*$app" && keyguard_clear; then break; fi
    sleep 0.5
  done
  echo "SIGNED_APPVIEW_RESTART_FOREGROUND app=$app pid=$newpid keyguard=clear top_resumed=1"
fi
ui_guard
adb -s "$NSH_SERIAL" shell uiautomator dump "$remote/ui.xml" >/dev/null
adb -s "$NSH_SERIAL" shell cat "$remote/ui.xml" > "$out/ui-restart.xml"
if rg -q '旅行分账|Ready|成人A 100.00|成人A 120.00' "$out/ui-restart.xml"; then echo 'UNEXPECTED_RESTART_PAGE'; exit 1; fi
adb -s "$NSH_SERIAL" logcat -d --pid "$newpid" | rg 'SYNTHETIC_RESTART_AUDIT' | rg "run=$PAWKO_RUN_ID" > "$out/restart-audit"
cat "$out/restart-audit"
if [ "$cross" != off ]; then
  rg -q 'count=1 weights=\[4,10,10\]' "$out/restart-audit"
elif [ "$PAWKO_UPGRADE_TEST" = 1 ]; then
  rg -q 'count=1 weights=\[3,10,10\]' "$out/restart-audit"
elif [ "$PAWKO_HEALTH_MODE" = observe ]; then
  if [ "$build" = 1 ]; then rg -q 'count=1 weights=\[6,10,10\]' "$out/restart-audit"; fi
else
  rg -q 'count=0 weights=null' "$out/restart-audit"
fi
if adb -s "$NSH_SERIAL" logcat -d --pid "$newpid" | rg 'SYNTHETIC_UPDATE_READBACK' | rg -q "run=$PAWKO_RUN_ID"; then echo 'UNEXPECTED_RESTART_WRITE'; exit 1; fi
if [ "$cross" != off ]; then
  printf 'SIGNED_APPVIEW_CROSS_%s_RESTART_NO_REPLAY_OK\n' "$cross"
else
  printf 'SIGNED_APPVIEW_BUILD_%s_MODE_%s_RESTART_OK\n' "$build" "$PAWKO_HEALTH_MODE"
fi
