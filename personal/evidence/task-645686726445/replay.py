"""Replay the pinned creation and revision through the original offline build."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys

job, turn = Path(sys.argv[1]), sys.argv[2]
if turn == "create":
    prior = Path(__file__).parents[1] / "task-33735c8c0a77/replay.py"
    runpy.run_path(str(prior), run_name="__main__")
    sys.exit(0)

assert turn == "revision"
personal = Path(os.environ["PAWKO_LIVE_PERSONAL"])
sys.path.insert(0, str(personal))
from plan_probe import check_travel, validate_id

recorded = personal / "evidence/task-824e719fbdc2/observed/model-revision.json"
contents = recorded.read_bytes()
assert hashlib.sha256(contents).hexdigest() == "879502e2f819ced42ebfcbcd12a7b8697b08b1775a779149a2e95120dec7b7c9"
record = json.loads(contents)
request = json.load(sys.stdin)
assert request["base"] == {"build": 1, "sha256": hashlib.sha256((job / "public/v1.nshpkg").read_bytes()).hexdigest()}
assert request["approved_base"] == json.loads((job / "model-create.json").read_bytes())["raw_plan"]
assert request["prompt"] == record["attempts"][0]["messages"][-1]["content"]
last = record["attempts"][-1]
assert record["accepted"] and last["error"] is None
assert json.loads(last["raw"]) == record["raw_plan"]
assert check_travel(validate_id(record["raw_plan"]), True) == record["plan"]
source = job / "source-revision"
subprocess.run(
    [sys.executable, "-B", str(personal / "compile_chat_plan.py"), "--output", str(source),
     "--app", "com.example.chat-split", "--build", "2", "--travel"],
    input=json.dumps(record["plan"]), text=True, check=True,
)
subprocess.run(
    ["/bin/bash", str(personal / "evidence/task-9db13283055d/build.sh"), str(source),
     str(job / "built-revision")], check=True,
)
bundle = job / "built-revision/build/bundle.js"
assert hashlib.sha256(bundle.read_bytes()).hexdigest() == "e211fe3815eeb167bfd98af708ca596b1f275f30725223255a480ac790540794"
(job / "model-revision.json").write_bytes(contents)
print("REVISION_REPLAY_BUILD source=ca6ab0fa5c62 recorded_attempts=1 model_processes=0", flush=True)
