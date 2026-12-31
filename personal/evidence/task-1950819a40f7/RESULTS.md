# N07: NSH Headless memory and call budgets

On the personal-side base `20928a73bafd224b8f1f112b77191172310467c8`, the isolated macOS test ran three NSH 0.11.1 Headless limits in separate processes. Each test used two real engines in one process and a synthetic `ExclusiveHost` installation, authorization, tickets and task queue. The healthy page used the existing synthetic build-1 bundle (SHA-256 `6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9`). The limited memory and time pages used copies of that bundle instrumented at `updateWeight` to allocate repeatedly or loop forever; they are not the original signed package. There was no model inference, network access, real personal data or real authorization.

| Limit | Observed real engine result | Host action and isolation |
| --- | --- | --- |
| Five nodes | Initial render reported more than five nodes and stopped. | Host dropped the view; its captured sender was closed and could not send. |
| 16 MiB JS heap | A real page drag reported out of memory, the 16 MB heap limit, and stopped. | Host dropped the view; its captured sender was closed and could not send. |
| 50 ms per JS call | A real page drag reported that a call into JS exceeded its 50 ms budget. | The VM remained available and its sender open immediately after interruption; the test host explicitly dropped the view, after which the sender closed and rejected a send. NSH does not automatically stop the VM for this case. |

In each case a distinct real Headless page remained interactive after the limited view was dropped. Synthetic revocation rejected the old write ticket, the healthy view was issued a new ticket, and two queued synthetic tasks were listed and handed off once each; the handoffs are in-memory test callbacks, not model execution or platform task completion. These checks exercise host-controlled destruction, not a production host lifecycle or automatic stop implementation.

## Reproduce

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-1950819a40f7/run.sh
```

This requires the existing offline Cargo cache, pinned NSH source paths in the native manifest, and the original synthetic fixture at `/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161/` (override with `PAWKO_REPLAY_SOURCE`). It compiles offline with IP networking denied, runs each test in a restricted macOS sandbox, and deletes its temporary build and synthetic data on exit. The run completed with all three tests passing. The fixture and cache are external prerequisites, not committed artifacts.

The memory limit controls the JS heap, not total process RSS or an OS memory quota. The call budget interrupts a JS entry call, not an OS CPU quota or a cumulative CPU limit. Real platform memory/CPU enforcement, actual device lifecycle, voice and recording/playback remain unverified; formal dynamic loading and personal-input cross-device transfer remain disabled.
