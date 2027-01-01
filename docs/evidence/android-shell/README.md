# Pawko Android shell evidence

## Baseline and scope

- Base: `1ee7e78a141e17cb526718ca765d110f396bc8b6` (`main`)
- Merged `origin/main`: `27c84150584f8252db053b763bea5339e54f6272` (includes the Mac shell)
- Branch: `gouzil/pawko-android-shell`
- NSH: official `nsh 0.11.1 (9b9260c)`; source
  `9b9260cd8ce04e797729e424c6188f79715bce85`
- The change adds the Android product shell, its Rust state, the shared shell
  theme, and the root `justfile` Android entry points. The merge keeps both the
  Mac and Android `justfile` entry points. It does not change shared page
  internals, the personal generator, Mac pages, or the Chinese speech scene.
- No handwritten Java/Kotlin/JNI, no OpenUI, and no Makefile were added.
- The shell carries no fabricated product data: pending/active tasks, devices,
  and automation show honest "尚未同步" empty states; the device rows, map
  places, route copy, timers, task ids, and voice scope were removed together
  with their demo actions. Prototype simulation controls are not in the
  product UI.

## Voice connection policy

- Product default is `VoicePhase::Idle`: the home voice slot shows
  "语音未连接" with a static slashed microphone. It does not show "正在听",
  a wave animation, a fold button, mute/end buttons, or a voice pill.
- The idle map has no floating paw and no paw/mute/end/hide controls. The
  Rust state machine rejects fold, unfold, mute, resume, interrupt, end,
  paw toggle, and paw hide while idle.
- The formal product has no `RECORD_AUDIO` permission and no microphone or
  audio wiring. No product action can enter listening or answering; only a
  future real host voice state source may do that. The old synthetic
  `voice.answer` action and all route/task demo actions were removed.
- `android/AppTestEntry.tsx` and `android/TestControls.tsx` are a separate
  test-only entry. `android/native/build.rs` emits `pawko_shell_test` only
  when `PAWKO_SHELL_TEST=1`; that build enables the `test.listen`,
  `test.answer`, and `test.idle` actions. Ending voice in the test-only build
  shows a static "语音已结束" bar with no resume/end controls; Rust rejects
  resume, end, interrupt, unfold, fold, mute, and paw actions in `Ended`. The
  formal `android/App.tsx` build never imports the test entry and is built
  with `PAWKO_SHELL_TEST=0`.
- Headless TSX/Rust tests run directly without an APK. The test APK is used
  only for isolated AVD screenshots and for checking the packaged test-only
  entry; it is not a product deliverable.

## Verification

### Offline, no-Java test run

Set `NSH_SOURCE`, `NSH_BIN`, and `CARGO_HOME` to the local official NSH
checkout/binary and offline Cargo cache (home-relative examples below), then:

```sh
env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
  NSH_SOURCE=~/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-mac-source \
  NSH_BIN=~/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-official/nsh/bin/nsh \
  CARGO_HOME=~/orca/workspaces/pawko/pawko-android-nsh-v08/build/pawko-native-929-cargo \
  CARGO_TARGET_DIR="$PWD/build/android-shell-target" \
  OFFLINE=1 just android-shell-test
```

Result: passed. `nsh check` passed for both `App.tsx` and `AppTestEntry.tsx`;
`nsh test` passed 10 Rust tests and 7 TSX tests (17/17). A separate
product-mode `cargo test` (without `PAWKO_SHELL_TEST`) passed 6 Rust tests,
including `test_actions_are_absent_in_product_builds`.

The script also asserts that `justfile` keeps `native-test`, `window-test`,
`build-pawko-main`, `build-pawko-companion`, `mac-shell-test`,
`android-shell-test`, `android-shell-build`, and `android-shell-screenshot`.
`tools/android-shell-test.sh` runs the NSH checks/tests and the product-mode
`cargo test` through `sandbox-exec` with Java/JDK launchers denied.

The TSX assertions cover the required metrics actually taking effect (voice
bar height 46 / radius 16 / 1px line border, card radius 17, bottom navigation
height 79 / top border / button width 60 and height >= 51 / radius 15 / 11px,
brand font size 23), the light and dark button/avatar styles (fold 38x39 /
11px, mute height 40 / radius 14 / width >= 37 / 13px, end height 34 / radius
12 / width >= 42 / 13px, folded answering pill height 35 / radius 25 / 13px,
ended static bar 46px / radius 16), the map action style (height 46 / radius
22 / `#147a64` / opacity 0.45 / white 13.5px label), the search box (top 17 /
height 52 / radius 26 / shadow `0 3px 11px #14312217`), the floating paw
(absolute top 80, 11dp below the search box; height >= 42; radius 24; shadow;
42-high side buttons with 1px dividers; 19px paw icon), the automation wrapper
(37x39 / radius 11 / `--tint`), the interrupt buttons, the idle state and
absence of idle voice controls, the test-only entry, and forbid the demo
device rows, map/route copy, timers, and prototype controls. `layoutTree`
assertions count 7 wave bars in the voice bar, folded pill, and floating paw
(bar heights 8,15,22,12,18,10,14 vs prototype 6,13,19,10,17,23,13 — a known
non-blocking height difference). The automation row container is read with
`app.layout("id:automation-icon-box")` / `app.viewStyle("id:automation-icon-box")`
(37x39, radius 11, `--tint`). Padding, gap, margins, Canvas stroke
widths/transforms, selected-nav stroke/fill, and glyph geometry are checked by
source review and screenshots only, not asserted. `ELEMENT-AUDIT.md` lists the
exact coverage per element.

The test script asserts the exact required token values (`#f9f5ef`, `#fffefa`,
`#302922`, `#c9521b`, `#ef6e2d`, plus the light/dark rose, red, softgreen, and
green values), `mapAction #147a64`, that every token declared in
`shared/theme/pawko-shell.json` is referenced by the shell sources except
`brand`, which is intentionally retained with no Android shell consumer (the
cat blush is the illustration constant `#f0794b`), and that `brand` stays
unused while `#f0794b` stays in `android/shell-art.ts`.

First failures this round: none. `just android-shell-test` passed on the first
run after the changes.

### APK build and verification

```sh
env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
  NSH_SOURCE=~/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-mac-source \
  NSH_BIN=~/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-official/nsh/bin/nsh \
  CARGO_HOME=~/orca/workspaces/pawko/pawko-android-nsh-v08/build/pawko-native-929-cargo \
  CARGO_TARGET_DIR="$PWD/build/android-shell-target" \
  ANDROID_HOME=~/Library/Android/sdk \
  ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/27.1.12297006 \
  NSH_AAR=~/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-official/extracted/nsh-embed-android/nsh.aar \
  OFFLINE=1 just android-shell-build
```

Result: passed. The NSH bundle and Rust build run under the no-Java wrapper.
JDK 17 is used only by the official Android packaging/signing toolchain
(`d8`, `keytool`, `apksigner`, and `nsh package`).

- Formal APK: `build/android-shell/apk/Pawko.apk`
- SHA-256 (this build): `c7ce34a61023fcc259a34f4c268e2083af3417a81506a02f65fbe16f2d1c60ec`
- Package: `local.pawko.android`; launcher `com.longbridge.nsh.AppActivity`
- ABI: `arm64-v8a`; minSdk 26; targetSdk 36; debug v2/v3 signature
- Permissions: `local.pawko.android.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`,
  `INTERNET`, `ACCESS_NETWORK_STATE`, `POST_NOTIFICATIONS`; no `RECORD_AUDIO`
- Formal APK `test_entry=absent` (checked in `assets/nsh/bundle.nshc` and
  `lib/arm64-v8a/libnsh.so` for the test labels and `test.*` actions)
- This is a debug-signed shell artifact, not a production-signed APK.

The temporary test-only APK was built with `ANDROID_SHELL_TEST_BUILD=1` and
`PAWKO_SHELL_TEST=1`, package `local.pawko.android.test`, and is not shipped
as the product APK. Its verification is recorded in `verification-test.txt`
(this build SHA-256
`f05be65160658269557de3fe65b45d3b8ef12698ec850c827d32e20f790141a8`);
`test_entry=present`, and `test.listen`, `test.answer`, and `test.idle` are
present in both `assets/nsh/bundle.nshc` and `lib/arm64-v8a/libnsh.so`. A
debug-signed APK's SHA-256 may change between builds and is not a stable
identifier: the SHA values here identify the specific formal build in
`verification.txt` and test build in `verification-test.txt`. Permissions,
ABI, SDK, and signature schemes stay the same; re-packaging with the same
debug key, runtime, and cache can also reproduce the same SHA.

See `verification.txt` for the full badging, permission, signature, and APK
contents output; `dependencies.txt` for the offline Cargo dependency tree; and
`environment.txt` for the tool and AVD process record.

### Read-only AVD screenshots

Build the formal APK above, then build the temporary test APK with
`ANDROID_SHELL_TEST_BUILD=1 just android-shell-build` (same NSH/SDK
environment), and run:

```sh
env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
  ANDROID_HOME=~/Library/Android/sdk \
  ANDROID_SERIAL=emulator-5598 \
  ANDROID_SHELL_APK="$PWD/build/android-shell/apk/Pawko.apk" \
  ANDROID_SHELL_TEST_APK="$PWD/build/android-shell-test/apk/Pawko.apk" \
  ANDROID_SHELL_SCREENSHOTS="$PWD/build/android-shell/screens-final" \
  sh tools/android-shell-screenshot.sh
```

Result: passed. The script installed the formal APK first, captured the idle
states, uninstalled it, then installed the test-only APK, captured the
test-entry states (including the folded answering pill in light and dark),
uninstalled it, and removed `/sdcard/pawko-shell.xml`. It used only the
pre-existing read-only `pawko_nsh_test` AVD (`emulator-5598`, Android 15 / API
35, 1080x1920, 420 dpi); the AVD process PID 67098 was started before this task
and was left running unchanged. All 16 captures were inspected.

| Screenshot | Build / state |
| --- | --- |
| `screenshots/home-idle-light.png` | Formal APK; default idle home, "语音未连接", no wave or voice controls |
| `screenshots/home-idle-dark.png` | Formal APK; idle dark appearance |
| `screenshots/tasks-empty-light.png` | Formal APK; tasks shell placeholder with map entry |
| `screenshots/map-idle-light.png` | Formal APK; idle map, no floating paw or voice controls |
| `screenshots/home-listening-light.png` | Test-only entry; listening voice bar |
| `screenshots/home-folded-light.png` | Test-only entry; folded voice pill |
| `screenshots/map-listening-light.png` | Test-only entry; direct map listening, no paw |
| `screenshots/map-folded-listening-light.png` | Test-only entry; folded voice, collapsed paw |
| `screenshots/map-paw-expanded-light.png` | Test-only entry; expanded listening paw |
| `screenshots/map-muted-light.png` | Test-only entry; muted paw with resume/end/hide |
| `screenshots/map-answering-light.png` | Test-only entry; light expanded answering paw |
| `screenshots/home-folded-answering-light.png` | Test-only entry; folded top pill "正在回答" (light `#e8f4e9` / `#207559`) |
| `screenshots/home-folded-answering-dark.png` | Test-only entry; folded top pill "正在回答" (dark `#213a30` / `#79d6a8`, 25,343 `#213a30` pixels) |
| `screenshots/home-answering-dark.png` | Test-only entry; expanded dark answering bar (`#1d1e1d` card, `#79d6a8` text; 0 `#213a30` pixels — a different state from the folded pill) |
| `screenshots/map-answering-dark.png` | Test-only entry; dark expanded answering paw |
| `screenshots/map-muted-dark.png` | Test-only entry; dark muted paw |

## Visual comparison with figure 1 and figure 2

- **Layout:** Home contains the brand, search/appearance controls, the 46px
  voice slot, the confirmed/pending, active, device, and automation groups,
  and the five-item bottom navigation. The map contains the search bar, route
  card, and (only when voice is active) the floating paw, positioned 11dp
  below the search box (`top` 80 after the search box's `top` 17 + height 52).
  The expanded voice bar, folded pill, and floating paw each have 7 wave bars
  (the prototype's `vmark()` uses `wave(7)` in all three places; the two
  `wave(6)` uses are conversation message labels). Bar heights remain
  8,15,22,12,18,10,14 vs the prototype's 6,13,19,10,17,23,13 — a known
  non-blocking difference. The AVD is
  411x731dp rather than the prototype's 390x820dp, so all four groups fit on
  one screen.
- **Metrics:** The shell uses the required `#f9f5ef` paper, `#fffefa` card,
  `#302922` ink, and `#c9521b` orange tokens. `#ef6e2d` remains in
  `shared/theme/pawko-shell.json` (its value is asserted by the test script)
  but has no Android shell consumer; the cat blush is `#f0794b`. The voice bar
  is 46px with 16px corners, cards are 17px, the bottom navigation is 79px,
  and the brand is 23px. These values are asserted by the TSX tests and
  visible in the captures.
- **Appearance:** The confirmed Android baseline is warm-paper light. The
  product defaults to light and keeps the prototype's dark appearance behind
  the shell appearance control.
- **Components and icons:** The shell includes rounded cards, the voice
  bar/pill, circular icon buttons, the five-item navigation, the map route
  card, and the floating paw with collapsed, expanded, muted, and hidden
  states. The brand avatar draws the prototype cat geometry (ears, forehead
  marks, eyes, muzzle, whiskers, blue scarf, paw, and body) in Canvas; the
  blush uses the prototype illustration constant `#f0794b`, not `--brand`
  (`--brand` stays in `shared/theme/pawko-shell.json` but has no Android shell
  consumer); the five navigation icons use the prototype paths with the
  selected tint fill and 2.1 stroke; the automation icon uses the prototype
  calendar plus clock; the mute action uses the slashed microphone; the
  floating paw uses the prototype four-toe/pad path. No external image or
  dependency was added.
- **Map:** The map is a deterministic Canvas illustration of streets, parks,
  and a bay. It has no place labels, route line, pin, or route copy; the route
  card shows "尚未选择目的地 / 路线信息尚未同步" and a disabled navigation
  entry. This is intentional because no real route source is connected.
- **Interaction states:** Idle hides the paw and all voice controls. In the
  test-only build, listening/folded/muted/answering/hidden paw states are
  Rust-owned and shared by the home voice bar, map paw, and controls. Direct
  map listening hides the paw; folding the voice bar exposes the collapsed
  paw; muting/resuming synchronizes across entries; answering expands the paw
  with interrupt/mute/end/hide; ending voice shows a static "语音已结束" bar
  with no resume/end controls. The product build cannot enter listening or
  answering. The wave bars are static in every state; driving them from real
  audio is pending a real host voice source.
- **Buttons verified against the prototype:** The light "结束" button keeps
  the prototype light `--rose #fce6df` / `--red #c14731` pair (the design image
  is the dark theme, where the same button is `#422824` / `#ff8277` and the
  dark capture matches it). The folded "正在回答" top pill is captured in
  `screenshots/home-folded-answering-dark.png` (25,343 `#213a30` pixels,
  3,117 `#79d6a8` pixels) and `screenshots/home-folded-answering-light.png`
  (light `#e8f4e9` / `#207559`). The expanded answering bar in
  `screenshots/home-answering-dark.png` is a different state: dark card
  `#1d1e1d` with `#79d6a8` text and 0 pixels of `#213a30`. The floating paw's
  wave is orange `#ffac6a` in the answering state as in figure 2, not the
  header pill's green.

Remaining differences: the system status bar is the real Android status bar
rather than the prototype mock `18:32`; Android system font fallback is used
instead of Avenir Next/PingFang; the map is a deterministic Canvas
illustration rather than a map SDK or real road network; and the secondary
bottom tabs are shell placeholders rather than restyled shared task,
conversation, device, or profile pages. The search and automation buttons are
shell entry points without destination pages. The map primary action is a
disabled `#147a64` control because no real route data is connected; the
prototype's "开始模拟导航" label was not carried into the product. Task rows
and their pause button were removed with the fabricated task data, and no
shared task page is embedded in this shell. The product shows "语音未连接"
because no microphone/audio or real voice host is connected; test-only
screenshots demonstrate the active states but are not product behavior. The
wave bars are static; real audio has not driven them. `--brand` is retained in
the shared theme with no Android shell consumer (the blush is `#f0794b`). The
wave bar counts match the prototype (7 in the expanded bar, folded pill, and
floating paw), while bar heights differ (8,15,22,12,18,10,14 vs
6,13,19,10,17,23,13).

Unverified: physical Android devices, a production-signed APK, real model or
audio recording/playback, real map routing, notifications/lock screen, and Mac
host wiring to the shared theme. The product cannot reach "正在回答" without
a real host voice state source; the answering captures come from the
test-only build. The shared theme file is available for Mac reuse, but no Mac
page or host was changed in this task.
