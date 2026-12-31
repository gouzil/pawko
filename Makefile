.DEFAULT_GOAL := native

RUSTUP_CARGO := /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo
RUSTUP_RUSTC := /Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc
NATIVE_TARGET := $(CURDIR)/build/native-core-target
.PHONY: native native-test native-example
native:
	env -u RUSTC_WRAPPER -u RUSTC_WORKSPACE_WRAPPER CARGO_INCREMENTAL=0 RUSTC="$(RUSTUP_RUSTC)" CARGO_TARGET_DIR="$(NATIVE_TARGET)" "$(RUSTUP_CARGO)" build --offline --locked --manifest-path shared/album/Cargo.toml --lib
native-example: native
	cc -I shared/album/include shared/album/examples/render.c -L "$(NATIVE_TARGET)/debug" -lpawko_album -Wl,-rpath,"$(NATIVE_TARGET)/debug" -o build/native-album-example
	build/native-album-example > build/native-album-example.html
	cc -I shared/album/include shared/album/examples/render_fd.c -L "$(NATIVE_TARGET)/debug" -lpawko_album -Wl,-rpath,"$(NATIVE_TARGET)/debug" -o build/native-album-fd-example
native-test:
	env -u RUSTC_WRAPPER -u RUSTC_WORKSPACE_WRAPPER CARGO_INCREMENTAL=0 RUSTC="$(RUSTUP_RUSTC)" CARGO_TARGET_DIR="$(NATIVE_TARGET)" "$(RUSTUP_CARGO)" test --offline --locked --manifest-path shared/album/Cargo.toml

.PHONY: native-mac native-mac-test
native-mac:
	sh tools/build-mac-native.sh
native-mac-test:
	sh tools/test-mac-native.sh

.PHONY: window-test window-field
window-test:
	mkdir -p build/WindowFixtures.app/Contents/MacOS
	cp test/WindowFixtures.plist build/WindowFixtures.app/Contents/Info.plist
	swiftc -swift-version 5 -target "$$(uname -m)-apple-macosx15.2" -DCONTROLLED_WINDOWS -parse-as-library \
	  mac/WindowGrant.swift field/WindowColors.swift test/WindowFixtures.swift -o build/WindowFixtures.app/Contents/MacOS/WindowFixtures
	codesign --force --sign - build/WindowFixtures.app
	build/WindowFixtures.app/Contents/MacOS/WindowFixtures

window-field:
	mkdir -p build/field-windows
	swiftc -swift-version 5 -target "$$(uname -m)-apple-macosx15.2" -parse-as-library -D CONTROLLED_WINDOWS \
	  mac/WindowGrant.swift field/WindowColors.swift field/TestPicker.swift -o build/field-windows/PawkoPicker
	swiftc -swift-version 5 -target "$$(uname -m)-apple-macosx15.2" -parse-as-library \
	  field/TestWindows.swift -o build/field-windows/PawkoWindows
	build/field-windows/PawkoWindows "$$PWD/build/field-windows/PawkoPicker"

build/PawkoSpeech: mac/Speech.swift
	mkdir -p build
	swiftc -swift-version 5 -target "$$(uname -m)-apple-macosx15.2" -O $< -o $@

build/libdesktop_state.a: desktop/state.rs
	mkdir -p build
	rustc --crate-type staticlib -O $< -o $@

build/libpawko_nsh_macos_host.a: mac/nsh-host/lib.rs mac/nsh-host/trust_audit.rs mac/nsh-trust-check/trust.rs mac/nsh-host/Cargo.lock tools/build-nsh-macos.sh shared/album-ui/App.tsx shared/album-ui/nsh.json shared/task-ui/App.tsx shared/task-ui/nsh.json shared/task-ui/intent.rs mac/nsh-host/tasks.rs mac/nsh-host/conversation.rs shared/conversation-ui/App.tsx shared/conversation-ui/nsh.json shared/album/src/lib.rs shared/album/src/services.rs shared/album/src/handoff.rs
	sh tools/build-nsh-macos.sh

build/PawkoMain: mac/Main.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a
	mkdir -p build
	swiftc -swift-version 5 -target "$$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -O mac/Main.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a -o $@ -framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network

build/PawkoCompanion: mac/Companion.swift build/libdesktop_state.a
	mkdir -p build
	swiftc -swift-version 5 -target "$$(uname -m)-apple-macosx15.2" -O $^ -o $@
