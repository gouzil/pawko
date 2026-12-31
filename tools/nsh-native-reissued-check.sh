#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
input=/tmp/pawko-android-split-handoff-e5a64a
probe="$PWD/build/nsh-headless-android.hNf9t8/target/aarch64-linux-android/debug/nsh-personal-probe"
hash() { shasum -a 256 "$1" | cut -d' ' -f1; }
[ "$(hash "$probe")" = 4224f64e2b2e5d430f84d9eab59aeb911263f8090ef7a81a816af3e240d4901d ]
[ "$(hash "$input/root.pub")" = bccb3b5293f840b3482bb855cb595e57dac2aadcfcb73d297dcd1a19cffd6306 ]
[ "$(hash "$input/v1.nshpkg")" = 1afdea3f03a0cc74d57929d00f9c687b2ae09f0cd6fdaa4f9e4ea625c4d1abb3 ]
[ "$(hash "$input/v2.nshpkg")" = 0641842e9c794cdbdf2426fd5733efa22a2c7436b813f0d6279e4d2494166cf2 ]
[ "$(hash "$input/verified-1.js")" = 6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9 ]
[ "$(hash "$input/verified-2.js")" = 4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc ]
d=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-reissued-XXXXXXXX | tr -d '\r')
case "$d" in /data/local/tmp/pawko-reissued-????????) ;; *) exit 1;; esac
cleanup() { adb -s "$NSH_SERIAL" shell rm -r "$d" >/dev/null 2>&1 || true; }
trap cleanup EXIT HUP INT TERM
adb -s "$NSH_SERIAL" push "$probe" "$d/probe" >/dev/null
adb -s "$NSH_SERIAL" push "$input/root.pub" "$d/root.pub" >/dev/null
for build in 1 2; do
  adb -s "$NSH_SERIAL" push "$input/v$build.nshpkg" "$d/v$build.nshpkg" >/dev/null
  adb -s "$NSH_SERIAL" push "$input/verified-$build.js" "$d/v$build.js" >/dev/null
  case "$build" in 1) expected=1afdea3f03a0cc74d57929d00f9c687b2ae09f0cd6fdaa4f9e4ea625c4d1abb3;; 2) expected=0641842e9c794cdbdf2426fd5733efa22a2c7436b813f0d6279e4d2494166cf2;; esac
  for mode in first reopen; do
    status=$(adb -s "$NSH_SERIAL" shell "TMPDIR=$d $d/probe $d/v$build.nshpkg $d/root.pub $d/v$build.js $mode $build $expected normal $d </dev/null >$d/result 2>&1; echo \$?" | tr -d '\r')
    adb -s "$NSH_SERIAL" shell cat "$d/result"
    [ "$status" = 0 ]
  done
done
