# Actual NSH HostCall held across upgrade

This supplements `2cc404c` and reuses its two model-derived, hash-pinned synthetic bundles. Each run creates its own installation, test root and release key, signs both builds under that root, and verifies the source before executing it in NSH 0.11.1 Headless through the actual `HostChannel` and shared Rust. The replay process denies IP network, restricts executable launches and writes to the isolated test directory, and invokes neither a model nor Java/JNI. Authorization is simulated; no original installation, private input or real permission was touched.

The old page first saved `[30000, 5/6/7]` through real callbacks. In the same running old view, the host retained an actual `pawko.split.update` `HostCall` without resolving or dispatching it, and another real drag changed the second slider from 6 to 7 while that call was pending; the page buffered the second edit instead of sending another call. The host then committed the separately test-approved build 2 while the original `HostCall` was still held. In a second independent run it additionally revoked the old view's synthetic write scope before releasing the held call.

In both runs, a retained synthetic queued request based on the held call and the changed slider value was passed twice through the actual shared page handler and a direct old `save_draft` was also attempted; all were denied and a SQLite `AFTER UPDATE` trigger recorded zero draft writes. In the upgrade-only run the denial was specifically `view version changed`; in the combined run the revoked generation was `stale or denied`. The actual held `HostCall` was then dispatched and rejected with the corresponding error, the old page showed `Update denied`, and its buffered second edit did not issue another HostCall during an additional 250 ms Headless wait. The host remained fail-closed after that rejection; after explicit host recovery a direct call using the same old ticket was still rejected, with zero total writes.

A newly started and synthetically authorized build-2 view received the unchanged `[5/6/7]` input via one real open callback. One new real slider gesture produced exactly one successful update callback and one SQLite write, whose stored input matched the returned result; after another 250 ms Headless wait there were still one open and one update callback. There were exactly two activation rows, one for each version. Both isolated runs passed, as did a replay without the new cross-upgrade mode.

## Reproduce

Requires the prior task's local NSH source, pinned Rust dependencies and public synthetic bundle files; see `personal/evidence/task-4fa6a0097dd9/RESULTS.md`. Use two new absolute output directories and set the cargo cache to the prepared cache location:

```sh
export PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo
export PAWKO_REPLAY_TARGET=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-4fa6-host-target
PAWKO_CROSS_MODE=upgrade personal/evidence/task-4fa6a0097dd9/run.sh /tmp/pawko-cross-upgrade-new
PAWKO_CROSS_MODE=upgrade-revoke personal/evidence/task-4fa6a0097dd9/run.sh /tmp/pawko-cross-revoke-new
```

This proves one controlled same-process scheduling interleaving, not every possible race. The second edit is observed buffered in the page; the separate queued handler request is a synthetic copy constructed from the real held call and the observed second slider value, not a second HostCall sent by the page. The real old callback, new callback, version commit, revocation and SQLite writes are exercised. This does not prove platform view termination or listener cleanup, OS permissions, actual device behavior, network sandboxing of arbitrary code, or live production integration. Formal dynamic loading and personal-input cross-device transfer remain disabled.
