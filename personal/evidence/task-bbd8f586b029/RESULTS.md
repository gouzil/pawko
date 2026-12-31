# Protected migration and independent replay anchor

Based on `948c31b805f19afca1cd2b7b3e1804d352992c41`. The experimental personal Rust API now requires a trusted `ReplayAnchor` on every `claim_auth_request`; the earlier three-argument API is replaced. A separate explicit `migrate_auth_replay` call requires an `auth.migrate` ticket and an independently authenticated `Legacy` anchor record containing the complete reconciled prior `(user, app, request)` history. A trusted host must hold the installation gate, bind that record to the installation and provide evidence that the history is complete; an empty list is appropriate only if protected state proves there was no prior history.

Migration creates the missing ledger or preserves the existing `948c31b` ledger, adds protected prior IDs, computes the ordered ledger digest, and asks the external anchor to atomically compare and advance before SQLite commits. It is never inferred from a missing table. Normal claims compare the full current ledger digest to the external `Active` anchor under the SQLite immediate transaction, reserve a new ID, then advance the anchor before commit. A duplicate returns false; a missing or mismatched ledger, missing anchor, invalid protected history, unauthorized migration or failed write rejects. Any uncertain external update requires reconciliation and keeps claims disabled; if the anchor advanced but SQLite rolled back, the mismatch blocks both old and new IDs. Hashing the whole ledger is linear in the number of request IDs.

The platform `ReplayAnchor` implementation must authenticate and bind its record to the same installation, store it independently of SQLite, offer atomic durable compare-and-advance, prevent rollback of that record, and keep the trusted history complete. The supplied `FileAnchor` is **only a synthetic separate-file fixture**, not an OS-protected store, a monotonic hardware anchor or a secure implementation against an adversary able to roll back both files. If the platform cannot establish that trusted state or reconcile an uncertain write, the feature must stay disabled. This applies to the authentication request ledger; it is not a new protected version-floor implementation.

## Observed

- A simulated legacy installation with its table removed refused claims before explicit migration. Migration from the separate fixture anchor restored a prior processed request; that request was refused, and a new request was accepted. A separate case preserved both a pre-existing `948c31b` ledger entry and an independently supplied prior ID.
- After a further successful request, the test replaced the entire SQLite file with an older snapshot while keeping the separate anchor at its newer state. Both the rolled-back old request and a new attempt failed with `auth replay anchor mismatch`; an active anchor also refused re-migration. The fixture models the separation and failure mode; real platform anti-rollback remains unverified.
- Missing or invalid protected history, failure before an anchor write, and an anchor write that succeeds but returns an error all left migration blocked. A simulated uncertain anchor advance during a claim left the anchor ahead of SQLite, and both repeat and different requests were denied. A missing table with an active anchor could not be recreated through migration.
- Two concurrent instances produced one successful and one duplicate claim; malformed IDs, revoked tickets, injected SQLite insertion failure and missing ledger failed closed. The prior simulated four-way authentication and separate-process crash/replay test was updated to pass the synthetic external anchor.
- Offline, IP-denied tests: anchored replay integration 6/6, shared mock/personal composition 2/2, and personal library 16 passed with 5 fixture-dependent tests ignored. No model, Java/JNI, real permissions, original installation or production data was used.

## Reproduce

Requires fixed shared commit `f2d4396` and the prepared local Cargo cache:

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-e5a64a8617dd/run.sh
```

The runner makes a disposable copy of the shared test source and uses the existing fixed consumer lock. It deletes its own extracted source, target and test installations on exit. The two temporary log files created for this task were removed; the prior read-only Android handoff and reproducibility material remain available. Formal dynamic loading and personal-input cross-device transfer remain disabled.
