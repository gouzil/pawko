#!/bin/bash
# Independent installs reuse only fixed synthetic inputs and the locked offline build.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
[[ $# == 1 && "$1" == /private/tmp/* && ! -e "$1" ]] || { echo 'expected fresh /private/tmp directory' >&2; exit 2; }
unset PAWKO_QUEUE_PHASE
PAWKO_QUEUE_FIXTURE=1 personal/evidence/task-85badbc87ee3/run.sh "$1"
job=$(cd "$1" && pwd -P)
exe=$(cat "$job/install/executable")
export PAWKO_REPLAY_TARGET="$job/target" PAWKO_REPLAY_SOURCE="$job/source"
export PAWKO_CARGO_HOME=${PAWKO_CARGO_HOME:-"$PWD/build/task-f77315418bd4-cargo"}
export CARGO_NET_OFFLINE=true
unset PAWKO_BUILD_GUARD PAWKO_CROSS_PHASE PAWKO_CROSS_MODE PAWKO_FAILURE_RECOVER PAWKO_START_FAILURE PAWKO_CLEANUP_CYCLES
replay() {
    local dir="$job/$1" phase=$2 log=$1-${3:-$2}
    local extra=("PAWKO_RETENTION_PHASE=$phase")
    if [[ $phase != reopen ]]; then extra+=("PAWKO_QUEUE_PHASE=$phase"); fi
    env HOME=/nonexistent TMPDIR="$dir" PATH=/usr/bin:/bin "${extra[@]}" \
        PAWKO_REPLAY_DIR="$dir" /usr/bin/sandbox-exec -f "$dir/sandbox.sb" "$exe" \
        --ignored --exact signed_pages_without_model --nocapture > "$job/$log.log" 2>&1
}
for phase in review list_offline list_read list_preview restore check repeat; do
    replay install "$phase"
done
for name in chat boundary; do
    PAWKO_QUEUE_FIXTURE=1 PAWKO_RETENTION_PHASE=deny personal/evidence/task-4fa6a0097dd9/run.sh "$job/$name" > "$job/$name-deny.log" 2>&1
    [[ $(cat "$job/$name/executable") == "$exe" ]]
    replay "$name" reopen
    replay "$name" review
done
for phase in list_chat_offline list_chat_read list_chat_claim list_chat_repeat; do
    replay chat "$phase"
done
replay boundary list_offline
replay boundary list_mix

# Only mutate this run's synthetic dispatch record. Every denial verifies the
# state snapshot before the replay process exits.
grep -qF 'old_candidate=0 enable_grants=0 host_guard=true same_task=true same_source=true stale_session=denied' "$job/boundary-list_mix.log"
grep -qF 'resume=true repeat=false' "$job/install-restore.log"
records=("$job/boundary"/preview-*-4.json)
[[ ${#records[@]} == 1 && -f "${records[0]}" ]]
record=${records[0]}
original="$job/boundary/dispatch.saved"
mv "$record" "$original"
trap 'mv -f "$original" "$record"' EXIT
fault() {
    replay boundary list_fault "$1"
    grep -F "rejected=$2 candidates_delta=0 activation_delta=0 snapshots_equal=true" "$job/boundary-$1.log"
}
fault missing 'host build record missing'
for field in request scope source base target version bytes; do
    python3 -B - "$original" "$record" "$field" <<'PYTHON'
import json, pathlib, sys
original, record, field = sys.argv[1:]
job = json.loads(pathlib.Path(original).read_text())
if field == 'request':
    job['request'] = 'different-request'
elif field == 'scope':
    job['scope']['app'] = 'com.example.other'
elif field == 'source':
    job['source'] = '0' * 64
elif field == 'version':
    job['target']['version'] = 'changed'
elif field == 'bytes':
    job['target']['package'] = '0' * 64
else:
    job[field]['build'] += 1
pathlib.Path(record).write_text(json.dumps(job))
PYTHON
    case "$field" in
        request|scope) reason='host selection mismatch' ;;
        source) reason='queued source mismatch' ;;
        *) reason='unbound builder proof' ;;
    esac
    fault "$field" "$reason"
done
mv -f "$original" "$record"
trap - EXIT
replay boundary list_mix repeated
grep -qF 'host_guard=true' "$job/boundary-repeated.log"

# Versions uses the independent legacy store with the actual Rust verifier.
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export CARGO_HOME="$PAWKO_CARGO_HOME" CARGO_TARGET_DIR="$job/target"
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
/usr/bin/sandbox-exec -p "$sandbox" cargo build --offline --locked --manifest-path personal/trust/Cargo.toml --bin verify > "$job/verifier.log" 2>&1
/usr/bin/sandbox-exec -p "$sandbox" cargo tree --offline --locked --manifest-path personal/trust/Cargo.toml -e normal,build --prefix none | sort -u > "$job/verifier-tree.txt"
{
    shasum -a 256 "$job/target/debug/verify" personal/trust/Cargo.lock "$job/install/"v{3,4}.nshpkg
    otool -L "$job/target/debug/verify"
} > "$job/verifier-artifacts.txt"
if grep -Ei '(^|/)(java|javac|jvm|jni|jar|gradle|kotlinc|libjvm|libjli|gradlew)([._ -]|$)' "$job"/{artifacts,process,dependencies,verifier-artifacts,verifier-tree}.txt; then exit 1; fi
python=$(python3 -c 'import sys;print(sys.executable)')
for phase in offline restore repeat; do
    env PYTHONPATH="$PWD/personal" HOME=/nonexistent TMPDIR="$job" PATH=/usr/bin:/bin \
        /usr/bin/sandbox-exec -p "$sandbox(deny file-write* (require-not (subpath \"$job\")))" \
        "$python" -B personal/evidence/task-70ef976bdaa5/legacy.py "$job" "$phase" > "$job/legacy-$phase.log" 2>&1
done

python3 -B - "$job" <<'PY'
import json, pathlib, re, sqlite3, sys
job = pathlib.Path(sys.argv[1])
totals = {}
pids = set()
for log in sorted(job.glob('*.log')):
    if log.name.startswith('legacy-') or log.name == 'verifier.log':
        continue
    data = log.read_text().split('running 1 test\n')[-1]
    assert 'test result: ok. 1 passed; 0 failed;' in data, log.name
    assert all(label not in data for label in ['approved test', '"weights":', '"inputs":','合成演示请求','合成的本地标题'])
    pids.add(re.search(r'(?:REVIEW_PID |REOPEN_PID |QUEUE phase=\w+ pid=)(\d+)',data)[1])
assert len(pids)==30, len(pids)
for name in ('install','chat','boundary'):
    conn = sqlite3.connect((job/name/'state.sqlite').as_uri()+'?mode=ro',uri=True)
    rows = {}
    for table, cols in [('requests','request,status'),('candidates','request,build'),('recovery_intents','request,build'),
                        ('activations','request,build'),('startup_attempts','build,outcome'),('current_versions','request,build')]:
        rows[table]=conn.execute(f'select {cols} from {table} order by rowid').fetchall()
    rows['draft_writes']=conn.execute('select count(*) from write_audit').fetchone()[0]
    assert rows['draft_writes']==2 and not rows['recovery_intents']
    assert rows['requests'][1:3]==[('network-preview','pending'),('preview-withdrawn','pending')]
    assert rows['requests'][3:]==[('separate-revision',dict(install='enabled',chat='chat_claimed',boundary='pending')[name])]
    assert rows['activations']==[('replay-1',1)]+([('separate-revision',4)] if name=='install' else [])
    assert rows['current_versions']==rows['activations'][-1:]
    assert rows['startup_attempts']==[(v,'healthy') for v in ([1]*4+[4]*3 if name=='install' else [1]*3)]
    assert conn.execute("SELECT count(*) FROM grant_audit WHERE action like 'network.%'").fetchone()==(0,)
    assert rows['candidates']==[('replay-1',1),('preview-withdrawn',3)] + dict(install=[('separate-revision',4)],chat=[],boundary=[])[name]
    totals[name]=rows
    conn.close()
(job/'readback.json').write_text(json.dumps(totals,indent=2)+'\n')
print('LIST_OK rust_processes=30 fault_cases=8 python_reopens=3 callbacks=1 ordinary_enabled=1 old_enabled=0')
PY
