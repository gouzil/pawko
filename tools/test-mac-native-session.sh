#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
: "${RUST_TOOLCHAIN_BIN:?Set RUST_TOOLCHAIN_BIN to an absolute native rustup toolchain bin directory}"
case "$RUST_TOOLCHAIN_BIN" in /*) ;; *) exit 1;; esac
: "${PAWKO_TEST_ROOT:?Set PAWKO_TEST_ROOT to a private isolated test directory}"
umask 077
mkdir -p "$PAWKO_TEST_ROOT"
work=$(mktemp -d "$PAWKO_TEST_ROOT/session.XXXXXXXX")
git -C "$root" show ebd10a591e8b97101a24c61bfd8102a1f2b071cd:shared/album/src/session.rs > "$work/session.rs"
git -C "$root" show ebd10a591e8b97101a24c61bfd8102a1f2b071cd:shared/album/vendor/policy.rs > "$work/policy.rs"
cp "$root/test/mac-native-session/session.rs" "$work/check.rs"
RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0 "$RUST_TOOLCHAIN_BIN/rustc" --edition 2021 --test "$work/check.rs" -o "$work/check"
PAWKO_SESSION_FIXTURE="$work" "$work/check"
git -C "$root" show 9297ff7:shared/album/src/ffi.rs > "$work/ffi.rs"
cp "$root/test/mac-native-session/fd.rs" "$work/fd-check.rs"
RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0 "$RUST_TOOLCHAIN_BIN/rustc" --edition 2021 --test "$work/fd-check.rs" -o "$work/fd-check"
"$work/fd-check"
