"""Start the locally supplied, loopback-only upstream binary. Never download weights."""
import argparse
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser()
parser.add_argument("root", type=Path, help="directory containing build, runtime, weights")
args = parser.parse_args()
root = args.root.resolve()
source = (root / "runtime/tools/server/server-omni.cpp").read_text()
if 'svr.listen("127.0.0.1", params.port);' not in source or 'svr.listen("0.0.0.0"' in source:
    raise SystemExit("Rebuild llama-omni-server with the listener bound to 127.0.0.1 first")
port = 42616
with socket.socket() as check:
    check.bind(("127.0.0.1", port))
with tempfile.TemporaryDirectory(prefix="pawko-omni-") as temp:
    cmd = [root / "build/bin/llama-omni-server", "--offline", "-m",
           root / "weights/MiniCPM-o-4_5-Q4_0.gguf", "--port", str(port), "--host", "127.0.0.1",
           "-ngl", "99", "-c", "4096", "-t", "6", "--seed", "45"]
    env = dict(os.environ, TMPDIR=temp, HF_HUB_OFFLINE="1", NO_PROXY="127.0.0.1,localhost")
    start = time.monotonic()
    proc = subprocess.Popen(cmd, cwd=root/"runtime", env=env, stdout=subprocess.DEVNULL,
                            stderr=subprocess.STDOUT)
    def stop():
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()

    try:
        for _ in range(600):
            if proc.poll() is not None:
                raise RuntimeError("local model exited")
            try:
                with socket.create_connection(("127.0.0.1", port), .1):
                    break
            except OSError:
                time.sleep(.1)
        else:
            raise TimeoutError("loopback startup")
        listeners = subprocess.check_output(["lsof", "-nP", "-a", "-p", str(proc.pid),
                                             "-iTCP", "-sTCP:LISTEN", "-Fn"], text=True)
        if [s for s in listeners.splitlines() if s.startswith("n")] != [f"n127.0.0.1:{port}"]:
            raise RuntimeError("unexpected listener")
        print(f"MiniCPM-o 4.5 · loopback only · ready {(time.monotonic()-start):.2f}s", flush=True)
        proc.wait()
    except KeyboardInterrupt:
        pass
    finally:
        stop()
