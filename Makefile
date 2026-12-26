SHELL := /bin/sh
JAVA := javac --release 11 -encoding UTF-8
CP := build/classes:build/resources
.PHONY: all core test network model mac android run scoped avd mac-ui clients clients-voice journey window-test
all: mac android

build/resources/travel/12.png: tools/Fixtures.java
	mkdir -p build/tools build/resources
	$(JAVA) -d build/tools $<
	java -Djava.awt.headless=true -cp build/tools pawko.Fixtures build/resources

core: build/resources/travel/12.png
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
	  mac/WindowGrant.swift test/WindowFixtures.swift -o build/WindowFixtures.app/Contents/MacOS/WindowFixtures
	codesign --force --sign - build/WindowFixtures.app
	build/WindowFixtures.app/Contents/MacOS/WindowFixtures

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

run: core
	java -cp $(CP) pawko.Pawko

mac: build/resources/travel/12.png
	sh tools/mac.sh

android: build/resources/travel/12.png
	sh tools/android.sh
