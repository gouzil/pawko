#!/bin/sh
set -eu

. "$(dirname -- "$0")/android-shell-common.sh"

trap cleanup_nsh_patches EXIT HUP INT TERM
resolve_nsh
prepare_nsh_patches

rust_bin=$(rust_bin_dir)
cargo="$rust_bin/cargo"
rustc="$rust_bin/rustc"
target=${CARGO_TARGET_DIR:-$ROOT/build/android-shell-target}
offline=${OFFLINE:-0}
if [ "$offline" = 1 ]; then
  offline_flag=--offline
else
  offline_flag=
fi

run_without_java env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
  PATH="$rust_bin:/usr/bin:/bin:/usr/sbin:/sbin" \
  CARGO="$cargo" \
  RUSTC="$rustc" \
  CARGO_TARGET_DIR="$target" \
  "$NSH_BIN" check "$ROOT/android/App.tsx" $offline_flag

run_without_java env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
  PATH="$rust_bin:/usr/bin:/bin:/usr/sbin:/sbin" \
  CARGO="$cargo" \
  RUSTC="$rustc" \
  CARGO_TARGET_DIR="$target" \
  "$NSH_BIN" test "$ROOT/android" $offline_flag
