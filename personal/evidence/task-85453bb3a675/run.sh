#!/bin/sh
# Independent synthetic run; model and NSH tools must already exist locally.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_DIRECTORY' >&2; exit 2; }
case "$1" in /*) ;; *) echo 'output must be absolute' >&2; exit 2;; esac
[ ! -e "$1" ] || { echo 'output already exists' >&2; exit 1; }
root=$(git rev-parse --show-toplevel)
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc
export CARGO_TARGET_DIR="$root/build/task-85453bb3a675-target" CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
free=$(memory_pressure | awk '/System-wide memory free percentage/{gsub(/%/,"",$NF);print $NF}')
[ -n "$free" ] && [ "$free" -ge 30 ] || { echo 'insufficient measured model headroom' >&2; exit 1; }
export PAWKO_OFFLINE_SERVER=/Users/gouzi/.cache/lm-studio/extensions/backends/llama.cpp-mac-arm64-apple-metal-advsimd-2.86.1/llama-server
export PAWKO_OFFLINE_MODEL=/private/tmp/pawko-minicpmo45.ozo6uq8m/weights/MiniCPM-o-4_5-Q4_0.gguf
export PAWKO_OFFLINE_DIR="$1"
[ "$(shasum -a 256 "$PAWKO_OFFLINE_SERVER" | cut -d' ' -f1)" = fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19 ] || { echo 'server digest mismatch' >&2; exit 1; }
[ "$(shasum -a 256 "$PAWKO_OFFLINE_MODEL" | cut -d' ' -f1)" = 0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947 ] || { echo 'model digest mismatch' >&2; exit 1; }
cd "$root"
/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo test --offline --manifest-path personal/shared/Cargo.toml --features offline-model-test --test offline_model -- --ignored --exact offline_generation_recovery --test-threads=1 --nocapture
