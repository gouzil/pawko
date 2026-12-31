#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
job=$(mktemp -d /private/tmp/pawko-n04.XXXXXXXX)
trap 'rm -rf "$job"; test ! -e "$job" && printf "CLEAN temporary=%s\n" "$job"' EXIT
trap 'exit 1' INT TERM HUP
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
export PAWKO_LIVE_DOCKER="$HOME/.local/bin/docker"
base=$(git -C "$root" rev-parse 6a87eae56ce4^{commit})
native=personal/evidence/task-d4c94dd59161/native
live=personal/evidence/task-9db13283055d
assets=/tmp/pawko-nsh-v08-100
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
echo "temporary=$job personal=$base"
date -u +%FT%TZ
uname -ms
rustc --version
cargo --version
test "$(git -C "$assets/nsh-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85
test -z "$(git -C "$assets/nsh-source" status --porcelain)"
/usr/bin/sandbox-exec -p "$sandbox" "$PAWKO_LIVE_DOCKER" image inspect bbf0c3acf77c --format '{{.Id}} {{.Architecture}}'
git -C "$root" archive "$base" "$native" "$live/build.sh" "$live/observed/verified/model-create.json" \
    personal/policy.rs personal/split.rs personal/shared personal/trust \
    personal/{compile_chat_plan.py,plan_host_compile.py,plan_compile.py,plan_probe.py} | tar -xf - -C "$job"
git -C "$root" show "$base:personal/evidence/task-068da8869f93/run.sh" | \
    sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
git -C "$root" show "$base:personal/evidence/task-121b7c5185e0/run.sh" | \
    sed -n '/^python3 - .*<<.*PY/,$p' | sed '1d;/^PY$/,$d' | sed 's/resource_limit/offline_model/g; s/(deny network\* (remote ip))/(deny network*)/' > "$job/exe.py"
model="$job/$live/observed/verified/model-create.json"
echo "b486c450c20524864f614fb425f749981913050ad110e9eebb08f0f6c9c9ef08  $model" | shasum -a 256 -c -
/usr/bin/sandbox-exec -p "$sandbox" python3 -B - "$model" <<'PY' | \
    /usr/bin/sandbox-exec -p "$sandbox" python3 -B "$job/personal/compile_chat_plan.py" \
       --output "$job/source" --app com.example.chat-split --build 1 --travel
import json, sys
r = json.load(open(sys.argv[1]))
assert r["accepted"]
print(json.dumps(r["plan"]))
PY
shasum -a 256 "$here/"{run.sh,n04.rs,wire.py,ManualBoundaryProbe.tsx} "$job/$native/Cargo.lock"
/usr/bin/sandbox-exec -p "$sandbox" python3 -B "$here/wire.py" "$job/$native/tests" "$job/source"
/usr/bin/sandbox-exec -p "$sandbox" /bin/bash "$job/$live/build.sh" "$job/source" "$job/built"
mkdir "$job/install"
cp "$job/built/build/"{bundle.js,capabilities.json} "$job/install/"
echo "03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc  $job/install/capabilities.json" | shasum -a 256 -c -

observe() {
    local label=$1
    shift
    python3 -B "$job/monitor.py" "$job/$label.log" "$job/images" "$label" -- /usr/bin/sandbox-exec "$@" || {
        if [[ "$label" == build ]]; then
            grep -v '^{' "$job/$label.log" | tail -70 || true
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
export PAWKO_REPLAY_DIR="$job/install"
for phase in setup manual reopen; do
    export PAWKO_N04_PHASE="$phase"
    echo "RUN phase=$phase"
    observe "$phase" -f "$job/sandbox.sb" "$exe" --ignored --exact signed_pages_without_model --nocapture
    cat "$job/$phase.log"
done
grep '^N04_RESULT ' "$job/"{manual,reopen}.log
/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked --manifest-path "$manifest" -e normal,build,dev --prefix none > "$job/tree"
file "$exe"
shasum -a 256 "$exe" "$job/install/"v*.nshpkg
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
echo N04_OFFLINE_NO_JAVA_OK
