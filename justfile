# Preserve Make's exit status 2 when a recipe command fails.
set shell := ["/bin/sh", "-c", "/bin/sh -c \"$1\" || exit 2", "/bin/sh"]

# Make's build/* file targets use hyphenated recipe names because just recipe names cannot contain '/'.
RUSTUP_CARGO := "/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo"
RUSTUP_RUSTC := "/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc"
NATIVE_TARGET := justfile_directory() + "/build/native-core-target"

native:
    env -u RUSTC_WRAPPER -u RUSTC_WORKSPACE_WRAPPER CARGO_INCREMENTAL=0 RUSTC="{{ RUSTUP_RUSTC }}" CARGO_TARGET_DIR="{{ NATIVE_TARGET }}" "{{ RUSTUP_CARGO }}" build --offline --locked --manifest-path shared/album/Cargo.toml --lib

native-example: native
    cc -I shared/album/include shared/album/examples/render.c -L "{{ NATIVE_TARGET }}/debug" -lpawko_album -Wl,-rpath,"{{ NATIVE_TARGET }}/debug" -o build/native-album-example
    build/native-album-example > build/native-album-example.html
    cc -I shared/album/include shared/album/examples/render_fd.c -L "{{ NATIVE_TARGET }}/debug" -lpawko_album -Wl,-rpath,"{{ NATIVE_TARGET }}/debug" -o build/native-album-fd-example

native-test:
    env -u RUSTC_WRAPPER -u RUSTC_WORKSPACE_WRAPPER CARGO_INCREMENTAL=0 RUSTC="{{ RUSTUP_RUSTC }}" CARGO_TARGET_DIR="{{ NATIVE_TARGET }}" "{{ RUSTUP_CARGO }}" test --offline --locked --manifest-path shared/album/Cargo.toml

window-test:
    mkdir -p build/WindowFixtures.app/Contents/MacOS
    cp test/WindowFixtures.plist build/WindowFixtures.app/Contents/Info.plist
    swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -DCONTROLLED_WINDOWS -parse-as-library \
      mac/WindowGrant.swift field/WindowColors.swift test/WindowFixtures.swift -o build/WindowFixtures.app/Contents/MacOS/WindowFixtures
    codesign --force --sign - build/WindowFixtures.app
    build/WindowFixtures.app/Contents/MacOS/WindowFixtures

window-field:
    mkdir -p build/field-windows
    swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -parse-as-library -D CONTROLLED_WINDOWS \
      mac/WindowGrant.swift field/WindowColors.swift field/TestPicker.swift -o build/field-windows/PawkoPicker
    swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -parse-as-library \
      field/TestWindows.swift -o build/field-windows/PawkoWindows
    build/field-windows/PawkoWindows "$PWD/build/field-windows/PawkoPicker"

build-pawko-speech:
    [ -f mac/Speech.swift ] || exit 2; if [ ! -f build/PawkoSpeech ] || [ mac/Speech.swift -nt build/PawkoSpeech ]; then mkdir -p build && swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -O mac/Speech.swift -o build/PawkoSpeech; fi

build-libdesktop-state:
    [ -f desktop/state.rs ] || exit 2; if [ ! -f build/libdesktop_state.a ] || [ desktop/state.rs -nt build/libdesktop_state.a ]; then mkdir -p build && rustc --crate-type staticlib -O desktop/state.rs -o build/libdesktop_state.a; fi

build-libpawko-nsh-macos-host:
    target=build/libpawko_nsh_macos_host.a; \
    rebuild=0; \
    if [ ! -f "$target" ]; then rebuild=1; fi; \
    for source in \
      mac/nsh-host/lib.rs \
      mac/nsh-host/theme.rs \
      mac/nsh-host/trust_audit.rs \
      mac/nsh-trust-check/trust.rs \
      mac/nsh-host/Cargo.lock \
      tools/build-nsh-macos.sh \
      shared/album-ui/App.tsx \
      shared/album-ui/nsh.json \
      shared/theme/mac.json \
      shared/task-ui/App.tsx \
      shared/task-ui/nsh.json \
      shared/task-ui/intent.rs \
      mac/nsh-host/tasks.rs \
      mac/nsh-host/conversation.rs \
      mac/nsh-host/desktop_chat.rs \
      mac/nsh-host/desktop_view.rs \
      mac/nsh-host/desktop_fixture.rs \
      mac/nsh-host/desktop_chat_fixture.rs \
      mac/nsh-host/album_entries_fixture.rs \
      mac/nsh-host/album_control_fixture.rs \
      mac/nsh-host/services_fixture.rs \
      mac/nsh-host/interaction_fixture.rs \
      mac/nsh-host/upgrade_fixture.rs \
      mac/nsh-host/upgrade_bridge.rs \
      mac/nsh-host/host_session.rs \
      shared/services-ui/App.tsx \
      shared/services-ui/nsh.json \
      test/mac-interaction/App.tsx \
      test/mac-interaction/nsh.json \
      shared/conversation-ui/App.tsx \
      shared/conversation-ui/nsh.json \
      shared/album/src/lib.rs \
      shared/album/src/services.rs \
      shared/album/src/handoff.rs \
      shared/album/src/session.rs \
      shared/album/src/task_view.rs \
      shared/album/src/task.rs \
      shared/album/src/scheduler.rs \
      shared/album/src/mock_auth.rs \
      shared/album/src/vault.rs \
      shared/album/src/vault/conversation.rs \
      shared/album/src/vault/task_index.rs \
      shared/album/vendor/policy.rs; do \
      [ -f "$source" ] || exit 2; \
      if [ "$source" -nt "$target" ]; then rebuild=1; fi; \
    done; \
    if [ "$rebuild" = 1 ]; then sh tools/build-nsh-macos.sh; fi

build-pawko-main: build-libdesktop-state build-libpawko-nsh-macos-host
    for source in mac/Main.swift mac/PawkoTheme.swift mac/PawkoShellViews.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a; do [ -f "$source" ] || exit 2; done; if [ ! -f build/PawkoMain ] || [ mac/Main.swift -nt build/PawkoMain ] || [ mac/PawkoTheme.swift -nt build/PawkoMain ] || [ mac/PawkoShellViews.swift -nt build/PawkoMain ] || [ build/libdesktop_state.a -nt build/PawkoMain ] || [ build/libpawko_nsh_macos_host.a -nt build/PawkoMain ]; then mkdir -p build && swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -O mac/Main.swift mac/PawkoTheme.swift mac/PawkoShellViews.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a -o build/PawkoMain -framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network; fi

build-pawko-main-test: build-libdesktop-state build-libpawko-nsh-macos-host
    for source in mac/Main.swift mac/PawkoTheme.swift mac/PawkoShellViews.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a; do [ -f "$source" ] || exit 2; done; if [ ! -f build/PawkoMainTest ] || [ mac/Main.swift -nt build/PawkoMainTest ] || [ mac/PawkoTheme.swift -nt build/PawkoMainTest ] || [ mac/PawkoShellViews.swift -nt build/PawkoMainTest ] || [ build/libdesktop_state.a -nt build/PawkoMainTest ] || [ build/libpawko_nsh_macos_host.a -nt build/PawkoMainTest ]; then mkdir -p build && swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -D PAWKO_TESTING -O mac/Main.swift mac/PawkoTheme.swift mac/PawkoShellViews.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a -o build/PawkoMainTest -framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network; fi

build-pawko-companion-test: build-libdesktop-state build-libpawko-nsh-macos-host
    for source in mac/Main.swift mac/PawkoTheme.swift mac/PawkoShellViews.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a; do [ -f "$source" ] || exit 2; done; if [ ! -f build/PawkoCompanionTest ] || [ mac/Main.swift -nt build/PawkoCompanionTest ] || [ mac/PawkoTheme.swift -nt build/PawkoCompanionTest ] || [ mac/PawkoShellViews.swift -nt build/PawkoCompanionTest ] || [ build/libdesktop_state.a -nt build/PawkoCompanionTest ] || [ build/libpawko_nsh_macos_host.a -nt build/PawkoCompanionTest ]; then mkdir -p build && swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -D PAWKO_TESTING -D PAWKO_COMPANION_ENTRY -O mac/Main.swift mac/PawkoTheme.swift mac/PawkoShellViews.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a -o build/PawkoCompanionTest -framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network; fi

build-pawko-companion: build-libdesktop-state build-libpawko-nsh-macos-host
    for source in mac/Main.swift mac/PawkoTheme.swift mac/PawkoShellViews.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a; do [ -f "$source" ] || exit 2; done; if [ ! -f build/PawkoCompanion ] || [ mac/Main.swift -nt build/PawkoCompanion ] || [ mac/PawkoTheme.swift -nt build/PawkoCompanion ] || [ mac/PawkoShellViews.swift -nt build/PawkoCompanion ] || [ build/libdesktop_state.a -nt build/PawkoCompanion ] || [ build/libpawko_nsh_macos_host.a -nt build/PawkoCompanion ]; then mkdir -p build && swiftc -swift-version 5 -target "$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -D PAWKO_COMPANION_ENTRY -O mac/Main.swift mac/PawkoTheme.swift mac/PawkoShellViews.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a -o build/PawkoCompanion -framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network; fi

mac-shell-test: build-pawko-main-test build-pawko-companion-test
    python3 tools/test-mac-shell.py build/PawkoMainTest
    python3 tools/test-mac-shell.py build/PawkoCompanionTest --companion
    test -n "$NSH_BIN" || { echo 'NSH_BIN is required for shared page tests'; exit 2; }
    "$NSH_BIN" test --offline shared/album-ui
    "$NSH_BIN" test --offline shared/task-ui
    "$NSH_BIN" test --offline shared/conversation-ui

mac-v07-host-test:
    sh tools/test-mac-v07-host.sh

v09-p03-p04-host-test:
    sh tools/test-v09-p03-p04-host.sh

mac-native-session-test:
    sh tools/test-mac-native-session.sh

mac-core-contract-test:
    PAWKO_OFFLINE_CARGO_HOME="${PAWKO_OFFLINE_CARGO_HOME:-$CARGO_HOME}" sh test/mac-core-contract/run.sh

android-shell-test:
    sh tools/android-shell-test.sh

android-shell-build:
    sh tools/android-shell-build.sh

android-shell-screenshot:
    sh tools/android-shell-screenshot.sh
