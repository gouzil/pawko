# Official NSH Android window probe

On 2026-12-29 the official NSH 0.11.1 SDK and the official `examples/counter` page were tested on the isolated Android 15 AVD `pawko_nsh_test` (`emulator-5598`, arm64). This is a separate synthetic UI probe, not the signed personal-app page or a Pawko production build. It contains no Pawko Java code and no real data.

* SDK archive SHA-256: `9102f125ad1effbe613f8ba07bb566d066819c179c7f1775907211337ca4e2c8`; the extracted official `classes.jar` SHA-256 is `062a8f5f3a62d3e92074879a1c5a4ff888379e2786a9ba71d1ee61e87b80b1bf`, matching the AAR entry. Official source revision: `9b9260cd8ce04e797729e424c6188f79715bce85`.
* The standalone CLI packaged the official example offline using the official AAR's classes converted by Android build-tools 35 `d8` and its arm64 `libnsh.so`. An isolated one-day test key signed the APK. `apksigner verify --verbose` reported v2 and v3 verified, one signer; the APK SHA-256 was `63fb99006bd5461ed863eb4fc092819988d593867986a1aa0e88006ea4917a2a`. The ephemeral signing key and APK are not retained.
* Before installation `pm list packages` showed no `com.example.pawkonshtestwindow`; installation and launch of `com.longbridge.nsh.AppActivity` succeeded. `dumpsys window windows` reported this package's surface `shown=true`, `mDrawState=HAS_DRAWN`, `isOnScreen=true`, and `isReadyForDisplay()=true`. The same window's accessibility tree exposed the official counter at 0. A system `input tap 645 825` on the +1 control changed its displayed value to 1 and `Recent values: 1`. Coordinates are specific to this emulator's 1080 × 1920 frame.
* This is a shell-side observation of a test Activity, not a trusted in-process, session-bound health observation. It did not call `begin_start` or `finish_start`, so no Healthy receipt is claimed. It proves neither split slider operation, Rust HostChannel integration, signing of NSH personal packages, nor physical-device behavior.

The stock Android `AppActivity` creates `NshView` and loads its packaged bundle; it does not register Pawko host handlers. Official Rust `AppView::new` accepts `SurfaceOptions.host` and exposes `host()`, but obtaining an Activity/UI-thread context, installing the verified per-session view, tying a system-draw observation to that exact session, and serializing revoke with its Rust callbacks are not yet implemented or validated. Do not substitute a page Ready message or the above external shell observation for the missing health receipt. The prior model package expires at 2026-12-29 02:29:55 UTC; no expired package was loaded for this probe. New independently signed material is required for later split testing.

## Reproduce the isolated official example

Run only against the designated isolated emulator, after checking the test package is not already installed. Paths below refer to the existing official SDK and source in this worktree; do not change another installation or use this example as a signed personal-app package.

```sh
TEST_DIR=$(mktemp -d /tmp/pawko-official-window.XXXXXXXX)
SDK="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar"
ANDROID_SDK=/Users/gouzi/Library/Android/sdk
JAVA_SDK=/Library/Java/JavaVirtualMachines/jdk-17.0.5.jdk/Contents/Home
mkdir -p "$TEST_DIR/runtime/android/release/lib/arm64-v8a" "$TEST_DIR/dex"
unzip -p "$SDK" classes.jar > "$TEST_DIR/classes.jar"
unzip -p "$SDK" jni/arm64-v8a/libnsh.so > "$TEST_DIR/runtime/android/release/lib/arm64-v8a/libnsh.so"
JAVA_HOME="$JAVA_SDK" "$ANDROID_SDK/build-tools/35.0.0/d8" --min-api 24 --output "$TEST_DIR/dex" "$TEST_DIR/classes.jar"
cp "$TEST_DIR/dex/classes.dex" "$TEST_DIR/runtime/android/release/classes.dex"
cp -R build/nsh-mac-source/examples/counter "$TEST_DIR/counter"
"$JAVA_SDK/bin/keytool" -genkeypair -keystore "$TEST_DIR/test.keystore" -storepass android -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 1 -dname 'CN=Isolated NSH Test'
env NSH_RUNTIME="$TEST_DIR/runtime" ANDROID_HOME="$ANDROID_SDK" JAVA_HOME="$JAVA_SDK" NSH_KEYSTORE_PASSWORD=android \
  build/nsh-official/nsh/bin/nsh package "$TEST_DIR/counter" --offline --target android --abi arm64-v8a \
  --id com.example.pawkonshtestwindow --name PawkoNshWindowTest --keystore "$TEST_DIR/test.keystore" \
  --key-alias androiddebugkey --out "$TEST_DIR/out"
JAVA_HOME="$JAVA_SDK" "$ANDROID_SDK/build-tools/35.0.0/apksigner" verify --verbose "$TEST_DIR/out/PawkoNshWindowTest.apk"
"$ANDROID_SDK/platform-tools/adb" -s emulator-5598 shell pm list packages com.example.pawkonshtestwindow
```

If that last command returns anything, stop rather than overwrite it. Otherwise install the APK and launch the named Activity, inspect that package's own window with `dumpsys window windows` and its controls with `uiautomator`, then send a system touch only after verifying the +1 control and current focus. Uninstall only the test package just installed and delete only this run's temporary directory and its explicitly named UI dump after retaining evidence. Do not reuse its key, package identity, or contents as production trust.

The executed probe's test APK was uninstalled, its UI dump and its 196 MiB temporary directory were removed. The source SDK, prior evidence, shared caches, AVD and other installations were retained.
