raise SystemExit("Legacy Java-dependent entry disabled during native migration")
"""Run only against an explicitly selected USB device with our exact development APK."""
import base64
import hashlib
import ipaddress
import os
from pathlib import Path
import re
from select import select
import subprocess as sp
import sys
import tempfile

PRODUCT = "local.pawko.travel"
FIXTURE = "local.pawko.field"
APK = Path("build/android/Pawko.apk")
TOOLS = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk")) / "build-tools/35.0.0"


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def read(*args, data=None, timeout=20):
    # Never echo adb diagnostics, addresses, serials or command arguments.
    result = sp.run(args, input=data, capture_output=True, timeout=timeout)
    require(result.returncode == 0, "检查失败，已停止 · " + Path(args[0]).name)
    return result.stdout


def adb(*args, **kwargs):
    return read("adb", "-t", os.environ["PAWKO_USB_TRANSPORT"], *args, **kwargs)


def installed(package, apk):
    paths = adb("shell", "pm", "path", package).decode().splitlines()
    require(len(paths) == 1 and re.fullmatch(r"package:/data/app/[-_a-zA-Z0-9~=/+.]+/base\.apk", paths[0]),
            "非预期安装来源或分包")
    checksum = adb("shell", "sha256sum", paths[0][8:]).split()[0]
    return checksum.decode() == hashlib.sha256(apk.read_bytes()).hexdigest()


def signer(apk, package):
    require(read(TOOLS / "aapt", "dump", "badging", apk).startswith(("package: name='" + package + "'").encode()),
            "包名不一致")
    report = read(TOOLS / "apksigner", "verify", "--print-certs", apk)
    keys = re.findall(b"certificate SHA-256 digest: ([a-f0-9]{64})", report)
    require(len(keys) == 1, "签名异常")
    return keys[0]


def unlocked():
    result = adb("shell", "dumpsys window policy | grep -m1 '^ *showing=' || true")
    require(result.strip() == b"showing=false", "手机锁屏或无法确认，未启动测试")


def foreground():
    focused = adb("shell", "dumpsys window | grep -m1 'mCurrentFocus=' | grep -Fq 'local.pawko.travel/' && echo yes || true")
    require(focused.strip() == b"yes", "Pawko 不在前台，未启动语音测试")


def preflight(mode):
    ids = [re.search(rb"transport_id:(\d+)", line) for line in read("adb", "devices", "-l").splitlines()
           if b"usb:" in line]
    require(len(ids) == 1 and ids[0] and ids[0][1].decode() == os.getenv("PAWKO_USB_TRANSPORT"),
            "请唯一指定已授权的 USB transport")
    require(adb("get-state").strip() == b"device" and adb("shell", "getprop", "ro.kernel.qemu").strip() != b"1",
            "USB 实机未授权")
    require(not adb("reverse", "--list").strip(), "存在反向端口，未更改任何转发")
    require(installed(PRODUCT, APK), "产品 APK 不一致，禁止覆盖安装")
    require(not adb("shell", "pm", "list", "packages", "-u", FIXTURE).strip(), "已存在现场夹具，禁止覆盖")
    unlocked()
    if mode == "--voice":
        foreground()
    if mode == "--phone":
        print("USB 唯一授权实机 · 产品 APK 匹配 · 反向端口 0 · 手机单机", flush=True)
        return "", ""
    mac = ipaddress.ip_address(read("ipconfig", "getifaddr", "en0").strip().decode())
    address = re.search(rb"inet ([0-9./]+)", adb("shell", "ip -4 addr show wlan0"))
    require(address, "手机 Wi-Fi 未连接")
    phone = ipaddress.ip_interface(address[1].decode())
    require(mac.is_private and not mac.is_loopback and mac in phone.network and mac != phone.ip, "不在同一私网")
    print("USB 唯一授权实机 · 产品 APK 匹配 · 反向端口 0 · Wi-Fi 同网段", flush=True)
    return str(mac), str(phone.ip)


def album(work):
    task, expected = (work / "result").read_text().split()
    require(re.fullmatch("[0-9a-f-]{36}", task), "任务号不匹配")
    document = adb("exec-out", "cat", "/sdcard/Download/Pawko/Pawko-" + task + ".html")
    digest = base64.urlsafe_b64encode(hashlib.sha256(document).digest()).decode().rstrip("=")
    require(digest == expected, "产物与执行端回执不一致")
    images = re.findall(r'<img alt="第 (\d+) 张" src="data:image/png;base64,([^"]+)"', document.decode())
    require([int(n) for n, _ in images] == [2, 1, *range(3, 13)], "封面或顺序错误")
    for n, payload in images:
        require(base64.b64decode(payload, validate=True) == Path("build/resources/travel", n + ".png").read_bytes(),
                "图像内容不一致")
    print("Android 12/12 逐图回读一致，第二张封面", digest)


def instrument(host, code, mode, ok):
    unlocked()
    if mode == "-e voice yes":
        foreground()
    command = ('read -r host; read -r pair; am instrument -w -e host "$host" -e pair "$pair" '
               + mode + " " + FIXTURE + "/verify.FieldTest")
    result = adb("shell", "-T", command, data=host.encode() + b"\n" + code + b"\n", timeout=155).decode()
    for line in result.splitlines():
        if re.fullmatch(r"(\d+ ms |Mac 相册 |FAILED |\d+ Android ).{1,50}", line) or line in (ok, "本任务导出副本 1"):
            print(line, flush=True)
    require(ok in result.splitlines(), "Android 现场用例未完成")


def run(work, host, phone, voice):
    pipe = work / "pair"
    os.mkfifo(pipe, 0o600)
    reader = os.open(pipe, os.O_RDWR | os.O_NONBLOCK)
    # Invitations are short-lived. Pass through pipes, never print them or write a regular file.
    env = dict(os.environ, FIELD_MAC=host, FIELD_PHONE=phone)
    cases = [("-e reject yes", "Android rejection PASS"), ("", "Android physical PASS")]
    if voice:
        cases = [("-e voice yes", "Android voice PASS")]
    peer = sp.Popen([work / "Pawko.app/Contents/MacOS/Pawko", work, "voice" if voice else "lan"],
                    env=env, stderr=sp.DEVNULL)
    try:
        for mode, ok in cases:
            require(select([reader], [], [], 35)[0], "未收到 Mac 邀请")
            code = os.read(reader, 100)
            require(re.fullmatch(rb"[A-Za-z0-9_-]{43}", code), "邀请无效")
            instrument(host, code, mode, ok)
        require(peer.wait(timeout=45) == 0, "Mac 现场用例未完成")
        if not voice:
            album(work)
    finally:
        os.close(reader)
        if peer.poll() is None:
            peer.terminate()
            peer.wait(timeout=6)


def main():
    require(sys.argv[1:] in (["--mac"], ["--live-mac"], ["--phone"], ["--check"], ["--run"], ["--voice"]), "用法 --mac / --live-mac / --phone / --check / --run")
    mode = sys.argv[1]
    if mode == "--voice":
        require(os.environ.get("FIELD_AUDIO"), "请使用 tools/model.py 的 --field 入口")
    if mode not in ("--mac", "--live-mac"):
        host, phone = preflight(mode)
    if mode == "--check":
        return
    with tempfile.TemporaryDirectory(dir=Path("build").resolve(), prefix="field.") as temp:
        work = Path(temp)
        if mode == "--voice":
            (work / "assets").mkdir()
            for name in ("0.raw", "1.raw", "2.raw"):
                (work / "assets" / name).write_bytes((Path(os.environ["FIELD_AUDIO"]) / name).read_bytes())
        sp.run(["sh", "tools/test-clients.sh", "phone" if mode == "--phone" else "field", work], check=True)
        if mode in ("--mac", "--live-mac"):
            sp.run([work / "Pawko.app/Contents/MacOS/Pawko", work, "local" if mode == "--mac" else "live"], check=True)
            return
        test = work / "test.apk"
        require(signer(APK, PRODUCT) == signer(test, FIXTURE), "签名不一致")
        require(preflight(mode) == (host, phone), "网络已变更")
        require(b"Success" in adb("install", "-R", "-t", "--no-incremental", test, timeout=55), "夹具安装未成功")
        try:
            require(installed(FIXTURE, test), "夹具校验失败")
            if mode == "--phone":
                instrument(host, b"", "-e local yes", "Android standalone PASS")
            else:
                run(work, host, phone, mode == "--voice")
        finally:
            if installed(FIXTURE, test):
                require(b"Success" in adb("uninstall", FIXTURE), "本次夹具未清理")


if __name__ == "__main__":
    os.umask(0o077)
    try:
        main()
    except (OSError, ValueError, sp.SubprocessError):
        sys.exit("现场运行异常，已停止。请检查构建、授权及本轮夹具状态")
