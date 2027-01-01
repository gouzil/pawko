# Android shell element audit

Reference images: figure 1 (`fig1-android-home-and-map-p5.png`) and figure 2
(`fig2-android-floating-paw-p10.png`) are dark prototype captures. The baseline
confirms the Android product default is warm-paper light, and the prototype CSS
defines both light and night tokens. All elements below are shell-owned; this
shell does not embed the shared task/conversation/device/profile pages, and no
shared page internals, personal generator, Mac page, or Chinese speech scene
was changed.

"Asserted" below means an executable check in `android/App.test.tsx` or
`android/native/src/shell.rs`. NSH 0.11.1 `app.viewStyle` exposes only
background color, opacity/effective opacity, corner radii, border widths,
border colors, and box shadow; `app.layout` exposes x/y/width/height/hidden/
clipped; `app.spanStyle` exposes color, font size/weight, line height, letter
spacing, and font family. Padding, gap, margins, Canvas stroke widths, icon
fill/stroke internals, Canvas transforms, and wave child counts cannot be read
through the test API; those are marked "code + visual" (source review and
screenshot comparison) rather than asserted.

| Element | Design reference | Difference / resolution and verification | Ownership |
| --- | --- | --- | --- |
| Idle voice slot | No active voice in the prototype; product has no microphone or host voice source | Product default is `VoicePhase::Idle`: a static 46px bar with 16px corners, 1px `--line` border, slashed microphone and "语音未连接". Height/radius/border/background/icon width/text color asserted; no wave, fold, mute, end, pill, or floating paw. The idle map has no paw or paw controls; idle actions are rejected by Rust. Formal APK has no `RECORD_AUDIO`. | Shell |
| Test-only voice entry | None; not part of the product design | `android/AppTestEntry.tsx` + `android/TestControls.tsx` exist only when `android/native/build.rs` emits `pawko_shell_test` from `PAWKO_SHELL_TEST=1`. The test APK can enter listening/answering for tests and AVD captures; formal `App.tsx` never imports it and its APK records `test_entry=absent`. | Test harness |
| Brand avatar | Fig. 1/2 top-left: 35x35, radius 13, `#ffdda5`; orange cat with ears, inner ears, forehead marks, eyes, nose, cream muzzle, whiskers, blush, blue scarf, left paw, body and tail | `drawBrandFace` in `android/shell-art.ts` reproduces the prototype cat geometry. 35x35, radius 13, `#ffdda5` background, the head/inner-ear/muzzle/mouth path draws, and the fill/stroke palette are asserted via `app.layout`/`app.viewStyle` and a recording Canvas. Blush is the illustration constant `#f0794b` (prototype), not `--brand`; the test asserts `#f0794b` is filled and `#ef6e2d` is not. `--brand` stays in `shared/theme/pawko-shell.json` for future shell reuse with no Android shell consumer; `tools/android-shell-test.sh` allows it as intentionally unused and still asserts its value `#ef6e2d`. Exact cat rendering is visually compared. | Shell |
| Voice bar fold | Fig. 1 left: 38x39 vertical control, 11px `--text2`, upward chevron + "收起" | Geometry and text asserted: 38x39, 11px, `#796e64`. Chevron path is code + visual (Canvas stroke not exposed by `app.viewStyle`). | Shell |
| Voice bar mute | Fig. 1 right: slashed microphone 15 + "静音", height 40, radius 14, phone min-width 37, padding 7, gap 3, 13px `--ink` | `mic-off` uses the prototype mute path. Asserted: height 40, radius 14, width >= 37, 13px, `#302922`, icon presence. Padding 7 and gap 3 are code + visual only because `app.viewStyle` exposes no padding/gap. | Shell |
| Voice bar end | Fig. 1 (dark): height 34, radius 12, min-width 42, 13px/570; dark `#422824` + `#ff8277`. Prototype light CSS uses `--rose #fce6df` + `--red #c14731` | Asserted: height 34, radius 12, width >= 42, 13px, light `#fce6df`/`#c14731`, dark `#422824`/`#ff8277`. Light pale rose is the prototype light token, not a mismatch; the dark capture matches `#422824`/`#ff8277`. Margin/padding are code + visual only. | Shell |
| Folded "正在回答" header pill | Fig. 2 top: height 35, radius 25, 13px/650, 6-bar wave; speaking dark `#213a30` + `#79d6a8` (light `#e8f4e9` + `#207559`) | Asserted: height 35, radius 25, 13px, light `#e8f4e9`/`#207559`, dark `#213a30`/`#79d6a8`. Captured in `screenshots/home-folded-answering-dark.png` and `screenshots/home-folded-answering-light.png` (test-only entry); the dark folded capture contains 24,395 pixels of `#213a30` and 2,885 of `#79d6a8`. `screenshots/home-answering-dark.png` is the **expanded** answering bar, a different state: dark card background `#1d1e1d` with green text and 0 pixels of `#213a30`. Wave has 6 bars, static (no fake animation; awaits real audio). Padding/gap are code + visual only. | Shell |
| Ended voice bar | None; test-only terminal state | In the test-only build, ending voice shows a static 46px/16px "语音已结束" bar with the same `--cardP`/`--line`/`--text2` style as the idle bar, no wave, and no resume/end/fold/mute/pill/paw. Asserted in TSX (bar id/text/size/colors, controls absent) and Rust (resume, end, interrupt, unfold, fold, mute, paw toggle/hide all rejected in Ended). The formal product stays Idle. | Shell (test-only state) |
| Bottom five-item navigation | Fig. 1 bottom: height 79, 1px `--line`; 60-wide/min-51 buttons, radius 15, gap 4, 11px; selected `--orange`/660, icon stroke 2.1 + `--tint` fill; prototype home/tasks/chat/devices/me paths | Asserted: height 79, top border 1px `--line`, button width 60 / height >= 51 / radius 15 / 11px, selected `#c9521b` and unselected `#796e64`, icon layout width 21, and the prototype path constants. Selected 2.1 stroke and `--tint` fill, plus spacing/padding/gap, are code + visual only (Canvas draws and padding/gap are not exposed). | Shell |
| Task row pause | Fig. 1 task rows: two-bar pause at right, 15px `--text2`, 42x51 touch area, no fill | The fabricated task rows (PENDING/ACTIVE/progress/pause) were removed, so the current product shell has no task row or pause button. No shared task page is embedded; a future shared page owns its internal controls. | Shell (removed) |
| Automation icon | Fig. 1 automation row: 37x39, radius 11, `--tint`; orange calendar + lower-right clock circle filled `--cardP` with hands | Asserted: 21px icon width and presence. The 37x39/radius 11 `--tint` wrapper and the calendar/clock/`--cardP` mask geometry are code + visual only (Canvas draw calls are not exposed through `app.viewStyle`). | Shell |
| Map primary action | Fig. 1/2 map panel: full width, height 46, radius 22, green `#147a64`, white 13.5/570 text, up-right arrow; prototype label "开始模拟导航" | Product has no real route data, so the button remains disabled (`opacity 0.45`) and says "开始导航" (no demo label). Asserted: height 46, radius 22, `#147a64`, opacity 0.45. White label/arrow are code + visual. | Shell |
| Floating paw | Fig. 2 map top-right: 11px below the search box; `#26252a` capsule, radius 24, min-height 42, padding 9, gap 5, shadow `0 3px 14px #13181e33`; 19px `#ffbe84` paw with the prototype 4-ellipse/pad path rotated -12°; 22px orange wave (6 bars); 12px label; 42-high side buttons, 13px, `#ffffff36` dividers, end `#ffc3ba`, hide `#e4dfdc`; answering adds "打断" | Asserted: paw `top` is 80 so `paw.y - (search.y + search.height) == 11` (search top 17 / height 52), capsule height >= 42, radius 24, `#26252a`, box shadow `0 3px 14px #13181e33`, paw icon width 19, side-button height 42 and 1px left border `#ffffff36`, text colors `#ffffff`/`#ffc3ba`/`#e4dfdc`, and (via the recording Canvas) 4 paw ellipses, pad path and `#ffbe84`. Padding 9, gap 5, rotation -12°, and the 6-bar wave are code + visual only. The paw is hidden in idle and ended, and only appears for active test/host voice states. | Shell |
| Search field | Fig. 1/2 map top: 52px high, 26px radius, white, `0 3px 11px #14312217`, search icon + "搜索目的地" | The idle-map test asserts the placeholder is shown; its layout (`top` 17, height 52) is read by the paw-gap assertion. Shadow/padding/gap are code + visual. | Shell |
| Search / appearance buttons | Fig. 1/2 top-right: 37x37 circular buttons, 20px search/moon/sun, `--text2` | Asserted: 37x37 and radius 19. Icon size/color are code + visual. | Shell |

Waveforms: the expanded voice bar has 7 bars, the folded pill has 6, and the
floating paw has 6, matching the prototype's expanded bar and the other two
places. The bars are static; there is no fake animation. Driving them from real
audio remains pending a real host voice state/audio source.

## Executable checks

- `android/App.test.tsx` (7 TSX tests) asserts: the formal product idle state
  ("语音未连接", no listening/answering/ended, no fold/mute/end/pill/paw/test
  controls), the idle map with no paw and no route demo copy, the test-only
  entry's listening/folded/muted/answering/ended states, and the absence of
  demo data and prototype controls.
- Geometry/style assertions in `android/App.test.tsx`: voice bar height 46 /
  radius 16 / border 1px `--line`; bottom nav height 79 / top border 1px
  `--line` / button width 60 / height >= 51 / radius 15 / 11px / selected and
  unselected colors / icon width 21; brand text 23px and ink color; card
  radius 17 and card background; brand avatar 35x35 / radius 13 / `#ffdda5`;
  search and appearance buttons 37x37 / radius 19; automation icon width 21;
  voice fold 38x39 / 11px / `--text2`; mute height 40 / radius 14 / width >=
  37 / 13px / `--ink` / icon; end height 34 / radius 12 / width >= 42 / 13px
  and light+dark backgrounds/colors; folded answering pill height 35 / radius
  25 / 13px / light+dark backgrounds/colors; ended static bar 46px / radius
  16 / `#fffefa` / 13px `--text2` / icon width 17; map action height 46 /
  radius 22 / `#147a64` / opacity 0.45; floating paw gap 11 below the search
  box / height >= 42 / radius 24 / `#26252a` / shadow / side-button height 42
  and left border / side-button text colors / paw icon width 19.
- `android/App.test.tsx` calls `drawBrandFace` and `drawPaw` with a recording
  Canvas and a stub `Path2D`, asserting the prototype cat paths/fill/stroke
  colors (including blush `#f0794b`, not `#ef6e2d`), the four paw ellipses,
  the paw pad path, and the prototype icon path constants.
- `android/native/src/shell.rs`: 10 test-mode Rust tests (default snapshot
  idle, idle rejects controls/paw, removed demo actions rejected, ended is
  terminal and rejects resume/end/interrupt/unfold/fold/mute/paw, test-only
  entry drives states) and 6 product-mode tests run without
  `PAWKO_SHELL_TEST`, proving `test.listen`/`test.answer`/`test.idle` are absent
  in formal builds.
- `tools/android-shell-test.sh` asserts the exact required light/dark tokens
  (`#f9f5ef`, `#fffefa`, `#302922`, `#c9521b`, `#ef6e2d`, plus the light/dark
  rose, red, softgreen, and green values), `mapAction #147a64`, that every
  declared token is referenced except the intentionally retained `brand`
  (which must stay unused in the Android shell), that `shell-art.ts` keeps
  `#f0794b`, and that `justfile` keeps both the Mac and Android entry points.

Not asserted (verified by source review and screenshots only): padding, gap,
and margins; Canvas stroke widths and fill/stroke internals of the `Icon`
drawings; Canvas transforms; wave child counts; and the exact cat/calendar
rendering beyond the recorded paths/colors. These cannot be read through NSH
0.11.1's `app.layout` / `app.viewStyle` / `app.spanStyle` test API.
