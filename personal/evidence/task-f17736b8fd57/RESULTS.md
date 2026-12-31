# N08: real local builder-process outage and recovery

Based on `8fbe619d3108151d3fc119102bb8379cc75bfb9c`, this test reuses the already recorded [successful model result](../task-7acb4500b313/observed/success/model.json), SHA-256 `ed57ada7eab3fb1e75329bbaf758ab44d46110990d5cbaa641cebef8cbeac2dd`. No model process or new inference is run. A separate synthetic installation uses the existing personal Rust host, queue, trust and real NSH Headless page; the earlier model run and title behavior remain documented in [its evidence](../task-7acb4500b313/RESULTS.md).

A disposable builder process listened on a private Unix-domain socket. The test observed it ready (PID 51779), terminated that exact child, waited for it to exit, and observed `ECONNREFUSED` (`errno=61`) when the client attempted to contact the stopped endpoint. While it was unavailable, the same installation verified and opened its cached build-1 page, locally renamed the host-owned title, updated and reopened its non-default synthetic input, and queued the interaction revision. A further process again opened the actual Headless page and confirmed the title, input, `chat_pending` request and zero revision activations; a second connection attempt still returned `errno=61`.

The test then restarted the builder as a **different real child process** (PID 51817), confirmed the socket responded, retried the same queued request ID and claimed it once. The builder accepted one request, used the saved model result and the existing human converter, and ran official `nsh check` and `nsh build` in a networkless container. The builder's count was one; a separate Rust host signed and reverified the new package, the test explicitly simulated approval, and it enabled once. Repeated queue/claim/enable operations returned false, a fresh process reopened the new Headless page with the previously saved title and inputs, and its `Equal weights` slider worked through the shared Rust HostChannel. The original test package hash remained unchanged. [The short trace](observed/run.txt) and the [stopped](observed/builder-stopped.txt) / [restarted](observed/builder-restarted.txt) process logs are retained.

The builder process was deliberately terminated **while idle before submission**, not crashed during a build; this is not a power-loss test. The process transport and build count are synthetic test infrastructure, not a production service or a durable exactly-once guarantee for an interrupted build. The existing persistent queue and activation records establish the tested same-ID retry behavior. Approval is simulated; there is no real device disconnect, reconnection, cloud service, model run or independent phone build. The title is host metadata, not an observed native window title or an edit to text inside the signed page. Platform-protected trust, direct package/AppView loading and system permissions remain unverified; formal dynamic loading and personal-input cross-device transfer stay disabled.

## Public candidate handoff

At `2026-12-29 04:28 UTC`, the previous successful model round's public root and both packages were handed to the coordinator for Android and Mac. At `04:35 UTC` they remained inside their certificate windows; they contain synthetic defaults and no private keys or personal inputs. The original handoff materials are unchanged in `/tmp/pawko-task-4fa6a0097dd9/personal/evidence/task-7acb4500b313/observed/success/`:

| File | SHA-256 | Certificate window, UTC on 2026-12-29 |
| --- | --- | --- |
| `root.pub` | `e747cdde2af121e8b30aeaaae98d66fed83ed659e2f3dc8a80616001ef7ef8bd` | public key |
| `v1.nshpkg` | `3c00b24a51b040e88467d0d720b5ec36ce5040870961e4a191f63ed1062a08ec` | 04:19:41–05:20:41 |
| `v2.nshpkg` | `d1aaa7ce70968447b1ec94810ca0fd6f23e9f885bffd7c4b69182f0ce5fb1b53` | 04:20:05–05:21:05 |

Both packages are `com.example.n07.healthy`, builds 1 and 2. Build 2's `Equal weights` slider sets all three weights to the selected value; the earlier hand-written `Quick adjust` control changes only adult A. The offline original bundle, and new version's model-produced structured plan, remain distinct from the human-written converter. Before platform use, check the *current* trustworthy time against the relevant window: the official NSH 0.11.1 CLI checks signing time and cannot by itself establish current certificate validity.

Minimal signature check (run offline from the handoff directory):

```sh
/tmp/pawko-nsh-v08-100/nsh/bin/nsh verify v1.nshpkg --root root.pub
/tmp/pawko-nsh-v08-100/nsh/bin/nsh verify v2.nshpkg --root root.pub
```

Both commands passed in an IP-denying sandbox at `04:28 UTC`. For actual runtime use, separately apply the personal host's current-time verification, capability approval and platform authorization; the CLI result is not device acceptance. If expired, rebuild and sign with a fresh isolated root; do not reuse a different root or change the clock.

The process-outage run itself generated its **own** fresh test root and signatures: [root and packages](observed/) have SHA-256 `37a92c0d09c63e1c5c8c3a9dbd24b05f1bfdab919a449f2a3bb4c64677dc17f1`, `6ea92cdf7cd261be42b41b05119bdc9a02e448d1f7d8c6b320793b37eb8ef23a` and `58fba405fff58dd20eb2dd93c2b45c1548702b0771f5cf1acb04026b8f01dc5c` for root, build 1 and build 2 respectively. Their certificate windows were 04:34:21–05:35:21 and 04:34:22–05:35:22 UTC. They are not byte-identical to the handoff packages. The rebuilt TSX and JS hashes were `6cdb3df1e9ae4f18f002c7e5d617cdd6f7d1590be550fb8b4bd20509ebf0f947` and `f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5`, exactly matching the previous successful human translation and generated bundle.

## Reproduce

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-f17736b8fd57/run.sh /tmp/pawko-n08-builder-new-evidence
```

The output directory must be new and absolute. The command requires the existing offline Cargo cache, pinned NSH source and build tools, the existing Docker image and the public build-1 fixture named in the script; it verifies the stored model result digest and does not invoke a model. Rust and all Headless phases deny IP networking; the disposable builder and Unix-socket client also run in IP-denying, Java-executable-denying sandboxes, and the actual NSH build uses `--network none`, a read-only container root and no Linux capabilities. The parent shell's Docker image inspection is local; this does not prove a physical device is offline or replace a full process audit. The launcher printed denied xcrun cache-write warnings but both runs and all phase checks passed. Temporary signing keys and installation are deleted on exit; public package copies and process logs are saved to the chosen output directory.
