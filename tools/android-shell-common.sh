#!/bin/sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)

fail() {
  printf '%s\n' "$*" >&2
  exit 2
}

resolve_nsh() {
  if [ -z "${NSH_BIN:-}" ]; then
    NSH_BIN=$(command -v nsh 2>/dev/null || true)
  fi
  [ -n "$NSH_BIN" ] && [ -x "$NSH_BIN" ] || fail 'Set NSH_BIN to the official NSH 0.11.1 binary'
  case "$("$NSH_BIN" --version)" in
    'nsh 0.11.1'*) ;;
    *) fail "NSH_BIN must be official NSH 0.11.1" ;;
  esac
  export NSH_BIN
}

prepare_nsh_patches() {
  [ -n "${NSH_SOURCE:-}" ] || return 0
  [ -f "$NSH_SOURCE/crates/nsh-core/Cargo.toml" ] || fail 'NSH_SOURCE is not an NSH checkout'
  mkdir -p "$ROOT/android/.cargo" "$ROOT/android/native/.cargo"
  field_offset=${NSH_FIELD_OFFSET_PATCH:-}
  if [ -z "$field_offset" ]; then
    cargo_home=${CARGO_HOME:-$HOME/.cargo}
    crate=$(find "$cargo_home/registry/cache" -type f -name 'field-offset-0.3.6.crate' -print -quit 2>/dev/null || true)
    if [ -n "$crate" ]; then
      patch_dir=$(mktemp -d "${TMPDIR:-/tmp}/pawko-field-offset.XXXXXX")
      tar -xzf "$crate" -C "$patch_dir"
      field_offset="$patch_dir/field-offset-0.3.6"
      NSH_PATCH_DIR=$patch_dir
      export NSH_PATCH_DIR
    fi
  fi
  python3 - "$NSH_SOURCE" \
    "$ROOT/android/.cargo/config.toml" \
    "$ROOT/android/native/.cargo/config.toml" \
    "$field_offset" <<'PY'
from pathlib import Path
import re
import sys

source = Path(sys.argv[1])
outputs = [Path(value) for value in sys.argv[2:4]]
field_offset = sys.argv[4]
lines = ["[patch.crates-io]"]
for manifest in sorted((source / "crates").glob("*/Cargo.toml")):
    match = re.search(r'(?m)^name\s*=\s*"([^"]+)"', manifest.read_text())
    if match and match.group(1).startswith("nsh-"):
        lines.append(f'{match.group(1)} = {{ path = "{manifest.parent}" }}')
if field_offset:
    lines.append(f'field-offset = {{ path = "{field_offset}" }}')
text = "\n".join(lines) + "\n"
for output in outputs:
    output.write_text(text)
PY
  NSH_PATCHES_CREATED=${NSH_PATCHES_CREATED:-0}
  [ "$NSH_PATCHES_CREATED" = 1 ] || NSH_PATCHES_CREATED=1
  export NSH_PATCHES_CREATED
}

cleanup_nsh_patches() {
  [ "${NSH_PATCHES_CREATED:-0}" = 1 ] || return 0
  for path in "$ROOT/android/.cargo/config.toml" "$ROOT/android/native/.cargo/config.toml"; do
    [ -f "$path" ] && rm -f "$path"
  done
  rmdir "$ROOT/android/.cargo" "$ROOT/android/native/.cargo" 2>/dev/null || true
  if [ -n "${NSH_PATCH_DIR:-}" ] && [ -d "$NSH_PATCH_DIR" ]; then
    find "$NSH_PATCH_DIR" -depth -delete
  fi
}

rust_bin_dir() {
  if [ -n "${RUST_BIN:-}" ]; then
    printf '%s\n' "$RUST_BIN"
    return
  fi
  if [ -n "${CARGO:-}" ] && [ -x "$CARGO" ]; then
    dirname "$CARGO"
    return
  fi
  if [ -x "$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo" ]; then
    printf '%s\n' "$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin"
    return
  fi
  if command -v rustup >/dev/null 2>&1; then
    cargo_path=$(rustup which cargo 2>/dev/null || true)
    if [ -n "$cargo_path" ] && [ -x "$cargo_path" ]; then
      dirname "$cargo_path"
      return
    fi
  fi
  cargo_path=$(command -v cargo 2>/dev/null || true)
  [ -n "$cargo_path" ] || fail 'cargo is required'
  dirname "$cargo_path"
}

run_without_java() {
  if [ -x /usr/bin/sandbox-exec ]; then
    /usr/bin/sandbox-exec -p \
      '(version 1)(allow default)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' \
      "$@"
  else
    "$@"
  fi
}

resolve_android_sdk() {
  ANDROID_HOME=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
  [ -d "$ANDROID_HOME/platform-tools" ] || fail 'Set ANDROID_HOME to an Android SDK'
  export ANDROID_HOME
  ADB=${ADB:-$ANDROID_HOME/platform-tools/adb}
  [ -x "$ADB" ] || fail 'adb is missing from the Android SDK'
  export ADB
}
