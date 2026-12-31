# N06 / P09: isolated startup failure and version recovery

Base `6499e65`; synthetic user, test root, separate installations and synthetic inputs only. Reproduce from repository root with a **new** absolute output directory:

```sh
personal/evidence/task-baf4e3c74ea9/run.sh "$PWD/build/n06-startup-new"
```

The script requires the previously prepared local NSH 0.11.1 tool at `/tmp/pawko-nsh-v08-100/linux/nsh`, TypeScript at `/tmp/pawko-nsh-v08-100/typescript-linux-arm64`, and local Docker image `bbf0c3acf77c`. It runs NSH check, three fixture tests and build in a non-root, read-only, no-network container; all three tests passed. It uses the absolute native rustup toolchain, disabled wrappers and an independent target for the Rust test. No keys or packages are committed. The first attempt omitted `page.tsx` and failed type checking; the corrected script includes it.

The Rust integration creates a new test root and signed versions 1, 2 and 3 from the checked **handwritten fixture**, runs the official verifier, advances its test antirollback floor, and simulates host approval and startup outcomes. It does not execute the signed package or establish platform system permissions. The prior verification-only path was confirmed to reopen version 2 after an unrecorded synthetic startup failure: signature verification alone cannot establish health.

- Before upgrade, candidate network and synthetic ledger-read capability additions were each rejected; version 1 and the hand-entered 30001 cents / weights 5,6,7 remained readable. No network or ledger operation was attempted; this is policy rejection, not observation of an OS network sandbox.
- After separately approving version 2 and revoking `ledger.read`, a child recorded `Failed`, or exited after delivery before a result (`Unconfirmed`). A test SQLite trigger also forced the failure-receipt write to fail, leaving `Unconfirmed`. On reopen, each state refused two opens and a further start; inputs remained intact, revoked authority remained denied and the official floor stayed at 2. Version 1 failed official verification.
- Another trigger forced the pre-delivery marker insert to fail: no package was handed to the synthetic launcher and no delivery marker was created. Because the failed write left no durable marker, a restart sees `Eligible`; the platform must retain an independent fail-closed gate and reconcile rather than interpret it as a successful or safe start. This is an explicit unresolved platform protection requirement.
- In the first three cases and a separate late-receipt case, a separately approved version 3 built from the same previously checked fixture advanced the floor to 3. A synthetic healthy receipt enabled reopening, preserved input, and repeated recovery left exactly one activation. A late version-2 failure receipt could not affect version 3. This is a higher signed build, not direct rollback to version 1 or proof of a real UI startup.

The existing 21 shared Rust tests also passed offline with the original fixture path and isolated target. The test records child-process exit and injected SQLite failures; the package launch and healthy/failure reports are synthetic. Android and Mac host integration, system authorization, protected storage/independent gate, actual view termination, lifecycle listener cleanup and real-device behavior remain unverified. N06 and P09 are not declared complete; formal dynamic loading and personal-data transfer remain disabled.
