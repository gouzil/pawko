"""Start the locally supplied, loopback-only upstream binary. Never download weights."""
import argparse
import os
from pathlib import Path
import array
import socket
import subprocess
import sys
import tempfile
import time

parser = argparse.ArgumentParser()
parser.add_argument("root", type=Path, help="directory containing build, runtime, weights")
mode = parser.add_mutually_exclusive_group()
mode.add_argument("--test", action="store_true")
mode.add_argument("--journey", action="store_true")
mode.add_argument("--progress", action="store_true", help="isolated Mac query and speech failure checks")
mode.add_argument("--clients", action="store_true")
mode.add_argument("--field", action="store_true", help="authorized physical phone, direct Wi-Fi only")
args = parser.parse_args()
if args.test or args.journey or args.progress or args.clients or args.field:
    raise SystemExit("Legacy Java-dependent test mode disabled during native migration")
root = args.root.resolve()
source = (root / "runtime/tools/server/server-omni.cpp").read_text()
if 'svr.listen("127.0.0.1", params.port);' not in source or 'svr.listen("0.0.0.0"' in source:
    raise SystemExit("Rebuild llama-omni-server with the listener bound to 127.0.0.1 first")
port = 42616
with socket.socket() as check:
    check.bind(("127.0.0.1", 0 if args.test or args.journey or args.progress else port))
    port = check.getsockname()[1]
with tempfile.TemporaryDirectory(prefix="pawko-omni-") as temp:
    work = Path(temp)
    inputs = []
    if args.test or args.journey or args.progress or args.clients or args.field:
        commands = ["进度"] if args.progress else ["制作旅行相册", "暂停相册", "换第二张做封面"]
        if args.journey or args.clients:
            commands = ["进度", "先别说话", "嗯", "停一下", "相册停一下，换第二张做封面",
                        "改用第一张做封面", "换第二张做封面", "交给手机继续", "给我看一下，先别发"]
        for index, txt in enumerate(commands):
            audio = work / f"{index}.aiff"
            raw = work / f"{index}.raw"
            subprocess.run(["say", "-v", "Tingting", "-o", audio, txt], check=True)
            subprocess.run(["ffmpeg", "-v", "error", "-i", audio, "-ar", "16000", "-ac", "1",
                            "-f", "s16le", raw], check=True)
            samples = array.array("h", raw.read_bytes())
            speech = [i for i, value in enumerate(samples) if abs(value) >= 328]
            if args.test:
                raw.write_bytes(samples[speech[0]:speech[-1]+1].tobytes())
            inputs.append(raw)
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
        if args.field:
            with subprocess.Popen([sys.executable, "tools/field.py", "--voice"],
                                  env=dict(os.environ, FIELD_AUDIO=str(work))) as field:
                while field.poll() is None and not (work / "stop").exists():
                    time.sleep(.1)
                if field.poll() is None:
                    stop()
                    with socket.socket() as check:
                        check.settimeout(1)
                        if check.connect_ex(("127.0.0.1", port)) == 0:
                            raise RuntimeError("unexpected model listener")
                    print("Test model stopped · local port unavailable", flush=True)
                    (work / "stopped").touch()
                if field.wait() != 0 or not (work / "stopped").exists():
                    raise SystemExit("Field audio check incomplete")
        elif args.clients:
            subprocess.run(["sh","tools/avd-test.sh","speech",str(work)],check=True)
        elif args.test or args.journey or args.progress:
            harness = "pawko.VoiceProbe" if args.progress else "pawko.VoiceJourney" if args.journey else "pawko.SpeechTest"
            subprocess.run(["java", "-cp", "build/classes:build/resources", harness,
                            str(port), *inputs], timeout=360, check=True)
        else:
            proc.wait()
    except KeyboardInterrupt:
        pass
    finally:
        stop()
