#!/usr/bin/env python3
import base64
import json
import os
import queue
import re
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zlib
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent


def png(width=640, height=360):
    rows = []
    for y in range(height):
        row = bytearray([0])
        for x in range(width):
            row += bytes((40 + x * 120 // width, 70 + y * 100 // height, 110 + x * 80 // width))
        rows.append(bytes(row))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff)

    return (b"\x89PNG\r\n\x1a\n" +
            chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)) +
            chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b""))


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

    def mark(self):
        with self.history_lock:
            return len(self.history)

    def since(self, mark):
        with self.history_lock:
            return self.history[mark:]

    def close(self):
        if self.process.stdin:
            self.process.stdin.close()
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            self.process.wait(timeout=10)
        if self.process.returncode != 0:
            error = self.process.stderr.read()
            raise AssertionError(f"shell exited {self.process.returncode}: {error}")


def capture(window_id, path):
    if window_id <= 0:
        raise AssertionError(f"capture failed for {path}: window is not visible")
    last = None
    for _ in range(5):
        last = subprocess.run(["/usr/sbin/screencapture", "-x", "-l", str(window_id), str(path)],
                              capture_output=True, text=True)
        if last.returncode == 0 and Path(path).exists():
            return
        time.sleep(0.4)
    raise AssertionError(f"capture failed for {path}: {last.stderr.strip()}")


def window_ids(driver):
    driver.send("test-window-ids")
    value = driver.report()
    result = {}
    for field in value.split("|"):
        key, number = field.split(":")
        result[key] = int(number)
    return result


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


def assert_product_source():
    sources = [ROOT / "mac/Main.swift", ROOT / "mac/PawkoShellViews.swift", ROOT / "mac/PawkoTheme.swift"]
    text = "\n".join(path.read_text() for path in sources)
    for forbidden in ("01:23", "MacBook Pro", "Redmi K30", "Mac mini", "2 台在线", "待确认 2"):
        assert forbidden not in text, f"fabricated product default remains: {forbidden}"
    for token in ("taskFont", "photoFont", "rowHeight", "coverRadius"):
        assert text.count(token) >= 2, f"theme token is declared but not applied: {token}"
    assert "pawko_nsh_confirm" in (ROOT / "mac/nsh-host/lib.rs").read_text()
    theme_source = (ROOT / "mac/PawkoTheme.swift").read_text()
    avatar_source = theme_source.split("private enum PawkoCatArt", 1)[1].split("final class PawkoWaveformView", 1)[0]
    for path in (
        "M262 305C308 288 268 232 314 215",
        "M142 245q55 28 126-4",
        "M129 205c1-15-1-48 9-55",
        "M142 248c8-18 34-10 48-22",
        "M153 286q-5 21-23 8",
        "M98 256c-6-22 9-23 16-23",
    ):
        assert path in avatar_source, f"brand avatar geometry missing: {path}"
    assert "static let blush = NSColor(pawkoHex: 0xf0794b)" in avatar_source
    assert "PawkoCatArt.blush.setFill()" in avatar_source
    assert not re.search(r"PawkoTheme\.brand\b", text), "unused brand token is still referenced"
    assert "static let primaryHover = NSColor(pawkoHex: 0xffa45a)" in theme_source
    assert "static let primaryPressed = NSColor(pawkoHex: 0xff8a42)" in theme_source
    assert "PawkoTheme.primaryHover" in theme_source and "PawkoTheme.primaryPressed" in theme_source
    shell_source = (ROOT / "mac/PawkoShellViews.swift").read_text()
    assert "PawkoUserAvatarView(size: 26)" in shell_source
    assert "let avatar = PawkoCatAvatarView(size: 26)" not in shell_source
    assert "focused ? PawkoTheme.hot : PawkoTheme.line" in shell_source
    assert "final class PawkoMainWindow" in shell_source
    assert "onFirstResponderChange" in shell_source
    theme = json.loads((ROOT / "shared/theme/mac.json").read_text())["cssVars"]
    assert theme["light"] == theme["dark"], "Mac light/dark token sets drifted"
    for name, value in {
        "hover": "#ffffff12", "primary-hover": "#ffa45a", "primary-pressed": "#ff8a42",
        "hot": "#ffae72", "sel": "#ff99491f", "soft": "#ffffff0c", "line": "#ffffff14",
        "accent": "#ff99491f", "accent-foreground": "#ffae72", "primary": "#ff9b55",
    }.items():
        for variant in ("light", "dark"):
            assert theme[variant][name] == value, (variant, name, theme[variant].get(name))
    for ui in ("album", "task", "conversation"):
        config = json.loads((ROOT / f"shared/{ui}-ui/nsh.json").read_text())
        assert config.get("theme") == "../theme/mac.json", (ui, config.get("theme"))
        app = (ROOT / f"shared/{ui}-ui/App.tsx").read_text()
        for literal in ("#ffffff12", "#ff99491f", "#ffae72", "#ffad67", "#ff8a42", "#ff9b55"):
            assert literal not in app, f"shared {ui} page bypasses theme token with {literal}"
    album = (ROOT / "shared/album-ui/App.tsx").read_text()
    assert "rounded-[11px]" in album and "selected:border-hot" in album
    assert "hover:bg-hover" in album and "active:bg-sel" in album and "selected:bg-sel" in album
    assert "hover:bg-primary-hover" in album and "active:bg-primary-pressed" in album and "disabled:opacity-50" in album
    assert album.count('accessibilityLabel="确认导出"') == 1
    assert "<If when={!value().shell_confirm}>" in album
    for forbidden in ("选择相册图片", "选择图片", "supports_photo_picker", "choose_photos",
                      "未导入：素材授权暂不可用", "已取消选择"):
        assert forbidden not in album, f"album page carries removed picker affordance: {forbidden}"
    album_config = json.loads((ROOT / "shared/album-ui/nsh.json").read_text())
    assert album_config["capabilities"]["host"] == ["album.snapshot", "album.intent"], album_config["capabilities"]
    host_source = (ROOT / "mac/nsh-host/lib.rs").read_text()
    for forbidden in ("album.choose_photos", "supports_photo_picker"):
        assert forbidden not in host_source, f"host carries removed picker path: {forbidden}"
    assert 'text == "choose"' not in (ROOT / "mac/Main.swift").read_text()
    task = (ROOT / "shared/task-ui/App.tsx").read_text()
    assert "rounded-lg" in task and "selected:bg-sel" in task and "group-selected:text-hot" in task
    assert "hover:bg-hover" in task and "active:bg-sel" in task
    conversation = (ROOT / "shared/conversation-ui/App.tsx").read_text()
    assert "rounded-full" in conversation and "selected:bg-sel" in conversation and "group-selected:text-hot" in conversation
    assert "hover:bg-hover" in conversation and "active:bg-sel" in conversation
    main_source = (ROOT / "mac/Main.swift").read_text()
    assert "NSAppearance(named: .darkAqua)" in main_source
    assert "private let chatInput = PawkoInputBar()" in main_source
    assert "detail.addArrangedSubview(input)" not in main_source
    assert "detailBottomToChat" in main_source
    assert "syncInputFocus" in main_source and "onFirstResponderChange" in main_source
    assert 'field.placeholderString = "发消息给 Pawko"' in shell_source
    for host in ("mac/nsh-host/lib.rs", "mac/nsh-host/tasks.rs", "mac/nsh-host/conversation.rs"):
        assert "Appearance::Dark" in (ROOT / host).read_text(), f"Mac host is not dark-only: {host}"
    docs = (ROOT / "docs/MACOS_SHELL.md").read_text()
    assert "共享页颜色按深色壳硬编码" not in docs
    assert "浅色未接线" in docs and "shared/theme/mac.json" in docs
    assert "暂无成果与运行日志" in docs and "成果与文件 / 运行日志" in docs


def main():
    binary = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("--") else "./build/PawkoMainTest"
    companion = "--companion" in sys.argv
    shots = None
    if "--shots" in sys.argv:
        shots = Path(sys.argv[sys.argv.index("--shots") + 1])
        shots.mkdir(parents=True, exist_ok=True)

    theme = json.loads(Path("shared/theme/mac.json").read_text())["cssVars"]["light"]
    for name, value in {
        "paper": "#202021", "main": "#242426", "side": "#19191bd9", "hot": "#ffae72",
        "accent1": "#ff9b55", "green": "#60d5a0"
    }.items():
        assert theme[name] == value, (name, theme[name])
    assert_product_source()

    driver = Driver(binary)
    try:
        driver.wait(lambda kind, value: kind == "ready")
        if companion:
            driver.send("chat-state", json.dumps({
                "generation": "1", "current": "", "title": "主对话", "history": "合成历史",
                "sessions": [{"id": "", "title": "主对话"}]
            }))
            driver.send("editable", "1")
            driver.send("draft", "")
            time.sleep(0.5)
            ids = window_ids(driver)
            assert ids["B"] == 0 and ids["C"] > 0, ids
            driver.send("test-voice-state")
            assert driver.report() == "off||0|0|"
            driver.send("test-voice-bars")
            assert driver.report() == "off|;off|;off|"
            driver.send("test-mute")
            driver.wait(lambda kind, value: kind == "mute" and value == "mute")
            driver.send("test-voice-state")
            assert driver.report() == "off||0|0|"
            driver.send("test-enable-voice")
            driver.wait(lambda kind, value: kind == "voice" and value == "enable")
            driver.send("test-voice-state")
            assert driver.report() == "off||0|0|"
            print("MAC_COMPANION_TEST_OK C-only entry shares idle shell state without optimistic voice")
            return
        image = "data:image/png;base64," + base64.b64encode(png()).decode()
        cards = [
            ("旅行相册", "选择封面 · 12 张照片", "相册", "album-1", ["确认导出"]),
            ("12 月报销单", "选择保存位置 · 6 张票据", "报销", "receipt-1", ["确认保存"]),
            ("访谈录音转写", "Mac · 18 / 32 分钟", "访谈", "voice-1", ["暂停任务"]),
            ("整理下载文件夹", "Mac · 36 / 52 个文件", "文件", "files-1", ["暂停任务"]),
            ("下载离线地图", "手机 · 68 / 120 MB", "地图", "map-1", ["暂停任务"]),
        ]
        driver.send("begin", "1")
        for title, body, kind, card_id, actions in cards:
            parts = [title, body, kind, card_id] + actions
            driver.send("card", "|".join(base64.b64encode(item.encode()).decode() for item in parts))
        driver.send("end", "1")
        snapshot = {
            "snapshot": {"task_id": "album-1", "owner_id": "local-user", "executing_device": "fixture-device",
                         "term": 1, "revision": 1, "view_id": "view-1", "status": "review", "cover": 1,
                         "count": 12, "confirmed": False, "receipt": None},
            "preview_data_uri": image, "result_label": "仅存本机 · 图片 / 旅行相册"
        }
        driver.send("album", "1,0\t" + json.dumps(snapshot))
        driver.send("chat-state", json.dumps({
            "generation": "1", "current": "", "title": "主对话",
            "history": "12 张旅行照做成相册，只存本机。\n照片选好了。湖边这张适合做封面，想换的话可以直接选。\n转写访谈，离线地图下到手机。\nMac 在转写，手机在下载地图。两件事会分开进行。",
            "sessions": [{"id": "", "title": "主对话"}, {"id": "album-1", "title": "旅行相册"}]
        }))
        driver.send("contextId", "session-1")
        driver.send("editable", "1")
        driver.send("draft", "")
        driver.wait(lambda kind, _: kind == "select")

        driver.send("test-voice-state")
        assert driver.report() == "off||2|5|1"
        driver.send("test-voice-bars")
        assert driver.report() == "off|;off|;off|"
        driver.send("test-avatar-state")
        assert driver.report() == "3|1|0|1"
        driver.send("test-bordered-buttons")
        assert driver.report() == "0"
        driver.send("test-button-style")
        assert driver.report() == "false|29|1|1|1|16|1|1"
        wait_nsh_pages(driver, {"tasks": 1, "album": 1, "fallback": 0})
        time.sleep(0.5)
        driver.send("test-confirm-entries")
        assert driver.report() == "1"
        ids = window_ids(driver)
        assert ids["B"] > 0 and ids["A"] == 0 and ids["C"] == 0
        if shots:
            driver.send("test-show-b")
            time.sleep(0.3)
            capture(ids["B"], shots / "B-main.png")

        driver.send("test-click-status")
        time.sleep(0.5)
        ids = window_ids(driver)
        assert ids["A"] > 0
        if shots:
            capture(ids["A"], shots / "A-menu.png")
        driver.send("test-frame-debug")
        debug = driver.report()
        panel = debug.split("panel=")[1].split("|status=")[0]
        status = debug.split("status=")[1]
        panel_x, panel_y, panel_w, panel_h = map(float, panel.strip("()").split(","))
        status_x, status_y, _, _ = map(float, status.strip("()").split(","))
        assert panel_x <= status_x <= panel_x + panel_w + 30, (panel, status)
        assert panel_y + panel_h <= status_y + 2, (panel, status)

        driver.send("test-menu-payload")
        menu = json.loads(driver.report())
        assert menu["selected"] == 0, menu
        assert [card["group"] for card in menu["cards"]] == ["等你确认", "", "正在做", "", ""], menu
        driver.send("test-selection")
        assert driver.report() == "0|0|0"
        driver.send("test-menu-select", "1")
        click = driver.report()
        assert click == "click:1|posted:1|selected:1|page:0|menu:0", click
        driver.send("test-selection")
        assert driver.report() == "1|0|0"
        driver.send("test-menu-payload")
        menu = json.loads(driver.report())
        assert menu["selected"] == 1, menu
        assert [card["group"] for card in menu["cards"]] == ["等你确认", "", "正在做", "", ""], menu
        driver.send("test-select", "1,0")
        time.sleep(0.2)

        driver.send("test-nav", "2")
        time.sleep(0.3)
        driver.send("test-page-layout")
        layout = driver.report()
        assert layout == "page:2|shelf:0|full:1|empty:暂无成果与运行日志|list:0|tasks:0|detailTasks:0", layout
        wait_nsh_pages(driver, {"tasks": 0, "detail": 0, "chat": 0, "album": 0, "fallback": 0})
        driver.send("test-select", "1,2")
        time.sleep(0.2)
        driver.send("test-selection")
        assert driver.report() == "0|2|2"
        if shots:
            driver.send("test-show-b")
            time.sleep(0.3)
            ids = window_ids(driver)
            capture(ids["B"], shots / "B-tasks.png")

        for page, expected in ((4, "暂无设备"), (5, "暂无自动化规则")):
            driver.send("test-nav", str(page))
            time.sleep(0.2)
            driver.send("test-page-layout")
            layout = driver.report()
            assert layout == f"page:{page}|shelf:0|full:1|empty:{expected}|list:0|tasks:0|detailTasks:0", layout
        driver.send("test-nav", "0")
        wait_nsh_pages(driver, {"tasks": 1, "album": 1, "fallback": 0})
        driver.send("test-page-layout")
        assert driver.report() == "page:0|shelf:1|full:0|empty:|list:1|tasks:1|detailTasks:0"

        driver.send("test-show-c")
        time.sleep(0.5)
        ids = window_ids(driver)
        assert ids["C"] > 0
        if shots:
            capture(ids["C"], shots / "C-companion.png")

        driver.send("test-show-b")
        time.sleep(0.5)
        driver.send("test-confirm-entries")
        assert driver.report() == "1"
        mark = driver.mark()
        driver.send("test-primary-action")
        _, action = driver.wait(lambda kind, _: kind == "nsh-action")
        request, message = action.split("|", 1)
        assert message == "confirm|album-1|1|1|view-1|0", action
        assert not any(kind == "action" for kind, _ in driver.since(mark)), "album export bypassed Rust album.intent"
        driver.send("nsh-reply", f"{request},1")

        driver.send("test-nav", "1")
        wait_nsh_pages(driver, {"tasks": 0, "chat": 1, "album": 0, "fallback": 0})
        driver.send("test-show-b")
        time.sleep(0.5)
        ids = window_ids(driver)
        assert ids["A"] == 0 and ids["B"] > 0, ids
        driver.send("test-page-layout")
        assert driver.report() == "page:1|shelf:0|full:1|empty:|list:0|tasks:0|detailTasks:0"
        driver.send("test-chat-input-layout")
        layout = driver.report()
        fields = dict(part.split(":", 1) for part in layout.split("|"))
        assert fields["visible"] == "1" and fields["placeholder"] == "发消息给 Pawko", layout
        def box(name):
            x, y, w, h = map(float, fields[name].split(","))
            return x, y, x + w, y + h
        row, field, button = box("row"), box("field"), box("button")
        assert row[0] <= field[0] and field[2] <= button[0], layout
        assert row[0] <= button[0] and button[2] <= row[2], layout
        assert row[1] <= button[1] and button[3] <= row[3], layout
        assert abs((button[1] + button[3]) / 2 - (field[1] + field[3]) / 2) <= 1.5, layout
        assert abs((button[1] + button[3]) / 2 - (row[1] + row[3]) / 2) <= 1.5, layout
        assert abs((button[2] - button[0]) - 29) <= 1.5 and abs((button[3] - button[1]) - 29) <= 1.5, layout
        assert abs((row[3] - row[1]) - 45) <= 1.5, layout
        if shots:
            capture(ids["B"], shots / "B-conversation.png")
        driver.send("test-primary-style")
        assert driver.report() == "base:1|hover:1|pressed:1"
        driver.send("test-input-focus")
        focus = driver.report()
        assert focus == "main:0:1:1|companion:0:1:1", focus
        time.sleep(0.2)
        ids = window_ids(driver)
        assert ids["A"] == 0 and ids["B"] > 0 and ids["C"] == 0, ids
        driver.send("test-nav", "0")
        wait_nsh_pages(driver, {"tasks": 1, "album": 1, "fallback": 0})
        driver.send("test-select", "1,0")
        time.sleep(0.2)
        driver.send("test-force-fallback")
        assert driver.report() == "fallback"
        driver.send("test-theme-applied")
        assert driver.report() == "13|20|53|11"

        driver.send("test-hide")
        time.sleep(0.3)
        driver.send("test-voice-state")
        assert driver.report() == "off||2|5|1"
        driver.send("test-visible")
        assert driver.report() == "hidden"

        driver.send("voice", json.dumps({"mode": "listening", "controls": True}))
        driver.send("test-voice-state")
        assert driver.report() == "listening||2|5|1"
        driver.send("test-voice-bars")
        assert driver.report() == "listening|;listening|;listening|"
        driver.send("test-hide-c")
        driver.send("test-voice-state")
        assert driver.report() == "listening||2|5|1"
        driver.send("test-mute")
        driver.wait(lambda kind, value: kind == "mute" and value == "mute")
        driver.send("test-voice-state")
        assert driver.report() == "listening||2|5|1"
        driver.send("voice", json.dumps({"mode": "muted", "controls": True}))
        driver.send("test-voice-state")
        assert driver.report() == "muted||2|5|1"
        driver.send("test-resume")
        driver.wait(lambda kind, value: kind == "mute" and value == "resume")
        driver.send("test-voice-state")
        assert driver.report() == "muted||2|5|1"
        driver.send("voice", json.dumps({"mode": "listening", "controls": True}))
        driver.send("test-voice-state")
        assert driver.report() == "listening||2|5|1"
        driver.send("voice", json.dumps({"mode": "off", "controls": True}))
        driver.send("test-enable-voice")
        driver.wait(lambda kind, value: kind == "voice" and value == "enable")
        driver.send("test-voice-state")
        assert driver.report() == "off||2|5|1"

        driver.send("test-companion-input", "草稿保留")
        driver.wait(lambda kind, value: kind == "draft" and value.endswith("草稿保留"))
        driver.send("test-voice-state")
        assert driver.report() == "off||2|5|1"
    finally:
        driver.close()

    print("MAC_SHELL_TEST_OK A/B/C share tasks and host voice; single Rust export; honest idle state")


if __name__ == "__main__":
    main()
