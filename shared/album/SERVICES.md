# Shared service contract: initial slice

`pawko_album::services` is a Rust-only built-in registry. A host registers a `Service` with package ID, capability name and exact integer interface version, required and optional capabilities. `Registry::resolve` takes a per-call map from each capability to its selected package and returns dependencies before the selected service. Missing bindings or providers return `Missing`, dependency cycles return `Cycle`, and duplicate registration returns `Duplicate`. `unregister` removes only the specified capability, not the rest of its package. Resolution does not activate code or grant authority. Optional entries are descriptive and do not block resolution.

The existing album boundary remains `decide` / `authorize_write`, with host-authenticated `Scope`, `Snapshot`, and intent. Hosts must retain the same lock from `Authorized::recheck` / `WriteAuthorized::recheck` through submission, and own durable state, identity, current OS permission, cancellation and execution. Existing gate protocol remains unchanged. Neither registry nor gate is a JNI or C ABI; each platform must implement a trusted native bridge and reject malformed input and stale state. Do not expose registry or authorization grants directly to NSH pages.

Not yet available: production service selection/activation, cross-process registry state, per-task Agent and scheduler handoff, durable epochs/fencing, callback acceptance, P08 target/file-consent protocol, lifecycle cleanup, emergency stop, or a shared ABI. Do not infer any of these from this registry or use it as the sole write authorization. The existing Engine and gate are still the real album execution path; they do not yet use this registry.

Test in an isolated target directory using native rustup cargo and rustc, with wrapper variables unset and incremental compilation disabled:

```sh
env -u RUSTC_WRAPPER -u RUSTC_WORKSPACE_WRAPPER CARGO_INCREMENTAL=0 RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_TARGET_DIR=/tmp/pawko-105-core-target /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo test --offline --locked --manifest-path shared/album/Cargo.toml
```
