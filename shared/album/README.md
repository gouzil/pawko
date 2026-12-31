# Pawko album shared slice, v0.3.0

This crate supplies the common Rust snapshot and intent types and a fail-closed decision boundary. The trusted NSH page is `../album-ui/App.tsx`; its first verified toolchain is official `longbridge/nsh` v0.11.1, revision `9b9260c`. No generated or third-party page is loaded by this slice.

```sh
CARGO_TARGET_DIR="$PWD/build/album-core-target" cargo test --offline --locked --manifest-path shared/album/Cargo.toml
CARGO_TARGET_DIR="$PWD/build/album-core-target" cargo build --offline --locked --manifest-path shared/album/Cargo.toml --target aarch64-linux-android --lib
nsh build --offline shared/album-ui/App.tsx --release --out "$PWD/build/nsh-album"
nsh test --offline shared/album-ui
```

The host authenticates the user and supplies an authoritative `Snapshot`. Keep `term` and `revision` within JavaScript safe integers. Use a new `view_id` for each authenticated host session. The page obtains `{ "snapshot": Snapshot, "preview_data_uri": optional string, "result_label": optional string, "shell_confirm": optional boolean }` from `album.snapshot`. A host that owns the confirmation action in its shell may set `shell_confirm: true` to suppress the page's duplicate button; it must route that action through the same validated `album.intent` contract. Preview bytes, if granted by the host, are a bounded PNG/JPEG data URI, not a filesystem or network URL. The page listens to `album.changed` and `identity.changed`; on identity change the host must emit the latter, close any old view and deny old-session calls. No example album or fallback data is embedded.

`album.intent` accepts only the following page-originated JSON; the host must retrieve the current authenticated snapshot itself and must never accept an owner, permission or receipt from the page:

```json
{"type":"select_cover","task_id":"fixture-task","expected_term":1,"expected_revision":4,"view_id":"fixture-view","cover":2}
{"type":"confirm_export","task_id":"fixture-task","expected_term":1,"expected_revision":5,"view_id":"fixture-view"}
```

Rust `decide` binds `Scope` to the authenticated owner, executing device, `album` page, task, resource and exact action (`cover.select` or `export.confirm`). It returns `Apply(Authorized)`, `AlreadyAccepted`, or `AlreadyComplete(Receipt)`; it never creates a completion receipt. The host holds its own serialization lock, obtains current task and permission state, calls `Authorized::recheck`, then submits the operation while retaining the same lock. It must also atomically enforce idempotency at the actual executor and verify a write receipt; two concurrent decisions over the same stale snapshot are not by themselves exactly-once execution. An absent stop or write receipt must remain pending/unconfirmed. `AlreadyAccepted` means only that the host snapshot records acceptance, not that the write completed.

`vendor/policy.rs` is the exact file from repository commit `1ed4dcb619efea9602448f264aaea3c57e5c1e26`, path `personal/policy.rs`, SHA-256 `e58e16568fe5b0e8f4f7cf6dd829d2abaffa9919b352b6fb95b629bc063a305b`; it is copied as a reproducible build input without merging the other branch. `Policy::grant` requires prior user consent and platform permission. A permit must be rechecked on each sensitive submission; revocation invalidates it. `authorize_write` and `WriteAuthorized::recheck` cover `export.write` (internal task output) and `export.copy` (verified completed output to a host-selected directory). This crate does not implement account authentication, OS permissions, device transport, the executor or an Android JNI bridge.

As of NSH v0.11.1, the official [embedding documentation](https://nsh.dev/docs/embedding) lists macOS AppKit `AppView` for Rust roots and bundled TSX. The official [platform overview](https://nsh.dev/docs/platforms) does not list a one-step signed-package loading API for macOS. Source inspection of v0.11.1 shows `AppView::set_limits`, `Bundle.policy.granted`, and lower-level `verify_package` and `Bundle::from_package`; their safe composition has not been established in this host. The CLI's `nsh verify` alone is not a host loading or sandbox API. Until a verified host path and explicit per-view permission enforcement are established, do not load dynamic or untrusted packages on Mac. Preserve the existing trusted native page as fallback. Android `NshView` integration, an AppKit Rust host bridge, and real cross-device acceptance remain separate work.
