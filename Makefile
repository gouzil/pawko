# Native migration: legacy Java targets remain in history but must not run.
.DEFAULT_GOAL := native
ifneq ($(strip $(filter-out native native-test native-example,$(MAKECMDGOALS))),)
$(error Legacy build and test targets are disabled during the native migration)
endif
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

SHELL := /bin/sh
JAVA := javac --release 11 -encoding UTF-8
CP := build/classes:build/resources
.PHONY: all core test network model mac android run scoped avd mac-ui clients clients-voice journey window-test window-field echo-test output-test
all: mac android

build/resources/travel/12.png: tools/Fixtures.java
	mkdir -p build/tools build/resources
	$(JAVA) -d build/tools $<
	java -Djava.awt.headless=true -cp build/tools pawko.Fixtures build/resources

core: build/resources/travel/12.png build/PawkoPolicy build/PawkoAlbumGate
	mkdir -p build/classes
	$(JAVA) -d build/classes core/*.java mac/*.java relay/*.java test/*.java

test: core
	java -cp $(CP) pawko.Regression $(CASE)

scoped: core
	java -Djava.awt.headless=true -cp $(CP) pawko.Acceptance

mac-ui: core
	java -cp $(CP) pawko.MacUiTest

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

clients: mac android core
	sh tools/avd-test.sh clients

clients-voice: mac android core
	python3 tools/model.py "$(MODEL_ROOT)" --clients

journey: core
	python3 tools/model.py "$(MODEL_ROOT)" --journey

avd: android core
	sh tools/avd-test.sh

network: core
	sh tools/network-test.sh

model: core
	python3 tools/model.py "$(MODEL_ROOT)" --test

build/PawkoSpeech: mac/Speech.swift
	mkdir -p build
	swiftc -swift-version 5 -target "$$(uname -m)-apple-macosx15.2" -O $< -o $@

build/libdesktop_state.a: desktop/state.rs
	mkdir -p build
	rustc --crate-type staticlib -O $< -o $@

build/PawkoAlbumGate: shared/album/src/lib.rs shared/album/src/services.rs shared/album/src/handoff.rs shared/album/src/bin/pawko-album-gate.rs shared/album/vendor/policy.rs shared/album/Cargo.toml shared/album/Cargo.lock
	CARGO_TARGET_DIR="$(CURDIR)/build/album-core-target" cargo build --offline --locked --release --manifest-path shared/album/Cargo.toml --bin pawko-album-gate
	cp build/album-core-target/release/pawko-album-gate $@

build/PawkoPolicy: desktop/policy.rs desktop/state.rs
	mkdir -p build
	rustc -O desktop/policy.rs -o $@

build/libpawko_nsh_macos_host.a: mac/nsh-host/lib.rs mac/nsh-host/trust_audit.rs mac/nsh-trust-check/trust.rs mac/nsh-host/Cargo.lock tools/build-nsh-macos.sh shared/album-ui/App.tsx shared/album-ui/nsh.json shared/task-ui/App.tsx shared/task-ui/nsh.json shared/task-ui/intent.rs mac/nsh-host/tasks.rs mac/nsh-host/conversation.rs shared/conversation-ui/App.tsx shared/conversation-ui/nsh.json shared/album/src/lib.rs shared/album/src/services.rs shared/album/src/handoff.rs
	sh tools/build-nsh-macos.sh

build/PawkoMain: mac/Main.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a
	mkdir -p build
	swiftc -swift-version 5 -target "$$(uname -m)-apple-macosx15.2" -D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -O mac/Main.swift build/libdesktop_state.a build/libpawko_nsh_macos_host.a -o $@ -framework AppKit -framework Metal -framework QuartzCore -framework CoreText -framework CoreGraphics -framework CoreFoundation -framework CoreVideo -framework IOSurface -framework IOKit -framework Security -framework SystemConfiguration -framework Carbon -framework Network

build/PawkoCompanion: mac/Companion.swift build/libdesktop_state.a
	mkdir -p build
	swiftc -swift-version 5 -target "$$(uname -m)-apple-macosx15.2" -O $^ -o $@

echo-test: core mac
	java -Djava.awt.headless=true -cp build/mac/Pawko.app/Contents/app/Pawko.jar:$(CP) pawko.EchoTest

output-test: core mac
	java -cp build/mac/Pawko.app/Contents/app/Pawko.jar:$(CP) pawko.OutputTest

run: core build/PawkoSpeech build/PawkoCompanion build/PawkoMain
	java -cp $(CP) pawko.Pawko

mac: build/resources/travel/12.png build/PawkoSpeech build/PawkoCompanion build/PawkoMain build/PawkoPolicy build/PawkoAlbumGate
	sh tools/mac.sh

android: build/resources/travel/12.png
	sh tools/android.sh
