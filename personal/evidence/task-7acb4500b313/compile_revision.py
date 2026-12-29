"""Human-authored mapping from the accepted narrow IR to NSH TSX."""
import json, os, sys
from pathlib import Path
sys.path.insert(0, os.environ['PAWKO_PERSONAL_ROOT'])
from plan_probe import check_travel
from plan_host_compile import compile_host_plan
record=json.loads(Path(sys.argv[1]).read_text()); assert record['accepted'] and record['interaction']=={'kind':'equal_weight_slider'}
plan=check_travel(record['plan'],False); text=compile_host_plan(plan)
needle='  <Text>{plan.title}</Text><Text>{error() || (ready() ? "Ready" : "Loading")}</Text>'
assert text.count(needle)==1
control='''\n  <Slider accessibilityLabel="Equal weights" value={weights()[0]} min={1} max={10} step={1} disabled={!ready()} onChange={({value})=>{ if(typeof value === "number" && Number.isInteger(value) && value>=1 && value<=10) update({total:total(),ids,weights:weights().map(()=>value)}); }} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{width:20,height:20,backgroundColor:"#777777"}} style={{width:280,height:32}} />'''
text=text.replace(needle,needle+control); out=Path(sys.argv[2]); out.mkdir(mode=0o755)
(out/'App.tsx').write_text(text); (out/'tsconfig.json').write_text('{"extends":"./.nsh/tsconfig.json","include":["**/*.ts","**/*.tsx"]}')
(out/'nsh.json').write_text(json.dumps({'name':'Synthetic N08 model revision','id':'com.example.n07.healthy','version':'1.0.0','build':2,'entry':'App.tsx','capabilities':{'host':['pawko.split.open','pawko.split.update']}}))
