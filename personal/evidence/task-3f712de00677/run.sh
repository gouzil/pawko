#!/bin/sh
# Synthetic-only independent run; requires pre-existing local model and tools.
set -eu
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_OUTPUT_DIRECTORY' >&2; exit 2; }
root=$(git rev-parse --show-toplevel)
mkdir -m 700 "$1"
job=$(cd "$1" && pwd)
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc
export CARGO_TARGET_DIR="$job/target" CARGO_INCREMENTAL=0 PYTHONDONTWRITEBYTECODE=1
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
free_pct=$(memory_pressure | awk '/System-wide memory free percentage/{gsub(/%/,"",$NF);print $NF}')
[ -n "$free_pct" ] && [ "$free_pct" -ge 30 ] || { echo 'insufficient measured memory headroom for independent model run' >&2; exit 1; }
model=/private/tmp/pawko-minicpmo45.ozo6uq8m/weights/MiniCPM-o-4_5-Q4_0.gguf
server=/Users/gouzi/.cache/lm-studio/extensions/backends/llama.cpp-mac-arm64-apple-metal-advsimd-2.86.1/llama-server
[ "$(shasum -a 256 "$model" | cut -d' ' -f1)" = 0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947 ] || { echo 'model digest mismatch' >&2; exit 1; }
[ "$(shasum -a 256 "$server" | cut -d' ' -f1)" = fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19 ] || { echo 'server digest mismatch' >&2; exit 1; }
cd "$root"
python3 personal/live_plan_probe.py --server "$server" --model "$model" --out "$job/initial"
results="$job/initial/results.json"
if [ ! -f "$results" ]; then
  python3 personal/live_plan_probe.py --server "$server" --model "$model" --resume "$job/initial/attempts.json" --out "$job/repair"
  results="$job/repair/results.json"
fi
[ -f "$results" ] || { echo 'generation rejected; attempts preserved' >&2; exit 1; }
python3 personal/prepare_host_plan.py "$results" "$job/source"
mkdir "$job/output"; chmod 777 "$job/output"; chmod 755 "$job" "$job/source" "$job/source/source-1" "$job/source/source-2"
/Users/gouzi/.local/bin/docker run --rm --pull=never --network none --read-only --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m --mount type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly --mount type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly --mount type=bind,src="$job/source",dst=/input,readonly --mount type=bind,src="$job/output",dst=/output --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache --env NSH_TSC=/compiler/package/lib/tsc bbf0c3acf77c /bin/sh -c 'for n in 1 2; do cp -R /input/source-$n /tmp/app-$n && /tool/bin/nsh check /tmp/app-$n --offline && /tool/bin/nsh build /tmp/app-$n --offline -o /output/build-$n || exit; done'
cargo run --offline --manifest-path personal/plan_signer/Cargo.toml -- "$job/output/build-1" "$job/output/build-2" "$job/signed"
for n in 1 2; do /tmp/pawko-nsh-v0111.zxAK8q/extracted/nsh/bin/nsh verify "$job/signed/plan-$n.nshpkg" --root "$job/signed/root.pub"; done
shasum -a 256 "$job/signed/plan-1.nshpkg" "$job/signed/plan-2.nshpkg" "$job/signed/root.pub"
export PAWKO_FLOW_PACKAGES="$job/signed"
export PAWKO_FLOW_SHA1="$(shasum -a 256 "$job/signed/plan-1.nshpkg" | cut -d' ' -f1)" PAWKO_FLOW_SHA2="$(shasum -a 256 "$job/signed/plan-2.nshpkg" | cut -d' ' -f1)"
export PAWKO_FLOW_IDS="$(python3 -c 'import json,sys; x=json.load(open(sys.argv[1])); print(json.dumps([m["id"] for m in x[0]["plan"]["members"]]))' "$results")"
cargo test --offline --manifest-path personal/shared/Cargo.toml host_dispatch_saved_revision_and_denial -- --ignored --test-threads=1
cargo build --offline --manifest-path personal/shared/Cargo.toml --example extract_verified_test_source
mkdir "$job/fixture"; chmod 755 "$job/fixture"
cp "$job/source/source-1/nsh.json" "$job/source/source-1/tsconfig.json" "$job/source/source-1/App.tsx" "$job/fixture/"
python3 personal/prepare_live_headless.py "$results" "$job/fixture/App.test.tsx"
for n in 1 2; do
  "$CARGO_TARGET_DIR/debug/examples/extract_verified_test_source" "$job/signed/plan-$n.nshpkg" "$job/signed/root.pub" "$n" > "$job/fixture/verified-$n.js"
  cmp "$job/fixture/verified-$n.js" "$job/output/build-$n/bundle.js"
done
/Users/gouzi/.local/bin/docker run --rm --pull=never --network none --read-only --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m --mount type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly --mount type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly --mount type=bind,src="$job/fixture",dst=/input,readonly --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache --env NSH_TSC=/compiler/package/lib/tsc bbf0c3acf77c /bin/sh -c 'cp -R /input /tmp/app && /tool/bin/nsh test /tmp/app --offline'
