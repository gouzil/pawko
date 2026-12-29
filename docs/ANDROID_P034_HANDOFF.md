# P03 and P04 on one synthetic album across Android 15 and Mac

```sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-p08-dual.sh handoff
```

The eight [P08 controls](ANDROID_P08_DUAL.md) and [Mac receipt check](ANDROID_P08_MAC_VERIFY.md) use separate installations and fixed versions. This mode archives shared/album at fbd0e943defa216902f3ce5cce528ebc4b3806b8 for both binaries. It checks the blob 4409e83ac33e208bfa9ead1ed31400d0d41da045 of shared/album/tests/p034_relay.py, then imports its unchanged scenario and uses transport.exchange from 6ea0657. The runner checks the dedicated Android 15 arm64 emulator name, serial, path and ABI. Rust builds offline with an isolated target and disabled wrappers.

Each numbered action in the [sanitized sequence](ANDROID_P034_HANDOFF.trace.txt) starts a new native process except for the two marked fixture moves. The Android role runs under the AVD shell, and the Mac role runs as a separate arm64 process on the host. Both use the same fresh installation marker and their own 0700 TMPDIR across restarts. The adapter forwards the original JSON objects over local standard streams. Only verified public fields are printed. Review handles, raw frames, fixture photos, installation identifiers and transcript bodies are omitted.

## Same task, cover 2 and progress 2

| Stage | Agent | Scheduler | Revision | Checkpoints | Exports |
| --- | --- | --- | ---: | ---: | ---: |
| Review, unconfirmed | original-first | round-robin | 2 | 1 | 0 |
| New review, old approval exits 2 | date-first | round-robin | 4 | 3 | 0 |
| Explicit new approval and lost receipt | date-first | round-robin | 7 | 7 | 1 |
| New scheduler, still submitted | date-first | priority | 9 | 9 | 1 |
| Two unresolved probes with output hidden | date-first | priority | 10, 11 | 10, 11 | 1 |
| Recovery and repeated readback | date-first | priority | 13, 14 | 13, 14 | 1 |
| Repeated receipt accepted, verified | date-first | priority | 14 | 14 | 1 |

- The scoped offer selected the Mac-only exporter. The new Agent changed the answer and review binding. The shared runner compared draft, task, executor, preview digest, cover, progress, resource and received scope. The Android adapter additionally compared the original draft and preview fields at every Mac stats sample. Checks occur in memory. The old review failed and the original lease was stale. No new permissions were observed. The synthetic interview committed segment a1 before the switch, b1 on a parallel thread in the switch checkpoint and a2 on reopen. Repeated append deduplicated and the final transcript revision remained 3.
- Only the new review had explicit simulated approval. The receiver recorded a denied stale Agent write and one actual export, then exited 73 with no stdout. The sealed lease stayed submitted. An Agent frame used as a scheduler change exited 2. The valid switch preserved the old operation and digest, blocked dispatch, invalidated the old dispatcher, denied old execution and gave the new scheduler no writable candidate. Four late callbacks on the original ticket returned stale, two before and two after result recovery.
- The missing-result control moved only the unique synthetic output aside within this installation. Both probes returned unknown and repeated approvals stayed blocked. The original encrypted file was restored. The first verified query reconciled once, the second zero times. Each delivered once with cover 2 and zero exports, matching the bound task, operation, installation, executor and pinned digest. Shared Rust checks the actual cover-2 HTML marker and exact second blue PNG before the first red one, each once. The holder accepted the same receipt twice and a fresh Android process recovered it. The original out_* file retained its inode, mtime, length and ciphertext SHA-256 wherever present.
- Each Mac stats snapshot agreed with the accumulated stderr events for 14 checkpoints and 1 album export. A checkpoint can advance even on a verified query. This is a measured count at the fixture's guarded export boundary, separate from ordinary journal updates. Android emitted one 605-byte decoded submission with two synthetic PNGs totaling 138 bytes. Both change requests, all recovered checks and receipt acceptance carried no new PNGs. Five probes totaled 545 decoded bytes. Transport envelopes and control traffic are separate.

This covers the actual two native architectures with local ADB and process pipes. Approvals, policies, session evidence, user identities and transcript text were synthetic. Repeated fresh processes and the simulated loss exit were exercised. No production network, pairing, OS grants, actual microphone or speech, app interface, physical phone, platform anti-rollback, live model or cross-device personal data was involved. No UI or mechanism for production service installation was added.
