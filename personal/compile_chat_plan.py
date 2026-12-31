"""Create test build input from an already authorized, structurally checked plan.

Does not authenticate the caller, build, sign, preview, or execute a module.
The host must separately apply semantic and security checks and bind this plan
to the claimed request and verified base. This experimental IR is not a product whitelist.
"""
import argparse
import json
from pathlib import Path
from plan_host_compile import compile_host_plan
from plan_probe import validate

ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument('--output',type=Path,required=True)
ap.add_argument('--app',required=True)
ap.add_argument('--build',type=int,default=1)
ap.add_argument('--travel',action='store_true',help='include the local fixed-fare control')
a=ap.parse_args()
if a.app!='com.example.chat-split' or a.build not in (1,2): raise ValueError('synthetic test app or build')
plan=validate(json.load(__import__('sys').stdin))
a.output.mkdir(mode=0o755,parents=False,exist_ok=False)
(a.output/'App.tsx').write_text(compile_host_plan(plan, travel=a.travel, revision=a.build == 2))
(a.output/'tsconfig.json').write_text('{"extends":"./.nsh/tsconfig.json","include":["**/*.ts","**/*.tsx"]}')
manifest={'name':'Synthetic conversation test','id':a.app,'version':'1.0.0','build':a.build,'entry':'App.tsx','capabilities':{'host':['pawko.split.open','pawko.split.update']}}
(a.output/'nsh.json').write_text(json.dumps(manifest))
