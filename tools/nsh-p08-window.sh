#!/bin/sh
# Invoked by the dual runner with its private build and both pinned executables.
set -eu
out=$1
phone=$2
mac=$3
real=${PAWKO_REAL_DEVICE:-}
n07=${NSH_N07_PROBE:-0}
n07_build=0
n05=${NSH_N05_PROBE:-0}
case "$n05" in
    0) ;;
    1|durable|album-regression) [ "$4" = window-voice ] && [ -z "$real" ] && [ "$n07" = 0 ] || exit 1 ;;
    *) exit 1 ;;
esac
case "$n07" in
    0) ;;
    1|launcher|launcher-no-history)
        [ "$4" = window-voice ] && [ -z "$real" ] || exit 1
        n07_build=1 ;;
    control-regression) [ "$4" = window-voice ] && [ -z "$real" ] || exit 1 ;;
    *) exit 1 ;;
esac
if [ -n "$real" ] && { [ "$4" = window-map ] || [ "$4" = window-voice ] || [ "$4" = window-catalog ] || [ "$4" = window-writer ] || [ "$4" = window-scope ]; }; then
    echo "$4 is an AVD-only fixture" >&2
    exit 1
fi
if [ -n "$real" ]; then
    [ "$real" = adb-a8012cb-mG27u7 ]
    case "$NSH_SERIAL" in
        "$real"|"$real._adb-tls-connect._tcp") ;;
        *) echo 'real window entry accepts only the pinned Redmi serial' >&2; exit 1;;
    esac
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.model | tr -d '\r')" = 'Redmi K30 5G' ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.device | tr -d '\r')" = picasso ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.build.type | tr -d '\r')" = user ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.build.tags | tr -d '\r')" = release-keys ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.kernel.qemu | tr -d '\r')" != 1 ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.boot.qemu | tr -d '\r')" != 1 ]
    [ "$(git -C build/nsh-mac-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.build.version.sdk | tr -d '\r')" = 35 ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
    export PAWKO_REAL_DEVICE="$real" PAWKO_REAL_SERIAL="$NSH_SERIAL"
else
    [ "$NSH_SERIAL" = emulator-5598 ]
    [ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
    [ "$(git -C build/nsh-mac-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.build.version.sdk | tr -d '\r')" = 35 ]
fi
app=com.example.pawkop08window
if [ "$4" = window-catalog ] || [ "$4" = window-voice ] || [ "$4" = window-map ]; then
    [ "$NSH_SERIAL" = emulator-5598 ]
    [ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
    [ "$(adb -s "$NSH_SERIAL" shell getprop ro.kernel.qemu | tr -d '\r')" = 1 ]
    ps -ww -axo args= | awk '/qemu-system-.* -avd pawko_nsh_test -port 5598 / && / -read-only / && / -no-snapshot / && !/awk / {n++} END {exit n != 1}'
    app=com.example.pawkop01catalog
    if [ "$4" = window-map ]; then app=com.example.pawkom05map; fi
    if [ "$4" = window-voice ]; then app=com.example.pawkop06voice; fi
fi
package_absent() {
    listed_raw=$(adb -s "$NSH_SERIAL" shell pm list packages -u "$app") || return 1
    [ -z "$(printf '%s' "$listed_raw" | tr -d '\r')" ]
}
keyguard_clear() {
    raw=$(adb -s "$NSH_SERIAL" shell 'dumpsys window policy' 2>/dev/null) || return 1
    printf '%s\n' "$raw" | tr -d '\r' | grep -q 'showing=false' || return 1
    printf '%s\n' "$raw" | tr -d '\r' | grep -q 'screenState=SCREEN_STATE_ON' || return 1
    return 0
}
package_absent || { echo 'test package query failed or already installed' >&2; exit 1; }
mkdir -p "$out/src" "$out/runtime/android/release/lib/arm64-v8a" "$out/dex" "$out/outer"
if [ "$4" = window-writer ]; then export P034_WRITER_UI=1; else unset P034_WRITER_UI; fi
if [ "$4" = window-scope ]; then export P08_SCOPE_UI=1; else unset P08_SCOPE_UI; fi
if [ "$4" = window-map ]; then
    cp androidTest/m05/map.rs "$out/src/lib.rs"
    cp androidTest/m05/App.tsx "$out/outer/"
elif [ "$4" = window-voice ]; then
    cp androidTest/p06/entry.rs androidTest/p06/album.rs androidTest/p06/session.rs "$out/src/"
    cp androidTest/p06/voice.rs "$out/src/lib.rs"
    if [ "$n05" = 1 ] || [ "$n05" = durable ]; then
        cp androidTest/p06/n05.rs "$out/src/"
        sed "s/__N05_MODE__/$n05/" androidTest/p06/N05.tsx > "$out/outer/App.tsx"
        python3 -B androidTest/p06/n05_gate.py "$out" "$n05"
        if [ "$n05" = durable ]; then cp androidTest/p06/n05_durable.rs "$out/src/"; fi
    elif [ "$n07_build" = 1 ]; then
        cp androidTest/p06/n07.rs "$out/src/"
        cp androidTest/p06/N07.tsx "$out/outer/App.tsx"
    else
        cp androidTest/p06/App.tsx "$out/outer/"
    fi
elif [ "$4" = window-catalog ]; then
    cp androidTest/p01/catalog.rs "$out/src/lib.rs"
    cp androidTest/p01/App.tsx "$out/outer/"
else
    cp androidTest/p08/window.rs "$out/src/lib.rs"
    cp androidTest/p08/App.tsx "$out/outer/"
fi
printf '{"name":"Pawko Album Test","id":"%s"}\n' "$app" > "$out/outer/nsh.json"
cp build/nsh-mac-source/Cargo.lock "$out/Cargo.lock"
durable_feature='n05-durable = ["n05"]'
if [ "$n05" = durable ]; then durable_feature='n05-durable = ["n05", "dep:rusqlite"]'; fi
cat > "$out/Cargo.toml" <<MANIFEST
[package]
name = "pawko-p08-window"
version = "0.1.0"
edition = "2024"
[lib]
crate-type = ["cdylib"]
[features]
n05 = ["dep:libc", "dep:serde"]
$durable_feature
n07 = []
[dependencies]
nsh = { package = "nsh-platform-android", path = "$PWD/build/nsh-mac-source/crates/nsh-platform-android", default-features = false, features = ["js"] }
nsh-core = { path = "$PWD/build/nsh-mac-source/crates/nsh-core" }
serde_json = "1"
libc = { version = "0.2", optional = true }
serde = { version = "1", features = ["derive"], optional = true }
MANIFEST
if [ "$n05" = durable ]; then
    echo 'rusqlite = { version = "=0.32.1", features = ["bundled"], optional = true }' >> "$out/Cargo.toml"
fi
if [ "$4" = window-catalog ] || [ "$4" = window-voice ]; then
    echo "pawko-album = { path = \"$out/source/shared/album\" }" >> "$out/Cargo.toml"
fi
if [ "$4" = window-voice ] || [ "$4" = window-map ]; then
    echo 'sha2 = "0.10.9"' >> "$out/Cargo.toml"
    if [ "$4" = window-voice ]; then echo 'base64 = "0.22.1"' >> "$out/Cargo.toml"; fi
fi
sdk="$HOME/Library/Android/sdk"
ndk="$sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
jdk=/Library/Java/JavaVirtualMachines/jdk-17.0.5.jdk/Contents/Home
export CARGO_PROFILE_DEV_DEBUG=0
export CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android="--target=aarch64-linux-android30 --sysroot=$ndk/sysroot"
sandbox='(version 1)(allow default)(deny network*)'
cargo() {
  /usr/bin/sandbox-exec -p "$sandbox" "${RUSTC%/*}/cargo" "$@" --offline --manifest-path "$out/Cargo.toml"
}
cargo metadata --format-version 1 --filter-platform aarch64-linux-android > "$out/metadata.json"
cargo tree --locked --target aarch64-linux-android -e normal,build --prefix none > "$out/window.tree"
rg '^(nsh-platform-android|nsh-core|nsh-engine|jni|jni-sys) v' "$out/window.tree" | cut -d' ' -f1-2 | sort -u
if [ "$4" = window-catalog ] || [ "$4" = window-voice ]; then
    rg '^pawko-album ' "$out/window.tree" | cut -d' ' -f1-2 | sort -u
fi
if [ "$4" = window-map ] || [ "$4" = window-catalog ] || [ "$4" = window-voice ]; then
    cargo tree --locked --target aarch64-linux-android --invert jni --depth 2 | cut -d' ' -f1-4
fi
if [ "$n07_build" = 1 ]; then
    mkdir "$out/guest"
    cp androidTest/p06/Limit.tsx "$out/guest/App.tsx"
    printf '%s\n' '{"id":"com.example.pawkon07guest","capabilities":{"host":["pawko.fixture.n07"]}}' > "$out/guest/nsh.json"
    /usr/bin/sandbox-exec -p "$sandbox" build/nsh-official/nsh/bin/nsh build "$out/guest" --offline --out "$out/guest-built"
    cp "$out/guest-built/bundle.js" "$out/src/guest.js"
    echo "N07_GUEST tsx=$(shasum -a 256 "$out/guest/App.tsx" | cut -d' ' -f1) js=$(shasum -a 256 "$out/src/guest.js" | cut -d' ' -f1)"
    cargo build --locked --target aarch64-linux-android --features n07
elif [ "$n05" = 1 ]; then
    cargo tree --locked --target aarch64-linux-android --features n05 --invert libc --depth 1
    cargo build --locked --target aarch64-linux-android --features n05
elif [ "$n05" = durable ]; then
    cargo tree --locked --target aarch64-linux-android --features n05-durable --invert libsqlite3-sys
    cargo build --locked --target aarch64-linux-android --features n05-durable
else
    cargo build --locked --target aarch64-linux-android
fi
"$ndk/bin/llvm-strip" --strip-debug -o "$out/runtime/android/release/lib/arm64-v8a/libnsh.so" "$CARGO_TARGET_DIR/aarch64-linux-android/debug/libpawko_p08_window.so"
if [ -n "$phone" ]; then "$ndk/bin/llvm-strip" --strip-debug -o "$out/libphone.so" "$phone"; fi
hash() { shasum -a 256 "$1" | cut -d' ' -f1; }
if [ "$4" = window-scope ]; then
    echo "P08_SCOPE_INPUT phone=$(hash "$phone") mac=$(hash "$mac")"
elif [ "$4" = window-writer ]; then
    echo "P08_WRITER_INPUT phone=$(hash "$phone") mac=$(hash "$mac")"
fi
. tools/nsh-test-apk.inc.sh
# Account for executable content before the disposable test APK is installed.
python3 -B - "$out" "$4" <<'PYAPK'
import hashlib, sys, zipfile
from pathlib import Path
out = Path(sys.argv[1])
apk = out / "test.apk"
with zipfile.ZipFile(apk) as z:
    expected = {
        "classes.dex": out / "dex/classes.dex",
        "lib/arm64-v8a/libphone.so": out / "libphone.so",
        "lib/arm64-v8a/libnsh.so": out / "runtime/android/release/lib/arm64-v8a/libnsh.so",
    }
    if (out / "shortcuts.zip").exists() or sys.argv[2] == "window-map":
        del expected["lib/arm64-v8a/libphone.so"]
    entries = [n for n in z.namelist() if n.endswith((".dex", ".so", ".jar", ".class"))]
    if sorted(entries) != sorted(expected) or any(z.read(n) != f.read_bytes() for n, f in expected.items()):
        raise SystemExit("unexpected APK executable contents")
    if len(expected) == 2:
        print(("M05" if sys.argv[2]=="window-map" else "P06")+"_AUDIT official_d8_dex_equal=1 rust_host_equal=1 no_other_exec=1")
        sys.exit()
    print("P08_APK_AUDIT official_d8_dex_equal=1 rust_host_equal=1 rust_phone_equal=1 sha256=" + hashlib.sha256(apk.read_bytes()).hexdigest())
PYAPK
echo "P08_APK_SHA256 sha256=$(hash "$out/test.apk") size=$(stat -f %z "$out/test.apk")"
echo "P08_APK_PERMISSIONS $(tr '\n' ' ' < "$out/permissions")"
echo "P08_APK_DEX sha256=$(hash "$out/dex/classes.dex")"
echo "P08_APK_LIBNSH sha256=$(hash "$out/runtime/android/release/lib/arm64-v8a/libnsh.so")"
if [ -n "$phone" ]; then echo "P08_APK_LIBPHONE sha256=$(hash "$out/libphone.so")"; fi
for lib in ${phone:+"$out/libphone.so"} "$out/runtime/android/release/lib/arm64-v8a/libnsh.so"; do
    echo "P08_ELF $(basename "$lib")"
    "$ndk/bin/llvm-readelf" -d "$lib" | rg 'NEEDED'
done
if [ -n "$real" ]; then
    adb -s "$NSH_SERIAL" shell input keyevent 224 >/dev/null 2>&1 || true
    sleep 1
    if ! keyguard_clear; then echo 'P08_WINDOW_FLOW skipped keyguard_showing_before_install'; exit 70; fi
    echo "P08_WINDOW_KEYGUARD $(adb -s "$NSH_SERIAL" shell 'dumpsys window policy | grep -E "showing=|secure=|screenState=" | head -3' | tr -d '\r' | tr '\n' ' ')"
fi
remote=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-p08-ui-XXXXXXXX | tr -d '\r')
printf '%s\n' "$remote" | rg -qx '/data/local/tmp/pawko-p08-ui-[A-Za-z0-9]{8}'
installed=0
cleanup() {
    status=$?
    trap - EXIT
    if [ "$installed" = 1 ]; then
        if ! adb -s "$NSH_SERIAL" uninstall "$app" >/dev/null 2>&1; then
            echo 'test uninstall failed' >&2
            [ "$status" -ne 0 ] || status=1
        fi
        listed_raw=$(adb -s "$NSH_SERIAL" shell pm list packages "$app" 2>/dev/null) || {
            echo 'post-uninstall package query failed' >&2
            [ "$status" -ne 0 ] || status=1
        }
        case "$(printf '%s' "$listed_raw" | tr -d '\r')" in
            '') ;;
            *) echo 'test package remained after uninstall' >&2; [ "$status" -ne 0 ] || status=1 ;;
        esac
    fi
    if ! adb -s "$NSH_SERIAL" shell rm -r "$remote" >/dev/null 2>&1; then
        echo 'UI scratch cleanup failed' >&2
        [ "$status" -ne 0 ] || status=1
    fi
    exit "$status"
}
trap cleanup EXIT
case "$4" in
    window-voice)
        if [ "$n05" = durable ]; then set -- n05-positive n05-lost n05-late; else set -- "$4"; fi ;;
    window-pair) set -- window-reject window-pair ;;
    window-interrupt) set -- window-interrupt ;;
    window-writer) set -- window-writer ;;
    window-receipts|window-receipts-pair) set -- "$4" ;;
    window-refusal) set -- window-local-deny window-reject window-withheld window-close window-positive ;;
    *) set -- "$4" ;;
esac
for scenario in "$@"; do
    case "$scenario" in
        n05-*) export NSH_N05_CASE="${scenario#n05-}"; scenario=window-voice ;;
    esac
    package_absent || { echo 'test package query failed or appeared before install' >&2; exit 1; }
    if [ -n "$real" ]; then
        if ! keyguard_clear; then echo 'P08_WINDOW_FLOW skipped keyguard_showing_before_start'; exit 70; fi
    fi
    adb -s "$NSH_SERIAL" install --no-incremental "$out/test.apk"
    installed=1
    echo "P08_APK_INSTALL $(adb -s "$NSH_SERIAL" shell dumpsys package "$app" | grep -E 'versionName=|versionCode=|minSdk=|targetSdk=|userId=|codePath=' | head -8 | tr -d '\r' | tr '\n' ' ')"
    echo "P08_APK_GRANTS $(adb -s "$NSH_SERIAL" shell dumpsys package "$app" | grep -E 'android.permission|grantedPermissions' | head -8 | tr -d '\r' | tr '\n' ' ')"
    echo "P08_APK_RUNAS $(adb -s "$NSH_SERIAL" shell run-as "$app" id | tr -d '\r' | tr '\n' ' ')"
    [ "$(adb -s "$NSH_SERIAL" shell run-as "$app" id -u | tr -d '\r')" -ge 10000 ]
    if [ "$scenario" = window-map ]; then
        echo "M05 APK permissions=0 API=35 arm64=1"
        python3 -B androidTest/m05/relay.py "$NSH_SERIAL" "$app" "$remote"
    elif [ "$scenario" = window-voice ]; then
        echo "P06 APK permissions=0 API=35 arm64=1"
        if [ "$n05" = 1 ] || [ "$n05" = durable ]; then
            python3 -B androidTest/p06/n05_window.py "$NSH_SERIAL" "$app" "$remote"
        elif [ "$n07" = 1 ]; then
            python3 -B androidTest/p06/n07_window.py "$NSH_SERIAL" "$app" "$remote"
        elif [ "$n07_build" = 1 ]; then
            python3 -B androidTest/p06/n07_launcher.py "$NSH_SERIAL" "$app" "$remote"
        else
            python3 -B androidTest/p06/window.py "$NSH_SERIAL" "$app" "$remote"
        fi
    else
        printf 'P08 APK permissions=0 source=NSH API=35 ABI=arm64-v8a phone=embedded-debug-pie\n'
    fi
    if [ "$scenario" = window-catalog ]; then
        python3 -B androidTest/p01/window.py "$NSH_SERIAL" "$app" "$remote"
    elif [ "$scenario" != window-voice ] && [ "$scenario" != window-map ]; then
        python3 -B androidTest/p08/window.py "$NSH_SERIAL" "$app" "$remote" "$mac" "$scenario"
    fi
    adb -s "$NSH_SERIAL" uninstall "$app" >/dev/null
    installed=0
    listed_raw=$(adb -s "$NSH_SERIAL" shell pm list packages "$app") || { echo 'post-uninstall package query failed' >&2; exit 1; }
    [ -z "$(printf '%s' "$listed_raw" | tr -d '\r')" ] || { echo 'test package remained after uninstall' >&2; exit 1; }
done
