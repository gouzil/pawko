# P05 personal host: synthetic memory replacement and recovery

This test uses personal commit `b889a5dca7fc04357a5b284fb4a2f9ca57694b9d` and an extracted, blob-verified shared album snapshot at `950cd0b918169e6ed9a0352ac88a6a9c036c89de`, which contains the earlier in-memory contract `398d51b7a1b8f83dcedb6ed9b2847da5ca1ee211`. It enables the shared `experimental-memory` feature only in an isolated offline test build. The synthetic personal `ExclusiveHost` holds its installation lock and runs the actual shared Rust memory `DurableMemory`, `Candidates` and `AnchorStore` interfaces alongside the actual personal split-page adapter; authorization uses only synthetic `Policy` scopes. No voiceprint, model, real identity, production data or OS permission was used.

The test candidate store writes immutable synthetic files by digest and fsyncs them; the synthetic anchor uses a state file and a separately located digest marker, with injected failure points. Both files belong to the same OS user and are not protected against joint rollback. The host and stores are a test composition, not a wired product authenticator or platform-protected monotonic root.

## Results

- A confirmed synthetic preference remained readable; an existing private record without read authorization remained invisible. A deleted record and a separately revoked record were also invisible.
- A provider switch from `memory-ordered` to `memory-indexed` with a known pre-commit failure returned `Unavailable` and made the test host unready. After explicit test-host recovery and anchor recheck, the old provider and revision remained and the confirmed preference was available; the unrelated personal split page then updated normally.
- With a simulated unknown result **after** the test anchor had been written, the current memory instance refused reads with `Unknown` and the personal host was unready. After explicit test-host reconciliation against the separately stored anchor, two opens found the indexed provider and preserved the preference, denied private/deleted/revoked records, and refused the repeated switch operation; candidate-file count and anchor bytes did not change during those reopens.
- Switching the provider back to the ordered representation used the current authoritative data: deleted and revoked records remained invisible, recreating the deleted record was denied, and replaying the rollback operation was refused. Replacing the test anchor state with its older pre-deletion bytes while leaving the later marker in place caused open to fail and the host to block; only after restoring the captured current test bytes and explicitly recovering did reopening succeed, still without reviving old data. This is a synthetic trusted-host reconciliation, not proof that a real protected anchor can be restored safely.
- With a simulated torn anchor update between the state and marker writes, commit returned unknown, the current memory instance refused reads, and two explicitly reauthenticated open attempts both failed and left the host unready. The test did not invent a repair or retry the uncertain operation. A real host must keep an independent gate closed throughout reauthentication and reconciliation; `ExclusiveHost::recover` alone does not establish anchor health.
- Results: personal host composition test 1/1, original shared memory tests 4/4 (including the existing separate-process exit/reopen test), and offline `cargo check --features experimental-memory --lib` passed. The personal composition's two reopens are in one process; the separate-process coverage is the original shared test, not a platform restart test. Other shared tests were filtered out.

## Reproduce

Requires both fixed shared commits in the repository and the prepared local Cargo cache:

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-51a2f6b7c8dd/run.sh
```

The script extracts a fresh shared snapshot, verifies memory, durable, services and policy blobs against the fixed commit, injects the personal test module only into that temporary copy, reuses the prior checked-in combined test-consumer lock, and runs with `--offline --locked`, denied IP networking and blocked Java-related executables. Its extracted source, target and synthetic data are deleted on exit. This task's temporary logs were removed after validation; retained evidence, lockfile and authorized cache permit rebuilding.

The test does not verify Android or macOS integration, production authentication, real system permissions, encrypted personal storage, power-loss durability, a genuine independently protected rollback-resistant anchor, or concurrent noncooperating hosts. Without those platform guarantees, unknown and torn outcomes must remain blocked and be reconciled by a trusted host. Formal dynamic loading and personal-input cross-device transfer remain disabled.
