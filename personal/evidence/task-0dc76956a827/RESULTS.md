# Signed controlled split page, startup and same-process callback

The test starts from `bb051b3`, `600effc` and `1823ff8`. The page is the **previous model-produced structure with human TSX translation and slider correction** from `build/task-7c98347146e3-source/source-1`; this task did not run a model or create a new product page. NSH 0.11.1 checked and built it in a no-network, read-only-root, non-root, resource-limited Linux container. A separate no-network Rust process used the official package library to create an independent test root and release certificate and sign build 1; both secret keys existed only in process memory. The official 0.11.1 CLI `nsh verify` separately returned `valid`, build 1, runtime 0.11.1, no assets, and source fallback for another bytecode runtime. The test certificate expires **2026-12-29 10:01:29 Asia/Shanghai**; do not use it after expiry.

The original test materials are read-only under `/tmp/pawko-nsh-v08-exchange.2P0kbKov/controlled-0dc76956a827/` and contain only public synthetic material. App ID `com.example.pawko.planexperiment`, version 1.0.0, build 1; named participants Alice, Bob and Child. The only nonempty capabilities are `pawko.split.open` and `pawko.split.update`; network hosts/HTTP, process execution/environment, filesystem read/write, clipboard, picker, status bar and open URL are all empty/false.

| Input or output | SHA-256 |
| --- | --- |
| `App.tsx` | `ade20209e8e3d40bc6e2c1d4bab900c71b5139afd8259d9f424f91bec00c8abe` |
| `nsh.json` | `7d700c4c2f81d9d371c2cd559b5133dc2f965d5a8e3a9bf08e630a1fd576823a` |
| `tsconfig.json` | `a00e28ba9f6cbc2449abc090d092fa2cb9b4c4a3e5d42b20fa39872c4d63007b` |
| `capabilities.json` | `03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc` |
| original build `bundle.js` | `ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa` |
| signature-verified `verified-1.js` | `ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa` |
| `plan-1.nshpkg` | `4f2641bddd731c62502931b0db8932a3f0bfbf0670be1dacf153df3ffc7cc68e` |
| `root.pub` | `6e0806d538a59179aa0b968ea5fbdf1dbee26cccd41c122a8d5f58d091ad400b` |

`cmp` confirmed original bundle and verified extraction are byte-identical. The runtime separately verifies the package, checks the extracted source against the expected digest **and bytes**, rejects an altered comparison input, and passes the verified source itself to `Bundle::source`. It does not load the original `.nshpkg` into `Bundle::from_package`. The unrelated `task-f77315418bd4-run1/run2` builds use `personal/nsh_split_fixture/App.tsx` (`3b9ab14239688156e37ba1e853ad751e7452da8d37366573b033d41120bfdcd7`), which imports `./page` and produces `733a4fcb9260bb1e130c9dd938df3d80aef0f1662418454e2e7cdeb1a36abaf9`. Those are separate startup fixtures; neither is the actual HostChannel page or this package. Old evidence and packages were not modified.

## Reproduce

The host needs local official source commit `9b9260cd8ce04e797729e424c6188f79715bce85`, local NSH and TypeScript paths and the 625 checked public crates prepared as described in `personal/evidence/task-f77315418bd4/RESULTS.md`. Existing shared and official locks remain unchanged. The independent test consumer lock here has SHA-256 `a2390543516601b7b468801c852aa4f90143cf5dad1fcbedfc97d7b93d4ad180`; the runner uses native rustup, offline locked builds, wrapper variables unset and a task-only target.

```sh
python3 personal/evidence/task-f77315418bd4/prepare.py
personal/evidence/task-0dc76956a827/run.sh "$PWD/build/signed-start-new"
```

The runner creates a fresh isolated root in memory, so its package/root hashes **will differ** from the original handoff above, while source and bundle hashes must match. It verifies the signed output in a separate no-network CLI container, then invokes the test under a macOS sandbox that denies IP network, child executables other than the test itself, most home reads and writes outside the test directory. Only the previously reviewed controlled page executes; the sandbox was not proven to hide every private filesystem path from arbitrary code. The first signer sandbox attempt denied its own executable, then was corrected to allow only that executable. The first host sandbox omitted ancestor-directory reads and returned `Operation not permitted`, then was corrected without relaxing network or write boundaries. Native linking produced a compact-unwind size warning; builds and tests nevertheless completed.

## Observed in one controlled host

The synthetic installation initializes an official trust store with a separate throwaway bootstrap app, then enqueues, previews, explicitly test-approves and accepts the actual signed split package. Wrong attestation and a modified package with its own matching hash were both rejected before staging. `begin_start` checks the exact package and persists an unconfirmed marker; the host independently verifies it and checks the signed source matches the built source, starts it as a controlled `Headless` `Bundle::source`, waits for the real page to render `Ready`, and calls `finish_start(Healthy)` with the **same session and lease**. These health and approval decisions are controlled test-host decisions, not system grants or production health certification.

Real NSH `HostChannel` callbacks dispatch to `page::dispatch_json`, `page::dispatch` and `ExclusiveHost`. Initial synthetic inputs are 30000 cents / `[10,10,10]` (100/100/100 yuan). Three real drags yielded `[6000,12000,12000]`, `[7500,7500,15000]`, `[8824,8823,12353]` cents; each total and rendered text were asserted, and the changed participant's graph widths were 93→56, 112→70 and 140→115 points. The initial view produced one successful `open` and 13 successful `update` calls. A real update was held before dispatch, another thread revoked the write scope, and the held request was rejected; stored `[5,5,7]` remained unchanged. A prior session's late healthy receipt was rejected.

A **new child process** reauthenticated the synthetic installation, independently reverified and began a new view, rendered saved `[5,5,7]`, returned a fresh health receipt, and `resume_recovery` returned `false` for the already activated request. Another child began the verified package, rendered `Ready` and exited with code 73 before sending a receipt; the restarted host refused another `begin_start`, rejected an old lease and again refused replay. Neither failure resets trust, inputs or the antirollback floor. These are separate synthetic installations and controlled process exit, not a power-loss test.

## P09 and the shared service inventory boundary

Read-only comparison against `b7475404d3c2cd65c72fc0481467cdd49ab2a93e` confirms `services::inspect` reports declarations and host-supplied observations without starting an implementation, and remote/unavailable declarations cannot become locally effective. Its album declarations do not describe this personal app and were not registered here. A preview candidate is not approved or running; test approval/activation means the current version was accepted, not that a view ran. `begin_start` means delivery is pending verification; `Unconfirmed` or failed means no safe replay. `finish_start(Healthy)` in this test records a validated same-session report **after** actual controlled Headless `Ready`, but that historical receipt is not proof that a view is still alive. `StartupState::Eligible` also covers a newly accepted version before its first successful start, so it must never itself populate `effective`. The host must track a fresh trusted local runtime observation separately; no observation is unknown, even though `inspect`'s Boolean map alone returns false for an absent entry, and a remote observation is not local effectiveness. P09 remains incomplete until platform identity, authorization, live lifecycle, stop/cleanup and independently protected state are integrated and tested.

Not tested: loading the original `.nshpkg` directly with an AppView, macOS production AppView, real device, OS authorization, first-run marker failure within this live NSH process, platform-protected antirollback storage, or production dynamic loading. The earlier startup fault-injection tests remain separate; signed **extraction** is the only package execution demonstrated here. No personal data was transmitted.
