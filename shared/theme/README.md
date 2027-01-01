# Pawko shared shell themes

There are two shell theme files, with separate owners and confirmed palettes:

- `mac.json` is owned by the macOS product shell. The macOS NSH host copies it
  as `mac-theme.json` and `mac/PawkoTheme.swift` mirrors its dark warm-orange
  colors, type, and spacing. It is the theme for the A/B/C macOS entries.
- `pawko-shell.json` is owned by the Android product shell. `android/nsh.json`
  points at it directly. It carries the confirmed warm-paper light palette, the
  dark appearance, and the Android shell metrics (`voice-height` 46px,
  `radius-voice` 16px, `radius-card` 17px, `nav-height` 79px, `text-brand`
  23px, and the `mapAction` color `#147a64`).

The two files are intentionally separate because the confirmed Mac and Android
palettes differ. Do not add a third shared theme or merge these two; shared
page internals keep their own styling. Only shell-level tokens belong here.
