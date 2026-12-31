# N08: unknown build result and a fail-closed host boundary

Base `e8f17f1`; prior cross-process lost-receipt evidence is [task 3e](../task-3e584a018c3b/RESULTS.md). Its real isolated builder exited after creating an unsigned output and before its receipt, but `reconciled.json`, `synthetic-approval` and the subsequent signing decision were test orchestration, not a protected Rust host decision. The Rust `conversation::claim` persists `chat_claimed` before dispatch and refuses duplicate claim, but the old `preview_candidate` only checked that a request existed and that the signed package matched the caller-supplied digest and approved capabilities. It did not bind the candidate to the original request or an independently verified build result. `prepare_recovery` and `resume_recovery` trusted the stored candidate and simulated authorization, with no such binding.

In a two-process synthetic same-installation probe, the first process starts the actual signed build-1 NSH Headless page, preserves its non-default inputs, changes the local title, queues and claims one conversation request, then exits with no build-result receipt or approval. The second process does not redeliver the claim. A separately pre-signed build-2 fixture is used as a negative control, not represented as the output of a real lost-receipt builder. On the original code the signed candidate was accepted by `preview_candidate` despite the absent result and approval, so the expected-denial assertion failed ([baseline](observed/baseline.txt)). This establishes an actual host-boundary gap, not merely a missing test marker.

## Conservative correction and verification

`personal/shared/src/recovery.rs` now checks that the persistent request exists and its source matches its recorded digest in the same transaction. It rejects conversation requests at **all three** candidate preview, approval-intent preparation and activation/resumption boundaries until an independently protected build-result authority exists. While any conversation request is pending or claimed, it also blocks version changes under a different request ID for the same app; this intentionally restricts unrelated version changes for that app until a trustworthy resolution path exists. The check also identifies an already-enabled conversation request by its source, so an old conversation request cannot bypass it merely by changing its ordinary status to enabled. It deliberately leaves existing verified views reopenable; unrelated built-in/non-conversation version recovery is retained.

After the change the same two-process probe rejects the valid signed candidate at all three boundaries, detects a missing request and a source/digest mismatch, and also refuses prepare/resume after a synthetic test directly inserts a candidate and intent. The test also tries a different built-in request ID for the same app and observes that all three boundaries reject it. The test restores its deliberately corrupted synthetic record, observes no duplicate claim and no new activation, and reopens the old real Headless page with its title and inputs intact ([fixed output](observed/fixed.txt)). The prior three-process built-in recovery remains passing ([regression](observed/builtin-regression.txt)); `cargo test --offline --locked` for the shared crate passed with 16 unit tests and 6 replay-anchor integration tests, while 6 fixture-dependent tests remained ignored ([summary](observed/shared.txt)). No global authority or revocation policy was relaxed.

## Important incomplete boundaries

This is a **deny-by-default containment**, not the requested completed positive path. Even after a result is reconciled and approval is explicitly simulated, conversation candidate preview/enable currently remains blocked; the older [lost-receipt positive evidence](../task-3e584a018c3b/RESULTS.md) describes its then-current test-only workflow and is not evidence that the new host boundary can enable it. No actual personal production signing service is present: the observed N08 test and the two fixture signers call `nsh_package::build` directly with test keys. Consequently this change cannot prevent an independent holder of a signing key from signing; no claim is made that missing or inconsistent results are blocked at a production signing boundary.

`auth_replay::ReplayAnchor` protects a ledger of authentication request IDs, not the build result, original conversation request, signing decision or user approval; it cannot be reused as evidence for those without a new protected binding. The same-app pending check and database digest detect the tested alternate request and missing/mismatched rows but are not an independent trusted anchor: an actor able to rewrite the complete DB and its hashes or roll it back is outside this check. A complete positive path needs a platform-protected, rollback-resistant record binding installation/user, request identity and digest, base package, verified builder output digest and exact approval; signing keys must remain behind a trusted signer that checks the same record, and preview/prepare/resume must verify that binding under the host's serialized gate. Uncertain or torn updates need fail-closed reconciliation. No ordinary test file is treated as that protection.

The real builder's lost-success-receipt sequence was previously exercised by task 3e; this new two-process negative check simulates the unknown state and does not rerun that builder, prove an actual platform approval, or cover hostile whole-database rollback. Formal dynamic loading and cross-device personal input remain disabled; real device, platform signer and protected storage remain unverified.

## Reproduce

Requires the existing offline Cargo cache, local NSH sources and fixed synthetic bundles described in [the replay prerequisites](../task-4fa6a0097dd9/RESULTS.md). Use fresh canonical absolute paths:

```sh
export PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo
PAWKO_REPLAY_TARGET=/private/tmp/pawko-e33-target personal/evidence/task-e33b5e0ecbe3/run.sh /private/tmp/pawko-e33-new
```

The wrapper invokes two separate native test processes against one isolated installation. It compiles with locked offline Cargo, denies IP networking and Java tools, and runs the tests in the existing restricted process/file sandbox. [Binary architecture, direct libraries and lock digests](observed/binary.txt) are a limited artifact check, not an entire dependency audit. For shared tests:

```sh
CARGO_HOME="$PAWKO_CARGO_HOME" CARGO_TARGET_DIR=/private/tmp/pawko-e33-target \
 RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc \
 PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin \
 /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' \
 cargo test --offline --locked --manifest-path personal/shared/Cargo.toml
```
