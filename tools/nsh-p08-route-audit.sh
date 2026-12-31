#!/bin/sh
# Host-only probes. No device or existing app state is used.
set -eu
umask 077
unset PAWKO_P08_LOCAL_RECEIVER PAWKO_P08_LOCAL_PARENT
core=fef753bf31a8c7f1991a2ff43215d4f4de7d36e2
out=$(mktemp -d "$PWD/build/p08-route.XXXXXX")
trap 'rm -r "$out"' EXIT
mkdir "$out/tmp"
git archive "$core" shared/album > "$out/pin.tar"
tar -xf "$out/pin.tar" -C "$out"
rust=$(rustc --print sysroot)/bin
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
profile='(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
album="$out/shared/album"
run() {
    /usr/bin/sandbox-exec -p "$profile" "$rust/cargo" "$@" --locked --offline --manifest-path "$album/Cargo.toml" --features experimental-p08-fixture
}
echo "P08_ROUTE_CORE $core"
echo "P08_ROUTE_RUST $("$RUSTC" --version)"
echo "P08_ROUTE_LOCK $(git hash-object "$album/Cargo.lock")"
run tree -e normal,build,dev --prefix none > "$out/tree"
test -s "$out/tree"
if grep -Ei '^(jni|jni-sys|java|jvm-sys) v' "$out/tree"; then exit 1; fi
run build --example p08-isolated
role="$out/target/debug/examples/p08-isolated"
test -x "$role"
printf 'P08_ROUTE_BINARY '
file -b "$role"
echo "P08_ROUTE_SHA256 $(shasum -a 256 "$role" | cut -d' ' -f1)"
otool -L "$role" > "$out/linked"
if grep -Ei 'libjvm|libjava|libjli|jni' "$out/linked"; then exit 1; fi
echo "P08_ROUTE_AUDIT offline_locked=1 java_jni_tree=absent jvm_link=absent"
# Only the temporary unit-test module can see the private relay callback.
python3 -B - "$album/src/vault/p08.rs" <<'PYTEST'
import sys
from pathlib import Path
p = Path(sys.argv[1])
s = p.read_text()
marker = "mod tests {\n    use super::*;"
assert s.count(marker) == 1
probe = Path("androidTest/p08/route.rs").read_text()
p.write_text(s.replace(marker, marker + "\n" + probe))
PYTEST
run test --lib --no-run
suite=
for test in "$out"/target/debug/deps/pawko_album-*; do
    if [ -x "$test" ] && [ -f "$test" ]; then
        [ -z "$suite" ]
        suite=$test
    fi
done
[ -n "$suite" ]
/usr/bin/sandbox-exec -p "$profile" "$suite" --exact vault::p08::tests::p08_route_observer --nocapture > "$out/unit" 2>&1 || {
    tail -30 "$out/unit" >&2
    exit 1
}
grep -E '^INVENTORY |^DISPATCH |^RELAY |test result:' "$out/unit"
grep -Eq '^test result: ok. 1 passed; 0 failed' "$out/unit"
/usr/bin/sandbox-exec -p "$profile" python3 -B androidTest/p08/route.py "$role"
