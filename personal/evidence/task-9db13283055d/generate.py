"""Drive the existing offline model worker and compile its unchanged validated IR."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import time

job = Path(sys.argv[1])
turn = sys.argv[2]
build = {"create": 1, "revision": 2}[turn]
here = Path(__file__).resolve().parent
personal = Path(os.environ["PAWKO_LIVE_PERSONAL"])
out = job / f"model-{turn}.json"
model_job = json.load(sys.stdin)

port = None
while port is None:
    with socket.socket() as address:
        address.bind(("127.0.0.1", 0))
        candidate = address.getsockname()[1]
    if candidate not in (42615, 42616):
        port = candidate

# Only the isolated inference server and its client need this loopback socket.
profile = os.environ["PAWKO_LIVE_TOOL_SANDBOX"] + f'''
(deny network*)
(allow network-bind (local ip "localhost:{port}"))
(allow network-inbound (local ip "localhost:{port}"))
(allow network-outbound (remote ip "localhost:{port}"))
'''
tool = ["/usr/bin/sandbox-exec", "-p"]
worker = [
    sys.executable, "-B", str(personal / "offline_real_worker.py"),
    "--server", os.environ["PAWKO_LIVE_SERVER"], "--model", os.environ["PAWKO_LIVE_MODEL"],
    "--output", str(out), "--server-log", str(job / f"server-{turn}.log"),
    "--port", str(port), "--live-layout",
]
start = time.monotonic()
subprocess.run(tool + [profile] + worker, input=json.dumps(model_job), text=True,
               stdout=subprocess.DEVNULL, check=True)
print(f"MODEL_WALL turn={turn} seconds={time.monotonic()-start:.3f}", flush=True)
record = json.loads(out.read_text())
assert record["accepted"]
sys.path.insert(0, str(personal))
from plan_probe import validate_id
assert validate_id(json.loads(record["attempts"][-1]["raw"])) == record["plan"]
assert json.loads(record["attempts"][-1]["raw"]) == record["raw_plan"]
start = time.monotonic()
source = job / f"source-{turn}"
sandbox = os.environ["PAWKO_LIVE_TOOL_SANDBOX"]
subprocess.run(tool + [sandbox, sys.executable, "-B", str(personal / "compile_chat_plan.py"),
                       "--output", str(source), "--app", "com.example.chat-split",
                       "--build", str(build), "--travel"],
               input=json.dumps(record["plan"]), text=True, check=True)
print(f"GENERATED_TSX turn={turn} seconds={time.monotonic()-start:.3f}", flush=True)
start = time.monotonic()
subprocess.run(tool + [sandbox, "/bin/bash", str(here / "build.sh"),
                       str(source), str(job / f"built-{turn}")], check=True)
print(f"NSH_WALL turn={turn} seconds={time.monotonic()-start:.3f}", flush=True)
