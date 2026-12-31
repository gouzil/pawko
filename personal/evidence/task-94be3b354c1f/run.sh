#!/bin/bash
# Run the ordinary list, conversation and signed-page regressions first.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
personal/evidence/task-70ef976bdaa5/run.sh "$1"
job=$(cd "$1" && pwd -P)
exe=$(cat "$job/install/executable")
replay() {
    local dir="$job/$1" phase=$2 log=$1-${3:-$2}
    local extra=("PAWKO_RETENTION_PHASE=$phase")
    if [[ $phase != reopen ]]; then extra+=("PAWKO_QUEUE_PHASE=$phase"); fi
    env HOME=/nonexistent TMPDIR="$dir" PATH=/usr/bin:/bin "${extra[@]}" \
        PAWKO_REPLAY_DIR="$dir" /usr/bin/sandbox-exec -f "$dir/sandbox.sb" "$exe" \
        --ignored --exact signed_pages_without_model --nocapture > "$job/$log.log" 2>&1
}

grep -q 'host_guard=true same_task=true same_source=true stale_session=denied' "$job/boundary-list_mix.log"
grep -q 'resume=true repeat=false' "$job/install-restore.log"
grep -q 'sent=1 post=chat_claimed' "$job/chat-list_chat_claim.log"
grep -q 'sent=0 post=chat_claimed' "$job/chat-list_chat_repeat.log"

# Only mutate a scratch copy in this new synthetic installation.
dir="$job/boundary"
records=("$dir"/preview-*-4.json)
[[ ${#records[@]} == 1 && -f "${records[0]}" ]]
record=${records[0]}
original="$dir/dispatch.saved"
mv "$record" "$original"
trap 'mv -f "$original" "$record"' EXIT
fault() {
    replay boundary list_fault "$1"
    grep -F "rejected=$2 candidates_delta=0 activation_delta=0 snapshots_equal=true" "$job/boundary-$1.log"
}
fault missing 'host build record missing'
for field in request scope source base target version bytes; do
    python3 -B - "$original" "$record" "$field" <<'PY'
import json, pathlib, sys
original, record, field = sys.argv[1:]
job = json.loads(pathlib.Path(original).read_text())
if field == 'request':
    job[field] = 'different-request'
elif field == 'scope':
    job[field]['app'] = 'com.example.other'
elif field == 'source':
    job[field] = '0' * 64
elif field == 'version':
    job['target']['version'] = 'changed'
elif field == 'bytes':
    job['target']['package'] = '0' * 64
else:
    job[field]['build'] += 1
pathlib.Path(record).write_text(json.dumps(job))
PY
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
grep -q 'host_guard=true' "$job/boundary-repeated.log"
python3 -B - "$job" <<'PY'
import hashlib, json, pathlib, sqlite3, sys
job = pathlib.Path(sys.argv[1])
state = json.loads((job/'readback.json').read_text())
for name in ('install','chat','boundary'):
    folder = job/name
    db = sqlite3.connect((folder/'state.sqlite').as_uri()+'?mode=ro',uri=True)
    for table,fields in [('requests','request,status'),('candidates','request,build'),('activations','request,build'),('current_versions','request,build'),('recovery_intents','request,build')]:
        rows = db.execute(f'select {fields} from {table} order by rowid').fetchall()
        assert rows == [tuple(row) for row in state[name][table]]
    assert db.execute('select count(*) from write_audit').fetchone()==(2,)
    if name=='chat':
        assert not list(folder.glob('preview-*-4.json'))
        continue
    jobs = {r['target']['build']:r for r in (json.loads(f.read_bytes()) for f in folder.glob('preview-*.json'))}
    assert set(jobs)=={2,3,4}
    assert len({r['source'] for r in jobs.values()})==1
    assert jobs[3]['scope']==jobs[4]['scope'] and jobs[3]['request']!=jobs[4]['request']
    assert jobs[3]['target']['bundle']==jobs[4]['target']['bundle']
    assert jobs[3]['target']['package']!=jobs[4]['target']['package']
    for rev,row in jobs.items():
        stored=db.execute('select digest from requests where request=?',(row['request'],)).fetchone()
        assert stored==(row['source'],)
        assert row['target']['package']==hashlib.sha256((folder/f'v{rev}.nshpkg').read_bytes()).hexdigest()
    print('HOST',name,'jobs=3 old_unchanged=true shared_scope_and_source=true activations_delta=',len(state[name]['activations'])-1)
logs = list(job.glob("*.log"))
runs = [log for log in logs if 'test result: ok. 1 passed; 0 failed;' in log.read_text()]
assert len(runs)==30
print('FIX_OK fault_cases=8 old_new_candidates=0 fresh_enabled=1 fresh_chat_dispatch=1')
PY
