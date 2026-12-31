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

## N01–N08: historical baseline snapshot

最新逐项状态见 [事项 100 证据索引](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md)；本节保留旧版对照。

| Case | Observed | Missing for acceptance |
|---|---|---|
| N01 | Fixed counter built, signed and verified outside host | Real local model, dialogue, isolated build, two host versions/hashes, actual host verification and load, elapsed times |
| N02 | Integer calculation and changed weights preserve total in Rust test; independent model returned incorrect 100/100/100 text | Travel page, input preservation, gestures, graph and editable layout |
| N03 | Isolated SQLite draft reopened; another test user saw no row | Durable user-isolated data, reopen, sync, second user and caches |
| N04 | Default-deny scoped Rust primitive tested | Explicit per-view limits, host registration, actual network/file/native denial and failed configuration |
| N05 | Shared album interface test denied recheck and created zero synthetic files after revocation | Album integration, zero writes, reload, push termination and in-flight result verification |
| N06 | CLI rejected untrusted, revoked and tampered packages; Rust official store test rejected rollback, capability mismatch and incompatible host | Incompatible runtime and denied elevated permissions, actual host rejection and verified rollback with preserved data |
| N07 | No test | View resource limits, recovery, independent voice and checklist, real audio |
| N08 | SQLite local rename and duplicate enqueue exercised | Offline draft and local rename, reconnect exactly-once activation, independent phone build |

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

### Independent local-model attempt: failed

A separate loopback-only process, unrelated to the service on port 42616, used
MiniCPM-o-4_5 Q4_0 GGUF SHA-256
`0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947`.
The existing local LM Studio `llama-server` was version `1.1.0-dev` commit
`59b7165`, binary SHA-256
`fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19`.
It ran with `--host 127.0.0.1`, an independently allocated local port,
`-t 2 -ngl 0 -c 2048` and was stopped after the test. Only a synthetic request
and the model's preceding response were sent; no account, signing material or
private ledger was passed.

To reproduce, start that server with the same arguments and send a local
`/v1/chat/completions` request with `temperature: 0`, `max_tokens: 450`,
`chat_template_kwargs: {"enable_thinking": false}` and this user message:
`/no_think Generate an original Native Shell TSX travel split page, no imports other than nsh, for synthetic total 300 yuan, two adults and one child at half weight. Return code only.`
Then append its assistant response and ask:
`Modify your previous page to allow manual title editing; preserve the synthetic amount and weights. Return complete TSX only.`
The first response took 4.09 s and the second 4.57 s; each stopped normally but
returned the same plain text, assigning 100, 100, 100 and labeling the child
half-weight. It was neither TSX nor correct arithmetic, and did not implement
the requested edit. An initial run with 300 output tokens produced empty visible
responses. None of these outputs was built or executed. This is a failed real
model generation and revision attempt, not an accepted generated page. Times
are single CPU-only observations; model quality and prompt compatibility need
further work before N01/N02 can pass.

### Repeating the added local checks

```sh
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s personal -p test_drafts.py -v
CARGO_TARGET_DIR=/tmp/pawko-trust-check cargo test --offline --locked --manifest-path personal/trust/Cargo.toml
```

For the album test, extract only `shared/album` from commit
`37cb29043547e58d6a69a1ab0d856b499cf16908` into an isolated read-only snapshot,
create a disposable Cargo project with `pawko-album = { path = ".../shared/album" }`,
copy `personal/album_n05_test.rs` to its `tests/n05.rs`, and run `cargo test
--offline` with its target directory outside the snapshot. Do not merge or
modify the other worker's branch.

For the container probe, extract the SHA-checked Linux NSH archive and the
SHA-512-checked TypeScript archive to separate read-only directories, and place
only the official `nsh init` fixed sample in a third. Mount them at `/tool`,
`/compiler`, and `/input`, respectively, then run the following with the pinned
local image ID and no other host mounts:

```sh
docker run --rm --pull=never --network none --read-only --cap-drop ALL \
  --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 \
  --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m \
  --mount type=bind,src="$NSH_TOOL",dst=/tool,readonly \
  --mount type=bind,src="$TSC_TOOL",dst=/compiler,readonly \
  --mount type=bind,src="$FIXTURE",dst=/input,readonly \
  --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache \
  --env NSH_TSC=/compiler/package/lib/tsc bbf0c3acf77c /bin/sh -c \
  'cp -R /input /tmp/app && /tool/bin/nsh check /tmp/app --offline && /tool/bin/nsh build /tmp/app --offline -o /tmp/out'
```

This reproduces the fixed-sample test only. The container output is ephemeral;
it does not sign, install, activate or export a package.

## Local candidate and version store, subsequent iteration

`personal/versions.py` builds on the draft queue. A candidate is stored
separately from the current package; preview and enable both call the Rust
`verify` helper backed by official `nsh-package` 0.11.1. The helper checks the
signature, supplied root and revocation list, app identity, host compatibility
and exact approved capability declaration. SQLite serializes a transaction that
rechecks authorization, verifies again, refuses older or conflicting builds,
records a request once and switches the current package without changing inputs.
Reopen verifies the stored package again. This stores an activation decision;
it does not load a native view or execute a page.

The host must authenticate the user, own the authorization callback and approved
capabilities, protect the database and verifier executable, maintain trusted
roots and monotonic revocation lists, and serialize authorization changes with
activation and loading. SQLite state is not a hardware monotonic anchor: loss
or rollback of the entire database requires external protected state and fails
outside this standalone test's guarantees. A declaration of `None` is not a
permission ceiling: NSH defaults apply unless the host explicitly configures
one. A preview is a verified stored candidate, not a rendered isolated preview.

Reproduce with a local official `nsh` 0.11.1 binary and a separately built
verifier (all keys and packages are created in a disposable directory):

```sh
cargo build --offline --locked --manifest-path personal/trust/Cargo.toml --bin verify
PAWKO_TEST_NSH=/path/to/nsh PAWKO_TEST_VERIFIER=/path/to/verify \
  PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s personal -p 'test_*.py' -v
```

On this Mac both tests passed. The version test signed two synthetic packages
with independent ephemeral test keys and checked preserved input, another user,
rejected new capability, approved upgrade, old-build rejection, two concurrent
activation requests (one change), and retry/reopen in a new Python process.
Actual system permissions, view loading and malicious rollback of the whole
store were not exercised.

### Model prompt and cache investigation

The previous probe's source sent the second request with the first user prompt,
the first assistant output and a distinct edit request. The server log reported
55 prompt tokens for the first call and 77 for the second, selected the second
slot using prefix similarity `0.398`, and reported both completions as stopped
without truncation (41 generated tokens each). That establishes different input
and slot-prefix reuse; the old saved result did not include cached-token counts,
so it does not establish exactly how many tokens were reused. The GGUF metadata
contains a Qwen-style chat template which supports the `enable_thinking` option;
the previous experiment did not save the rendered template or its token IDs.
The earlier 300-token run produced no visible content; its saved records do not
establish whether hidden reasoning consumed the output budget.

`personal/generate.py` provides a synthetic-only, independent loopback model
probe. It supplies the observed official NSH `signal` and `Slider` signatures,
uses two distinct prompts (equal weights first, then child half-weight), requests
700 tokens with `enable_thinking=false` and `cache_prompt=false`, saves the exact
synthetic messages, payload hashes, token usage, output and stop reason in a new
disposable directory, and shuts down its own server. It never builds or loads
model output. Reproduce with the existing local model and server:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 personal/generate.py \
  --server /path/to/local/llama-server --model /path/to/local/model.gguf \
  --out /tmp/pawko-new-model-probe
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s personal -p test_generate.py -v
```

On the previously identified MiniCPM-o Q4_0 and local server, the first response
used 162 prompt / 369 completion tokens, the second 607 / 379, both stopped
normally under the 700-token limit; the server reported zero cached prompt
tokens for both. Payload SHA-256 values were
`aa9c7e9f558fc532f67b57d59fecba4b164ed75f3fc8bde7ffe9a28b6046325a` and
`56aca06e62884d736b256f6737b7d47ceb76bfc7999a7ca708d8f27f8ec82576`.
They produced different TSX responses in 30.65 and 43.89 seconds. Both used
only two sliders and computed percentages for one adult group and one child,
not three payable shares; the second changed signal defaults instead of
preserving entered state. The deterministic conservative check therefore
rejects both as `missing_three_sliders`. This check may reject valid dynamic
lists and does not establish correctness or safety even when it passes. No
model output was built, signed or executed. No real local code-model candidate
was established by the limited cache inventory; no weights were downloaded.

### Build attestation prerequisite

`Versions` requires the trusted host to supply a separate build-attestation
callback for candidate storage, activation and reopening. A missing or denied
attestation refuses the operation, as covered by the local test. The callback
must bind the exact user, app, request and package to a real isolated build with
dependency, capability and compatibility checks. This repository does not yet
provide that production attestation authority: the test uses a simulated
callback and locally signed fixtures, and the earlier isolated fixed-sample
build is not an attestation of the test packages. No generated candidate is
considered approved on the strength of the diagnostic classifier.

### N05 copy-after-completion boundary (pending interface)

Per the Mac worker's updated contract, `export.copy` must independently use
`authorize_write` and `WriteAuthorized.recheck`, require a done album and a
verified digest, and bind `job.guardResource` to the trusted host-selected
folder's hash and the host's current OS and local policy result. The page cannot
supply a path; `private-album` is only an internal archive and must not grant a
copy destination. The formal shared interface commit has not been provided to
this worker yet. Once available, use its read-only snapshot to test that a stale
page's copy after revocation, a mismatched directory and an unverified digest
produce zero new writes; report Rust harness, native host and real filesystem
results separately. These cases are not covered by the earlier export-confirm
simulation and remain untested.

The transaction test additionally denies an enable through the host policy
callback and verifies that a freshly root-signed package revocation prevents
reopening the current version while the synthetic draft input remains intact.
The local Hugging Face cache directory inventory includes Edge0 and BitNet names,
but no model files were found in their shallow snapshot paths during this check;
those names alone are not evidence of a usable independent code model.

### Bounded model repair after semantic feedback

The exact second generated response from the previous synthetic probe was fed
back to the same independently started local MiniCPM-o Q4_0 server with the
observed failures: two sliders grouping adults, percentages instead of three
amounts, no editable total and overwritten inputs. The repair request allowed
any compatible NSH components, described the real NSH `signal` and async
`Storage` signatures, and requested independent weights, a calculated
amount with rounding that preserves the total, persisted inputs and a half-weight default only for
new data. The request contained synthetic data only; no signed keys or account
records were passed. It did not call a Rust bridge: the existing `split.rs`
function is not registered as an NSH host module in this experiment.

The repair request completed with `stop`, 653 prompt tokens, 646 output tokens,
zero reported cached prompt tokens and 68.11 seconds, under its 1100-token
limit. Request SHA-256 was
`9e4f52165b4882992c8402a8d5505513ad209dda56a6cdfaa7dbb3b1ee86fad8`.
The resulting source SHA-256 was `0f121d4c5fa17e1b49658d735950e697e7f29500f1d3afc5df1bda26963cd5d0`.
The model changed the source but still emitted two sliders, used fixed `[2,2,1]`
in its calculation, returned weights instead of allocating the total, changed
the total while dragging, destructured `signal` like React, used `Storage`
without importing it or awaiting reads, and mounted an async initializer rather
than the page. These are failures of actual generated code, not a fixed sample
or a successful incremental change. The revised conservative check rejects it as
`invalid_signal_api`; no source entered a build, was loaded or executed.
Consequently there is no measured three-person drag, correct 120/120/60 result,
rounding conservation, or restored user input in a running generated page.

To reproduce, run the preceding two-turn `personal/generate.py` command into a
new disposable directory and then run the same command with `--repair
/path/to/first/results.json` and a different new `--out` directory. The probe
checks that the supplied history matches its own synthetic prompts and records
both the raw output and its request metadata. `test_generate.py` covers the
observed incorrect signal and missing storage import as well as the previous
non-TSX failure. These are rejection checks, not security, dependency or
behavioral proofs; passing a check does not authorize a build or load.

## N05 independent probe of c41c279, 2026-12-28

A complete `git archive c41c279e70feec3f16222474fd75d0516c43be10` was
extracted into a read-only temporary tree. Its Rust gate and unmodified Java
Engine/adapter were built in separate temporary directories. Inputs were
synthetic; `allowed` in the adapter probes is a simulated trusted-host answer,
not an OS permission change. No system permission was granted or revoked.

| Probe | Observed | Boundary |
|---|---|---|
| Rust copy, granted `dir-good`, done and receipt | `authorize_write` and recheck succeed | Positive, no file written by Rust itself |
| Rust copy, only `dir-good` granted but `dir-other` requested | `NotAuthorized` | Correct scope-bound policy denial |
| Rust copy, changed view after permit / revoked permit / missing receipt | `Stale` / `Revoked` / `NotReviewing` | Rust recheck and decision tests |
| Rust copy, `private-album` granted as copy resource | accepted; rejection assertion fails | Shared primitive does not independently forbid this resource |
| Java adapter copy/write, current view, `allowed=true` | `apply`, synthetic executor created one file | Positive adapter and simulated executor |
| Java adapter copy/write, `allowed=false` | `deny`, zero new files | Simulated revocation; no OS change |
| Java adapter copy/write, old expected view, `allowed=true` | `apply`, synthetic executor created one file | Expected rejection failed; old view is not checked for these write actions |
| Java adapter copy with `private-album`, `allowed=true` | `apply`, synthetic executor created one file | Expected rejection failed under the deliberately supplied internal resource |
| Java adapter copy with `dir-other`, `allowed=false` / `true` | `deny` / `apply`, zero / one new files | Adapter trusts the host permission boolean; this does not prove Engine supplies a mismatched trusted directory |
| Java adapter copy without completed receipt | `deny`, zero new files | Adapter + simulated executor |
| Actual Engine completed copy to writable test directory | one new file; bytes matched verified result; one prior internal write | Real Engine + Rust child + synthetic filesystem |
| Actual Engine after mode set to prohibit | zero new files; `目标目录不可写或已撤权` | Engine policy simulation, not system permission revocation |
| Actual Engine after write with deliberately unconfirmed receipt | zero new copy files; `结果不可用，请在执行端核对`; one prior internal write | In-flight write is not misreported as absent |
| Actual Engine after corrupting disposable encrypted result | zero new copy files; `口令错误或数据未通过校验`; prior external copy remained byte-for-byte intact | Synthetic corruption in isolated test tree |

The actual Engine `saveCopy(id, folder)` supplies its current `viewId` and
constructs `dir-` plus the selected canonical directory hash; it has no old-view
argument or internal-resource copy entry point. The adapter probes therefore do
not establish that a real old page or internal resource can reach those values
through Engine. They expose missing independent checks in the adapter/shared
boundary under trusted-host inputs. The directory-mismatch `allowed=true` probe
intentionally supplies an inconsistent host decision; the interface has no
independent expected-directory argument. The original `AlbumGuardTest` passed,
but these new checks found four adapter cases outside its coverage. Rust probe
had one pass and one expected failure; Java probe exited 1 after reporting the
four unexpected adapter decisions. Existing bytes and the one prior in-flight
write were counted separately from new writes after denial.

Reproduce in a disposable directory: extract the exact commit with `git archive`
and make it read-only; build `shared/album` with its locked Cargo manifest and
an external `CARGO_TARGET_DIR`; compile its `core/*.java`, `mac/*.java`,
`relay/*.java`, `test/*.java`, and `personal/N05C41Probe.java` into a temporary
classes directory; generate the synthetic resources with `tools/Fixtures.java`;
place the built `pawko-album-gate` at the temporary working directory's
`build/PawkoAlbumGate`, then run `pawko.N05C41Probe` with classes/resources on
the classpath. For Rust, create a temporary Cargo harness pointing `pawko-album`
to the read-only `shared/album` and copy `personal/n05_c41_rust.rs` into its
`tests/` directory, then run `cargo test --offline` with an external target.
A failing status is expected for c41; retain these cases for the corrected
commit, without changing the shared implementation in this branch.

### Android legacy copy entry, separate N05 boundary

The coordinator reports that the older Android `PawkoActivity.saveCopy` path
writes to MediaStore after `Engine.result`. This worker has not inspected an
Android fix or tested that entry: a Rust or JNI rejection alone does not prove
it is closed. After Android supplies its local commit and evidence, inspect them
read-only and separately report temporary denial, authorized successful copy,
and emulator versus real-device results. No Android changes were made here.

### NSH split control fixture, isolated headless result

`personal/nsh_split_fixture` is a manually authored, synthetic NSH v0.11.1
test page, not generated code or the official product UI. `split.ts` is a
bounded integer-cents TS port of the existing `personal/split.rs` largest
remainder rule; the Rust implementation was not invoked through a host bridge.
The fixture uses NSH `Storage`, three independently labeled sliders and three
amount-proportional bars. Its revision 2 reads the same saved input key and
uses the child-half default only for fresh input.

The previously documented network-disabled Docker environment ran explicit
`nsh check`, `nsh build` and `nsh test` on this fixture: 3/3 headless tests
passed. For 300.00, dragging adult A, adult B and child in succession produced
cents `[20000,5000,5000]`, `[13334,13333,3333]`, and `[10000,10000,10000]`;
the tested graph widths were 187, 124 and 93 points respectively, matching each
share within one point, and each total stayed 30000 cents. A fresh revision 2
showed 120.00, 120.00, 60.00; changing the total to 310.00 and reopening revision
2 with the test engine's saved `Storage` snapshot preserved total and weights.
The test runner transfers its storage snapshot between test engines: this is not
proof of OS-backed persistence across an actual app restart or two devices.
No platform UI, Android, signed package or model-generated source was tested.

Reproduce with the container command above, setting `FIXTURE` to
`personal/nsh_split_fixture` and appending `/tool/bin/nsh test /tmp/app --offline`
after the build; its input, output and storage are synthetic and temporary.

### Independent read-only review of Android 7f4ad02

The Android developer's `7f4ad0227064db8392b846dd6ffeb3ac9d328538`
was inspected through `git show`; no Android code was modified and no emulator
was rerun by this worker. `PawkoActivity` hides the album copy action using its
card title, checks `requireCopyAllowed` before the confirmation, and checks it
again at the start of the old `saveCopy` callback, before `Engine.result`,
MediaStore query or insertion. That function rejects a stale or closed `Desk`,
unknown jobs, and album jobs. The display filter is title-based; the execution
checks are the relevant denial boundary.

`HostProbe` calls both the action and old private callback, uses
`MediaStore.setIncludePending` when counting matching records, creates a
synthetic sentinel and reads its original bytes after denial, and repeats after
`desk` is invalidated. The developer's Android 15 API 35 emulator report says
these counts and sentinel bytes stayed unchanged; this is their reported run,
not an independent rerun. Album `export.copy` is temporarily denied, so this
does not prove an authorized album copy; no real phone or system-selected folder
was tested. See `docs/ANDROID_NSH_V08_ACCEPTANCE.md` in that commit for their
fixture, separate APK and exact commands.

### Independent regression of one-shot copy fix 71bfd0b

The complete `71bfd0b1fb894a50ecabd8fd395a53f6d8c8f6b5` snapshot was
extracted read-only, with Rust, Java classes, fixtures, accounts and output in
separate temporary directories. No shared code or active workspace was changed.
The same Rust policy cases from `n05_c41_rust.rs` were rerun via
`n05_71_rust.rs`, using valid 43-character `dir-` identifiers required by the
new interface: 2/2 passed, including rejection of `private-album` for copy,
mismatched explicitly granted resource, missing receipt, stale snapshot and
revoked permit. The original c41 failure record remains above.

`N0571Probe.java` independently exercised the real Java adapter and the 71
Rust child. With a canonical temporary directory and synthetic bytes whose
receipt digest matched, direct copy returned `written`, created exactly one
file and read back identical bytes. Old expected view, `allowed=false`,
`private-album` as copy resource, mismatched directory hash, missing digest,
wrong data digest and duplicate file were denied; the directory remained empty
before the positive write and the existing file remained unchanged afterward.
The write action accepted a current-view internal grant and rejected an old
view. These adapter inputs simulate trusted host identity and permission.

The real `Engine.beginCopy` / `bindCopy` / `saveCopy` chain created exactly one
file in an independently selected temporary directory, whose contents matched
`Engine.result`; the previously completed internal write count was one. It
rejected a reused permit, the legacy album copy entry, old view, old version,
replaced bound directory (both old and replacement directories had zero new
files), mode revocation after binding, cancellation, and a version change while
selecting. The version-change fixture deliberately altered the Engine's
in-memory task revision by reflection; it is not a production event trace. A
separate operation left in `CHECK` after one already submitted internal write
was refused before selection, with zero external files; the prior write remained
counted. Restarted Engine instances rejected both an old bound permit and an
old unbound selection request. The earlier legal external file remained intact.
The worker also reran the snapshot's own `AlbumGuardTest`, which passed.

`N0571Probe` and `n05_71_rust.rs` are the independent reproducible inputs. Use
the same external-build recipe described for c41 above, replace the commit with
`71bfd0b1fb894a50ecabd8fd395a53f6d8c8f6b5`, and run `pawko.N0571Probe` and the
new Rust test. This is Mac JVM/Engine + Rust child on synthetic local paths;
identity, authorization and picker selection are test fixtures. No system
permission or native directory picker was changed or exercised, and Android
and real-device results remain separate.

### Synthetic signed split packages and model-generated control

For independent verification, the original test artifacts are in
`/tmp/pawko-nsh-v08-exchange.2P0kbKov/split-interaction` (temporary local
storage, do not overwrite):

| File | SHA-256 | Identity |
|---|---|---|
| `1.nshpkg` | `8ad6c2945879189efc15970ac1f170b99175db250c288ef64ecc5f7bab63be51` | `com.example.pawko.splitfixture`, version 1.0.0, build 1 |
| `2.nshpkg` | `909a9c3d635d6955c7f3c29b5e45867af564bb5d6a1a3c8c410fc7b387b995b7` | same app/version, build 2 |
| `root.pub` | `8c1aeba473be9135e4a5e1ee9a3aea4cdd8ee7da862c4b3087a5f377ebcd40f1` | independent public **test** root only |

Both require NSH runtime >= 0.11.1. The signed declaration has empty network
hosts/HTTP and filesystem read/write, empty process execution/environment and
false process exit, clipboard, picker, openUrl and statusBar. The page needs its
own per-app `Storage`; it requests no host calls, external network or filesystem
access. A host must explicitly set an empty/narrow per-view grant and resource
limits; the signed declaration alone is not evidence that a host enforces them.
The signing root and release secret were generated inside the test signer
process and never written to disk or shared. The packages contain source, no
QuickJS bytecode; the official CLI verifies them and the runtime uses source.

The page, split calculation (a TS port of the Rust cents rule), storage and
`resetHalf` callback were authored as test fixtures. Only the actual JSX button
in `model-reset.generated.txt` came from the local model. It calls the existing
callback, which changes the three weights and saves them; no amount is
hardcoded in the generated fragment. The first model fragment and its repair
used unavailable NSH imports. An independent inline generation then produced a
button with raw text in a `View`; `nsh check` passed but isolated `nsh build`
rejected that raw text. Feeding that specific compiler diagnostic back produced
the exact fragment with SHA-256
`5797b7971c0cfd737b90bf4f9c8d6e80865f81c98e8dcede2bfe5aabe0169fac`.
Its request hash was
`b7ba29f0164a0ad0f711b3ed9b284c2713c649e30cfca4cc9afeb88df9e5b393`;
235 prompt and 31 output tokens, `stop`, zero reported cached tokens, 8.0 s.
This was a small generated interaction and repair, not a generated full page.

The exact model output was inserted unchanged into a disposable fixture copy;
the known fixture callback and test were added separately. The candidate has no
new imports or host/network/filesystem calls. Explicit dependency and declared
capability inspection, NSH 0.11.1 `nsh check`, and separate builds for both
entries passed in the documented no-network, read-only-root container. A
separate host process using official `nsh-package` 0.11.1 created and signed
source-only packages using ephemeral keys. `TrustStore.verify`, host profile
compatibility and the official `nsh verify --root` passed; verified extracted
source was byte-for-byte equal to each isolated build output. The extracted
verified sources were then re-bundled and run by NSH's headless test runner in
the no-network container: 3/3 tests passed, including pressing the generated
reset control. These checks did **not** load `.nshpkg` through a Mac or Android
host, establish real per-view limits, exercise a platform picker, or prove
OS-backed persistence.

For a fresh build 1 with 300.00 total, the initial equal-weight values are
100.00 / 100.00 / 100.00. After the test drags all three sliders, they again
happen to be 100.00 each; pressing `Reset half shares` sets weights `[2,2,1]`
and gives 120.00 / 120.00 / 60.00. Pressing `Add ten` gives total 310.00 and
124.00 / 124.00 / 62.00. The headless revision test passes a saved `Storage`
snapshot to build 2 and checks those values and inputs; it is not an OS app
restart or cross-device synchronization.

To verify the **original** handoff artifacts without changing them:

```sh
cd /tmp/pawko-nsh-v08-exchange.2P0kbKov/split-interaction
shasum -a 256 1.nshpkg 2.nshpkg root.pub
/path/to/nsh-0.11.1 verify 1.nshpkg --root root.pub
/path/to/nsh-0.11.1 verify 2.nshpkg --root root.pub
```

To reproduce source assembly and isolated testing, run
`python3 personal/nsh_split_fixture/prepare_model_test.py /new/disposable/input`,
then use the previously documented no-network container with that input and
explicit `nsh check` followed by `nsh build` for both `App.tsx` and
`Revised.tsx` to separate disposable outputs. Run `cargo run --offline --locked
--manifest-path personal/nsh_split_fixture/signer/Cargo.toml -- <build1-dir>
<build2-dir> <new-output-dir>` on the trusted host, outside the build container.
The signer emits a fresh public root, packages and verified sources with new
hashes; it does not retain private keys. Verify each with the CLI, compare each
verified source with its build output, substitute `verified-1.js` and
`verified-2.js` for the test's two `open` entries, and run `nsh test` inside the
same isolated container. Do not use this test signer or root in production.

The independent 71 probe was extended to instantiate an `AlbumGuard` that
implements only `check`: its default `copy` returned `deny`. An unimplemented
`Desk.UI.operationAt` threw `此平台尚未接入安全另存` with zero new files,
and did not fall through to the unguarded `operation`; the extended probe
passed with the same positive and negative results above.

### Android signed split fixture report, f101a39

Read-only review of Android worker commit `f101a39c7007bca45100cd8aabc044c49c196fcd`
confirms its fixture hashes match the original two packages and test root in the
c617821 handoff. The worker reports that on an isolated Android 15 API 35 arm64
emulator, official NSH 0.11.1 `NshTrust.openPackage` verified each original
package and `NshView.runPackage` loaded it directly, with `{}` granted
capabilities and configured limits. Their reported test performed real
simulator touch events: reset showed 120/120/60 for 300; adding ten showed
124/124/62 for 310; upgrading to build 2 and force-stopping/restarting the test
app retained those values in that app's private storage. Their test script and
assertions are in that commit; this worker did not rerun Android.

This is a separately installed synthetic test app, not the production personal
app or a physical phone. Only its reset control was model-generated; page,
calculation, and storage were manually authored. It does not prove complete
on-demand page generation, account isolation, cross-device synchronization,
production host integration or enforced runtime limits. Mac has CLI signature
verification for these same packages, not a verified host load in this worker.

### Draft, signed version, restart and rollback integration

`personal/test_version_handoff.py` verifies the original public package/root
hashes and exercises `Drafts`, `Versions` and the official Rust verifier together
against those bytes. The local test passed: Alice's 300.00 synthetic draft and
build 1 were saved and verified; a modified 310.00 draft survived rejection of
both an unattested tampered package and (under deliberately permissive test
attestation) its invalid signature. A denied build-2 activation kept build 1;
Bob saw neither Alice's draft nor version and could save his own 90.00 draft.
A new Python process reopened Alice's saved 310.00 input and verified build 1,
then activated build 2 exactly once despite a repeated request. Attempting to
activate the older signed build afterward was rejected and build 2 remained
available. Two activation records remained.

Reproduce against the unchanged original public local artifacts:

```sh
PAWKO_SPLIT_FIXTURE=/tmp/pawko-nsh-v08-exchange.2P0kbKov/split-interaction \
PAWKO_TEST_VERIFIER=/path/to/personal-trust-verify \
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s personal -p test_version_handoff.py -v
```

The verifier is built with the locked `personal/trust` Cargo manifest. Test
callbacks simulate authenticated users, grants and isolated-build attestation;
the test's exact package-hash allowlist is not a production attestation
service. The process restart is a local Python process, not a native app restart
or cross-device test. Whole-database rollback remains dependent on a protected
external monotonic anchor; neither the test nor SQLite supplies one.

## Full business-page generation follow-up, 2026-12-28

This follow-up did not replace either original signed package or the manually
written fixture. The same independent local MiniCPM-o Q4_0 model and
loopback-only server identified above received only synthetic natural-language
requirements, the public NSH API description, and its own earlier output; no
ledger, credential or signing material was sent. `personal/generate.py
--business` requested a three-person editable travel page and then a child-half
revision using the existing `split` contract and a stable input key. The two
raw outputs and request metadata are preserved under
`personal/evidence/business-1890/turn-{1,2}.{txt,json}`.

The calls stopped normally, with 581/624 completion tokens, zero reported
cached prompt tokens, and 59.76/82.95 seconds. Request SHA-256 values were
`ef146001c3e9b2d7eb31a1f53335b9f34cba07bd91eb665d805492174085b187` and
`860f82ece734f0b403b7ccd405dceffe6fcd4d0d6928b2b8a1c5c5982fc7db1a`;
output SHA-256 values were
`0ed4e86cfeb2d6eac68eddda94092193862a93abacfcec46f745c0504159ce56` and
`74598fe5df2a8d29f70278ec5cc69f68359a935b3753f16a10fcd51d3d1b050b`.
They included fenced text, imported the named `split` export as a default,
imported `Slider` from the wrong module, destructured NSH signals as React
hooks, misused `mount` as an effect, read async storage synchronously, used
invalid 100/100/50 weights and did not expose an editable total. The second
added a half-weight default but did not establish restoration or actual UI
behavior.

`--business-repair` fed the concrete check failures and the second synthetic
output back once. The 614-token response stopped normally in 82.74 seconds,
with zero cached prompt tokens; request SHA-256
`b91e873d3d00065b7fb70864ec0326e8f984f6a2c8aedba4cb9d30490f42bc6c`,
output SHA-256 `66ff279b02c88d5e99ccc2a27595386614e0c55817c3f88d6c1852d451db1ec7`.
It awaited one storage read but still imported core components from the wrong
module, imported `split` incorrectly, destructured signals, misused `mount`,
used out-of-range weights and lacked editable total. The unmodified raw answer
and request metadata are `repair.txt` and `repair.json` in that evidence
directory. All three were rejected by a conservative post-check as
`invalid_signal_api`, before build or load. The small diagnostics do not certify
any candidate that passes them.

A separate two-turn `--business-view` experiment asked the model to generate
only the full business UI while a trusted host owns calculation and persisted
state, leaving component/layout choice open. Its raw answers are `view-1` and
`view-2` in the same evidence directory. They took 65.40/128.08 seconds and
773/955 completion tokens; both stopped normally and reported zero cached
prompt tokens. Their output SHA-256 values are
`5449261e39a7703d76631fc38e10e334b70670805d71473da48b97119a09e021` and
`ebd4a696908a0687406433dc3a4b7166fee952406d248be14341fb8d3f4be14a`.
Both mixed React/HTML event types and unsupported NSH imports, duplicated the
child by rendering all three amounts as adults and then a child again, and did
not supply the requested proportional graphs. The revision used a hardcoded
weight and bypassed the host's half-rule callback. Post-check rejects them as
`incompatible_nsh_api`; `classification` in the captured metadata reflects an
earlier diagnostic that was subsequently corrected, while
`postcheck_classification` records the current check. Neither module was built,
signed or loaded. A passing static check would still require dependency,
capability, compatibility, isolated build, signature and runtime verification.

Reproduce with the existing local model and server paths specified earlier:
run `personal/generate.py --business --out /new/empty/path`, then
`--business-repair /that/path/results.json --out /another/new/path`; the separate
`--business-view --out /third/new/path` performs the host-owned-state
experiment. Each command also needs `--server` and `--model`, starts its own
loopback process and shuts it down. The test
`python3 -m unittest discover -s personal -p test_generate.py -v` checks that
the recorded failure samples remain rejected. Full business-page generation,
real model-generated drag behavior, 300-to-120/120/60 calculation, live graphs,
and preservation after model-generated revision remain **unverified**, not
passed by the separately hand-authored control fixture or reset button.

### Historical N01–N08 evidence boundary

| Case | Current relevant evidence | Still required |
|---|---|---|
| N01 | Local model full, JSON-structured and segmented attempts failed; Android f101a39 loaded fixed original signed packages | Working generated business page from main conversation, two production hosts and unchanged host-package hashes |
| N02 | Handwritten rule/UI fixture and Android simulator measured three drags, 300 conservation and 120/120/60 | The same behavior in an independently checked model-generated business page and actual product flow |
| N03 | Local SQLite process restart and user isolation; Android fixed fixture survives emulator force-stop and isolates two test-host storage mappings (42517f0) | Authenticated product users, old links/caches, paired devices and actual synchronization |
| N04 | Android 6828e93 reports a separate synthetic host-call counter denied after revocation through JNI/Rust; fixed split package never calls it | Effective denial of network/file/native operations and configuration-failure behavior in actual hosts |
| N05 | c41 failure and 71 one-shot synthetic Engine/Rust/adapter regressions, Android legacy denial report | Real picker/system authorization, actual old-page operations, true-device and in-flight outcomes |
| N06 | Official verifier negative samples and local monotonic-version test; Mac developer reports isolated trust-process verification e16c6d2, no split page load | Protected platform trust anchor, actual host denied upgrade and trustworthy recovery without resetting floor |
| N07 | No new result | View limits, audio interruption and unrelated task on actual hosts |
| N08 | Original signed-package queue, simulated offline/reconnect, two hard process-interruption points and one activation (3565596) | Real disconnected phone, preserved generated draft, reconnect activation once and independent phone build |

The local build-attestation and authorization callbacks in the version test are
simulations; no new model-produced signed package exists. The previous two
signed test artifacts and user input were not changed.

## Offline queue, interruption and reconnect integration

`Versions.resume` adds a caller-controlled offline gate over the existing
persistent queue: offline returns `waiting`; online stages the candidate,
verifies it and uses the existing atomic activation, returning `enabled` or
`already_enabled`. Connectivity, identity, user permission and build
attestation are trusted-host inputs, not inferred by this library. The separate
preview/enable transactions deliberately leave a retryable candidate if the
process stops between them. This changes the local activation record only; it
does not load a view or guarantee exactly-once external side effects.

`personal/test_offline_resume.py` passed with the original public test packages
and a verifier built specifically for this task. It used a synthetic Alice and
Bob in an isolated temporary SQLite database. Alice queued build 2 while a
simulated connection was unavailable, retained build 1 and modified 310.00
input; Bob saw no Alice queue or draft and kept separate 90.00 input. A child
process exited immediately after preview; a second child exited **inside** the
activation transaction via a temporary SQLite trigger. After each hard exit,
the restarted parent found build 1, unchanged inputs, one pending request and
one existing activation. Tampered candidates failed simulated build attestation
and, in a separate deliberately permissive attestation check, official
signature verification; neither changed the prior state. Reconnect enabled
build 2 once and the repeated request returned `already_enabled`; the database
then had exactly two activation rows including the original build 1, and Bob
still had no Alice version. This is local process interruption and a simulated
connectivity flag, not a network outage, native host load, OS-level permission
or physical-device test. The exact-hash attestation and authorization callbacks
are test fixtures and are not a production authority.

Reproduce using the unchanged public package directory and a separately built
verifier:

```sh
PAWKO_SPLIT_FIXTURE=/tmp/pawko-nsh-v08-exchange.2P0kbKov/split-interaction \
PAWKO_TEST_VERIFIER=/path/to/task-owned/verify PYTHONDONTWRITEBYTECODE=1 \
  python3 -m unittest discover -s personal -p test_offline_resume.py -v
```

For this run the verifier was built offline with the Rustup stable toolchain's
native `cargo` and `rustc` paths, wrappers unset for that process, a minimal
PATH and `CARGO_TARGET_DIR=$PWD/build/af7847e-verifier`. It did not use mbx,
change global settings, or remove caches. The whole-store rollback caveat and
need for a protected external monotonic anchor remain unchanged.

## Additional platform-worker evidence, read-only review

- Android `42517f0a0243e255d06dcfe4ae6556f88525852d`: the Android
  developer reports one isolated emulator test host with two synthetic identity
  mappings and separate trust/storage directories. A saved 310.00 and B saved
  320.00 remained separate on switching and reopening; destroyed old views
  rejected `send`. This is test-host mapping, not formal Pawko login or a
  system account isolation test, and the fixed split package made no host call.
- Android `6828e93c2677e1722285f0c29cf4327fdfdcf961`: a separate hand-written
  NSH module called `fixture.write` through JNI and the shared Rust `Policy`.
  The developer reports that a request paused before commit was denied after
  revocation, a new request was also denied, and an old permit remained denied
  after regrant; switching identities closed the old view and blocked the
  in-flight request. The write was a synthetic in-memory counter, not a file or
  the split package; the split original did not call this interface. The first
  screen-coordinate attempt failed to invoke the button and was rerun with an
  accessibility action.
- Mac `e16c6d2a740ff20effd10f98ed78e9089a61e649`: the Mac developer reports an
  independent test process using the shared trust snapshot to verify both
  original split packages, accept build 2, reject build 1 afterward, and deny a
  missing trust-state file. This verified signatures and version state only;
  the split page was not loaded or run in Mac AppView.

These are read-only reviews of the respective developers' reports and test
sources, not reruns by this worker. They do not establish formal login, OS
permissions, production personal-app integration, external-component authority,
real split generation or a two-device physical acceptance.

## Local structured-generation and type-check follow-up

The available independent local model/inference inventory was checked without
new downloads or use of the live 42616 service. The existing MiniCPM-o 4.5
Q4_0 weights and local llama-server identified earlier are usable, but previous
full-page outputs failed NSH API checks. The server's local `--help` exposes
GBNF grammar and JSON Schema options. The NSH v0.11.1 local type declarations
include `signal`, `mount`, async `Storage`, and `SliderProps` including its
`{value: SliderValue}` event. The LM Studio download directory also contains
an existing Qwen4 35B A3B MLX 6-bit model, about 43 GiB on disk, and MLX
backends. Its code-generation or grammar quality was not measured: this host
has 64 GiB total memory and `memory_pressure` reported 54% system-wide free at
inspection, so loading another model of that size risked the active environment.
Catalog entries or empty Hugging Face cache references alone were not counted
as installed executable models. No weights, caches, global configuration,
permissions, or other process were changed.

`personal/structured_generation.py` runs an independent loopback-only local
process with the same synthetic input boundary as before. It requests a JSON
Schema object containing source, grounds the prompt in the local NSH 0.11.1
type signatures and an existing split function, and leaves component and layout
choice open. JSON Schema constrains the response frame, **not TypeScript typing
or runtime behavior**. A complete page request reached the 1200-token limit
after 100.78 seconds; its JSON string was unterminated and the process therefore
never issued the second revision request. The partial raw response SHA-256 was
`bb3aead8297c778a176ab1600fd7ee6d6baf943749775c83601f76d2ec94ee6d`.
It already contained React-style `useState`, HTML elements, and invalid imports.
The exact synthetic raw response and metadata are in
`personal/evidence/structured-af7847e/full-{raw.txt,meta.json}`. It was not
parsed into a candidate, built or loaded.

A shorter JSON-constrained segment asked the model to choose the layout and
implement a reusable participant row using existing host calculation; it did
not prescribe a product component whitelist or provide a hand-authored page.
The JSON object completed normally in 41.54 seconds (322 completion tokens;
zero reported cached prompt tokens). Source SHA-256 was
`3780fbb6110dcb14e0d2d49e9186ba8bf0b8b55c7fdc3ed66a36c2aa1fe9ec04`.
It was copied unchanged into a disposable test manifest and checked, **without
loading or executing it**, by official NSH 0.11.1 `nsh check` with the pinned
TypeScript compiler in the earlier no-network, read-only-root container. It
failed: `nsh/base` has no `Box`, `Text`, or `useMountEffect` exports, and the
`Slider` change handler passed an event object where a number was required.
The result also omitted the requested proportional visual bar.

One bounded repair used those exact compiler diagnostics as feedback. Its JSON
completed in 44.57 seconds (332 completion tokens; zero reported cached prompt
tokens), source SHA-256
`cdb503434585c430919ba6491f53bf983a1c8c58bd154cae3a75495b4f894735`.
The same isolated type check still failed for the three unavailable exports;
the handler extracted `event.value` but did not narrow `SliderValue` from
`number | [number,number]` to `number`. It also still omitted the proportional
bar. Both full, unmodified segment sources and request metadata are retained in
`personal/evidence/structured-af7847e/`. No generated source was built, signed,
loaded or offered as a new test package, and the two prior handoff packages
were not changed. A JSON-schema success is not a successful NSH component.

Reproduce using the existing local model and server: run
`python3 personal/structured_generation.py --server /path/to/llama-server
--model /path/to/existing.gguf --out /new/workspace/build/output` for the full
request, or add `--segment` for the shorter component. To repeat the bounded
feedback, run `--segment-repair /segment/output/results.json` with a different
new output directory. Do not execute generated source. For static checking,
copy the exact source and the synthetic `nsh.json`/`tsconfig.json` from
`personal/nsh_split_fixture` to a new directory and run the documented
no-network container with the prevalidated NSH CLI and TypeScript compiler;
invoke only `nsh check`, with no host data mounts. Results can vary with model
and runtime; no deterministic model output or safety proof is assumed.

The minimal next step is to schedule a separate environment with enough
verified memory headroom for the existing Qwen4 MLX model, test its actual local
backend and structured-output support, then run the same independent official
NSH type and behavior checks on synthetic inputs. Its presence does not prove
it can generate this page. If that environment is unavailable, the blocker is
an unproven local model capable of producing type-correct NSH business UI and a
real revision; the existing manually authored page or model-generated reset
button cannot be substituted for it.

### Structured-plan experiment (task d8e6357c)

This is an experimental IR, not a product component whitelist. MiniCPM-o 4.5 Q4_0 and the existing llama.cpp 2.86.1 local server were used with synthetic requests and JSON-schema-constrained decoding, CPU inference, no prompt cache. The machine has 64 GiB RAM and memory pressure reported 54% free; the existing approximately 43 GB Qwen4 MLX weights were not loaded, so their runtime and generation ability remain unverified. No existing service was stopped and no weights were downloaded.

The model chose the four participants, their IDs, total, layout ordering and graph bindings for a 240-unit equal-share request. Its initial numeric-index response failed ID validation, and a single feedback attempt still used invalid member indices. The alternative ID-reference protocol produced weights 8/7/9/6, which independent semantic checking rejected despite structural validity; the earlier retained JSON records the structural result before the equal-share assertion was added. One feedback attempt specifically identifying this defect produced 10/10/10/10 and four graphs. Raw responses, prompts, timings, token usage and request hashes are in `personal/evidence/plan-d8e6357c/`; reported cached prompt tokens were zero. This is structured generation with constrained, hand-written transformation, not a model-written full TSX page.

`personal/plan_compile.py` translates validated nodes in model-selected order into official NSH components; `personal/plan_runtime.ts` is a manually written generic TS port of the existing Rust cents allocation, not a call into Rust. The compiler uses synthetic NSH Storage and supports 1–12 participants in this experiment; unsupported structures fail closed, and this limit is not a product design restriction. It has not established concurrent durable writes or real user isolation. Four focused Python tests cover variable participant count, bindings, escaping and requested semantics.

The corrected four-person plan was compiled, checked and built in an existing Ubuntu 26.04 container with network disabled, read-only root, dropped capabilities, non-root user and limited writable tmpfs. The official v0.11.1 package library signed the build using a transient in-process test key and verified it against its fresh public test root; the official CLI also reported valid, and verified source matched the built source. Full file SHA-256: package `8fb049f1f475012aa8aa2ad6290efe682bc4ed9cdf86e96b4212e8568be629ac`, root `04cabbfb382f781e9d43c440795f0db08c450e458099147ee303fc470258de73`. These ephemeral experiment artifacts stay under the independent workspace build directory and do not replace the original two handoff packages. No private key was saved.

Only after verification and byte comparison, the extracted verified source was loaded in the isolated headless NSH test, not in a platform host. Four independently dragged sliders gave amounts in cents `[3429,6857,6857,6857]`, `[4000,4000,8000,8000]`, `[4800,4800,4800,9600]`, `[6000,6000,6000,6000]`; each sums to 24000 and each associated graph width changed. `personal/evidence/plan-d8e6357c/short.test.tsx` is the test, and `personal/test_plan_compile.py` is the focused compiler regression. Reproduce by generating the short ID plan using `personal/plan_probe.py`, giving its semantic error back once with `--repair`, passing the normalized `plan` to `compile_plan`, placing `plan_runtime.ts` beside it, using the no-network NSH check/build procedure above, signing with `personal/plan_signer` using the native Rust toolchain and isolated target, verifying the package and comparing extracted source, then running the retained test against that verified source inside the same no-network container. The signer is a synthetic test helper, not a production trust or key-management implementation.

Independent platform evidence: Android developer commit `42517f0` reports two synthetic identity stores; `6828e93` exercises an NSH page through JNI and Rust Policy with a synthetic in-memory `fixture.write` counter and revocation. The original split package does not call this API. Mac developer commit `e16c6d2` reports an independent-process signature/trust check without page execution. Mac commit `ec9e163` reports application-process preflight for build 2 in a test-only build that still rejects execution; the production build omits that preflight. An independently handwritten AppView page was used for host-call denial and the attempted memory-limit test timed out; the split package was not run. These are developer-reported isolated results, not this worker's rerun, formal login or system authorization, production split-page loading, or real-device acceptance.

For the three-person request, the initial model plan named Alice, Bob and Charlie without identifying the child and was rejected before build; its 17.54 s response and error are retained. A single feedback message requested a clear child label. The corrected first response (23.39 s, 210 output tokens) selected Alice/Bob/Child with equal weights, and the second natural-language request produced the same IDs with weights 10/10/5 and a changed title (31.94 s, 214 output tokens). Both passed separate semantic and layout checks, NSH 0.11.1 offline type check and build, official library and CLI test-root signature verification, and byte comparison of extracted source. The test signer assigns build 1 and build 2 in argument order; its output `app.json` contains only an ID, so these numbers are test signer metadata and must not be treated as an independent anti-rollback test. The exact raw prompts and model responses are in `travel.json` and `travel-repair.json`.

The new independent public test artifacts are `/tmp/pawko-nsh-v08-exchange.2P0kbKov/plan-d8e6357c/`: app `com.example.pawko.planexperiment`, build 1 SHA-256 `21b608f77f8434a511cda509d2815876078776ce5679022f643ce0defacce0f8`, build 2 `e6420463386c408a8499fd741bb95068ff28999922a5036f09e67b94a89f8156`, public root `dd6b39dd003018dd27c8cc3316f1a3505ecbbe770e5425f8bf42b0f83bf09aca`. They declare no network hosts or filesystem paths. Verify each with the official CLI `nsh verify plan-1.nshpkg --root root.pub` and similarly for build 2; use only an isolated test host that independently authorizes, enforces limits and verifies before loading. No production enablement is authorized or implied.

Headless test `personal/evidence/plan-d8e6357c/travel.test.tsx` ran only the verified extracted sources in the network-disabled container. Three independent drags produced cents `[6000,12000,12000]`, `[7500,7500,15000]`, `[8824,8823,12353]`; all total 30000 and the relevant graph changed each time. The synthetic Storage snapshot retained weights 5/5/7 when the revised source was opened, and a fresh revised instance showed 120/120/60. An earlier test run incorrectly expected weights 4/4/4 after the same drags and timed out; corrected to the observed 5/5/5, then varied the child drag and asserted 5/5/7 for the final test. This is a headless snapshot passed to a new test engine, not a process restart, platform disk persistence, cross-user isolation, actual Rust calculation, direct signed-package host loading or full personal-app acceptance. The generated plan makes structural and binding choices within the experimental IR; the calculation, storage and TSX compiler are handwritten, so it is not direct model-authored TSX or evidence that arbitrary layouts can be generated.

The next step is a host-authorized test of these exact hashes with real per-user storage and restart, together with a true capability and resource boundary; broadening generation beyond the experimental IR requires a suitable local code model or independently designed safe intermediate representation. Qwen4 remains an untested candidate only when measured available memory is sufficient. N01–N08 remain incomplete for formal hosts, real devices, full model-authored UI, durable recovery and platform authorization; existing tests and the original handoff packages are unchanged.

### Shared Rust primitive (task 27e749586e02)

The `personal/shared` Rust crate reuses `personal/split.rs` and `personal/policy.rs` directly, with host-provided synthetic identity and scope. Its SQLite drafts and pending-request schema matches the existing Python `Drafts`. One native macOS Rust unit test writes and reopens a temporary DB, invokes Python `Drafts` to read that Rust state and enqueue a second request, then reads both requests in Rust. It checks 300.00 split 120/120/60, three independent weight vectors summing to 300.01, largest-remainder `[34,33,33]`, duplicate and conflicting request IDs, revocation, session switch, an old ticket from another service instance, and Alice/Bob draft isolation. Together with the two reused module tests, native rustup Cargo offline reported 3 passed, 0 failed. This is a test of a Rust library and synthetic identity, not a page-host call, Android or system authorization.

Exact test command (set `ROOT` to this isolated checkout):

```sh
env -u RUSTC_WRAPPER -u RUSTC_WORKSPACE_WRAPPER -u CARGO_BUILD_RUSTC_WRAPPER -u CC -u CXX \
 PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin \
 RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc \
 CARGO_TARGET_DIR="$ROOT/build/task-27e749586e02-target" CARGO_INCREMENTAL=0 \
 /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo test --offline \
 --manifest-path "$ROOT/personal/shared/Cargo.toml"
```

The generated plan compiler still uses its previous hand-written TS allocation and Storage snapshot: it has not been connected to this Rust service, and no new package was produced. The new Rust queue has no activation or recovery API, JNI or Swift ABI, protected trust-store integration, persistent session lock across processes, or real host identity and permission enforcement. In particular, current SQLite activation and official NSH trust-store acceptance persist separately; an interruption after accepting a newer trust floor can prevent the previous version from reopening. A crash-consistent protocol with host-protected durable state, cross-process serialization and formal verifier/attestation integration must be designed and tested before enabling, including repeated and interrupted recovery and failed-upgrade preservation. Earlier Python queue tests are not a substitute. Existing signed artifacts remain unchanged.

### Experimental host-mediated split (task e51875c811f2)

The two synthetic model plans from `56c030f` were reused without new model inference. `personal/plan_host_compile.py` is handwritten translation of those plans: the page sends only `{total, ids, weights}` to `pawko.split.open` or `pawko.split.update`, and displays `{inputs, amounts}` returned by the trusted host. The adapter `personal/shared/src/page.rs` consumes host-owned app, title, source, expected member IDs and three Policy tickets; it calls the existing Rust split and draft service, preserving stored inputs on open and refusing mismatched IDs or a revoked write. The request/receipt contract and serialization requirements are in `personal/shared/README.md`. This is not JNI/Swift integration, actual host-to-page execution, protected system authorization or dynamic activation.

Both TSX outputs passed NSH 0.11.1 checks and build in the existing non-root, no-network, read-only-root limited container. The official package library signed with transient in-memory test keys and verified both outputs; official CLI verification succeeded, and verified source matched the built source. The new isolated handoff directory is `/tmp/pawko-nsh-v08-exchange.2P0kbKov/host-plan-e51875c/`: `plan-1.nshpkg` SHA-256 `09682edfa130b0b7926a046c7ce7c5a432d0741e18cffe02e724535bc80074d6`, `plan-2.nshpkg` `171eb9cafadee7bf1e3b221feaec685fcef8bf4b5d8c6a32ae2054f2669645fb`, `root.pub` `f9cf947b0427603f4708b3830b743ca2d537343e87ecf63afbca1e4292e6bf85`. Both declare exactly the two test host calls. Fresh build 1 defaults to 100/100/100 and fresh build 2 to 120/120/60 when the authorized Rust adapter is connected; reopening an existing user uses saved inputs. This expected page behavior has not yet been observed in either platform host. Old artifacts were not overwritten.

Native rustup Cargo offline tests reported 4 passed, including a Rust-only test of the adapter saving 120/120/60, reopening with different defaults, rejecting a changed member ID, and refusing a revoked write; 5 Python compiler tests passed. These are separate from the package check, not a claimed end-to-end NSH-to-Rust result. Host serialization across processes, actual signed package loading and system permission enforcement remain platform responsibilities.

### Isolated trust/SQLite interruption probe (task e51875c811f2)

`personal/test_trust_gap.py` and the test-only `personal/trust/src/bin/recovery_probe.rs` use the original signed split fixtures, the official NSH 0.11.1 `TrustStore` and existing Python `Versions` against fresh temporary stores. The Python test serializes its own participants with a file lock and verifies the exact queued candidate hash, official identity and build before accepting the official trust floor. This harness is evidence only: it is not the Android/Rust recovery API or a production activation protocol, its authorization flag is simulated, and no package is executed.

The test exits separate child processes immediately before trust acceptance (71), after official trust acceptance but before SQLite activation (72), and after SQLite activation (73). In all three cases the synthetic saved inputs remained `total=31000, weights=[3,2,1]`; activation count was respectively 1, 1 and 2. After the trust-floor advance the original build 1 was rejected by official verification even when SQLite still pointed to it, so the previous package cannot honestly be called usable at that intermediate point. The test then tried a simulated revoked authorization, a mismatched candidate identity, a missing trust directory and a trust directory missing its backup: all were rejected before a new activation. Two concurrent recovery processes under the test lock then both returned successfully, while the activation table contained exactly two total rows (one per original request), retained the inputs, and reopened build 2. Official trust continued rejecting build 1. No trust records were reset or old packages accepted to make the probe pass.

A first iteration of the added missing-store test accidentally changed the child DB argument rather than the trust-directory argument, causing three assertion failures; the argument index was fixed, and the complete probe then passed. Separate one-copy/missing directories and mismatched rows were created only in temporary synthetic tests; the original accepted trust store was not deleted or rolled back. Reproduce by building `personal/trust` binaries `recovery_probe` and `verify` with the native rustup toolchain, wrapper variables unset and a task-specific target, then run `PAWKO_SPLIT_FIXTURE=/tmp/pawko-nsh-v08-exchange.2P0kbKov/split-interaction PAWKO_TRUST_PROBE=$TARGET/debug/recovery_probe PAWKO_TEST_VERIFIER=$TARGET/debug/verify PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s personal -p test_trust_gap.py -v` with `TARGET` pointing at that isolated target.

The probe's lock, root, attestation, candidate snapshot and authorization are test-owned rather than platform-protected. It does not prove crash safety inside an official state-file write, power loss, hostile concurrent processes, cross-device synchronization, current OS authorization, Rust queue recovery or host loading. Loss or inconsistency of official state must continue to fail closed. The formal dynamic-enable path remains disabled until a protected and serialized platform integration with a recoverable intent and explicit permission recheck is independently tested.

The Rust-only page adapter regression was additionally extended after the first contract commit: three submitted weight vectors with total 30001 each preserve every cent; reopening with revised defaults keeps the submitted 5/5/7 input; after simulated write revocation the prior stored inputs and trusted source remain unchanged. This still does not exercise NSH host calls or real process/platform authorization.

### Rust queue and trust recovery (task c8194a901fae)

The shared Rust service now reuses its existing `requests`/`drafts` tables and the official `personal/trust` verifier. `preview_candidate` verifies a candidate and checks its host-provided build digest; `prepare_recovery` writes a durable intent for that exact request, candidate and prior current version; `resume_recovery` rechecks Policy, intent, official trust and candidate while an SQLite immediate transaction is held, advances the official floor and records activation/queue completion; `reopen_version` requires current official verification. See `personal/shared/README.md` for the host contract and protection requirements. The `recovery-test-hooks` feature is solely for controlled testing, never a production enablement switch.

The isolated Rust test independently hashes the original `host-plan-e51875c` build 1, build 2 and root to the values already listed above. A test-only pre-established build 1 trust floor and matching SQLite current-version row represent a previously installed package; it is not a test of initial installation. The Rust draft API then saved synthetic `30001` cents and weights `5/5/7`, queued the changed draft, verified and staged build 2, and persisted its intent. A child process exited with code 72 immediately after the official trust floor advanced and before the SQLite transaction committed. After reopening, the database still reported build 1 and retained the modified input, but `reopen_version` and official verification refused build 1; build 2 was verifiable. A missing candidate, mismatched candidate identity, missing official store, simulated revocation and switched identity each failed to commit. After restoring only the synthetic test candidate, two concurrent child retries succeeded under the shared SQLite transaction and exactly one activation row was recorded; a later retry returned false, current build 2 reverified, and input remained unchanged. An independently initialized lower-floor test store was refused against the build 2 database; no actual official trust record was reset or old package accepted for recovery.

Reproduce with `PAWKO_HOST_PLAN=/tmp/pawko-nsh-v08-exchange.2P0kbKov/host-plan-e51875c`, native absolute rustup cargo/rustc, wrapper environment variables unset, a new task-specific target, and `cargo test --offline --manifest-path personal/shared/Cargo.toml -- --include-ignored`. The ignored fixture test is explicit because the temporary package and public root are not committed. Current run: 5 tests passed including the fixture test. Signed test certificates are temporary. This is local test storage, simulated Policy grants, a controlled exit between calls and cooperating same-database processes; it does not prove an interrupted official trust-file write, power-loss durability, protected anti-rollback anchors, uncooperative or differently configured processes, system authorization, actual application loading or a native Android/Swift bridge. Formal dynamic enabling remains disabled.

#### N01–N08 evidence boundaries at this revision

| Item | New independent evidence | Remaining limitation |
| --- | --- | --- |
| N01 | `56c030f` structured plans and isolated packages exist. | Main-dialog creation and both platforms opening the new host-mediated packages remain untested. |
| N02 | Local Rust split tests cover 120/120/60 and integer-cent conservation. | No new host-mediated page drag or editable layout was observed on a platform. |
| N03 | The Rust recovery test preserves synthetic 30001-cent 5/5/7 inputs over process restart; identity switch rejects an old ticket. | Paired-phone data refresh and family-member access through lists, links and caches remain untested. |
| N04 | New test packages declare only the two listed host calls; Rust checks synthetic scopes. | Denied network, file and native-component attempts with failed configuration are not established by this test. |
| N05 | No new album export or directory-write test was performed here. | Existing independent album evidence must be assessed separately; recovery Policy checks do not prove zero album writes. |
| N06 | Official floor rejects old build 1 once build 2 is accepted; exact candidate and current package are reverified. | No new tampered, revoked, incompatible or denied-added-permission cases were run here; old build is unavailable during the trust/DB gap. |
| N07 | No new runtime-limit, voice interruption or concurrent-list test was performed. | Platform resource enforcement and real recording/playback remain untested. |
| N08 | A Rust queued draft, controlled process interruption and two concurrent retries led to one activation row while preserving input. | The test did not disconnect a phone or build endpoint, edit a title on mobile, or prove protected platform recovery. |

Platform developer evidence is separate and concerns the earlier `56c030f` packages, not the host-mediated packages used in this section. Android commit `1cbf400` reports Android 15 API 35 independent-emulator direct signature verification, three drags, preserved non-default values after upgrade and force-stop, and a second synthetic identity; its computation and storage are TS and test-host storage, not Rust. Mac commit `629e53c` reports CLI verification and isolated application-process preflight for those old plan packages, while rejecting execution and not loading the split page. Neither report demonstrates the new packages, official user login, real-device acceptance, or complete N01–N08.

Mac developer commit `b90db3c` separately reports CLI verification and isolated packaged-host preflight for the newer `1190124` host-plan hashes. Its test host rejected execution even after successful verification, and rejected rollback, identity/capability mismatch, tampering and missing state; it did not load either original package. This is distinct from the `629e53c` preflight of old `56c030f` packages and from any handwritten control calling Rust; none proves the generated host-plan page called Rust or that production dynamic loading is enabled.

### Cross-process authority and failure handling (task c4b3525afe61)

At baseline `27607d8`, two processes sharing a fresh test database reproduced the failure: process A obtained a `draft.write` ticket, process B called `revoke`, and A still wrote. The captured failed assertion and setup are retained in `personal/evidence/c4b3525afe61/baseline.txt`. The previous process-local Policy alone was insufficient; no platform behavior is inferred from that test.

The shared Rust service now stores the active test identity, grant scopes and generation alongside its existing queue and drafts. A successful grant, revoke or switch and the authorization recheck inside each protected database operation use the same SQLite lock; recovery rechecks after acquiring its transaction and before advancing official trust. `page::handle` retains its signature. `Service::initialize` is now explicit first initialization, `open` refuses absent/incomplete/legacy authority, and `grant`/`revoke` now return `Result` so callers must handle persistence errors. A successful revoke invalidates older tickets even after regrant; switching clears grants and invalidates prior sessions. The legacy Python entry rejects a database containing the authority table to avoid a new Python writer bypassing this check. Existing legacy databases are preserved but have no automatic migration.

In the repaired deterministic two-process tests, a Unix socket pauses process A after its initial permission check and before it takes the write transaction. Process B completes either revoke or switch before A resumes. For each of draft write, queue insertion and upgrade, the old ticket and a new unauthorized request were rejected; after a trusted fresh grant, the old ticket remained rejected and a new request succeeded. The attempted forbidden queue ID was absent, the previous Alice draft was unchanged by denied writes, and synthetic Bob's separate draft was retained. For upgrade, both the activation count and official trust floor stayed at the build 1 baseline across both denied cases. The pre-existing separate crash/retry test still checked official trust advance before database commit, one activation under two concurrent recovery processes, input preservation and missing trust rejection. This test uses synthetic trusted calls, a cooperating shared SQLite database, and controlled process synchronization, not an operating-system account or actual device.

A separate local failure test injects temporary SQLite abort triggers into grant, revoke and identity-switch transactions. Each operation returns an error, its transaction rolls back without changing the active identity or generation, the prior input remains unchanged, and that service instance rejects old tickets, new authorization and grant calls. After the trigger is removed, explicit `recover_authority` clears grants and advances the generation; an old ticket still fails, while a newly granted ticket can write. This does **not** prove that a failed revoke reached another process: until a successful durable revoke/recovery, the host must block all peers and keep the result unconfirmed. Revocation that waits behind an already-running write takes effect when its own transaction commits, so earlier committed work must be assessed separately.

Reproduce with `PAWKO_HOST_PLAN=/tmp/pawko-nsh-v08-exchange.2P0kbKov/host-plan-e51875c`, a task-owned `CARGO_TARGET_DIR`, native absolute rustup cargo/rustc, wrapper variables unset, and `cargo test --offline --manifest-path personal/shared/Cargo.toml -- --include-ignored`. The final run reported 7 passed, 0 failed. Independent legacy-only `test_drafts.py` and `test_offline_resume.py` each passed; neither grants permission to use those legacy writers on a protected installation. Missing/legacy authority fails closed in a separate temporary database, and repeated first initialization is rejected. No trust records or shared caches were cleared.

The coordination guarantee assumes all participants use this API, one protected database and the same trust directory, with authenticated host identity and protected installation state. It does not prevent direct SQL or an already-running old process with file access, replacement of both database and trust state, separate databases sharing the trust directory, system permission changes or view delivery races; hosts must enforce those boundaries. Formal dynamic activation remains disabled. Mac developer commit `8b58ad5` separately reports a hand-written controlled NSH page calling the `1190124` Rust adapter, with single-process revocation and process reopen; it neither proves this cross-process change nor executes a generated signed package. It was reviewed read-only and not rerun.

### Failed revocation across processes (task 5140414d4b9e)

In the `48b4d50` baseline, a fresh synthetic installation was shared by two processes. A held valid `draft.write` and `draft.enqueue` tickets; B's TEMP SQLite trigger aborted the revoke transaction and B exited. Both A's subsequent write and enqueue succeeded (`write_denied=false`, `enqueue_denied=false`). The failed observation is retained in `personal/evidence/5140414d4b9e/baseline.txt`; it is distinct from the earlier successful-revocation and local-error tests.

The experimental shared service now first commits an installation-wide stop marker, performs the authority mutation in a second transaction and clears the marker only in a third. The mutation's failure is still returned as an error and is never reported as a successful revocation. With a committed marker, the same two-process injected failure followed by B's abrupt exit code 78 left A's old draft, queue and `page::handle` attempts rejected; reopening a third service observed the marker and could not grant. The original synthetic 30001-cent 5/5/7 input and queue count remained intact. Explicit trusted recovery invalidated all old tickets, and freshly granted operations succeeded. A controlled socket paused an upgrade after its initial check; another process failed its revoke and exited, after which the in-flight upgrade was rejected, build 1 remained the official floor and activation count remained zero. Equivalent paused draft and enqueue paths were also denied. The existing crash-after-trust-advance and two concurrent retry test continued to show one upgrade activation and missing official trust rejection.

Separate process-death tests stopped the authority-change process immediately after a successful marker write and immediately after a committed revoke or identity mutation but before marker clearance. A different process and a newly opened service observed the retained marker, old requests failed, and synthetic inputs were preserved; after a switched identity, the old identity could not recover and a freshly authenticated new identity recovered explicitly. In a synthetic offline migration test, an existing `48b4d50`-shaped database was refused until the trusted exclusive `migrate_authority_gate` call created a blocked marker; explicit recovery preserved its old draft. No actual installation, prior trust record or shared cache was reset.

The stop marker cannot guarantee its own write. A separate negative control aborted the marker UPDATE itself: the revoke returned an error and the other process's old synthetic write still succeeded. This observed limitation requires an independent platform-owned, installation-wide stop gate closed **before** arming or mutation and held closed on any failure or uncertain result. Host control must also cover already-running old code, direct database access, non-database effects, protected installation/trust state and an exclusive reauthenticated recovery. This is not an implemented Android or Mac platform gate and no formal dynamic loading is enabled. A test iteration first failed because its Unix socket pathname exceeded the platform limit; shortening the synthetic filename fixed the test harness, not the authority code.

With the exact `host-plan-e51875c` test packages and native rustup toolchain, isolated target and wrappers disabled, `PAWKO_HOST_PLAN=/tmp/pawko-nsh-v08-exchange.2P0kbKov/host-plan-e51875c cargo test --offline --manifest-path personal/shared/Cargo.toml -- --include-ignored` reported 11 passed, 0 failed; the concurrent recovery case was additionally repeated three times without failure. These are local cooperating-process tests, not device, system permission, hostile-writer, power-loss or platform-protected-storage validation. `personal/shared/README.md` defines the required host gate, explicit migration and reauthentication contract; `page::handle` and the NSH page protocol are unchanged.

### Exclusive writer takeover (task dca78a431cf3)

The `65c49a7` negative control was rerun first: a synthetic marker UPDATE failure returned an error, yet another cooperating process using the old unguarded shared-service path could still write. The test passes because that unsafe behavior is its expected baseline; it is recorded separately in `personal/evidence/dca78a431cf3/baseline.txt`. No marker can guarantee its own persistence, so this task adds an opt-in testable host ownership boundary instead of another marker in the same failure domain.

`personal/shared/src/exclusive.rs` implements `ExclusiveHost`: one existing protected lock file is opened without symlink following and held with advisory exclusive `flock`; no request is allowed until explicit host-authenticated recovery invalidates previous grants. All service calls are routed through an `&mut` serialized `execute` entry, which fails closed after any error and checks lock-file identity before and after each operation. A new owner after process death starts unready and must explicitly recover; a failed recovery leaves it unready. This is a shared Rust host contract, not a JNI/Swift implementation or proof of a protected platform installation. The platform must authenticate identity, protect the lock/database/trust paths, prevent all direct Service/SQL and old-process bypasses, and coordinate non-database side effects.

A synthetic two-process test used the two original `host-plan-e51875c` signed packages and a 30001-cent 5/5/7 draft. The owning process held tickets, queued an operation behind its serialized host, and a persistent SQLite test trigger made the stop-marker update fail. The queued write, old-ticket draft write, enqueue, `page::handle` and upgrade calls all returned errors, while a second process was refused ownership; the original input and zero upgrade activations were checked on disk. The owner was then forcibly killed while holding the lock. A takeover could acquire ownership but could neither execute nor recover while the synthetic marker fault remained. After the test removed only its own trigger, a fresh owner still had to explicitly recover and regrant; its old unauthorized request was rejected, input was preserved, build 2 was enabled once and an identical retry returned false. A later owner explicitly recovered again and rejected a ticket from the prior service instance. This demonstrates cooperating-process behavior on the local test filesystem, not recovery from an actual disk failure or OS-protected storage.

A separate synthetic legacy database was rejected by ordinary acquire, then explicitly migrated under the exclusive host lock; recovery preserved the old 30001-cent input. It did not reset trust or an existing installation. An initial parallel test run observed a transient `installation already owned` during test migration; the migration test now retries only this fail-closed busy result for at most one second. The earlier serial and parallel runs each reported 13 passed; after adding a lock-replacement regression, the final serial run reported 14 passed with the existing fixture-backed crash/concurrent-recovery checks included. The replacement test detects an altered lock before the next request; it does not prove that a malicious concurrent replacement cannot race a write. Reproduce with a new task-owned target, native rustup cargo/rustc, wrapper environment variables unset, `PAWKO_HOST_PLAN=/tmp/pawko-nsh-v08-exchange.2P0kbKov/host-plan-e51875c`, and `cargo test --offline --manifest-path personal/shared/Cargo.toml -- --include-ignored`. The lock is advisory and the test uses cooperative code, a test-owned directory and simulated identities; actual platform access control, malicious or legacy writers, protected anti-rollback state, power loss, device execution, system authorization and production dynamic activation remain unverified.

### Selected-input handoff in two isolated installations (task d6b0b65fe5a0)

PRD v0.8 ID-01–04, MEM-03 and chapter 21 allow the same user to bring a selected module version and explicitly allowed content to a paired device; the destination checks its own permissions. Original files, credentials, OS permissions and account keys do not automatically follow. The existing `core/Link.java` confirmation says task summaries and control, and `core/Engine.java` sends/receives those task records and separately approved job transfers; this test did not extend that consent or claim that protocol transmits personal-app inputs.

`personal/shared/src/handoff.rs` provides an opt-in local contract under `ExclusiveHost` for an already host-authenticated and explicitly consented same-user peer: the sole exported object contains app ID, build, package SHA-256, monotonic sequence and the selected split inputs `{total,ids,weights}`. It contains no source, database, identity credentials, private keys, permissions, tickets or trust records. The recipient independently reopens its locally verified package and checks its own Policy tickets, host-bound peer, expected module member IDs and locally captured input snapshot. Its data update and per-peer replay receipt use one SQLite transaction. Exact duplicate returns false without overwriting; stale/conflicting delivery, incompatible version or local edits since the captured snapshot fail. The host must protect first-time replay-state setup and authenticate the peer and frame itself; no packet authentication, real transport or platform authorization was implemented.

The fixture-backed local Rust test created two different temporary installation directories, exclusive locks, SQLite files and independently initialized NSH 0.11.1 trust stores for synthetic `alice` on devices A and B. The two existing host-plan package hashes and public test root were independently checked. Each test installation verified and accepted build 1 into its own trust directory; its baseline current-version database row was deliberately seeded by test-only code inside that installation's `ExclusiveHost`, so this is not evidence of a production first-install flow. All subsequent draft, export, import, version-update and reopen writes used the two exclusive hosts. Only the in-memory business packet crossed the test boundary; no database, ticket, key or trust state was transferred.

A saved 30001-cent 5/5/7 input on A produced Rust amounts 88.24/88.24/123.53 yuan. B independently reverified build 1, granted its local synthetic scopes, imported the selected input and reopened the same result. A next exported the same input with a new sequence; B accepted it, refused a conflicting same-sequence payload and an older-sequence delivery, and retained its input. A then exported a later revision, B independently changed its input to 4/5/7, and an exact retry of the last accepted packet returned false while the later packet with the stale local snapshot was refused; B's input remained unchanged. Wrong peer user, an unexpected authorization field, a revoked local import permission, a new unauthorized request and A's revoked old-device ticket on B were rejected. B then locally verified and enabled build 2 using its own trust and recovery path, reopened its own 4/5/7 input and calculated 75.00/93.75/131.26 yuan; old build-1 delivery was rejected. A's trust floor remained build 1 while B's became build 2. A synthetic second user on B saw no Alice draft and received a fresh 300-yuan 120/120/60 default; after switching back and reopening the B host, Alice's modified input and Rust calculation remained intact.

With native rustup cargo/rustc, wrappers disabled, independent target and `PAWKO_HOST_PLAN=/tmp/pawko-nsh-v08-exchange.2P0kbKov/host-plan-e51875c`, `cargo test --offline --manifest-path personal/shared/Cargo.toml -- --include-ignored --test-threads=1` reported 15 passed. The two hosts and deliveries are synthetic in one local test process, not two physical devices, an authenticated network or actual NSH view loading. Platform enforcement of pairing consent, revocation/session serialization, protected identity, frame limits, replay-state recovery and storage, mobile offline behavior, true account isolation and formal dynamic activation remain unverified. The experimental packet is not sent over the existing protocol.

N01 still lacks main-dialog creation and both-device loading; N02 has isolated Rust arithmetic but no new device interaction; N03 gains only this synthetic two-installation local handoff, not paired-device or real-family acceptance; N04 and N05 gain no new platform permission or album evidence; N06 includes separate local package verification but no new full host capability validation; N07 gains no resource/voice test; N08 gains no real offline phone/build reconnection test. Existing earlier platform evidence and both original packages are unchanged.


For N05, read-only review of Mac developer commit `5babaa1` shows an isolated hand-written NSH page using `65c49a7` with a test supervisor coordinating cooperative writers: it reports successful revoke/switch, failed-authority-write recovery and preserved synthetic input, while explicitly requiring external exclusion if the stop marker itself cannot be written. Mac commit `c47bd0f` separately reports a hand-written controlled AppView using `6f2afd2` ExclusiveHost: lock contention, simulated marker-write failure while the owner holds the lock, normal process exit, explicit recovery and input preservation. The latter does not prove a queued callback, forced crash, system authorization, all production write paths or dynamic loading. Neither result is this worker's rerun, generated-package execution, real album-file authorization or cross-device acceptance.

### Personal-data connection boundary (task f1329a045c17)

PRD v0.8 ID-01–04, MEM-03 and chapter 21 require the same authenticated user, selected content and a fresh destination permission check; original files, account keys and OS permissions do not automatically follow. Read-only inspection of the existing `core/Link.java` pairing prompt and `core/Engine.java` message handling found consent for task summaries/control and existing task transfer records, but no exposed personal-app input message or two-sided selected-data approval. This does not establish a reusable authorized personal-data session API. No real connection was opened, no test business frame was sent on a network, and neither 42615 nor 42616 was used.

`personal/shared/src/delivery.rs` adds a default-deny interface for a future trusted paired transport and receiver, not a new pairing or authentication protocol. A host-only selection binds user, source, target, authenticated session generation, app, build, sequence, package digest and the exact selected input digest; both local and remote explicit approvals must match. The outbound path checks those host snapshots before handing any bytes to a transport, then checks the local ExclusiveHost, export scope, unchanged local input and independently verified current package. Its final transport callback is contractually required to recheck live session, identity and approvals under the real host's revocation serialization boundary; a possible sent frame without a matching authenticated durable-import receipt is `Unknown`. The receiving callback must hold an equivalent trusted boundary around the existing independently authorized `import_handoff`. No implementation for the existing Link is present, so `Unavailable` rejects every send and receive. A fake or dishonest trait implementation is not proof of authentication or authorization.

Three new Rust rejection tests used synthetic data. One created two isolated installation directories and test hosts, supplied a simulated already-paired state with no separate selected-data approvals, and asserted transport byte count zero, receiver-apply count zero and unchanged drafts; fake revoked pairing, changed identity/session and changed selected input also returned errors before transport/apply. Another ran sender and receiver denial checks in separate local test processes with separate synthetic databases; both used `Unavailable`, made no business-data connection, observed no database changes after setup, and the recipient's saved input remained unchanged. The process invocation passed only the temporary test directory, not a selected business packet. These are rejection tests and mock snapshots, not a successfully authenticated connection, device pairing or positive transfer. The earlier `4676112` local in-memory duplicate, conflict, upgrade and reopen test remains separately identified; it is not a reconnect or a two-process authenticated delivery.

The fixture-backed Rust suite was run with the native rustup cargo/rustc, wrappers unset, an independent target, `PAWKO_HOST_PLAN=/tmp/pawko-nsh-v08-exchange.2P0kbKov/host-plan-e51875c` and `cargo test --offline --manifest-path personal/shared/Cargo.toml -- --include-ignored --test-threads=1`: 18 passed, including the three new refusal tests. Host pairing/consent integration, authenticated control and acknowledgment, concurrent remote revocation, live positive transport, offline reconnect/retry, two-device upgrade/reopen, platform-protected storage and real devices remain unverified. N01, N02 and N04–N08 gain no new platform acceptance; N03 gains only these default-refusal tests, not actual paired-device handoff.

Read-only Mac developer commit `af5b25c` separately reports a hand-written controlled AppView whose update callback was held, then denied after simulated revoke or identity switch; a test-owned host process was terminated and a new host required explicit recovery and reauthorization. The old HostCall disappeared with the terminated process and was not replayed; this did not execute the generated signed package or prove OS protection, uncooperative processes, power-loss recovery or real device authorization. It was not rerun by this worker.

### Paired-device session and local selection (task e2583f44172a)

The original `core/Link.java` pair confirmation covers the user's own devices, task summaries and control; `core/Engine.java` has no personal-app selected-input message or authenticated remote-user binding. Local Vault authentication is per installation. As a concrete negative observation, two independent test JVMs with different synthetic local Vault users successfully completed the existing Link device pairing on a temporary `127.0.0.1` port. The successful device handshake must not be interpreted as evidence that both Vault users are the same person. No application business inputs were transmitted.

This branch adds a process-local `Link.PairedSession` observation and a trusted-host-only, in-memory `PersonalConsent` local selection record. The record binds local owner, current observed paired device, app, build, sequence and exact package/input digests; refusal, wrong owner, wrong target or changed input selection is rejected. Actual Link disconnect/reconnect and pairing revocation invalidated the old observation and selection in the test. This is only local selection, not remote consent, a send capability or same-user authentication. The peer's actual remote disconnect can be observed asynchronously, so this observation is not a sufficient final authorization for I/O.

`test/PersonalLinkProbe.java` paired two independent JVMs and separate synthetic Vaults over a dynamically allocated localhost port excluding 42615/42616; a second run used `4c0519f` core source in an isolated build directory for the old-protocol peer. Both passed pairing, reconnect and close; on the updated side the prior observation/local choice did not survive reconnect or revoke. Both test pairing decisions were simulated, and no personal-app payload was sent; the old peer has no local-selection interface. Java compilation used `javac 17.0.5 --release 11`. The existing JVM in-memory D01–D08 regression was rebuilt with independent fixture output and all eight passed. These are fresh synthetic local tests, not reuse of earlier scores, real-device acceptance or a positive personal-data link test.

The first unmet requirement remains a trusted cross-device same-user identity bound to the live Link session; the next requirements are independent per-transfer consent at both hosts, a session/revocation-serialized old-peer-compatible transport and acknowledgment, and a receiver bridge to `ExclusiveHost` and Rust `import_handoff` with independent package and local authorization. The current branch does not implement or mock those assurances. Consequently no 300.01-yuan business data, ticket, key or trust state was sent; no destination import, duplicate/reconnect delivery, receiver restart or positive end-to-end result can be claimed. Precise steps and the no-send boundary are in `personal/LINK_CONSENT_BOUNDARY.md`. The existing default-deny Rust delivery interface and production dynamic loading remain unchanged.

N01 lacks main-dialog generation and two-device view loading; N02 has no new drag or device computation; N03 gains this device-pairing negative identity observation only, not a verified same-user transfer; N04 and N05 gain no new permission or album-write validation; N06 gains no new module loading or policy validation; N07 gains no voice or resource-limit result; N08 has no new authorized offline delivery or reconnect retry. Previously documented local and platform results remain separate.

### 2026-12-28：配对与逐项选择的拒绝链（task_ab0b1c1b6151）

`Vault` 的用户目录是设备本地登记；`Link` 的配对确认只覆盖任务摘要和控制，其 `PairedSession` 只证明设备配对。产品确认目前没有与连接绑定的跨设备同人凭据及个人输入双端逐项授权流程，因此不能以同名、配对、测试布尔值或本地选择放行个人输入。旧协议及相册不变，正式动态加载和个人输入传输继续关闭。

本轮 `PersonalConsent.Direction` 区分本机发送和接收的目标设备；`PersonalReceiveBoundary.inspect` 只返回本地拒绝或共享层拒绝，任何异常均不得视为批准。平台接入时应先由可信宿主取得当前真实配对会话、核实本机解锁身份并发起本次明确选择，再按目标、应用、版本和输入摘要检查；仅本地选择并不证明对方同意。必须在可核实的同人身份、会话绑定的双方授权、断线撤权失效及平台到 Rust 的可信调用链实际存在并复测后，才另行考虑开放，不可将本轮测试回调当作权限提供者。`delivery::receive` 当前使用 `Unavailable` 默认拒绝；`ExclusiveHost` 错误后需停止副作用，重新核实并显式恢复，不能重用旧票据。

复测（仅本机临时合成身份、独立临时目录；无需真机，临时回环端口避开 42615/42616）：

```sh
export PAWKO_HOST_PLAN=/tmp/pawko-nsh-v08-exchange.2P0kbKov/host-plan-e51875c
export CARGO_TARGET_DIR="$PWD/build/task-ab0b1c1b6151-target"
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo build --offline --manifest-path personal/shared/Cargo.toml --example receive_deny_probe
/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo test --offline --manifest-path personal/shared/Cargo.toml -- --include-ignored --test-threads=1
mkdir -p build/task-ab0b1c1b6151-java
javac --release 11 -encoding UTF-8 -d build/task-ab0b1c1b6151-java core/*.java test/PersonalLinkProbe.java
PAWKO_RECEIVE_PROBE="$CARGO_TARGET_DIR/debug/examples/receive_deny_probe" PAWKO_TEST_ROOT="$PAWKO_HOST_PLAN/root.pub" java -cp build/task-ab0b1c1b6151-java pawko.PersonalLinkProbe
```

观察：Rust 19 项通过；两个独立 JVM 经真实 Link 完成设备配对、断开和重连，用户分别为 synthetic_A 与 synthetic_B。本地未选择时不调用共享检查；接收端单侧测试选择后，Java 将会话及选择的合成元数据交给本地 Rust 测试子进程，真实 `delivery::receive` 使用 `Unavailable` 拒绝，已有合成草稿不变且 SQLite `data_version` 无变化。重连使旧会话和旧选择失效，重新单侧选择仍被共享层拒绝，撤权后本地拒绝；Link 未发送个人业务帧。子进程自行构造测试输入，不代表平台 JNI/Swift 接入、双方确认或真实用户身份；身份切换由既有 Rust 单项测试覆盖，本轮未在真实 Link 会话中另测身份切换。无法测试接收前真实传输中途失效，因为未授权时从未发出业务数据。

版本和规则单列：`target_version_and_local_rule_without_input_transfer` 在独立测试安装中用公开根及 NSH 0.11.1 独立验证并接受 build 1，测试辅助代码在独占宿主内建立已验签基线；撤销 `version.open` 后旧票据拒绝，显式恢复并重新授权后可重开相同包。目标端自行提供 30000 分及 2/2/1，Rust 算出 12000/12000/6000 分，未接收其他设备的个人输入。首次测试在拒绝后直接复用停写宿主时得到 `host recovery required`；调整为显式恢复和重新发放票据后通过。这是宿主外包校验及 Rust 规则测试，既非版本网络传递，也未加载 NSH 视图。

N01–N08 本轮边界：N01 真实生成与跨设备完整体验未验；N02 目标端合成默认规则可计算；N03 同人及双方逐项授权缺失，个人输入拒绝；N04 本轮未重测；N05 单侧撤权拒绝，系统权限和真实宿主另验；N06 独立安装只验证选定包及本地授权，未执行页面；N07 本轮未重测；N08 重连旧选择拒绝，授权后的真实个人输入转交和真机未验。既有平台证据仍以原记录为准，不移作本次结果。

### 2026-12-28：模型结构至共享 Rust 的独立接线（task_3b7e023ba23e）

原始两轮自然语言及本机 MiniCPM 结构化输出保留于 `personal/evidence/plan-d8e6357c/travel.json` 和 `travel-repair.json`；本轮没有重启模型或声称新生成。模型决定参与者、标题、权重、图形绑定及顺序；`prepare_host_plan.py` 校验原始输出和请求语义，`plan_host_compile.py` 人工转译成调用 `pawko.split.open/update` 的 TSX，计算、持久化及签名均由手写可信代码负责，实验 IR 不构成产品组件白名单。复用的第一次输出缺少明确儿童而被拒，反馈后两版分别为等份及儿童半份；本轮另以合成篡改第二版儿童权重验证拒绝且未生成候选目录。

使用 NSH 0.11.1、Linux 包 SHA-256 `e5e0d2682134d42f060d3e081e18db92f96632b795269995d5ddeb85867a2e23` 和现有 TypeScript 工具，在本机镜像 `bbf0c3acf77c`、无网络、只读根、无 capabilities、非 root、1 GiB / 2 CPU 容器重新检查及构建两版，均成功；构建 JS 与此前 host-plan JS 逐字一致。隔离外临时测试签名工具在内存生成密钥并使用官方库验签，官方 macOS 0.11.1 CLI 再次验签，验出 source 与本次构建 bundle 一致。新测试材料只留在 `build/task-3b7e023ba23e-signed`，不覆盖既有包：build 1 文件 SHA-256 `4ba0e64c1625cc6c587ee264ac82b85705a0e8348ef826608f0a250e5ec5c358`，build 2 `9968b257f98b9bfe0ca8617cdeeca3fbde4aaed465ad432767fe818cfc4f8be5`，公开根 `abd0d42bb65009b35929f5fea98aca18c17725914005a6a74bd2f79dc625f16f`；应用 `com.example.pawko.planexperiment`，能力仅 `pawko.split.open` 和 `pawko.split.update`。证书为短期测试证书、密钥未保存，不得用于生产。

新增 `page::dispatch` 在 `ExclusiveHost::execute` 内将两个精确方法分发到既有 Rust `page::handle`，未知方法及错误停用该 owner，调用顺序及责任见 `personal/shared/README.md`。对上述新包的合成测试使用独立验签及测试专用基线（直接种入与验签相符的 build 1 当前行，并非正式首次安装），由测试驱动分别提交 5/10/10、5/5/10、5/5/7 权重，金额均合计 30001 分；错误摘要的候选拒绝后输入不变，恢复并重新授权后验签升级 build 2。另一个新进程取得 `ExclusiveHost`、恢复、重新授权并验签重开，保留 30001 分和 5/5/7，金额 `[8824,8824,12353]`；撤销写入后旧请求拒绝，恢复后原输入不变，未知方法拒绝。模型改版语义检查失败和签名候选摘要错误是两个分别的负例，未证明所有无效改版都被识别。

复现时从新输出路径运行（以下路径均仅是本轮测试输入，不访问现场服务）：

```sh
export ROOT="$PWD" OUT="$PWD/build/task-3b7e023ba23e"
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_TARGET_DIR="$PWD/build/task-3b7e023ba23e-target" CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s personal -p test_prepare_host_plan.py -v
PYTHONDONTWRITEBYTECODE=1 python3 personal/prepare_host_plan.py personal/evidence/plan-d8e6357c/travel-repair.json "${OUT}-source-new"
mkdir "${OUT}-output-new" && chmod 777 "${OUT}-output-new"
docker run --rm --pull=never --network none --read-only --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m --mount type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly --mount type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly --mount type=bind,src="${OUT}-source-new",dst=/input,readonly --mount type=bind,src="${OUT}-output-new",dst=/output --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache --env NSH_TSC=/compiler/package/lib/tsc bbf0c3acf77c /bin/sh -c 'for n in 1 2; do cp -R /input/source-$n /tmp/app-$n && /tool/bin/nsh check /tmp/app-$n --offline && /tool/bin/nsh build /tmp/app-$n --offline -o /output/build-$n || exit; done'
/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo run --offline --manifest-path personal/plan_signer/Cargo.toml -- "${OUT}-output-new/build-1" "${OUT}-output-new/build-2" "${OUT}-signed-new"
/tmp/pawko-nsh-v0111.zxAK8q/extracted/nsh/bin/nsh verify "${OUT}-signed-new/plan-1.nshpkg" --root "${OUT}-signed-new/root.pub"
/tmp/pawko-nsh-v0111.zxAK8q/extracted/nsh/bin/nsh verify "${OUT}-signed-new/plan-2.nshpkg" --root "${OUT}-signed-new/root.pub"
cmp "${OUT}-signed-new/verified-1.js" "${OUT}-output-new/build-1/bundle.js"
cmp "${OUT}-signed-new/verified-2.js" "${OUT}-output-new/build-2/bundle.js"
export PAWKO_FLOW_PACKAGES="${OUT}-signed-new"
export PAWKO_FLOW_SHA1="$(shasum -a 256 "$PAWKO_FLOW_PACKAGES/plan-1.nshpkg" | cut -d' ' -f1)" PAWKO_FLOW_SHA2="$(shasum -a 256 "$PAWKO_FLOW_PACKAGES/plan-2.nshpkg" | cut -d' ' -f1)"
/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo test --offline --manifest-path personal/shared/Cargo.toml host_dispatch_saved_revision_and_denial -- --ignored --test-threads=1
```

完整共享 Rust 套件使用原 `PAWKO_HOST_PLAN` 测试根及独立 target 串行报告 20 passed；上述新包的定向测试及 Python 拒绝回归各通过。新包签名内容每次不同；复测时须独立核对本次生成的公开根和两包摘要，不能将命令中重新计算的摘要本身视为可信来源。

限制：本轮未加载 NSH 候选，也未让实际页面调用该 Rust 入口；测试驱动传入权重不等于 UI 拖动，Rust 子进程重开不等于平台进程及系统授权，容器构建也不证明宿主视图权限、内存上限或文件隔离实际生效。N01 模型完整现场生成未测，N02 UI 图形及跨层交互未测，N03 用户和跨设备授权未测，N04 非默认输入仅共享 Rust 测试进程持久化，N05 测试票据撤权非系统授权，N06 仅测试根签名与 Rust 升级，N07 运行时限制未测，N08 真机与双端未测；正式动态加载和跨设备传输保持关闭。

### 2026-12-28：官方 Headless 页面的 HostCall 边界（task_3d6d9ef08245）

原 `2ce22d9` 两个测试包与公开根未覆盖，复核文件摘要分别是 `4ba0e64c1625cc6c587ee264ac82b85705a0e8348ef826608f0a250e5ec5c358`、`9968b257f98b9bfe0ca8617cdeeca3fbde4aaed465ad432767fe818cfc4f8be5` 和 `abd0d42bb65009b35929f5fea98aca18c17725914005a6a74bd2f79dc625f16f`。新增测试用 `extract_verified_test_source` 使用官方签名验证、0.11.1 兼容检查和精确完整能力匹配后提取 JS；另根和错误 build 各被拒绝，提取源与对应此前断网构建 bundle 字节一致。提取本身不授予视图权限，也不建立正式信任存储。

在原先无网络、只读根、非 root、受限进程与资源的容器中，以官方 0.11.1 `nsh test` 对两份验签提取的页面执行真实 headless 滑块操作；`open({host:{handlers}})` 的处理器是测试 VM 的手写内存替身，金额、保存和撤权也由替身实现，**未接到共享 Rust 或平台系统权限**。三次依次拖动 Alice、Bob、Child，渲染金额分别为 `[9310,10345,10345]`、`[9643,9643,10714]`、`[10000,10000,10000]` 分，各次总额 30000，对应图宽分别 87、90、93 像素并与金额比例相符。额外拖动使测试内存权重为 `[8,9,9]`，在同一测试进程打开第二页后保留；测试布尔撤销后一次拖动遭拒且替身写计数增加 0。并非进程重启、Rust 计算、真实权限或平台持久化。

过程中的第一版替身余数循环错误地随每次加一重新计算循环上限，造成显示合计 29999；修正替身后才通过。第二次错误假设大幅拖动必然产生 `[5,5,7]`，实际同步调用使每次大幅拖动只变化一个权重，观察为 `[9,9,9]`；增加一次拖动后获得 `[8,9,9]`，原结果和限制均保留，不将其当作已证实的生产性能或任意拖动精度。最终独立脚本 `personal/evidence/task-3d6d9ef08245/run.sh` 1/1 通过；依赖原 `2ce22d9` 工作区中的短期测试包和本地工具，证书到期或路径缺失须重新生成并单独交接摘要。

官方源码中的 `nsh_engine::HostChannel::handle` 和 Android 0.11.1 的 `NshView.handle` / `NshHostReply` 可接收和回复页面调用；官方命令行 `nsh test` 的测试处理器运行在独立测试 VM，现成工具未提供将其绑定到本工作区 `ExclusiveHost` 的通道。现有无网络 Linux 容器只有 Rust 1.90 镜像，而这份官方源码声明 Rust 最低 1.97；本机 Rust 1.99 可用，但尚无已证明可限制候选及子进程的 macOS 运行隔离，因此本轮没有在本机加载候选，也没有下载工具链或放宽限制。Android 可执行的最小对接顺序、官方 API 及断言见 `personal/evidence/task-3d6d9ef08245/ANDROID_HANDOFF.md`；其中 JNI ABI、会话和权限仍须平台实现及实际验证。

N01–N08：N01 沿用旧模型输出，未做新模型推理；N02 本轮是官方引擎 UI 加内存替身；N03 真正用户、权限和跨端身份未验；N04 仅替身内存改版保留，非进程持久化；N05 替身拒绝非 Rust 或系统撤权；N06 本轮验签与能力比对，不证明宿主实际加载限制；N07 未验证视图运行时上限；N08 未验证两端或真机。不得合并这些证据为页面经 Rust 的同宿主验收，正式动态加载和个人数据传输保持关闭。

### 2026-12-28：同起点拖动定位及串行提交修正（task_7c98347146e3）

两个原签名包及公开根保持不变。使用先前已验签提取的 build 1 页面、官方 0.11.1 `Slider` 手写对照控件和同一 headless 真实指针手势，均从权重 10 开始；页面的 `HostCall` 由测试 VM 内存处理器回执而非 Rust。对照控件 `onChange` 实际事件、旧页面请求及最终值如下：

| 手势 | 对照控件事件及最终值 | 旧页面请求及最终值 |
| --- | --- | --- |
| 左移 30 | 9；9 | 9；9 |
| 左移 150 | 9、8、7、6、5；5 | 9；9 |
| 左移 150 后右移 150 | 9、8、7、6、5、6、7、8、9、10；10 | 9、10；10 |
| 连续两次左移 150 | 9、8、7、6、5、4、3、2、1；1 | 9、8；8 |

原因在手写 `plan_host_compile.py`：每次更新把 `ready` 设为 false，既禁用了滑块，也丢弃等待回执时的后续 `onChange`。这不是官方控件只产生一档；本对照不是 Android 或 Mac 真机行为。`run-baseline.sh` 保留该失败对照及完整事件输出，原包从固定 SHA-256 验签并提取，且不被改动。

修正将控件就绪状态与单个待确认请求分开：一次只发一个 `pawko.split.update`，正在等待时保留最新输入，后续回执不能覆盖较新的页面输入；错误时丢弃未发的输入、恢复最后一次确认回执、关闭交互并显示拒绝。该机制仅调度页面请求，宿主仍须串行复核权限、保证提交后再返回，待确认画面不是已持久化结果；真实撤权/切身份需要宿主终止视图。本地单测及官方 headless 验证错误处理，不能证明未接通的平台权限。

新候选放在 `build/task-7c98347146e3-signed`，由旧模型原始结构经修改的手写转译生成，未重新运行模型。离线容器检查、构建、内存生成的临时测试密钥签名及官方 CLI 验签通过；验签提取源与本次构建 JS 逐字一致，错误根及错误 build 拒绝。应用 `com.example.pawko.planexperiment`、build 1 SHA-256 `e0defa33fa04a6d97e1e6f404a58f71d69053e83f0891e3c4a924ddc3f15b49b`，build 2 `f807ec6f3316821f4401d5f0fbfffc1629b002696c1bdeb2ddd07ba709436627`，公开测试根 `7d8d6e8ef1ff64d30b5281789712a12c9c8c6938bc2d8bee8310ad2515813b93`，精确能力仍仅 `pawko.split.open` / `pawko.split.update`。测试证书短期有效，密钥未保存；新根是全新独立测试信任，不能证明从旧根签名的安装升级或被用于生产。

`run-fixed.sh` 的官方 headless 延迟处理器（测试 VM 中手写内存替身，30 ms）6/6 通过：短拖最后为 9，长拖请求 9、8、7、6、5 且渲染 60.00，反向恢复 10，连续拖到 1 且渲染 14.28，处理中并发数观测不超过 1。拒绝例实际收到一次调用，恢复已确认的 100 元并停用后续操作；三人各自拖动后模拟替身内存保存 `[5,5,7]`，同一测试进程内重开 build 2 保留。测试驱动会等待每一输入步骤，因此这不证明真实高频输入的所有队列交错。辅助 `cargo test` 用新包在独立合成安装验证 `page::dispatch`、验签升级及新的 Rust 子进程重开通过；这是手工构造请求的共享层测试，不是 headless 页面到 Rust 的联通。`test_plan_compile.py` 5/5 和 `test_prepare_host_plan.py` 1/1 通过。

可复现：从本工作区根运行 `personal/evidence/task-7c98347146e3/run-baseline.sh` 和 `personal/evidence/task-7c98347146e3/run-fixed.sh`；脚本固定检查相应包及根摘要、官方签名和精确能力后在断网容器测试，依赖本机保留的短期测试包、官方工具及 `bbf0c3acf77c` 镜像。重新生成新测试包先执行 `PYTHONDONTWRITEBYTECODE=1 python3 personal/prepare_host_plan.py personal/evidence/plan-d8e6357c/travel-repair.json <新源码目录>`，然后按上一节相同的只读、断网、非 root 容器配方检查构建，两版交由 `personal/plan_signer` 在隔离外使用内存测试密钥签名；新摘要和根每次变化，须重新核对及交接，不能覆盖旧包。

官方源码 `longbridge/nsh` 的只读快照为 tag `v0.11.1`、提交 `9b9260cd8ce04e797729e424c6188f79715bce85`，workspace `rust-version = "1.97"`、工具链声明为 stable。所核对本机 rustup 工具链是 macOS 或 Android 目标，现有 Rust 标签 Linux 镜像为 1.90，原 Ubuntu 构建镜像无 rustc；未找到可在该既有隔离环境直接复用的 Linux 1.97+ 工具链。官方 Rust `HostChannel::handle` 可注册真实回调，但 `nsh test` 的处理器只在测试 VM；当前没有经验证的 Linux 编译依赖和安全隔离路径将它与此工作区 Rust 宿主接线，所以未在 Mac 非隔离执行候选、未降版本或下载工具链。需要一个已授权且依赖完整、可离线构建官方 0.11.1 与共享 Rust 的 Linux 1.97+ 环境，并在受限容器设置每视图能力及资源后验证真实回调；Android 工作区仍可沿 `ANDROID_HANDOFF.md` 进行平台接线。

N01/N02 目前只是旧模型结构加官方 headless 替身；N03/N05 不具备真实身份与系统撤权；N04/N06 的进程重开和包升级仅独立 Rust 测试，未与页面联通；N07 未证明正式宿主运行时限制；N08 未做双端或真机。旧页面与新候选均不得据此开启正式动态加载或跨设备个人输入传输。

### 2026-12-28：现场两轮模型结构与独立测试根（task_3f712de00677）

复现入口为 `personal/evidence/task-3f712de00677/run.sh <不存在的新输出目录>`，实际在 `build/task-3f712de00677-repro` 完整重跑成功。它先检查系统可用内存及固定模型/推理程序摘要，以隔离临时端口启动独立本机进程，再依次进行语义检查、手写转译、断网构建、独立签名验签、共享 Rust 测试和官方 headless 测试；新目录、密钥、公开根及包每次不同。脚本不调用现场服务或联测端口，任何阶段失败均保留本次输出供复查；签名密钥只在测试签名进程内存中生成。该脚本不安装或加载正式应用。

本轮现场使用已存在的 MiniCPM-o 4.5 Q4_0 约 4.45 GiB（SHA-256 `0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947`），及 llama-server 1.1.0-dev `59b7165`（SHA-256 `fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19`），CPU 两线程、单槽、独立回环端口，检查时系统空闲约 61%，未下载权重或使用大模型。模型只收到合成自然语言需求、结构 schema、它自己的前文及验证反馈，没有既有方案、签名材料或私人账目；不依赖旧模型输出。完整提示、原文、每次验证错误、耗时、token 和参数摘要保存在本节目录的 `attempts.json` / `results.json`，重新运行的数据在 `repro-attempts.json` / `repro-results.json`。

首次输出 Alice、Bob、Charlie 等权但没有注明哪位是儿童，自动检查拒绝（17.70 秒）；第一次把校验错误反馈后仍未标识儿童，再次拒绝（24.39 秒）。额外一次有界反馈要求明确参与者角色，未指定成员名字或现成权重，模型自行给出 Alice、Bob 为成人、Charlie 为儿童，等权 10/10/10（33.88 秒）。以该**已接受的模型原文**为前文发出第二条自然语言，模型给出相同 ID、儿童半份 10/10/5 并修改标题（43.92 秒）；四次均正常结束，报告缓存提示 token 为零。复现运行也经历两次相同语义拒绝，第三次首版及一次改版成功；生成过程经 schema、参与者、规则、图形绑定和稳定 ID 检查，脚本另校验第二条请求紧随接受的第一版原文，记录不符则拒绝。

模型产出的是结构、参与者、默认权重、布局及规则变化；`plan_host_compile.py` 是修正后的手写 TSX 转译，`personal/shared` 是手写 Rust 计费、权限、保存与版本实现，不把它们标为模型直接写的完整页面。实际两版 TSX 在 `--network none`、只读根、非 root、去 capabilities、1 GiB / 2 CPU 容器分别通过 NSH 0.11.1 类型检查及构建；临时新根与同一测试应用 `com.example.pawko.planexperiment` 的 build 1、2 依次签名，官方库与 CLI 验签通过，能力只含 `pawko.split.open` 和 `pawko.split.update`，验签提取 JS 与本次构建逐字一致。

首次已交接的包及公开根只读路径为 `build/task-3f712de00677-signed`：build 1 完整文件 SHA-256 `d94e4643c56a7775db7fc9f77aef183fe7294da413b58150249d488ee3c5e81b`；build 2 `18970b71a8cf1946dc7e84cce5e4f31bb31b767ff84029ed82ba032e53275841`；新公开根 `b66495f5cc7276cde988f32a029d3cf181b73581eda6962737d4b37673eca2e8`。复现运行生成另一套根与摘要，不能与首次包混用；证书只供短期测试，旧包和旧根未覆盖，也不证明跨根升级。

官方 headless 在重新验签提取的两个页面上观察到：初次空白测试替身显示三人各 100 元；实际拖动 Alice 后测试替身保存的权重为 `[5,10,10]`，同一测试进程打开改版时保留，另一空白替身打开改版显示 120、120、60 元；替身模拟撤权后新写入计数为 0。这一组件测试的 HostCall 由手写 VM 内存替身计算和保存，不是 Rust、平台持久化、系统授权或进程重启。

另用相同新根和两包、合成身份 `alice` 和设备 `B`，通过 `ExclusiveHost`、正式版本验签/候选和 `page::dispatch` 的共享 Rust 测试：测试专用代码先种入已验签 build 1 基线（不是正式首次安装），手动发送 30001 分与 5/5/7 权重；错误摘要候选拒绝后原输入保留，有效 build 2 验签升级后由新 Rust 进程获取独占宿主、重新授权并重开，仍为 30001 分和 5/5/7、金额 `[8824,8824,12353]` 分；测试票据撤销后旧写入拒绝且草稿不变。该输入是测试驱动请求，不冒充来自上述页面。新根定向测试通过；旧固定根的完整 Rust 回归 20/20 通过；新输出记录、修复历史边界和不相关前文拒绝检查通过。

N01 新模型结构已现场生成，正式主对话及两端加载未验；N02 两种默认及继承仅在官方 headless 替身和独立 Rust 测试分开验证；N03 真正身份、换设备和跨用户授权未验；N04 真实视图和系统资源限制未验；N05 本轮没有相册及系统目录撤权实测；N06 新测试根验签、坏摘要与模拟票据拒绝已测，平台拒绝及可信回退未验；N07 未验语音及真实资源超限；N08 未验真实手机离线生成和重连。不能把模型、headless 替身、Rust 测试或其他同事的不同包证据拼成同一宿主端到端通过；正式动态加载和跨设备账目传输保持关闭。

### 2026-12-28：主对话请求到受控生成入口（task_38deba28b9c3）

只读核对当前 Mac `Pawko.submitText` 及 Android `PawkoActivity` 的文本都进入 `Desk.type`、`Commands.command`，现有主对话没有个人应用生成接线。共用 API 的预定契约 `eae1271` 和可编译实现 `f397c3c` 均只在本工作区；平台接入、选择界面和真实系统授权仍由对应宿主负责。依主人最新决定，本期不新增家庭成员档案、分人角色、声纹、本人入网或普通语音前置识别，不实现鉴权插件；保留已有本机解锁身份、会话与权限复核，个人输入跨设备仍关闭。

`conversation::enqueue` 按经宿主验证的用户、设备、视图和请求范围，将实际自然语言、可选的已验签当前版本 build 与包文件摘要作为不可变记录写入既有 `requests` 表；与业务输入 `drafts` 分开。新应用要求已存在且一致的官方信任状态、没有接受过该应用的版本，并由平台另行证明为经授权的新应用；改版再次验签确认本地当前包及 build。`conversation::open` 在新会话重新授权后以请求 ID 读回草稿，`claim` 需要独立生成和版本票据、重新核对状态并持独占宿主将状态从 `chat_pending` 原子改为 `chat_claimed`，然后才将该条请求与版本引用交给宿主回调。普通 `draft.read` 的 `pending()` 不列出这些带有会话文本的记录；队列重试同内容无副作用，不同内容冲突。同一请求已领取或已启用则不再触发回调；领取后进程故障、回调失败或交接结果不明，状态保持待核实，不能自动重投或声称成功。因为崩溃可能发生在领取提交与外部实际接收之间，这证明至多交接一次，不保证最终一定交付；恢复需平台核实后决定下一步，不重置状态。

`authorized_plan.generate` 接收受控回调交出的实际自然语言和仅由宿主核验的已批准版本结构，向可注入的模型调用传原文，不匹配任何固定测试句；缺少改版上下文、不完整回复或结构非法均拒绝。它只实现实验结构接口，非完整通用个人应用模型、不是组件白名单，也不自行鉴权、建立安全模型连接、签名或执行。实际宿主必须将原始请求和所选版本通过保护通道交给受限生成器，保证重认证、撤权、视图销毁和最终模型交接串行，撤权后阻断后续输出及预览并重新核权；不能把 Python 入口、配对状态或测试票据当作操作系统授权。`preview_candidate` 和 `version.enable` 继续分开，只有另外授予的版本启用票据才能完成测试中的显式批准，正式动态加载未开启。

真实模型路径为一次**合成**请求：“做一个旅行分账工具，三人可独立调整比例”。在本地测试中，`enqueue` 保存原文，独占宿主内重新核权后 `claim` 的回调经 stdin 把请求交给只接受此合成句子的测试进程；该进程启动独立回环 MiniCPM-o 4.5 Q4_0，模型正常结束、报告 129 输入/210 输出 token、缓存提示 token 为 0，返回三个成员及三个图形绑定。输入没有指定总额，模型自行选择 1000 分及 5/3/2 权重，不能解读为用户指定或正确的 300 元分账；原始回复及结构分别留于 `personal/evidence/task-38deba28b9c3/real-model*.json`。生成的是结构，TSX 转译和宿主计费为手写代码。真实模型不读取当前 `drafts.inputs`，没有私有账目或密钥传给模型。

真实模型返回后，测试独立检查三成员和结构，把测试专用 TSX 源与构建输出分别挂入去网络、只读根、无 Linux capabilities、非 root、1 GiB / 2 CPU 容器，经官方 NSH 0.11.1 检查构建；父测试进程用内存中临时生成的密钥签名，按测试根验证身份、兼容性、能力和候选。预览后 `reopen_version` 仍为 None，证明预览本身未启用；随后**测试代码显式模拟批准**，才调用现有 `version.enable` 恢复链。没有加载或执行该候选，临时测试包与密钥没有保留；测试信任库先接受一个无关的合成测试应用以生成一致状态，因此不证明平台首次建立信任记录。一次完整真实模型加断网构建的测试用时 42.24 秒，不是性能承诺。

离线改版使用同一临时测试安装、同一本机测试身份及经验证的 build 1 摘要，保存不同的合成改版原文，保持原 30001 分、5/5/7 输入。第一个全新 Rust 子进程在重新核权后调用**测试替身**一次，第二个新进程对同请求再次领取返回 false、替身计数仍为一；这不是实际模型离线恢复或两设备通信。另覆盖无效版本摘要、缺失官方信任、撤权后的旧票据、同 ID 不同请求、回调失败后 `chat_claimed` 不重试、身份切换后的旧票据与普通草稿枚举权限；没有授权的回调没有收到提示，原输入不变。完整 Rust 套件 21/21 与任意合成中文请求、缺少改版上下文和截断输出的 Python 测试通过。只使用测试身份、临时数据库、隔离包和独立 target，不依赖平台私有授权。

复测真实合成路径前确认本机余量及模型、服务器摘要（首次本轮复核分别为 `0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947` 和 `fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19`），并选择**不存在**的输出记录：

```sh
export PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin
export RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc CARGO_TARGET_DIR="$PWD/build/task-38deba28b9c3-target" CARGO_INCREMENTAL=0
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC CXX
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s personal -p test_authorized_plan.py -v
mkdir -p "$PWD/build/task-38deba28b9c3-proof"
PAWKO_CHAT_REAL=1 PAWKO_CHAT_SERVER=/Users/gouzi/.cache/lm-studio/extensions/backends/llama.cpp-mac-arm64-apple-metal-advsimd-2.86.1/llama-server PAWKO_CHAT_MODEL=/private/tmp/pawko-minicpmo45.ozo6uq8m/weights/MiniCPM-o-4_5-Q4_0.gguf PAWKO_CHAT_REAL_LOG="$PWD/build/task-38deba28b9c3-proof/NEW-real-response.json" cargo test --offline --manifest-path personal/shared/Cargo.toml conversation_queue_recovers_without_duplicate_or_cross_identity -- --test-threads=1
PAWKO_HOST_PLAN=/tmp/pawko-nsh-v08-exchange.2P0kbKov/host-plan-e51875c cargo test --offline --manifest-path personal/shared/Cargo.toml -- --include-ignored --test-threads=1
```

需本机已有上述模型、工具、NSH 0.11.1 Linux 构建物和 `bbf0c3acf77c` 镜像；真实测试专用进程拒绝非合成输入，建立独立临时端口并回收自身模型进程。结果存在 `chat_claimed` 与模型接收之间无法证明送达的窗口，实际平台需自行保护并串行化同一宿主中的身份切换和撤权；模型响应不能未经重新授权、验证和预览而执行。

Android 同事本地提交 `f33a93b` 的 `docs/ANDROID_NSH_SIGNED_SPLIT_20261228.md` 单列了三批固定包在 Android 15 API 35 隔离模拟器经官方 NshView/JNI/共享 Rust 的触控、升级重开及模拟撤权；其中现场结构批是先前 `d19ce7d` 的两包，不是本节这个主对话队列测试，也不是实时主对话生成。用户与成员均为合成数据，未证明正式登录、系统授权或真机。N03 分别记录所选应用与规则的独立复用、个人输入跨设备仍关闭，不能据此判整项通过；N01 主对话真正平台接线、N04 系统权限、N05 实际相册撤权、N07 真实限额及语音、N08 手机离线恢复等仍需平台验证。

### 2026-12-28：真实本地模型离线改版与方案 C 边界（task_85453bb3a675）

本轮按 v0.8 第 21 章完成在途工作，并只读核对已确认 v0.9 第 04、10、18、19、21、22 章。生产权限、撤权与恢复归宿主；不新增家庭成员、内置分人、声纹或插件，个人账目跨设备传输与正式动态加载仍关闭。`f397c3c` 的 `conversation::enqueue/open/claim`、请求和票据接口未修改，`ExclusiveHost` 与原有 `version.preview/enable` 继续使用；新增的 `offline-model-test` 仅控制测试目标，默认生产功能不变。`compile_chat_plan.py` 新增可选 `--build`（旧调用仍为 1），`check_travel` 可识别中文儿童标记，不构成产品组件清单。

运行 `personal/evidence/task-85453bb3a675/run.sh "$PWD/build/<新的不存在目录>"` 可复测；脚本检查已有本机小模型和推理程序的固定 SHA-256、系统内存余量，使用原生 rustup、独立 target、禁用包装器和增量、独立临时回环端口，不使用 42615 或 42616。模型只收到本轮合成中文请求及用户选定的已批准合成首版结构，不收到 30001 分实际测试输入、签名密钥、账目或账号；生成服务与待测进程均为本测试自行启动及退出。TSX 由手写实验转译生成，在网络关闭、只读根、非 root、去 Linux capabilities 的官方 NSH 0.11.1 容器中检查和构建；父测试进程内存中签发独立测试根，两版分别签名、精确能力验签，不给模型或容器密钥。临时测试根通过先接受另一个合成应用建立一致信任状态，不证明真实安装首次初始化或系统安全存储。

首个全新测试安装 `run1` 的创建模型连续三次把成员 ID 写成不合法的含下划线形式，被语义校验拒绝；模型回调计数 1、请求仍是 `chat_claimed`、候选和激活均为 0，未恢复或重置信任。保留 `run1-create-failure.json` 和 `run1-status.json`。第二、第三个独立测试安装 `run2`、`run3` 的创建经过一次明确 ID 格式反馈后成功；各自离线排队、进程退出与新进程恢复后，真实改版模型各三次将首版 300 元默认总额改成 250 元，被拒且不生成 build 2；均保留 `[30001 分, 5/6/7]` 输入、build 1 和官方信任双副本，改版请求及故障对照均保持 `chat_claimed`。对应原始输出和落盘状态为 `run2-*`、`run3-*`；这些请求没有自动重试。以上各轮是新建的独立合成安装、独立密钥和经授权的新测试请求，不是对旧安装未知结果的重投。

第四个独立安装 `run4` 的改版模型上下文加入了本次原始合成创建语句和刚批准版本的原始模型结构，不提供既有答案或私人输入。第一次创建输出因 ID 含下划线拒绝，反馈只说明允许的 ASCII 字母数字及引用一致性，第二次生成成人 A、成人 B、儿童等权 10/10/10，耗时分别 18.16 和 26.09 秒；离线改版在新进程领取后一次模型调用 19.95 秒，保持相同成员和 300 元默认，儿童变为半份 10/10/5，记录的缓存 prompt token 均为 0。原始消息、各次输出和校验结果见 `run4-create.json`、`run4-revision.json`；模型返回仅作为结构，结果仍需语义、安全和构建验证，非模型直接写完整 TSX。

`run4` 是一个父测试协调器和依次启动并退出的多个独立宿主测试进程：第一进程提交并领取真实创建请求；协调器隔离构建、签名并验签 build 1；第二进程预览后显式模拟授权、启用 build 1，写入区别于两版默认值的合成输入并在构建端不可用时排队改版后退出；第三进程重新核权、读取原输入和待处理请求，领取并调用真实模型；协调器构建并签名 build 2；第四进程先拒绝坏摘要候选，确认 build 1 和输入未变，再预览 build 2 并确认使用中仍是 build 1，最后由测试代码单独模拟批准并启用；第五进程重新核权后打开 build 2，确认输入仍为 `[30001 分, 5/6/7]`，重复领取与启用均不再调用模型或提交。记录的创建领取 1、模型调用 2（纠错 1）、候选 1、激活 1；改版领取 1、模型调用 1（纠错 0）、候选 1、激活 1。模型调用数来自原始回复条数，领取标志及候选/激活数由文件与 SQLite 实际回读核对，非将纠错当成重新领取。撤权后旧票据的回调触发 0；另一个合成“交接结果不明”回调保持 `chat_claimed`，恢复后不自动调用，见 `run4-observed.json`。测试没有模拟断电或任意宿主绕过独占锁。

`run4` 仅供隔离核对的公开材料在 `build/task-85453bb3a675-run4`：应用 `com.example.chat-split`，build 1 SHA-256 `d321a908a2c1b82fbfba92c24a5a6470ef84e3d35542cf2ed857d3052571f8e6`，build 2 `b6a31771b0a1a2b2fd9c861e3b760025701d3ec6b18fd612739695917054e53a`，短期测试根 `d87bc06adae3b2e874b17891ae037e94901631bbdca004d6aa46081e655ceb7d`。两包只请求 `pawko.split.open` / `pawko.split.update`；不覆盖 Android 正在使用的根和包，也不能跨根升级。模型结构到 Rust 队列、验签和版本存储是此合成进程测试的真实调用，但并未加载页面、模拟真实平台 UI、录放音或调用系统授权。重开后追加一次无模型复测，实际读回两个候选、两个激活各对应唯一请求且 `current_versions` 为 2；共享 Rust 默认特性回归 21/21，离线模型测试由显式 feature 独立运行。

方案 C 的首个固定共享提交 `408a834d08a3692ddb4300f018ebc10963811d94` 通过 `git archive` 在本工作区建立只读快照，`shared/album/src/services.rs` SHA-256 `31f69f4af0859bcd70f535712e78d26e33af477baa972762c534616c2432dbff`。`run-registry.sh <新的绝对输出目录>` 用合成个人生成/模型能力名称消费该原文件，验证缺失依赖、接口版本不匹配、选定注册、单能力注销及已有 `Policy` 独立拒绝/授权/撤权；3/3 包括共享原文件与策略各一项原有测试。此注册表只解析静态声明，未运行相册或插件、没有确定版本的实际激活状态、未验证监听清理，也不能替代授权；合成能力名不是核心已承诺的正式契约。

P05 记忆迁移、受限读取和删除墓碑；P07 测试鉴权的缺失/超时/拒绝、鉴权后目录撤权与无重放；P09 新增联网拒绝后的停用、卸载重装和监听清理，均等待事项 105 提供对应固定接口，本轮没有伪造核心或将注册表探针冒充通过。N05 相册真实目录、N06 平台权限及可信回退、N07 真正资源限额和语音仍需分别验收；N03 分列已选应用/规则独立复用与个人输入跨设备关闭，不能判整项通过。只读核对 Android `f33a93b` 是三批其他固定包在独立模拟器的 NshView/JNI/Rust 测试，Mac `dc39cc2` 是可信内置页面、主对话/相册及 `f397c3c` 共享队列的隔离测试；均不是本轮两包的真实平台加载、真人录放或双端真机验收。原 50 项证据未重跑或替换。

### N06 / P09: isolated startup receipt and antirollback probe

See `personal/evidence/task-baf4e3c74ea9/RESULTS.md` for reproducible commands, the initial fixture type-check failure, signed test builds and five fault scenarios. New capability requests were rejected in the synthetic policy test; previously accepted build 2 with failed or unconfirmed startup could not reopen or restart, while separately approved build 3 preserved the synthetic input and activated once. The marker-write failure has no durable state of its own and requires an independent platform gate; no platform execution or system authorization was verified. This does not establish completion of N06 or P09.

### 2026-12-29 personal side: version fencing and certificate time

See [the isolated replay and limitations](../personal/evidence/task-4fa6a0097dd9/RESULTS.md). This updates the personal-side index; it does not replace the earlier model or platform records.

| Case | Personal-side evidence and remaining gap |
|---|---|
| N01 | Prior recorded local-model structures and two checked builds were reused without inference; real NSH Headless callbacks ran. Production main conversation and two platform hosts remain open. |
| N02 | Three actual Headless drags conserved 30000 cents; the revised page preserved `[5/6/7]`. General layouts and production UI remain open. |
| N03 | A local synthetic installation preserved inputs through revision; actual paired identities and system authorization remain open. Personal-input cross-device transfer is disabled. |
| N04 | Added network capability was rejected before candidate staging and page execution used an IP-denying sandbox. OS permission enforcement and arbitrary-code isolation are not established. |
| N05 | A real personal-page in-flight draft callback was refused after synthetic revocation; real album/directory and OS revocation remain open. |
| N06 | Stale version and queued adapter requests were denied; failed/unconfirmed startup remained disabled, preserved input and floor, with separate higher-build recovery. Actual platform trusted rollback, cross-upgrade in-flight HostCall and protected state remain open. |
| N07 | No new limit-exhaustion, audio interruption or unrelated-task test; remains open. |
| N08 | Prior synthetic queue and once-only activation evidence remains; actual offline phone and independent phone build remain open. |
| P05 | Prior memory migration, restricted-read and deletion-tombstone gaps remain; no core interface invented. |
| P07 | Prior authentication timeout/refusal, directory revocation and real no-replay platform gaps remain. |
| P09 | Synthetic capability rejection, version fence and startup failure checks passed; actual stop, uninstall/reinstall and listener cleanup remain open. |

Personal verification now rejects certificates outside their current validity window even when NSH accepts their signing timestamp. This depends on a trustworthy clock and occurs at verification, not continuously. Formal dynamic loading remains disabled.

### Actual HostCall across a personal version upgrade

[The isolated cross-upgrade replay](../personal/evidence/task-ba4045bb649e/RESULTS.md) holds a real NSH HostCall across the build-2 commit, with a separate upgrade-plus-revocation run. Both runs rejected the delayed call and old direct/queued handler requests with zero old writes; a newly started view read the preserved input and produced exactly one successful update and write. The old page's second edit was buffered and cancelled on rejection; the separate queued handler request was synthetic, and production lifecycle and listener cleanup remain open.

### P07: synthetic personal host and scoped reauthorization

[The P07 evidence](../personal/evidence/task-0d0add6e195d/RESULTS.md) runs the fixed shared `f2d4396` test-only authenticator and native vault test, plus a personal shared-Rust page and guarded synthetic output composition. Missing, timeout, denial and directory-revoked responses produced zero restricted output while unrelated page work continued; old grants and request IDs stayed invalid after re-grant, and a fresh request created one synthetic output. These are in-process test authorities, not a real authenticator, durable replay protection or system directory permission.

### P07: persistent request IDs across processes

[The durable replay test](../personal/evidence/task-e5a64a8617dd/RESULTS.md) reserves an authenticated request ID before the simulated challenge, and shows denied and uncertain IDs remain refused after process exits while a fresh request writes once. This is an experimental cooperating-host API, not a real authentication integration or rollback-resistant platform store; missing tables fail closed and existing installations need separately protected migration.

### P07: protected migration and rollback detection

[The anchored migration tests](../personal/evidence/task-bbd8f586b029/RESULTS.md) preserve authenticated prior request IDs, reject missing or uncertain migration state, and detect an older whole-SQLite snapshot against a separately retained synthetic anchor. The `ReplayAnchor` interface requires platform-protected, rollback-resistant storage and a complete authenticated migration history; the test file is not such a platform implementation, and this is not a protected version-floor test.

### P07: durable mock decisions and live split gestures in one installation

[Five signed-page processes](../personal/evidence/task-030812f8e2e8/RESULTS.md) combined the fixed test authenticator, replay anchor and original synthetic output sink with a signed Headless page on the same exclusive owner. The six local refusal and regrant checks produced zero restricted files. Each gesture produced one actual update, one audited SQLite draft change and a rendered total of 300.00. A separate fresh confirmation created one file. Reopening and duplicate IDs added none. The final host-wide failure denied a real update and preserved the draft. Voice commands, real system permissions, protected storage and production integration remain open.

### P07: same-owner synthetic pause and resume callbacks

[Directed P07 replay](../personal/evidence/task-8f9bc62928ca/RESULTS.md) links the built-in text capture callback to the fixed D04 scripted command parser and its progress fixture only in the isolated host. Across six local refusal or regrant cases, twelve commands paused or advanced the modeled album and restricted writes stayed at zero. The fresh confirmed request wrote one file. The closed authority gate denied ordinary callbacks and draft updates even after both simulated acknowledgements settled one emergency stop. The personal app has no production route from voice capture to command dispatch.

### P05: experimental memory in a synthetic personal host

[The personal P05 evidence](../personal/evidence/task-51a2f6b7c8dd/RESULTS.md) composes the fixed shared `950cd0b` experimental memory protocol with a personal `ExclusiveHost`: known switch failure preserves the confirmed preference, unknown commit requires reconciliation, and deleted/revoked or unauthorized records do not reappear through reopen and provider rollback. Torn test-anchor updates remain blocked. The independently protected platform anchor, real identity and permissions, and production memory integration are not verified.

[Cross-process personal P05 replay](../personal/evidence/task-3fe00792d15f/RESULTS.md) pins the personal host at `80b25f6` and experimental memory at `fa2fa46`. Four cancelled requests published zero times. Four committed requests had one receipt each and no recovery writes. The independent personal split task completed in all eight installations. The test host simulates grant epochs and protected storage. Production authorization, rollback protection and device recovery remain open.

### N07: real NSH node quota in an isolated personal host

[The node-limit evidence](../personal/evidence/task-0133fcc15a66/RESULTS.md) runs two actual NSH Headless pages and observes the engine stop the limited page at five nodes. The other page remained interactive, a synthetic local task queue and handoff continued, synthetic revocation denied the old ticket, and dropped view senders closed. This covers a startup node quota, not real-device audio, platform lifecycle or task cancellation; N07 remains open.

### N07: Headless JS memory and call budgets

[The personal limit evidence](../personal/evidence/task-1950819a40f7/RESULTS.md) observes a 16 MiB JS heap exhaustion and a 50 ms JS call interruption in actual NSH Headless engines, alongside the node-limit regression. The call timeout leaves the VM alive until the test host explicitly drops it; the sender then closes, another real page continues, and synthetic revocation denies an old ticket. These are JS engine limits and simulated host operations, not platform memory/CPU quotas, production lifecycle, or voice/device acceptance.

### N07: automatic stop signal remains open

[The call-budget signal comparison](../personal/evidence/task-93b8238f55c8/RESULTS.md) reproduces the real 50 ms interruption and a page-thrown error containing the same budget text. NSH exposes a generic uncaught-error kind rather than a typed budget reason, and the Headless helper returns formatted text; only manual destruction was tested, so automatic fencing, callback draining and restart safety remain open.

### N07: explicit trusted exit after timeout

[The explicit exit evidence](../personal/evidence/task-efd3bc11475c/RESULTS.md) holds a real HostCall across a real 50 ms call-budget interruption, then revokes the synthetic write scope before the trusted test host drops the view. The old held and synthetic queued requests are rejected with zero audited writes, and a separately reauthorized Headless reopen does not replay; another real page and simulated checklist continue. This is a controlled host action, not automatic limit handling, production lifecycle, process-restart or platform resource acceptance.

### N07: explicit exit and cross-process authority recovery

[The process takeover evidence](../personal/evidence/task-e90e46a5eeee/RESULTS.md) follows a real Headless call interruption with successful revocation or an injected authority-gate persistence failure. Cooperating takeover begins unready and requires explicit recovery; the failed case retains an old grant until recovery and blocks the other page and task host, whereas the successful case allows the other page after fresh tickets. Original synthetic input and claimed-task status persist without automatic replay, but deliberate rebinding of saved payloads to fresh authority and platform-protected recovery remain open.

### Business operation identity after N07 recovery

[The personal operation evidence](../personal/evidence/task-121b7c5185e0/RESULTS.md) retries existing task and activation IDs across three processes without duplicate claim or activation, and a distinct task ID with the same prompt is claimed once. A new real split-page gesture with the same content as an old in-flight update writes once; the page has no durable update ID or old-operation replay entry, so rebinding old payloads to fresh authority remains outside the established boundary.

### N07: synthetic voice and checklist during a live JS interruption

[Personal host replay](../personal/evidence/task-4a9c763eba4c/RESULTS.md) uses the archived N07 and P05 rows and tests 17 offline phases. Four JS loops bracket both route acknowledgements for mute and stop and the second checklist step. The engine still ran a fresh gesture before explicit revocation and exit. The held update and a queued copy wrote nothing. A successful local fence let the other page write once, completed the checklist and stored a new pair of synthetic results. A failed authority write blocked all work through that owner, including the four synthetic control probes. Test-only voice wiring, simulated receipts and text markers leave real audio, automatic shutdown and platform controls open.

[Emergency stop with both routes pending](../personal/evidence/task-8d856c7d625c/RESULTS.md) leaves capture and playback outstanding through the failed authority write. The ordinary stop was denied while both routes were still active. The isolated Rust owner called the existing emergency stop, waited for two simulated acknowledgements in either order and recorded one stop. The global fence stayed closed. Production controls, hardware receipts and checklist continuity under a global fence remain open.

[Owner exit during emergency stop](../personal/evidence/task-4b1ca0b5e24a/RESULTS.md) records zero, capture-only, playback-only and both simulated receipts at process exit. Fresh owners acquired the same installation before and after explicit authority recovery. No voice or business data replay was observed. Only the complete control has a final stop for this pair. The isolated owner cannot recover the old waiting ticket or establish physical release.

### N08: offline local title and simulated revision recovery

[The N08 personal evidence and Android handoff](../personal/evidence/task-143a74a0d736/RESULTS.md) verify a signed cached page in one isolated installation, preserve host-owned local title and input through real Headless callbacks and reopen, and queue a revision while IP networking is denied. A simulated builder-available phase claims and enables a separately approved hand-prepared signed candidate once; this is not a device reconnect, model run, phone build, native title display or direct package AppView test.

### N08: actual local-model revision after offline rename

[The N08 model evidence](../personal/evidence/task-7acb4500b313/RESULTS.md) reuses the accepted synthetic base structure, locally renames and queues a revision in one installation, then runs an actual isolated CPU model for a constrained equal-weight-slider plan. Human code maps the returned marker to NSH, whose offline-built, freshly signed candidate is separately verified and approved; real Headless interaction, preserved input/title and one activation are observed. Builder recovery is simulated, and the result does not establish native title display, real device reconnection, independent phone generation or model-authored TSX.

### N08: actual disposable builder-process restart

[The builder outage evidence and public package handoff](../personal/evidence/task-f17736b8fd57/RESULTS.md) reuse the prior successful model result without inference. A real isolated local builder child is terminated, is unreachable while the cached page, local title and pending request remain available, then restarts to build once; the same request is claimed and explicitly test-approved once, and a real Headless reopen preserves input. This is process recovery on a Unix socket, not physical device disconnection, production builder recovery or independent phone generation.

### N08: build output without success receipt

[The interrupted-builder evidence](../personal/evidence/task-3e584a018c3b/RESULTS.md) stops a real isolated build child after its unsigned output and test association record are written, but before its success response. Same-ID retries stay claimed and the old real Headless page remains usable until a test host explicitly reconciles and simulates approval; a subsequent duplicate signed result produces no second activation. This adds the pre-receipt boundary absent from the prior preview/trust-floor interruption tests, but its result gate and record are not platform-protected or production approval.

### 事项 100：最新逐项证据索引

[事项 100 当前逐项验收](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md#current-acceptance)从个人 `7f5ae6f` 核对 N01–N08 与个人侧 P05、P07、P09。固定 Mac 实窗、Android AVD 和历史真机记录分别归位，其中 Android N07 来自 `ca7d3c0f` 已完成的同 PID 合成控制与实际 SDK 超限记录。双端同场、首败与未验项按用例列明。

### P09: real Headless call-handler teardown (not event subscriptions)

[Task 906 evidence](../personal/evidence/task-906cc6bff436/RESULTS.md) observes real NSH HostChannel handler removal in synthetic trusted exit and version replacement, followed by sender closure and denied old callbacks. The production host has no observable per-view event-subscription lifecycle here; actual event unsubscription, failed-view teardown, re-enable subscription deduplication and pending-event isolation remain open. P09 is not complete.

### P09: actual candidate startup limit and failure receipt

[Task 457 evidence](../personal/evidence/task-457b0be6c011/RESULTS.md) observes a signed build-2 page stop at a real NSH node limit with an actual open HostCall held, explicit failed receipt and revocation, test-host handler removal and sender closure, and stale queued/direct writes denied. The antirollback floor prevents build 1 and failed build 2 remains disabled. Another concurrent page and an approved higher-build recovery with exactly-once new operation were not combined with this failure, and actual personal event subscription lifecycle remains absent; P09 remains open.

### P09: same-installation forward recovery after startup failure

[Task 625 evidence](../personal/evidence/task-62573da8a674/RESULTS.md) combines real candidate startup failure with another real signed page continuing before host-wide recovery, then explicit simulated approval and current-time verification of higher build 3, one real write and a same-process host/page reopen without replay. Host recovery clears all grants, so the other page requires renewed authorization afterward; the result is forward recovery, not an old-version rollback, platform subscriber proof or cross-process validation.

### P09: independent-process startup-failure takeover

[Task aeb evidence](../personal/evidence/task-aeb165eb6b57/RESULTS.md) follows the same installation through three actual processes: failed build 2, explicit trusted recovery and approved build 3, and another takeover with a real reopened page and no observed replay. Another real page continues before host-wide recovery and works again after explicit simulated reauthorization in each new process. The identical old in-memory ticket cannot be transported across processes through the current API; event-subscription cleanup and platform-protected anchors remain open.

### N08: fail closed while build-result authority is absent

[Task e33 evidence](../personal/evidence/task-e33b5e0ecbe3/RESULTS.md) reproduces that a claimed conversation could previously preview an unrelated valid signed package without a verified result; the shared recovery boundaries now reject conversation candidates by default, block other version changes for an app with pending conversation work, and detect missing/corrupt request rows. This temporarily blocks the previously simulated positive conversation activation, including after a test-only approval; protected build-result binding, a controlled production signing boundary and explicit approved forward recovery remain unimplemented. The old lost-receipt success was test orchestration, not evidence of these protections.

### N08: build proof experiment and cross-feature request bytes

[Task e8 evidence](../personal/evidence/task-e8f0e3bf2ca3/RESULTS.md) uses `11ae7d7` Head publication with a test-only independent file store, actual isolated builder receipt loss and a separate controlled test signer. Default personal recovery still rejects the conversation candidate; actual experimental activation and protected reopen remain unimplemented. The request encoder is now independent of `serde_json/preserve_order`, with strict acceptance of the two historic byte forms and cross-process off/on, on/off and synthetic legacy checks.

### N08 activation transaction, confirmed Head and lost-receipt reconciliation

[Task 806 evidence](../personal/evidence/task-80615a95d31b/RESULTS.md) implements the experimental personal-host activation transaction under the installation lock: an externally approved Head record is verified for a real queued/claimed conversation request, a durable uncertainty fence is committed, `activation_pending` is CAS-published before the trust-floor/SQLite commit, post-commit evidence is re-read in one SQLite read snapshot with authority rechecked and the adjacent `confirmed` record is CAS-published with the exact pending digest. An independent read-only process takes a shared lock on the existing authority file, one SQLite read snapshot and checks installed identity, unblocked authority gate, fence state and committed pending/confirmed states. Pending/confirmed CAS conflicts, torn confirmation/binding, missing/mismatched rows or fence, post-commit receipt loss, post-accept pre-commit crashes and unknown publish outcomes fail closed without republishing, re-signing or re-enabling; explicit confirmation updates only the fence row and only read-only inspection makes no writes. The real Headless page executes the source re-verified from the prepared package, restores title/input and operates the slider after confirmation. Default blocking, formal loading and cross-device personal input remain closed; the file-backed test Head (serialized only by a test lock), ephemeral in-memory test signer, real credentials, platform trust anchor, power loss, true multi-host atomic storage and production migration of the fence compatibility with the older aff0 fixture remain unverified or unimplemented.

### N08 controlled forward recovery and explicit fence clearing

[Task a0b evidence](../personal/evidence/task-a0b854a2883a/RESULTS.md) continues `c2b783a` with a controlled `recover_experimental` entry under the installation lock that reads one SQLite snapshot plus independent Head evidence: a verified confirmed activation only advances a matching started fence (no publication), committed pending evidence goes through the existing explicit confirmation path, and uncommitted or conflicting evidence (including trust-ahead/SQLite-uncommitted and simulated SQLite-ahead/trust-behind states) fails closed with explicit reasons. Ordinary activation retries no longer implicitly publish confirmation or mark a started fence. `clear_experimental_fence` requires a dedicated `version.clear_activation_fence` ticket, verifies the original approved base/candidate/intent/trust floor and a matching started fence, requires a default-deny `ActivationHeadProof` that binds installation, operation, approved version and digest and holds its exclusion through commit, conditionally deletes one fence row, marks durable fence history cleared and inserts exactly one immutable audit row atomically; audit failure (including an ignored insert) rolls back, missing fence rows without audited clearing stay blocked, and trust floor, Head, activation/marker/request evidence and signing are untouched. Confirmed versus unconfirmed experimental activation is distinguished for later ordinary upgrades, but both remain blocked because default entry points have no independent Head or protected upgrade handoff. Real credentials, platform trust anchor/rollback resistance, power loss, real devices, formal loading and cross-device input remain unverified; no push or merge occurred.

[Final offline retest](../personal/evidence/task-a0b854a2883a/observed/recheck.log) checks all five successful recovery results against the confirmed Head and SQLite marker, including the repeated call with an unchanged fence.

### N08 / P09 confirmed experimental successor

[Protected upgrade results](../personal/evidence/task-e96c89e9d370/RESULTS.md) and [offline controls](../personal/evidence/task-e96c89e9d370/observed/summary.log) cover confirmed build 2 to separately approved build 3 under the installation lock. The ordinary path stays closed. Lost approval receipts leave a durable blocked claim. A matching pending commit requires explicit confirmation. A lost confirmation receipt permits only fixing its matching fence. Authorization and file history are synthetic. Formal loading and cross-device personal input remain disabled.

### N08 / P09 approval receipt after restart

[Reconciliation report](../personal/evidence/task-0b7ffcbd7bd7/RESULTS.md) and [offline summary](../personal/evidence/task-0b7ffcbd7bd7/observed/summary.log) distinguish exact acceptance, a settled negative and indeterminate evidence. Only a separately authorized acknowledgment can advance one staged claim. Activation remains explicit. The 28 new synthetic cases include two process exits. Legacy unknown claims remain blocked without the original proposal. Head history and decision leases are fixture adapters. Default access, formal loading and cross-device personal input stay closed.

### Five fixture-gated shared tests: current skip audit

[Task 068 report](../personal/evidence/task-068da8869f93/RESULTS.md) audits the five cases skipped at `9cc459b` in both the default and `experimental-build-activation` shared-library configurations. Both still report 17 passed, 0 failed and the same 5 ignored tests because no signed local `PAWKO_HOST_PLAN` fixture is supplied. The retained old test fixture expired on 2026-12-28, so the [offline runner](../personal/evidence/task-068da8869f93/run.sh) checked the fixed synthetic build inputs and signed a new root and two packages with current validity in memory. The official NSH 0.11.1 CLI accepted both packages and the verified source matched the retained bundles.

Each of the five tests ran explicitly with the new fixture under both configurations: 10 exact runs passed, in addition to the two 17-test baselines (44 top-level passes across repeated configurations). Missing-fixture and expired-fixture controls both failed as expected, with `PAWKO_HOST_PLAN fixture required` and `certificate not currently valid`. The cases cover failed authority-marker takeover, saved Rust page input through a process reopen and upgrade, a target-local rule without input transfer, the opt-in synthetic selected-input handoff, and trust/SQLite interruption plus concurrent recovery. The existing `#[ignore]` attributes remain.

The [PRD v0.9 chapter 21/22 mapping](../personal/evidence/task-068da8869f93/RESULTS.md#prd-v09-当前状态) keeps N03 separate: local page rules have isolated-installation evidence, while the selected-input test copies only a synthetic in-memory packet between two local temporary installations. It does not use a real Link transport, identity, credential, personal input or physical device, and the production cross-device input path stays closed. N01–N08, P05, P07 and P09 retain their listed platform gaps: real OS identity and permissions, trusted clock and rollback anchors, protected approval/Head/receipt storage, power loss, real device uninstall/reinstall and listener cleanup, phone-independent model generation, and real offline reconnection are unverified.

The [observed environment, process samples and artifacts](../personal/evidence/task-068da8869f93/observed/environment.txt) record native Rust 1.99.1, offline locked Cargo, a network/Java-tool-denying sandbox, equal default/experimental dependency trees and Mach-O test binaries whose direct libraries are system SQLite, iconv and libSystem. The samples and dependency checks found no Java/JVM/JNI entry, but they are bounded build/runtime snapshots rather than a full production dependency audit. The [current per-item acceptance index](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md#current-update-9cc459b) records this evidence as local synthetic revalidation, not platform acceptance or formal loading.


### P09 repeated handler removal and explicit reauthorization

[The isolated replay](../personal/evidence/task-169cef785a94/RESULTS.md) extends the three-process candidate failure, simulated approval and build-3 reopen. Five Headless views each exposed two SDK call handlers, then zero after removal and zero after a second removal. In two rounds an actual update was still in flight after removal. Its original sender closed on drop. After a new authorized page wrote different input, the retained request with its original tickets was denied with zero writes and its outstanding count fell to zero. Three fresh views each produced one open, one successful update and one audited draft write for one gesture. Build 3 activated once. [Process results](../personal/evidence/task-169cef785a94/observed/result.txt)

Local revocation preserved the other page's scopes, with fresh tickets required for another gesture. A delayed denial through the outer exclusive-host error path blocked both pages. Explicit recovery cleared grants for both, then separate simulated authorization allowed the other page to write again. The two synthetic sources use host calls only. Event subscriptions are unwired. Real uninstall/reinstall, outbound traffic, retained-data disclosure, event cleanup and device resources remain open. [Current acceptance record](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md#p09-cleanup)

### P09 signed network expansion and authorized retention readback

[Isolated host replay](../personal/evidence/task-85badbc87ee3/RESULTS.md) extends [repeated teardown](../personal/evidence/task-169cef785a94/RESULTS.md) with a new signed build for the same synthetic travel split application. The two verified manifests differ in capability only by the candidate's added network host. The existing Rust preview policy rejected the candidate before a human decision. Independent-process readback found only build 1 active, zero build-2 launch or activation records and one pending upgrade request. After explicit simulated recovery and fresh authorization, the existing build 1 served one real gesture once in each process. [Verified header comparison](../personal/evidence/task-85badbc87ee3/observed/packages.json)

A separate host-owned NSH Headless screen displays only the checked retention categories. Its five unavailable or restricted reads showed a generic unknown status. With scoped inspection approval it showed saved draft, title, installed version and queued request, and reported the editing grant separately. View stop removed handlers, retired the sender and rejected direct and late operations. Actual uninstall/reinstallation, device egress and event subscription cleanup remain open. [Updated acceptance index](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md) · [Denial](../personal/evidence/task-85badbc87ee3/observed/deny.txt) · [Reopen](../personal/evidence/task-85badbc87ee3/observed/reopen.txt)

### N08 and P09 pending drafts after a denied network expansion

[Eight targeted Rust processes](../personal/evidence/task-52b471f4a7ed/RESULTS.md) exercised two isolated installations. Two explicit retries of a signed network expansion failed at preview. The old request remained visible once. A simulated fresh build attestation and preview permission allowed a compliant package to enter preview under that ID in a [separate installation](../personal/evidence/task-52b471f4a7ed/observed/probe.json). No approval or activation followed there.

In the [main installation](../personal/evidence/task-52b471f4a7ed/observed/install.json), revoking a legal preview’s enable ticket before prepare blocked late prepare and resume calls. The previous page and draft reopened. A separate revision with simulated fresh approval activated once and opened twice. Both old rows remained pending. Ordinary drafts lack a per-request cancellation action. Human decisions, platform scheduling and device uninstall remain open. [Acceptance record](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md#draft-review)

### N08 and P09 ordinary drafts and conversation claims after restart

[Three isolated host installations and an independent legacy store](../personal/evidence/task-70ef976bdaa5/RESULTS.md) preserve two old pending drafts. The generic list showed all three ordinary IDs. A test host explicitly matched its existing build-4 fixture against the returned list and recorded one activation. A separate conversation required its own saved ID, delivered one synthetic callback and sent none on repeat. No automatic consumer or platform scheduling guarantee was found. [Read-only summaries](../personal/evidence/task-70ef976bdaa5/observed/readback.json)

The [wrong-request control](../personal/evidence/task-70ef976bdaa5/observed/boundary-list_mix.txt) supplied a fresh preview ticket, a compliant package, its matching digest and an old request ID. Ordinary preview recorded the candidate under the old ID. The control had zero enable grants and zero additional activations. The [trusted host contract](../personal/shared/README.md#L31) places source-to-request binding on the caller. Human refusal, per-draft cancellation, physical reconnect and device uninstall remain open. [Current acceptance](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md)

### N08 / P09 ordinary draft delivery in the isolated host

[Host binding and offline replay](../personal/evidence/task-94be3b354c1f/RESULTS.md) reproduce the preceding 40aca4b result and reject both stale IDs before candidate writes. The selected draft and independent builder receipts permit distinct requests with identical task and source. Eight missing or inconsistent record checks preserved the snapshots. Separate simulated approval enabled build 4 once across reopen. [Before](../personal/evidence/task-94be3b354c1f/observed/before.json) · [After](../personal/evidence/task-94be3b354c1f/observed/readback.json) · [Session control](../personal/evidence/task-94be3b354c1f/observed/chat-list_chat_repeat.txt). The native test host owns this check. Platform integration and protected build storage remain open.

### Shared test coverage and ordinary draft callers

[Offline replay and call sites](../personal/evidence/task-914e5052f3d6/RESULTS.md) account for the five library skips and the separate version fence integration test. All six passed by exact name in both configurations. The isolated host rejected mismatched deliveries and activated the selected build once after simulated approval. The review found one ordinary selection flow using the host check. Production integration remains open.

### N03 同一签名包的个人隔离双安装

[个人 Headless 复测](../personal/evidence/task-c27104ec9971/RESULTS.md)使用同一份现签固定分账页，四个页面进程各自核权。A 先保存重命名的草稿，B 空安装首屏仍显示包内默认规则且零写入。两边相同拖动的回执一致，不同输入在各自新进程重开后分别保留标题与分账金额。每次拖动一次写入，每次重开零补写，对侧库和许可快照相同。首次夹具拒绝及无 Java 离线过程单列。真实配对换机、跨端数据与家庭成员访问待验。正式加载及跨端输入保持关闭。[验收索引](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md#n03-同包双安装补验)

### N02 手填车费、应用儿童半份比例和改版后重开

[个人隔离实测](../personal/evidence/task-55f340075e9f/RESULTS.md)从默认 280 元的空草稿页面键入 300 元和零车费。现有实验性改版入口保留已存输入，显式应用签名计划比例后页面和 Rust 显示 120、120、60 元。新版布局儿童卡片在前，拖动后合计仍为 300 元，新进程读回实际金额、比例及布局且草稿零补写。旧包缺少车费控件和应用新版比例入口的对照，以及 N03 双安装回归，见同一证据。正式加载、跨端输入、现场新模型运行和平台验收保持各自边界。

### N01／N02 本地 MiniCPM 现场创建与改版

[个人隔离现场证据](../personal/evidence/task-9db13283055d/RESULTS.md)记录同一安装中两次现场计划生成、离线构建现签和独立模拟批准。首轮改版三次未保留成员数据顺序，未出候选。澄清布局顺序后，两版各一次启用。实际键入 300 元和零车费，显式应用新版比例得到 120、120、60 元。拖动后总额守恒，重开保留输入和新版布局，零草稿补写。固定输出复测、模型原始响应和正式平台缺口分列。[验收索引](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md#n01n02-现场生成与改版)

### N08 continuous offline recovery, protected revision and real build failure

[PR 1 verification](../personal/evidence/task-6b1e4c0a9d27/PR1_RESULTS.md) covers protected first install and request-bound ordinary previews. The records below describe the historical `40aca4b` flow.

[The continuous isolated flow](../personal/evidence/task-6b1e4c0a9d27/RESULTS.md) starts at `40aca4b` and keeps one synthetic installation through creation, three real Headless drags (`[5,6,7]`), an offline title edit and queued revision, two retained ordinary pending drafts, one real MiniCPM-o 4.5 Q4_0 revision (accepted on its first attempt), offline NSH build 2, independent signature verification, a file-backed simulated approval, protected activation once, protected reopen, a real NSH type-check failure for build 3, and a later successor handoff whose activation grant was revoked. [Observed summary](../personal/evidence/task-6b1e4c0a9d27/observed/summary.json) · [Readback](../personal/evidence/task-6b1e4c0a9d27/observed/readback.json)

The ordinary draft queue and conversation queue share rows but not status or entry points. `pending()` returned only the two retained `pending` rows throughout; the conversation revision was visible only through `conversation::open` with its ID and ticket. No automatic dispatcher or per-item cancel was found. A clean-install probe showed that conversation first-create `chat_claimed` has no protected activation entry at `40aca4b`, rejects protected preview with `protected head unavailable`, and blocks the same app's ordinary preview/prepare with `conversation build authority unavailable`; the continuous flow therefore used the ordinary draft queue for first install and the protected path for the revision. [First-create probe](../personal/evidence/task-6b1e4c0a9d27/observed/summary.json)

Counts: real model calls 3 (create 2, one schema-rejected; revision 1); successful offline NSH builds 3 and real failed builds 1 (`TS1109`); candidates 3; simulated approval records 2; activations create 1, revision 1, later successor 0; Head publishes provision 1, pending 1, confirmed 1 and handoff 1. Wrong digest, tampered signature, blank rename, revoked generation/enable tickets and repeated activation did not advance the trust floor or add activations. [Flow log](../personal/evidence/task-6b1e4c0a9d27/observed/flow.log)

A failed NSH build left build 2 current and usable: a real Headless reopen restored `[4,6,7]` and one drag saved `[4,7,7]`. After the later successor's approved record was published by `handoff_experimental`, revoking `version.enable` prevented activation but both protected and default reopen of build 2 failed closed (`activation outcome unconfirmed` / `confirmed experimental activation requires protected reopen`); title and inputs remained in SQLite. The local title lives in `drafts.title`; the module-baked page title stayed `旅行分账` / `旅行费用分摊`, and after the build-2 page saved an update the draft source was build 2's source while inputs and title were preserved. [View outputs](../personal/evidence/task-6b1e4c0a9d27/observed/view-after-failure.json) · [Acceptance](../personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md#n08-flow-40aca4b)

This is macOS sandboxed isolated evidence: no physical phone, real OS approval or platform trust anchor, phone-independent build, real reconnection, formal dynamic loading or cross-device input transfer was exercised. Per-item cancellation/visibility and the post-handoff fail-closed loss of the old page entry remain product follow-ups.

### 事项 100 合并 main 后的现场生成与改版复验

[个人隔离现场复验](../personal/evidence/task-f8d137588e18/RESULTS.md) 在整合 main 的 `7088b35` 上用既有 MiniCPM-o 4.5 Q4_0 缓存实际完成首版生成（2 答 1 纠错）与一次改版（1 答）。两版经离线 NSH 构建、现签与验签后由真实 Headless 加载；受保护首装与改版各启用一次，键入 300 元与零车费后拖动守恒，换进程重开保留输入和新版布局，草稿补写为 0。连续 N08 链路同轮现场推理 3 次，第三版真实构建失败 `TS1109` 后旧版仍可重开。正式加载、跨端输入与真机仍未验。
