# N08 protected reopen and startup: isolated fixture

Base `0c05b87`. The default recovery path rejects a conversation candidate or a version with an experimental activation marker. The new `experimental-build-activation` feature is off by default; only `ExclusiveHost` exposes its protected reopen/start methods, and those call the existing version checks under the installation lock. They re-read an independent Head and check the same installation, user, device, page, request and raw request digest, baseline, signed package and source/capabilities digests, current authorization, certificate time, trust floor, committed activation and matching operation/pending digest; startup repeats the check in its transaction.

This is a **reopen/start fixture**, not a real activation test. The test uses the existing successful model-generated bundle and the existing offline package-generation pattern, creating ephemeral test keys and current certificates without repeating inference. It first installs and reopens an ordinary version via the real personal recovery methods. It then directly inserts a synthetic conversation request, candidate, activation, current version and operation marker in one SQLite commit, advances the test trust floor, and constructs matching pending and confirmed Head fixtures. Consequently it does not prove that an actual activation transaction wrote those rows, that signing was protected, or that the confirmed Head came from a verified production reconciliation.

The Head adapter reads a separate file-backed version/digest pointer and separately staged record; it is a test substitute, not platform-protected or rollback-resistant storage, and fixture transitions are not a CAS test. No Head or key is supplied by the NSH page. The fixture records simulate an already verified approval; the candidate is independently verified against the freshly generated test root, the current certificate window and the explicitly supplied synthetic capability approval. The tests do not establish a production approval or signer implementation.

## Executed results

- [Default build](observed/default.log), one targeted test passed, none ignored: ordinary version reopened; an experimental committed candidate was refused by both ordinary reopen and start with pending and confirmed fixtures. Altering the request source while preserving the marker still refused ordinary reopen.
- [Experimental build](observed/experimental.log), one targeted test passed, none ignored: ordinary version reopened; pending Head refused both protected reopen and protected start. Missing or mismatched Head, a wrong package digest, mismatched SQLite operation marker and revoked authorization were refused; the test checked zero startup attempts before the positive control.
- The same signed candidate with a matching confirmed fixture passed the host checks, started the real NSH Headless engine and real HostChannel, read the saved non-default inputs through the page, and the test read the preserved local title and inputs from the host after open. The actual `Equal weights` slider was dragged and the host subsequently read equal weights. SQLite recorded one healthy startup and retained the same candidate package. Local title is read from the host draft, not asserted as visible text in the page.
- [Shared library](observed/shared.log): 17 passed, 5 fixture-dependent tests ignored. This is not a full device or production suite. The actual run recorded a currently valid one-hour synthetic certificate; it will expire, and the test generates a new root and certificates on every run without changing the clock.

The first compilation failed with [an uninferred closure parameter type](observed/initial-compile-failure.log), fixed by specifying `u64`. The first runnable attempt failed with [`trust state missing`](observed/initial-trust-failure.log); the existing synthetic bootstrap-app initialization fixed that setup. The next failed with [`startup owner stale`](observed/startup-ticket-failure.log), and a subsequent page displayed [`Open denied`](observed/hostcall-failure.log); the test now issues view tickets after the startup lease and in its exact page/task scope. These failures are retained rather than counted as passes.

## Reproduce

With the existing offline Cargo cache, fixed local NSH source and synthetic prior fixture available:

```sh
cd /tmp/pawko-task-4fa6a0097dd9
PAWKO_AFF_TARGET=/private/tmp/pawko-aff-new-target \
  personal/evidence/task-aff0e45e482c/run.sh /private/tmp/pawko-aff-new-results
```

The output path must not exist; it contains the synthetic installations and logs. The wrapper denies remote IP networking and execution of Java-family tools with `sandbox-exec`, runs Cargo locked/offline and executes the two targeted tests and the shared library test. [Binary inspection](observed/binary.txt) lists direct dynamic libraries only; it is not a complete transitive audit. The build printed `rust-objcopy` missing `libLLVM.dylib` and linker unwind warnings but all reported test executions completed successfully.

## Remaining boundaries

The independent-process commit-after-lost-receipt reconciliation, actual personal-host activation transaction, pending-record publication, CAS conflicts and torn confirmation remain the next task. This fixture cannot prove those properties or prevent database/Head rollback by an adversary; a platform-protected anchor, controlled signer and authenticated platform authorization remain unimplemented. Formal dynamic loading, cross-device personal inputs, real devices and real audio remain off or untested. The original worktree, previous handoff materials and the prior `/tmp/pawko-951-target` were left untouched; no publishing, pushing or merging occurred.
