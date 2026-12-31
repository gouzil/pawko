#!/bin/bash
# Two independent synthetic installations, sharing a locked build and fixed source only.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
unset PAWKO_QUEUE_PHASE
PAWKO_QUEUE_FIXTURE=1 personal/evidence/task-85badbc87ee3/run.sh "$1"
job=$(cd "$1" && pwd -P)
exe=$(cat "$job/install/executable")
export PAWKO_REPLAY_TARGET="$job/target" PAWKO_REPLAY_SOURCE="$job/source"
export PAWKO_CARGO_HOME=${PAWKO_CARGO_HOME:-"$PWD/build/task-f77315418bd4-cargo"}
export CARGO_NET_OFFLINE=true
unset PAWKO_BUILD_GUARD PAWKO_CROSS_PHASE PAWKO_CROSS_MODE PAWKO_FAILURE_RECOVER PAWKO_START_FAILURE PAWKO_CLEANUP_CYCLES
replay() {
    local dir=$1 phase=$2 log=$2
    if [[ $phase == reopen-probe ]]; then phase=reopen; fi
    local extra=("PAWKO_RETENTION_PHASE=$phase")
    if [[ $phase != reopen ]]; then extra+=("PAWKO_QUEUE_PHASE=$phase"); fi
    env HOME=/nonexistent TMPDIR="$dir" PATH=/usr/bin:/bin "${extra[@]}" \
        PAWKO_REPLAY_DIR="$dir" /usr/bin/sandbox-exec -f "$dir/sandbox.sb" "$exe" \
        --ignored --exact signed_pages_without_model --nocapture > "$job/$log.log" 2>&1
}
for phase in review approve check; do
    replay "$job/install" "$phase"
done
# The re-preview probe deliberately keeps a compliant candidate under the original ID.
PAWKO_QUEUE_FIXTURE=1 PAWKO_RETENTION_PHASE=deny personal/evidence/task-4fa6a0097dd9/run.sh "$job/probe" > "$job/probe-deny.log" 2>&1
[[ $(cat "$job/probe/executable") == "$exe" ]]
replay "$job/probe" reopen-probe
replay "$job/probe" retry

python3 - "$job" <<'PY'
import hashlib, json, pathlib, re, sqlite3, sys
job = pathlib.Path(sys.argv[1])
pids = set()
for phase in ('deny','reopen','review','approve','check','probe-deny','reopen-probe','retry'):
    lines = (job/f'{phase}.log').read_text()
    assert 'test result: ok. 1 passed; 0 failed; 0 ignored;' in lines
    assert not any(k in lines for k in ('"inputs":','"weights":','approved test','合成的本地标题'))
    pids.add(re.search(r'(?:REVIEW_PID |REOPEN_PID |QUEUE phase=\w+ pid=)(\d+)',lines)[1])
assert len(pids)==8
for installation in ('install','probe'):
    d = job/installation
    db = sqlite3.connect((d/'state.sqlite').as_uri()+'?mode=ro',uri=True)
    result = {}
    for table, cols in [('requests','request,status'), ('candidates','request,build'), ('recovery_intents','request,build'),
                        ('activations','request,build'), ('startup_attempts','request,build,outcome'), ('current_versions','request,build')]:
        result[table] = db.execute(f'select {cols} from {table} order by rowid').fetchall()
    result['draft_updates'] = db.execute('select count(*) from write_audit').fetchone()[0]
    assert result['draft_updates']==2 and result['recovery_intents']==[]
    assert result['activations']==[('replay-1',1)] + ([('separate-revision',4)] if installation=='install' else [])
    assert [row[1] for row in result['startup_attempts']] == ([1]*4+[4,4] if installation=='install' else [1]*3)
    assert all(row[2]=='healthy' for row in result['startup_attempts'])
    assert result['requests']==([('replay-1','enabled'),('network-preview','pending'),('preview-withdrawn','pending'),('separate-revision','enabled')] if installation=='install' else [('replay-1','enabled'),('network-preview','pending')])
    assert result['current_versions']==[result['activations'][-1]]
    assert db.execute("select count(*) from grant_audit where action like 'network.%'").fetchone()[0]==0
    packages = {}
    for n in range(1,5):
        raw=(d/f'v{n}.nshpkg').read_bytes()
        head=json.loads(raw[12:12+int.from_bytes(raw[8:12],'little')])
        assert head['app']['build']==n and head['app']['id']=='com.example.chat-split'
        assert head['files'][0]['sha256']==hashlib.sha256((job/f'source/bundle-{min(n,2)}.js').read_bytes()).hexdigest()
        packages[n]=dict(app=head['app'],caps=head['capabilities'],sha256=hashlib.sha256(raw).hexdigest(),source=head['files'][0]['sha256'])
    assert packages[3]['caps']==packages[4]['caps']==packages[1]['caps']
    assert len({p['sha256'] for p in packages.values()})==4
    network_diff = dict(packages[1]['caps'], network={'hosts':['example.invalid'],'http':[]})
    assert packages[2]['caps']==network_diff
    result['packages']=packages
    (job/f'{installation}.json').write_text(json.dumps(result,indent=2)+'\n')
print('QUEUE_OK processes=8 network_starts=0 withdrawn_starts=0 new_activations=1 new_healthy_starts=2')
PY
