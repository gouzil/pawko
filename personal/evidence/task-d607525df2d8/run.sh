#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
job=$(mktemp -d /private/tmp/pawko-n05-album.XXXXXXXX)
trap 'rm -rf "$job"; test ! -e "$job" && printf "CLEAN temporary=%s\n" "$job"' EXIT
trap 'exit 1' INT TERM HUP
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export RUSTC="${PATH%%:*}/rustc" CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
export CARGO_TARGET_DIR="$job/target" TMPDIR="$job"
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
base=49feeca439d62ebf9b9496e7383b17dffdc63f21
core=34b46f63441823e82b70566f5fb4018c965b3af1
native=personal/evidence/task-d4c94dd59161/native
assets=/tmp/pawko-nsh-v08-100
sandbox='(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javaw|javac|jar|jpackage|jlink|javap|javadoc|gradle|gradlew|kotlinc|kotlin|mvn|ant)$"))'
printf 'temporary=%s personal=%s album=%s\n' "$job" "$base" "$core"
date -u +%FT%TZ
uname -ms
rustc --version
cargo --version
test "$(git -C "$assets/nsh-source" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85
test -z "$(git -C "$assets/nsh-source" status --porcelain)"
echo 'NSH source=9b9260cd8ce04e797729e424c6188f79715bce85'
git -C "$root" archive "$base" "$native" personal/policy.rs personal/split.rs personal/shared personal/trust | tar -xf - -C "$job"
git -C "$root" archive "$core" shared/album | tar -xf - -C "$job"
for path in src/{lib,task,services,render,agent}.rs src/bin/pawko-album-gate.rs vendor/policy.rs tests/native_album_flow.rs; do
    hash=$(git -C "$root" rev-parse "$core:shared/album/$path")
    test "$hash" = "$(git hash-object "$job/shared/album/$path")"
    printf '%s %s\n' "$hash" "$path"
done
git -C "$root" show "$base:personal/evidence/task-068da8869f93/run.sh" |     sed -n '/^cat .*run_logged.py.*<<.*PY/,$p' | sed '1d;/^PY$/,$d' > "$job/monitor.py"
git -C "$root" show "$base:personal/evidence/task-121b7c5185e0/run.sh" |     sed -n '/^python3 - .*<<.*PY/,$p' | sed '1d;/^PY$/,$d' | sed 's/resource_limit/n05/g; s/(deny network\* (remote ip))/(deny network*)/' > "$job/exe.py"
cp "$here/n05.rs" "$job/$native/tests/"
cp "$here/album.js" "$job/$native/tests/n05-album.js"
manifest="$job/$native/Cargo.toml"
mkdir -p "$job/$native/src/bin"
cp "$job/shared/album/src/bin/pawko-album-gate.rs" "$job/$native/src/bin/"
cat >> "$manifest" <<'TOML'
pawko-album = { path = "../../../../shared/album" }
base64 = "=0.22.1"
libc = "=0.2.192"
serde = { version = "=1.0.229", features = ["derive"] }
TOML
/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --manifest-path "$manifest" -e normal,build,dev --prefix none > "$job/tree"
echo "1a24544bc37628453da708e7f6311b0de17b7f9d7b148f669ca6c25f529a2ae0  $job/$native/Cargo.lock" | shasum -a 256 -c -
shasum -a 256 "$here/"{run.sh,n05.rs,album.js}
/usr/bin/sandbox-exec -p "$sandbox" python3 -B - "$job" <<'PY'
import base64, hashlib, pathlib, re, sys

job = pathlib.Path(sys.argv[1])
fixture = (job / "shared/album/tests/native_album_flow.rs").read_text()
for case in ("revoked", "issued"):
    install = job / case
    (install / "destination").mkdir(parents=True)
    (install / "positive").mkdir()
    (install / "destination/sentinel.txt").write_bytes(b"synthetic sentinel")
    for name in ("red", "blue"):
        encoded = re.search(r'let ' + name + r'=STANDARD.decode\("([^"]+)"\)', fixture)
        photo = base64.b64decode(encoded[1], validate=True)
        (install / (name + ".png")).write_bytes(photo)
        print(case, name, len(photo), hashlib.sha256(photo).hexdigest())
PY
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
observe build -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" --test n05 --no-run --message-format=json-render-diagnostics
grep '^{' "$job/build.log" > "$job/cargo.jsonl"
python3 -B "$job/exe.py" "$job"
exe=$(cat "$job/executable")
echo "b2c1759127727387f1172f4419ba2efc96332a7012a1ab4e87ffa7d2874d28f6  $job/shared/album/Cargo.lock" | shasum -a 256 -c -
observe gate-build -p "$sandbox" cargo build --offline --locked --manifest-path "$manifest" --bin pawko-album-gate
export PAWKO_N05_GATE="$job/target/debug/pawko-album-gate"
python3 -B - "$job/sandbox.sb" "$exe" "$PAWKO_N05_GATE" <<'PY'
import json, pathlib, sys

profile = pathlib.Path(sys.argv[1])
executable, gate = (f"(literal {json.dumps(path)})" for path in sys.argv[2:])
old = f"(deny process-exec (require-not {executable}))"
new = f"(deny process-exec (require-all (require-not {executable}) (require-not {gate})))"
text = profile.read_text()
assert text.count(old) == 1
profile.write_text(text.replace(old, new))
PY
grep -F '(deny network*)' "$job/sandbox.sb"
for case_name in revoked issued; do
    for phase in initial reopen; do
        label="$case_name-$phase"
        PAWKO_N05_CASE="$case_name" PAWKO_N05_PHASE="$phase" PAWKO_N05_DIR="$job/$case_name"             observe "$label" -f "$job/sandbox.sb" "$exe" --ignored --exact album_preview_and_export --nocapture
        cat "$job/$label.log"
        grep -F '1 passed; 0 failed' "$job/$label.log" >/dev/null
    done
done
test "$(awk '/^N05 case=/{print $4}' "$job/"{revoked,issued}-{initial,reopen}.log | sort -u | wc -l | tr -d ' ')" = 4
file "$exe" "$PAWKO_N05_GATE"
shasum -a 256 "$exe" "$PAWKO_N05_GATE" "$job/"*/private-album.html "$job/revoked/positive/"Pawko-*.html
otool -L "$exe" "$PAWKO_N05_GATE" | tee "$job/linked"
nm "$exe" "$PAWKO_N05_GATE" > "$job/symbols"
strings "$exe" "$PAWKO_N05_GATE" > "$job/strings"
sed "s|$job|JOB|g" "$job/tree" | sort -u
for entry in tree linked images symbols strings; do
    if LC_ALL=C grep -Ei 'libjvm|libjli|JNI_OnLoad|JNI_CreateJavaVM|JavaVM.framework|JavaNativeFoundation|[.]jar$|[.]class$|[.]jmod$|[/](java|javaw|javac|gradle|mvn|jar|kotlin)([[:space:]]|$)' "$job/$entry"; then exit 1; fi
    echo "SCAN $entry rows=$(wc -l < "$job/$entry") java_runtime_hits=0"
done
test -z "$(find "$job/target" -type f \( -name '*.class' -o -name '*.jar' -o -name '*.jmod' -o -name 'libjvm*' \) -print -quit)"
grep -E ' TEXT .*/(cargo|rustc|clang|ld|n05-[0-9a-f]+|pawko-album-gate)$' "$job/images" | awk '!seen[$1,$NF]++'
shasum -a 256 "$job/images"
echo N05_OFFLINE_NO_JAVA_OK
