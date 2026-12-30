#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
cd "$root"
mode=${1:-fixed}
[[ "$mode" == baseline || "$mode" == fixed ]]
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /private/tmp/pawko-n02.XXXXXXXX)
trap 'rm -rf "$job"; test ! -e "$job" && printf "CLEAN temporary=%s\n" "$job"' EXIT
trap 'exit 1' INT TERM HUP
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
base=$(git rev-parse 3096635a79ee^{commit})
fixture=personal/evidence/task-d4c94dd59161
native=$fixture/native
activation=personal/evidence/task-80615a95d31b/native
n03=personal/evidence/task-c27104ec9971
inputs=${PAWKO_REPLAY_SOURCE:-"$root/build/task-d4c94dd59161-live3"}
assets=/tmp/pawko-nsh-v08-100
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
echo "temporary=$job personal=$base mode=$mode"
date -u +%FT%TZ
uname -ms
rustc --version
cargo --version
echo "nsh=$(git -C "$assets/nsh-source" rev-parse HEAD)"
test "$(git -C "$assets/nsh-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85
test -z "$(git -C "$assets/nsh-source" status --porcelain)"
git archive "$base" "$native" "$activation/tests/activation_transaction.rs" "$n03" \
    personal/policy.rs personal/split.rs personal/shared personal/trust | tar -xf - -C "$job"
git show "$base:$activation/Cargo.toml" > "$job/$native/Cargo.toml"
git show "$base:personal/evidence/task-068da8869f93/run.sh" | sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
git show "$base:personal/evidence/task-121b7c5185e0/run.sh" | sed -n '/^python3 - .*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/exe-template.py"
cp "$job/$activation/tests/activation_transaction.rs" "$job/$native/tests/"
cp "$here/n02.rs" "$job/$native/tests/"
shasum -a 256 "$job/$native"/{Cargo.lock,tests/activation_transaction.rs} "$here"/{run.sh,n02.rs,wire.py}
python3 -B "$here/wire.py" "$job/$native/tests"
mkdir -p "$job/unsigned"

if [[ "$mode" == baseline ]]; then
    cp "$inputs/output-1/build/bundle.js" "$job/unsigned/bundle-1.js"
    cp "$inputs/output-2/build/bundle.js" "$job/unsigned/bundle-2.js"
    cp "$inputs/output-2/build/capabilities.json" "$job/unsigned/capabilities.json"
    (
        cd "$job/unsigned"
        printf '%s\n' \
          '6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9  bundle-1.js' \
          '4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc  bundle-2.js' | shasum -a 256 -c -
    )
else
    cp personal/shared/src/page.rs "$job/personal/shared/src/page.rs"
    shasum -a 256 personal/{compile_chat_plan.py,plan_host_compile.py,shared/src/page.rs} "$here/fixture.py"
    /usr/bin/sandbox-exec -p "$sandbox" python3 -B "$here/fixture.py" "$root/personal" "$job/sources"
    # Same cached NSH and TypeScript Linux tools used by the original build.
    docker=/Users/gouzi/.local/bin/docker
    chmod 777 "$job/unsigned"
    /usr/bin/sandbox-exec -p "$sandbox" "$docker" run --rm --pull=never --network none --read-only \
      --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 \
      --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m \
      --mount "type=bind,src=$assets/linux/nsh,dst=/tool,readonly" \
      --mount "type=bind,src=$assets/typescript-linux-arm64,dst=/compiler,readonly" \
      --mount "type=bind,src=$job/sources,dst=/input,readonly" \
      --mount "type=bind,src=$job/unsigned,dst=/output" \
      --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache --env NSH_TSC=/compiler/package/lib/tsc \
      bbf0c3acf77c22871590aa7e904b993b20c780696ecf5aa7c04ca1fc0ed1496d /bin/sh -ec '
        for tool in java javaw javac jar jpackage jlink javap javadoc gradle gradlew kotlinc kotlin mvn ant; do
          if command -v "$tool"; then exit 1; fi
        done
        test ! -e /usr/lib/jvm
        /tool/bin/nsh --version
        if command -v ldd >/dev/null; then ldd /tool/bin/nsh; fi
        run_nsh() {
          /tool/bin/nsh "$@" &
          child=$!
          printf "NSH_PROCESS pid=%s command=%s\n" "$child" "$1"
          wait "$child"
        }
        for n in 1 2; do
          cp -R "/input/source-$n" "/tmp/app-$n"
          run_nsh check "/tmp/app-$n" --offline
          run_nsh build "/tmp/app-$n" --offline -o "/output/build-$n"
          cp "/output/build-$n/bundle.js" "/output/bundle-$n.js"
        done
        cmp /output/build-1/capabilities.json /output/build-2/capabilities.json
        cp /output/build-2/capabilities.json /output/capabilities.json
        test -z "$(find /output -type f \( -name "*.jar" -o -name "*.class" -o -name "*.jmod" \) -print -quit)"
        echo NSH_OFFLINE_OK
      '
fi
shasum -a 256 "$job/unsigned"/{bundle-{1,2}.js,capabilities.json}
cd "$job/$native"

observe() {
    local label=$1
    shift
    python3 -B "$job/monitor.py" "$job/$label.log" "$job/images" "$label" -- /usr/bin/sandbox-exec "$@" || {
        if [[ "$label" == *build ]]; then
            grep -v '^{' "$job/$label.log" | tail -80 || true
        else
            cat "$job/$label.log"
        fi
        return 1
    }
}

compile() {
    local label=$1 test=$2
    shift 2
    observe "$label-build" -p "$sandbox" cargo test --offline --locked --test "$test" "$@" --no-run --message-format=json-render-diagnostics
    grep '^{' "$job/$label-build.log" > "$job/cargo.jsonl"
    sed "s/resource_limit/$test/g" "$job/exe-template.py" > "$job/exe.py"
    python3 -B "$job/exe.py" "$job"
    mv "$job/sandbox.sb" "$job/$label.sb"
    mv "$job/executable" "$job/$label.executable"
}

compile n02 activation_transaction --features experimental
export PAWKO_N02_CASE="$mode" PAWKO_ACT_JOB="$job/activation" PAWKO_ACT_FIXTURE="$job/unsigned"
unset PAWKO_ACT_CHILD
observe n02 -f "$job/n02.sb" "$(cat "$job/n02.executable")" --exact activation_transaction --nocapture
cat "$job/n02.log"
grep 'N02_COMPLETE' "$job/n02.log"

if [[ "$mode" == fixed ]]; then
    run_n03="$job/regression"
    mkdir -p "$run_n03/output-2/build"
    cp "$inputs/output-2/build/bundle.js" "$run_n03/output-2/build/bundle.js"
    printf '%s\n' "4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc  $run_n03/output-2/build/bundle.js" | shasum -a 256 -c -
    git -C "$root" show "$base:$fixture/observed/run3-revision.json" > "$run_n03/model-revision.json"
    python3 -B "$job/$n03/wire.py" tests
    compile n03 offline_model
    export PAWKO_REPLAY_DIR="$run_n03"
    for phase in sign a-edit b-edit a-reopen b-reopen; do
        export PAWKO_N03_PHASE="$phase"
        observe "n03-$phase" -f "$job/n03.sb" "$(cat "$job/n03.executable")" --ignored --exact signed_pages_without_model --nocapture
        cat "$job/n03-$phase.log"
    done
    echo N03_CURRENT_HOST_OK
fi

/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked --features experimental -e normal,build,dev --prefix none > "$job/tree"
sed "s|$job|JOB|g" "$job/tree" | sort -u
for record in "$job"/*.executable; do
    exe=$(cat "$record")
    file "$exe"
    shasum -a 256 "$exe"
    otool -L "$exe" | tee -a "$job/linked"
    nm "$exe" >> "$job/symbols"
    strings "$exe" >> "$job/strings"
done
for entry in tree images linked symbols strings; do
    if LC_ALL=C grep -Ei 'libjvm|libjli|JNI_OnLoad|JNI_CreateJavaVM|JNI_GetCreatedJavaVMs|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](java|javaw|javac|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$job/$entry"; then exit 1; fi
    echo "SCAN $entry rows=$(wc -l < "$job/$entry") java_runtime_hits=0"
done
test -z "$(find "$job/target" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
grep -E ' TEXT .*/(cargo|rustc|clang|ld|activation_transaction-[0-9a-f]+|offline_model-[0-9a-f]+)$' "$job/images" | awk '!seen[$1,$NF]++'
shasum -a 256 "$job/images"
echo "NO_JAVA_ARTIFACTS mode=$mode"
