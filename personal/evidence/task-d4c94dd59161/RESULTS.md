# Synthetic conversation → model → signed NSH → revision

This is a macOS 27.3 (26C62) **isolated test**, not a product or platform acceptance. It extends `6499e65`'s real-model conversation/claim/preview/approval/recovery test and `c0d0609`'s Headless startup/HostChannel test in one synthetic installation. NSH is 0.11.1 (`9b9260c`); native rustup is `rustc 1.99.1`. The existing authorized MiniCPM-o 4.5 Q4_0 weights and local llama.cpp server were used; no weights were downloaded and no existing service or port 42615/42616 was used. The worker itself opens an ephemeral loopback port and sends only the two synthetic prompts and, on revision, the previously generated structure. It does not send user inputs, account material or signing secrets; its loopback restriction is established by worker code, not an OS-level network sandbox on the model process.

## Reproduce

```sh
python3 personal/evidence/task-f77315418bd4/prepare.py
personal/evidence/task-d4c94dd59161/run.sh "$PWD/build/offline-model-new"
```

Requires the already-authorized paths and exact model/server digests stated in `run.sh`, the checked local NSH/TypeScript/Docker inputs and official source specified by `task-f77315418bd4`, and at least 30% measured memory headroom. The script uses an independent target, its own checked-in consumer lock (SHA-256 `e20e82de6940ff11194e7ae706bec980325fb9232edfe0060953aa12bc095657`), native rustup and no compiler wrappers. Rust compilation is offline in a sandbox blocking IP and Java executables. NSH check/build runs in a no-network, read-only-root, non-root container; the generated page phases run in child processes with IP denied, executable access restricted to the test binary, home reads restricted to synthetic output and necessary ancestors, writes restricted to synthetic output, and explicit per-view limits (64 MiB heap, 10000 nodes, 100000 op values, 10000 canvas ops). These restrictions are not a proof that arbitrary model-generated executable code is safe: the model emits validated JSON only; the existing human `plan_host_compile.py` translates it to reviewed fixed host-mediated TSX. No raw model output is executed as code. The test parent is not itself in the page sandbox, because nested macOS sandbox application failed on run 1; it invokes audited native Rust, Python, Docker and the already-authorized model worker, with PATH restricted when running the test. No Java/JNI tool is invoked.

Run 1 generated an accepted create structure after one repair, then failed at the page boundary with `sandbox_apply: Operation not permitted` because its parent was already sandboxed. It did not execute a page. `observed/run1-create.json` preserves that real output. Run 2 completed the integrated path after separating page sandboxes, but its child test framework captured the page detail. Run 3 repeated the real model calls with child output enabled, then passed end to end; its raw model outputs, prompts, validation errors and correction messages are in `observed/run3-create.json` and `observed/run3-revision.json`, and sanitized event/counter results are in `observed/run3-observed.txt` and `observed/run3-summary.json`. Run 2 records are retained separately. A subsequent no-model `inspect` phase was compiled and run against run 3's existing synthetic installation to verify the pending-start state, input, trust floor and activation count; the complete run 3 preceded this added inspection and was not represented as having included it. The host linker reported a compact-unwind-size warning; both builds and test runs completed.

## Model and package chain

Create prompt: `创建旅行分账页，总额300元，两名成人和一名儿童，各人初始均分，可独立调整并显示图形。` Revision prompt: `保留参与者和已有输入，改版让新安装时儿童按成人半份，并修改标题。` The first run-3 response used invalid member IDs (`member id`, 18.71 s); bounded feedback requested ASCII IDs, and the second response passed schema and travel semantics (25.37 s). The revision saw that accepted raw structure and produced an accepted revised structure in one response (19.35 s), with all reported cached prompt token counts zero. It selected `adult1`/成人A, `adult2`/成人B and `child`/儿童, title `旅行分账` and `[10,10,10]` in build 1; build 2 changed the title to `旅行费用分摊` and the child default to `[10,10,5]`. The exact unmodified raw text and all attempts are in the JSON records; `compile_chat_plan.py` / `plan_host_compile.py` are hand-written translation and request-serialization logic, not model-authored TSX.

The worker checked stable IDs, exactly three people, 30000 cents, distinct child, graphs and half-child semantics; each TSX passed official `nsh check` and offline build. Each build was signed and independently verified using one new **test-only** root and release key generated in the parent process; neither private key was saved or sent. The host checked exact capabilities, build, package digest and source equality, previewed each candidate, and the synthetic test explicitly approved each separately before version acceptance. This is not OS or user-system authorization. The source and package from run 3 are available read-only at `/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161/`; the short-lived certificate expires **2026-12-29 10:29:55 Asia/Shanghai**.

| Public material | SHA-256 |
| --- | --- |
| `source-1.tsx` | `8044e10c6042ff6b210c247d58eb3705450cb67f43a815b7905e4ee60d349120` |
| `source-2.tsx` | `171eceb8243e1a9b49cd877627c9aa1b748ab5468b51350406e7d71f2af8b4f1` |
| `bundle-1.js` | `6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9` |
| `bundle-2.js` | `4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc` |
| `v1.nshpkg` | `41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8` |
| `v2.nshpkg` | `c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae` |
| `root.pub` | `2cf978ed0b2408a93b0de5c10f40be3a71b5954271728afabaea19f514fab0d5` |
| `capabilities.json` | `03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc` |

Official CLI independently reported both packages valid, build 1 and 2, same release key and `source runs`; their exact nonempty capabilities are `pawko.split.open` and `pawko.split.update`. The controlled engine is passed the **source extracted by verification**, byte-compared with each offline build's bundle, using `Bundle::source`; direct original-package/AppView loading is not demonstrated. Reproducing generates a fresh root and different package/public-key hashes, not the same signatures.

## Observed behavior

Each version passes `begin_start`, actual Headless page `Ready`, and `finish_start(Healthy)` with its same synthetic host session and lease. The actual `HostChannel` dispatches to `page::dispatch_json` and `ExclusiveHost`, and Rust calculates and saves the inputs. Three real gestures in build 1 produced:

| Drag | Weights | Rendered amounts in yuan | Changed graph width |
| --- | --- | --- | --- |
| 成人A | 5 / 10 / 10 | 60.00 / 120.00 / 120.00 | 93 → 56 pt |
| 成人B | 5 / 6 / 10 | 71.43 / 85.71 / 142.86 | 112 → 80 pt |
| 儿童 | 5 / 6 / 7 | 83.33 / 100.00 / 116.67 | 133 → 109 pt |

All three callback sums were 30000 cents, and rendered amounts and graph changes were asserted; the create view made 13 callbacks including its initial open. After the create view ended, the revision request was queued with the exact approved build-1 package hash and remained `chat_pending` across a process exit. A new process reauthorized and claimed it once; repeated claim did not call the model. Before separate approval, an intentionally wrong candidate digest failed and the test reopened build 1 and its saved inputs. After approval, build 2 and a further new-process reopen both displayed `[5,6,7]` and `[8333,10000,11667]` cents. In a **separately initialized** synthetic installation with no draft, the exact signed build 2 displayed defaults `[10,10,5]` and `[12000,12000,6000]` cents. Its setup uses a synthetic fresh conversation and its own local approval and trust record; no data was transferred from the first installation.

A real build-2 HostCall was held in flight while another thread revoked the synthetic `draft.write` scope; it returned `Update denied` and a later new-process read preserved inputs. Revoked generation never invoked the model. A separate queued generation whose result was marked unknown stayed `chat_claimed` and was not retried. Finally, a child rendered verified build 2 and exited with code 73 before its startup receipt: a new process refused `begin_start` rather than retrying it. Subsequent independent inspection of that same test installation observed `Unconfirmed`, the unchanged `[5,6,7]` input, official accepted floor 2 and exactly one revision activation. The recorded counters for each create/revision are one claim, one candidate and one activation; create model calls 2 (one correction), revision model calls 1; revoked and unknown-retry calls 0.

## N01–N08 scope

- **N01:** synthetic conversation request, local model and Mac Headless actual callback demonstrated; neither production main conversation nor the two platform hosts was exercised.
- **N02:** synthetic 300 yuan / zero fixed fare, conserved real-page drags and a fresh half-child rule demonstrated as above; general arbitrary layouts are not certified.
- **N03:** local input survived revision and a separate empty test installation obtained the rule. Device pairing, account isolation on actual platforms and personal-input transfer were not tested; transfer remains closed.
- **N04:** this package declares only the two host methods and has no declared network, process or file capabilities; page child IP networking was denied. This run did not exercise a real OS permission request, prohibited native read, or failed platform view configuration.
- **N05:** real personal-page in-flight **draft** revocation was checked; the album export/directory scenario and system permission revocation were not exercised here.
- **N06:** wrong upgrade digest kept the old build/input; this run did not repeat revoked certificate, incompatible runtime or added-permission package tests. Old trusted code cannot be loaded across an unconfirmed startup merely to claim rollback.
- **N07:** actual limit exhaustion, voice interruption, playback, concurrent tasks and real-device behavior remain untested.
- **N08:** the synthetic local queue persisted a build-required revision across processes and claimed/activated it once. An actual disconnected phone, local title edit and phone-independent build were not tested.

No production AppView, system permission, raw `.nshpkg` direct execution, Mac/Android real device, or cross-device transfer was exercised. Formal dynamic loading stays disabled.
