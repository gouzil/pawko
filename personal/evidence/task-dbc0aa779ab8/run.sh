#!/bin/sh
# Read-only inputs; isolated native build and natural certificate-expiry test.
set -eu
root=$(git rev-parse --show-toplevel)
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /tmp/pawko-accept-index.XXXXXXXX); job=$(cd "$job" && pwd -P)
trap 'rm -rf "$job"' EXIT HUP INT TERM
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
profile='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
/usr/bin/sandbox-exec -p "$profile" cargo test --offline --locked --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" --test resource_limit --no-run --message-format=json > "$job/cargo.jsonl"
/usr/bin/sandbox-exec -p "$profile" cargo tree --offline --locked --target aarch64-apple-darwin --manifest-path "$root/personal/evidence/task-d4c94dd59161/native/Cargo.toml" --prefix none > "$job/tree.txt"
python3 - "$job" <<'PY'
import glob,json,os,sys
job=sys.argv[1]; records=[json.loads(x) for x in open(job+'/cargo.jsonl')]
files=[r['executable'] for r in records if r.get('reason')=='compiler-artifact' and r['target']['name']=='resource_limit' and r.get('executable')]
if not files: files=[p for p in glob.glob(job+'/target/debug/deps/resource_limit-*') if os.path.isfile(p) and os.access(p,os.X_OK)]
if len(files)!=1: raise SystemExit('expected one native test binary')
open(job+'/binary','w').write(files[0])
PY
exe=$(cat "$job/binary")
printf 'CURRENT_BASE '; git rev-parse HEAD
printf 'UTC '; date -u '+%Y-%m-%dT%H:%M:%SZ'
rustc --version
cargo --version
/usr/bin/file "$exe"
/usr/bin/shasum -a 256 "$exe" "$root/personal/evidence/task-d4c94dd59161/native/Cargo.lock" "$job/tree.txt"
/usr/bin/otool -L "$exe"
if /usr/bin/grep -Ei '(^|[^a-z])(java|jni|jvm|jre|jdk)([^a-z]|$)' "$job/tree.txt"; then
 echo 'GRAPH_JAVA_JNI_NAMES_PRESENT'
else
 echo 'GRAPH_NO_JAVA_JNI_NAMES'
fi
/usr/bin/sandbox-exec -p "$profile" cargo test --offline --locked --manifest-path "$root/personal/trust/Cargo.toml" --lib tests::rejects_expired_certificate_even_when_official_signature_verifies -- --exact --nocapture
