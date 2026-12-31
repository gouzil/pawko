#!/bin/bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
root=$PWD
job=$(mktemp -d /private/tmp/pawko-914e5052f3d6.XXXXXXXX)
trap 'rm -rf "$job"' EXIT
export PYTHONDONTWRITEBYTECODE=1
git diff --exit-code f415d32 10cb333 -- personal/shared
personal/evidence/task-068da8869f93/run.sh "$job/suite"
personal/evidence/task-94be3b354c1f/run.sh "$job/host" > "$job/host.log" 2>&1
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
out="$job/suite"
export CARGO_TARGET_DIR="$out/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_NET_OFFLINE=true
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export TMPDIR="$out/tmp"
unset PAWKO_HOST_PLAN PAWKO_FLOW_PACKAGES PAWKO_DISPATCH_CHILD PAWKO_EXCLUSIVE_CHILD PAWKO_RECOVERY_CHILD
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX

sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|jlink|javadoc|javap|javaw|ant|gradle|gradlew|kotlinc|kotlin)$"))'

export PAWKO_FENCE_SOURCE="$job/host/source"
cp build/task-d4c94dd59161-live3/output-1/build/capabilities.json "$PAWKO_FENCE_SOURCE/capabilities.json"
cd "$PAWKO_FENCE_SOURCE"
shasum -a 256 bundle-1.js bundle-2.js capabilities.json > "$out/fixed.txt"
cmp "$out/fixed.txt" "$root/personal/evidence/task-914e5052f3d6/observed/fixed.txt"
cd "$root"
for mode in default experimental; do
    export PAWKO_FENCE_DIR="$job/fence-$mode"
    args=(--test version_fence)
    if [[ $mode == experimental ]]; then args+=(--features experimental-build-activation); fi
    python3 "$out/run_logged.py" "$out/fence-$mode.log" "$out/process-images.txt" "fence-$mode" -- \
        /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
        --manifest-path personal/shared/Cargo.toml "${args[@]}" \
        old_view_after_upgrade -- --ignored --exact --nocapture --test-threads=1
    grep -F 'test old_view_after_upgrade ...' "$out/fence-$mode.log"
    grep -F 'test result: ok. 1 passed; 0 failed; 0 ignored' "$out/fence-$mode.log"
    exe=$(sed -n 's/.*Running tests\/version_fence.rs (\(.*\))$/\1/p' "$out/fence-$mode.log")
    test -x "$exe"
    shasum -a 256 "$exe" >> "$out/fence-images.txt"
    file "$exe" >> "$out/fence-images.txt"
    otool -L "$exe" >> "$out/fence-images.txt"
done
if grep -Ei '(^|/)(java|javac|jvm|jni|jar|gradle|kotlinc|libjvm|libjli|gradlew)([._ -]|$)' "$out"/{process-images,fence-images}.txt; then exit 1; fi
cat "$job/host.log"
evidence=$(cd "$(dirname "$0")" && pwd -P)
python3 - "$job" "$evidence" <<'PY'
import re, sys
from pathlib import Path
job, evidence = map(Path, sys.argv[1:])
suite, host = job/'suite', job/'host'
previous = evidence.parent/'task-068da8869f93/observed'
def names(log):
    return set(re.findall(r'^test (\S+) \.\.\. ignored,', log.read_text(), re.M))
for mode in ('default', 'experimental'):
    old = names(previous/f'shared-{mode}.log')
    assert len(old) == 5 and names(suite/f'shared-{mode}.log') == old
    for name in sorted(old):
        log = next(p for p in suite.glob(f'ignored-{mode}-*.log') if f'test {name} ... ok' in p.read_text())
        print(mode, name, log.name, 'PASS')
    print(mode, 'old_view_after_upgrade', f'fence-{mode}.log', 'PASS')
assert 'certificate not currently valid' in (suite/'control-expired-fixture.log').read_text()
assert 'fixture required' in (suite/'control-missing-fixture.log').read_text()
for folder, files in [(suite, ['binary.txt','signer-binary.txt','fence-images.txt','process-images.txt','dependencies-*.txt']),
                      (host, ['artifacts.txt','process.txt','dependencies.txt','verifier-*.txt'])]:
    for pattern in files:
        paths = list(folder.glob(pattern))
        assert paths
        for p in paths:
            data = p.read_text()
            assert data and not re.search(r'(?i)\b(?:java|javac|jvm|jni|jar|gradle|kotlinc|libjvm|libjli|gradlew)\b', data), p
            print(folder.name, p.name, len(data.splitlines()), 'lines checked')
PY
