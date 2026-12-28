"""Independent, synthetic-only local-model probe; output is never executed.

This is a diagnostic, not a security gate or a production generator. Even a
passing response must go through dependency, capability and compatibility
checks and the independently verified build sandbox before it can be previewed.
"""
import argparse
import hashlib
import json
import re
import socket
import subprocess
import time
import urllib.request
from pathlib import Path

SYSTEM = ('Generate one original NSH 0.11.1 TSX source file, no markdown. '
          'Use import { mount, signal, Text, View } from "nsh" and '
          'import { Slider } from "nsh/base". A signal is read with x() and '
          'changed with x.set(value). Slider takes value={x()} and '
          'onChange={({ value }) => x.set(value as number)}. End with mount(App). '
          'No network, file access, host calls, other imports, or private data.')
FIRST = ('Create an interactive travel bill page using only synthetic values: '
         'total 300, two adults and one child; start with equal weights. '
         'Provide draggable sliders for weights and display calculated shares. '
         'Return the complete TSX file.')
SECOND = ('Modify the preceding generated TSX to make the child half weight by default '
          'while keeping the existing entered total and weights as state, and retain '
          'the draggable sliders. For 300, zero fixed fee, initial shares should '
          'be 120, 120, 60. Return the complete revised TSX file.')


def classify(text, finish_reason):
    """Reject obviously incomplete output; never treat success as safe to run."""
    if finish_reason != "stop":
        return "incomplete"
    if not text or "<" not in text or "mount(" not in text:
        return "not_tsx"
    # Conservative diagnostic: dynamic component lists need manual review.
    if len(re.findall(r"<Slider\b", text)) < 3 or "onChange" not in text:
        return "missing_three_sliders"
    if not re.search(r"\b(?:const|let)\s+total\s*=\s*signal\s*\(", text):
        return "missing_editable_total"
    if re.search(r'\b(fetch|require|eval)\s*\(|\bimport\s*\(', text):
        return "unsupported_dependency"
    imports = re.findall(r'\bfrom\s*["\']([^"\']+)["\']', text)
    if not imports or any(x not in {"nsh", "nsh/base"} for x in imports):
        return "unsupported_dependency"
    return "needs_independent_checks"


def probe(binary, model, out):
    out.mkdir(mode=0o700, parents=True, exist_ok=False)
    sock = socket.socket()
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
    sock.close()
    with (out / "server.log").open("w") as log:
        process = subprocess.Popen([binary, "-m", model, "--host", "127.0.0.1", "--port", str(port),
                                    "-t", "2", "-ngl", "0", "-c", "4096"], stdout=log, stderr=log)
        base = f"http://127.0.0.1:{port}"
        try:
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline:
                if process.poll() is not None:
                    raise RuntimeError("local server exited")
                try:
                    with urllib.request.urlopen(base + "/health", timeout=2) as response:
                        if response.status == 200: break
                except (OSError, urllib.error.URLError):
                    time.sleep(1)
            else:
                raise TimeoutError("local server startup")
            messages = [{"role": "system", "content": SYSTEM}, {"role": "user", "content": FIRST}]
            results = []
            for turn in range(2):
                if turn:
                    messages.append({"role": "user", "content": SECOND})
                payload = {"messages": messages, "max_tokens": 700, "temperature": 0,
                           "cache_prompt": False, "chat_template_kwargs": {"enable_thinking": False}}
                encoded = json.dumps(payload, ensure_ascii=False).encode()
                started = time.monotonic()
                request = urllib.request.Request(base + "/v1/chat/completions", data=encoded,
                                                 headers={"Content-Type": "application/json"})
                with urllib.request.urlopen(request, timeout=180) as response:
                    data = json.load(response)
                choice = data["choices"][0]
                text = choice["message"].get("content") or ""
                results.append({"payload_sha256": hashlib.sha256(encoded).hexdigest(),
                                "prompt_messages": json.loads(json.dumps(messages)),
                                "seconds": round(time.monotonic()-started, 2),
                                "finish_reason": choice.get("finish_reason"),
                                "usage": data.get("usage"), "output": text,
                                "classification": classify(text, choice.get("finish_reason"))})
                messages.append({"role": "assistant", "content": text})
            (out / "results.json").write_text(json.dumps(results, ensure_ascii=False, indent=2))
            return [r["classification"] for r in results]
        finally:
            process.terminate()
            try: process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, help="local llama-server executable")
    parser.add_argument("--model", required=True, help="existing local GGUF")
    parser.add_argument("--out", required=True, type=Path, help="new disposable directory")
    args = parser.parse_args()
    print(json.dumps(probe(args.server, args.model, args.out)))
