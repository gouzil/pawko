# N07: real NSH node limit in a synthetic personal host

This test is based on `45fbb48f3b8ab0e2e0613eba6eb970d9e0a0c42a` and uses NSH source `9b9260cd8ce04e797729e424c6188f79715bce85`. It reuses the previously built model-structure split page bundle (`bundle-1.js` SHA-256 `6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9`) and capability declaration (`03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc`), with no model call. The host checks both hashes and loads the source via `Bundle::source`; this run does not verify or directly load a signed package. Personal identities, scopes, permission grants, amounts and task prompts are synthetic.

## Observed real runtime behavior

- Two independent NSH Headless engines in one process rendered the same fixed page through separate actual `HostChannel`s connected to one `ExclusiveHost` and shared personal Rust storage. The second engine was configured with `max_nodes=5`; the real NSH engine reported `the app created more than 5 nodes and was stopped` during its first render. The value 5 is a deliberately small test threshold, not a measured production default or representative workload.
- The other engine remained interactive and its real slider callback updated its own synthetic draft after the limit event. It remained interactive after the limited view's synthetic write scope was revoked and the host explicitly reissued the unaffected view's tickets. The affected draft stayed at its original `[5,6,7]` input, and the old affected write ticket was refused both immediately after revocation and after the other page continued. The personal policy generation invalidates older tickets globally, so this shows recovery with freshly issued unaffected tickets rather than uninterrupted validity of old ones.
- The affected Headless view was dropped after the real limit stop. Its captured `HostSender` reported closed and rejected a subsequent send; later the healthy view was also dropped and its captured sender reported closed. This is the tested Headless engine/view stop path, not proof of native platform window teardown or OS listener cleanup.
- Two ordinary draft-queue entries were added and remained visible through `Service::pending`. Separately, before and after the revocation, two synthetic conversation requests were actually queued, claimed once and handed to an in-process callback; duplicate claims returned false and each record remained `chat_claimed`. This proves the local queue and simulated handoff continued, not completion of a real model or a platform checklist task. No individual task cancellation API was exercised.

The single focused test passed on macOS Headless with IP networking denied, process execution limited to the test executable and writes limited to a new temporary directory. It asserts the exact quota error, real page interaction, scoped revocation, task queue/handoff behavior and both sender closures. Native NSH source and the synthetic page execute for real; authorization, host lifecycle decisions and the task callback are simulated. This run covers a node quota during page startup only, not memory exhaustion, per-call CPU time, a quota event during an already-ready page, actual Android/macOS AppView, real device behavior, audio, microphone, voice interruption or real playback. N07 as a whole remains open; formal dynamic loading and personal-input cross-device transfer remain disabled.

## Reproduce

Requires the fixed local NSH source, previously built public synthetic page and prepared offline Cargo cache:

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-0133fcc15a66/run.sh
```

The script uses the checked-in native test lock, a fresh `/tmp` target with debug information disabled, no network and no Java/JNI, and removes its own source copies, build and synthetic installation on exit. It does not modify the original personal worktree, pre-existing installations or shared source. The task's temporary run logs were removed; previously authorized cached crates and the source fixture remain for reproduction.
