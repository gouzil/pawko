#!/usr/bin/env python3
"""Drive the current Mac shell album page and report the photo-picker control.

Usage: album-picker-repro.py [binary] [--shot path.png]

The binary must be a PAWKO_TESTING build (build/PawkoMainTest) exposing the
test-nsh-* hooks.  Output is a JSON object with whether the picker button and
failure notice are present in the rendered NSH page.
"""
import base64
import json
import queue
import subprocess
import sys
import threading
import time
from pathlib import Path


class Driver:
    def __init__(self, binary):
        self.process = subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.PIPE, text=True, bufsize=1)
        self.events = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.process.stdout:
            kind, value = line.rstrip("\n").split("\t", 1)
            self.events.put((kind, base64.b64decode(value).decode()))

    def send(self, kind, value=""):
        data = base64.b64encode(value.encode()).decode()
        self.process.stdin.write(f"{kind}\t{data}\n")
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


def wait_nsh_pages(driver, expected):
    deadline = time.time() + 20
    last = ""
    while time.time() < deadline:
        driver.send("test-nsh-pages")
        last = driver.report()
        fields = dict(field.split(":") for field in last.split("|"))
        if all(fields.get(name) == str(value) for name, value in expected.items()):
            return fields
        time.sleep(0.2)
    raise AssertionError(f"NSH pages not ready: {last}")


def has(driver, text):
    driver.send("test-nsh-has", text)
    return driver.report() == "nsh-found"


def window_ids(driver):
    driver.send("test-window-ids")
    return {k: int(v) for k, v in (f.split(":") for f in driver.report().split("|"))}


def main():
    args = sys.argv[1:]
    shot = None
    if "--shot" in args:
        i = args.index("--shot")
        shot = args[i + 1]
        del args[i:i + 2]
    binary = args[0] if args else "build/PawkoMainTest"
    driver = Driver(binary)
    try:
        driver.send("begin", "1")
        parts = ["旅行相册", "选择封面 · 12 张照片", "相册", "album-1", "确认导出"]
        driver.send("card", "|".join(base64.b64encode(p.encode()).decode() for p in parts))
        driver.send("end", "1")
        snapshot = {
            "snapshot": {"task_id": "album-1", "owner_id": "local-user", "executing_device": "fixture-device",
                         "term": 1, "revision": 1, "view_id": "view-1", "status": "review", "cover": 1,
                         "count": 12, "confirmed": False, "receipt": None},
            "result_label": "仅存本机 · 图片 / 旅行相册",
        }
        driver.send("album", "1,0\t" + json.dumps(snapshot))
        driver.wait(lambda kind, _: kind == "select", timeout=20)
        wait_nsh_pages(driver, {"tasks": 1, "album": 1, "fallback": 0})
        time.sleep(0.5)
        if shot:
            ids = window_ids(driver)
            driver.send("test-show-b")
            time.sleep(0.4)
            subprocess.run(["/usr/sbin/screencapture", "-x", "-l", str(ids["B"]), shot], check=False)

        result = {
            "binary": binary,
            "page": "album",
            "button_label_present": has(driver, "选择相册图片"),
            "button_text_present": has(driver, "选择图片"),
            "failure_notice_present": has(driver, "未导入：素材授权暂不可用"),
        }
        if result["button_label_present"]:
            driver.send("test-nsh-press", "选择相册图片")
            result["press_result"] = driver.report()
            deadline = time.time() + 5
            while time.time() < deadline and not has(driver, "未导入：素材授权暂不可用"):
                time.sleep(0.2)
            result["failure_notice_present"] = has(driver, "未导入：素材授权暂不可用")
            result["notice_after_press"] = "未导入：素材授权暂不可用" if result["failure_notice_present"] else ""
            if shot:
                time.sleep(0.3)
                ids = window_ids(driver)
                driver.send("test-show-b")
                time.sleep(0.4)
                subprocess.run(["/usr/sbin/screencapture", "-x", "-l", str(ids["B"]), shot], check=False)
        result["confirm_export_present"] = has(driver, "确认导出")
        print(json.dumps(result, ensure_ascii=False, indent=2))
    finally:
        driver.close()


if __name__ == "__main__":
    main()
