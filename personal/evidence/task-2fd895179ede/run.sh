#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
job=$(mktemp -d /private/tmp/pawko-n06.XXXXXXXX)
trap 'rm -rf "$job"; test ! -e "$job" && printf "CLEAN temporary=%s\n" "$job"' EXIT
trap 'exit 1' INT TERM HUP
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
base=$(git -C "$root" rev-parse 8659e6fff8e5^{commit})
native=personal/evidence/task-d4c94dd59161/native
source="$root/build/task-d4c94dd59161-live3"
model=personal/evidence/task-d4c94dd59161/observed/run3-create.json
assets=/tmp/pawko-nsh-v08-100
sandbox='(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
printf 'temporary=%s personal=%s\n' "$job" "$base"
date -u +%FT%TZ
uname -ms
rustc --version
cargo --version
test "$(git -C "$assets/nsh-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85
test -z "$(git -C "$assets/nsh-source" status --porcelain)"
echo 'NSH source=9b9260cd8ce04e797729e424c6188f79715bce85'
git -C "$root" archive "$base" "$native" "$model"     personal/policy.rs personal/split.rs personal/shared personal/trust | tar -xf - -C "$job"
git -C "$root" show "$base:personal/evidence/task-068da8869f93/run.sh" |     sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
git -C "$root" show "$base:personal/evidence/task-121b7c5185e0/run.sh" |     sed -n '/^python3 - .*<<.*PY/,$p' | sed '1d;/^PY$/,$d' | sed 's/resource_limit/offline_model/g; s/(deny network\* (remote ip))/(deny network*)/' > "$job/exe.py"
shasum -a 256 -c <<SUM
6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9  $source/output-1/build/bundle.js
4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc  $source/output-2/build/bundle.js
5c6c261d281c2dbf7e4f3e962281b7f93b1c3e6eeaa2912adecd8e65de12ed15  $job/$model
SUM
shasum -a 256 "$here/"{run.sh,n06.rs,wire.py} "$job/$native/Cargo.lock"
/usr/bin/sandbox-exec -p "$sandbox" python3 -B "$here/wire.py" "$job/$native/tests"

observe() {
    local label=$1
    shift
    python3 -B "$job/monitor.py" "$job/$label.log" "$job/images" "$label" -- /usr/bin/sandbox-exec "$@" || {
        if [[ "$label" == build ]]; then
            grep -v '^{' "$job/$label.log" | tail -40 || true
            python3 -B - "$job/$label.log" <<'PY'
import json, sys
for line in open(sys.argv[1]):
    if line.startswith("{"):
        message = json.loads(line).get("message", {})
        if message.get("level") == "error":
            print(message.get("rendered", ""))
PY
        else
            cat "$job/$label.log"
        fi
        return 1
    }
}
manifest="$job/$native/Cargo.toml"
observe build -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" --test offline_model --no-run --message-format=json-render-diagnostics
grep '^{' "$job/build.log" > "$job/cargo.jsonl"
python3 -B "$job/exe.py" "$job"
exe=$(cat "$job/executable")
grep -F '(deny network*)' "$job/sandbox.sb"
for case_name in content revoked-next version expanded revoked-both; do
    install="$job/$case_name"
    mkdir -p "$install/output-"{1,2}/build
    for n in 1 2; do
        cp "$source/output-$n/build/bundle.js" "$install/output-$n/build/"
    done
    cp "$job/$model" "$install/model-create.json"
    for phase in review reopen; do
        label="$case_name-$phase"
        PAWKO_N06_CASE="$case_name" PAWKO_N06_PHASE="$phase" PAWKO_REPLAY_DIR="$install" \
            observe "$label" -f "$job/sandbox.sb" "$exe" --ignored --exact signed_pages_without_model --nocapture
        cat "$job/$label.log"
        grep -F '1 passed; 0 failed' "$job/$label.log" >/dev/null
    done
done
test "$(awk '/^N06 case=/{print $4}' "$job/"{*-review,*-reopen}.log | sort -u | wc -l | tr -d ' ')" = 10
/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked --manifest-path "$manifest" -e normal,build,dev --prefix none > "$job/tree"
file "$exe"
shasum -a 256 "$exe" "$job/"*/v*.nshpkg
otool -L "$exe" | tee "$job/linked"
nm "$exe" > "$job/symbols"
strings "$exe" > "$job/strings"
sed "s|$job|JOB|g" "$job/tree" | sort -u
for entry in tree linked images symbols strings; do
    if LC_ALL=C grep -Ei 'libjvm|libjli|JNI_OnLoad|JNI_CreateJavaVM|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](java|javaw|javac|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$job/$entry"; then exit 1; fi
    echo "SCAN $entry rows=$(wc -l < "$job/$entry") java_runtime_hits=0"
done
test -z "$(find "$job/target" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
grep -E ' TEXT .*/(cargo|rustc|clang|ld|offline_model-[0-9a-f]+)$' "$job/images" | awk '!seen[$1,$NF]++'
shasum -a 256 "$job/images"
echo N06_OFFLINE_NO_JAVA_OK
