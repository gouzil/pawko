#!/bin/sh
set -eu

. "$(dirname -- "$0")/android-shell-common.sh"

trap cleanup_nsh_patches EXIT HUP INT TERM
resolve_nsh
resolve_android_sdk
prepare_nsh_patches

test_build=${ANDROID_SHELL_TEST_BUILD:-0}
if [ "$test_build" = 1 ]; then
  entry=${ANDROID_SHELL_ENTRY:-$ROOT/android/AppTestEntry.tsx}
  out=${ANDROID_SHELL_OUT:-$ROOT/build/android-shell-test}
  app_id=${ANDROID_SHELL_APP_ID:-local.pawko.android.test}
  test_env=1
else
  entry=${ANDROID_SHELL_ENTRY:-$ROOT/android/App.tsx}
  out=${ANDROID_SHELL_OUT:-$ROOT/build/android-shell}
  app_id=${ANDROID_SHELL_APP_ID:-local.pawko.android}
  test_env=0
fi
mkdir -p "$out/bundle" "$out/apk" "$out/runtime/android/release"

rust_bin=$(rust_bin_dir)
cargo="$rust_bin/cargo"
rustc="$rust_bin/rustc"
offline=${OFFLINE:-0}
if [ "$offline" = 1 ]; then
  offline_flag=--offline
else
  offline_flag=
fi

(
  cd "$ROOT/android"
  run_without_java env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
    PATH="$rust_bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    CARGO="$cargo" \
    RUSTC="$rustc" \
    CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$out/target}" \
    PAWKO_SHELL_TEST="$test_env" \
    "$NSH_BIN" build "$entry" $offline_flag --out "$out/bundle"
)

if [ -z "${NSH_RUNTIME:-}" ]; then
  [ -n "${NSH_AAR:-}" ] || fail 'Set NSH_AAR to the official nsh.aar or NSH_RUNTIME to a prepared runtime'
  jdk=$(/usr/libexec/java_home -v 17 2>/dev/null || true)
  [ -n "$jdk" ] || fail 'A JDK 17 is required for official Android APK signing tools'
  unzip -p "$NSH_AAR" classes.jar > "$out/classes.jar"
  mkdir -p "$out/dex"
  env JAVA_HOME="$jdk" PATH="$jdk/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    "$ANDROID_HOME/build-tools/36.0.0/d8" --min-api 24 --output "$out/dex" "$out/classes.jar"
  cp "$out/dex/classes.dex" "$out/runtime/android/release/classes.dex"
  export NSH_RUNTIME="$out/runtime"
fi

jdk=${JAVA_HOME:-$(/usr/libexec/java_home -v 17 2>/dev/null || true)}
[ -n "$jdk" ] || fail 'A JDK 17 is required for official Android APK signing tools'
keystore=${NSH_KEYSTORE:-$out/debug.keystore}
alias=${NSH_KEY_ALIAS:-androiddebugkey}
password=${NSH_KEYSTORE_PASSWORD:-android}
if [ ! -f "$keystore" ]; then
  "$jdk/bin/keytool" -genkeypair -keystore "$keystore" -storepass "$password" \
    -alias "$alias" -keypass "$password" -keyalg RSA -keysize 2048 -validity 1 \
    -dname 'CN=Pawko Android Shell' >/dev/null 2>&1
fi

(
  cd "$ROOT/android"
  env \
    CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$out/target}" \
    ANDROID_HOME="$ANDROID_HOME" \
    ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.1.12297006}" \
    JAVA_HOME="$jdk" \
    PATH="$jdk/bin:$rust_bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    CARGO="$cargo" \
    RUSTC="$rustc" \
    PAWKO_SHELL_TEST="$test_env" \
    NSH_RUNTIME="$NSH_RUNTIME" \
    NSH_KEYSTORE_PASSWORD="$password" \
    "$NSH_BIN" package "$entry" \
      $offline_flag --target android --abi arm64-v8a \
      --id "$app_id" \
      --keystore "$keystore" --key-alias "$alias" --out "$out/apk"
)

apk="$out/apk/Pawko.apk"
[ -f "$apk" ] || fail "Packaged APK missing: $apk"
display_path() {
  case "$1" in
    "$ROOT"/*) printf '%s\n' "${1#"$ROOT"/}" ;;
    "$HOME"/*) printf '~/%s\n' "${1#"$HOME"/}" ;;
    *) printf '%s\n' "$1" ;;
  esac
}
test_entry=absent
for member in assets/nsh/bundle.nshc lib/arm64-v8a/libnsh.so; do
  if unzip -p "$apk" "$member" 2>/dev/null |
    grep -a -E '测试：进入监听|测试：进入回答|测试：回到空闲|test\.listen|test\.answer|test\.idle|AppTestEntry|TestControls' >/dev/null; then
    test_entry=present
  fi
done
if [ "$test_build" = 0 ] && [ "$test_entry" = present ]; then
  fail 'formal APK contains the test-only voice entry'
fi
log="$out/verification.txt"
{
  printf 'nsh=%s\n' "$("$NSH_BIN" --version)"
  printf 'rustc=%s\n' "$(rustc --version)"
  printf 'cargo=%s\n' "$(cargo --version)"
  printf 'android_home=%s\n' "$(display_path "$ANDROID_HOME")"
  printf 'mode=%s\n' "$([ "$test_build" = 1 ] && printf test || printf product)"
  printf 'app_id=%s\n' "$app_id"
  printf 'entry=%s\n' "$(display_path "$entry")"
  printf 'apk=%s\n' "$(display_path "$apk")"
  printf 'sha256='
  shasum -a 256 "$apk" | cut -d' ' -f1
  printf 'test_entry=%s\n' "$test_entry"
  printf 'note=debug-signed APK SHA-256 may change between builds and is not a stable identifier; permissions, ABI, SDK and signature schemes stay the same\n'
  printf '\n[badging]\n'
  "$ANDROID_HOME/build-tools/36.0.0/aapt2" dump badging "$apk"
  printf '\n[permissions]\n'
  "$ANDROID_HOME/build-tools/36.0.0/aapt2" dump permissions "$apk"
  printf '\n[signature]\n'
  env JAVA_HOME="$jdk" "$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --verbose --print-certs "$apk"
  printf '\n[contents]\n'
  unzip -l "$apk" | sed "s|$ROOT/||g"
} > "$log"
printf 'APK=%s\nVERIFY=%s\n' "$apk" "$log"
