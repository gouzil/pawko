#!/usr/bin/env python3
"""Drive P03/P04 scenarios through the current Mac shell host path.

The shell under test is build/PawkoMainDesktopTest (mac/Main.swift compiled
with PAWKO_NSH, PAWKO_TESTING and PAWKO_DESKTOP_TEST) linked against the
test-only fixture library.  Every scenario runs the real shell process and
reaches the built-in album page through the same NSH bridge the release shell
uses (nshCreate/nshUpdate/nshConfirm -> nshCallback -> hostAlbumIntent ->
fixture C ABI), while task snapshots are read through desktop_view's
host_session-gated path.

Mock unlock session: every process starts locked (PAWKO_HOST_SESSION=1) and
is unlocked only through pawko_desktop_session_control via the shell hook.
"""
from __future__ import annotations

import base64
import hashlib
import json
import os
import queue
import re
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from host_test import Broker, TASK_ID, encoded  # noqa: E402

OTHER_ID = "01234567-89ab-cdef-0123-456789abcdee"
SECOND_PHOTO = None  # discovered from the fixture's review payload
SESSION_OPS = {
    "unlock": 1, "lock": 2, "revoke": 3, "expire": 4,
    "storage": 5, "storage-ok": 6, "other-user": 7, "user-back": 8,
    "deactivate": 9, "activate-locked": 0,
}
PROCESS_RECORDS = []


def check(condition, message):
    if not condition:
        raise AssertionError(message)


def task_of(state, task_id):
    for task in state.get("tasks", []):
        if task.get("id") == task_id:
            return task
    return None


def task_predicate(task_id, **fields):
    def predicate(state):
        if state.get("state") != "present" or len(state.get("tasks", [])) != 2:
            return False
        task = task_of(state, task_id)
        return task is not None and all(task.get(k) == v for k, v in fields.items())
    return predicate


def state_predicate(expected):
    return lambda state: state.get("state") == expected


class Shell:
    """One real build/PawkoMainDesktopTest process driven over stdin/stdout."""

    def __init__(self, binary, tmpdir, phase, chat_phase=None, broker=None,
                 session=True, label="shell", deny_read=None, deny_write=None):
        env = os.environ.copy()
        env["TMPDIR"] = str(tmpdir)
        env["PAWKO_M02_PHASE"] = phase
        if chat_phase is not None:
            env["PAWKO_M03_PHASE"] = chat_phase
        if session:
            env["PAWKO_HOST_SESSION"] = "1"
        pass_fds = ()
        if broker is not None:
            env["PAWKO_HOST_BROKER_FD"] = str(broker.fd())
            pass_fds = (broker.fd(),)
        self.label = label
        # The offline and audit processes lose the result endpoint at the OS
        # boundary (sandbox-exec), never the task vault: the denied paths are
        # the already written ciphertext output, resolved to its real path.
        command = [str(binary)]
        rules = ""
        for path in deny_read or []:
            rules += f"(deny file-read-data (literal {json.dumps(os.path.realpath(str(path)))}))"
        for path in deny_write or []:
            rules += f"(deny file-write* (literal {json.dumps(os.path.realpath(str(path)))}))"
        if rules:
            profile = "(version 1)(allow default)" + rules
            command = ["/usr/bin/sandbox-exec", "-p", profile, str(binary)]
        self.process = subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True, bufsize=1, env=env,
            pass_fds=pass_fds)
        self.command = command
        if broker is not None:
            broker.release()
        self.events = queue.Queue()
        self.history = []
        self.raw = []
        self.stderr = []
        self.lock = threading.Lock()
        threading.Thread(target=self._read_stdout, daemon=True).start()
        threading.Thread(target=self._read_stderr, daemon=True).start()

    def _read_stdout(self):
        for line in self.process.stdout:
            line = line.rstrip("\n")
            if "\t" in line:
                kind, value = line.split("\t", 1)
                try:
                    decoded = (kind, base64.b64decode(value).decode())
                except Exception:
                    with self.lock:
                        self.raw.append(line)
                    continue
                with self.lock:
                    self.history.append(decoded)
                self.events.put(decoded)
            else:
                with self.lock:
                    self.raw.append(line)

    def _read_stderr(self):
        for line in self.process.stderr:
            with self.lock:
                self.stderr.append(line.rstrip("\n"))

    def send(self, kind, value=""):
        self.process.stdin.write(encoded(kind, value))
        self.process.stdin.flush()

    def wait(self, predicate, timeout=30, desc="shell event"):
        deadline = time.time() + timeout
        while time.time() < deadline:
            try:
                item = self.events.get(timeout=0.1)
            except queue.Empty:
                if self.process.poll() is not None:
                    time.sleep(0.1)
                    while True:
                        try:
                            item = self.events.get_nowait()
                        except queue.Empty:
                            break
                        if predicate(*item):
                            return item
                    raise RuntimeError(
                        f"{self.label}: exited {self.process.returncode} waiting "
                        f"for {desc}; stderr={self.stderr[-25:]}")
                continue
            if predicate(*item):
                return item
        raise TimeoutError(
            f"{self.label}: timed out waiting for {desc}; "
            f"history={self.history[-8:]}; raw={self.raw[-4:]}; "
            f"stderr={self.stderr[-25:]}")

    def close(self):
        try:
            if self.process.stdin:
                self.process.stdin.close()
        except Exception:
            pass
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=5)
        workers = [line for line in self.raw if line.startswith("NATIVE_M05_")]
        PROCESS_RECORDS.append({
            "label": self.label,
            "pid": self.process.pid,
            "wrapped": self.command[0] != str(self.command[-1]),
            "rc": self.process.returncode,
            "workers": workers,
        })
        return self.process.returncode

    def stderr_text(self):
        with self.lock:
            return "\n".join(self.stderr)

    def raw_text(self):
        with self.lock:
            return "\n".join(self.raw)

    def wait_stderr(self, needle, timeout=20):
        deadline = time.time() + timeout
        while time.time() < deadline:
            text = self.stderr_text()
            if needle in text:
                return text
            if self.process.poll() is not None:
                text = self.stderr_text()
                if needle in text:
                    return text
                break
            time.sleep(0.05)
        raise AssertionError(
            f"{self.label}: stderr missing {needle!r}; stderr={self.stderr[-30:]}")

    def wait_raw(self, needle, timeout=20):
        deadline = time.time() + timeout
        while time.time() < deadline:
            text = self.raw_text()
            if needle in text:
                return text
            if self.process.poll() is not None:
                text = self.raw_text()
                if needle in text:
                    return text
                break
            time.sleep(0.05)
        raise AssertionError(
            f"{self.label}: stdout missing {needle!r}; raw={self.raw[-30:]}")


class BrokerLink:
    """A host_test.Broker wired to an inherited fd of the shell process."""

    def __init__(self, key=None, head=None, old_callbacks=(0, 0)):
        self.key = key or os.urandom(32)
        self.head = head if head is not None else b"\x00" * 41
        parent, child = socket.socketpair(socket.AF_UNIX, socket.SOCK_STREAM)
        self.broker = Broker(parent, old_callbacks, self.key, self.head)
        self.broker.start()
        self.child = child
        self.released = False

    def fd(self):
        return self.child.fileno()

    def release(self):
        if not self.released:
            self.child.close()
            self.released = True

    def check(self):
        check(self.broker.error is None, f"broker error: {self.broker.error!r}")
        check(self.broker.blocked == 0,
              f"broker rejected {self.broker.blocked} commits; ops={self.broker.ops}")


def report(shell, timeout=30):
    return shell.wait(lambda k, _: k == "test-report", timeout, "test-report")[1]


def start_shell(binary, tmpdir, phase, **kwargs):
    if kwargs.get("chat_phase") is not None:
        (Path(tmpdir) / "m03-private-install").mkdir(mode=0o700, exist_ok=True)
    shell = Shell(binary, tmpdir, phase, **kwargs)
    _, value = shell.wait(lambda k, _: k == "desktop-task", 30, "initial desktop-task")
    shell.wait(lambda k, _: k == "ready", 30, "ready")
    return shell, json.loads(value)


def request_desktop(shell, predicate, timeout=30, desc="desktop state"):
    shell.send("desktop-task")
    _, value = shell.wait(
        lambda k, v: k == "desktop-task" and predicate(json.loads(v)),
        timeout, desc)
    return json.loads(value)


def wait_desktop(shell, predicate, timeout=30, desc="desktop state"):
    _, value = shell.wait(
        lambda k, v: k == "desktop-task" and predicate(json.loads(v)),
        timeout, desc)
    return json.loads(value)


def host_session(shell, op, timeout=30):
    shell.send("test-host-session", str(SESSION_OPS[op]))
    result = report(shell, timeout)
    check(result == "host-session-ok",
          f"{shell.label}: session {op} refused: {result}")
    return result


def host_album(shell, op, timeout=40):
    shell.send("test-host-album", op)
    _, value = shell.wait(lambda k, _: k == "host-album", timeout, f"host-album {op}")
    return value


def host_album_ok(shell, op, timeout=40):
    value = host_album(shell, op, timeout)
    check(value != "failed", f"{shell.label}: host album op {op!r} failed")
    return json.loads(value)


def host_album_failed(shell, op, timeout=40):
    value = host_album(shell, op, timeout)
    check(value == "failed", f"{shell.label}: host album op {op!r} unexpectedly returned {value}")
    return value


def host_status(shell, timeout=30):
    shell.send("test-host-status")
    return report(shell, timeout)


def confirm_entries(shell, timeout=30):
    shell.send("test-confirm-entries")
    return report(shell, timeout)


def card_report(shell, timeout=30):
    shell.send("test-report")
    return report(shell, timeout)


def select_card(shell, generation, index, timeout=30):
    shell.send("test-select", f"{generation},{index}")
    shell.wait(lambda k, v: k == "select" and v == f"{generation},{index}",
               timeout, f"select {generation},{index}")


def wait_nsh_pages(shell, expected, timeout=25):
    deadline = time.time() + timeout
    last = ""
    while time.time() < deadline:
        shell.send("test-nsh-pages")
        last = report(shell)
        fields = dict(f.split(":") for f in last.split("|"))
        if all(fields.get(name) == str(value) for name, value in expected.items()):
            return fields
        time.sleep(0.15)
    raise AssertionError(f"{shell.label}: nsh pages {expected} not reached: {last}")


def wait_nsh(shell, text, present=True, timeout=25):
    deadline = time.time() + timeout
    last = ""
    while time.time() < deadline:
        shell.send("test-nsh-has", text)
        last = report(shell)
        if (last == "nsh-found") == present:
            return last
        time.sleep(0.15)
    raise AssertionError(
        f"{shell.label}: nsh text {text!r} present={present} not reached: {last}")


def press_nsh(shell, label, timeout=25):
    deadline = time.time() + timeout
    last = ""
    while time.time() < deadline:
        shell.send("test-nsh-press", label)
        last = report(shell)
        if last == "nsh-pressed":
            return last
        time.sleep(0.2)
    check(False, f"{shell.label}: nsh press {label!r}: {last}")
    return last


def detail_press(shell, label, timeout=30):
    deadline = time.time() + timeout
    last = ""
    while time.time() < deadline:
        shell.send("test-detail-press", label)
        last = report(shell)
        if last == "list-pressed":
            return last
        time.sleep(0.2)
    check(False, f"{shell.label}: detail press {label!r}: {last}")
    return last


def version(shell):
    value = host_album_ok(shell, "version")
    return value


def output_files(tmpdir):
    body = Path(tmpdir) / f"m02-{TASK_ID}" / "body"
    return sorted(p for p in body.iterdir() if p.name.startswith("out_"))


def file_identity(path):
    st = os.stat(path)
    return {
        "ino": st.st_ino,
        "size": st.st_size,
        "mtime_ns": st.st_mtime_ns,
        "ctime_ns": st.st_ctime_ns,
        "mode": stat.S_IMODE(st.st_mode),
        "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
    }


def digest_of(shell, marker):
    text = shell.wait_stderr(marker)
    match = re.search(re.escape(marker) + r" digest=(\S+) bytes=(\d+)", text)
    check(match is not None, f"{shell.label}: no digest on {marker!r}")
    return match.group(1), int(match.group(2))


# ---------------------------------------------------------------------------
# Scenario: mock unlock session gate (lock / revoke / expire / storage / user)
# ---------------------------------------------------------------------------

def scenario_session_gate(binary, root):
    tmpdir = Path(tempfile.mkdtemp(prefix="session-", dir=root))
    link = BrokerLink()
    shell, first = start_shell(binary, tmpdir, "agent-switch", chat_phase="create",
                               broker=link, label="session")
    try:
        check(first["state"] == "locked",
              f"fresh process must start locked, got {first}")
        host_album_failed(shell, "init-existing")
        host_album_failed(shell, "setup")
        host_album_failed(shell, "snapshot-bind")
        host_album_failed(shell, "bind")
        host_album_failed(shell, "approve:1")
        host_album_failed(shell, "version")

        host_session(shell, "unlock")
        host_album_ok(shell, "setup")
        host_album_ok(shell, "snapshot-bind")
        state = request_desktop(shell, task_predicate(TASK_ID, status="review", revision=2, cover=1))
        gen = state["generation"]
        check(task_of(state, OTHER_ID)["status"] == "running", "OTHER task missing")
        select_card(shell, gen, 1)
        wait_nsh_pages(shell, {"album": 1, "tasks": 1})
        wait_nsh(shell, "当前封面：第 1 张")

        review = host_album_ok(shell, "prepare-review")
        check(review["snapshot"]["cover"] == 2, "prepare-review cover")
        ticket = host_album_ok(shell, "bind")["ticket"]
        shell.send("test-desktop-chat-test", "0")
        check(report(shell) == "desktop-chat-ok", "chat open under unlocked session")
        check(version(shell)["head"] == 3, "head after select/preview")

        # Lock: snapshot, album ops and chat all refuse.
        host_session(shell, "lock")
        state = request_desktop(shell, state_predicate("locked"), desc="locked after lock")
        check(task_of(state, TASK_ID) is None, "locked state must not carry tasks")
        host_album_failed(shell, "version")
        host_album_failed(shell, "bind")
        host_album_failed(shell, f"approve:{ticket}")
        shell.send("test-desktop-chat-test", "0")
        check(report(shell) == "desktop-chat-failed", "chat must refuse when locked")

        # Unlock advances the session generation; the old ticket stays dead.
        host_session(shell, "unlock")
        request_desktop(shell, task_predicate(TASK_ID, status="review", revision=4, cover=2))
        host_album_ok(shell, "resume")
        stale = host_album_ok(shell, f"approve:{ticket}")
        check(stale["accepted"] is False and stale["unknown"] is False,
              f"old ticket accepted after re-unlock: {stale}")
        bogus = host_album_ok(shell, f"approve:{ticket + 10_000}")
        check(bogus["accepted"] is False and bogus["unknown"] is False,
              f"unknown ticket accepted: {bogus}")
        check(version(shell)["writes"] == 0, "no write after re-unlock")

        # sessionDidResignActive invalidates the session, the open album and the
        # bound read path: the retired ticket and the fixture album are gone.
        ticket2 = host_album_ok(shell, "bind")["ticket"]
        shell.send("test-desktop-resign")
        state = wait_desktop(shell, state_predicate("locked"), desc="locked after resign")
        check(task_of(state, TASK_ID) is None, "resign must clear tasks")
        host_album_failed(shell, "version")
        host_album_failed(shell, "bind")
        host_album_failed(shell, f"approve:{ticket2}")
        shell.send("test-desktop-chat-test", "0")
        check(report(shell) == "desktop-chat-failed", "chat must refuse after resign")

        host_session(shell, "unlock")
        state = request_desktop(shell, state_predicate("locked"),
                                desc="native source stays locked until rebound")
        host_album_ok(shell, "snapshot-bind")
        state = request_desktop(shell, task_predicate(TASK_ID, status="review", revision=6, cover=2))
        check(int(state["generation"]) > int(gen), "unlock must advance generation")
        host_album_failed(shell, f"approve:{ticket2}")
        host_album_failed(shell, "bind")

        # Revoked: denied.
        host_session(shell, "revoke")
        request_desktop(shell, state_predicate("denied"), desc="denied after revoke")
        host_album_failed(shell, "version")
        host_album_failed(shell, "snapshot-bind")
        shell.send("test-desktop-chat-test", "0")
        check(report(shell) == "desktop-chat-failed", "chat must refuse when revoked")

        # Expired: denied (evidence expiry is checked on read and on chat).
        host_session(shell, "unlock")
        host_album_ok(shell, "snapshot-bind")
        request_desktop(shell, task_predicate(TASK_ID, cover=2))
        host_session(shell, "expire")
        request_desktop(shell, state_predicate("denied"), desc="denied after expiry")
        host_album_failed(shell, "version")
        shell.send("test-desktop-chat-test", "0")
        check(report(shell) == "desktop-chat-failed", "chat must refuse when expired")

        # Storage unavailable: unavailable.
        host_session(shell, "unlock")
        host_album_ok(shell, "snapshot-bind")
        request_desktop(shell, task_predicate(TASK_ID, cover=2))
        host_session(shell, "storage")
        request_desktop(shell, state_predicate("unavailable"),
                        desc="unavailable after storage loss")
        host_album_failed(shell, "version")
        shell.send("test-desktop-chat-test", "0")
        check(report(shell) == "desktop-chat-failed",
              "chat must refuse when storage is unavailable")

        # Another user's unlock: denied.
        host_session(shell, "unlock")
        host_album_ok(shell, "snapshot-bind")
        request_desktop(shell, task_predicate(TASK_ID, cover=2))
        host_session(shell, "other-user")
        request_desktop(shell, state_predicate("denied"), desc="denied for other user")
        host_album_failed(shell, "version")
        shell.send("test-desktop-chat-test", "0")
        check(report(shell) == "desktop-chat-failed",
              "chat must refuse for another user")

        host_session(shell, "unlock")
        host_album_ok(shell, "snapshot-bind")
        final = request_desktop(shell, task_predicate(TASK_ID, status="review", cover=2))
        check(int(final["generation"]) > int(gen),
              "unlock must advance the published snapshot generation")
        link.check()
        print("PASS session_gate: locked/revoked/expired/storage/unavailable/"
              "other-user/resign refuse task, album and chat; old tickets stay dead")
    finally:
        rc = shell.close()
        link.check()
        check(rc == 0, f"session shell exit code {rc}")


# ---------------------------------------------------------------------------
# Scenario: P03 - switch Agent while waiting for confirmation
# ---------------------------------------------------------------------------

def scenario_p03(binary, root):
    tmpdir = Path(tempfile.mkdtemp(prefix="p03-", dir=root))
    link = BrokerLink()
    shell, first = start_shell(binary, tmpdir, "agent-switch", chat_phase="create",
                               broker=link, label="p03-switch")
    try:
        check(first["state"] == "locked", "p03 must start locked")
        host_session(shell, "unlock")
        host_album_ok(shell, "setup")
        host_album_ok(shell, "snapshot-bind")
        state = request_desktop(shell, task_predicate(TASK_ID, status="review", revision=2, cover=1))
        gen = state["generation"]
        select_card(shell, gen, 1)
        wait_nsh_pages(shell, {"album": 1, "tasks": 1})
        wait_nsh(shell, "当前封面：第 1 张")
        wait_nsh(shell, "待确认")
        check(confirm_entries(shell) == "1", "confirm entry must be visible")

        # Select cover 2 through the real NSH button.
        press_nsh(shell, "选择第 2 张封面")
        state = wait_desktop(shell, task_predicate(TASK_ID, status="review", revision=4, cover=2),
                             desc="cover 2 selected")
        gen = state["generation"]
        wait_nsh(shell, "当前封面：第 2 张")
        check(confirm_entries(shell) == "1", "confirm entry after cover 2")
        review = host_album_ok(shell, "review")
        second_photo = review["preview_data_uri"]
        check(second_photo.startswith("data:image/png;base64,"), "second cover preview")
        check(version(shell)["head"] == 3, "head after cover 2")

        # Capture a ticket for the old executor, then switch Agent.
        old_ticket = host_album_ok(shell, "bind")["ticket"]
        shell.send("test-desktop-chat-test", "0")
        check(report(shell) == "desktop-chat-ok", "chat opens in agent-switch")
        check(host_album_ok(shell, "agent-switch")["pending"] is True, "agent switch")
        text = shell.wait_stderr("NATIVE_P03_FENCE ready")
        for needle in (
            "NATIVE_P03_FENCE begin head=3 old=original-first new=date-first",
            "NATIVE_P03_FENCE published head=4",
            "NATIVE_P03_FENCE ready head=5 cover=2 progress=2 draft=same grants=5 stale=denied writes=0",
        ):
            check(needle in text, f"missing marker {needle!r}")
        raw = shell.wait_raw("NATIVE_M05_SPAWN")
        check("NATIVE_M05_REAP" in shell.wait_raw("NATIVE_M05_REAP"), "worker reaped")
        check("NATIVE_M05_WORKER" in shell.wait_stderr("NATIVE_M05_WORKER"), "worker ran")
        check(version(shell)["head"] == 5 and version(shell)["writes"] == 0,
              "fence published, no write yet")

        # Old executor's approval is refused; new executor binds and confirms.
        refused = host_album_ok(shell, f"approve:{old_ticket}")
        check(refused["accepted"] is False and refused["unknown"] is False,
              f"old approval accepted: {refused}")
        state = request_desktop(shell, task_predicate(TASK_ID, status="review", revision=6, cover=2),
                                desc="review after switch")
        gen = state["generation"]
        select_card(shell, gen, 1)
        wait_nsh_pages(shell, {"album": 1})
        wait_nsh(shell, "当前封面：第 2 张")
        check(confirm_entries(shell) == "1", "confirm entry for new executor")

        shell.send("test-primary-action")
        _, value = shell.wait(lambda k, _: k == "host-approve", 40, "host-approve")
        approved = json.loads(value)
        check(approved["accepted"] is True and approved["unknown"] is False,
              f"new approval: {approved}")
        state = wait_desktop(shell, task_predicate(TASK_ID, status="running", revision=7, cover=2),
                             desc="running after confirm")
        gen = state["generation"]
        check(card_report(shell) == "执行中 · 进度 2/2 · 封面第 2 张|no",
              "running card report")
        check(confirm_entries(shell) == "0", "confirm entry must hide while running")
        check(version(shell)["writes"] == 0, "no write before dispatch")

        # Dispatch with the stale ticket first (must be denied), then the current lease.
        dispatched = host_album_ok(shell, f"agent-dispatch:{old_ticket}")
        check(dispatched["writes"] == 1, f"dispatch writes: {dispatched}")
        state = request_desktop(shell, task_predicate(TASK_ID, status="done", cover=2),
                                desc="done after dispatch")
        gen = state["generation"]
        select_card(shell, gen, 1)
        check(card_report(shell) == "已完成 · 进度 2/2 · 封面第 2 张|no", "done card report")
        detail_press(shell, "操作 回读受保护结果")
        _, value = shell.wait(lambda k, _: k == "host-result", 40, "host-result")
        check(value != "failed", "result readback failed")
        result = json.loads(value)
        check(result["result_label"] == "已回读唯一导出 · 第二张在前",
              f"result label: {result.get('result_label')}")
        check(result["preview_data_uri"] == second_photo,
              "result preview must be the second cover")
        check(result["snapshot"]["status"] == "done" and result["snapshot"]["cover"] == 2,
              "result snapshot")
        digest, size = digest_of(shell, "NATIVE_P03_RESULT")
        check(size == 947, f"result bytes {size}")
        wait_nsh_pages(shell, {"album": 1})
        for text in ("已完成", "当前封面：第 2 张", "已回读唯一导出 · 第二张在前", "当前封面预览"):
            wait_nsh(shell, text)
        check(version(shell)["head"] == 8 and version(shell)["writes"] == 1,
              "final head/writes after dispatch + result")

        # A repeated confirm on the result page must not create another result.
        before = len([e for e in shell.history if e[0] == "host-approve"])
        shell.send("test-primary-action")
        time.sleep(0.8)
        after = len([e for e in shell.history if e[0] == "host-approve"])
        check(after == before, "duplicate confirm produced an approval")
        check(version(shell)["head"] == 8 and version(shell)["writes"] == 1,
              "duplicate confirm changed state")
        files = output_files(tmpdir)
        check(len(files) == 1, f"expected one output file, got {files}")
        first_identity = file_identity(files[0])
        check(first_identity["size"] == 979 and first_identity["mode"] == 0o600,
              f"output identity: {first_identity}")
        link.check()
        print("PASS p03_agent_switch: cover2, old approval denied, new confirm, "
              "stale dispatch denied, single readback, worker reaped")
    finally:
        rc = shell.close()
        link.check()
        check(rc == 0, f"p03-switch exit code {rc}")

    # Reopen: late events are still there, the result is still readable, no write.
    link2 = BrokerLink(key=link.key, head=link.broker.head,
                       old_callbacks=link.broker.recorded_callbacks or (0, 0))
    shell2, first = start_shell(binary, tmpdir, "agent-audit", chat_phase="reopen",
                                broker=link2, label="p03-audit")
    try:
        check(first["state"] == "locked", "p03-audit must start locked")
        host_session(shell2, "unlock")
        host_album_ok(shell2, "init-existing")
        host_album_ok(shell2, "resume")
        host_album_ok(shell2, "snapshot-bind")
        state = request_desktop(shell2, task_predicate(TASK_ID, status="done", revision=9, cover=2))
        gen = state["generation"]
        check(task_of(state, OTHER_ID)["status"] == "running", "OTHER task preserved")
        shell2.send("test-desktop-chat-test", "0")
        check(report(shell2) == "desktop-chat-ok", "chat reopen")
        events = host_album_ok(shell2, "agent-events")
        check(events["events"] == 3, f"late interview events: {events}")
        select_card(shell2, gen, 1)
        detail_press(shell2, "操作 回读受保护结果")
        _, value = shell2.wait(lambda k, _: k == "host-result", 40, "host-result")
        check(value != "failed", "reopen result readback failed")
        result = json.loads(value)
        check(result["result_label"] == "已回读唯一导出 · 第二张在前", "reopen result label")
        check(result["preview_data_uri"] == second_photo, "reopen preview is second cover")
        check(result["snapshot"]["revision"] == 9 and result["snapshot"]["status"] == "done",
              "reopen snapshot")
        again, _ = digest_of(shell2, "NATIVE_P03_RESULT")
        check(again == digest, f"result digest changed: {digest} -> {again}")
        wait_nsh_pages(shell2, {"album": 1})
        wait_nsh(shell2, "已回读唯一导出 · 第二张在前")
        check(version(shell2)["head"] == 9 and version(shell2)["writes"] == 0,
              "reopen must not write")
        files = output_files(tmpdir)
        check(len(files) == 1 and file_identity(files[0]) == first_identity,
              "output file changed across reopen")
        link2.check()
        print(f"PASS p03_reopen: interview events=3, one result digest={digest}, "
              "output unchanged, no write")
    finally:
        rc = shell2.close()
        link2.check()
        check(rc == 0, f"p03-audit exit code {rc}")


# ---------------------------------------------------------------------------
# Scenario: P04 - switch scheduler, unknown receipt, offline check, reconnect
# ---------------------------------------------------------------------------

def scenario_p04(binary, root):
    tmpdir = Path(tempfile.mkdtemp(prefix="p04-", dir=root))
    # Process 1: write succeeds but the acknowledgement is lost.
    shell, first = start_shell(binary, tmpdir, "scheduler-switch", label="p04-switch")
    try:
        check(first["state"] == "locked", "p04 must start locked")
        host_session(shell, "unlock")
        host_album_ok(shell, "setup")
        host_album_ok(shell, "snapshot-bind")
        state = request_desktop(shell, task_predicate(TASK_ID, status="review", revision=2, cover=1))
        gen = state["generation"]
        select_card(shell, gen, 1)
        wait_nsh_pages(shell, {"album": 1})
        wait_nsh(shell, "当前封面：第 1 张")
        press_nsh(shell, "选择第 2 张封面")
        state = wait_desktop(shell, task_predicate(TASK_ID, status="review", revision=4, cover=2),
                             desc="cover 2 selected")
        gen = state["generation"]
        wait_nsh(shell, "当前封面：第 2 张")
        second_photo = host_album_ok(shell, "review")["preview_data_uri"]
        check(second_photo.startswith("data:image/png;base64,"), "second cover preview")
        check(confirm_entries(shell) == "1", "confirm entry before write")
        retired = host_album_ok(shell, "bind")["ticket"]

        shell.send("test-primary-action")
        _, value = shell.wait(lambda k, _: k == "host-approve", 40, "host-approve")
        approval = json.loads(value)
        check(approval["accepted"] is False and approval["unknown"] is True,
              f"lost acknowledgement: {approval}")
        text = shell.wait_stderr("NATIVE_P04_WRITER")
        match = re.search(r"NATIVE_P04_WRITER head=5 digest=(\S+) write_readback=1 ack=dropped", text)
        check(match is not None, f"writer marker: {text}")
        digest = match.group(1)
        state = wait_desktop(shell, task_predicate(TASK_ID, status="running", revision=5, cover=2),
                             desc="running with unknown receipt")
        gen = state["generation"]
        check(card_report(shell) == "执行中 · 进度 2/2 · 封面第 2 张|no", "running card report")
        check(host_status(shell) == "导出结果未知 · 只可核对",
              f"status: {host_status(shell)}")
        check(confirm_entries(shell) == "0", "confirm entry must hide after unknown write")
        check(version(shell)["head"] == 5 and version(shell)["writes"] == 1, "head 5 writes 1")
        files = output_files(tmpdir)
        check(len(files) == 1, f"expected one output file, got {files}")
        written = file_identity(files[0])
        check(written["size"] == 979 and written["mode"] == 0o600, f"output: {written}")

        # Switch scheduler; the old ticket is rejected, the write stays pending.
        handoff = host_album_ok(shell, "scheduler-handoff")
        check(handoff["ok"] is True, f"handoff: {handoff}")
        text = shell.wait_stderr("NATIVE_P04_HANDOFF")
        check("NATIVE_P04_HANDOFF head=5->6->7 rebind=1 switch=1 late=3 dispatch=0 "
              "grants=4 source=0 lookup=0 writes=1" in text, f"handoff marker: {text}")
        check(version(shell)["head"] == 7 and version(shell)["writes"] == 1,
              "head 7 writes 1 after handoff")
        # The old executor's approval callback is retired and cannot write again.
        late = host_album_ok(shell, f"approve:{retired}")
        check(late["accepted"] is False and late["unknown"] is False,
              f"retired ticket after handoff: {late}")
        host_album_failed(shell, "bind")
        check(file_identity(files[0]) == written, "output changed by handoff")
        print(f"PASS p04_scheduler_switch: digest={digest} head=5 writes=1 "
              "status=导出结果未知 · 只可核对 handoff head=7")
    finally:
        rc = shell.close()
        check(rc == 0, f"p04-switch exit code {rc}")

    # Process 2: offline readback check fails; the task stays pending, no write.
    # The result endpoint is unreachable at the OS boundary for this process:
    # reading the already written ciphertext is denied, so the host's readback
    # check fails while the task vault stays intact.
    shell, first = start_shell(binary, tmpdir, "scheduler-offline", label="p04-offline",
                               deny_read=[files[0]], deny_write=[files[0]])
    try:
        check(first["state"] == "locked", "offline process must start locked")
        host_session(shell, "unlock")
        host_album_ok(shell, "init-existing")
        host_album_ok(shell, "resume")
        text = shell.wait_stderr("NATIVE_P04_OFFLINE")
        for needle in (
            "NATIVE_P04_OFFLINE head=8 checks=1 matches=0 writes=0 receipt=none",
            "NATIVE_P04_CHECK matched=false reads=1 writes=0",
        ):
            check(needle in text, f"missing marker {needle!r}")
        host_album_ok(shell, "snapshot-bind")
        state = request_desktop(shell, task_predicate(TASK_ID, status="running", revision=8, cover=2))
        gen = state["generation"]
        select_card(shell, gen, 1)
        check(card_report(shell) == "执行中 · 进度 2/2 · 封面第 2 张|no", "offline card report")
        check(confirm_entries(shell) == "0", "offline must not offer confirm")
        check(version(shell)["head"] == 8 and version(shell)["writes"] == 0,
              "offline head 8 writes 0")
        files = output_files(tmpdir)
        check(len(files) == 1 and file_identity(files[0]) == written,
              "offline process changed the output")
        print("PASS p04_offline: readback mismatch, head=8, still pending, "
              "no write, no confirm entry, output unchanged")
    finally:
        rc = shell.close()
        check(rc == 0, f"p04-offline exit code {rc}")

    # Process 3: reconnect; one matching read completes the task, duplicates denied.
    shell, first = start_shell(binary, tmpdir, "scheduler-query", label="p04-query",
                               deny_write=[files[0]])
    try:
        check(first["state"] == "locked", "query process must start locked")
        host_session(shell, "unlock")
        host_album_ok(shell, "init-existing")
        host_album_ok(shell, "resume")
        text = shell.wait_stderr("NATIVE_P04_MATCH")
        for needle in (
            "NATIVE_P04_MATCH head=10 checks=1 matches=1 duplicate=denied writes=0",
            "NATIVE_P04_CHECK matched=true reads=1 writes=0",
        ):
            check(needle in text, f"missing marker {needle!r}")
        host_album_ok(shell, "snapshot-bind")
        state = request_desktop(shell, task_predicate(TASK_ID, status="done", revision=10, cover=2))
        gen = state["generation"]
        select_card(shell, gen, 1)
        check(card_report(shell) == "已完成 · 进度 2/2 · 封面第 2 张|no", "query card report")
        check(confirm_entries(shell) == "0", "done card has no confirm entry")
        audit = host_album_ok(shell, "p04-result")
        check(audit["ok"] is True, f"p04-result: {audit}")
        shell.wait_stderr("NATIVE_P04_AUDIT head=10 writes=0 approval=0 source=0")
        detail_press(shell, "操作 回读受保护结果")
        _, value = shell.wait(lambda k, _: k == "host-result", 40, "host-result")
        check(value != "failed", "query result readback failed")
        result = json.loads(value)
        check(result["result_label"] == "已回读唯一导出 · 第二张在前", "query result label")
        check(result["preview_data_uri"] == second_photo, "query preview is second cover")
        check(result["snapshot"]["revision"] == 10 and result["snapshot"]["status"] == "done",
              "query result snapshot")
        text = shell.wait_stderr("NATIVE_P04_RESULT")
        check(f"NATIVE_P04_RESULT digest={digest} bytes=947 deliveries=1 cover=2" in text,
              f"result marker: {text}")
        wait_nsh_pages(shell, {"album": 1})
        for label in ("已完成", "当前封面：第 2 张", "已回读唯一导出 · 第二张在前"):
            wait_nsh(shell, label)
        check(version(shell)["head"] == 10 and version(shell)["writes"] == 0,
              "query head 10 writes 0")
        files = output_files(tmpdir)
        check(len(files) == 1 and file_identity(files[0]) == written,
              "query process changed the output")
        print(f"PASS p04_query: one matching read head=10, digest={digest} unchanged, "
              "duplicate denied, output unchanged")
    finally:
        rc = shell.close()
        check(rc == 0, f"p04-query exit code {rc}")

    # Process 4: restart after completion; only the single result can be read back.
    shell, first = start_shell(binary, tmpdir, "scheduler-audit", label="p04-audit",
                               deny_write=[files[0]])
    try:
        check(first["state"] == "locked", "audit process must start locked")
        host_session(shell, "unlock")
        host_album_ok(shell, "init-existing")
        host_album_ok(shell, "resume")
        host_album_ok(shell, "snapshot-bind")
        state = request_desktop(shell, task_predicate(TASK_ID, status="done", revision=11, cover=2))
        gen = state["generation"]
        select_card(shell, gen, 1)
        check(card_report(shell) == "已完成 · 进度 2/2 · 封面第 2 张|no", "audit card report")
        audit = host_album_ok(shell, "p04-result")
        check(audit["ok"] is True, f"p04-result: {audit}")
        shell.wait_stderr("NATIVE_P04_AUDIT head=11 writes=0 approval=0 source=0")
        # Late approval or a fresh bind cannot write again after restart.
        late = host_album_ok(shell, "approve:1")
        check(late["accepted"] is False and late["unknown"] is False,
              f"late approval after restart: {late}")
        host_album_failed(shell, "bind")
        detail_press(shell, "操作 回读受保护结果")
        _, value = shell.wait(lambda k, _: k == "host-result", 40, "host-result")
        check(value != "failed", "audit result readback failed")
        result = json.loads(value)
        check(result["result_label"] == "已回读唯一导出 · 第二张在前", "audit result label")
        check(result["preview_data_uri"] == second_photo, "audit preview is second cover")
        text = shell.wait_stderr("NATIVE_P04_RESULT")
        check(f"NATIVE_P04_RESULT digest={digest} bytes=947 deliveries=1 cover=2" in text,
              f"result marker: {text}")
        wait_nsh_pages(shell, {"album": 1})
        wait_nsh(shell, "已回读唯一导出 · 第二张在前")
        check(version(shell)["head"] == 11 and version(shell)["writes"] == 0,
              "audit head 11 writes 0")
        files = output_files(tmpdir)
        check(len(files) == 1 and file_identity(files[0]) == written,
              "audit process changed the output")
        print(f"PASS p04_audit: restart readback head=11 digest={digest}, "
              "late approval denied, output unchanged")
    finally:
        rc = shell.close()
        check(rc == 0, f"p04-audit exit code {rc}")


def main():
    args = sys.argv[1:]
    scenario = "all"
    if "--scenario" in args:
        i = args.index("--scenario")
        scenario = args[i + 1]
        del args[i:i + 2]
    binary = Path(args[0] if args else "build/PawkoMainDesktopTest").resolve()
    check(binary.exists(), f"missing shell binary {binary}")
    base = os.environ.get("TMPDIR") or tempfile.gettempdir()
    root = Path(tempfile.mkdtemp(prefix="pawko-p03-p04-", dir=base))
    print(f"shell={binary} tmp={root}")
    try:
        if scenario in ("all", "session"):
            scenario_session_gate(binary, root)
        if scenario in ("all", "p03"):
            scenario_p03(binary, root)
        if scenario in ("all", "p04"):
            scenario_p04(binary, root)
        for record in PROCESS_RECORDS:
            wrapped = " sandbox-exec" if record["wrapped"] else ""
            print(f"PROCESS {record['label']} pid={record['pid']} rc={record['rc']}{wrapped}")
            for line in record["workers"]:
                print(f"  {line}")
        print("V09_P03_P04_HOST_OK")
    finally:
        if os.environ.get("PAWKO_KEEP_TMP") != "1":
            shutil.rmtree(root, ignore_errors=True)


if __name__ == "__main__":
    main()
