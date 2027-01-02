#!/bin/sh
# Isolated native contract regression against the current shared/album crate.
# This does not exercise the Mac application or any Java path.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
: "${PAWKO_OFFLINE_CARGO_HOME:?Offline Cargo home directory required}"
case "$PAWKO_OFFLINE_CARGO_HOME" in /*) ;; *) exit 1;; esac
rustc_bin=${RUST_TOOLCHAIN_BIN:-$(dirname -- "$(command -v rustc)")}
case "$rustc_bin" in /*) ;; *) exit 1;; esac
cargo_bin=${CARGO_BIN:-$(command -v cargo || true)}
[ -n "$cargo_bin" ] || cargo_bin="$rustc_bin/cargo"
[ -x "$cargo_bin" ] || { echo "cargo not found" >&2; exit 1; }
work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-mac-core-contract.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT HUP INT TERM
mkdir -p "$work/cargo" "$work/tmp"
# APFS clone when available so the isolated cache stays read-only to the build.
if cp -Rc "$PAWKO_OFFLINE_CARGO_HOME/registry" "$work/cargo/registry" 2>/dev/null; then
  :
else
  cp -R "$PAWKO_OFFLINE_CARGO_HOME/registry" "$work/cargo/registry"
fi
export PATH="$rustc_bin:$PATH"
export CARGO_HOME="$work/cargo" CARGO_TARGET_DIR="$work/target" TMPDIR="$work/tmp"
export RUSTC="$rustc_bin/rustc" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_INCREMENTAL=0
cd "$root/shared/album"
for test in native_process_exit_after_album_write encrypted_output_is_reconciled_after_lost_write_result disabled_runtime_rejects_old_business_confirmation disabling_live_child_fences_before_returning_its_handle crash_then_failed_initialization_quarantines_and_falls_back revoked_scope_does_not_invalidate_unrelated_permit_or_cross_policy; do
  case "$test" in disabling*|crash_then*) module=supervisor ;; revoked_scope*) module=policy ;; *) module=vault ;; esac
  "$cargo_bin" test --offline --locked --lib "$test" -- --exact "$module::tests::$test"
done
