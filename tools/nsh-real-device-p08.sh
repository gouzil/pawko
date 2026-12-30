#!/bin/sh
set -eu
# Isolated physical-device acceptance entry for the pinned Redmi K30 5G.
# Never touches local.pawko.travel, system permissions, network settings or the original broadcast.
# Java is used only by the official NSH Android packaging/signing tools, as in the AVD entries.
mode=${1:-audit}
case "$mode" in
    audit|native-index|relay|handoff|restart|interrupt|link-drop|appview|blockers|window|window-refusal|window-pair|window-interrupt|signed-appview-offline|signed-appview-equal|signed-appview-equal-fresh|signed-appview-upgrade|signed-appview-upgrade-revoke) ;;
    *) echo 'expected audit, native-index, relay, handoff, restart, interrupt, link-drop, appview, blockers, window, window-refusal, window-pair, window-interrupt, signed-appview-offline, signed-appview-equal, signed-appview-equal-fresh, signed-appview-upgrade or signed-appview-upgrade-revoke' >&2; exit 1;;
esac
[ "$#" -le 1 ]

pin=adb-a8012cb-mG27u7
want=${NSH_SERIAL:-$pin}
case "$want" in
    emulator-*) echo 'real device entry refuses an emulator serial' >&2; exit 1;;
    "$pin"|"$pin._adb-tls-connect._tcp") ;;
    *) echo "real device entry accepts only pinned serial $pin" >&2; exit 1;;
esac
case "$mode" in audit|blockers) read_only=1;; *) read_only=0;; esac
allowed_serial() {
    case "$1" in
        "$pin"|"$pin._adb-tls-connect._tcp") return 0;;
        *) return 1;;
    esac
}
resolve_serial() {
    serial=$(adb devices 2>/dev/null | awk -v want="$want" -v pin="$pin" '
        NR > 1 && $2 == "device" {
            if ($1 == want || (want == pin && ($1 == pin || $1 == pin "._adb-tls-connect._tcp"))) print $1
        }')
}
other_devices() {
    adb devices 2>/dev/null | awk -v want="$want" -v pin="$pin" '
        NR > 1 && NF >= 2 && $1 !~ /^\*/ {
            if (!($1 == want || (want == pin && ($1 == pin || $1 == pin "._adb-tls-connect._tcp")))) print $1
        }'
}
safe_reconnect_offline() {
    [ -z "$(other_devices)" ] || { echo 'refusing global adb reconnect while other devices are attached' >&2; return 1; }
    adb reconnect offline >/dev/null 2>&1 || true
}
serial=
tries=0
while :; do
    resolve_serial
    count=$(printf '%s\n' "$serial" | sed '/^$/d' | wc -l | tr -d ' ')
    if [ "$count" = 1 ] && allowed_serial "$serial" && adb -s "$serial" shell true >/dev/null 2>&1; then
        break
    fi
    if [ "$read_only" = 1 ]; then
        echo "pinned physical device $want is not uniquely online (read-only mode does not wake or reconnect)" >&2
        exit 1
    fi
    tries=$((tries + 1))
    [ "$tries" -le 15 ] || { echo "pinned physical device $want is not online" >&2; exit 1; }
    safe_reconnect_offline || exit 1
    sleep 2
done
case "$serial" in emulator-*) echo 'refusing emulator serial' >&2; exit 1;; esac
allowed_serial "$serial" || { echo "unexpected serial $serial" >&2; exit 1; }
[ "$(adb -s "$serial" get-state 2>/dev/null)" = device ] || { echo 'device not in device state' >&2; exit 1; }
prop() {
    if [ "$read_only" = 1 ]; then
        p=$(adb -s "$serial" shell getprop "$1" 2>/dev/null) || return 1
        printf '%s' "$(printf '%s' "$p" | tr -d '\r')"
        return 0
    fi
    n=0
    while :; do
        if p=$(adb -s "$serial" shell getprop "$1" 2>/dev/null); then
            printf '%s' "$(printf '%s' "$p" | tr -d '\r')"
            return 0
        fi
        n=$((n + 1))
        [ "$n" -le 4 ] || return 1
        safe_reconnect_offline || return 1
        sleep 2
    done
}
[ "$(prop ro.kernel.qemu)" != 1 ] || { echo 'refusing QEMU device' >&2; exit 1; }
[ "$(prop ro.boot.qemu)" != 1 ] || { echo 'refusing QEMU device' >&2; exit 1; }
[ "$(prop ro.hardware)" = qcom ] || { echo "unexpected hardware $(prop ro.hardware)" >&2; exit 1; }
check_prop() {
    actual=$(prop "$1" || true)
    [ "$actual" = "$2" ] || { echo "unexpected $1=$actual (want $2)" >&2; exit 1; }
}
check_prop ro.product.model 'Redmi K30 5G'
check_prop ro.product.device picasso
check_prop ro.build.version.sdk 35
check_prop ro.product.cpu.abi arm64-v8a
check_prop ro.pixelage.version 'ProjectPixelage-v2.6-picasso-15.0-UNOFFICIAL-20250413-0946'
check_prop ro.build.type user
check_prop ro.build.tags release-keys
printf 'REAL_DEVICE_PIN serial=%s model=Redmi_K30_5G device=picasso api=35 abi=arm64-v8a rom=%s build_type=user tags=release-keys\n' \
    "$serial" "$(prop ro.pixelage.version)"

out= remote= device_dir= app= app_installed=0 keepalive=
cleanup() {
    if [ -n "$keepalive" ]; then kill "$keepalive" 2>/dev/null || true; fi
    if [ "$app_installed" = 1 ] && [ -n "$app" ]; then
        adb -s "$serial" uninstall "$app" >/dev/null 2>&1 || echo 'test uninstall failed' >&2
    fi
    if [ -n "$device_dir" ]; then
        case "$device_dir" in
            /data/local/tmp/pawko-p08-android-????????) adb -s "$serial" shell rm -r "$device_dir" >/dev/null 2>&1 || echo 'device dir cleanup failed' >&2;;
            *) echo 'refusing cleanup of unexpected device directory' >&2;;
        esac
    fi
    if [ -n "$remote" ]; then
        case "$remote" in
            /data/local/tmp/pawko-index-????????|/data/local/tmp/pawko-split-window-????????) adb -s "$serial" shell rm -r "$remote" >/dev/null 2>&1 || echo 'remote cleanup failed' >&2;;
            *) echo 'refusing cleanup of unexpected remote directory' >&2;;
        esac
    fi
    if [ -n "$out" ]; then
        case "$out" in
            "$PWD"/build/real-device-p08.??????) rm -rf -- "$out";;
            *) echo 'refusing cleanup of unexpected temporary directory' >&2;;
        esac
    fi
}
trap cleanup EXIT HUP INT TERM
if [ "$read_only" = 0 ]; then
    # The handset drops wireless ADB while its display is off. Wake the display only; never unlock or change settings.
    adb -s "$serial" shell input keyevent 224 >/dev/null 2>&1 || true
    (while :; do adb -s "$serial" shell input keyevent 224 >/dev/null 2>&1 || true; sleep 4; done) &
    keepalive=$!
fi

if [ "$mode" = audit ]; then
    echo "REAL_AUDIT_SERIAL $(adb devices -l | grep -F "$serial")"
    echo "REAL_AUDIT_BUILD model=$(prop ro.product.model) manufacturer=$(prop ro.product.manufacturer) device=$(prop ro.product.device) android=$(prop ro.build.version.release) sdk=$(prop ro.build.version.sdk) abi=$(prop ro.product.cpu.abi) abilist=$(prop ro.product.cpu.abilist)"
    echo "REAL_AUDIT_ROM display=$(prop ro.build.display.id) rom=$(prop ro.pixelage.version) fingerprint=$(prop ro.build.fingerprint) type=$(prop ro.build.type) tags=$(prop ro.build.tags) debuggable=$(prop ro.debuggable) secure=$(prop ro.secure) vb=$(prop ro.boot.verifiedbootstate) locked=$(prop ro.boot.flash.locked)"
    echo "REAL_AUDIT_DISPLAY $(adb -s "$serial" shell 'wm size | tr "\n" " "; wm density | tr "\n" " "' | tr -d '\r')"
    echo "REAL_AUDIT_POWER $(adb -s "$serial" shell 'dumpsys power | grep mWakefulness=; dumpsys battery | grep -E "level:|status:|AC powered:|USB powered:|temperature:" | tr "\n" " "' | tr -d '\r' | tr '\n' ' ')"
    echo "REAL_AUDIT_KEYGUARD $(adb -s "$serial" shell 'dumpsys window policy | grep -E "showing=|secure=|screenState=|interactiveState=" | head -4 | tr "\n" " "; locksettings get-disabled' | tr -d '\r' | tr '\n' ' ')"
    echo "REAL_AUDIT_TRUST $(adb -s "$serial" shell 'dumpsys trust 2>/dev/null | grep -o "deviceLocked=[0-9]*" | head -1' | tr -d '\r' | tr '\n' ' ')"
    echo "REAL_AUDIT_STORAGE $(adb -s "$serial" shell 'df -h /data/local/tmp | tail -1; free -m | head -2 | tr "\n" " "' | tr -d '\r' | tr '\n' ' ')"
    echo "REAL_AUDIT_USERS $(adb -s "$serial" shell 'am get-current-user; pm list users' | tr -d '\r' | tr '\n' ' ')"
    echo "REAL_AUDIT_PAWKO $(adb -s "$serial" shell 'pm list packages local.pawko.travel; dumpsys package local.pawko.travel | grep -E "versionName=|versionCode=|minSdk=|targetSdk=|firstInstallTime=|lastUpdateTime=" | head -6 | tr "\n" " "; echo -n "pid="; pidof local.pawko.travel || true' | tr -d '\r' | tr '\n' ' ')"
    echo "REAL_AUDIT_PAWKO_GRANTS $(adb -s "$serial" shell 'dumpsys package local.pawko.travel | grep -E "android.permission" | head -8' | tr -d '\r' | tr '\n' ' ')"
    for app in com.example.pawkorealoffline com.example.pawkop08window com.example.pawkosplitrustoffline com.example.pawkosplitrustequal com.example.pawkosplitrustequalfresh com.example.pawkosplitrustinflight com.example.pawkosplitrustprobe3; do
        echo "REAL_AUDIT_TEST_PACKAGE $app=$(adb -s "$serial" shell pm list packages -u "$app" | tr -d '\r')"
    done
    echo "REAL_AUDIT_QEMU kernel_qemu=$(prop ro.kernel.qemu) boot_qemu=$(prop ro.boot.qemu) hardware=$(prop ro.hardware)"
    echo "REAL_AUDIT_PROCESSES $(adb -s "$serial" shell 'ps -A -o USER,PID,NAME | grep -i pawko || true' | tr -d '\r' | tr '\n' ' ')"
    set +e
    emu=$(adb -s "$serial" emu avd name 2>&1); emu_code=$?
    set -e
    echo "REAL_AUDIT_EMU_CMD exit=$emu_code output=$(printf '%s' "$emu" | tr '\n' ' ')"
    exit 0
fi

if [ "$mode" = blockers ]; then
    echo "REAL_BLOCKER display $(adb -s "$serial" shell 'wm size' | tr -d '\r') harness_expected=1080x1920"
    echo "REAL_BLOCKER keyguard $(adb -s "$serial" shell 'dumpsys window policy | grep -E "showing=|secure=" | head -2' | tr -d '\r' | tr '\n' ' ')"
    for m in native-index window window-refusal handoff window-pair; do
        set +e
        diag=$(NSH_SERIAL="$serial" sh tools/nsh-native-p08-dual.sh "$m" 2>&1); code=$?
        set -e
        printf 'REAL_BLOCKER dual mode=%s exit=%s output=%s\n' "$m" "$code" "$(printf '%s' "$diag" | tr '\n' ' ' | cut -c1-140)"
    done
    set +e
    diag=$(env -u PAWKO_REAL_DEVICE -u NSH_CROSS_TEST NSH_SERIAL="$serial" sh tools/nsh-android-signed-appview-test.sh 2>&1); code=$?
    set -e
    printf 'REAL_BLOCKER appview-script exit=%s output=%s\n' "$code" "$(printf '%s' "$diag" | tr '\n' ' ' | cut -c1-140)"
    set +e
    diag=$(python3 -B androidTest/p08/transport.py "$serial" /data/local/tmp/pawko-p08-android-AAAAAAAA 2>&1); code=$?
    set -e
    printf 'REAL_BLOCKER transport exit=%s output=%s\n' "$code" "$(printf '%s' "$diag" | tr '\n' ' ' | tail -c 180)"
    rg -n 'NSH_SERIAL.*emulator-5598|pawko_nsh_test|serial != "emulator-5598"|\(1080, 1920\)|<= 1920|emu", "avd' \
        tools/nsh-native-p08-dual.sh tools/nsh-p08-window.sh tools/nsh-android-signed-appview-test.sh \
        androidTest/p08/transport.py androidTest/p08/window.py \
        androidTest/nsh-rust-appview/window_driver.py androidTest/nsh-rust-appview/drive_offline.py \
        | sed 's/^/REAL_BLOCKER_GUARD /'
    exit 0
fi

if [ "${mode#signed-appview-}" != "$mode" ]; then
    export PAWKO_REAL_DEVICE=adb-a8012cb-mG27u7 PAWKO_REAL_SERIAL="$serial" NSH_SERIAL="$serial"
    case "$mode" in
        signed-appview-offline) export NSH_HEALTH=observe NSH_CROSS_TEST=offline ;;
        signed-appview-equal) export NSH_HEALTH=observe NSH_CROSS_TEST=equal ;;
        signed-appview-equal-fresh) export NSH_HEALTH=observe NSH_CROSS_TEST=equal-fresh ;;
        signed-appview-upgrade) export NSH_HEALTH=observe NSH_CROSS_TEST=upgrade ;;
        signed-appview-upgrade-revoke) export NSH_HEALTH=observe NSH_CROSS_TEST=upgrade-revoke ;;
    esac
    set +e
    sh tools/nsh-android-signed-appview-test.sh
    signed_status=$?
    set -e
    exit "$signed_status"
fi

out=$(mktemp -d "$PWD/build/real-device-p08.XXXXXX")
case "$out" in "$PWD"/build/real-device-p08.??????) ;; *) echo 'unexpected temporary directory' >&2; exit 1;; esac
mkdir -p "$out/source" "$out/tmp"

keyguard_clear() {
    raw=$(adb -s "$serial" shell 'dumpsys window policy' 2>/dev/null) || return 1
    printf '%s\n' "$raw" | tr -d '\r' | grep -q 'showing=false' || return 1
    printf '%s\n' "$raw" | tr -d '\r' | grep -q 'screenState=SCREEN_STATE_ON' || return 1
    return 0
}

ndk="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
sdk="$HOME/Library/Android/sdk"
jdk=/Library/Java/JavaVirtualMachines/jdk-17.0.5.jdk/Contents/Home
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang"
[ "$(uname -m)" = arm64 ]
profile='(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
sandbox='(version 1)(allow default)(deny network*)'
hash() { shasum -a 256 "$1" | cut -d' ' -f1; }
process_line() {
    adb -s "$serial" shell id | tr -d '\r' | sed 's/^/REAL_PROCESS /'
}

if [ "$mode" = native-index ]; then
    shared=fbd0e943defa216902f3ce5cce528ebc4b3806b8
    printf 'P08_ISOLATED_CORE %s\n' "$shared"
    git archive "$shared" shared/album | tar -x -C "$out/source"
    remote=$(adb -s "$serial" shell mktemp -d /data/local/tmp/pawko-index-XXXXXXXX | tr -d '\r')
    printf '%s\n' "$remote" | rg -qx '/data/local/tmp/pawko-index-[A-Za-z0-9]{8}'
    process_line
    native() {
        /usr/bin/sandbox-exec -p "$profile" "$rust/cargo" "$@" --offline --locked --manifest-path "$manifest" --target aarch64-linux-android
    }
    run_exact() {
        crate=$1
        manifest=$2
        shift 2
        flags=
        if [ "$crate" = pawko_personal_shared ]; then flags=--features=rusqlite/bundled; fi
        native tree $flags --prefix none -e normal,build,dev > "$out/tree"
        if rg -i '^(jni|jni-sys|jvm-sys) v' "$out/tree"; then exit 1; fi
        native test $flags --lib --no-run
        probe=
        for f in "$out"/target/aarch64-linux-android/debug/deps/"$crate"-*; do
            if [ -f "$f" ] && [ -x "$f" ]; then [ -z "$probe" ]; probe=$f; fi
        done
        [ -n "$probe" ]
        file "$probe" | rg -q 'ELF 64-bit.*ARM aarch64'
        echo "REAL_INDEX crate=$crate android=arm64 device=Redmi_K30_5G offline=1 jni_tree=absent elf_sha256=$(hash "$probe")"
        "$ndk/bin/llvm-readelf" -d "$probe" | rg 'NEEDED'
        adb -s "$serial" push "$probe" "$remote/probe" >/dev/null
        [ "$(hash "$probe")" = "$(adb -s "$serial" shell -T sha256sum "$remote/probe" | cut -d' ' -f1)" ]
        adb -s "$serial" shell "TMPDIR=$remote $remote/probe --exact --test-threads=1 $*" > "$out/result"
        cat "$out/result"
        rg -Fq "test result: ok. $# passed; 0 failed" "$out/result"
    }
    set -- services::tests::inventory_does_not_treat_choice_or_remote_as_running \
        tests::write_is_rechecked_after_revocation_or_state_change \
        task::tests::recovery_never_delivers_receipt_after_revocation \
        task::tests::recovery_uses_current_result_grant_without_reissuing_write \
        vault::tests::synthetic_authority_gates_encrypted_write_and_recovery \
        vault::tests::dialogue_agents_handoff_while_interview_text_continues \
        vault::tests::native_process_exit_after_album_write \
        interaction::tests::switch_waits_for_both_stops_fences_old_and_never_replays \
        interaction::tests::revoke_and_stop_cancel_pending_without_authority \
        interaction::tests::immediate_switch_validates_version_and_stop_cancels_pending \
        interaction::tests::external_revocation_and_regrant_cannot_resurrect_pending_switch \
        interaction::tests::uncertain_commit_blocks_further_work_but_stop_remains_available \
        interaction::tests::durable_claims_survive_restart_and_another_process
    run_exact pawko_album "$out/source/shared/album/Cargo.toml" "$@"
    personal=6c9e73ce710decaf9355f5781c3033a01e7c0af2
    echo "PERSONAL $personal"
    git archive "$personal" personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$out/source"
    export CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar"
    run_exact pawko_personal_trust "$out/source/personal/trust/Cargo.toml" \
        tests::rejects_expired_certificate_even_when_official_signature_verifies \
        tests::verifies_and_preserves_monotonic_floor_and_revocation
    run_exact pawko_personal_shared "$out/source/personal/shared/Cargo.toml" \
        page::tests::host_adapter_persists_inputs_and_rejects_revoked_writes
    echo "REAL_DEVICE_INDEX_OK"
    exit 0
fi

fixture() {
    /usr/bin/sandbox-exec -p "$profile" "$rust/cargo" build --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --features experimental-p08-fixture --example p08-isolated "$@"
}
prepare_phone() {
    device_dir=$(adb -s "$serial" shell mktemp -d /data/local/tmp/pawko-p08-android-XXXXXXXX | tr -d '\r')
    printf '%s\n' "$device_dir" | rg -qx '/data/local/tmp/pawko-p08-android-[A-Za-z0-9]{8}'
    adb -s "$serial" shell -T "test \$(stat -c %a $device_dir) = 700"
    adb -s "$serial" shell input keyevent 224 >/dev/null 2>&1 || true
    adb -s "$serial" push "$phone" "$device_dir/phone" >/dev/null
    adb -s "$serial" shell -T "chmod 700 $device_dir/phone"
    [ "$(hash "$phone")" = "$(adb -s "$serial" shell -T sha256sum "$device_dir/phone" | cut -d' ' -f1)" ]
    process_line
    echo "REAL_ELF phone_sha256=$(hash "$phone") mac_sha256=$(hash "$mac")"
    export PAWKO_REAL_DEVICE=adb-a8012cb-mG27u7 PAWKO_REAL_SERIAL="$serial"
}

if [ "$mode" = relay ] || [ "$mode" = handoff ] || [ "$mode" = link-drop ]; then
    shared=fbd0e943defa216902f3ce5cce528ebc4b3806b8
    printf 'P08_ISOLATED_CORE %s\n' "$shared"
    git archive "$shared" shared/album | tar -x -C "$out/source"
    fixture --target aarch64-linux-android
    phone="$out/target/aarch64-linux-android/debug/examples/p08-isolated"
    fixture --target aarch64-apple-darwin
    mac="$out/target/aarch64-apple-darwin/debug/examples/p08-isolated"
    file "$phone" | rg -q 'ELF 64-bit.*ARM aarch64'
    file "$mac" | rg -q 'Mach-O 64-bit executable arm64'
    export P08_PINNED_SOURCE="$out/source/shared/album/src/vault/p08/isolated.rs"
    prepare_phone
    if [ "$mode" = relay ]; then
        python3 -B androidTest/p08/relay.py "$serial" "$device_dir" "$mac" all
    elif [ "$mode" = link-drop ]; then
        python3 -B androidTest/p08/link_drop.py "$serial" "$device_dir" "$mac"
    else
        relay="$out/source/shared/album/tests/p034_relay.py"
        [ "$(git hash-object "$relay")" = 4409e83ac33e208bfa9ead1ed31400d0d41da045 ]
        python3 -B androidTest/p08/handoff.py "$serial" "$device_dir" "$mac" "$relay"
    fi
    echo "REAL_DEVICE_${mode}_OK"
    exit 0
fi

if [ "$mode" = restart ] || [ "$mode" = interrupt ]; then
    if [ "$mode" = restart ]; then
        shared=4c6034be26e9a8b1bc9b9a70796ba482b18888db
        git merge-base --is-ancestor 3ec6d69a65dd2356eeaa8e6939f35682ad74e93c "$shared"
        printf 'P034_RESTART_CORE %s\n' "$shared"
    else
        shared=a6c9470afeb55ac5b2cec57d056426798151fc2f
        git merge-base --is-ancestor 97cfe2a2947c93a910767a957eb8ef4e48e6aef1 "$shared"
        printf 'P034_INTERRUPT_CORE %s\n' "$shared"
    fi
    git archive "$shared" shared/album | tar -x -C "$out/source"
    fixture --target aarch64-linux-android
    phone="$out/target/aarch64-linux-android/debug/examples/p08-isolated"
    fixture --target aarch64-apple-darwin
    mac="$out/target/aarch64-apple-darwin/debug/examples/p08-isolated"
    file "$phone" | rg -q 'ELF 64-bit.*ARM aarch64'
    file "$mac" | rg -q 'Mach-O 64-bit executable arm64'
    export P08_PINNED_SOURCE="$out/source/shared/album/src/vault/p08/isolated.rs"
    scenario="$out/source/shared/album/tests/p034_restart.py"
    [ "$(git hash-object "$scenario")" = "$(git rev-parse "$shared:shared/album/tests/p034_restart.py")" ]
    prepare_phone
    if [ "$mode" = restart ]; then
        python3 -B androidTest/p08/restart.py "$serial" "$device_dir" "$mac" "$scenario"
    else
        for point in --agent-rebind --agent-staged --interrupt; do
            python3 -B androidTest/p08/restart.py "$serial" "$device_dir" "$mac" "$scenario" "$point"
        done
    fi
    echo "REAL_DEVICE_${mode}_OK"
    exit 0
fi

if [ "$mode" = window ] || [ "$mode" = window-refusal ] || [ "$mode" = window-pair ] || [ "$mode" = window-interrupt ]; then
    shared=fbd0e943defa216902f3ce5cce528ebc4b3806b8
    printf 'P08_ISOLATED_CORE %s\n' "$shared"
    git archive "$shared" shared/album | tar -x -C "$out/source"
    fixture --target aarch64-linux-android
    phone="$out/target/aarch64-linux-android/debug/examples/p08-isolated"
    fixture --target aarch64-apple-darwin
    mac="$out/target/aarch64-apple-darwin/debug/examples/p08-isolated"
    file "$phone" | rg -q 'ELF 64-bit.*ARM aarch64'
    file "$mac" | rg -q 'Mach-O 64-bit executable arm64'
    export P08_PINNED_SOURCE="$out/source/shared/album/src/vault/p08/isolated.rs"
    export NSH_SERIAL="$serial" PAWKO_REAL_DEVICE=adb-a8012cb-mG27u7 PAWKO_REAL_SERIAL="$serial"
    if [ "$mode" = window-refusal ] || [ "$mode" = window-pair ] || [ "$mode" = window-interrupt ]; then
        sh tools/nsh-p08-review-build.sh "$out" "$shared" "$mode"
        mac="$out/mac-window/PawkoReview.app/Contents/Helpers/p08-isolated"
        export P08_REVIEW_WINDOW="$out/mac-window/PawkoReview.app/Contents/MacOS/PawkoReview"
        [ -x "$P08_REVIEW_WINDOW" ]
        [ -x "$mac" ]
    fi
    sh tools/nsh-p08-window.sh "$out" "$phone" "$mac" "$mode"
    echo "REAL_DEVICE_${mode}_OK"
    exit 0
fi

# Official NSH Android SDK signed AppView probe on the physical device.
app=com.example.pawkorealoffline
listed_raw=$(adb -s "$serial" shell pm list packages -u "$app") || { echo 'test package query failed' >&2; exit 1; }
listed=$(printf '%s' "$listed_raw" | tr -d '\r')
[ -z "$listed" ] || { echo 'test package already installed' >&2; exit 1; }
[ "$(git -C build/nsh-mac-source rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ "$(hash build/nsh-official/nsh-embed-android.zip)" = 9102f125ad1effbe613f8ba07bb566d066819c179c7f1775907211337ca4e2c8 ]
input=/tmp/pawko-android-split-handoff-e5a64a
[ "$(hash "$input/root.pub")" = bccb3b5293f840b3482bb855cb595e57dac2aadcfcb73d297dcd1a19cffd6306 ]
[ "$(hash "$input/v1.nshpkg")" = 1afdea3f03a0cc74d57929d00f9c687b2ae09f0cd6fdaa4f9e4ea625c4d1abb3 ]
[ "$(hash "$input/verified-1.js")" = 6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9 ]
[ "$(hash "$input/v2.nshpkg")" = 0641842e9c794cdbdf2426fd5733efa22a2c7436b813f0d6279e4d2494166cf2 ]
[ "$(hash "$input/verified-2.js")" = 4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc ]
mkdir -p "$out/src" "$out/runtime/android/release/lib/arm64-v8a" "$out/dex" "$out/outer"
git archive 6c9e73ce710decaf9355f5781c3033a01e7c0af2 personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$out"
cp androidTest/nsh-rust-appview/split.rs "$out/src/lib.rs"
cp androidTest/nsh-rust-appview/health.rs "$out/src/health.rs"
cp androidTest/nsh-rust-appview/offline.rs "$out/src/offline.rs"
cp androidTest/nsh-rust-appview/outer/Offline.tsx "$out/outer/App.tsx"
cp androidTest/nsh-rust-appview/outer/nsh.json "$out/outer/nsh.json"
cp build/nsh-mac-source/Cargo.lock "$out/Cargo.lock"
cat > "$out/Cargo.toml" <<MANIFEST
[package]
name = "pawko-official-appview-probe"
version = "0.1.0"
edition = "2024"
[lib]
crate-type = ["cdylib"]
[features]
cross = []
offline = []
equal = ["offline"]
[dependencies]
nsh = { package = "nsh-platform-android", path = "$PWD/build/nsh-mac-source/crates/nsh-platform-android", default-features = false, features = ["js"] }
nsh-core = { path = "$PWD/build/nsh-mac-source/crates/nsh-core" }
nsh-engine = { path = "$PWD/build/nsh-mac-source/crates/nsh-engine", default-features = false, features = ["js-core"] }
pawko-personal-shared = { path = "personal/shared" }
pawko-personal-trust = { path = "personal/trust" }
nsh-package = "=0.11.1"
serde_json = "1"
sha2 = "=0.10.9"
rusqlite = { version = "=0.32.1", features = ["bundled"] }
log = "0.4"
MANIFEST
python3 -B androidTest/nsh-rust-appview/prepare_offline.py "$input" "$out"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --manifest-path "$out/signer/Cargo.toml" --target-dir "$out/host-target"
/usr/bin/sandbox-exec -p "$sandbox" "$out/host-target/debug/pawko-handoff-signer" "$out" "$out/round"
chmod u+w "$out/round"
cp -f "$out/round/"* "$out/"
export PAWKO_FIXTURE_ROOT="$(hash "$out/root.pub")" PAWKO_FIXTURE_PACKAGE="$(hash "$out/v1.nshpkg")" PAWKO_N08_V2="$(hash "$out/v2.nshpkg")"
export PAWKO_FIXTURE_SOURCE=6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9
export PAWKO_FIXTURE_BUILD=1 PAWKO_HEALTH_MODE=observe PAWKO_REVOKE_AFTER_FIRST=0 PAWKO_UPGRADE_TEST=0
[ "$(hash "$out/verified-1.js")" = "$PAWKO_FIXTURE_SOURCE" ]
export PAWKO_RUN_ID=$(/usr/bin/uuidgen | tr -d '-')
[ "${#PAWKO_RUN_ID}" = 32 ]
export CARGO_TARGET_DIR="$PWD/build/nsh-headless-android.hNf9t8/target"
export CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android="--target=aarch64-linux-android30 --sysroot=$ndk/sysroot"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" metadata --offline --format-version 1 --filter-platform aarch64-linux-android --manifest-path "$out/Cargo.toml" > "$out/metadata.json"
/usr/bin/sandbox-exec -p "$sandbox" "$rust/cargo" build --offline --locked --features offline --target aarch64-linux-android --manifest-path "$out/Cargo.toml"
"$ndk/bin/llvm-strip" --strip-debug -o "$out/runtime/android/release/lib/arm64-v8a/libnsh.so" "$CARGO_TARGET_DIR/aarch64-linux-android/debug/libpawko_official_appview_probe.so"
. tools/nsh-test-apk.inc.sh
echo "REAL_APK sha256=$(hash "$out/test.apk") size=$(stat -f %z "$out/test.apk") run_id=$PAWKO_RUN_ID"
JAVA_HOME="$jdk" "$sdk/build-tools/35.0.0/apksigner" verify --verbose "$out/test.apk" | sed 's/^/REAL_APK_SIGNATURE /'
echo "REAL_APK_PERMISSIONS $(tr '\n' ' ' < "$out/permissions")"
echo "REAL_APK_DEX sha256=$(hash "$out/runtime/android/release/classes.dex")"
echo "REAL_APK_LIBNSH sha256=$(hash "$out/runtime/android/release/lib/arm64-v8a/libnsh.so")"
"$ndk/bin/llvm-readelf" -d "$out/runtime/android/release/lib/arm64-v8a/libnsh.so" | rg NEEDED | sed 's/^/REAL_APK_NEEDED /'
# Recheck the keyguard right before install; do not install or drive UI while locked.
adb -s "$serial" shell input keyevent 224 >/dev/null 2>&1 || true
sleep 1
if ! keyguard_clear; then
    echo 'REAL_APK_FLOW skipped keyguard_showing_before_install'
    exit 70
fi
echo "REAL_APK_KEYGUARD $(adb -s "$serial" shell 'dumpsys window policy | grep -E "showing=|secure=|screenState=" | head -3' | tr -d '\r' | tr '\n' ' ')"
listed_raw=$(adb -s "$serial" shell pm list packages -u "$app") || { echo 'test package query failed before install' >&2; exit 1; }
listed=$(printf '%s' "$listed_raw" | tr -d '\r')
[ -z "$listed" ] || { echo 'test package appeared before install' >&2; exit 1; }
remote=$(adb -s "$serial" shell mktemp -d /data/local/tmp/pawko-split-window-XXXXXXXX | tr -d '\r')
printf '%s\n' "$remote" | rg -qx '/data/local/tmp/pawko-split-window-[A-Za-z0-9]{8}'
# Default install refuses an existing package; never pass -r/-R to replace one.
adb -s "$serial" install --no-incremental "$out/test.apk"
app_installed=1
echo "REAL_APK_INSTALL $(adb -s "$serial" shell dumpsys package "$app" | grep -E 'versionName=|versionCode=|minSdk=|targetSdk=|userId=|codePath=' | head -8 | tr -d '\r' | tr '\n' ' ')"
echo "REAL_APK_GRANTS $(adb -s "$serial" shell dumpsys package "$app" | grep -E 'android.permission|grantedPermissions' | head -8 | tr -d '\r' | tr '\n' ' ')"
if ! keyguard_clear; then
    echo 'REAL_APK_FLOW skipped keyguard_showing_before_start'
    exit 70
fi
echo "REAL_APK_START $(adb -s "$serial" shell am start -W -n "$app/com.longbridge.nsh.AppActivity" 2>&1 | tr -d '\r' | tr '\n' ' ')"
sleep 4
pid=$(adb -s "$serial" shell pidof "$app" | tr -d '\r')
echo "REAL_APK_PROCESS pid=${pid:-none}"
app_uid=
if [ -n "$pid" ]; then
    echo "REAL_APK_PS $(adb -s "$serial" shell "ps -A -o USER,PID,NAME | grep ' $app\$' || true" | tr -d '\r' | tr '\n' ' ')"
    status=$(adb -s "$serial" shell "cat /proc/$pid/status 2>/dev/null | grep -E '^(Name|Uid|Gid|Groups):' || true" | tr -d '\r' | tr '\n' ' ')
    echo "REAL_APK_STATUS $status"
    app_uid=$(adb -s "$serial" shell "sed -n 's/^Uid:[[:space:]]*//p' /proc/$pid/status" 2>/dev/null | tr -d '\r' | awk '{print $1}')
    case "$app_uid" in ''|*[!0-9]*) app_uid=;; esac
    echo "REAL_APK_LOGCAT_1 $(adb -s "$serial" logcat -d --pid "$pid" 2>/dev/null | grep -F "run=$PAWKO_RUN_ID" | tail -10 | tr '\n' ' ')"
fi
activity=$(adb -s "$serial" shell dumpsys activity activities 2>/dev/null | tr -d '\r')
echo "REAL_APK_ACTIVITY $(printf '%s\n' "$activity" | grep -E 'topResumedActivity=|mResumedActivity=|ResumedActivity' | head -4 | tr '\n' ' ')"
foreground=0
if [ -n "$pid" ] && printf '%s\n' "$activity" | grep -q "topResumedActivity=.*$app/"; then
    foreground=1
fi
if [ "$foreground" = 1 ] && keyguard_clear; then
    adb -s "$serial" shell uiautomator dump "$remote/ui.xml" >/dev/null 2>&1 || true
    if adb -s "$serial" shell cat "$remote/ui.xml" 2>/dev/null | python3 -B -c 'import sys, xml.etree.ElementTree as ET
app = sys.argv[1]
raw = sys.stdin.read()
if not raw.strip():
    print("REAL_APK_UI absent")
    raise SystemExit(0)
root = ET.fromstring(raw)
nodes = list(root.iter("node"))
pkgs = sorted({n.get("package") for n in nodes if n.get("package")})
if pkgs != [app]:
    print("REAL_APK_UI refused foreign_or_empty_package")
    raise SystemExit(2)
print("REAL_APK_UI nodes=" + str(len(nodes)) + " packages=" + ",".join(pkgs))' "$app"; then
        :
    else
        echo 'REAL_APK_UI refused_or_unparsed'
        foreground=0
    fi
else
    echo 'REAL_APK_UI skipped_foreground_or_keyguard_absent'
fi
flow=0
if [ -n "$pid" ] && [ "$foreground" = 1 ] && keyguard_clear; then
    PAWKO_REAL_DEVICE=adb-a8012cb-mG27u7 python3 -B androidTest/nsh-rust-appview/drive_offline.py \
        "$serial" "$app" "$remote" "$pid" "$PAWKO_RUN_ID" offline > "$out/flow.txt" 2>&1 || flow=$?
    sed 's/^/REAL_APK_FLOW /' "$out/flow.txt"
    echo "REAL_APK_FLOW exit=$flow"
else
    flow=70
    echo 'REAL_APK_FLOW skipped keyguard_showing_or_not_foreground_or_no_process'
fi
if [ -n "$app_uid" ]; then
    echo "REAL_APK_EVENTS $(adb -s "$serial" logcat -d --uid="$app_uid" 2>/dev/null | grep -F "run=$PAWKO_RUN_ID" | tail -20 | tr '\n' ' ')"
else
    echo 'REAL_APK_EVENTS unavailable_uid'
fi
adb -s "$serial" uninstall "$app" >/dev/null
app_installed=0
listed_raw=$(adb -s "$serial" shell pm list packages -u "$app") || { echo 'post-uninstall package query failed' >&2; exit 1; }
listed=$(printf '%s' "$listed_raw" | tr -d '\r')
[ -z "$listed" ]
pawko_raw=$(adb -s "$serial" shell pm list packages local.pawko.travel) || { echo 'pawko package query failed' >&2; exit 1; }
pawko=$(printf '%s' "$pawko_raw" | tr -d '\r')
echo "REAL_APK_CLEANUP app_removed=1 pawko_present=$pawko"
[ "$flow" = 0 ]
echo "REAL_DEVICE_APPVIEW_OK"
