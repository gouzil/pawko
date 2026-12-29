# P07 personal-host synthetic authentication

The personal worktree is based on `27b933800e7fa877b3f329dd85295b54b4e4c917`. The test extracts shared album commit `f2d43966d49d695b4c997965a2e3c91061f45281` into a disposable directory, checks the exact git blob identities of its mock authenticator, native vault and scoped policy, and adds only this task's test module and a personal shared-library dev dependency to the copy. `mock_auth` is the shared `cfg(test)` implementation; it is not included in a normal library build. The isolated combined consumer lock is `Cargo.lock` SHA-256 `fc3e576f5fec7ea6a06fe90876c420a047b1aa1eb3d16bab6ddde36349312ac9`; it is not the shared core's original lock and does not change that commit. Cargo used local cached crates, `--offline --locked`, an IP-denying sandbox and a deny rule for Java-related executables.

Two focused tests passed:

1. The original shared `vault::tests::mock_auth_and_directory_regrant_do_not_replay_restricted_write` exercised its actual native encrypted output host and simulated authenticator. Missing, timeout, denial and an approved challenge after directory revocation produced no restricted output; old grants and all request IDs remained invalid after re-grant, and a fresh approved request produced exactly one output. Its unrelated shared album renderer remained usable. This test was not invented or copied into production.
2. `personal_p07_mock_auth_and_unrelated_page` composed the same shared mock and exact-scope shared `Policy` with an independent personal `ExclusiveHost`, actual `page::dispatch` and shared Rust draft storage. The same four refusal outcomes reached a guarded synthetic filesystem sink with zero restricted files; after each refusal and after directory revocation an independently authorized personal travel-page update completed and preserved the 30000-cent sum. The old approved grant remained invalid both before and after re-grant, all five prior request IDs were refused as replay, no file appeared before a new challenge, and the new challenge created exactly one synthetic file using exclusive create. `revoke_all` then invalidated both shared-policy grants.

The shared album policy and the personal application's authority are distinct objects; this test demonstrates their test-host composition, not production authentication wiring or cross-policy global stop. The shared mock tracks seen IDs only in process memory; these checks do not prove a durable queue, process-restart replay prevention, a real timeout, real directory permissions, or OS authorization. No voiceprint or real authentication was used. Formal dynamic loading and personal-input cross-device transfer remain disabled.

## Reproduce

From this checkout, with the fixed shared commit available and the prepared local Rust crate cache:

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-0d0add6e195d/run.sh
```

The runner extracts its own source snapshot and creates its own isolated target and test directories under `/tmp`, then removes them on exit. It does not modify the shared core, original personal worktree, existing test installations or cache contents deliberately. Only the two matching tests were run; 48 other shared library tests were filtered out.

## Disk cleanup

After passing, this task removed its temporary extracted source/build data and the explicitly identified temporary targets and synthetic test installations produced by the preceding two personal worker tasks. The retained source, pinned lock, this evidence, existing preauthorized cargo cache and public two-page source fixtures are sufficient to rebuild; no unrelated worktree, prior evidence, cache or original installation was removed. The filesystem reported 14 GiB available before cleanup and 19 GiB after; these are point-in-time readings and need not equal logical directory sizes on the shared APFS volume.
