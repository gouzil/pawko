# NSH v0.8 personal apps: independent evidence, 2026-12-28

This is an in-progress record, not acceptance. The prior 42 cases and the
second-phase third-party plugin boundary are unchanged. No host is wired to
`personal/` yet; do not use these primitives as a security boundary by themselves.

## Versions and test conditions

- macOS 27.3 (26C62), arm64; rustc 1.99.1 (58cf8f9c3 2026-10-13).
- Official GitHub release `longbridge/nsh` v0.11.1, `nsh 0.11.1 (9b9260c)`, macOS arm64 archive SHA-256 `d9256eac09a4ace10a65efadf1b0251a7bd8da655676c7fa828d42bcad7ecbbd`; release checksum passed. [Release](https://github.com/longbridge/nsh/releases/tag/v0.11.1).
- Fixed sample is the official `nsh init --template ts` counter, not a generated travel application. Throwaway keys, input and output were outside the repository; no personal account, ledger, model, host installation or production key was used.
- `nsh publish --offline` built and signed the sample. CLI reported build 7 ms. File SHA-256 `0c469e2022f08cfea37e0b15a29f616e1a32bb33b40d80a5df9ac76fb5e9d39b`; `nsh verify` reported package content hash `648a2d91d11fb7b763678e4132042c691841a3111177f4d38b275c89d1408145`, valid against the test root, build 1, minimum runtime 0.11.1. `/usr/bin/time` reported 0.01 s for a later verification; these are single observations, not performance guarantees.
- A different root was rejected as untrusted; a signed revocation list containing the release key was rejected as revoked; one flipped byte was rejected with `the signature does not verify`. `nsh test sample --offline` passed the generated counter test (1/1, headless). No loaded host or Android device was involved.
- `nsh build --offline` downloaded TypeScript 7.0.2 on the first build: CLI help restricts offline to Cargo, so **do not treat this flag as network isolation**. This sample build was not sandboxed. A trusted build sandbox, private input exclusion, dependency/capability checks and isolated preview remain unimplemented and are required before executing untrusted generated code.

## Reproduction in a disposable directory

Install the exact official archive and verify the release checksum first. In a new disposable directory, use its `nsh` binary (do not use real signing keys):

```sh
nsh init sample --template ts --name PawkoTest
nsh keygen root
nsh keygen release
nsh certify --root root.secret --key release.pub --apps com.example.pawkotest --out release.cert
nsh publish sample --offline --id com.example.pawkotest --build 1 --key release.secret --cert release.cert -o sample.nshpkg
nsh verify sample.nshpkg --root root.pub
nsh test sample --offline
```

To repeat rejection checks, make a different test root and verify against it;
use the release key ID printed by `nsh keygen` with `nsh revoke --root
root.secret --sequence 1 --key ID --out revoked.json`, then verify with
`--revocations revoked.json`; flip a byte of a copy and verify that copy.
Package bytes, test keys and hashes change each run. Do not commit keys or packages.

```sh
rustc --test personal/policy.rs -o /tmp/pawko-policy-test && /tmp/pawko-policy-test
rustc --test personal/split.rs -o /tmp/pawko-split-test && /tmp/pawko-split-test
```

Both commands passed 1/1. `split(30000, 0, &[2,2,1])` returns 12000,
12000, 6000 cents; `[3,2,1]` sums to 30000. This tests arithmetic only,
not the requested page, gestures, persistence or synchronization. Policy
requires the host to authenticate all scope fields, verify current user and
system consent, serialize authorization with side effects, recheck at commit,
stop pushes and tear down views. A `Permit` alone cannot stop an in-flight
side effect or establish its outcome; the test proves only the in-memory check.

## N01–N08: current status

| Case | Observed | Missing for acceptance |
|---|---|---|
| N01 | Fixed counter built, signed and verified outside host | Real local model, dialogue, isolated build, two host versions/hashes, actual host verification and load, elapsed times |
| N02 | Integer calculation and changed weights preserve total in Rust test | Travel page, input preservation, gestures, graph and editable layout |
| N03 | No test | Durable user-isolated data, reopen, sync, second user and caches |
| N04 | Default-deny scoped Rust primitive tested | Explicit per-view limits, host registration, actual network/file/native denial and failed configuration |
| N05 | Revocation invalidates an in-memory permit | Album integration, zero writes, reload, push termination and in-flight result verification |
| N06 | CLI rejected untrusted, revoked and tampered test packages | Incompatible runtime and denied elevated permissions, actual host rejection and verified rollback with preserved data |
| N07 | No test | View resource limits, recovery, independent voice and checklist, real audio |
| N08 | No test | Offline draft and local rename, reconnect exactly-once activation, independent phone build |

No Mac signed-package host load or effective runtime permission limit was verified in this worker. The
[official embedding matrix](https://nsh.dev/docs/embedding) lists Android
`NshView` with signed packages, while macOS AppKit `AppView` lists Rust roots
and TSX bundles; the [platform matrix](https://nsh.dev/docs/platforms) describes the desktop default limits, while its documented table does not list a combined signed-package loader. The v0.11.1 source also exposes `AppOptions.limits`, `AppView::set_limits`, `nsh_engine::verify_package`, `Bundle::from_package` and `Bundle.policy.granted`; these lower-level APIs require integration and real enforcement tests. Swift desktop has no corresponding
native host view in that matrix. Keep the existing trusted Mac interface until
both trusted loading and enforceable per-view permissions are demonstrated.
No Android simulator, real device, disconnected-phone, cross-device test,
actual model generation, real audio or independent phone build was run here.

## Failed isolation probe

A separate `sandbox-exec` probe ran the v0.11.1 `nsh build sample --offline`
with a default-deny profile, explicit read access to the release, sample and
system paths, write access only to the disposable output tree and `/dev/null`,
and `network*` denied. It exited 134 without diagnostic output on the macOS
version above. This is a failed fixed-sample probe, not a working sandbox or an
attribution of the cause to NSH. Reproduce with a disposable copy and a
`(version 1)` profile containing `(deny default)`, `(allow process*)`,
`(allow sysctl-read)`, `(allow mach-lookup)`, `(allow file-read* ...)` for
`/usr`, `/System`, `/Library/Apple`, `/dev`, the CLI and sample directories,
`(allow file-write* ...)` for that disposable tree and `/dev/null`, and
`(deny network*)`; set `HOME` to the disposable tree. This probe must not be
used to run untrusted source, and production isolation remains unverified.

## Android 15 simulator handoff (reported by Android integration worker)

The Android worker reports using the same fixed package and test root (file
SHA-256 `0c469e2022f08cfea37e0b15a29f616e1a32bb33b40d80a5df9ac76fb5e9d39b`
and `b0a37baa0dc0edbb341a7e185a9b058dfa5d418d793b1b407c1c531c59bb1f7d`)
with the official NSH 0.11.1 AAR on an isolated Android 15 API 35 emulator.
The worker reports verified loading, accessibility text `0`, `Tap` on the
first frame and `1`, `Tap` after a test click; an invalid root and malformed
package were rejected. This complements the host-external CLI checks above;
it has not been independently rerun by this worker. It demonstrates only this
fixed sample's emulator loading and click, not effective permissions,
revocation during use, album, travel split, model generation or a real device.

## Additional independent work, 2026-12-28

- Mac worker reports checking the same `0c469e20…` file digest and official CLI
  verification against the same test root, without executing the sample. AppView
  loading and effective per-view permissions remain separately under test.
- Shared album source was read from `git archive 37cb29043547e58d6a69a1ab0d856b499cf16908`
  into a read-only temporary tree. `personal/album_n05_test.rs` uses its real
  `decide`/`recheck` interface in a separate Cargo harness. After an authorized
  preview and a policy revocation, recheck and another submission were denied;
  the temporary test directory contained zero files, including after an empty
  policy was reconstructed. One Rust test passed. The harness is a simulated
  host writing a synthetic local file; no OS permission, real album executor,
  in-flight operation or cross-device result was tested.
- `personal/drafts.py` stores authenticated-user-scoped drafts and immutable
  source snapshots for offline build requests in SQLite. Its test passed for
  save/reopen, separate user lookup, local rename/input change, duplicate
  request and rejection of reuse for changed source. It does not authenticate
  users, enable packages, synchronize data, protect against a hostile OS user,
  or complete queued work; the embedding host must supply authenticated IDs and
  OS isolation. No real ledger is needed for this test.
- `personal/trust` pins official `nsh-package` 0.11.1 and exposes `verify`,
  `accept` and guarded `open_store`. A single Rust test passed using fresh
  ephemeral test keys, exercising verified build 2, a persistent reopen,
  rejection of old build 1, tampering, capability difference, incompatible
  host, revocation persisted across reopen, and refusal when existing state is
  missing. The host must attest whether first initialization is allowed using
  an independent durable protected record. Both NSH state copies must exist
  and match for existing stores. Neither this check nor NSH can detect an
  attacker restoring both files to an old matching snapshot without a trusted
  external monotonic anchor; host serialization and protected storage remain
  required. This test does not load a view or prove permission enforcement.

### Linux container fixed-sample build

The official NSH v0.11.1 Linux arm64 release archive SHA-256 was
`e5e0d2682134d42f060d3e081e18db92f96632b795269995d5ddeb85867a2e23`
and its release checksum passed. TypeScript 7.0.2 Linux arm64 was fetched from
its public registry outside the container; its SHA-512 matched the digest pinned
in NSH v0.11.1 `crates/nsh-cli/src/check.rs`. Local image `ubuntu:26.04` image
ID `bbf0c3acf77c`, Docker 29.10.2 linux/arm64, was run with `--pull=never`,
`--network none`, read-only root, all capabilities dropped, no-new-privileges,
UID 65534, 1 GiB memory, 2 CPUs, 64 processes, and a size-limited temporary
filesystem. Only the official tool, compiler and fixed input were mounted
read-only; no signing key or host home was mounted. Explicit `nsh check` passed
and `nsh build` succeeded (CLI reported 5 ms) after copying input into tmpfs.
A separate child-process probe in the same configuration could not reach
`1.1.1.1:443`, had no network route, and could not see the host home or test
secret path. This is an isolated fixed-sample build, not an instrumented audit
of every build child, a general-purpose build service or evidence that arbitrary
untrusted projects are safe. The separate macOS sandbox exit-134 probe remains
above. Builds and signing were separate; no model or private data was provided.
