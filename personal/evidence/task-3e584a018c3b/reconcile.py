"""Synthetic trusted reconciliation; does not approve or dispatch a new build."""
import hashlib,json,sqlite3,sys
from pathlib import Path
job=Path(sys.argv[1]); digest=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
record=json.loads((job/'build-record.json').read_text()); request=json.loads((job/'model-request.json').read_text())
assert record['id']=='offline-revision' and record['base_sha256']==request['base']['sha256']==digest(job/'v1.nshpkg')
assert record['model_sha256']==digest(job/'model.json')=='ed57ada7eab3fb1e75329bbaf758ab44d46110990d5cbaa641cebef8cbeac2dd'
assert digest(job/'source/App.tsx')=='6cdb3df1e9ae4f18f002c7e5d617cdd6f7d1590be550fb8b4bd20509ebf0f947'
assert record['bundle_sha256']==digest(job/'built/build/bundle.js')=='f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5'
assert (job/'builder-count').read_text()=='1'
with sqlite3.connect(job/'install/state.sqlite') as db:
    assert db.execute("SELECT status FROM requests WHERE app=? AND request=?",('com.example.n07.healthy','offline-revision')).fetchone()==('chat_claimed',)
    assert db.execute("SELECT count(*) FROM candidates WHERE app=? AND request=?",('com.example.n07.healthy','offline-revision')).fetchone()==(0,)
    assert db.execute("SELECT count(*) FROM activations WHERE app=? AND request=?",('com.example.n07.healthy','offline-revision')).fetchone()==(0,)
(job/'reconciled.json').write_text(json.dumps(record,sort_keys=True))
print('RECONCILED candidate matches request, base, model and known bundle; no approval')
