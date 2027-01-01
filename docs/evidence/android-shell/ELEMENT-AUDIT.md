# Android shell element audit

Reference images: figure 1 (`fig1-android-home-and-map-p5.png`) and figure 2
(`fig2-android-floating-paw-p10.png`) are dark prototype captures. The baseline
confirms the Android product default is warm-paper light, and the prototype CSS
defines both light and night tokens. All elements below are shell-owned; this
shell does not embed the shared task/conversation/device/profile pages, and no
shared page internals, personal generator, Mac page, or Chinese speech scene
was changed.

| Element | Design reference | Difference / resolution | Ownership |
| --- | --- | --- | --- |
| Idle voice slot | No active voice in the prototype; product has no microphone or host voice source | Product default is `VoicePhase::Idle`: a static 46px bar with slashed microphone and "语音未连接". It has no wave, fold, mute, or end controls. The idle map has no floating paw or paw controls; idle actions are rejected by Rust. Formal APK has no `RECORD_AUDIO`. | Shell |
| Test-only voice entry | None; not part of the product design | `android/AppTestEntry.tsx` + `android/TestControls.tsx` exist only when `android/native/build.rs` emits `pawko_shell_test` from `PAWKO_SHELL_TEST=1`. The test APK can enter listening/answering for tests and AVD captures; formal `App.tsx` never imports it and its APK records `test_entry=absent`. | Test harness |
| Brand avatar | Fig. 1/2 top-left: 35x35, radius 13, `#ffdda5`; orange cat with ears, inner ears, forehead marks, eyes, nose, cream muzzle, whiskers, blush, blue scarf, left paw, body and tail | Before: simplified triangle-ear cat with only two whisker lines and no scarf/paw/body. Now: `drawBrandFace` in `android/shell-art.ts` reproduces the prototype cat geometry with the prototype colors; blush uses the shared `--brand` token; 35x35/radius 13/background asserted. | Shell |
| Voice bar fold | Fig. 1 left: 38x39 vertical control, 11px `--text2`, upward chevron + “收起” | Geometry/font/color match; chevron now uses the prototype path. Asserted width/height, 11px, `--text2`. | Shell |
| Voice bar mute | Fig. 1 right: slashed microphone 15 + “静音”, height 40, radius 14, phone min-width 37, padding 7, gap 3, 13px `--ink` | Before: plain microphone and min-width 43/padding 6/gap 4. Now: `mic-off` uses the prototype mute path; 37/7/3; asserted height/radius/width/font/color and icon presence. | Shell |
| Voice bar end | Fig. 1 (dark): height 34, radius 12, min-width 42, 13px/570; dark `#422824` + `#ff8277`. Prototype light CSS uses `--rose #fce6df` + `--red #c14731` | Before: 12.5px. Now: 13px. Light pale rose is the prototype light token, not a mismatch; the dark capture matches `#422824`/`#ff8277`. Asserted light and dark styles. | Shell |
| “正在回答” header pill | Fig. 2 top: height 35, radius 25, 13px/650, wave 22; speaking dark `#213a30` + `#79d6a8` (light `#e8f4e9` + `#207559`) | Verified: the old dark capture samples `#213a30`, equal to figure 2's pill pixels and prototype CSS; it is not brighter. The answering state is driven only by the test-only `test.answer` action (or a future real host state); the formal product cannot reach it and shows "语音未连接". | Shell |
| Bottom five-item navigation | Fig. 1 bottom: height 79, 1px `--line`; 60-wide/min-51 buttons, radius 15, gap 4, 11px; selected `--orange`/660, icon stroke 2.1 + `--tint` fill; prototype home/tasks/chat/devices/me paths | Before: simplified icons (pointed home, clipboard lines without check, circle chat, laptop only, simplified me) and no selected fill/2.1 stroke. Now: prototype paths for all five, selected tint fill and 2.1 stroke; asserted size/radius/font/colors and path constants. | Shell |
| Task row pause | Fig. 1 task rows: two-bar pause at right, 15px `--text2`, 42x51 touch area, no fill | The fabricated task rows (PENDING/ACTIVE/progress/pause) were removed, so the current product shell has no task row or pause button. No shared task page is embedded; a future shared page owns its internal controls. | Shell (removed) |
| Automation icon | Fig. 1 automation row: 37x39, radius 11, `--tint`; orange calendar + lower-right clock circle filled `--cardP` with hands | Before: clock circle was filled with `--tint`; calendar geometry was approximate. Now: prototype calendar/clock geometry with `--cardP` clock mask; asserted icon size/presence and theme tokens. | Shell |
| Map primary action | Fig. 1/2 map panel: full width, height 46, radius 22, green `#147a64`, white 13.5/570 text, up-right arrow; prototype label “开始模拟导航” | Product has no real route data, so the button remains disabled (`opacity 0.45`) and says “开始导航” (no demo label). It now uses the shared `mapAction #147a64` token instead of `--brand`; `--brand` remains wired to the avatar blush. Asserted green/opacity/height/radius. | Shell |
| Floating paw | Fig. 2 map top-right: `#26252a` capsule, radius 24, min-height 42, padding 9, gap 5, shadow; 19px `#ffbe84` paw with the prototype 4-ellipse/pad path rotated -12°; 22px orange wave; 12px label; 42-high side buttons, 13px, `#ffffff36` dividers, end `#ffc3ba`, hide `#e4dfdc`; answering adds “打断” | Before: paw path was already exact, but the answering wave was green `#79d6a8`, side padding was 7 and there was no left margin. Now: wave stays orange `#ffac6a` (as in fig. 2), side buttons use padding 9 + margin-left 4, geometry asserted. The paw is hidden in idle and only appears for active test/host voice states. | Shell |
| Search / appearance buttons | Fig. 1/2 top-right: 37x37 circular buttons, 20px search/moon/sun, `--text2` | Unchanged; matches the prototype. | Shell |

## Executable checks

- `android/App.test.tsx` asserts the formal product idle state ("语音未连接",
  no listening/answering, no fold/mute/end/paw/test controls), the idle map
  has no paw, and the test-only entry's listening/folded/muted/answering
  states; it also asserts the avatar box/radius/background, voice-bar
  fold/mute/end geometry and colors (light and dark), bottom navigation
  button geometry/labels, automation icon presence, map action
  color/disabled state, floating paw geometry and side-button colors, and
  the absence of demo data and prototype controls.
- `android/App.test.tsx` calls `drawBrandFace` and `drawPaw` with a recording
  Canvas and a stub `Path2D`, asserting the prototype cat path/fill/stroke
  colors, the four paw ellipses, the paw pad path, and the prototype icon path
  constants.
- `tools/android-shell-test.sh` asserts the exact required light/dark tokens,
  `mapAction`, and that every declared token is referenced by the shell
  sources (no dead declarations). It also runs a product-mode `cargo test`
  without `PAWKO_SHELL_TEST`, proving `test.listen`/`test.answer`/`test.idle`
  are absent in formal builds.
