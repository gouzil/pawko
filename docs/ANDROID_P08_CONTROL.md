# P08 Android local process controls and transport preflight

```sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-p08-control.sh
```

The runner archives shared/album at 9eab52116dbfd06c82de24f635a3223249259128 into its own directory and runs three exact tests on the dedicated Android 15 arm64 emulator. Rust uses the existing offline lock and cache, a temporary target, disabled wrappers and a network-denying build sandbox. Each shell invocation checks the exact AVD and uses a separate phone-side TMPDIR created by mktemp. Cleanup removes only this temporary fixture, binary and build tree.

## Observed controls

- The nonterminal ADB shell check sent one UTF-8 JSON line including LF, 4096 bytes total, twice in separate processes. Both replies parsed with stdin still open. Diagnostics stayed on stderr. Exit 73 propagated with no response. A 4097-byte request was refused before execution. The initial negative self-test used a fixed padding estimate and produced a short frame. It failed and was replaced with exact encoded byte sizing. These synthetic shell echoes check the pipe only.
- All three unmodified Rust tests returned one passed, zero failed each. The remote-only album 1.0.0 interface 1 was selected for the fixture Mac with the second cover. No grant, single file, stale transfer and stale read grants after reauthorization, wrong version or cloud destination produced zero submissions and zero payload and wire bytes. Offline and unpaired observations stayed waiting. Source bytes, inode and mode checks passed.
- On the successful synthetic path the Android shell process sent two PNGs totaling 138 bytes, once in a 605-byte submission. The local receiver role performed one write then exited before returning a receipt. Reopened receivers independently checked the original operation. One query and one duplicate query used 109 bytes each with zero additional image payload and zero additional writes. A single 979-byte encrypted output yielded 947 bytes of HTML with the blue second cover before the red first image and one occurrence each. Both readbacks agreed. The missing-output negative control returned unknown twice and produced no replacement.

Both roles in this control were Android shell processes, using local pipes, synthetic pairing, test keys and mock grants. The phone role stayed alive while receiver processes restarted. This control covers neither a Mac application nor a phone reboot, Android UI, user-selected files, a physical phone, system authorization or network pairing. The shared fixture at this revision invokes its own test executable for the receiver. The cross-platform test uses a separate entry once handed off.
