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

## Verification

### Offline, no-Java test run

```sh
env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
  NSH_SOURCE=/Users/gouzi/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-mac-source \
  NSH_BIN=/Users/gouzi/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-official/nsh/bin/nsh \
  CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-android-nsh-v08/build/pawko-native-929-cargo \
  CARGO_TARGET_DIR="$PWD/build/android-shell-target" \
  OFFLINE=1 just android-shell-test
```

Result: passed. `nsh check` passed; 8 Rust tests and 4 TSX tests passed
(12/12). The script also asserts that `justfile` keeps `native-test`,
`window-test`, `build-pawko-main`, `build-pawko-companion`, `mac-shell-test`,
`android-shell-test`, `android-shell-build`, and `android-shell-screenshot`.
`tools/android-shell-test.sh` runs both NSH commands through `sandbox-exec`
with Java/JDK launchers denied.

The TSX assertions cover the required metrics actually taking effect (voice
bar height 46 / radius 16, card radius 17, bottom navigation height 79, brand
font size 23), the light and dark button/avatar styles, the map action style,
and forbid the demo device rows, map/route copy, timers, and prototype
controls. The test script also asserts the exact required token values
(`#f9f5ef`, `#fffefa`, `#302922`, `#c9521b`, `#ef6e2d`, plus the light/dark
rose, red, softgreen, and green values) and that every token declared in
`shared/theme/pawko-shell.json` is referenced by `android/App.tsx`.

Historical development first failure: the early offline NSH test failed on the
yanked `field-offset 0.3.6` / GTK4 dependency path. The helper now creates a
temporary `[patch.crates-io]` from the clean official NSH source and removes it
on exit; the final offline run above passed. A later new test initially pressed
the voice-fold control on the map page, where that control does not exist; the
test was corrected to verify the map's direct-listening and folded-paw states.

### APK build and verification

```sh
env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
  NSH_SOURCE=/Users/gouzi/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-mac-source \
  NSH_BIN=/Users/gouzi/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-official/nsh/bin/nsh \
  CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-android-nsh-v08/build/pawko-native-929-cargo \
  CARGO_TARGET_DIR="$PWD/build/android-shell-target" \
  ANDROID_HOME=/Users/gouzi/Library/Android/sdk \
  ANDROID_NDK_HOME=/Users/gouzi/Library/Android/sdk/ndk/27.1.12297006 \
  NSH_AAR=/Users/gouzi/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-official/extracted/nsh-embed-android/nsh.aar \
  OFFLINE=1 just android-shell-build
```

Result: passed. The NSH bundle and Rust build run under the no-Java wrapper.
JDK 17 is used only by the official Android packaging/signing toolchain
(`d8`, `keytool`, `apksigner`, and `nsh package`).

- APK: `build/android-shell/apk/Pawko.apk`
- SHA-256: `f4338eba2aeb8f181e63b4e16fa4e8ede76107b2511d62826c3386dfa464db2c`
- Package: `local.pawko.android`; launcher `com.longbridge.nsh.AppActivity`
- ABI: `arm64-v8a`; minSdk 26; targetSdk 36; debug v2/v3 signature
- Permissions: `INTERNET`, `ACCESS_NETWORK_STATE`, `POST_NOTIFICATIONS`
- This is a debug-signed shell artifact, not a production-signed APK.

See `verification.txt` for the full badging, permission, signature, and APK
contents output; `dependencies.txt` for the offline Cargo dependency tree; and
`environment.txt` for the tool and AVD process record.

### Read-only AVD screenshots

```sh
env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
  ANDROID_HOME=/Users/gouzi/Library/Android/sdk \
  ANDROID_SERIAL=emulator-5598 \
  ANDROID_SHELL_SCREENSHOTS="$PWD/build/android-shell/screens-final" \
  just android-shell-screenshot
```

Result: passed. The script installed the APK on the pre-existing read-only
`pawko_nsh_test` AVD (`emulator-5598`, Android 15 / API 35, 1080x1920,
420 dpi), captured the states below, uninstalled `local.pawko.android`, and
removed `/sdcard/pawko-shell.xml`. The AVD process was started before this
task and was left running unchanged.

| Screenshot | State |
| --- | --- |
| `screenshots/home-light.png` | Default warm-paper home, honest empty states, voice bar, bottom navigation |
| `screenshots/home-dark.png` | Dark appearance |
| `screenshots/home-folded-light.png` | Folded voice bar as a status pill |
| `screenshots/home-folded-dark.png` | Folded voice pill in dark appearance |
| `screenshots/tasks-empty-light.png` | Tasks shell placeholder with the map entry |
| `screenshots/map-listening-light.png` | Direct map listening; no floating paw; empty route state |
| `screenshots/map-folded-listening-light.png` | Folded voice; collapsed floating paw |
| `screenshots/map-paw-expanded-light.png` | Expanded paw controls in listening |
| `screenshots/map-muted-light.png` | Muted paw with resume/end/hide controls |
| `screenshots/map-folded-listening-dark.png` | Folded voice and collapsed paw in dark appearance |
| `screenshots/map-paw-expanded-dark.png` | Expanded paw controls in dark appearance |
| `screenshots/map-muted-dark.png` | Muted paw in dark appearance |

## Visual comparison with figure 1 and figure 2

- **Layout:** Home contains the brand, search/appearance controls, 46px voice
  bar, the confirmed/pending, active, device, and automation groups, and the
  five-item bottom navigation. The map contains the search bar, route card,
  and floating paw. The AVD is 411x731dp rather than the prototype's
  390x820dp, so the content is shorter than the prototype and all four groups
  fit on one screen.
- **Metrics:** The shell uses the required `#f9f5ef` paper, `#fffefa` card,
  `#302922` ink, `#c9521b` orange, and `#ef6e2d` brand tokens. The voice bar is
  46px with 16px corners, cards are 17px, the bottom navigation is 79px, and
  the brand is 23px. These values are asserted by the TSX tests and visible in
  the captures.
- **Appearance:** The confirmed Android baseline is warm-paper light. The
  screenshots therefore use light by default, while retaining the prototype's
  dark appearance behind the shell appearance control.
- **Components and icons:** The shell includes rounded cards, the voice
  bar/pill, circular icon buttons, the five-item navigation, the map route
  card, and the floating paw with collapsed, expanded, muted, and hidden
  states. The brand avatar draws the prototype cat geometry (ears, forehead
  marks, eyes, muzzle, whiskers, blue scarf, paw, and body) in Canvas; the
  five navigation icons use the prototype paths with the selected tint fill
  and 2.1 stroke; the automation icon uses the prototype calendar plus clock;
  the mute action uses the slashed microphone; the floating paw uses the
  prototype four-toe/pad path. No external image or dependency was added.
- **Map:** The map is a deterministic Canvas illustration of streets, parks,
  and a bay. It has no place labels, route line, pin, or route copy; the route
  card shows "尚未选择目的地 / 路线信息尚未同步" and a disabled navigation
  entry. This is intentional because no real route source is connected.
- **Interaction states:** Listening, folded, muted, ended, and hidden paw
  states are Rust-owned and shared by the home voice bar, map paw, and
  controls. Direct map listening hides the paw; folding the voice bar exposes
  the collapsed paw; muting/resuming synchronizes across entries. The
  `voice.answer` Rust action still switches to the "正在回答" state with
  interrupt controls and an expanded paw, but there is no product trigger in
  this round: the model/voice runtime is not connected and the previous demo
  route-start trigger was removed.
- **Buttons verified against the prototype:** The light "结束" button keeps
  the prototype light `--rose #fce6df` / `--red #c14731` pair (the design image
  is the dark theme, where the same button is `#422824` / `#ff8277` and the
  dark capture matches it). The dark "正在回答" header pill is `#213a30` with
  `#79d6a8` text, matching the prototype and figure 2 pixels. The floating
  paw's wave is orange `#ffac6a` in the answering state as in figure 2, not
  the header pill's green.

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
shared task page is embedded in this shell. Real microphone/model/network,
accounts, device permissions, notifications, lock screen, and real routes are
not connected.

Unverified: physical Android devices, a production-signed APK, real model or
audio recording/playback, real map routing, notifications/lock screen, and Mac
host wiring to the shared theme. The shared theme file is available for Mac
reuse, but no Mac page or host was changed in this task.
