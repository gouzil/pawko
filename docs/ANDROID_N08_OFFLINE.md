# Android N08 local title and queued revision

## Reproduce

From this Android worktree with its existing offline SDK, Rust cache, dedicated Android 15 arm64 AVD and read-only synthetic handoff in `/tmp/pawko-android-split-handoff-e5a64a`:

```sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=offline sh tools/nsh-android-signed-appview-test.sh
```

The entry checks the AVD serial, name, path, architecture and absence of the dedicated test package. It pins the official NSH 0.11.1 SDK, original fixture source hashes, Rust 6c9e73ce710decaf9355f5781c3033a01e7c0af2 and the handoff signer 948c31b805f19afca1cd2b7b3e1804d352992c41. It uses the handoff's public JS and capabilities as **source material**. The runner prepares two candidates before installation, using a fresh one-day ephemeral test root, signing keys held only in the offline signing process and a new private installation. The second source has exactly the hand-inserted Quick adjust slider from the personal N08 fixture. It is a prebuilt control. The initial package digest and revision base belong to this signing round. The original root, packages and records stay separate.

The phone loads the verified cache by exact package digest and rechecks signature, current validity, identity, source, runtime and capabilities. Each cold open obtains fresh synthetic scoped grants after exclusive recovery, starts Unconfirmed and waits for the same inner view's Android frame and PixelCopy observation before Healthy. The outer test NSH controls invoke Rust via the component property. They never expand the signed inner page's open/update permissions. The host reads the title through draft.read and emits it into its own visible NSH header. Each screen check only uses the synthetic test window. System taps drive real sliders and test controls. Temporary APKs, device XML, the isolated installation, private database, temporary keys and signer target are removed on exit.

## Observed on the Android 15 emulator

- The first input saved [6,10,10] and displayed 69.23, 115.39 and 115.38 yuan. A fresh process read the verified cached v1 and retained the same amounts without another update. Host title Synthetic was visible above the signed page's 旅行分账.
- Tapping RENAME rejected a whitespace control and saved 家庭旅行本地标题 via the separate host draft.write ticket. Source, inputs and the exact cached package bytes matched before and after. Only the host caption changed. The original inner title and slider position remained. The Android UI hierarchy and the host title's nonempty dark pixel mask independently showed the change and its persistence after restarts. No screenshot was retained.
- A tap saved [4,10,10] and the page displayed 50.00, 125.00 and 125.00. QUEUE submitted the synthetic request against the exact v1 digest. Duplicate enqueue returned false. A revoked draft.write ticket failed to rename. The queue remained chat_pending with one request, zero claims and zero revision activations. A third process recovered the same request, title, v1 bytes and amounts. A further slider edit saved [3,10,10] and displayed 39.13, 130.44 and 130.43.
- RESUME simulated builder availability. Duplicate enqueue and claim returned false. The single callback received the original request. Preview left v1 current until a separate APPROVE tap. One recovery activation returned true and a retry returned false. SQLite audit counted one transition to chat_claimed and one activation for this revision. A fourth process declined both retries and showed the inherited title, amounts and actual new v2 slider without replay. Tapping Quick adjust saved [6,10,10] and returned 69.23, 115.39 and 115.38. Each input gesture had one observed Rust update readback.

The APK has no Android permissions. Test build subprocesses use offline inputs. No builder, model or network endpoint was called for the edit or the queue. Builder outage and restoration were simulated by withholding then providing the prebuilt candidate. This leaves actual system network loss/reconnect, real build delivery or generation on the phone, platform-protected identity and storage, physical hardware and production loading unverified. The host header shows local metadata. The signed page's own title remains fixed.
