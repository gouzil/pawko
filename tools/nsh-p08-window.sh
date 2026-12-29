#!/bin/sh
# Invoked by the dual runner with its private build and both pinned executables.
set -eu
out=$1
phone=$2
mac=$3
[ "$NSH_SERIAL" = emulator-5598 ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(git -C build/nsh-mac-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.build.version.sdk | tr -d '\r')" = 35 ]
app=com.example.pawkop08window
[ -z "$(adb -s "$NSH_SERIAL" shell pm list packages -u "$app" | tr -d '\r')" ]
mkdir -p "$out/src" "$out/runtime/android/release/lib/arm64-v8a" "$out/dex" "$out/outer"
cp androidTest/p08/window.rs "$out/src/lib.rs"
cp androidTest/p08/App.tsx "$out/outer/"
printf '{"name":"Pawko Album Test","id":"%s"}\n' "$app" > "$out/outer/nsh.json"
cp build/nsh-mac-source/Cargo.lock "$out/Cargo.lock"
cat > "$out/Cargo.toml" <<MANIFEST
[package]
name = "pawko-p08-window"
version = "0.1.0"
edition = "2024"
[lib]
crate-type = ["cdylib"]
[dependencies]
nsh = { package = "nsh-platform-android", path = "$PWD/build/nsh-mac-source/crates/nsh-platform-android", default-features = false, features = ["js"] }
nsh-core = { path = "$PWD/build/nsh-mac-source/crates/nsh-core" }
serde_json = "1"
MANIFEST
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
cargo build --locked --target aarch64-linux-android
"$ndk/bin/llvm-strip" --strip-debug -o "$out/runtime/android/release/lib/arm64-v8a/libnsh.so" "$CARGO_TARGET_DIR/aarch64-linux-android/debug/libpawko_p08_window.so"
"$ndk/bin/llvm-strip" --strip-debug -o "$out/libphone.so" "$phone"
hash() { shasum -a 256 "$1" | cut -d' ' -f1; }
. tools/nsh-test-apk.inc.sh
# Account for executable content before the disposable test APK is installed.
python3 -B - "$out" <<'PYAPK'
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
    entries = [n for n in z.namelist() if n.endswith((".dex", ".so", ".jar", ".class"))]
    if sorted(entries) != sorted(expected) or any(z.read(n) != f.read_bytes() for n, f in expected.items()):
        raise SystemExit("unexpected APK executable contents")
    print("P08_APK_AUDIT official_d8_dex_equal=1 rust_host_equal=1 rust_phone_equal=1 sha256=" + hashlib.sha256(apk.read_bytes()).hexdigest())
PYAPK
for lib in "$out/libphone.so" "$out/runtime/android/release/lib/arm64-v8a/libnsh.so"; do
    echo "P08_ELF $(basename "$lib")"
    "$ndk/bin/llvm-readelf" -d "$lib" | rg 'NEEDED'
done
remote=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-p08-ui-XXXXXXXX | tr -d '\r')
printf '%s\n' "$remote" | rg -qx '/data/local/tmp/pawko-p08-ui-[A-Za-z0-9]{8}'
installed=0
cleanup() {
    if [ "$installed" = 1 ]; then
        adb -s "$NSH_SERIAL" uninstall "$app" >/dev/null || echo 'test uninstall failed' >&2
    fi
    adb -s "$NSH_SERIAL" shell rm -r "$remote" || echo 'UI scratch cleanup failed' >&2
}
trap cleanup EXIT
case "$4" in
    window-pair) set -- window-reject window-pair ;;
    window-receipts|window-receipts-pair) set -- "$4" ;;
    window-refusal) set -- window-local-deny window-reject window-withheld window-close window-positive ;;
    *) set -- "$4" ;;
esac
for scenario in "$@"; do
    [ -z "$(adb -s "$NSH_SERIAL" shell pm list packages -u "$app" | tr -d '\r')" ]
    adb -s "$NSH_SERIAL" install --no-incremental "$out/test.apk"
    installed=1
    [ "$(adb -s "$NSH_SERIAL" shell run-as "$app" id -u | tr -d '\r')" -ge 10000 ]
    printf 'P08 APK permissions=0 source=NSH API=35 ABI=arm64-v8a phone=embedded-debug-pie\n'
    python3 -B androidTest/p08/window.py "$NSH_SERIAL" "$app" "$remote" "$mac" "$scenario"
    adb -s "$NSH_SERIAL" uninstall "$app" >/dev/null
    installed=0
done
