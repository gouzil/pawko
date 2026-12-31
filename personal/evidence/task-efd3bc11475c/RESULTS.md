# N07: trusted host exit after a call budget

On base `d16a97e35fd821030faa512aaa147b5be808cde2`, this isolated macOS test uses NSH 0.11.1 source `9b9260cd8ce04e797729e424c6188f79715bce85`, real Headless engines and the personal shared-Rust `ExclusiveHost`, with only synthetic data and authorization. A modified copy of the existing build-1 page loops in the second weight callback; the other real page uses the original synthetic bundle. The modified page is not a signed package.

The host retained a real `pawko.split.update` HostCall after the first gesture. A second gesture entered the deliberate infinite loop under a 50 ms call budget and returned an error after at least 40 ms and before five seconds; the test does not inspect the text to decide to exit. The trusted test driver explicitly revoked the affected page's synthetic `draft.write` scope before dropping its Headless view. This is an explicit host exit following a controlled timeout, not an automatic reaction to an engine error. The prior text-forgery contrast also passed; its spoofed error had the same budget substring with a different prefix.

After exit the captured sender was closed and refused a send. The actual held HostCall's data and a separately constructed synthetic queued request were passed through the shared Rust `page::handle` using the old tickets and were rejected; the test rejected the retained HostCall and a SQLite update trigger recorded zero writes. The queued request is a synthetic copy with the second weight changed, not a second real queued HostCall. This tests a controlled serialized interleaving, not an independently running callback already inside a database commit.

A distinct real Headless page remained interactive. Two synthetic checklist tasks were each handed off once, a second claim for each was rejected, and the separate draft queue listed two entries. After explicit reauthorization, the old queued request was again rejected without a write; the affected page reopened in a new Headless instance, loaded the original synthetic input and produced no replay write during a 250 ms observation. Reopen here is in the same test process and installation, not process restart or production recovery.

The host revokes before dropping and checks sender closure; individual page listener counts, platform resource cleanup, failure of the revocation operation, every race, process restart and production lifecycle remain unverified. Engine-provided typed call-budget events and automatic stop remain open, as do real platform CPU/memory enforcement, physical devices and voice/recording/playback. Formal dynamic loading and personal-input cross-device transfer remain disabled.

## Reproduce

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-efd3bc11475c/run.sh
```

Requires the existing offline Cargo cache, the pinned NSH paths in the native manifest and synthetic fixture `/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161/` (override `PAWKO_REPLAY_SOURCE`). The runner uses `cargo test --offline --locked`, a fresh temporary target and installation, denies IP networking and Java tool executable names during compilation, and runs the test binary with network and other process execution denied and writes restricted to its temporary directory. The temporary target and synthetic data are deleted on exit; existing fixtures and caches are retained.

Both tests passed after a 1m48s offline build, with `trusted_exit_fences_timed_out_page` taking 2.92s and the spoof contrast 0.45s. Runner PID 95487 had parent 73670; a build snapshot showed Cargo PID 95519 and native rustc children, not continuous system-wide tracing. Rust was `rustc 1.99.1`; lock SHA-256 was `e20e82de6940ff11194e7ae706bec980325fb9232edfe0060953aa12bc095657`. The produced Mach-O arm64 test binary SHA-256 was `aaebb065e81a675416842f8e924e85a2cf7e7b423badf65d2b8de6692920e5ba`; `otool -L` listed system SQLite, IOSurface, CoreFoundation, Objective-C runtime, Foundation, Security, iconv and libSystem, with no direct Java library. This snapshot and direct dependency list are not a complete runtime dependency audit.
