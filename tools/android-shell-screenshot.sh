#!/bin/sh
set -eu

. "$(dirname -- "$0")/android-shell-common.sh"

resolve_android_sdk

formal_apk=${ANDROID_SHELL_APK:-$ROOT/build/android-shell/apk/Pawko.apk}
test_apk=${ANDROID_SHELL_TEST_APK:-$ROOT/build/android-shell-test/apk/Pawko.apk}
serial=${ANDROID_SERIAL:-${NSH_SERIAL:-}}
out=${ANDROID_SHELL_SCREENSHOTS:-$ROOT/build/android-shell/screens}
formal_package=local.pawko.android
test_package=local.pawko.android.test
[ -f "$formal_apk" ] || fail "APK not found: $formal_apk"
[ -f "$test_apk" ] || fail "Test APK not found: $test_apk (build with ANDROID_SHELL_TEST_BUILD=1 just android-shell-build)"
[ -n "$serial" ] || fail 'Set ANDROID_SERIAL to the isolated emulator'
case "$serial" in
  emulator-*) ;;
  *) fail 'Refusing to use a physical device; set ANDROID_SERIAL to an emulator' ;;
esac

[ "$("$ADB" -s "$serial" shell getprop ro.kernel.qemu | tr -d '\r')" = 1 ] || fail 'Target is not an emulator'
[ "$("$ADB" -s "$serial" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ] || fail 'Target is not the isolated pawko_nsh_test AVD'
ps -ww -axo args= | grep -F -- "-avd pawko_nsh_test -port ${serial#emulator-}" | grep -F -- '-read-only' >/dev/null || fail 'AVD process is not the expected read-only instance'
for package in "$formal_package" "$test_package"; do
  [ -z "$("$ADB" -s "$serial" shell pm list packages -u "$package" | tr -d '\r')" ] || fail "The Pawko package is already installed: $package"
done

mkdir -p "$out"
installed_formal=0
installed_test=0
cleanup() {
  status=$?
  trap - EXIT HUP INT TERM
  if [ "$installed_formal" = 1 ]; then
    "$ADB" -s "$serial" uninstall "$formal_package" >/dev/null 2>&1 || status=1
  fi
  if [ "$installed_test" = 1 ]; then
    "$ADB" -s "$serial" uninstall "$test_package" >/dev/null 2>&1 || status=1
  fi
  "$ADB" -s "$serial" shell rm -f /sdcard/pawko-shell.xml >/dev/null 2>&1 || true
  exit "$status"
}
trap cleanup EXIT HUP INT TERM

ui_dump() {
  "$ADB" -s "$serial" shell uiautomator dump /sdcard/pawko-shell.xml >/dev/null
  "$ADB" -s "$serial" pull /sdcard/pawko-shell.xml "$out/ui.xml" >/dev/null
}

tap_node() {
  field=$1
  value=$2
  ui_dump
  python3 - "$out/ui.xml" "$field" "$value" > "$out/tap.txt" <<'PY'
import re
import sys
import xml.etree.ElementTree as ET

root = ET.parse(sys.argv[1]).getroot()
for node in root.iter("node"):
    if node.get(sys.argv[2]) == sys.argv[3]:
        x1, y1, x2, y2 = map(int, re.findall(r"\d+", node.get("bounds")))
        print((x1 + x2) // 2, (y1 + y2) // 2)
        raise SystemExit(0)
raise SystemExit(1)
PY
  read -r x y < "$out/tap.txt"
  "$ADB" -s "$serial" shell input tap "$x" "$y"
  sleep 1
}

shot() {
  "$ADB" -s "$serial" exec-out screencap -p > "$out/$1"
}

start_app() {
  package=$1
  "$ADB" -s "$serial" shell am start -W -n "$package/com.longbridge.nsh.AppActivity" >/dev/null
  sleep 2
}

restart_app() {
  package=$1
  "$ADB" -s "$serial" shell am force-stop "$package"
  sleep 1
  start_app "$package"
}

prepare_test_voice() {
  label=$1
  restart_app "$test_package"
  tap_node content-desc "$label"
  tap_node content-desc '关闭测试入口'
}

"$ADB" -s "$serial" install "$formal_apk" >/dev/null
installed_formal=1
start_app "$formal_package"

shot home-idle-light.png
tap_node content-desc '切换到深色外观'
shot home-idle-dark.png
tap_node content-desc '切换到浅色外观'
tap_node content-desc '任务'
shot tasks-empty-light.png
tap_node content-desc '打开地图'
shot map-idle-light.png

"$ADB" -s "$serial" uninstall "$formal_package" >/dev/null
installed_formal=0

"$ADB" -s "$serial" install "$test_apk" >/dev/null
installed_test=1

prepare_test_voice '测试：进入监听'
shot home-listening-light.png
tap_node content-desc '收起语音控制'
shot home-folded-light.png
tap_node content-desc '任务'
tap_node content-desc '打开地图'
shot map-folded-listening-light.png
tap_node content-desc '展开或收起语音控制'
shot map-paw-expanded-light.png
tap_node content-desc '静音'
shot map-muted-light.png

prepare_test_voice '测试：进入监听'
tap_node content-desc '任务'
tap_node content-desc '打开地图'
shot map-listening-light.png

prepare_test_voice '测试：进入回答'
tap_node content-desc '任务'
tap_node content-desc '打开地图'
shot map-answering-light.png

prepare_test_voice '测试：进入回答'
tap_node content-desc '收起语音控制'
shot home-folded-answering-light.png
tap_node content-desc '切换到深色外观'
shot home-folded-answering-dark.png

prepare_test_voice '测试：进入回答'
tap_node content-desc '切换到深色外观'
shot home-answering-dark.png
tap_node content-desc '任务'
tap_node content-desc '打开地图'
shot map-answering-dark.png
tap_node content-desc '静音'
shot map-muted-dark.png

printf 'SCREENSHOTS=%s\n' "$out"
