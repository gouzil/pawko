# Pawko shell theme

`pawko-shell.json` is the shared NSH theme file for the product shell. It owns the
warm-paper Android palette, the prototype's dark appearance, and the shell metrics:

- `voice-height`: 46px
- `radius-voice`: 16px
- `radius-card`: 17px
- `nav-height`: 79px
- `text-brand`: 23px

The Android shell points `android/nsh.json` at this file. A macOS NSH host can
point its `nsh.json` `theme` at the same file, or read the same tokens when it
needs matching shell metrics. Page internals remain owned by their own shared UI
packages.
