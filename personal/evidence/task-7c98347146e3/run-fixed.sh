#!/bin/sh
# Synthetic test only. No actual Rust host bridge, OS permission, or production loading.
set -eu
root=$(git rev-parse --show-toplevel)
packages="$root/build/task-7c98347146e3-signed"
source="$root/build/task-7c98347146e3-source/source-1"
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc
export CARGO_TARGET_DIR="$root/build/task-7c98347146e3-target" CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
check_hash() { actual=$(shasum -a 256 "$1" | cut -d' ' -f1); [ "$actual" = "$2" ] || { echo 'test material hash mismatch' >&2; exit 1; }; }
check_hash "$packages/plan-1.nshpkg" e0defa33fa04a6d97e1e6f404a58f71d69053e83f0891e3c4a924ddc3f15b49b
check_hash "$packages/plan-2.nshpkg" f807ec6f3316821f4401d5f0fbfffc1629b002696c1bdeb2ddd07ba709436627
check_hash "$packages/root.pub" 7d8d6e8ef1ff64d30b5281789712a12c9c8c6938bc2d8bee8310ad2515813b93
cargo build --offline --manifest-path "$root/personal/shared/Cargo.toml" --example extract_verified_test_source
work=$(mktemp -d "${TMPDIR:-/tmp/}pawko-7c983-XXXXXXXX")
trap 'rm -rf "$work"' EXIT HUP INT TERM
chmod 755 "$work"
cp "$source/nsh.json" "$source/tsconfig.json" "$source/App.tsx" "$work/"
cp "$root/personal/evidence/task-7c98347146e3/fixed.test.tsx" "$work/App.test.tsx"
cp "$root/personal/evidence/task-7c98347146e3/control.tsx" "$work/control.tsx"
extract="$CARGO_TARGET_DIR/debug/examples/extract_verified_test_source"
"$extract" "$packages/plan-1.nshpkg" "$packages/root.pub" 1 > "$work/verified-1.js"
"$extract" "$packages/plan-2.nshpkg" "$packages/root.pub" 2 > "$work/verified-2.js"
cmp "$work/verified-1.js" "$root/build/task-7c98347146e3-output/build-1/bundle.js"
cmp "$work/verified-2.js" "$root/build/task-7c98347146e3-output/build-2/bundle.js"
if "$extract" "$packages/plan-1.nshpkg" /tmp/pawko-nsh-v08-exchange.2P0kbKov/plan-d8e6357c/root.pub 1 >/dev/null 2>&1; then echo 'untrusted root accepted' >&2; exit 1; fi
if "$extract" "$packages/plan-1.nshpkg" "$packages/root.pub" 2 >/dev/null 2>&1; then echo 'wrong build accepted' >&2; exit 1; fi
/Users/gouzi/.local/bin/docker run --rm --pull=never --network none --read-only --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m --mount type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly --mount type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly --mount type=bind,src="$work",dst=/input,readonly --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache --env NSH_TSC=/compiler/package/lib/tsc bbf0c3acf77c /bin/sh -c 'cp -R /input /tmp/app && /tool/bin/nsh test /tmp/app --offline'
