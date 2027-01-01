# Android shell element audit

Reference images: figure 1 (`fig1-android-home-and-map-p5.png`) and figure 2
(`fig2-android-floating-paw-p10.png`) are dark prototype captures. The baseline
confirms the Android product default is warm-paper light, and the prototype CSS
defines both light and night tokens. All elements below are shell-owned; this
shell does not embed the shared task/conversation/device/profile pages, and no
shared page internals, personal generator, Mac page, or Chinese speech scene
was changed.

"Asserted" below means an executable check in `android/App.test.tsx` or
`android/native/src/shell.rs`. The tests read `app.layout` (x/y/width/height/
hidden/clipped), `app.viewStyle` (background color, opacity/effective opacity,
corner radii, border widths/colors, box shadow), `app.spanStyle` (color, font
size/weight, line height, letter spacing, font family), and `app.layoutTree`
(view type, testID, frames, and children). Items that remain source-review or
screenshot-only are marked "visual only" and listed at the end; they are not
claimed as asserted.

| Element | Design reference | Difference / resolution and verification | Ownership |
| --- | --- | --- | --- |
| Idle voice slot | No real active voice in the prototype; product has no microphone or host voice source | Product default is `VoicePhase::Idle`: a static 46px bar with 16px corners, 1px `--line` border, slashed microphone and "语音未连接". Height/radius/border/background/icon width/text color asserted; no wave, fold, mute, end, pill, or floating paw. The idle map has no paw or paw controls; idle actions are rejected by Rust. Formal APK has no `RECORD_AUDIO`. The prototype figure shows a simulated active voice state driven by review controls, so the product's default idle state is not a visual difference. | Shell |
| Test-only voice entry | None; not part of the product design | `tools/android-shell-build.sh` selects the TSX entry `android/AppTestEntry.tsx` (with `android/TestControls.tsx`) for test builds (`ANDROID_SHELL_TEST_BUILD=1`); separately, `PAWKO_SHELL_TEST=1` makes `android/native/build.rs` emit the `pawko_shell_test` cfg that enables the Rust test actions (`test.listen`/`test.answer`/`test.idle`). The test APK can enter listening/answering for tests and AVD captures; formal `App.tsx` never imports it and its APK records `test_entry=absent`. | Test harness |
| Brand avatar | Fig. 1/2 top-left: 35x35, radius 13, `#ffdda5`; orange cat with ears, inner ears, forehead marks, eyes, nose, cream muzzle, whiskers, blush, blue scarf, left paw, body and tail | `drawBrandFace` in `android/shell-art.ts` reproduces the prototype cat geometry. 35x35, radius 13, `#ffdda5` background, the head/inner-ear/muzzle/mouth path draws, and the fill/stroke palette are asserted via `app.layout`/`app.viewStyle` and a recording Canvas. Blush is the illustration constant `#f0794b` (prototype), not `--brand`; the test asserts `#f0794b` is filled and `#ef6e2d` is not. `--brand` stays in `shared/theme/pawko-shell.json` for future shell reuse with no Android shell consumer; `tools/android-shell-test.sh` allows it as intentionally unused and still asserts its value `#ef6e2d`. Exact cat rendering is visually compared. | Shell |
| Voice bar fold | Fig. 1 left: 38x39 vertical control, 11px `--text2`, upward chevron + "收起" | Geometry and text asserted: 38x39, 11px, `#796e64`. Chevron glyph is visual only (Canvas strokes are not exposed by the test API). | Shell |
| Voice bar mute | Fig. 1 right: slashed microphone 15 + "静音", height 40, radius 14, phone min-width 37, padding 7, gap 3, 13px `--ink` | `mic-off` uses the prototype mute path. Asserted: height 40, radius 14, width >= 37, 13px, `#302922`, icon presence. Padding 7 and gap 3 are visual only. | Shell |
| Voice bar end | Fig. 1 (dark): height 34, radius 12, min-width 42, 13px/570; dark `#422824` + `#ff8277`. Prototype light CSS uses `--rose #fce6df` + `--red #c14731` | Asserted: height 34, radius 12, width >= 42, 13px, light `#fce6df`/`#c14731`, dark `#422824`/`#ff8277`. Light pale rose is the prototype light token, not a mismatch; the dark capture matches `#422824`/`#ff8277`. Margin/padding are visual only. | Shell |
| Folded "正在回答" header pill | Fig. 2 top: height 35, radius 25, 13px/650, 7-bar wave (prototype `vmark()` uses `wave(7)`); speaking dark `#213a30` + `#79d6a8` (light `#e8f4e9` + `#207559`) | Asserted: height 35, radius 25, 13px, light `#e8f4e9`/`#207559`, dark `#213a30`/`#79d6a8`, and 7 wave bars via `layoutTree`. Captured in `screenshots/home-folded-answering-dark.png` and `screenshots/home-folded-answering-light.png` (test-only entry); the dark folded capture contains 25,343 pixels of `#213a30` and 3,117 of `#79d6a8`. `screenshots/home-answering-dark.png` is the **expanded** answering bar, a different state: dark card background `#1d1e1d` with green text and 0 pixels of `#213a30`. Wave bar heights are 8,15,22,12,18,10,14 vs the prototype's 6,13,19,10,17,23,13: the count matches, the heights are a known difference. Bars are static (no fake animation; awaits real audio). Padding/gap are visual only. | Shell |
| Ended voice bar | None; test-only terminal state | In the test-only build, ending voice shows a static 46px/16px "语音已结束" bar with the same `--cardP`/`--line`/`--text2` style as the idle bar, no wave, and no resume/end/fold/mute/pill/paw. Asserted in TSX (bar id/text/size/colors, controls absent) and Rust (resume, end, interrupt, unfold, fold, mute, paw toggle/hide all rejected in Ended). The formal product stays Idle. | Shell (test-only state) |
| Bottom five-item navigation | Fig. 1 bottom: height 79, 1px `--line`; 60-wide/min-51 buttons, radius 15, gap 4, 11px; selected `--orange`/660, icon stroke 2.1 + `--tint` fill; prototype home/tasks/chat/devices/me paths | Asserted: height 79, top border 1px `--line`, button width 60 / height >= 51 / radius 15 / 11px, selected `#c9521b` and unselected `#796e64`, icon layout width 21, and all five prototype path sets (`home`, `tasksBody`/`tasksClip`/`tasksCheck`, `chat`/`chatDots`, `laptop`/`laptopStand`/`phone`/`phoneDot`, `meBody`). Selected 2.1 stroke and `--tint` fill, plus spacing/padding/gap, are visual only (Canvas draws and padding/gap are not exposed). | Shell |
| Task row pause | Fig. 1 task rows: two-bar pause at right, 15px `--text2`, 42x51 touch area, no fill | The fabricated task rows (PENDING/ACTIVE/progress/pause) were removed, so the current product shell has no task row or pause button. No shared task page is embedded; a future shared page owns its internal controls. | Shell (removed) |
| Automation icon | Fig. 1 automation row: 37x39, radius 11, `--tint`; orange calendar + lower-right clock circle filled `--cardP` with hands | Asserted: 21px icon width and presence; wrapper container 37x39, radius 11, `--tint` (`#ffe9d6` light) background via `automation-icon-box` (`layout`/`viewStyle`). Calendar/clock/`--cardP` mask geometry is visual only (Canvas draw calls are not exposed). | Shell |
| Map primary action | Fig. 1/2 map panel: full width, height 46, radius 22, green `#147a64`, white 13.5/570 text, up-right arrow; prototype label "开始模拟导航" | Product has no real route data, so the button remains disabled (`opacity 0.45`) and says "开始导航" (no demo label). Asserted: height 46, radius 22, `#147a64`, opacity 0.45, white 13.5px label `#ffffff` via `spanStyle`. Up-right arrow glyph is visual only. | Shell |
| Floating paw | Fig. 2 map top-right: 11px below the search box; `#26252a` capsule, radius 24, min-height 42, padding 9, gap 5, shadow `0 3px 14px #13181e33`; 19px `#ffbe84` paw with the prototype 4-ellipse/pad path rotated -12°; 22px orange 7-bar wave; 12px label; 42-high side buttons, 13px, `#ffffff36` dividers, end `#ffc3ba`, hide `#e4dfdc`; answering adds "打断" | Asserted: paw `top` is 80 and the search box is `top` 17 / height 52, so `paw.y - (search.y + search.height) == 11`; capsule height >= 42, radius 24, `#26252a`, box shadow `0 3px 14px #13181e33`, paw icon width 19; 7 wave bars via `layoutTree` (heights 8,15,22,12,18,10,14 vs prototype 6,13,19,10,17,23,13 — known difference); side buttons (mute/end/hide and answering interrupt) height 42 with 1px left border `#ffffff36`, text colors `#ffffff`/`#ffc3ba`/`#e4dfdc`; 4 paw ellipses, pad path and `#ffbe84` via the recording Canvas. Padding 9, gap 5, rotation -12° are visual only. The paw is hidden in idle and ended, and only appears for active test/host voice states. | Shell |
| Search field | Fig. 1/2 map top: 52px high, 26px radius, white, `0 3px 11px #14312217`, search icon + "搜索目的地" | Asserted: `top` 17, height 52, radius 26, shadow `0 3px 11px #14312217` via `boxShadow`, and the placeholder is shown. Padding/gap and search glyph are visual only. | Shell |
| Search / appearance buttons | Fig. 1/2 top-right: 37x37 circular buttons, 20px search/moon/sun, `--text2` | Asserted: 37x37 and radius 19. Icon size/color are visual only. | Shell |

Waveforms: the prototype's `vmark()` uses `wave(7)` for the folded pill
(line 289), voice bar (line 292), notification (line 300), and floating paw
(line 317); the two `wave(6)` uses (lines 322 and 325) are conversation message
labels ("实时转写"/"语音"), not shell controls. The shell renders 7 bars in the
expanded bar, folded pill, and floating paw; all three counts are asserted via
`layoutTree`. Bar heights remain 8,15,22,12,18,10,14 vs the prototype's
6,13,19,10,17,23,13: counts match, heights are a known non-blocking
difference. The bars are static; there is no fake animation, and driving them
from real audio remains pending a real host voice state/audio source.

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
  search and appearance buttons 37x37 / radius 19; automation icon width 21
  and wrapper 37x39 / radius 11 / `--tint`; voice fold 38x39 / 11px /
  `--text2`; mute height 40 / radius 14 / width >= 37 / 13px / `--ink` /
  icon; end height 34 / radius 12 / width >= 42 / 13px and light+dark
  backgrounds/colors; folded answering pill height 35 / radius 25 / 13px /
  light+dark backgrounds/colors; ended static bar 46px / radius 16 / `#fffefa`
  / 13px `--text2` / icon width 17; map action height 46 / radius 22 /
  `#147a64` / opacity 0.45 / white 13.5px label; search box top 17 / height 52
  / radius 26 / shadow `0 3px 11px #14312217`; floating paw absolute top 80
  (11dp below the search box) / height >= 42 / radius 24 / `#26252a` / shadow
  `0 3px 14px #13181e33` / paw icon width 19; voice-bar interrupt height 34 /
  12.5px / light `#c9521b` + dark `#ff9b5f`; paw side buttons (mute/end/hide
  and answering interrupt) height 42 / 1px left border `#ffffff36` /
  text colors.
- `layoutTree` assertions: 7 wave bars in the voice bar, folded pill, and
  floating paw, with bar heights 8,15,22,12,18,10,14 (known difference from
  the prototype heights).
- `app.layout("id:automation-icon-box")` / `app.viewStyle("id:automation-icon-box")`
  assertions: automation row container 37x39, radius 11, `--tint` background.
- `android/App.test.tsx` calls `drawBrandFace` and `drawPaw` with a recording
  Canvas and a stub `Path2D`, asserting the prototype cat paths/fill/stroke
  colors (including blush `#f0794b`, not `#ef6e2d`), the four paw ellipses,
  the paw pad path, and the prototype icon path constants for home, tasks,
  chat, devices, me, and mute.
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

Visual/source-review only (not asserted): padding, gap, and margins (NSH
0.11.1 `viewStyle` has no padding/gap fields); Canvas stroke widths,
fill/stroke internals, and transforms (the test API exposes no Canvas draw
calls; only `drawBrandFace`/`drawPaw` are unit-tested via a recording stub);
the selected nav icon's 2.1 stroke and `--tint` fill; chevron/arrow glyph
geometry; exact cat/calendar rendering beyond the recorded paths/colors; and
wave bar heights differing from the prototype as documented above (their
current values are asserted, the difference is not a blocker).
