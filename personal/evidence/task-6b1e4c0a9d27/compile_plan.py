"""Task-local test translator for arbitrary synthetic build numbers.

Reuses the existing plan_probe validation and plan_host_compile templates.
Does not authenticate, build, sign, preview or execute a module.
"""
import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from plan_host_compile import compile_host_plan
from plan_probe import validate

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--output', type=Path, required=True)
ap.add_argument('--app', required=True)
ap.add_argument('--build', type=int, default=1)
a = ap.parse_args()
if a.app != 'com.example.chat-split' or a.build < 1:
    raise ValueError('synthetic test app or build')
plan = validate(json.load(sys.stdin))
a.output.mkdir(mode=0o755, parents=False, exist_ok=False)
(a.output / 'App.tsx').write_text(compile_host_plan(plan))
(a.output / 'tsconfig.json').write_text('{"extends":"./.nsh/tsconfig.json","include":["**/*.ts","**/*.tsx"]}')
manifest = {'name': 'Synthetic conversation test', 'id': a.app, 'version': '1.0.0', 'build': a.build, 'entry': 'App.tsx', 'capabilities': {'host': ['pawko.split.open', 'pawko.split.update']}}
(a.output / 'nsh.json').write_text(json.dumps(manifest))
