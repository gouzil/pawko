"""Test fixture from validated live output, not a production package or host."""
import argparse
import json
from pathlib import Path
from plan_probe import validate_id, check_travel

ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument("results",type=Path);ap.add_argument("output",type=Path);a=ap.parse_args()
turns=json.loads(a.results.read_text())
if len(turns)!=2: raise ValueError("two successful turns required")
plans=[]
for i,t in enumerate(turns):
    p=check_travel(validate_id(json.loads(t["raw"])),bool(i))
    if p!=t["plan"] or t["error"] is not None: raise ValueError("unvalidated model response")
    plans.append(p)
if [m["id"] for m in plans[0]["members"]]!=[m["id"] for m in plans[1]["members"]]: raise ValueError("member ids changed")
source=(Path(__file__).parent/'evidence/task-3f712de00677/live.test.tsx.in').read_text()
a.output.write_text(source.replace('__PLAN1__',json.dumps(plans[0],ensure_ascii=True)).replace('__PLAN2__',json.dumps(plans[1],ensure_ascii=True)))
