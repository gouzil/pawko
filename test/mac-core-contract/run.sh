#!/bin/sh
# Isolated contract regression; this does not exercise the Mac application.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
: "${RUST_TOOLCHAIN_BIN:?Absolute rustup toolchain bin directory required}"
: "${PAWKO_OFFLINE_CARGO_HOME:?Offline public Cargo registry cache required}"
case "$RUST_TOOLCHAIN_BIN:$PAWKO_OFFLINE_CARGO_HOME" in /*:/*) ;; *) exit 1;; esac
work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-mac-core-contract.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT HUP INT TERM
mkdir -p "$work/source" "$work/cargo" "$work/tmp"
cp -R "$PAWKO_OFFLINE_CARGO_HOME/registry" "$work/cargo/registry"
git -C "$root" archive f2d43966d49d695b4c997965a2e3c91061f45281 shared/album | tar -x -C "$work/source"
export PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME="$work/cargo" CARGO_TARGET_DIR="$work/target" TMPDIR="$work/tmp"
export RUSTC="$RUST_TOOLCHAIN_BIN/rustc" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0
cd "$work/source/shared/album"
for test in native_process_exit_after_album_write encrypted_output_is_reconciled_after_lost_write_result disabled_runtime_rejects_old_business_confirmation disabling_live_child_fences_before_returning_its_handle crash_then_failed_initialization_quarantines_and_falls_back revoked_scope_does_not_invalidate_unrelated_permit_or_cross_policy; do
  case "$test" in disabling*|crash_then*) module=supervisor ;; revoked_scope*) module=policy ;; *) module=vault ;; esac
  "$RUST_TOOLCHAIN_BIN/cargo" test --offline --locked --lib "$test" -- --exact "$module::tests::$test"
done
