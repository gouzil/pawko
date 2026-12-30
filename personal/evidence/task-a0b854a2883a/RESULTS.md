# N08 controlled forward recovery and explicit fence clearing

Base `c2b783a`. This remains an offline synthetic test with ephemeral test keys,
a file-backed test Head substitute, a test-only append-only acceptance log and
synthetic approvals; it is not production enablement. Default blocking, formal
dynamic loading and cross-device personal input remain closed.

## What this change adds

- `experimental_activation::ActivationHead` gains a default-deny negative proof
  method `prove_no_accepted_publication(user, device, installation,
  approved_version, approved_digest, operation) -> Box<dyn ActivationHeadProof>`.
  The returned guard must hold its publication exclusion through the caller's
  commit and `ActivationHeadProof::check` must re-verify that no pending or
  confirmed publication derived from the exact approved predecessor/operation
  was accepted or can still complete. Adapters that do not override the method
  return `head proof unsupported`, so clearing fails closed by default.
- `ExclusiveHost::recover_experimental` (crate-private `Service` method under
  the same installation lock) classifies one read-only SQLite snapshot plus
  the independent Head record before acting:
  - a verified `confirmed` Head whose committed activation, marker, request,
    current/candidate rows, trust floor and adjacent pending record all match
    only advances a matching `started` fence to `confirmed` (no Head publish,
    trust write, activation write or signing); an already-confirmed fence is an
    idempotent no-op;
  - a verified committed `pending` state goes through the existing explicit
    `confirm_experimental` path, publishing only the adjacent `confirmed`
    record and marking the fence;
  - uncommitted, missing, tampered or conflicting evidence returns an explicit
    error (`activation uncommitted: ...`, `activation evidence conflict: ...`,
    `activation attempt mismatch/missing`, `protected head unavailable`, ...)
    without publishing pending, accepting trust, signing or enabling.
- Ordinary `activate_experimental` retries no longer perform implicit recovery:
  a committed pending state returns `explicit confirmation required` without
  publishing the confirmation record, and a confirmed Head with a `started`
  fence returns the same error without advancing the fence. Only explicit
  confirmation or the recovery entry completes that transition.
- `ExclusiveHost::clear_experimental_fence` requires a dedicated
  `version.clear_activation_fence` ticket bound to the request task and app
  (not `version.enable`). In one IMMEDIATE transaction it checks authority,
  the original approved binding (`verify_approved`: installation/user/device/
  page/app/request/package/operation, claimed request, candidate, base current
  version, original trust floor, no activation/marker/other unresolved work),
  exact matching intent, and a `started` fence matching the approved operation.
  It then acquires the Head negative-proof guard, conditionally deletes exactly
  one fence row, marks `experimental_fence_history` `cleared`, inserts an
  immutable audit row into `experimental_fence_audit` (`user, app, request,
  operation, previous_state, approved_version, approved_digest,
  authorization_action, authorization_page, task, authority_generation`) and
  requires the insert to affect exactly one row, rechecks authority and proof,
  and commits atomically. Audit insertion happens after deletion, so an audit
  failure (including a trigger that ignores the insert) rolls the deletion and
  history transition back. Update/delete triggers reject later audit mutation.
  Clearing changes no trust floor, Head record, activation/marker/current/
  request/candidate/intent row, signs nothing and enables nothing. Fence
  creation records `experimental_fence_history` as `fenced`; a missing fence
  row without the audited `cleared` history transition is rejected by
  `activate_experimental` as `activation fence missing`, so deleting the fence
  row does not silently become a fresh attempt. Protected reopen/start also
  check the matching fence when the attempts table exists (the legacy aff0
  fixture predates that table and remains compatible).
- Default paths now distinguish durable evidence without trusting SQLite as
  independent confirmation: `experimental_evidence` classifies marker plus
  fence as `Confirmed` only when a matching confirmed fence exists for the
  marker operation and no non-confirmed fence remains for the app. Ordinary
  preview/prepare/resume still block confirmed activations with
  `confirmed experimental activation requires protected upgrade` and
  reopen/start with `confirmed experimental activation requires protected
  reopen`; unconfirmed or fence-only evidence keeps `protected activation
  requires recovery` / `protected reopen required`. This remains a documented
  block, not an ordinary upgrade handoff: default entry points have no
  independent Head capability and cannot safely prove confirmation from a
  local `confirmed` flag alone.
- The test Head implements the proof using an append-only `accepted.log` seeded
  at approval, verifies every accepted record and the approved pointer, scans
  for orphan/staged records beyond the approved predecessor, and holds the
  test `cas.lock` until the proof guard drops. Fault modes cover unavailable
  proof, default-deny adapters, pointer rollback, missing historical record
  and a concurrent pointer change injected during the clear commit window.

## Executed results

- [Default build](observed/default.log): one test passed, none ignored. Builder
  and signer isolation still ran (`packages_signed=3`, `keys_persisted=false`,
  `signed=false`); conversation preview/prepare/resume were denied, the
  synthetic marker fixture refused default reopen/start, and ordinary change
  was denied.
- [Experimental build](observed/experimental.log): one test passed, none
  ignored (about 8.3s). It retains the previous activation, lost-receipt,
  inspection, CAS, torn-binding, tamper, mismatch, Headless page and signer
  report controls, plus:
  - confirmed recovery: after an unknown confirm write, ordinary `activate`
    retry returned `explicit confirmation required`; recovery returned
    `Confirmed` with `fence_changed=true` and no publish, no Head/trust tree
    change, no activation change and no audit row; a second recovery returned
    `fence_changed=false`;
  - committed pending recovery: after a post-commit crash, ordinary `activate`
    retry returned `explicit confirmation required` with the publish log still
    at pending only; `recover` returned `PendingConfirmed changed=true`,
    published exactly one adjacent confirmed record, and marked the fence;
  - uncommitted approved state (unknown pending write without write): recovery
    returned `activation uncommitted: approved head with started fence` with no
    publish; valid explicit clear wrote one audit row, removed only the fence,
    kept floor 1/Head/trust trees/activation 0/request `chat_claimed`/intent,
    and a subsequent single authorized activation published pending+confirmed
    and enabled build 2 (audit row preserved, and direct UPDATE/DELETE on the
    audit table were rejected by the immutability triggers);
  - uncommitted pending state (unknown pending write with write): recovery
    returned `activation uncommitted: pending head without committed
    activation`; clear was denied by the pending Head phase; no publish or
    activation occurred;
  - missing Head: recovery and clear both returned `protected head unavailable`
    with fence preserved and no publish;
  - trust-ahead crash (crash after trust `accept`, before SQLite commit):
    recovery returned `activation evidence conflict: protected base mismatch`
    and clear was denied; floor stayed 2, SQLite stayed base, no publish;
  - SQLite-ahead/trust-behind (explicitly simulated by restoring the pre-
    activation trust directory after a successful activation): recovery
    returned `activation evidence conflict: protected activation mismatch`
    and clear was denied; trust stayed 1, activation stayed 1, no publish;
  - clearing negative proof: pointer rollback with retained accepted log
    returned `head proof publication accepted`; deleting the referenced pending
    record then returned `head proof history missing`; `fault-proof` returned
    `head proof unavailable`; a default-deny `NoProofHead` returned `head proof
    unsupported`; a hook verified `cas.lock` was held during commit, changed
    the Head pointer, and the post-hook proof check returned `head proof
    pointer mismatch` with fence and audit rolled back;
  - audit failure: a `BEFORE INSERT` trigger on `experimental_fence_audit`
    made clear fail after deletion; the fence remained `started`, audit rows
    stayed 0, publish count stayed 2, activation stayed 0 and floor stayed 1;
  - clear authorization: `version.enable` as wrong action, revoked clear
    ticket and wrong task scope were denied (`stale or denied` /
    `clear scope mismatch`); recovery with a wrong action ticket was denied;
    fence/audit/publish/activation stayed unchanged;
  - torn pending record: a `torn-pending` publish (non-null `pending_digest`)
    failed activation with `pending head mismatch`, inspect with `activation
    evidence unavailable`, recovery with `protected record invalid` and clear
    with `activation outcome unconfirmed`; no publish/activation/trust change;
  - audit-ignore failure: a `BEFORE INSERT` trigger using `RAISE(IGNORE)`
    made the audit insert affect zero rows; clear returned `activation audit
    failed: no audit row inserted` and rolled back fence/history changes;
  - fence tampering: committed-pending tampering (premature confirmed, bogus
    state, wrong operation, deleted row) was rejected by inspect, confirm,
    activate, recovery and clear as applicable with no republish and no audit;
    approved-state tampering was rejected by recovery and clear with
    `activation attempt mismatch`/`activation attempt missing`, and after
    deleting the fence row an ordinary activation retry was rejected with
    `activation fence missing`; restoring the exact started row allowed clear
    with one audit row; confirmed-state fence tampering (bogus, wrong
    operation, missing) was rejected by protected reopen/start, recovery and
    inspect with `activation attempt mismatch`/`activation attempt missing`,
    and restoring the confirmed row allowed protected reopen;
  - confirmed vs unconfirmed ordinary upgrade boundary: the confirmed happy
    state returned the distinct `confirmed experimental activation requires
    protected upgrade` / `... protected reopen` errors and remained blocked;
    the unconfirmed committed-pending state returned `protected activation
    requires recovery` / `protected reopen required` and remained blocked.
  - Signer report, public artifacts and signer PID were unchanged at the end
    (`no_resign=true`); all prior mismatch cases still left publish count at
    provision only and activation 0.
- [Shared library default](observed/shared.log) and
  [experimental feature](observed/shared-experimental.log): 17 passed, 5
  fixture-dependent tests ignored each. The prior aff0 fixture passed in
  [default](observed/aff-default.log) and
  [experimental](observed/aff-experimental.log) builds (1 passed each); its
  Head uses the default-deny proof and never invokes clearing.
- [Binary inspection](observed/binary.txt) lists direct dynamic libraries,
  executable hash and Cargo.lock hash only (not a transitive audit). The
  existing `rust-objcopy` missing `libLLVM.dylib` and linker compact-unwind
  warnings were printed; every reported test passed.

## Retained failure comparisons and corrections

- The previous task's retained failure logs remain in
  `personal/evidence/task-80615a95d31b/observed/` (base identity mismatch,
  test-Head double-hash, aff0 double-hash and read-only mode restore); the new
  experimental log retains all of those negative controls in the expanded
  matrix.
- During this task the fixed fixture directory was absent when the first local
  run started; `bundle-1.js` and `capabilities.json` were restored at the
  original fixed path from prior hash-verified public copies and rechecked
  against the run-script hashes.
- Initial test expectations were corrected for the new explicit behavior:
  confirmed ordinary reopen/start and ordinary-change checks now expect the
  distinct `confirmed experimental activation requires ...` reasons, the
  lost-receipt retry scenario expects `explicit confirmation required` followed
  by explicit recovery instead of an implicit activation retry, and the torn
  pending inspect check expects the earlier `activation evidence unavailable`
  from the missing marker table rather than the later record-shape error. The
  first direct run also failed the fixture-existence assertion before these
  fixes; the final six-group wrapper run exited 0 with `ACT_RETEST_OK`.

## Final review of f62b2a9

The [fresh offline run](observed/recheck.log) passed all six groups with the
same counts and skips above. The original logs and binary inspection remain
the baseline. Two confirmed calls previously checked only the change flag,
the repeated recovery omitted build, and substring matching could confuse
`digest` with `pending_digest`. All five successful recovery calls now
require one exact result line. Version and digest come from the independently
hashed confirmed Head, build 2 and pending digest from the SQLite marker,
and the Head must reference that same pending digest. The repeated call
returns identical fields and `fence_changed=false` (idempotent).

## Reproduce

```sh
cd /Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08
PAWKO_CARGO_HOME="$PWD/build/task-f77315418bd4-cargo" \
  personal/evidence/task-a0b854a2883a/run.sh /private/tmp/pawko-a0-new-results
```

The output path must not exist. The wrapper verifies the reused `bundle-1.js`,
`capabilities.json` and generated revision bundle SHA-256 values, runs Cargo
locked/offline under `sandbox-exec` denying remote IP networking and
Java-family tool execution, and records the new default/experimental tests,
shared library both feature sets and both prior aff0 fixture builds. It does
not use a model, a real device, real credentials or a platform trust service.

## Remaining boundaries

Nothing here is a production trust anchor: the Head is a test file store with a
test-only `cas.lock` and `accepted.log`, not platform-protected monotonic or
rollback-resistant storage. The negative proof is therefore a synthetic
demonstration of the interface contract; a production Head must supply its own
exclusion and durable history proof. Clearing is intentionally narrow: it only
accepts a verified approved base state with a matching started fence, exact
intent, matching fence-history state, no accepted pending/confirmed Head
history and no committed activation (a pre-history fence is rejected as
`activation fence history missing`);
tampered fences, pending/confirmed Heads, trust-floor conflicts, missing history
and unknown proof remain blocked with no automatic retry, rollback, re-signing
or re-enabling. Ordinary upgrades after a confirmed experimental activation
remain deliberately blocked because default entry points cannot consult the
independent Head and no protected upgrade handoff exists; the distinct error
states this reason. The default-path distinction itself depends on the durable
local marker/fence rows: an attacker able to erase both the marker and fence
rows from SQLite is indistinguishable from an app with no experimental history,
because default paths intentionally have no independent Head evidence. Real
credentials and user/device authorization, a controlled
production signer and build attestation, platform-protected Head and clock,
power loss or filesystem reorder, multi-device pairing, formal dynamic package
loading and cross-device personal input remain unimplemented or unverified. No
publishing, pushing or merging occurred.
