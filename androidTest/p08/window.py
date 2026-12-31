"""System taps on the NSH probe. The only test bridge is a disposable run-as mailbox."""

import base64
import fcntl
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
from pathlib import Path

from review_window import show
from transport import exchange

serial, app, remote, binary, mode = sys.argv[1:]
real = os.environ.get("PAWKO_REAL_DEVICE")
if mode not in (
    "window",
    "window-handoff",
    "window-pair",
    "window-interrupt",
    "window-receipts",
    "window-receipts-pair",
    "window-reject",
    "window-withheld",
    "window-close",
    "window-positive",
    "window-local-deny",
    "window-writer",
    "window-scope",
):
    raise RuntimeError("isolated window mode required")
scoped = mode == "window-scope"
if (scoped or mode == "window-writer") and real is not None:
    raise RuntimeError("AVD-only fixture")
if real is not None:
    allowed = (real, real + "._adb-tls-connect._tcp")
    if (
        sys.flags.optimize
        or real != "adb-a8012cb-mG27u7"
        or serial not in allowed
        or app != "com.example.pawkop08window"
    ):
        raise RuntimeError("pinned physical device and isolated package required")
else:
    if (
        sys.flags.optimize
        or serial != "emulator-5598"
        or app != "com.example.pawkop08window"
    ):
        raise RuntimeError("isolated test and assertions required")
SCREEN = (1080, 2400) if real is not None else (1080, 1920)
if not re.fullmatch("/data/local/tmp/pawko-p08-ui-[A-Za-z0-9]{8}", remote):
    raise RuntimeError("invalid private UI scratch directory")
golden = re.search(
    r'const EXPECTED: &str = "([a-zA-Z0-9_-]{43})"',
    Path(os.environ["P08_PINNED_SOURCE"]).read_text(),
)[1]
adb = ["adb", "-s", serial]


def device(*args, data=None):
    return (
        subprocess.check_output([*adb, *args], input=data, timeout=15).decode().strip()
    )


def private(*args, data=None):
    return device("shell", "-T", "run-as", app, *args, data=data)


def keyguard_clear():
    raw = subprocess.check_output(
        [*adb, "shell", "dumpsys", "window", "policy"], timeout=15
    ).decode()
    return "showing=false" in raw and "screenState=SCREEN_STATE_ON" in raw


def ready():
    for _ in range(75):
        if device("shell", "pidof", app) == pid:
            top = any(
                "topResumedActivity=" in line and app + "/" in line
                for line in device("shell", "dumpsys", "activity", "activities").splitlines()
            )
            if top and keyguard_clear():
                return True
        time.sleep(0.2)
    return False


def screen(*required, absent=()):
    for _ in range(6):
        assert ready()
        device("shell", "uiautomator", "dump", remote + "/ui.xml")
        xml = ET.fromstring(device("shell", "cat", remote + "/ui.xml"))
        packages = {
            node.get("package") for node in xml.iter("node") if node.get("package")
        }
        assert packages == {app}, "unexpected UI packages"
        labels = {
            node.get("text"): node.get("bounds")
            for node in xml.iter("node")
            if node.get("package") == app and node.get("text")
        }
        if all(t in labels for t in required) and not set(labels).intersection(absent):
            return labels
        time.sleep(0.2)
    raise RuntimeError(
        f"isolated UI mismatch: required={len(required)} observed={len(labels)}"
    )


def locate(label, *expected, absent=()):
    root = screen(label, *expected, absent=absent)
    x, y, right, bottom = map(int, re.findall(r"\d+", root[label]))
    assert 0 <= x < right <= SCREEN[0] and 0 <= y < bottom <= SCREEN[1]
    return (x + right) // 2, (y + bottom) // 2


def press(label, point):
    x, y = point
    assert ready()
    device("shell", "input", "tap", str(x), str(y))
    print("tap", label, "x", x, "y", y, flush=True)


def tap(label, *expected, absent=()):
    press(label, locate(label, *expected, absent=absent))


def read(step):
    for _ in range(60):
        if step in private("ls", folder).splitlines():
            line = private("cat", folder + "/" + step)
            assert len(line.encode()) <= 4096
            return json.loads(line)
        time.sleep(0.1)
    raise RuntimeError("missing private response " + step)


def reply(step, result):
    line = json.dumps(result, separators=(",", ":")).encode()
    assert len(line) <= 4096
    tmp = folder + "/response.tmp"
    assert private("tee", tmp, data=line).encode() == line
    private("mv", tmp, folder + "/" + step + ".reply")


def start_app():
    if not keyguard_clear():
        raise RuntimeError("keyguard showing before test activity start")
    return device(
        "shell", "am", "start", "-W", "-n", app + "/com.longbridge.nsh.AppActivity"
    )


def run(case, root, other=None):
    global pid, folder
    device("shell", "am", "force-stop", app)
    private("mkdir", "-p", "files")
    previous = set(private("ls", "files").splitlines())
    start_app()
    pid = device("shell", "pidof", app)
    assert pid.isdigit()
    print("CASE", case, flush=True)
    tap("查看执行位置")
    details = "画册 · fixture-mac · 仅在 Mac 执行"
    scope = "仅发送 red.png 和 blue.png，第 2 张为封面"
    choices = ("拒绝传送", "允许一次并模拟撤权", "允许仅发送这两张")
    locations = ("拒绝在 Mac 执行", "仅同意在 Mac 执行")
    if scoped:
        screen(details, scope, *locations, absent=(*choices, "仅核对结果"))
    else:
        screen(details, scope, *choices, absent=("仅核对结果",))
    # Inspect only this debuggable installation. No memory addresses are logged.
    if case in ("deny", "writer"):
        maps = private("cat", f"/proc/{pid}/maps")
        assert "/libart.so" in maps and "/libnsh.so" in maps
        print("P08_PROCESS foreground=1 android_art=1 libnsh_loaded=1")
    (install,) = [
        name
        for name in set(private("ls", "files").splitlines()) - previous
        if re.fullmatch("[0-9a-f]{32}", name)
    ]
    folder = "files/" + install
    home = folder + "/pawko-p08-phone-" + install
    vault = root / ("pawko-p08-mac-" + install)
    assert private("stat", "-c", "%a", folder) == "700"
    assert private("stat", "-c", "%u", folder) == private("id", "-u")
    assert not vault.exists() and not private("ls", home)
    assert not {"submitted", "pending", "blocked"}.intersection(
        private("ls", folder).splitlines()
    )
    print(
        "P08_UI foreground=1 keyguard_clear=1 mailbox=700 install_hash="
        + hashlib.sha256(install.encode()).hexdigest()[:16],
        flush=True,
    )
    print("NSH", details, scope, "local_exporter=absent uid=app", flush=True)
    if scoped:
        def no_transfer():
            assert not vault.exists() and "dispatch" not in private("ls", home).splitlines()
            assert not {"submitted", "pending", "agent", "recovery", "scheduler"}.intersection(
                private("ls", folder).splitlines()
            )

        def reopen_blocked():
            global pid
            old = pid
            device("shell", "am", "force-stop", app)
            assert private("cat", "files/pending-install") == install
            start_app()
            pid = device("shell", "pidof", app)
            assert pid.isdigit() and pid != old
            tap("查看执行位置")
            screen(details, "已重开，原任务已停止，未发送素材", absent=(*choices, *locations, "仅核对结果"))
            assert private("cat", "files/pending-install") == install
            no_transfer()
            print("P08_STOP new_pid=1 same_install=1 dispatch=0 frames=0 receiver=0 exports=0")

        if case == "decline":
            tap(locations[0], details, scope, absent=choices)
            screen("已拒绝 Mac 执行，未发送素材", absent=(*locations, *choices))
            assert not private("ls", home)
            no_transfer()
            print("P08_LOCATION denied source=absent material=0 control=0 submissions=0")
            reopen_blocked()
            return
        tap(locations[1], details, scope, absent=choices)
        scope = "仅发送 red.png 和 blue.png 到 fixture-mac，第 2 张为封面"
        screen(details, scope, *choices, absent=(*locations, "仅核对结果"))
        no_transfer()
        assert not private("ls", home)
        print("P08_LOCATION allowed file_grants=0 source=absent material=0 control=0 submissions=0", scope)
        choices = (*choices, *locations)
    if case in ("deny", "revoked"):
        tap("拒绝传送" if case == "deny" else "允许一次并模拟撤权", details, scope)
        screen(
            "已拒绝，未发送素材" if case == "deny" else "授权已撤销，未发送素材",
            absent=(*choices, "仅核对结果"),
        )
        assert read("blocked") == {
            "status": "denied",
            "payload_bytes": 0,
            "submissions": 0,
        }
        assert not {"submitted", "pending"}.intersection(
            private("ls", folder).splitlines()
        )
        assert "dispatch" not in private("ls", home).splitlines()
        assert not private("find", home, "-name", "out_\\*") and not vault.exists()
        if case == "deny":
            print("NSH 已拒绝，未发送素材")
        if scoped:
            reopen_blocked()
        print("denied bytes=0 submissions=0 dispatch=absent receiver_calls=0 exports=0")
        return

    env = {"TMPDIR": str(root), "PATH": "/usr/bin:/bin"}
    writer = mode == "window-writer"
    if writer:
        host_root = root / "host"
        host_root.mkdir(mode=0o700)
        assert host_root.stat().st_mode & 0o777 == 0o700
        env.update(
            {
                "P034_HOST_ROOT": str(host_root),
                "P034_HOST_INSTALL": install,
                "P034_HOST_AUTH_CURRENT": "1",
                "P034_HOST_REVOCATION_EPOCH": "1",
            }
        )

    def mac(action, expect=0, *, authority=None, **fields):
        logs = []
        result = exchange(
            [binary, "mac", install],
            {"action": action, **fields},
            env=env if authority is None else authority,
            expect=expect,
            diagnostic=logs.append,
        )
        if writer:
            assert "P034 exports " not in logs[0]
        return result, logs[0]

    def stats(state, count):
        observed, _ = mac("stats")
        assert observed["write_calls"] == 0
        assert observed["state"] == state and observed["task"] == offer["task"]
        assert observed["exports"] == count and observed["cover"] == 2
        assert observed["confirmed"] == bool(count) and observed["preview"] == golden
        assert len(list(vault.glob("out_*"))) == count
        print(
            "mac",
            state,
            observed["agent"],
            observed["scheduler"],
            "checkpoints",
            observed["checkpoints"],
            "exports",
            count,
            flush=True,
        )
        return observed

    tap("允许仅发送这两张", details, scope)
    submitted = read("submitted")
    assert submitted["status"] == "submitted" and submitted["submissions"] == 1
    assert (
        submitted["payload_bytes"] == 138 and submitted["frame"]["install"] == install
    )
    bundle = base64.b64decode(submitted["frame"]["wire"], validate=True)
    assert len(bundle) == submitted["wire_bytes"] == 605
    offer = json.loads(bundle)
    assert (
        offer["package"] == "画册"
        and offer["interface"] == 1
        and offer["package_version"] == "1.0.0"
    )
    assert offer["executor"] == "fixture-mac" and offer["cover"] == 2
    assert [p[0] for p in offer["photos"]] == ["red.png", "blue.png"]
    assert (
        sum(len(p[1]) for p in offer["photos"]) == 138 and b"excluded.png" not in bundle
    )
    for name, data in offer["photos"]:
        assert (
            private("sha256sum", home + "/source/" + name).split()[0]
            == hashlib.sha256(bytes(data)).hexdigest()
        )
    review, _ = mac("receive", frame=submitted["frame"])
    assert review["status"] == "review" and review["write_calls"] == 0
    assert all(
        review[k] == offer[k] for k in ("task", "operation", "executor", "cover")
    )
    prior = stats("ready", 0)
    print(
        "P08_FRAME phone_mac_install_match=1 preview=" + golden,
        flush=True,
    )
    # Never send a Mac approval credential back to Android.
    reply(
        "submitted",
        {**{k: v for k, v in review.items() if k != "review"}, "snapshot": prior},
    )
    initial_summary = "原序优先 · " + prior["draft"] + " · 进度 2/2 · 封面第 2 张"
    waiting = "已提交两张，等待 Mac 独立确认"
    agent_button = "切换到日期优先"
    scheduler_button = "回执未到，切换为优先级调度"
    verify = "仅核对结果"
    recovery_button = "回执未到，切换为日期优先"
    if writer:
        screen(waiting, verify, recovery_button, details, initial_summary, absent=(*choices, agent_button))
    else:
        screen(waiting, verify, agent_button, details, initial_summary, absent=choices)
    print(
        "NSH original-first progress=2 draft_visible=1 review submissions=1 files=2 bytes=138 wire=605 cover=2"
    )
    assert stats("ready", 0) == prior

    def restart():
        global pid
        prior_pid = pid
        device("shell", "am", "force-stop", app)
        assert not subprocess.check_output(
            [*adb, "shell", "-T", f"if pidof {app} >/dev/null; then exit 1; fi"],
            timeout=10,
        )
        assert private("cat", "files/pending-install") == install
        start_app()
        pid = device("shell", "pidof", app)
        assert pid.isdigit() and pid != prior_pid
        tap("查看执行位置")
        assert private("cat", "files/pending-install") == install
        assert "source.offline" in private("ls", home).splitlines()
        assert "source" not in private("ls", home).splitlines()
        assert not {"submitted", "pending", "agent", "recovery", "scheduler"}.intersection(
            private("ls", folder).splitlines()
        )
        print("NSH restart new_pid=1 same_private_vault=1 sources_offline=1")
        return "已重开，仅查询原任务"

    def pending_frame():
        pending = read("pending")
        assert pending["frame"]["install"] == install
        assert (
            pending["status"] == "pending"
            and pending["payload_bytes"] == pending["submissions"] == 0
        )
        query = base64.b64decode(pending["frame"]["wire"], validate=True)
        assert pending["query_bytes"] == len(query) == 109
        assert json.loads(query) == {
            "query": offer["operation"],
            "task": offer["task"],
            "executor": offer["executor"],
        }
        return pending["frame"]

    def query_mac():
        return mac("query", frame=pending_frame())

    def change(kind, button, *visible, point=None):
        if point is None:
            tap(button, *visible, absent=choices)
        else:
            press(button, point)
        message = read(kind)
        assert (
            message["status"] == "request"
            and message["submissions"] == message["payload_bytes"] == 0
        )
        frame = message["frame"]
        assert frame["install"] == install
        decoded = json.loads(base64.b64decode(frame["wire"], validate=True))
        assert decoded == {
            "change": kind,
            **{k: offer[k] for k in ("task", "operation", "executor")},
        }
        return frame

    negative = case in (
        "mac-reject",
        "mac-withheld",
        "mac-close",
    ) and not mode.startswith("window-receipts")
    decisions = scoped or mode in ("window-receipts", "window-receipts-pair")
    paired = (
        scoped
        or mode in (
            "window-pair",
            "window-receipts-pair",
            "window-interrupt",
            "window-writer",
        )
        or negative
    )
    handoff = (
        case == "handoff"
        or case == "interrupt"
        or negative
        or (decisions and case in ("switch", "stale"))
    )

    def window(action, ticket, snapshot, code, events, on_ready=None):
        if not paired:
            if action == "close":
                print("mac process no_decision=1 control_only=1")
                return None
            return mac(action, expect=code, review=ticket)[0]

        def ready():
            assert stats("ready", 0) == snapshot
            if on_ready:
                on_ready()

        return show(
            os.environ["P08_REVIEW_WINDOW"],
            install,
            env,
            action,
            submitted["frame"],
            ticket,
            code,
            events,
            ready=ready,
        )

    if writer:
        host_file = host_root / f"pawko-p08-host-current-{install}"
        anchor_file = host_root / f"pawko-p08-anchor-fixture-mac-{install}"
        dispatch_hash = private("sha256sum", home + "/dispatch").split()[0]

        def host_record(epoch):
            directory = vault.stat()
            return {
                "binding": {
                    "handoff_id": f"{directory.st_dev:032x}{directory.st_ino:032x}",
                    "material_scope": prior["received_scope"],
                    "material_digest": prior["preview"],
                    "revocation_epoch": epoch,
                },
                "session_id": install,
                "grant_id": offer["operation"],
                "grant_source": "fixture-host-simulated",
                "grant_generation": epoch,
                "expires_at": 20,
                "now": 10,
                "user": "fixture-user",
                "device": offer["executor"],
                "task": prior["task"],
                "resource": prior["resource"],
                "page": "album",
                "action": "export.reconcile",
            }

        def write_host_record(document):
            temporary = host_root / ("current-" + os.urandom(8).hex())
            descriptor = os.open(
                temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600
            )
            with os.fdopen(descriptor, "w", encoding="utf-8") as stream:
                json.dump(document, stream, separators=(",", ":"))
                stream.flush()
                os.fsync(stream.fileno())
            # Serialize fixture issuance with the same installation lock as the pinned host.
            with (host_root / f"pawko-p08-writer-lock-{install}").open("a+b") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX)
                os.replace(temporary, host_file)
            directory = os.open(host_root, os.O_RDONLY)
            try:
                os.fsync(directory)
            finally:
                os.close(directory)

        write_host_record(host_record(1))
        assert host_file.stat().st_mode & 0o777 == 0o600

    def decision_round(snapshot, ticket, label):
        pending_label = "Mac 导出结果待核实"
        retry = "未取得可验证回执，仅可再次查询"
        refused = "已核实 Mac 拒绝导出，已发送两张"
        restored = "重开已核实拒绝，未再传送素材"
        hidden = (*choices, "已拒绝，未发送素材", "已核实唯一结果，封面为第 2 张")
        rev = snapshot["revision"]
        assert rev == (4 if case == "switch" else 2)
        private("mv", home + "/source", home + "/source.offline")
        sealed = private("sha256sum", home + "/dispatch")
        print(f"P08_RECEIVER revision={rev} sources_offline=1")
        if case == "mac-close":
            window("close", ticket, snapshot, 2, ["READY", "REFUSED"])
            local, _ = mac("receive", frame=submitted["frame"])
            assert local["status"] == "review" and local["review"] == ticket
            print("P08_CLOSED press=0 decision=absent active=1")
        else:
            decision = window(
                "reject",
                ticket,
                snapshot,
                0,
                ["READY", "PRESS reject", "RESULT write_calls=0"],
            )
            assert decision == {"status": "denied", "write_calls": 0}
            assert mac("approve", review=ticket)[0] == decision
            print("P08_DENIED local_only=1 subsequent_approval=blocked exports=0")
        assert stats("ready", 0) == snapshot

        def ask(label, status):
            tap(verify, label, pending_label, absent=(*hidden, refused))
            response, log = query_mac()
            assert response["status"] == status and response["write_calls"] == 0
            assert "P034 exports " not in log and stats("ready", 0) == snapshot
            print(
                "P08_PROBE",
                status,
                "bytes=109 payload_bytes=0 submissions=0 write_calls=0",
            )
            if status == "rejected":
                assert set(response) == {"status", "frame", "write_calls"}
                receipt = response["frame"]
                assert set(receipt) == {
                    "install",
                    "task",
                    "operation",
                    "executor",
                    "preview_digest",
                    "revision",
                    "proof",
                    "decision",
                }
                assert receipt["revision"] == rev and receipt["install"] == install
                assert all(
                    receipt[k] == offer[k] for k in ("task", "operation", "executor")
                )
                assert (
                    receipt["decision"] == "rejected"
                    and receipt["preview_digest"] == golden
                )
            else:
                assert response == {"status": "unknown", "write_calls": 0}
            return response

        def pending(answer, name, code=False):
            reply("pending", answer)
            hint = "核验未通过（2），仅可再次查询" if code else retry
            screen(
                hint,
                pending_label,
                verify,
                absent=(*hidden, refused, agent_button, scheduler_button),
            )
            assert private("sha256sum", home + "/dispatch") == sealed
            assert stats("ready", 0) == snapshot
            print(
                "P08_PENDING",
                name,
                "unchanged=1 extra_material=0 exports=0",
                "phone_exit=2" if code else "no_confirmation=1",
                flush=True,
            )
            return hint

        if case == "mac-close":
            pending(ask(label, "unknown"), "close")
            pending(ask(restart(), "unknown"), "close_after_restart")
            return
        if case == "stale":
            change_request = change("agent", agent_button, waiting)
            denied, _ = mac("switch-agent", review=ticket, frame=change_request)
            assert denied == decision
            reply("agent", denied)
            pending(
                ask("变更未核实，仅可再次查询", "rejected"), "obsolete_revision", True
            )
            pending(ask(restart(), "rejected"), "obsolete_after_restart", True)
            return
        if case == "switch":
            # The changed page offers scheduling. Recovery belongs to the original dispatch.
            label = restart()
        if case == "mac-withheld-v2":
            tap(verify, label, pending_label, absent=choices)
            lost, _ = query_mac()
            assert lost["status"] == "rejected" and lost["write_calls"] == 0
            assert set(lost) == {"status", "frame", "write_calls"}
            assert stats("ready", 0) == snapshot
            # Simulate loss inside our private relay. No response reaches the original PID.
            device("shell", "am", "force-stop", app)
            private("rm", folder + "/pending")
            label = restart()
            print(
                "P08_LOST after_decision=1 restart=1 query_bytes=109 extra_material=0 submissions=0"
            )
            tap(verify, label, pending_label, absent=choices)
            pending_frame()
            label = pending(decision, "bare_denied")
            assert other["install"] != install
            label = pending(
                ask(label, "rejected") | {"frame": other}, "wrong_install", True
            )
            answer = ask(label, "rejected")
            broken = dict(answer["frame"])
            broken["proof"] = broken["proof"][:-4]
            label = pending(dict(answer, frame=broken), "incomplete", True)
        answer = ask(label, "rejected")
        reply("pending", answer)
        screen(
            refused,
            absent=(*hidden, pending_label, verify, agent_button, scheduler_button),
        )
        assert private("sha256sum", home + "/dispatch") != sealed
        assert stats("ready", 0) == snapshot
        print(
            "NSH",
            refused,
            "duplicate_checked=1 submissions=0 payload_bytes=0 exports=0",
        )
        tap(verify, restart(), pending_label, absent=hidden)
        screen(
            restored,
            absent=(*hidden, pending_label, verify, agent_button, scheduler_button),
        )
        assert not {"submitted", "pending", "agent", "recovery", "scheduler"}.intersection(
            private("ls", folder).splitlines()
        )
        assert stats("ready", 0) == snapshot
        print(
            "NSH",
            restored,
            "recover=rejected send=rejected submissions=0 payload_bytes=0",
        )
        return answer["frame"]

    if decisions and case in ("direct", "mac-withheld-v2", "mac-close", "stale"):
        return decision_round(prior, review["review"], waiting)

    if handoff:

        def mac_review(ticket, snapshot):
            local, _ = mac("receive", frame=submitted["frame"])
            assert local["status"] == "review" and local["review"] == ticket
            assert local["write_calls"] == 0 and stats("ready", 0) == snapshot
            print("mac local_receive same_ticket=1 unchanged=1 write_calls=0")

        assert prior["checkpoints"] == 1 and prior["revision"] == 2
        mac_review(review["review"], prior)
        assert (
            prior["agent"] == "original-first" and prior["scheduler"] == "round-robin"
        )
        assert prior["draft"] and prior["progress"] == 2 and prior["received_scope"]
        old = review["review"]
        if case == "interrupt":
            pending_label = "Mac 导出结果待核实"
            retry = "未取得可验证回执，仅可再次查询"
            hidden = (
                *choices,
                agent_button,
                scheduler_button,
                "已拒绝，未发送素材",
                "已核实唯一结果，封面为第 2 张",
            )

            def interrupted_ready():
                assert stats("ready", 0) == prior

            show(
                os.environ["P08_REVIEW_WINDOW"],
                install,
                env,
                "manual",
                submitted["frame"],
                old,
                -9,
                ["READY"],
                ready=interrupted_ready,
                interrupt=True,
            )
            assert stats("ready", 0) == prior
            assert not list(vault.glob("out_*"))
            print(
                "P08_PAIR_MAC_WINDOW_INTERRUPTED press=0 decision=absent exports=0",
                flush=True,
            )
            private("mv", home + "/source", home + "/source.offline")
            sealed = private("sha256sum", home + "/dispatch")
            tap(verify, waiting, initial_summary, details, absent=choices)
            pending_frame()
            unknown, log = query_mac()
            assert unknown == {"status": "unknown", "write_calls": 0}
            assert "P034 exports " not in log
            reply("pending", unknown)
            screen(retry, pending_label, verify, details, absent=hidden)
            assert private("sha256sum", home + "/dispatch") == sealed
            assert stats("ready", 0) == prior and not list(vault.glob("out_*"))
            print(
                "P08_PAIR_INTERRUPT_QUERY unknown write_calls=0 dispatch_unchanged=1 exports=0",
                flush=True,
            )
            reopened = restart()
            screen(reopened, pending_label, verify, details, absent=hidden)
            tap(verify, reopened, pending_label, details, absent=hidden)
            pending_frame()
            unknown, log = query_mac()
            assert unknown == {"status": "unknown", "write_calls": 0}
            assert "P034 exports " not in log
            reply("pending", unknown)
            screen(retry, pending_label, verify, details, absent=hidden)
            assert private("sha256sum", home + "/dispatch") == sealed
            assert stats("ready", 0) == prior and not list(vault.glob("out_*"))
            print(
                "P08_PAIR_PHONE_RESTART_INTERRUPT query=109 submissions=0 exports=0",
                flush=True,
            )
            window(
                "approve-loss",
                old,
                prior,
                73,
                ["READY", "PRESS approve", "RESULT write_calls=1 receipt=lost"],
            )
            written = stats("submitted", 1)
            assert (
                written["exports"] == 1
                and written["checkpoints"] > prior["checkpoints"]
            )
            assert written["confirmed"] and written["revision"] > prior["revision"]
            (only,) = vault.glob("out_*")

            def export_state():
                return (
                    only.stat().st_ino,
                    only.stat().st_mtime_ns,
                    hashlib.sha256(only.read_bytes()).digest(),
                )

            before = export_state()
            assert before[0] > 0 and only.stat().st_nlink == 1
            print(
                "P08_PAIR_INTERRUPT_RECOVER_WINDOW write_calls=1 receipt=lost exports=1",
                flush=True,
            )
            tap(verify, retry, pending_label, details, absent=hidden)
            answer, log = query_mac()
            assert answer["status"] == "verified" and answer["cover"] == 2
            assert answer["write_calls"] == 0
            assert (
                answer["frame"]["digest"] == golden
                and answer["frame"]["install"] == install
            )
            assert all(
                answer["frame"][k] == offer[k]
                for k in ("executor", "task", "operation")
            )
            assert (
                "reconcile_reads=1 delivery_reads=1 write_calls=0 cover=2" in log
                and f"P08 verified={golden}" in log
            )
            assert "P034 exports " not in log
            assert len(list(vault.glob("out_*"))) == 1 and export_state() == before
            reply("pending", answer)
            screen(
                "已核实唯一结果，封面为第 2 张",
                details,
                absent=(*choices, "仅核对结果"),
            )
            verified = stats("verified", 1)
            assert not {"pending", "submitted"}.intersection(
                private("ls", folder).splitlines()
            )
            assert export_state() == before
            print(
                "P08_PAIR_INTERRUPT_OK mac_window_killed=1 android_restart=1 "
                "recovery_probes=2 submissions=1 exports=1 cover=2 same_export=1",
                flush=True,
            )
            return
        if paired:
            window("inspect", old, prior, 0, ["READY", "RESULT write_calls=0"])
            assert stats("ready", 0) == prior
            if negative:
                if case == "mac-close":
                    window("close", old, prior, 2, ["READY", "REFUSED"])
                    mac_review(old, prior)
                    window("inspect", old, prior, 0, ["READY", "RESULT write_calls=0"])
                    print("mac closed press=0 decision=absent review_still_valid=1")
                else:
                    decision = window(
                        "reject",
                        old,
                        prior,
                        0,
                        ["READY", "PRESS reject", "RESULT write_calls=0"],
                    )
                    assert decision == {"status": "denied", "write_calls": 0}
                    assert stats("ready", 0) == prior
                    window("approve", old, prior, 2, ["REFUSED"])
                    assert mac("approve", review=old)[0] == decision
                    print("P08_MAC_WINDOW_DENIED durable=1 submissions=1 exports=0")
                assert stats("ready", 0) == prior
                pending_label = "Mac 导出结果待核实"
                retry = "未取得可验证回执，仅可再次查询"
                hidden = (
                    *choices,
                    agent_button,
                    scheduler_button,
                    "已拒绝，未发送素材",
                    "已核实唯一结果，封面为第 2 张",
                )
                screen(waiting, initial_summary, pending_label, verify, absent=choices)
                print("NSH", waiting, pending_label, "before_query=1")
                private("mv", home + "/source", home + "/source.offline")
                dispatch = private("sha256sum", home + "/dispatch")

                def check_pending():
                    screen(pending_label, retry, verify, details, absent=hidden)
                    assert private("sha256sum", home + "/dispatch") == dispatch
                    assert not {
                        "submitted",
                        "pending",
                        "agent",
                        "scheduler",
                    }.intersection(private("ls", folder).splitlines())
                    assert stats("ready", 0) == prior
                    print("NSH", pending_label, retry, "dispatch_unchanged=1 exports=0")

                if case == "mac-reject":
                    # Negative control: the actual Mac stdout has no task-bound frame.
                    # Deliver it over the test mailbox only; it cannot settle the task.
                    tap(verify, waiting, pending_label, absent=choices)
                    pending_frame()
                    reply("pending", decision)
                    check_pending()
                    print(
                        "relay online unbound_decision=delivered query_forwarded=0 extra_material=0"
                    )
                else:
                    print(
                        "relay decision="
                        + ("withheld" if case == "mac-withheld" else "absent")
                    )

                def check_query(label, phase):
                    tap(verify, label, pending_label, details, absent=hidden)
                    answer, log = query_mac()
                    assert answer == {"status": "unknown", "write_calls": 0}
                    assert "P034 exports " not in log
                    reply("pending", answer)
                    check_pending()
                    print(
                        f"{phase} query=1 bytes=109 extra_material=0 submissions=0 mac=unknown write_calls=0"
                    )

                if case == "mac-reject":
                    check_query(retry, "online")
                restored = restart()
                screen(restored, verify, pending_label, details, absent=hidden)
                print("NSH", restored, pending_label)
                check_query(restored, "reopen")
                check_query(retry, "repeat")
                assert not private("find", home, "-name", r"out_\*")
                print("P08_UNCONFIRMED_OK", case, "phone_submissions=1 mac_exports=0")
                return
        agent_ui = (agent_button, waiting, details, initial_summary)
        bound = (
            "task",
            "cover",
            "progress",
            "resource",
            "draft",
            "received_scope",
            "preview",
        )
        gated = mode == "window-pair"
        point = locate(*agent_ui, absent=choices) if paired and not gated else None
        agent = after = None
        original_details = details

        def replace_agent():
            nonlocal agent, review, after
            agent = change("agent", *agent_ui, point=point)
            review, _ = mac("switch-agent", review=old, frame=agent)
            assert review["status"] == "review" and review["review"] != old
            assert review["old_token"] == "stale" and review["extra_permissions"] is False
            assert review["agent"] == "date-first" and review["interview"] == 2
            assert review["before"] != review["after"] and prior["draft"] in review["after"]
            assert all(
                review[k] == prior[k] for k in (*bound, "scheduler", "state", "confirmed")
            )
            after = stats("ready", 0)
            assert all(review[k] == after[k] for k in after if k != "status")
            assert after["checkpoints"] == 3 and after["revision"] == 4
            if gated:
                observe_switch()

        def observe_switch():
            nonlocal details, waiting
            mac_review(review["review"], after)
            reply("agent", {k: v for k, v in review.items() if k != "review"})
            details = "日期优先 · " + prior["draft"] + " · 进度 2/2 · 封面第 2 张"
            waiting = "等待 Mac 重新确认，旧凭据已失效"
            screen(
                details,
                waiting,
                scheduler_button,
                original_details,
                absent=(*choices, verify, agent_button),
            )
            print(
                "NSH date-first draft_same=1 progress=2 cover=2 scope_same=1 preview_same=1 extra_permissions=0"
            )
            print(
                "P08_SWITCH_UI foreground=1 revision=4 old_token=stale exports=0",
                flush=True,
            )

        if paired:
            if not __debug__:
                raise RuntimeError("Review release requires assertions")
            # Release the mounted old control only after checking the new review.
            window(
                "approve-gated" if gated else "approve",
                old,
                prior,
                2,
                ["READY", "PRESS approve", "REFUSED"],
                replace_agent,
            )
            assert stats("ready", 0) == after
        else:
            replace_agent()
        if not gated:
            observe_switch()
        if paired:
            window("approve", old, after, 2, ["REFUSED"])
            window(
                "inspect", review["review"], after, 0, ["READY", "RESULT write_calls=0"]
            )
            assert stats("ready", 0) == after
        mac("approve", expect=2, review=old)
        assert stats("ready", 0) == after
        print("mac expired_approval exit=2 stdout=empty state_unchanged=1 exports=0")
        if case == "switch":
            window("reject", old, after, 2, ["REFUSED"])
            assert stats("ready", 0) == after
            return decision_round(after, review["review"], waiting)
        record, _ = mac("interview")
        assert record["segments"] == ["a1", "b1", "a2"] and not record["duplicate"]
        assert mac("interview")[0]["duplicate"]
        print("mac interview segments=a1,b1,a2 duplicate_ignored=1")
        screen(
            details,
            waiting,
            scheduler_button,
            original_details,
            absent=(*choices, verify, agent_button),
        )
    if paired:
        window(
            "approve-loss",
            review["review"],
            after if handoff else prior,
            73,
            ["READY", "PRESS approve", "RESULT write_calls=1 receipt=lost"],
        )
    else:
        _, log = mac("approve-loss", expect=73, review=review["review"])
        assert log.count("write_calls=1 receipt=lost") == 1
        assert log.count("P034 exports ") == 1 and log.count("P08 mac_pid=") == 1
        print(
            "mac explicit approve-loss exit=73 stdout=empty write_calls=1 approval=local_test_process"
        )
    written = stats("submitted", 1)
    if paired:
        baseline = after if handoff else prior
        assert (
            written["exports"] == 1 and written["checkpoints"] > baseline["checkpoints"]
        )
        assert written["confirmed"] and written["revision"] > baseline["revision"]
        print("P08_WINDOW_PAIR_AFTER_LOSS private_transfer=1 stdout=empty exports=1")
    (only,) = vault.glob("out_*")

    def original():
        return (
            only.stat().st_ino,
            only.stat().st_mtime_ns,
            hashlib.sha256(only.read_bytes()).digest(),
        )

    before = original()
    assert before[0] > 0 and only.stat().st_nlink == 1
    private("mv", home + "/source", home + "/source.offline")
    if writer:
        assert written["agent"] == "original-first" and written["checkpoints"] == 5
        original_details = details
        old = review["review"]
        bound = ("task", "cover", "progress", "resource", "draft", "received_scope", "preview")
        assert all(written[k] == prior[k] for k in bound)
        assert json.loads(anchor_file.read_bytes())["writer"] == host_record(1)["binding"]
        print("P034_WRITER_LOSS original_agent=1 same_install=1 source_offline=1 exports=1")
        agent = change("recovery", recovery_button, waiting, details, initial_summary)
        # Relay controls use the very same NSH request, with no extra phone tap.
        locked = anchor_file.read_bytes()
        for invalid in ({"P034_HOST_AUTH_CURRENT": "0"}, {"P034_HOST_REVOCATION_EPOCH": "2"}):
            mac("recover-agent", expect=2, authority={**env, **invalid}, frame=agent)
            assert anchor_file.read_bytes() == locked and original() == before
            assert stats("submitted", 1) == written
        print("P034_WRITER_CONTROL script=1 revoked_exit=2 wrong_epoch_exit=2 exports=1")
        recovered, log = mac("recover-agent", frame=agent)
        assert recovered["status"] == "pending" and recovered["dispatch"] == "blocked"
        assert recovered["write_calls"] == 0 and "P034 exports " not in log
        after = stats("submitted", 1)
        assert after["checkpoints"] == 7 and after["revision"] == written["revision"] + 2
        assert after["agent"] == "date-first" and after["scheduler"] == "round-robin"
        assert all(recovered[k] == after[k] for k in after if k != "status")
        assert all(after[k] == prior[k] for k in bound)
        mac("approve", expect=2, review=old)
        mac("recover-agent", expect=2, frame=agent)
        assert stats("submitted", 1) == after and original() == before
        reply("recovery", recovered)
        details = "日期优先 · " + prior["draft"] + " · 进度 2/2 · 封面第 2 张"
        waiting = "日期优先 · 结果待核对，禁止再派发"
        screen(details, waiting, scheduler_button, original_details,
               absent=(*choices, verify, agent_button, recovery_button))
        print("P034_WRITER_AGENT_UI date-first reconcile_only=1 extra_material=0 "
              "old_approval=denied replay=denied exports=1 progress=2 cover=2")
        written = after

    if handoff or writer:
        if not paired:
            assert "stale_agent_write=denied" in log
            print("mac stale_agent_write=denied")
        assert (
            written["agent"] == "date-first"
            and written["scheduler"] == prior["scheduler"]
        )
        assert all(written[k] == prior[k] for k in bound)
        scheduler = change("scheduler", scheduler_button, details, waiting)
        mac("switch-scheduler", expect=2, frame=agent)
        assert stats("submitted", 1) == written
        switched, _ = mac("switch-scheduler", frame=scheduler)
        assert switched["status"] == "pending" and switched["scheduler"] == "priority"
        assert switched["dispatch"] == "blocked" and switched["old_dispatch"] == "stale"
        assert (
            switched["old_execute"] == "denied"
            and switched["agent"] == written["agent"]
        )
        assert all(switched[k] == offer[k] for k in ("operation", "task", "executor"))
        assert all(switched[k] == prior[k] for k in bound)
        assert switched["checkpoints"] > written["checkpoints"]
        checkpoint = stats("submitted", 1)
        assert all(switched[k] == checkpoint[k] for k in checkpoint if k != "status")
        if writer:
            mac("switch-scheduler", expect=2, frame=scheduler)
            assert stats("submitted", 1) == checkpoint and original() == before
            print("P034_WRITER_SCHEDULER_UI sender=NSH control_only=1 replay=denied writes=0")
        reply("scheduler", switched)
        screen(
            "优先级调度 · 结果待核对，禁止再派发",
            details,
            verify,
            absent=(*choices, agent_button, scheduler_button),
        )
        print(
            "NSH priority submitted=1 old_dispatch=stale old_execute=denied dispatch=blocked extra_material=0"
        )
        assert original() == before

        def stale(snapshot):
            for _ in range(2):
                assert mac("late", frame=scheduler)[0] == {
                    "status": "stale",
                    "write_calls": 0,
                }
            assert stats(snapshot["state"], 1) == snapshot and original() == before
            print("mac late=2 stale=2 writes=0 unchanged=1")

        stale(checkpoint)
        if writer:
            assert checkpoint["checkpoints"] == 9 and original() == before
            assert private("sha256sum", home + "/dispatch").split()[0] == dispatch_hash
            hidden = (*choices, agent_button, recovery_button, scheduler_button, "已核实唯一结果，封面为第 2 张")
            pending_label = "Mac 导出结果待核实"
            retry = "未取得可验证回执，仅可再次查询"

            def sealed():
                files = {f.name: f.read_bytes() for f in vault.iterdir() if f.is_file()}
                return files, anchor_file.read_bytes(), original()

            def denied_query(label, authority, reason):
                snapshot = sealed()
                tap(verify, label, pending_label, original_details, absent=hidden)
                lookup = pending_frame()
                unknown, log = mac("query", authority=authority, frame=lookup)
                assert unknown == {"status": "unknown", "write_calls": 0}
                assert "delivery_reads=" not in log and "reconcile_reads=" not in log
                mac("stats", expect=2, authority=authority)
                assert sealed() == snapshot and original() == before
                reply("pending", unknown)
                screen(retry, pending_label, verify, original_details, absent=hidden)
                assert private("sha256sum", home + "/dispatch").split()[0] == dispatch_hash
                print("P034_WRITER_DENIED", reason, "query=109 unknown=1 reads=0 writes=0 "
                      "delivery=0 stats_exit=2 phone_pending=1 dispatch_unchanged=1")

            denied_query("优先级调度 · 结果待核对，禁止再派发",
                         {**env, "P034_HOST_AUTH_CURRENT": "0"}, "revoked")
            write_host_record(host_record(2))
            denied_query(retry, env, "host_epoch=2 client_epoch=1")
            env["P034_HOST_REVOCATION_EPOCH"] = "2"
            assert stats("submitted", 1) == checkpoint
            assert json.loads(anchor_file.read_bytes())["writer"] == host_record(2)["binding"]
            write_host_record(host_record(1))
            denied_query(retry, {**env, "P034_HOST_REVOCATION_EPOCH": "1"}, "retired_grant")
            write_host_record(host_record(2))
            assert stats("submitted", 1) == checkpoint
            mac("recover-agent", expect=2, frame=agent)
            mac("approve", expect=2, review=old)
            assert original() == before
        details = original_details
        waiting = restart()
        tap(verify, waiting, details, absent=(*choices, agent_button, scheduler_button))
    elif scoped:
        waiting = restart()
        tap(verify, waiting, details, absent=(*choices, agent_button, scheduler_button))
    else:
        tap(
            verify,
            waiting,
            agent_button,
            initial_summary,
            absent=(*choices, scheduler_button),
        )
    answer, log = query_mac()
    assert (
        answer["status"] == "verified"
        and answer["cover"] == 2
        and answer["write_calls"] == 0
    )
    assert answer["frame"]["digest"] == golden and answer["frame"]["install"] == install
    assert all(
        answer["frame"][k] == offer[k] for k in ("executor", "task", "operation")
    )
    assert (
        "reconcile_reads=1 delivery_reads=1 write_calls=0 cover=2" in log
        and f"P08 verified={golden}" in log
    )
    assert "P034 exports " not in log
    assert len(list(vault.glob("out_*"))) == 1 and original() == before
    if scoped:
        print("P08_SCOPE verified=1 writes=1 exports=1 cover=2 query=109 readback=" + golden)
    if writer:
        assert log.count("P08 mac_pid=") == 1
        print("P034_WRITER_READBACK reconcile_reads=1 delivery_reads=1 write_calls=0 "
              "digest=" + golden + " cover=2 same_inode_mtime_ciphertext=1")
    reply("pending", answer)
    screen("已核实唯一结果，封面为第 2 张", details, absent=(*choices, "仅核对结果"))
    verified = stats("verified", 1)
    if scoped:
        seal = private("sha256sum", home + "/dispatch")
        tap(verify, restart(), details, absent=(*choices, agent_button, scheduler_button))
        screen("重开已核实唯一结果，未再传送素材", details, absent=(*choices, verify))
        assert private("sha256sum", home + "/dispatch") == seal
        assert stats("verified", 1) == verified and original() == before
        print("P08_SCOPE reopened_verified=1 wire=0 source_offline=1 exports=1")
    if handoff or writer:
        assert verified["checkpoints"] > checkpoint["checkpoints"]
        assert verified["scheduler"] == "priority" and verified["agent"] == "date-first"
        assert all(verified[k] == prior[k] for k in bound)
        stale(verified)
        if writer:
            # Reopen the view once, then persist the reconciliation of this operation.
            assert verified["checkpoints"] == checkpoint["checkpoints"] + 2 == 11
            mac("recover-agent", expect=2, frame=agent)
            mac("switch-scheduler", expect=2, frame=scheduler)
            mac("approve", expect=2, review=old)
            assert stats("verified", 1) == verified
            phone_seal = private("sha256sum", home + "/dispatch")
            assert phone_seal.split()[0] != dispatch_hash
            restored = restart()
            tap(verify, restored, details, absent=hidden)
            screen("重开已核实唯一结果，未再传送素材", details, absent=(*hidden, verify, pending_label))
            assert private("sha256sum", home + "/dispatch") == phone_seal
            assert stats("verified", 1) == verified and original() == before
            assert not {"submitted", "pending", "recovery", "scheduler"}.intersection(
                private("ls", folder).splitlines()
            )
            assert not list(host_root.glob("out_*"))
            assert len(list(vault.glob("out_*"))) == 1
            print("P034_WRITER_REOPEN local_verified=1 wire=0 source_offline=1 checkpoints=11 exports=1")
            print("P034_WRITER_STALE late=4 recovery_replay=denied scheduler_replay=denied "
                  "old_approval=denied checkpoint_delta=0 export_delta=0")
            print("P034_WRITER_OK submissions=1 queries=4 exports=1 writes=1 cover=2 "
                  "same_export=1 digest_matches_preview=1 phone_accept=verified")
        else:
            assert mac("interview")[0]["revision"] == 3
            print(
                "P034_WINDOW_OK cover=2 draft_scope_preview_same=1 change_frames=2 submissions=1 recovery_probes=1 exports=1"
            )
    assert not {"pending", "submitted"}.intersection(private("ls", folder).splitlines())
    assert original() == before and not private("find", home, "-name", "out_\\*")
    print(
        "NSH phone_accept=verified query=109 extra_material=0 delivery_reads=1 digest_ok=1 cover=2 same_export=1"
    )


with tempfile.TemporaryDirectory(
    dir=os.environ["TMPDIR"], prefix="p08-window-"
) as temp:
    directory = Path(temp)
    assert directory.stat().st_mode & 0o777 == 0o700
    receipt_cases = (
        "deny",
        "direct",
        "mac-withheld-v2",
        "mac-close",
        "stale",
        "switch",
        "approve-loss",
    )
    cases = {
        "window-scope": ("decline", "deny", "revoked", "direct", "mac-withheld-v2", "approve-loss"),
        "window-receipts": receipt_cases,
        "window-receipts-pair": receipt_cases,
        "window": ("deny", "revoked", "approve-loss"),
        "window-handoff": ("handoff",),
        "window-local-deny": ("deny",),
        "window-reject": ("mac-reject",),
        "window-withheld": ("mac-withheld",),
        "window-close": ("mac-close",),
        "window-positive": ("approve-loss",),
        "window-pair": ("handoff",),
        "window-interrupt": ("interrupt",),
        "window-writer": ("writer",),
    }[mode]
    other = None
    for scenario in cases:
        if (other or (scoped and scenario != cases[0])) and "pending-install" in private("ls", "files").splitlines():
            device("shell", "am", "force-stop", app)
            assert folder == "files/" + private("cat", "files/pending-install")
            # Only retire this test-created locator between independent synthetic tasks.
            # All restart assertions for the previous task have already completed.
            private("mv", "files/pending-install", folder + "/finished-install")
        accepted = run(scenario, directory, other)
        if scenario == "direct":
            assert accepted and accepted["revision"] == 2
            other = accepted
    print("P08_NSH_WINDOW_ANDROID_MAC_OK", mode)
