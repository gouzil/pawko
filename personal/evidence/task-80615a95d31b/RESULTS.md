# N08 protected activation transaction and lost-receipt reconciliation

Base `baa8170` (the isolated reopen/start fixture). This remains an offline
synthetic test with ephemeral test keys, a file-backed test Head substitute and
synthetic approvals; it is not production enablement. Default recovery is
unchanged and still rejects conversation candidates, and formal dynamic loading
and cross-device personal input remain disabled.

## What this change adds

- `experimental_activation::ActivationHead` now also reads immutable records by
  digest. A separate `ActivationHeadStore::publish` trait (held only by the
  activation/confirmation host, never by reopen/start or the page) stages the
  immutable record, CASes the exact prior `(version, digest)` to
  `(version+1, sha256(record))`, and returns typed `Conflict`, `Unavailable` or
  `Unknown`. Every publish is re-read and compared byte-for-byte.
- `ExclusiveHost` exposes host-only `preview_experimental`,
  `prepare_experimental`, `activate_experimental` and `confirm_experimental`
  (plus a `recovery-test-hooks` variant for crash points); the underlying
  `Service` methods are crate-private. All execute under the same
  `authority.lock` via `ExclusiveHost::execute`; any error leaves that host
  unready and requires explicit `recover`. `experimental_activation::inspect_readonly`
  is a free read-only function: it takes a shared flock on the existing
  `authority.lock` (read-only open), uses one `SQLITE_OPEN_READ_ONLY` read
  transaction, checks the installed identity and unblocked authority gate,
  creates no tables, calls no `recover`, signs nothing and enables nothing.
- Actual activation flow: a real `conversation::enqueue` + `claim` creates the
  claimed request, `preview_experimental` persists the verified candidate only
  after an externally approved Head record binds request digest, base, target,
  package/output/capabilities digests and operation, and `prepare_experimental`
  writes the recovery intent. `activate_experimental` verifies the approved
  Head, candidate, base version, trust floor and intent inside an IMMEDIATE
  SQLite transaction, then durably commits an `experimental_attempts` fence
  (`state='started'`) before any Head or trust mutation. A second transaction
  re-verifies everything, CAS-publishes `activation_pending` (approved v1 ->
  v2), re-reads it, advances the official trust floor, writes the activation,
  marker (`pending_digest` = exact hash of the pending bytes),
  `current_versions`, request `enabled` and intent delete, and commits.
  Post-commit it re-reads SQLite evidence and authority in one read snapshot,
  verifies the pending Head record, and only on an exact match CAS-publishes
  the adjacent `confirmed` record (v2 -> v3, `pending_digest` binding the exact
  pending bytes), re-reads and fully re-verifies it in a read snapshot, then
  marks the fence `confirmed` (an update of that single row). A committed
  pending state is reconciled by explicit `confirm_experimental` (or an
  authorized retry) which re-verifies the trust floor, evidence and authority,
  requires the fence row to match the record operation and be `started`,
  CAS-publishes only the confirmed Head record, and makes its only SQLite
  write the fence-state update to `confirmed`; it never writes the floor,
  activation/current/request evidence rows or signs. Only `inspect_readonly`
  is completely read-only. A pending fence without committed SQLite rows
  (including a crash after `accept` before commit) is reported as
  `activation outcome unconfirmed` and never retried. Any publish error or
  unknown outcome leaves the durable `started` fence in place, so a fresh
  attempt is refused with `activation outcome uncertain` even when the Head
  still appears approved; it is never treated as success. Activation,
  confirmation and read-only inspection require the fence row to match the
  Head record's operation and phase (`started` for pending; `started` or
  `confirmed` for confirmed); a missing row, wrong operation or illegal state
  is rejected.
- Hardened record verification rejects non-18-key records, wrong phases or
  `pending_digest` shapes, operation/package/output/capabilities mismatches,
  request source or digest mismatch, missing candidate/activation/marker rows,
  activation identity mismatch, wrong current request/package/build, stale
  floor or other unresolved conversation work, and requires a confirmed record
  to fetch its exact pending predecessor by digest, check its hash, version
  adjacency and every shared field. Default `require_nonconversation_request`
  and default reopen now reject any app with an `experimental_activations` row,
  so an unconfirmed experimental activation cannot be bypassed by an ordinary
  version change or ordinary reopen/start. Default conversation
  preview/prepare/resume remain closed in both feature builds.

## Executed results

- [Default build](observed/default.log): builder/signer isolation ran first
  (`signed=false`, `keys_persisted=false`, 3 packages signed); the builder
  child only copies the reused pre-generated bundle/capabilities as unsigned
  output (no compilation), and the signer child signs in its own memory; one
  test passed, none ignored. Conversation preview/prepare/resume were denied, a synthetic
  committed marker refused default reopen and start, and ordinary preview and
  resume were refused with `protected activation requires recovery`.
- [Experimental build](observed/experimental.log): one test passed, none
  ignored. It covers: default conversation APIs denied; happy activation with
  publish log `approved(v1) -> activation_pending(v2) -> confirmed(v3)`,
  activation rows = 1, floor = 2, fence `confirmed`, idempotent
  activate/confirm returning `changed=false` with no new publishes; an
  `inspect_busy` attempt while the host holds the exclusive lock was refused
  with `installation busy`; a separate page process verified and executed the
  source from the actual `prepared.package` (not a separate job file) in real
  NSH Headless, restored the local title and non-default input, dragged
  `Equal weights` to equal weights, recorded one healthy startup and denied the
  signer-only sentinel read. Pending/confirmed read-back and the read-only
  inspection ran while the installation and Head trees were chmod `0444/0555`;
  the child succeeded, returned the exact Head pointer digest, logged its own
  PID plus the Head version and digest (those `INSPECT_` lines are forwarded
  into the final log), and both trees hashed identically before and after.
- Lost-receipt cases: a child exiting 73 right after the SQLite commit left
  committed pending evidence (`inspect` reported `PendingCommitted`, fence
  `started`, protected reopen/start refused with `activation outcome
  unconfirmed`, startup attempts stayed 0); a fresh authorized `confirm`
  published only the confirmed record, marked the fence `confirmed`, and
  protected reopen then succeeded. A retry of activation on the same state
  reconciled once (`changed=false`, one pending and one confirmed publish, one
  activation row). A child exiting 72 after the trust `accept` but before commit
  left floor 2 with base SQLite and a pending Head; inspect, activate retry,
  confirm and start all failed closed, traffic produced no new publish and no
  activation row. A confirmed publish that wrote then returned `Unknown` was
  verified as `Confirmed` by an independent read-only process and reopened
  without any second publish.
- Fault controls: pending CAS conflict (competing Head v2, floor 1, activation
  0); confirm CAS conflict (committed pending, activation 1, no confirmed
  record); pending publish written-then-unknown (no activation, no republish);
  pending publish unknown-without-write now remains blocked by the durable
  `started` fence on a later attempt and does not republish or activate;
  confirm publish failures before any write (`unavailable` and `unknown-nowrite`)
  preserve the committed pending state, remain readable as `PendingCommitted`,
  and an explicit later confirm succeeds exactly once; torn confirmation
  (mutated `pending_digest`, host rejected re-read, pending binding rejected by
  inspect/reopen/confirm/start, startup attempts 0); torn binding where the
  confirmed record points at the approved predecessor (rejected as pending
  record mismatch); removing the exact pending record or the candidate or the
  activation row, or tampering the SQLite marker, blocked gate or identity,
  was rejected by inspect/reopen/confirm/start with attempts 0.
  Missing/mismatched cases (`missing-request`, `missing-candidate`,
  `missing-intent`, `unclaimed-request`, `other-unresolved`,
  `wrong-base-current`, `unexpected-floor`, `missing-head`,
  `head-scope-mismatch`, `head-operation-mismatch`,
  `head-output-mismatch`, `head-torn-pending-digest`, wrong attestation,
  revoked ticket) each left the publish log at provision only and activation 0.
  Fence tampering on a committed pending state (state `confirmed` before
  confirmation, illegal state `bogus`, wrong operation digest, and deleted row)
  was rejected by inspect/confirm/activate with `activation attempt mismatch`
  or `activation attempt missing`, with no republish and no additional
  activation (the existing activation row stayed 1 and current build 2),
  startup attempts 0; restoring the exact `started` row let one explicit
  confirm succeed and be read back as `Confirmed`.
  The signer report, public artifacts and signer PID were unchanged at the end
  (`no_resign=true`).
- [Shared library default](observed/shared.log) and
  [experimental feature](observed/shared-experimental.log): 17 passed, 5
  fixture-dependent tests ignored each. The previous fixture regression passed
  in both [default](observed/aff-default.log) and
  [experimental](observed/aff-experimental.log) builds after adding
  `read_record` to its test Head (1 passed each).
- [Binary inspection](observed/binary.txt) lists direct dynamic libraries only
  (system SQLite, IOSurface, CoreFoundation, Objective-C runtime, Foundation,
  Security, iconv, libSystem), the executable hash and the Cargo.lock hash; it
  is not a complete transitive audit. The existing `rust-objcopy` missing
  `libLLVM.dylib` and linker compact-unwind warnings were printed; all reported
  executions passed.

## Retained failures and corrections

- [First new-test run](observed/failure-base-identity-mismatch.log) failed with
  `protected base mismatch`: the base-state check compared the stored
  `VerifiedPackage.sha256` identity to the raw package-byte digest. Fixed by
  verifying the base package against the trust floor and comparing its
  identity/build separately from the raw package digest.
- [Next run](observed/failure-test-head-double-hash.log) failed with
  `pending record unavailable`: the new test Head stored records under a
  double-hashed filename. The [aff0 fixture](observed/failure-aff0-double-hash.log)
  hit the same `record-<digest>` convention mismatch in its new `read_record`
  because its `stage_head` already used the double-hashed name. The new test
  Head now uses `record-<sha256(raw)>`; the aff0 adapter matches its existing
  staging convention. The production verifier correctly refused the unavailable
  predecessor in both cases.
- [Read-only retry](observed/failure-readonly-restore.log) failed with
  `Permission denied`: the test tried to restore chmod modes from metadata that
  was already read-only. Fixed by capturing original modes before making the
  installation and Head trees read-only. Later additions to the test matrix
  also needed expectation fixes (the confirm-error branch now prints the
  host-blocked marker; missing-row scenarios were moved from a pending to a
  confirmed Head so the row check is reached rather than the earlier phase
  refusal; the new fence-tamper scenario first asserted activation 0 although
  the committed-pending crash point already has activation 1/current build 2,
  so it now asserts the committed state plus startup attempts 0 and no
  republish). All of these passed on the final run.

## Reproduce

With the existing offline Cargo cache, fixed local NSH sources and the prior
synthetic model fixture present:

```sh
cd /Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08
PAWKO_CARGO_HOME="$PWD/build/task-f77315418bd4-cargo" \
  personal/evidence/task-80615a95d31b/run.sh /private/tmp/pawko-act-new-results
```

The output path must not exist. The wrapper verifies the reused `bundle-1.js`,
`capabilities.json` and generated revision bundle SHA-256 values, runs Cargo
locked/offline under `sandbox-exec` denying remote IP networking and
Java-family tool execution, and records the default, experimental, shared
library (both feature sets) and prior fixture regression logs. It does not use
a model, a real device, real credentials or a platform trust service.

## Remaining boundaries

Nothing here is a production trust anchor: the Head is a test file store that
uses a test-only lock file to serialize its compare-and-replace, but has no
platform-protected monotonic/rollback resistance or real multi-host atomic CAS.
The prior aff0 fixture predates `experimental_attempts`; protected
reopen/start verification remains compatible with that fixture (no fence row
required there), while the new read-only inspection, confirmation and
activation paths require the exact fence row. That allowance is for the test
fixture only, not a production migration.
The headless page and host still share cooperating test processes, the read-only
inspector's shared flock is advisory, and the signer keeps ephemeral keys only
in its own child memory (no key files are created and builder/page probes cannot
read a mode-0000 sentinel; this is not an OS sandbox proof of key isolation).
Real credentials and user/device authorization, a controlled production signer
and build attestation, platform-protected Head and clock, power loss or
filesystem reorder, multi-device pairing, formal dynamic package loading and
cross-device personal input remain unimplemented or unverified. Unknown
outcomes deliberately block rather than complete or roll back; the trust store
lives outside SQLite, and a crash between its update and the SQLite commit
leaves a blocked installation with no implemented forward-recovery procedure.
The durable uncertainty fence also blocks fresh activation retries after an
unknown outcome and has no operator clearing procedure, and the conservative
marker checks block later ordinary upgrades for an app that has any
experimental activation row. No publishing, pushing or merging occurred.
