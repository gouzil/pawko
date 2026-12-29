#!/bin/sh
# Synthetic only; model/NSH assets must already be authorized and present.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_IN_REPO_BUILD' >&2; exit 2; }
root=$(git rev-parse --show-toplevel)
case "$1" in "$root"/build/*) ;; *) echo 'output must be an absolute path under repository build' >&2; exit 2;; esac
[ ! -e "$1" ] || { echo 'output already exists' >&2; exit 1; }
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_HOME="$root/build/task-f77315418bd4-cargo" CARGO_TARGET_DIR="$root/build/task-d4c94dd59161-target" CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
free=$(memory_pressure | awk '/System-wide memory free percentage/{gsub(/%/,"",$NF);print $NF}')
[ -n "$free" ] && [ "$free" -ge 30 ] || { echo 'insufficient measured model headroom' >&2; exit 1; }
export PAWKO_OFFLINE_SERVER=/Users/gouzi/.cache/lm-studio/extensions/backends/llama.cpp-mac-arm64-apple-metal-advsimd-2.86.1/llama-server
export PAWKO_OFFLINE_MODEL=/private/tmp/pawko-minicpmo45.ozo6uq8m/weights/MiniCPM-o-4_5-Q4_0.gguf
export PAWKO_OFFLINE_DIR="$1" PAWKO_PERSONAL_ROOT="$root/personal" PYTHONDONTWRITEBYTECODE=1
check() { [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ] || { echo "input digest mismatch: $1" >&2; exit 1; }; }
check "$PAWKO_OFFLINE_SERVER" fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19
check "$PAWKO_OFFLINE_MODEL" 0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947
[ "$(git -C /tmp/pawko-nsh-v08-100/nsh-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo test --offline --locked --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" --no-run
# The trusted local model worker binds only a new loopback port and sends synthetic
# inputs. Page phases are separately re-executed by phase_status with IP denied.
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo test --offline --locked --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" --test offline_model -- --ignored --exact offline_generation_recovery --test-threads=1 --nocapture
