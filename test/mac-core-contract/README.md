# Mac album core contract: isolated regression

This is a reproduction of fixed shared-core tests on macOS, not a Mac host integration or acceptance of B/A. It extracts `f2d43966d49d695b4c997965a2e3c91061f45281` into a fresh private temporary directory and runs its unmodified tests offline. It copies only the supplied Cargo registry, uses a private target, disables compiler wrappers and incremental builds, and removes its own temporary directory on exit. A local Git object for the fixed commit and an offline public registry containing its locked dependencies are required. No Java tools, system consent, real photographs, existing app instances or network services are involved.

```sh
RUST_TOOLCHAIN_BIN="$(rustup which cargo | xargs dirname)" \
PAWKO_OFFLINE_CARGO_HOME="$HOME/.cargo" \
  test/mac-core-contract/run.sh
```

For a machine without a `rustup` command on PATH, supply the absolute directory containing the actual rustup `cargo` and `rustc` binaries instead. The registry must include all packages in the fixed `Cargo.lock`; a missing package fails offline rather than downloading.

Observed on macOS, 2026-12-29: the five shared tests for actual child-process exit after an encrypted write, lost write result, stale runtime confirmation, stopping a test child, and persistent fault isolation passed. The child-process test covers old tokens, simulated revoked authority, permitted digest reconciliation, and one encrypted output. The UI selection is a fixture snapshot initialized with a cover; no NSH selection or menu action is exercised. The first attempt using a smaller independent cache failed offline because `aes 0.9.4` was missing; the subsequent attempt used a private copy of the local public registry. See the command output for the exact six test results.

## Mac integration boundary

The current build script still pins shared album `8d04adc`; `NativeAlbum.swift` uses only the in-memory binding/render/free C ABI. The standalone `Main.swift` rejects album intents, and its NSOpenPanel result is not accepted as persistent system authorization. Consequently neither current NSH B nor native A calls `AlbumTask`, `NativeVault`, `RuntimeAccess`, `ReadPermit`, `IsolationStore`, `Policy::revoke`, or `Policy::revoke_all`. These shared tests do not establish platform locking, actual system authorization, B-to-A single-write behavior, or production recovery.

A real host must bind an independently verified identity, scoped material and output authorization, protected key and rollback-resistant state; keep revocation, task transition, readback authorization and delivery under one serialization boundary; and fail closed on unavailable or ambiguous evidence. It must fence the old runtime before persisting isolation, own and verify the stopped child before acknowledging it, and keep acknowledge, enable and start separate. Global stop needs `revoke_all`; targeted revocation needs `revoke`. The shared cover-selection operation that persists under task revision, lease, runtime and scope checks is not yet available. `NativeVault` reconciliation provides a digest, not a protected plaintext result viewer. These gaps remain open; this test does not enable experimental import, production writing or dynamic loading.
