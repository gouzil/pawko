#!/bin/sh
set -eu
input=/tmp/pawko-nsh-v08-exchange.2P0kbKov/controlled-0dc76956a827
check(){ [ "$(shasum -a 256 "$input/$1" | cut -d' ' -f1)" = "$2" ]; }
check plan-1.nshpkg 4f2641bddd731c62502931b0db8932a3f0bfbf0670be1dacf153df3ffc7cc68e
check root.pub 6e0806d538a59179aa0b968ea5fbdf1dbee26cccd41c122a8d5f58d091ad400b
check App.tsx ade20209e8e3d40bc6e2c1d4bab900c71b5139afd8259d9f424f91bec00c8abe
check verified-1.js ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa
check bundle.js ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa
cmp "$input/verified-1.js" "$input/bundle.js"
out=$(mktemp -d "$PWD/build/controlled-0dc-check.XXXXXX")
mkdir -p "$out/source" "$out/tmp"
git archive bb051b38b9701b04a9022791f67f0604bcc514eb personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$out/source"
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$PWD/build/personal-48b4d50-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' "$rust/cargo" build --offline --locked --manifest-path "$out/source/personal/shared/Cargo.toml" --example extract_verified_test_source
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' "$out/target/debug/examples/extract_verified_test_source" "$input/plan-1.nshpkg" "$input/root.pub" 1 > "$out/verified.js"
cmp "$out/verified.js" "$input/verified-1.js"
printf 'VERIFIED_AT '; date -u +%FT%TZ
