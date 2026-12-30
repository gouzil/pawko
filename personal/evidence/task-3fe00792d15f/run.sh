#!/bin/bash
set -euo pipefail
evidence=$(cd "$(dirname "$0")" && pwd -P)
cd "$(git rev-parse --show-toplevel)"
root=$PWD
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export RUSTC="${PATH%%:*}/rustc"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$PWD/build/task-f77315418bd4-cargo"}
export CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true PYTHONDONTWRITEBYTECODE=1
unset P05_PARENT P05_CASE P05_MODE RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
job=$(mktemp -d /private/tmp/pawko-p05-fence.XXXXXXXX)
trap 'rm -rf "$job"' EXIT
mkdir "$job/tmp"
export TMPDIR="$job/tmp" CARGO_TARGET_DIR="$job/target"
core=$(git rev-parse fa2fa46^{commit})
base=$(git rev-parse 80b25f6^{commit})
legacy=personal/evidence/task-51a2f6b7c8dd/p05.rs
git diff --exit-code 45fbb48 "$base" -- "$legacy"
git diff --exit-code "$core" c3dc683 -- shared/album/src/memory
git archive "$core" shared/album | tar -x -C "$job"
git archive "$base" personal/shared personal/trust personal/policy.rs personal/split.rs "$legacy" personal/evidence/task-0d0add6e195d/Cargo.lock | tar -x -C "$job"
for path in shared/album/src/{memory.rs,memory/durable.rs,services.rs} shared/album/vendor/policy.rs personal/shared/src/exclusive.rs "$legacy"; do
    actual=$(git hash-object "$job/$path")
    case "$path" in shared/*) pin=$core ;; *) pin=$base ;; esac
    test "$actual" = "$(git rev-parse --verify "$pin:$path")"
    echo "$actual $path"
done
echo "core=$core personal=$base evidence=$(git rev-parse c3dc683) fixture=$(git rev-parse 45fbb48)"
album="$job/shared/album"
cp "$job/personal/evidence/task-0d0add6e195d/Cargo.lock" "$album/Cargo.lock"
echo 'pawko-personal-shared = { path = "../../personal/shared" }' >> "$album/Cargo.toml"
echo '#[cfg(test)] mod personal_p05;' >> "$album/src/lib.rs"
# The current provider is optional while a receipt is unknown.
sed -E 's/\.provider\(\), "(memory-[a-z]+)"/.provider(), Some("\1")/' "$job/$legacy" > "$album/src/personal_p05.rs"
mkdir "$album/src/personal_p05"
cp "$evidence/fence.rs" "$album/src/personal_p05/fence.rs"
echo 'mod fence;' >> "$album/src/personal_p05.rs"
cd "$album"
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|javap|javadoc|jlink|jpackage|ant|gradle|gradlew|kotlin|kotlinc|mvn)$"))'
run() { /usr/bin/sandbox-exec -p "$sandbox" "$@"; }
rustc --version
cargo --version
run cargo tree --offline --locked --features experimental-memory -e normal,build,dev --prefix none | sort -u > "$job/tree"
git -C "$root" show "$base:personal/evidence/task-068da8869f93/run.sh" | sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
monitor() {
    python3 "$job/monitor.py" "$job/$1.log" "$job/images" "$1" -- /usr/bin/sandbox-exec -p "$sandbox" "${@:2}" || {
        tail -60 "$job/$1.log"
        return 1
    }
}
monitor build cargo test --offline --locked --features experimental-memory --lib --no-run
exe=$(find "$job/target/debug/deps" -type f -name 'pawko_album-*' -perm -111)

test -x "$exe"
file "$exe"
otool -L "$exe"
shasum -a 256 "$exe" Cargo.lock "$evidence/fence.rs" "$evidence/run.sh"
monitor host "$exe" personal_p05:: --nocapture --test-threads=1
cat "$job/host.log"
grep -Fq '2 passed; 0 failed' "$job/host.log"
test "$(grep -c '^DURABLE ' "$job/host.log")" = 8
test "$(grep -c '^OLD_INJECTION ' "$job/host.log")" = 8
test "$(grep -c '^INDEPENDENT ' "$job/host.log")" = 8
test "$(grep -c '^REOPEN ' "$job/host.log")" = 26
test "$(grep -c '^KNOWN ' "$job/host.log")" = 2
test "$(grep -c '^EXIT ' "$job/host.log")" = 2
grep -Fq "TEXT $exe" "$job/images"
nm -C "$exe" > "$job/symbols"
strings "$exe" > "$job/strings"
otool -L "$exe" > "$job/linked"
for input in images tree linked symbols strings; do
    if grep -Ei '(^|[/[:space:]])(java|javaw|javac|jar|jpackage|jlink|kotlinc|gradle|gradlew|libjvm|libjli|jvm|jni)([./_ -]|$)|JNI_CreateJavaVM|JNI_OnLoad|libjvm|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$' "$job/$input"; then exit 1; fi
    echo "NO_JAVA $input lines=$(wc -l < "$job/$input") hits=0"
done
sed "s|$job|JOB|g" "$job/tree"
for phase in build host; do
    grep -E "^$phase PID .* COMM " "$job/images" | sed 's/ ARGS .*//' | sed -n '1,5p'
    grep -E "^$phase PID .* COMM " "$job/images" | sed 's/^.* COMM //;s/ ARGS .*//' | sort -u
done
grep -E '^host PID .* TEXT .*/pawko_album-' "$job/images" | sed -n 1,3p
find "$job/target" -type f \( -iname '*.jar' -o -iname '*.class' -o -iname '*.jmod' -o -iname '*libjvm*' \) > "$job/java-files"
test ! -s "$job/java-files"
echo NO_JAVA_target_files=0
echo P05_PERSONAL_OFFLINE_OK
