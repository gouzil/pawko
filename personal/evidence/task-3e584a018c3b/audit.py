"""Read synthetic durable counters and process markers after recovery."""
import json,sqlite3,sys
from pathlib import Path
job=Path(sys.argv[1]); record=json.loads((job/'build-record.json').read_text())
with sqlite3.connect(job/'install/state.sqlite') as db:
    counts={name:db.execute('SELECT count(*) FROM n08_audit WHERE event=?',(name,)).fetchone()[0] for name in ('claim','approval','enable')}
    assert db.execute("SELECT count(*) FROM activations WHERE app=? AND request=?",('com.example.n07.healthy','offline-revision')).fetchone()==(1,)
assert counts=={'claim':1,'approval':1,'enable':1} and (job/'builder-count').read_text()=='1'
result={'build':{'count':1,'pid':record['pid']},'claim':{'count':counts['claim'],'pid':int((job/'claim.pid').read_text())},'simulated_approval':{'count':counts['approval'],'pid':int((job/'approval.pid').read_text())},'enable':{'count':counts['enable'],'pid':int((job/'enable.pid').read_text())}}
(job/'counts.json').write_text(json.dumps(result,sort_keys=True))
print('AUDIT '+json.dumps(result,sort_keys=True))
