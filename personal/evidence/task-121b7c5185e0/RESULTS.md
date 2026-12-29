# Business operation identity after explicit recovery

Based on `2e2eabcf13eb4ab3a46ac06776956eee94eb0ff7`, this extends the existing synthetic N07 owner/takeover test with a third process and the shared Rust queue and activation APIs. The NSH 0.11.1 Headless engine, personal `ExclusiveHost`, temporary installation, 50 ms interrupted callback, explicit host exit and simulated authorization are the same boundaries as [the preceding test](../task-e90e46a5eeee/RESULTS.md). No formal dynamic loading, model, real data or system permission is used.

## Actual operation boundaries

The checked build-1 split bundle keeps `pending`, `busy`, and `confirmed` in JS memory. Its update payload contains total, member IDs and weights, with no durable operation ID; a rejected update clears `pending`, and a new page opens its saved draft. Neither this page nor the existing `page::dispatch_json` entry has a durable queue for replaying an old split operation by ID. This test therefore does not create one: it observes no automatic write on reopen and separately executes a new user gesture.

The conversation queue uses its caller-supplied request ID and a persisted canonical request and status. Re-enqueueing the same ID and content returns false; a distinct ID is a distinct operation even with the same prompt. A synthetic activation uses a separate existing draft queue request ID and the persisted candidate and activation tables. These APIs do not deduplicate by text.

## Observations

- Before the timeout, one synthetic checklist request was enqueued and claimed once; a separate synthetic signed candidate was activated once. The test generated a new isolated root and release key with a current one-hour certificate; public root and package were reused together only inside the temporary installation, and no old certificate or root was mixed in.
- In both successful revocation and injected authority-gate persistence failure, the old real in-flight HostCall and separately synthesized queued callback were rejected while the owner still held its old tickets. The failed gate blocked the other page and task host; the successful case allowed the other real page to continue after reissue. Takeover started blocked, and explicit recovery removed old grants.
- After recovery, normal `conversation::enqueue` and `claim` retries of the old ID returned false. A new ID with the exact same prompt enqueued and claimed once, and its second claim returned false. A retry of the previously activated request returned false. A third process explicitly recovered again, retried both task IDs and the activation, observed two claimed task records and one activation record, and observed no extra draft write.
- Before any new gesture, reopening the affected real Headless page caused no audited draft write. An explicitly initiated new drag then produced exactly the same input object as the old held in-flight update and exactly one new draft write. This is a new authorized user action, not a replay of an identified old split operation.

Each of the six owner, recovery and verification phase tests passed in the final run. The first attempt failed before any timeout exercise because the synthetic activation draft required by `Service::enqueue` was absent (`Query returned no rows`); seeding that independent synthetic draft fixed the test setup, with no product change.

The old split payload deliberately stored by the test is not a real durable page queue. If another component later rebinds that payload to fresh authority, this interface cannot tell it from a new call; durable old-operation identity and exactly-once handling for such a future path are **not established**. The tests cover cooperating host processes and normal process exit, not crash/power loss, independent rollback-resistant storage, production authorization, automatic timeout handling or real-device lifecycle. Failure to persist the authority gate leaves its old grant row in SQLite; the fail-closed result relies on all access entering the exclusive host and explicit takeover recovery. Platform resource controls, voice and recording/playback remain unverified; dynamic loading and personal-input cross-device transfer remain disabled.

## Reproduce

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-121b7c5185e0/run.sh
```

Requires the existing offline Cargo cache, pinned NSH paths in the native manifest and synthetic fixture `/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161/` (override `PAWKO_REPLAY_SOURCE`). The runner builds with `cargo test --offline --locked` in a fresh temporary target, denies IP networking and Java executable names during compilation, and runs each phase in a separate sandboxed test process with networking and other process execution denied and writes restricted to its temporary directory. Its temporary build, signing material and data are removed on exit; the existing fixture and cache are preserved.

The final build took 2m17s; owner/recovery/verification PIDs were 36355/36437/36450 and 36451/36466/36470. Runner PID 31016 had parent 73670; a snapshot showed Cargo PID 31048 and native rustc children, not continuous process tracing. Rust was `rustc 1.99.1`, the lock SHA-256 was `e20e82de6940ff11194e7ae706bec980325fb9232edfe0060953aa12bc095657`, and the Mach-O arm64 test artifact SHA-256 was `a1c10768552a021885ab635df4139bf4f55872a1c2c6a4fe72fa44438bdd14b4`. Direct dynamic dependencies were system SQLite, IOSurface, CoreFoundation, Objective-C runtime, Foundation, Security, iconv and libSystem, with no direct Java library; this is not a complete runtime dependency audit.
