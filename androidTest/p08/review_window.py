"""The Mac test window gets the original local frame and review only via stdin."""

import json
import select
import subprocess
import time

PREFIX = b"P08_WINDOW_"


def show(executable, run_id, env, mode, frame, review, code, events, *, ready=None, interrupt=False):
    request = {"action": "receive", "frame": frame, "review": review}
    wire = json.dumps(request, separators=(",", ":")).encode() + b"\n"
    if len(wire) > 4096:
        raise ValueError("oversized local review")
    # A single LF terminates the command. Keep the private pipe open until exit.
    with subprocess.Popen(
        [executable, run_id, mode],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=env,
        bufsize=0,
    ) as view:
        try:
            if view.stdin.write(wire) != len(wire):
                raise RuntimeError("short local review")
            seen = []
            deadline = time.monotonic() + 23
            while True:
                remaining = deadline - time.monotonic()
                if (
                    remaining <= 0
                    or not select.select([view.stderr], [], [], remaining)[0]
                ):
                    raise TimeoutError("Mac window did not settle")
                line = view.stderr.readline(1024)
                if not line:
                    break
                if not line.startswith(PREFIX):
                    continue
                if (
                    len(seen) >= len(events)
                    or line != PREFIX + events[len(seen)].encode() + b"\n"
                ):
                    raise RuntimeError("unexpected Mac review event")
                seen.append(events[len(seen)])
                print("P08_WINDOW_" + seen[-1], flush=True)
                if seen[-1] == "READY" and ready:
                    ready()
                    if mode == "approve-gated" and not interrupt:
                        signal = b"\x01"
                        if view.stdin.write(signal) != len(signal):
                            raise RuntimeError("short gate release")
                        print("P08_WINDOW_GATE_RELEASE sent=1", flush=True)
                if interrupt and seen[-1] == "READY":
                    view.kill()
                    print("P08_WINDOW_INTERRUPTED after=READY signal=SIGKILL", flush=True)
            view.wait(timeout=5)
            reply = view.stdout.read(4097)
        finally:
            if view.poll() is None:
                view.kill()
                view.wait()
        if view.returncode != code or seen != list(events):
            raise RuntimeError(f"Mac {mode} exit={view.returncode}, events={len(seen)}")
        if code:
            assert not reply
        else:
            assert (
                reply.count(b"\n") == 1 and reply.endswith(b"\n") and len(reply) <= 4096
            )
            result = json.loads(reply)
            expected = {"inspect": "review", "reject": "denied", "approve": "written"}
            assert result["status"] == expected[mode]
            assert result["write_calls"] == int(mode == "approve")
        print(
            f"mac window mode={mode} exit={code} output={'empty' if code else 'checked'}",
            flush=True,
        )
        return None if code else result
