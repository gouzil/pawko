"""Observe one verified page in two co-installed Android sandboxes."""
import hashlib
import json
import os
import re

import drive_travel as travel
import window_driver as d

A = "com.example.pawkosplitrustn03a"
B = "com.example.pawkosplitrustn03b"
assert d.app == A and d.serial == "emulator-5598" and d.real is None
assert os.environ["NSH_N03_PROBE"] == "1"
ACTIVITY = "/com.longbridge.nsh.AppActivity"
BASE = "files/split-isolated-fixture"
apk_hash = {A: os.environ["PAWKO_TRAVEL_APK_SHA"], B: os.environ["PAWKO_N03_PEER_SHA"]}
assert apk_hash[A] != apk_hash[B]


def side(app):
    return "A" if app == A else "B"


def owned(app, *args):
    assert app in (A, B)
    return d.device("shell", "run-as", app, *args)


def package_path(app):
    path = d.device("shell", "pm", "path", app)
    assert re.fullmatch(r"package:/data/app/[\w.~+=/-]+/base\.apk", path)
    return path.removeprefix("package:")


paths = {app: package_path(app) for app in (A, B)}
homes = {app: owned(app, "pwd") for app in (A, B)}
uids = {app: owned(app, "id", "-u") for app in (A, B)}
assert paths[A] != paths[B] and homes[A] != homes[B] and uids[A] != uids[B]
for app in (A, B):
    assert re.fullmatch(r"/data/(?:user/0|data)/" + re.escape(app), homes[app])
    assert uids[app].isdecimal() and int(uids[app]) >= 10000


def installation(app):
    assert package_path(app) == paths[app]
    assert d.device("shell", "sha256sum", paths[app]).split()[0] == apk_hash[app]
    assert owned(app, "id", "-u") == uids[app] and owned(app, "pwd") == homes[app]


def no_database(app):
    owned(app, "sh", "-c", f"'test ! -e {BASE}/state.sqlite'")


def no_process(app):
    assert not d.device("shell", "sh", "-c", f"'pidof {app} || true'")


def fingerprint(app):
    # Hash in each package's own sandbox. No state files are pulled or copied.
    data = owned(
        app, "sh", "-c",
        f"'cd {BASE} && stat -c %d:%i state.sqlite && "
        'for file in state.sqlite state.sqlite-wal state.sqlite-shm state.sqlite-journal '
        'authority.lock trust/nsh-trust.json trust/nsh-trust.json.bak; do '
        'if [ -f "$file" ]; then sha256sum "$file" || exit 1; fi; done\'',
    )
    inode, *hashes = data.splitlines()
    assert re.fullmatch(r"\d+:\d+", inode)
    names = {line.split(maxsplit=1)[1] for line in hashes}
    assert {"state.sqlite", "authority.lock", "trust/nsh-trust.json", "trust/nsh-trust.json.bak"} <= names
    return inode, hashlib.sha256(data.encode()).hexdigest()


def unchanged(app, before, stage):
    actual = fingerprint(app)
    assert actual == before, (stage, side(app), before, actual)
    print(f"N03_PEER_UNCHANGED side={side(app)} after={stage} inode={actual[0]} combined_sha256={actual[1]}",
          flush=True)


def ready(app):
    installation(app)
    assert d.app == app and d.foreground()
    maps = owned(app, "cat", f"/proc/{d.pid}/maps")
    assert all(lib in maps for lib in ("libart.so", "libnsh.so"))
    d.wait_for("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY")
    d.wait_for("N01_VERIFIED_BUNDLE build=1 code=verified-source")
    for event in d.events():
        if "N01_VERIFIED_BUNDLE" in event or "N01_DRAFT" in event:
            print(f"N03_HOST side={side(app)} pid={d.pid} art=1 libnsh=1 "
                  + event.strip().split(" run=")[0], flush=True)


def first_open(app):
    ready(app)
    row, = travel.receipts()
    build, method, count, value = row
    assert (build, method, count) == (1, "open", 0)
    assert value["inputs"] == {
        "total": 30000, "fixed": 0, "ids": ["adult1", "adult2", "child"], "weights": [10, 10, 10],
    }
    assert value["amounts"] == [10000, 10000, 10000]
    travel.view(row)
    print(f"N03_FIRST side={side(app)} pid={d.pid} uid={uids[app]} inode={fingerprint(app)[0]} "
          "default=30000 fixed=0 weights=10/10/10 draft_writes=0", flush=True)
    return row


def launch(app):
    d.app = app
    d.device("shell", "am", "start", "-W", "-n", app + ACTIVITY)
    d.pid = d.device("shell", "pidof", app)
    assert d.pid.isdecimal()
    ready(app)


def edit_both(app, row):
    print(f"N03_EDIT side={side(app)} pid={d.pid}", flush=True)
    for label, digits, total, fixed in (("Total", "275", 27500, 0), ("车费", "1", 27500, 100)):
        travel.system_text(row, label, digits)
        row, _, _ = travel.updates(f"n03-{side(app)}-{label}", row, total=total, fixed=fixed,
                                   weights=[10, 10, 10])
    root = travel.view(row)
    x, y = d.region(root, "成人A weight")
    assert d.foreground() and x > 70
    d.device("shell", "input", "swipe", str(x), str(y), str(x - 70), str(y), "340")
    result, _, _ = travel.updates(f"n03-{side(app)}-same-swipe", row, total=27500, fixed=100,
                                  weights=[9, 10, 10], amounts=[8504, 9448, 9448])
    return result


def stop_reopen(app, old, before, inode):
    installation(app)
    assert d.device("shell", "pidof", app) == old
    d.device("shell", "am", "force-stop", app)
    no_process(app)
    launch(app)
    assert d.pid != old
    d.wait_for("N08_CACHE stage=cached build=1")
    expected = (1, "open", *before[2:])
    travel.view(expected)
    assert travel.receipts() == [expected]
    assert fingerprint(app)[0] == inode
    print(f"N03_REOPEN side={side(app)} pid={old}->{d.pid} same_apk=1 same_inode=1 "
          f"only_open=1 draft_writes={before[2]} value={json.dumps(expected[3], separators=(',', ':'))}",
          flush=True)


installation(B)
no_process(B)
no_database(B)
a = edit_both(A, first_open(A))
a_pid = d.pid
sealed_a = fingerprint(A)
no_process(B)
no_database(B)
print("N03_CO_INSTALLED before_B_open=1 B_database_absent=1 A_saved=1 distinct_uid=1 distinct_data_dir=1",
      flush=True)

launch(B)
initial_b = first_open(B)
unchanged(A, sealed_a, "B-open")
assert fingerprint(B)[0] != sealed_a[0]
for observer, other in ((A, B), (B, A)):
    owned(observer, "sh", "-c", f"'test ! -r {homes[other]}/{BASE}/state.sqlite'")
print("N03_CROSS_DB_READ_DENIED both_directions=1", flush=True)
b = edit_both(B, initial_b)
b_pid = d.pid
assert a[3] == b[3]
unchanged(A, sealed_a, "B-same-edit")
print(f"N03_SAME_RULE total=27500 fixed=100 weights=9/10/10 amounts=8504/9448/9448 "
      f"equal_inputs_and_receipt=1 A_writes={a[2]} B_writes={b[2]}", flush=True)

travel.system_text(b, "Total", "310")
b, _, _ = travel.updates("n03-B-only-total", b, total=31000, fixed=100,
                          weights=[9, 10, 10], amounts=[9590, 10655, 10655])
assert a[3]["inputs"]["total"] != b[3]["inputs"]["total"]
unchanged(A, sealed_a, "B-only-edit")
stop_reopen(B, b_pid, b, fingerprint(B)[0])
unchanged(A, sealed_a, "B-reopen")
sealed_b = fingerprint(B)
stop_reopen(A, a_pid, a, sealed_a[0])
unchanged(B, sealed_b, "A-reopen")
print("N03_CO_INSTALLED_SIGNED_APPVIEW_OK", flush=True)
