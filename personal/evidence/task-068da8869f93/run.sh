#!/bin/bash
# Offline synthetic audit of the five fixture-gated personal shared tests.
set -euo pipefail
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_DIRECTORY' >&2; exit 2; }
case "$1" in /*) ;; *) echo 'absolute output required' >&2; exit 2;; esac
[ ! -e "$1" ] || { echo 'output already exists' >&2; exit 2; }

root=$(git rev-parse --show-toplevel)
mkdir -m 700 "$1"
out=$(cd "$1" && pwd -P)
mkdir "$out/tmp"

export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export CARGO_TARGET_DIR="$out/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_NET_OFFLINE=true
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export TMPDIR="$out/tmp"
unset PAWKO_HOST_PLAN PAWKO_FLOW_PACKAGES PAWKO_DISPATCH_CHILD PAWKO_EXCLUSIVE_CHILD PAWKO_RECOVERY_CHILD
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX

sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|jlink|javadoc|javap|javaw|ant|gradle|gradlew|kotlinc|kotlin)$"))'
nsh=/private/tmp/pawko-nsh-v08-100/nsh/bin/nsh
input1="$root/build/task-e51875c811f2-output1"
input2="$root/build/task-e51875c811f2-output2"
expired="$root/build/task-e51875c811f2-signed"

check() { [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ] || { echo "digest mismatch: $1" >&2; exit 1; }; }
for input in "$input1" "$input2"; do
  check "$input/app.json" 7acb621732098b6959993fbf490d6a72d5816dc9e2b433c29d510177c8aa5216
done
check "$input1/bundle.js" 7104e15a0e863756a264044b9a2ecea097b9620c6c28176788df488af69781c7
check "$input2/bundle.js" 4be55dbea8784a01ea560a10306eb9e150b8c3c5c3bd606b85a3218c54a3cff4
check "$input1/capabilities.json" 03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc
check "$input2/capabilities.json" 03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc
check "$nsh" 92ede7a7885812d9f72a05cbb8e9a5d8b34c41f95c77c15f8bd6551caea065eb

cat > "$out/run_logged.py" <<'PY'
import os
import subprocess
import sys
import time

log_path, image_path, label = sys.argv[1:4]
assert sys.argv[4] == "--"
cmd = sys.argv[5:]
seen = set()

def descendants(root_pid):
    result = subprocess.run(
        ["/bin/ps", "-axo", "pid=,ppid=,comm=,args="],
        check=True, text=True, capture_output=True,
    )
    rows = []
    for line in result.stdout.splitlines():
        parts = line.strip().split(None, 3)
        if len(parts) >= 3:
            rows.append((int(parts[0]), int(parts[1]), parts[2], parts[3] if len(parts) > 3 else ""))
    selected = {root_pid}
    changed = True
    while changed:
        changed = False
        for pid, ppid, _, _ in rows:
            if ppid in selected and pid not in selected:
                selected.add(pid)
                changed = True
    return [row for row in rows if row[0] in selected], selected

with open(log_path, "wb") as log:
    proc = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT)
    while proc.poll() is None:
        rows, pids = descendants(proc.pid)
        for pid, ppid, comm, args in rows:
            seen.add(f"{label} PID {pid} PPID {ppid} COMM {comm} ARGS {args}")
        for pid in sorted(pids):
            scan = subprocess.run(
                ["/usr/sbin/lsof", "-a", "-d", "txt", "-Fn", "-p", str(pid)],
                text=True, capture_output=True,
            )
            for line in scan.stdout.splitlines():
                if line.startswith("n"):
                    seen.add(f"{label} PID {pid} TEXT {line[1:]}")
        time.sleep(0.03)
    code = proc.wait()

with open(image_path, "a") as images:
    for line in sorted(seen):
        images.write(line + "\n")
sys.exit(code)
PY

{
  date -u '+START_UTC=%Y-%m-%dT%H:%M:%SZ'
  uname -a
  cargo --version
  rustc --version
  /usr/bin/sandbox-exec -p "$sandbox" "$nsh" --version
  shasum -a 256 "$nsh" "$root/personal/plan_signer/Cargo.lock" "$root/personal/shared/Cargo.lock"
} > "$out/environment.txt"

date +%s > "$out/epoch"
/usr/bin/sandbox-exec -p "$sandbox" cargo run --offline --locked \
  --manifest-path "$root/personal/plan_signer/Cargo.toml" -- \
  "$input1" "$input2" "$out/signed" > "$out/signer.log" 2>&1
{
  for n in 1 2; do
    /usr/bin/sandbox-exec -p "$sandbox" "$nsh" verify "$out/signed/plan-$n.nshpkg" --root "$out/signed/root.pub"
  done
} > "$out/official-verify.log" 2>&1

sha1=$(shasum -a 256 "$out/signed/plan-1.nshpkg" | cut -d' ' -f1)
sha2=$(shasum -a 256 "$out/signed/plan-2.nshpkg" | cut -d' ' -f1)
root_sha=$(shasum -a 256 "$out/signed/root.pub" | cut -d' ' -f1)
{
  date -u '+SIGNED_UTC=%Y-%m-%dT%H:%M:%SZ'
  shasum -a 256 "$out/signed"/*
  cmp "$out/signed/verified-1.js" "$input1/bundle.js"
  cmp "$out/signed/verified-2.js" "$input2/bundle.js"
} > "$out/signed.txt"

run_logged() {
  python3 "$out/run_logged.py" "$1" "$out/process-images.txt" "$2" -- "${@:3}"
}

run_logged "$out/shared-default.log" shared-default \
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
  --manifest-path "$root/personal/shared/Cargo.toml" --lib
run_logged "$out/shared-experimental.log" shared-experimental \
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
  --manifest-path "$root/personal/shared/Cargo.toml" \
  --features experimental-build-activation --lib

export PAWKO_HOST_PLAN="$out/signed"
export PAWKO_HOST_SHA1="$sha1" PAWKO_HOST_SHA2="$sha2" PAWKO_HOST_ROOT_SHA="$root_sha"
export PAWKO_FLOW_PACKAGES="$out/signed"
export PAWKO_FLOW_SHA1="$sha1" PAWKO_FLOW_SHA2="$sha2"
export PAWKO_FLOW_IDS='["alice","bob","child"]'

tests=(
  exclusive::tests::failed_marker_owner_crash_and_takeover
  handoff::tests::host_dispatch_saved_revision_and_denial
  handoff::tests::selected_inputs_between_independent_installations
  handoff::tests::target_version_and_local_rule_without_input_transfer
  recovery::tests::host_plan_restart_and_concurrent_recovery
)
short=(
  exclusive
  dispatch
  selected-inputs
  local-rule
  recovery
)
for mode in default experimental; do
  for index in "${!tests[@]}"; do
    if [ "$mode" = experimental ]; then
      run_logged "$out/ignored-$mode-${short[$index]}.log" "$mode-${short[$index]}" \
        /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
        --manifest-path "$root/personal/shared/Cargo.toml" \
        --features experimental-build-activation --lib \
        "${tests[$index]}" -- --ignored --exact --nocapture --test-threads=1
    else
      run_logged "$out/ignored-$mode-${short[$index]}.log" "$mode-${short[$index]}" \
        /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
        --manifest-path "$root/personal/shared/Cargo.toml" --lib \
        "${tests[$index]}" -- --ignored --exact --nocapture --test-threads=1
    fi
  done
done

(
  unset PAWKO_HOST_PLAN
  set +e
  run_logged "$out/control-missing-fixture.log" control-missing-fixture \
    /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
    --manifest-path "$root/personal/shared/Cargo.toml" --lib \
    recovery::tests::host_plan_restart_and_concurrent_recovery \
    -- --ignored --exact --nocapture --test-threads=1
  echo "$?" > "$out/control-missing-fixture.exit"
)
grep -F 'PAWKO_HOST_PLAN fixture required' "$out/control-missing-fixture.log" >/dev/null
[ "$(cat "$out/control-missing-fixture.exit")" -ne 0 ]

set +e
run_logged "$out/control-expired-fixture.log" control-expired-fixture \
  /usr/bin/env \
  PAWKO_HOST_PLAN="$expired" \
  PAWKO_HOST_SHA1=09682edfa130b0b7926a046c7ce7c5a432d0741e18cffe02e724535bc80074d6 \
  PAWKO_HOST_SHA2=171eb9cafadee7bf1e3b221feaec685fcef8bf4b5d8c6a32ae2054f2669645fb \
  PAWKO_HOST_ROOT_SHA=f9cf947b0427603f4708b3830b743ca2d537343e87ecf63afbca1e4292e6bf85 \
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
  --manifest-path "$root/personal/shared/Cargo.toml" --lib \
  handoff::tests::selected_inputs_between_independent_installations \
  -- --ignored --exact --nocapture --test-threads=1
expired_code=$?
set -e
echo "$expired_code" > "$out/control-expired-fixture.exit"
[ "$expired_code" -eq 101 ]
grep -F "certificate not currently valid" "$out/control-expired-fixture.log" >/dev/null

signer="$out/target/debug/pawko-plan-test-signer"
{
  /usr/bin/file "$signer"
  /usr/bin/shasum -a 256 "$signer"
  /usr/bin/otool -L "$signer"
} > "$out/signer-binary.txt"

for mode in default experimental; do
  if [ "$mode" = experimental ]; then
    /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
      --manifest-path "$root/personal/shared/Cargo.toml" \
      --features experimental-build-activation --lib \
      --no-run --message-format=json > "$out/cargo-$mode.jsonl" 2>/dev/null
  else
    /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
      --manifest-path "$root/personal/shared/Cargo.toml" --lib \
      --no-run --message-format=json > "$out/cargo-$mode.jsonl" 2>/dev/null
  fi
  python3 - "$out" "$mode" <<'PY'
import json, sys
out, mode = sys.argv[1:]
rows = [json.loads(line) for line in open(f"{out}/cargo-{mode}.jsonl")]
exe = next(row["executable"] for row in rows
           if row.get("reason") == "compiler-artifact"
           and row["target"]["name"] == "pawko_personal_shared"
           and row.get("executable"))
open(f"{out}/executable-{mode}", "w").write(exe)
PY
  exe=$(cat "$out/executable-$mode")
  {
    echo "MODE $mode"
    /usr/bin/file "$exe"
    /usr/bin/shasum -a 256 "$exe"
    /usr/bin/otool -L "$exe"
  } >> "$out/binary.txt"
  if [ "$mode" = experimental ]; then
    /usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked \
      --manifest-path "$root/personal/shared/Cargo.toml" \
      --features experimental-build-activation \
      -e normal,build --prefix none | sort -u > "$out/dependencies-$mode.txt"
  else
    /usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked \
      --manifest-path "$root/personal/shared/Cargo.toml" \
      -e normal,build --prefix none | sort -u > "$out/dependencies-$mode.txt"
  fi
done

if grep -Ei '(^|/)(libjvm|java|javac|jar|jpackage|jlink|javadoc|javap|javaw|ant|gradle|gradlew|kotlinc|kotlin|jni|jvm)([._ -]|$)' \
    "$out/dependencies-default.txt" "$out/dependencies-experimental.txt" \
    "$out/binary.txt" "$out/signer-binary.txt" "$out/process-images.txt"; then
  echo 'unexpected Java-family dependency or process' >&2
  exit 1
fi

python3 - "$out" "${tests[@]}" <<'PY'
import base64
import hashlib
import json
import re
import struct
import sys
from pathlib import Path

out = Path(sys.argv[1])
def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def count(name):
    text = (out / name).read_text()
    return [int(x) for x in re.findall(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored", text)[-1]]
def package(path):
    raw = path.read_bytes()
    size = struct.unpack("<I", raw[8:12])[0]
    header = json.loads(raw[12:12 + size])
    cert = json.loads(base64.b64decode(header["certificate"]["body"]))
    return {
        "sha256": sha(path),
        "build": header["app"]["build"],
        "notBefore": cert["notBefore"],
        "notAfter": cert["notAfter"],
        "certificate_valid_at_signing_run": cert["notBefore"] <= int((out / "epoch").read_text()) <= cert["notAfter"],
    }

files = {
    "root": sha(out / "signed/root.pub"),
    "plan1": package(out / "signed/plan-1.nshpkg"),
    "plan2": package(out / "signed/plan-2.nshpkg"),
    "verified1": sha(out / "signed/verified-1.js"),
    "verified2": sha(out / "signed/verified-2.js"),
}
ignored = {}
for path in sorted(out.glob("ignored-*.log")):
    ignored[path.stem] = count(path.name)
expected = set(sys.argv[2:])
for mode in ("default", "experimental"):
    baseline = (out / f"shared-{mode}.log").read_text()
    skipped = set(re.findall(r"test (\S+) \.\.\. ignored, requires signed local PAWKO_HOST_PLAN fixture", baseline))
    assert len(expected) == 5 and skipped == expected, skipped
    assert count(f"shared-{mode}.log") == [17, 0, 5]
    executed = set()
    for path in out.glob(f"ignored-{mode}-*.log"):
        assert ignored[path.stem] == [1, 0, 0], path
        executed.update(re.findall(r"test (\S+) \.\.\.", path.read_text()))
    assert executed == expected, executed
assert len(ignored) == 10
assert all(files[p]["certificate_valid_at_signing_run"] for p in ("plan1", "plan2"))
assert (out / "dependencies-default.txt").read_bytes() == (out / "dependencies-experimental.txt").read_bytes()
report = {
    "epoch": int((out / "epoch").read_text()),
    "files": files,
    "baseline": {
        "default": count("shared-default.log"),
        "experimental": count("shared-experimental.log"),
    },
    "ignored": ignored,
    "controls": {
        "missing_fixture_exit": int((out / "control-missing-fixture.exit").read_text()),
        "expired_fixture_exit": int((out / "control-expired-fixture.exit").read_text()),
    },
}
(out / "receipts.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
PY

echo "TASK068_OFFLINE_OK"
