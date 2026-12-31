"""Build a fresh unsigned bundle from the recorded first-creation response."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

job, turn = Path(sys.argv[1]), sys.argv[2]
personal = Path(os.environ["PAWKO_LIVE_PERSONAL"])
sys.path.insert(0, str(personal))
from plan_probe import check_travel, validate_id

recorded = personal / "evidence/task-824e719fbdc2/observed/model-create.json"
contents = recorded.read_bytes()
assert hashlib.sha256(contents).hexdigest() == "9e0795467130aeaec36ea7f93f6ab6a92a5e016047446bc87605352746779389"
record = json.loads(contents)
request = json.load(sys.stdin)
assert turn == "create" and request["base"] is None and request["approved_base"] is None
assert request["prompt"] == record["attempts"][0]["messages"][-1]["content"]
last = record["attempts"][-1]
assert record["accepted"] and last["error"] is None
assert json.loads(last["raw"]) == record["raw_plan"]
assert check_travel(validate_id(record["raw_plan"]), False) == record["plan"]
source = job / "source-create"
subprocess.run(
    [sys.executable, "-B", str(personal / "compile_chat_plan.py"), "--output", str(source),
     "--app", "com.example.chat-split", "--build", "1", "--travel"],
    input=json.dumps(record["plan"]), text=True, check=True,
)
subprocess.run(
    ["/bin/bash", str(personal / "evidence/task-9db13283055d/build.sh"), str(source),
     str(job / "built-create")], check=True,
)
bundle = job / "built-create/build/bundle.js"
assert hashlib.sha256(bundle.read_bytes()).hexdigest() == "d0246f57d71a856ad3e276396780037c0e1abf8f63e6e08cd6d9ee2f200b7c06"
(job / "model-create.json").write_bytes(contents)
print("FIRST_REPLAY_BUILD source=ca6ab0fa5c62 recorded_attempts=2 model_processes=0", flush=True)
