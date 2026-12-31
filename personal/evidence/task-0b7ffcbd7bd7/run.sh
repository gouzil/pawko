#!/bin/bash
# Offline synthetic uncertain approval handoff retest; no model, network or Java.
set -euo pipefail
[ "$#" -eq 1 ] || { echo 'usage: run.sh NEW_ABSOLUTE_OUTPUT_DIRECTORY' >&2; exit 2; }
case "$1" in /*) ;; *) echo 'absolute output required' >&2; exit 2;; esac
[ ! -e "$1" ] || { echo 'output already exists' >&2; exit 2; }
root=$(git rev-parse --show-toplevel)
mkdir -m 700 "$1"
out=$(cd "$1" && pwd -P)
export CARGO_HOME=${PAWKO_CARGO_HOME:-"$root/build/task-f77315418bd4-cargo"}
export CARGO_TARGET_DIR=${PAWKO_ACT_TARGET:-"$out/target"}
export CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|jlink|javadoc|javap|javaw|ant|gradle|gradlew|kotlinc|kotlin)$"))'
fixture=${PAWKO_ACT_FIXTURE:-/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161}
revision="$root/personal/evidence/task-3e584a018c3b/observed/generated-bundle.js"
check() { [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$2" ] || { echo "digest mismatch: $1" >&2; exit 1; }; }
check "$fixture/bundle-1.js" 6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9
check "$fixture/capabilities.json" 03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc
check "$revision" f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5
manifest="$root/personal/evidence/task-a0b854a2883a/native/Cargo.toml"
/usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
  --manifest-path "$root/personal/trust/Cargo.toml" --lib 2>&1 | tee "$out/trust.log"
PAWKO_ACT_JOB="$out/default-job" PAWKO_ACT_FIXTURE="$fixture" \
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" \
  --test activation_transaction -- --nocapture 2>&1 | tee "$out/default.log"
PAWKO_ACT_JOB="$out/prior-job" PAWKO_ACT_FIXTURE="$fixture" \
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" \
  --features experimental --test activation_transaction -- --nocapture 2>&1 | tee "$out/prior.log"
PAWKO_ACT_JOB="$out/upgrade-job" PAWKO_ACT_FIXTURE="$fixture" \
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" \
  --features upgrade --test activation_transaction -- --nocapture 2>&1 | tee "$out/upgrade.log"
PAWKO_ACT_JOB="$out/experimental-job" PAWKO_ACT_FIXTURE="$fixture" \
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" \
  --features receipts --test activation_transaction -- --nocapture 2>&1 | tee "$out/experimental.log"
/usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
  --manifest-path "$root/personal/shared/Cargo.toml" --lib 2>&1 | tee "$out/shared.log"
/usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
  --manifest-path "$root/personal/shared/Cargo.toml" --features experimental-build-activation --lib \
  2>&1 | tee "$out/shared-experimental.log"
PAWKO_AFF_JOB="$out/aff-default-job" \
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
  --manifest-path "$root/personal/evidence/task-aff0e45e482c/native/Cargo.toml" \
  --test protected_reopen 2>&1 | tee "$out/aff-default.log"
PAWKO_AFF_JOB="$out/aff-experimental-job" \
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked \
  --manifest-path "$root/personal/evidence/task-aff0e45e482c/native/Cargo.toml" \
  --features experimental --test protected_reopen 2>&1 | tee "$out/aff-experimental.log"
/usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" \
  --features receipts --test activation_transaction --no-run --message-format=json > "$out/cargo.jsonl" 2>/dev/null
python3 - "$out" <<'PY'
import json, sys
out = sys.argv[1]
rows = [json.loads(line) for line in open(out + '/cargo.jsonl')]
exe = next(r['executable'] for r in rows if r.get('reason') == 'compiler-artifact' and r['target']['name'] == 'activation_transaction' and r.get('executable'))
open(out + '/executable', 'w').write(exe)
PY
exe=$(cat "$out/executable")
{
  /usr/bin/file "$exe"
  /usr/bin/shasum -a 256 "$exe"
  /usr/bin/otool -L "$exe"
  /usr/bin/shasum -a 256 "$out/experimental-job/public/"*
  /usr/bin/shasum -a 256 "$out/experimental-job/unsigned/"*
} > "$out/binary.txt"
sha256sum() { shasum -a 256 "$@"; }
sha256sum "$root/personal/evidence/task-a0b854a2883a/native/Cargo.lock" >> "$out/binary.txt"
cp "$out/experimental-job/process-images.txt" "$out/process-images.txt"
/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked --manifest-path "$manifest" --features receipts -e normal,build --prefix none | sort -u > "$out/dependencies.txt"
if grep -Ei '(^|/)(libjvm|java|jni|jvm|gradle|kotlin)([._ -]|$)' "$out/dependencies.txt" "$out/binary.txt" "$out/process-images.txt"; then
  exit 1
fi
grep -F 'UPGRADE_DENIED started' "$out/experimental.log" >/dev/null
grep -F 'UPGRADE_DENIED floor' "$out/experimental.log" >/dev/null
grep -F 'UPGRADE_LATE_CALLBACK_DENIED' "$out/experimental.log" >/dev/null
grep -F 'UPGRADE_OK happy' "$out/experimental.log" >/dev/null
grep -F 'UPGRADE_OK reconnect' "$out/experimental.log" >/dev/null
grep -F 'SIGNER_REPORT_UNCHANGED packages_signed=3' "$out/prior.log" >/dev/null
grep -F 'SIGNER_REPORT_UNCHANGED packages_signed=4' "$out/experimental.log" >/dev/null
for entry in 'RECEIPT_OK accepted' 'RECEIPT_BLOCK absent' 'RECEIPT_BLOCK unsettled' \
    'RECEIPT_BLOCK legacy' 'RECEIPT_BLOCK expired' 'RECEIPT_BLOCK revoked' 'RECEIPT_BLOCK mid_revoke' \
    'RECEIPT_CHILD interrupted_after_approval' 'RECEIPT_CHILD interrupted_after_commit' 'RECEIPT_LATE_DENIED'; do
  grep -F "$entry" "$out/experimental.log" >/dev/null
done
python3 - "$out" <<'PYPROOF'
import json, hashlib, sys
from pathlib import Path
out = Path(sys.argv[1])
job = out / "experimental-job"
manifest = json.loads((job / "public/signer-report.json").read_text())
candidate = next((job / "public").glob("v3.*"))
assert hashlib.sha256(candidate.read_bytes()).hexdigest() == manifest["v3_sha256"]
reports = {}
for case in ["accepted", "absent", "unsettled", "crash", "publish_exit", "late", "rollback", "expired", "mid_revoke"]:
    head = job / "scenarios" / ("upgrade-receipt-" + case) / "head"
    log = [json.loads(l) for l in (head / "publishes.log").read_text().splitlines()]
    history = [json.loads(l) for l in (head / "accepted.log").read_text().splitlines()]
    pointer = json.loads((head / "head.json").read_text())
    final = 6 if case in {"accepted", "crash", "publish_exit", "late"} else 3 if case in {"absent", "unsettled"} else 4
    assert [entry["version"] for entry in history] == list(range(1, final + 1))
    assert pointer["version"] == final and bytes(pointer["digest"]).hex() == history[-1]["digest"]
    assert len(log) == max(4, final) and log[3]["phase"] == "approved" and log[3]["outcome"] == "unknown"
    if final >= 4:
        assert log[3]["written_digest"] == history[3]["digest"]
        raw = (head / ("record-" + history[3]["digest"])).read_bytes()
        assert hashlib.sha256(raw).hexdigest() == history[3]["digest"]
        body = json.loads(raw)
        assert body["operation"] == history[3]["operation"] and body["package_digest"] == manifest["v3_sha256"]
    reports[case] = {"published":log, "accepted":history, "pointer":pointer}
(out / "receipts.json").write_text(json.dumps(reports, indent=2) + "\n")
print("RECEIPT_CROSSCHECK_OK approved_attempts_per_scenario=1 ledger_sequences=9")
PYPROOF
echo "ACT_RETEST_OK"
