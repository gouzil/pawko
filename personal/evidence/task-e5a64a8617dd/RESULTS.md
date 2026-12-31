# P07 persistent request fence and Android synthetic handoff

Based on personal commit `a08fad127db59b0d381f5dd49ef14fc6a4c5b772` and the test-only shared mock authenticator at `f2d43966d49d695b4c997965a2e3c91061f45281`. `Service::initialize` creates an `auth_requests` table for a new isolated installation, and `Service::claim_auth_request` reserves a bounded user/app/request ID in an immediate SQLite transaction after checking the host's `auth.claim` ticket. The test host reserves the ID before invoking the shared mock authenticator. A duplicate returns false and cannot reach the challenge or synthetic write. A missing table or a failed reservation returns an error; an existing installation is not silently migrated or reset.

## Verified

- The prior personal P07 test and new durable composition test passed (2/2) against the fixed shared source and test-only authenticator. In the first process, missing response, timeout, denial and an approval after directory-scope revocation were recorded; the old grant remained invalid after re-grant and against a fresh `Policy` instance. All four outcomes produced zero restricted files.
- A separate process reserved an `uncertain` request and exited with code 73 before challenge or output. Another process reopened the same installation, reauthenticated, and denied the five earlier IDs plus `uncertain` before invoking a newly constructed empty mock authenticator; the restricted directory remained empty. A further process accepted one fresh request and wrote one synthetic file, and another fresh process refused every old ID and the new ID, leaving exactly one file.
- A separate test ran two concurrent `Service` instances against the same SQLite database: exactly one reserved an identical ID. It also checked malformed IDs, a revoked ticket, an injected reservation failure and a dropped table; reservation failure or missing state was an error and no state was silently recreated. Personal library tests were 16 passed and 5 fixture-dependent cases ignored; no platform or model tests were rerun.
- All tests used synthetic identities and data, offline Cargo, an IP-denying sandbox and no Java/JNI. The combined test reuses the earlier checked-in consumer lock; its disposable shared snapshot, target and test data are removed by the runner.

Reservation is at-most-once only for cooperating hosts that call this API before challenge or side effect and share and protect the same database. A process can die after reservation, so absence of replay is not proof of a completed write; unknown outcomes need reconciliation. The in-memory `MockAuth` is not an OS authenticator, and resetting or rolling back the entire database can revive IDs without an independently protected monotonic anchor. No automatic migration for old installations, platform-protected storage, real system authorization, real directory revocation, power-loss durability or production host wiring is established. Formal dynamic loading and personal-input cross-device transfer remain disabled.

## Reproduce

Requires the fixed shared commit and the prepared local Cargo cache:

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-e5a64a8617dd/run.sh
```

The script checks the extracted shared source blob identities, injects test modules only into the temporary copy, uses the prior fixed test-consumer lock, and deletes its own generated source, target and test data. Existing shared source, prior test installations and original personal worktree are not modified.

## Android handoff

Two original run-3 model-generated structures translated by host-authored TSX were signed offline again with a single independent synthetic root. The delivered read-only directory is `/tmp/pawko-android-split-handoff-e5a64a/`: root public-key file SHA-256 `bccb3b5293f840b3482bb855cb595e57dac2aadcfcb73d297dcd1a19cffd6306`; package **file** SHA-256 values `1afdea3f03a0cc74d57929d00f9c687b2ae09f0cd6fdaa4f9e4ea625c4d1abb3` and `0641842e9c794cdbdf2426fd5733efa22a2c7436b813f0d6279e4d2494166cf2`. The root certificate is valid 2026-12-29 02:30:25 UTC through 2026-12-30 02:31:25 UTC. The packages contain no stored personal input; fresh defaults are respectively `[10,10,10]` and `[10,10,5]`. The official CLI independently verified both under their same root in a no-network container; its printed uncompressed package identity differs from the file SHA-256. Private keys existed only in signer memory.

For a new test root after expiry, execute `PAWKO_CARGO_HOME=<prepared-cache> personal/evidence/task-e5a64a8617dd/sign_android.sh /tmp/NEW-ABSOLUTE-OUTPUT`. It checks the existing two bundle digests and capability digest, builds offline with a pinned signer lock, denies IP networking, signs both packages in one process with a fresh 24-hour test certificate, and cleans its build target. The resulting root and package hashes differ; do not mix them with an earlier run or roll back the clock.

Official local NSH source `9b9260cd8ce04e797729e424c6188f79715bce85` exposes `nsh_platform_android::main!` for the official `AppActivity` Rust-root path, and `AppView::new` with `SurfaceOptions.host` plus `NativeComponent` as a possible Rust-hosted embedding route. `AppView::load` is not a health receipt; the Android host must independently bind and verify the same window, session and startup lease before reporting healthy. This is source inspection, not a tested Android integration.

**Later interface change:** the anchored migration and rollback check in `personal/evidence/task-bbd8f586b029/RESULTS.md` replaces the three-argument `claim_auth_request` API described above. The current replay fixture passes a separate synthetic anchor and explicitly migrates before claiming; this does not make its file an OS-protected anchor.
