# NSH 0.11.1 same-process personal host callback

Local code begins at `600effc`. Official source is local commit `9b9260cd8ce04e797729e424c6188f79715bce85`, version 0.11.1; its unmodified Cargo.lock SHA-256 is `b1654ecddebcfddec14f23cce0442e708479602df4f28f6cbdbdf417a68e9cb0`. The unmodified personal lock is `150356e968026efe723f0883f50d7db4abd027c7221994ea39c1b91943d3ec54`. The **independent test consumer** has its own committed lock `933ebc31c435cd3f093346319c3808fb415254fcd41081eb9917ec982d6c6ccb`: its unified `serde_json` 1.0.154 and `libc` 0.2.192 satisfy the original manifests but differ from the official workspace lock 1.0.157 and 0.2.190; the two original projects were not altered. It is a test consumer, not a claim of compiling both original workspaces against their exact locks.

Dependency preparation and execution are separate. On this machine, with existing official source and local registry archives:

```sh
python3 personal/evidence/task-f77315418bd4/prepare.py
# Only if the preceding command reports missing public locked archives and retrieval is authorized:
python3 personal/evidence/task-f77315418bd4/prepare.py --fetch
personal/evidence/task-f77315418bd4/run.sh "$PWD/build/nsh-native-new"
```

`prepare.py` reads only public Cargo index records and crate archives from the two documented registries; `--fetch` requests only missing name/version archives from `static.crates.io` and verifies the test consumer lock's SHA-256 before storing. This run had 625 locked registry archives, 27 fetched and verified, including `bit-set 0.10.0` and `regex-cursor 0.1.5`; no model output, project source or private data was sent. Rust compiler/build and execution are offline under separate process restrictions. The prefetch originally exposed missing `skrifa 0.50.0` and `regex-cursor 0.1.5` on the unprepared system; their hashes and the missing-cache failure were preserved in the task record.

The test reads the pre-existing fixed source `build/task-7c98347146e3-source/source-1/App.tsx`, SHA-256 `ade20209e8e3d40bc6e2c1d4bab900c71b5139afd8259d9f424f91bec00c8abe`; the script checks that hash and copies it into a fresh test directory. It is the earlier structured-model output with human-written translation and slider repair; this run did not call a model or execute a signed package. Its simple imports and controlled synthetic input were checked; it is not a new product page. Native `nsh_testing::compile_tsx` builds that source and the official `Headless` engine runs it in a separate macOS sandbox process with IP network denied, no child executable except the test binary, home reads restricted to the test source/target and ancestor metadata, and writes restricted to the test output directory. This is a controlled source test, not proof that every private filesystem path or arbitrary generated code is isolated.

The actual `HostChannel::handle` receives page calls in the same process; its handler passes the call's name, `is_post` and serialized data to `page::dispatch_json`, which calls `page::dispatch` and the real `ExclusiveHost`. The trusted test host owns `Scope`, tickets, app/expected IDs and a mutex; it answers the original `HostCall` from the Rust result. `HostCall` and Rust objects are not passed through Swift or a fabricated runtime. The handler is deliberately test code: production must not block the engine thread, must use a bounded serial worker and must separately enforce system identity, source/version, startup receipt and lifecycle.

Three actual Headless drags were exercised, with rendered amounts, callback amounts and 30000-cent total asserted:

| Drag | Rendered Alice / Bob / Child | Changed person's graph width |
| --- | --- | --- |
| Alice | 60.00 / 120.00 / 120.00 | 93 → 56 points |
| Bob | 75.00 / 75.00 / 150.00 | 112 → 70 points |
| Child | 88.24 / 88.23 / 123.53 | 140 → 115 points |

The first view made one `open` and 13 successful `update` callbacks. Closing that Headless view and dropping/reacquiring `ExclusiveHost` **in the same process** reopened the stored weights `[5,5,7]` with amounts `[8824,8823,12353]`. A real later page update was retained as an in-flight `HostCall`; a separate cooperating thread completed `draft.write` revocation before the held call entered `dispatch_json`, which rejected it, displayed `Update denied`, and left the saved inputs unchanged after host reacquisition. This is a controlled ordering, not proof for requests already committed before revocation or for a platform view's lifecycle.

Separate tests in `task-684fcc4c4b1f` ran the 21 shared Rust tests plus `startup_failures_and_recovery`, including unknown startup, failure record and pre-delivery marker failures. They did not use this NSH view; this test does not call `begin_start` or `finish_start`. No production AppView, device, system authorization, verified package loading, process-restart of this Headless view, or formal dynamic enablement was exercised. Signing and platform tests remain separate, and personal data transfer is closed.
