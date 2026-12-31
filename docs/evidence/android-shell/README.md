# Pawko Android shell evidence

## Baseline and scope

- Base: `1ee7e78a141e17cb526718ca765d110f396bc8b6` (`main`)
- Branch: `gouzil/pawko-android-shell`
- NSH: official `nsh 0.11.1 (9b9260c)`; source
  `9b9260cd8ce04e797729e424c6188f79715bce85`
- The change adds the Android product shell, its Rust state, the shared shell
  theme, and the root `justfile` Android entry points. It does not change
  shared page internals, the personal generator, Mac pages, or the Chinese
  speech scene.
- No handwritten Java/Kotlin/JNI, no OpenUI, and no Makefile were added.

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

Result: `nsh check` passed; 7 Rust tests and 4 TSX tests passed (11/11).
`tools/android-shell-test.sh` runs both NSH commands through `sandbox-exec`
with Java/JDK launchers denied.

Historical development first failure: the early offline NSH test failed on the
yanked `field-offset 0.3.6` / GTK4 dependency path. The helper now creates a
temporary `[patch.crates-io]` from the clean official NSH source and removes it
on exit; the final offline run above passed. A later new test initially pressed
the voice-fold control on the map page, where that control does not exist; the
test was corrected to verify the map's direct-listening and answering states.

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
- SHA-256: `01f9f3ca7bc7bcb21dd913964673a6ae3df38ad99cdc903e49a04571967e15cb`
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
  ANDROID_SHELL_SCREENSHOTS="$PWD/build/android-shell/screens-final-v3" \
  just android-shell-screenshot
```

Result: passed. The script installed the APK on the pre-existing read-only
`pawko_nsh_test` AVD (`emulator-5598`, Android 15 / API 35, 1080x1920,
420 dpi), captured the states below, uninstalled `local.pawko.android`, and
removed `/sdcard/pawko-shell.xml`. The AVD process was started before this
task and was left running unchanged.

| Screenshot | State |
| --- | --- |
| `screenshots/home-light.png` | Default warm-paper home, voice bar, cards, bottom navigation |
| `screenshots/home-bottom-light.png` | Scrolled home showing the automation card |
| `screenshots/home-dark.png` | Dark appearance |
| `screenshots/home-folded-light.png` | Folded voice bar as a status pill |
| `screenshots/home-answering-dark.png` | Home answering pill |
| `screenshots/map-listening-light.png` | Direct map listening; no floating paw |
| `screenshots/map-folded-listening-light.png` | Folded voice; collapsed paw |
| `screenshots/map-answering-light.png` | Expanded paw with answering controls |
| `screenshots/map-answering-dark.png` | Expanded answering paw in dark appearance |
| `screenshots/map-muted-dark.png` | Muted paw with resume/end/hide controls |

## Visual comparison with figure 1 and figure 2

- **Layout:** Home contains the brand, search/appearance controls, 46px voice
  bar, the confirmed/pending, active, device, and automation groups, and the
  five-item bottom navigation. The map contains the search bar, route card,
  walking-route badge, and floating paw. The AVD is 411x731dp rather than the
  prototype's 390x820dp, so the automation card requires scrolling to reach.
- **Metrics:** The shell uses the required `#f9f5ef` paper, `#fffefa` card,
  `#302922` ink, `#c9521b` orange, and `#ef6e2d` brand tokens. The voice bar is
  46px with 16px corners, cards are 17px, the bottom navigation is 79px, and
  the brand is 23px. These values are asserted by the TSX tests and visible in
  the captures.
- **Appearance:** The confirmed Android baseline is warm-paper light. The
  screenshots therefore use light by default, while retaining the prototype's
  dark appearance behind the shell appearance control.
- **Components and icons:** The shell includes rounded cards, the voice
  bar/pill, circular icon buttons, progress bars, the five-item navigation, the
  map route card, and the floating paw with answering, muted, and hidden
  states. Icons and the brand cat face are simplified Canvas drawings rather
  than the prototype's exact SVG assets.
- **Interaction states:** Voice listening, answering, muted, and ended states
  are Rust-owned and shared by the home pill, map paw, and controls. Direct map
  listening hides the paw; folding the voice bar exposes the collapsed paw;
  answering expands it with interrupt/mute/end/hide; mute synchronizes across
  entries. Task pause, navigation, route start/stop, and appearance are also
  Rust-driven.

Remaining differences: the system status bar is the real Android status bar
rather than the prototype mock `18:32`; Android system font fallback is used
instead of Avenir Next/PingFang; the map is a deterministic Canvas
illustration rather than a map SDK or real road network; and the secondary
bottom tabs are shell placeholders rather than restyled shared task,
conversation, device, or profile pages. The search and automation buttons are
shell entry points without destination pages. Real microphone/model/network,
accounts, device permissions, notifications, lock screen, and real routes are
not connected.

Unverified: physical Android devices, a production-signed APK, real model or
audio recording/playback, real map routing, and Mac host wiring to the shared
theme. The shared theme file is available for Mac reuse, but no Mac page or
host was changed in this task.
