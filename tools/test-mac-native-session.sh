#!/bin/sh
# Compiles the native session and fd-import contract tests against the current
# shared/album sources with plain rustc (no cargo, no network, no Java).
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
rustc_bin=${RUST_TOOLCHAIN_BIN:-$(dirname -- "$(command -v rustc)")}
case "$rustc_bin" in /*) ;; *) echo "RUST_TOOLCHAIN_BIN must be absolute" >&2; exit 1;; esac
[ -x "$rustc_bin/rustc" ] || { echo "rustc not found in $rustc_bin" >&2; exit 1; }
umask 077
if [ -n "${PAWKO_TEST_ROOT:-}" ]; then
  mkdir -p "$PAWKO_TEST_ROOT"
  work=$(mktemp -d "$PAWKO_TEST_ROOT/session.XXXXXXXX")
else
  work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-mac-native-session.XXXXXXXX")
fi
trap 'rm -rf -- "$work"' EXIT HUP INT TERM
cp "$root/shared/album/src/session.rs" "$work/session.rs"
cp "$root/shared/album/vendor/policy.rs" "$work/policy.rs"
cp "$root/test/mac-native-session/session.rs" "$work/check.rs"
RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0 \
  "$rustc_bin/rustc" --edition 2021 --test "$work/check.rs" -o "$work/check"
PAWKO_SESSION_FIXTURE="$work" "$work/check"
cp "$root/shared/album/src/ffi.rs" "$work/ffi.rs"
cp "$root/test/mac-native-session/fd.rs" "$work/fd-check.rs"
RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0 \
  "$rustc_bin/rustc" --edition 2021 --test "$work/fd-check.rs" -o "$work/fd-check"
"$work/fd-check"
