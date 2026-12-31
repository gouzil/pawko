# Personal version fencing and certificate time, 2026-12-29

This is an isolated synthetic test based on `1f9d745`, not platform acceptance. No model inference, Java/JNI, real permissions or original installation was used. The previous `task-d4c94dd59161` model outputs and the exact two bundle SHA-256 values were reused. A new in-memory root and release key signed both versions; no old root was mixed and the system clock was not changed. The official verifier checked packages and the host byte-compared its verified source to the checked build before `Bundle::source` and real NSH 0.11.1 Headless `HostChannel` callbacks. The executable ran with IP networking denied, no other executable allowed, and writes restricted to a new synthetic directory. This sandbox is not a general proof that arbitrary private filesystem paths are inaccessible.

## Results

- The pre-change `1f9d745` was tested separately: after a signed upgrade, old read and direct write tickets remained usable, and an old write changed the synthetic draft. The fixed test binds page tickets to the current request, package identity, build and most recent startup attempt; it rejects stale direct reads, calculations and writes, mixed old/new tickets, and a serialized old update submitted through `page::dispatch_json`. The previously saved `[30000, 5/6/7]` input was unchanged after those denials. After a healthy start, an explicitly authorized new view wrote `[5/7/7]`, and that value survived revocation. The queued-update check is the adapter entry with a retained request, not a delayed actual NSH HostCall across an upgrade.
- A signed build 2 with an added synthetic `example.invalid` network host was rejected at preview, with the original version and input intact. A network attempt was not made; no real OS grant or exfiltration monitor is asserted. The existing `task-baf4e3c74ea9` test separately rejects synthetic ledger-read addition. Candidate approval is synthetic and no new permission is granted by the rejection.
- The original two-page model-derived structures ran sequentially in one new installation without a model call. Build 1 made 13 real HostChannel calls; three drags persisted `[5/6/7]` and conserved 30000 cents. Build 2 reopened that input, then an actual callback held in flight was rejected after another thread revoked its synthetic write scope; input remained unchanged. The accepted floor was 2 and there were two activation rows, one per build. The prior `task-0dc76956a827` controlled page was also rerun with fresh signing: `Ready`, real gestures, in-flight revocation, process exit without startup receipt and replay refusal passed. Startup now obtains view tickets after `begin_start`; obtaining them before the attempt caused `Open denied` because the attempt intentionally invalidates old tickets.
- The prior startup fault suite was rerun with a newly signed root: failed start, missing receipt, failed receipt write and late receipt preserved input and floor 2, and rejected old build 1 and repeat start. Separately approved build 3 activated once. An injected pre-delivery marker-write failure left no marker; the platform needs an independently protected fail-closed gate and reconciliation. These are injected host outcomes, not a power-loss or real platform lifecycle test.
- NSH 0.11.1 checks certificate validity at signing time, not at the current time. The personal `verify` and `accept` boundary now additionally checks the root-verified certificate's `notBefore`/`notAfter` against the current system clock. A test signs under a new short-lived root, waits for natural expiry, and shows official `TrustStore::verify` still succeeds while personal verify and accept reject and do not advance the floor. This is a check at verification time, not automatic termination of an already running view. The platform must provide a reliable protected clock and revalidation policy.
- Shared Rust library tests 21/21 passed with a freshly re-signed two-package fixture; startup failure integration 1/1, version fence 1/1, trust tests 2/2 and the two-page real NSH test 1/1 passed. An initial test with a new root failed because historical tests pinned the old package hashes; test-only hash overrides now permit explicitly supplying all three new hashes, while defaults remain unchanged. The original expired fixture is not used with the new verifier. Native linker emitted its existing compact-unwind-size warning.

## Reproduce

The local NSH source, crate cache and Rust toolchain are the same prerequisites described in `task-d4c94dd59161/RESULTS.md`. Choose a new absolute directory and use the prior public bundle directory; the runner verifies both bundle hashes, creates new signing material in memory and executes no model:

```sh
PAWKO_CARGO_HOME="$PWD/build/task-f77315418bd4-cargo" \
  personal/evidence/task-4fa6a0097dd9/run.sh /tmp/pawko-new-page-replay
```

The focused Rust fence test signs its own new root from those two bundles. Use an independent new path:

```sh
export CARGO_HOME="$PWD/build/task-f77315418bd4-cargo"
export PAWKO_FENCE_SOURCE=/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161
export PAWKO_FENCE_DIR=/tmp/pawko-new-fence-install
cargo test --offline --locked --manifest-path personal/shared/Cargo.toml --test version_fence -- --ignored --nocapture
cargo test --offline --locked --manifest-path personal/trust/Cargo.toml
```

For startup failures, use `task-baf4e3c74ea9/run.sh` with a fresh output directory, local tools and a network-denying build sandbox. For the five fixture-dependent shared library cases, sign both prechecked `com.example.pawko.planexperiment` bundles with `personal/plan_signer`, and set `PAWKO_HOST_PLAN`, `PAWKO_HOST_SHA1`, `PAWKO_HOST_SHA2` and `PAWKO_HOST_ROOT_SHA` to the new directory and its three exact SHA-256 values; never pair packages and roots from different runs. The historic hash-only test fixture certificate expired on 2026-12-28 and must not be used as currently trusted material.

## Scope and remaining gaps

Real OS user identity and permission changes, actual package/AppView loading, platform-protected monotonic state and clock, lifecycle stop/listener cleanup and double-listener prevention remain open. There is no actual HostChannel callback held across the upgrade in this test, and no actual NSH limit exhaustion, audio/voice interruption or independent concurrent task check. N06, N07 and P09 are therefore incomplete. P05/P07 retain their prior missing core interfaces and platform tests. Formal dynamic loading and personal-input cross-device transfer remain disabled. Ticket binding is a cooperating-host boundary: the platform must serialize lifecycle and bind the correct tickets to the view, stop old views, protect the installation and prevent bypass.
