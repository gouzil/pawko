#!/usr/bin/env python3
"""Real host tests for the ported v07 desktop host modules.

Covers three surfaces:
  1. shell task projection (build/PawkoMainDesktopTest linked against the
     test staticlib with PAWKO_DESKTOP_TEST; and the production build/PawkoMain)
  2. desktop_chat fixture driven through the C ABI with a Unix-socket broker
     (build/desktop-probe + socketpair stdin)
  3. production binary/symbol hygiene (no test selectors, fixture data,
     JVM/JNI, write or export entry points)
"""
import base64
import json
import os
import queue
import secrets
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

TASK_ID = "01234567-89ab-cdef-0123-456789abcdef"
REVIEW_TASK = {
    "id": TASK_ID,
    "term": 1,
    "revision": 4,
    "status": "review",
    "progress": 2,
    "cover": 2,
    "count": 2,
}
RUNNING_TASK = dict(REVIEW_TASK, revision=5, status="running")


def encoded(kind, value):
    return f"{kind}\t{base64.b64encode(value.encode()).decode()}\n"


class Driver:
    def __init__(self, binary):
        self.process = subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.PIPE, text=True, bufsize=1)
        self.events = queue.Queue()
        self.history = []
        self.history_lock = threading.Lock()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.process.stdout:
            kind, value = line.rstrip("\n").split("\t", 1)
            decoded = (kind, base64.b64decode(value).decode())
            with self.history_lock:
                self.history.append(decoded)
            self.events.put(decoded)

    def send(self, kind, value=""):
        self.process.stdin.write(encoded(kind, value))
        self.process.stdin.flush()

    def wait(self, predicate, timeout=20):
        deadline = time.time() + timeout
        while time.time() < deadline:
            try:
                kind, value = self.events.get(timeout=0.2)
            except queue.Empty:
                continue
            if predicate(kind, value):
                return kind, value
        raise TimeoutError("timed out waiting for shell event")

    def report(self, timeout=20):
        return self.wait(lambda kind, _: kind == "test-report", timeout)[1]

    def close(self):
        if self.process.stdin:
            self.process.stdin.close()
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            self.process.wait(timeout=10)


def start_shell(binary):
    driver = Driver(binary)
    _, first = driver.wait(lambda kind, _: kind == "desktop-task", 30)
    driver.wait(lambda kind, _: kind == "ready", 30)
    return driver, json.loads(first)


def assert_task_keys(state):
    assert set(state) <= {"state", "generation", "tasks"}, state
    assert isinstance(state["generation"], str), state
    for task in state.get("tasks", []):
        assert set(task) == {"id", "term", "revision", "status", "progress", "cover", "count"}, task


def test_shell_task_projection(binary):
    driver, initial = start_shell(binary)
    try:
        assert initial == {"state": "locked", "generation": "1"}, initial
        assert_task_keys(initial)

        def run_case(case, expect_state, expect_tasks=None, expect_ok=True):
            driver.send("test-desktop-case", str(case))
            _, payload = driver.wait(lambda kind, _: kind == "desktop-task", 20)
            report = driver.report(20)
            assert report == ("desktop-case-ok" if expect_ok else "desktop-case-failed"), (case, report)
            state = json.loads(payload)
            assert state["state"] == expect_state, (case, state)
            assert_task_keys(state)
            if expect_tasks is None:
                assert "tasks" not in state, (case, state)
            else:
                assert state.get("tasks") == expect_tasks, (case, state)
            return state

        def run_reads():
            driver.send("test-desktop-reads")
            return driver.report(20)

        def wait_pages(expected, timeout=20):
            deadline = time.time() + timeout
            last = ""
            while time.time() < deadline:
                driver.send("test-nsh-pages")
                last = driver.report(20)
                fields = dict(field.split(":") for field in last.split("|"))
                if all(fields.get(name) == str(value) for name, value in expected.items()):
                    return fields
                time.sleep(0.2)
            raise AssertionError(f"NSH pages not ready: {last}")

        # Trusted unlock session path: present snapshot exposes exactly one
        # read-only projection, and repeated reads across entries agree.
        first = run_case(4, "present", [REVIEW_TASK])
        # The same host task state is projected into the main window list,
        # detail view and menu bar task view.
        wait_pages({"tasks": 1, "detail": 1})
        driver.send("test-menu-payload")
        menu = json.loads(driver.report(20))
        assert menu["mode"] == "list" and len(menu["cards"]) == 1, menu
        menu_card = menu["cards"][0]
        assert menu_card["id"] == TASK_ID and "待确认" in menu_card["title"], menu_card
        assert "进度 2/2" in menu_card["title"] and "封面第 2 张" in menu_card["title"], menu_card
        assert run_reads() == "desktop-reads:1"
        driver.send("desktop-task")
        _, second_payload = driver.wait(lambda kind, _: kind == "desktop-task", 20)
        second = json.loads(second_payload)
        assert second["state"] == "present" and second["tasks"] == first["tasks"], second
        assert int(second["generation"]) == int(first["generation"]) + 1, (first, second)
        assert run_reads() == "desktop-reads:2"
        run_case(8, "present", [RUNNING_TASK])

        # Refusals: locked, denied, unavailable, empty, lock-after-read,
        # scope change, stale grant generation, damaged/missing index,
        # head version bump, pending head.
        cases = [
            (0, "locked", 0),
            (1, "denied", 0),
            (2, "unavailable", 1),
            (3, "empty", 1),
            (5, "locked", 1),
            (6, "denied", 1),
            (7, "denied", 1),
            (9, "unavailable", 1),
            (10, "unavailable", 1),
            (11, "unavailable", 1),
        ]
        for case, expected, reads in cases:
            run_case(case, expected)
            assert run_reads() == f"desktop-reads:{reads}", case

        # Invalidate after a present read clears grants/views: locked remains.
        run_case(4, "present", [REVIEW_TASK])
        driver.send("desktop-invalidate")
        _, payload = driver.wait(lambda kind, _: kind == "desktop-task", 20)
        assert json.loads(payload)["state"] == "locked", payload
        driver.send("desktop-task")
        _, payload = driver.wait(lambda kind, _: kind == "desktop-task", 20)
        assert json.loads(payload)["state"] == "locked", payload
        assert run_reads() == "desktop-reads:1", "locked source must not touch the task host"
        wait_pages({"tasks": 0, "detail": 0})
        driver.send("test-menu-payload")
        assert driver.report(20) == "", "invalidation must clear host task views"

        # Real NSWorkspace session-resign observer path.
        run_case(4, "present", [REVIEW_TASK])
        driver.send("test-desktop-resign")
        _, payload = driver.wait(lambda kind, _: kind == "desktop-task", 20)
        state = json.loads(payload)
        assert state["state"] == "locked" and "tasks" not in state, state
        driver.send("desktop-task")
        _, payload = driver.wait(lambda kind, _: kind == "desktop-task", 20)
        assert json.loads(payload)["state"] == "locked", payload
    finally:
        driver.close()
    print("PASS shell task projection (cases 0-11, repeated reads, invalidate, session resign)")


def test_production_shell(binary):
    driver, initial = start_shell(binary)
    try:
        assert initial == {"state": "locked", "generation": "1"}, initial
        assert_task_keys(initial)
        driver.send("desktop-task")
        _, payload = driver.wait(lambda kind, _: kind == "desktop-task", 20)
        state = json.loads(payload)
        assert state == {"state": "locked", "generation": "2"}, state
        # Production chat bridge is a stub: reads and writes are refused.
        for command in ("view\t0\t", "draft\t1\thello", "send\t1\thello"):
            driver.send("desktop-chat", command)
            _, value = driver.wait(lambda kind, _: kind == "desktop-chat", 20)
            assert value == "", (command, value)
        driver.send("desktop-invalidate")
        _, payload = driver.wait(lambda kind, _: kind == "desktop-task", 20)
        assert json.loads(payload)["state"] == "locked", payload
    finally:
        driver.close()
    print("PASS production shell locked state and refused chat bridge")


def test_production_hygiene(shell_binary, companion_binary, prod_lib):
    data = Path(shell_binary).read_bytes()
    for token in (b"test-desktop", b"test-report", b"fixture-user", b"fixture-device",
                  b"fixture-session", b"test-private-index-draft", b"NATIVE_TASK_VIEW",
                  b"synthetic-chat-user", b"isolated-mac", "主对话原话".encode(),
                  "合成迟到转写".encode(), b"pawko_desktop_test_case",
                  b"pawko_desktop_chat_test", b"pawko_services_", b"pawko_nsh_test_interaction",
                  b"pawko_test_album_entries", b"PAWKO_M03_PHASE", b"m03-private-install",
                  b"album.choose_photos", b"supports_photo_picker",
                  "选择相册图片".encode(), "选择图片".encode(),
                  "未导入：素材授权暂不可用".encode(), "已取消选择".encode()):
        assert token not in data, token
    companion = Path(companion_binary).read_bytes()
    for token in (b"test-desktop", b"pawko_desktop_test_case", b"fixture-user",
                  b"album.choose_photos", b"supports_photo_picker"):
        assert token not in companion, token
    prod = Path(prod_lib).read_bytes()
    for token in (b"album.choose_photos", b"supports_photo_picker",
                  "选择相册图片".encode(), "选择图片".encode(),
                  "未导入：素材授权暂不可用".encode(), "已取消选择".encode()):
        assert token not in prod, token

    exported = subprocess.run(["nm", "-g", prod_lib], capture_output=True, text=True).stdout
    desktop = sorted({line.split()[-1] for line in exported.splitlines()
                      if line.split() and line.split()[-1].startswith("_pawko_desktop")})
    assert desktop == ["_pawko_desktop_chat", "_pawko_desktop_task_invalidate",
                       "_pawko_desktop_task_read"], desktop
    for forbidden in ("write", "export", "import", "upload", "share"):
        assert not any(forbidden in name for name in desktop), (forbidden, desktop)

    for binary in (shell_binary, companion_binary):
        strings = subprocess.run(["strings", "-a", binary], check=True, capture_output=True, text=True).stdout.splitlines()
        selectors = sorted({line for line in strings if line.startswith("test-")})
        assert not selectors, (binary, selectors)
        symbols = subprocess.run(["nm", binary], capture_output=True, text=True).stdout
        lowered = symbols.lower()
        for token in ("javavm", "jni_", "libjvm", "libjava", "jvm"):
            assert token not in lowered, (binary, token)
        linked = subprocess.run(["otool", "-L", binary], check=True, capture_output=True, text=True).stdout
        assert "jvm" not in linked.lower() and "java" not in linked.lower(), linked
    print("PASS production hygiene (no test selectors/fixtures/picker, no JVM/JNI, read-only symbols)")


def frame(version, digest=None):
    out = bytearray(41)
    if digest is None:
        out[0] = ord("P")
    else:
        out[0] = ord("V")
        out[9:] = digest
    out[1:9] = struct.pack(">Q", version)
    return bytes(out)


class Broker(threading.Thread):
    def __init__(self, conn, old_callbacks, key, head):
        super().__init__(daemon=True)
        self.conn = conn
        self.old_callbacks = old_callbacks
        self.key = key
        self.head = head
        self.frozen = False
        self.ops = []
        self.keys = 0
        self.reads = 0
        self.writes = 0
        self.blocked = 0
        self.recorded_callbacks = None
        self.error = None

    def recv_exact(self, count):
        data = b""
        while len(data) < count:
            chunk = self.conn.recv(count - len(data))
            if not chunk:
                raise AssertionError(f"short read {len(data)}/{count}")
            data += chunk
        return data

    def transition_ok(self, expected, proposed):
        zero = b"\x00" * 41
        if proposed == zero:
            return False
        tag, version = chr(proposed[0]), struct.unpack(">Q", proposed[1:9])[0]
        if version == 0 or tag not in ("P", "V"):
            return False
        if expected == zero:
            return True
        etag = chr(expected[0])
        ever = struct.unpack(">Q", expected[1:9])[0]
        if etag == "P":
            return tag == "V" and version == ever
        if etag == "V":
            return tag == "P" and version == ever + 1
        return False

    def run(self):
        try:
            self.conn.sendall(struct.pack(">QQ", *self.old_callbacks))
            while True:
                tag = self.conn.recv(1)
                if not tag:
                    break
                self.ops.append(tag.decode())
                if tag == b"K":
                    self.keys += 1
                    self.conn.sendall(self.key)
                elif tag == b"R":
                    self.reads += 1
                    self.conn.sendall(b"=" + self.head)
                elif tag == b"C":
                    self.writes += 1
                    data = self.recv_exact(82)
                    expected, proposed = data[:41], data[41:]
                    if self.frozen or expected != self.head or not self.transition_ok(expected, proposed):
                        self.blocked += 1
                        self.conn.sendall(b"!")
                        continue
                    self.head = proposed
                    self.conn.sendall(b"=")
                elif tag == b"T":
                    self.recorded_callbacks = struct.unpack(">QQ", self.recv_exact(16))
                    self.old_callbacks = self.recorded_callbacks
                    self.conn.sendall(b"=")
                elif tag == b"F":
                    self.frozen = True
                    self.conn.sendall(b"=")
                else:
                    raise AssertionError(f"unknown broker tag {tag!r}")
        except Exception as error:  # noqa: BLE001 - surfaced by run_probe
            self.error = error
        finally:
            try:
                self.conn.close()
            except OSError:
                pass


def run_probe(binary, tmpdir, phase, script, old_callbacks=(0, 0), key=None, head=None):
    parent, child = socket.socketpair(socket.AF_UNIX, socket.SOCK_STREAM)
    env = os.environ.copy()
    env["PAWKO_M03_PHASE"] = phase
    env["PAWKO_PROBE_SCRIPT"] = "\n".join(script)
    env["TMPDIR"] = str(tmpdir)
    process = subprocess.Popen([binary], stdin=child, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    child.close()
    broker = Broker(parent, old_callbacks, key or secrets.token_bytes(32), head or b"\x00" * 41)
    broker.start()
    out, err = process.communicate(timeout=90)
    broker.join(timeout=15)
    if broker.is_alive():
        parent.close()
        broker.join(timeout=5)
        raise AssertionError("broker did not finish after probe exit")
    parent.close()
    if broker.error is not None:
        raise AssertionError(f"broker failed: {broker.error!r}; stderr={err.decode(errors='replace')}")
    assert process.returncode == 0, (process.returncode, err.decode(errors="replace"))
    results = []
    for line in out.decode().splitlines():
        if line.startswith("RESULT\t"):
            results.append(line.split("\t", 1)[1])
    return results, broker


def task_state(snapshot):
    return {key: snapshot[key] for key in ("current", "title", "history", "sessions", "draft", "split")}


def test_chat_session(probe, tmpdir):
    install = Path(tmpdir) / "m03-private-install"
    install.mkdir(mode=0o700)
    key = secrets.token_bytes(32)

    # Process 1: trusted unlock session initializes and edits the shared task state.
    script = [
        "test\t0\t",
        "view\t0\t",
        "view\t@first\t",
        "draft\t@last\t主草稿一",
        "draft\t@last\t主草稿末次编辑",
        "send\t@last\t主草稿末次编辑",
        "view\t@first\t",
        "test\t1\t",
        "test\t6\t",
        "view\t@last\t",
    ]
    results, broker = run_probe(probe, tmpdir, "create", script, key=key)
    assert results[0] == "true", results
    initial = json.loads(results[1])
    assert initial["current"] == "main" and initial["title"] == "主对话", initial
    assert initial["history"] == "" and initial["draft"] == "", initial
    assert initial["sessions"] == [{"id": "main", "title": "主对话"}], initial
    assert initial["split"] is None, initial
    assert json.loads(results[2]) == initial, results[2]
    drafted = json.loads(results[3])
    assert drafted["draft"] == "主草稿一" and drafted["generation"] == initial["generation"], drafted
    drafted = json.loads(results[4])
    assert drafted["draft"] == "主草稿末次编辑" and drafted["generation"] == initial["generation"], drafted
    sent = json.loads(results[5])
    assert sent["history"] == "主草稿末次编辑" and sent["draft"] == "", sent
    assert sent["generation"] != initial["generation"], sent
    assert isinstance(sent["split"], str) and sent["split"].startswith("message-"), sent
    assert results[6] == "", "old generation callback must be refused"
    assert results[7] == "true" and results[8] == "true", results
    assert json.loads(results[9]) == sent, "same session state across view calls"
    assert broker.keys == 1 and broker.reads >= 1 and broker.writes >= 1, broker.ops
    assert broker.recorded_callbacks and all(broker.recorded_callbacks), broker.recorded_callbacks
    old_callbacks = broker.recorded_callbacks
    head = broker.head

    # Process 2: reopen sees the same task state; stale callbacks are refused.
    script = [
        "test\t0\t",
        "view\t0\t",
        "view\t@first\t",
        "test\t7\t",
        "test\t1\t",
        "test\t2\t",
        "view\t@last\t",
        "test\t3\t",
        "view\t@last\t",
    ]
    results, broker = run_probe(probe, tmpdir, "reopen", script, old_callbacks, key, head)
    assert results[0] == "true", results
    reopened = json.loads(results[1])
    assert task_state(reopened) == task_state(sent), (task_state(reopened), task_state(sent))
    assert reopened["generation"] != sent["generation"], "reopen issues a fresh generation"
    assert json.loads(results[2]) == reopened, results[2]
    assert results[3] == "true", "old/late callbacks must be rejected"
    assert results[4] == "true" and results[5] == "true", results
    recorded = json.loads(results[6])
    assert recorded["history"] == "主草稿末次编辑\n合成迟到转写", recorded
    assert recorded["generation"] == reopened["generation"], recorded
    assert results[7] == "true" and results[8] == "", "revocation refuses reads"
    head = broker.head

    # Process 3: revoked user switch refuses the same session.
    script = ["test\t0\t", "view\t0\t", "test\t4\t", "view\t@last\t"]
    results, broker = run_probe(probe, tmpdir, "reopen", script, old_callbacks, key, head)
    assert results[0] == "true" and results[1] != "", results
    assert "合成迟到转写" in json.loads(results[1])["history"], results[1]
    assert results[2] == "true" and results[3] == "", results
    head = broker.head

    # Process 4: frozen head fences writes; a refused write clears the session.
    script = ["test\t0\t", "view\t0\t", "test\t8\t", "draft\t@last\t冻结后草稿", "view\t@last\t", "test\t1\t", "test\t2\t"]
    results, broker = run_probe(probe, tmpdir, "reopen", script, old_callbacks, key, head)
    assert results[0] == "true" and results[1] != "", results
    assert results[2] == "true", results
    assert results[3] == "", "frozen storage must refuse writes"
    assert results[4] == "", "refused write clears the session"
    assert results[5] == "false" and results[6] == "false", results
    assert broker.frozen and broker.blocked >= 1, (broker.frozen, broker.blocked)
    head = broker.head

    # Process 5: a too-small output buffer invalidates the session.
    script = ["test\t0\t", "view\t0\t", "overflow\t@last\t溢出草稿", "view\t@last\t"]
    results, broker = run_probe(probe, tmpdir, "reopen", script, old_callbacks, key, head)
    assert results[0] == "true" and results[1] != "", results
    assert results[2] == "", "overflow must refuse and clear state"
    assert results[3] == "", "cleared session must refuse further reads"
    head = broker.head

    # Unauthorized phases: no key, head or write traffic at all.
    for phase in ("locked", "revoked", "other-user", "expired", "task-only"):
        results, broker = run_probe(probe, tmpdir, phase, ["test\t0\t"], old_callbacks, key, head)
        assert results == ["false"], (phase, results)
        assert broker.ops == [] and broker.keys == 0 and broker.reads == 0 and broker.writes == 0, (phase, broker.ops)
    print("PASS chat session (same task state, reopen, stale callbacks, revoke, freeze, overflow, locked/expired)")


def main():
    shell_test, production, probe, companion, prod_lib = sys.argv[1:6]
    test_shell_task_projection(shell_test)
    test_production_shell(production)
    test_production_hygiene(production, companion, prod_lib)
    tmpdir = tempfile.mkdtemp(prefix="pawko-v07-chat-")
    try:
        test_chat_session(probe, tmpdir)
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)
    print("V07_HOST_TEST_OK")


if __name__ == "__main__":
    main()
