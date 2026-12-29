# N08 Android real-window candidate with Equal weights

```sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=equal sh tools/nsh-android-signed-appview-test.sh
```

Android 15 arm64 emulator only. One new test installation, five distinct process launches. The package identifier is com.example.n07.healthy, isolated APK com.example.pawkosplitrustequal. The signed materials come from the read-only directory in [prepare_equal.py](../androidTest/nsh-rust-appview/prepare_equal.py), also recorded at 8fbe619d3108151d3fc119102bb8379cc75bfb9c under personal/evidence/task-7acb4500b313/observed/success. The preflight checks the following original SHA-256 file digests and runs the official CLI in a network-denying sandbox.

- Public root `e747cdde2af121e8b30aeaaae98d66fed83ed659e2f3dc8a80616001ef7ef8bd`.
- Original build 1 `3c00b24a51b040e88467d0d720b5ec36ce5040870961e4a191f63ed1062a08ec` valid 2026-12-29 04:19:41 to 05:20:41 UTC.
- Original build 2 `d1aaa7ce70968447b1ec94810ca0fd6f23e9f885bffd7c4b69182f0ce5fb1b53` valid 2026-12-29 04:20:05 to 05:21:05 UTC.
- Verified v2 source `f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5`. Its bytes matched generated-bundle.js. V1 uses a digest-pinned reference copy of the previous public source in /tmp, compared to source extracted from this round's verified v1. Only this round's public root and signed packages enter this mode. After expiry the command must refuse to proceed. A fresh signed fixture and independent pins are required for another run.

Both versions passed official verification. The two CLI digests below refer to the inner package identity. Android Rust checks current system time independently at preview, cached reopen and startup via personal/trust and the same host profile. Capabilities match exactly, including only pawko.split.open and pawko.split.update, empty network, process and file grants, zero extra assets and no extension. The official NSH 0.11.1 Android AppView executes verified source extracted from each original package using Bundle::from_package. Every restarted view begins unconfirmed and passes same-view frame and PixelCopy before edits.

## Android observations

The synthetic title 家庭旅行本地标题 was read from the authorized host draft. The device text hierarchy and in-memory caption crop stayed consistent across the revision and process reopen. The signed page still showed 旅行分账. Android system taps set the first weight to 6, then 4, then 3. Rename preserved inputs, source and v1 package bytes. The durable revision queue retained the exact v1 base and request through a process stop, with no build callback while pending. After synthetic restoration the original v2 candidate was separately previewed and approved once. Repeated claim/enable returned false. The v1 and v2 handoff both showed 3/10/10, 39.13, 130.44 and 130.43, total 300.00. The open-draft read on the host also checked adult1, adult2 and child in that order and 30000 cents.

The v2 page added the real Equal weights slider. One 380 ms system swipe from its mounted thumb to x=430 caused three successful page updates in this run. Each callback persisted and read back all three inputs with the original total and equal amounts. UI amounts became 100.00 each, all four thumb positions agreed and the visible graph widths changed from 95/319/319 to 245/245/245 physical pixels. Force-stop and reopen under a new PID retained the title, weights, total, amounts, graph widths and slider positions with zero update replay. The first preflight attempt stopped at the old mode check. An intermediate graph assertion incorrectly used the earlier 4/10/10 tree. The final comparison uses the last 3/10/10 tree from v1 immediately before upgrade.

## Sanitized execution trace

```text
valid: com.example.n07.healthy 1 (build 1), release key 05a983d64f82164c, sha256 d08ca34d38dde753cfc5c4bdf76bb0ef32e1c3a33e66bc1742e73d156c6cfa83, 0 assets, bytecode for another runtime (the source runs)
valid: com.example.n07.healthy 2 (build 2), release key 05a983d64f82164c, sha256 c8ab46869af2d75f9646ac8454ea7c92f9593346535dac4a62b8ae8e4d9b447e, 0 assets, bytecode for another runtime (the source runs)
N08_ORIGINAL_SIGNED build=1 not_before=1798517981 not_after=1798521641 host_unix=1798519121
N08_ORIGINAL_SIGNED build=2 not_before=1798518005 not_after=1798521665 host_unix=1798519121
SYSTEM_ACTIVITY_WINDOW_VISIBLE_AND_DRAWN
N08_SLIDER 成人A weight [6,10,10]
N08_MODEL_OPEN build=1 total=30000 weights=[6,10,10] title_ok=1
N08_PROCESS_REOPEN cached no_replay
N08_RENAMED
N08_SLIDER 成人A weight [4,10,10]
N08_PENDING
N08_MODEL_OPEN build=1 total=30000 weights=[4,10,10] title_ok=1
N08_PROCESS_REOPEN pending no_replay
N08_SLIDER 成人A weight [3,10,10]
N08_MOCK_HANDOFF
N08_APPROVED
N08_MODEL_OPEN build=2 total=30000 weights=[3,10,10] title_ok=1
N08_PROCESS_REOPEN enabled no_replay
N08_VISIBLE_HOST_TITLE_PIXELS_PERSISTED
N08_V1_LAST_AND_V2_OPEN_WIDTHS [95, 319, 319] [95, 319, 319]
N08_GRAPH_WIDTHS [95, 319, 319] to [245, 245, 245]
N08_MODEL_ONE_SWIPE_CALLBACKS 3
SYNTHETIC_UPDATE_READBACK count=1 weights=[4,4,4] amounts=[10000,10000,10000]
SYNTHETIC_UPDATE_READBACK count=2 weights=[5,5,5] amounts=[10000,10000,10000]
SYNTHETIC_UPDATE_READBACK count=3 weights=[6,6,6] amounts=[10000,10000,10000]
N08_MODEL_OPEN build=2 total=30000 weights=[6,6,6] title_ok=1
N08_PROCESS_REOPEN equal-reopened no_replay
N08_EQUAL_MODEL_ORIGINAL_SIGNED_TOTAL_30000_REOPEN_OK
```

The page model supplied the structure and requested interaction under a constrained output grammar. Personal-side tooling translated it to TSX and compiled and signed both fixtures externally. The Android queue simulates build availability and passes the prebuilt original signed revision. The prior [hand-inserted control](ANDROID_N08_OFFLINE.md) stays an independent evidence round. No local Android model, real network outage, protected user identity, production dynamic loading, personal data or physical device was exercised. Only the official Android embedding, system and APK tooling use the approved platform exception.
