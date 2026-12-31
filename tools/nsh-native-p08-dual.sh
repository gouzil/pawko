#!/bin/sh
set -eu
case "${1:-all}" in
    all|mac-verify|interrupt|restart|handoff|native-index|window-receipts|window-receipts-pair|window|window-handoff|window-pair|window-interrupt|window-refusal|window-writer|window-scope|window-catalog|window-map|window-voice) mode=${1:-all} ;;
    *) echo 'expected all, mac-verify, interrupt, restart, handoff, native-index, window-receipts, window-receipts-pair, window, window-handoff, window-pair, window-interrupt, window-refusal, window-writer, window-scope, window-catalog, window-map or window-voice' >&2; exit 1;;
esac
[ "$#" -le 1 ]
: "${NSH_SERIAL:?isolated emulator required}"
[ "$NSH_SERIAL" = emulator-5598 ]
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
out=$(mktemp -d "$PWD/build/native-p08-dual.XXXXXX")
trap 'rm -r "$out"' EXIT
mkdir -p "$out/source" "$out/tmp"
shared=ef2b42a4f4fecb4daded63b4cf3ea54eedb59344
if [ "$mode" = window-map ] || [ "$mode" = window-voice ]; then
    [ -z "${PAWKO_REAL_DEVICE:-}" ]
    shared=023bf6d5f7fb21a6cf46738145be2a1f23364a6a
    if [ "$mode" = window-map ]; then
        : "${PAWKO_M05_BASE:?prepare the private Mac fixture first}"
        [ -d "$PAWKO_M05_BASE/mac-source" ] && [ -d "$PAWKO_M05_BASE/runs" ] || exit 1
        echo "M05_ARCHIVE $shared"
    else
        echo "P06_CORE $shared"
    fi
elif [ "$mode" = window-catalog ]; then
    [ -z "${PAWKO_REAL_DEVICE:-}" ]
    shared=6d8991e6627706b19ecbe181d4f4f166d59130f0
    echo "P01_CORE $shared"
elif [ "$mode" = interrupt ]; then
    shared=a6c9470afeb55ac5b2cec57d056426798151fc2f
    git merge-base --is-ancestor 97cfe2a2947c93a910767a957eb8ef4e48e6aef1 "$shared"
    printf 'P034_INTERRUPT_CORE %s\n' "$shared"
elif [ "$mode" = restart ]; then
    shared=4c6034be26e9a8b1bc9b9a70796ba482b18888db
    git merge-base --is-ancestor 3ec6d69a65dd2356eeaa8e6939f35682ad74e93c "$shared"
    printf 'P034_RESTART_CORE %s\n' "$shared"
elif [ "$mode" = window-receipts ] || [ "$mode" = window-receipts-pair ] || [ "$mode" = window-scope ]; then
    shared=fef753bf31a8c7f1991a2ff43215d4f4de7d36e2
    printf 'P08_DECISION_CORE %s\n' "$shared"
elif [ "$mode" = window-writer ]; then
    shared=0c7b0d20adb8de9f4fe03eda51c9b8a5eb102e5a
    git merge-base --is-ancestor 837c1dc4302ce2576872de4dbebf203028fc986c "$shared"
    printf 'P034_WRITER_CORE %s\n' "$shared"
elif [ "$mode" != all ] && [ "$mode" != mac-verify ]; then
    shared=fbd0e943defa216902f3ce5cce528ebc4b3806b8
fi
git archive "$shared" shared/album | tar -x -C "$out/source"
ndk="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang"
[ "$(uname -m)" = arm64 ]
profile='(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))'
fixture() {
    /usr/bin/sandbox-exec -p "$profile" "$rust/cargo" build --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --features experimental-p08-fixture --example p08-isolated "$@"
}
if [ "$mode" = native-index ]; then
    # Run only the pinned synthetic contracts. Refuse an empty test selection.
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
    remote=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-index-XXXXXXXX | tr -d '\r')
    printf '%s\n' "$remote" | rg -qx '/data/local/tmp/pawko-index-[A-Za-z0-9]{8}'
    cleanup_index() {
        adb -s "$NSH_SERIAL" shell rm -r "$remote" || echo "device test cleanup failed" >&2
        rm -r "$out"
    }
    trap cleanup_index EXIT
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
        "$ndk/bin/llvm-readelf" -d "$probe" | rg 'NEEDED'
        adb -s "$NSH_SERIAL" push "$probe" "$remote/probe" >/dev/null
        echo "ANDROID_INDEX crate=$crate android=arm64 offline=1 jni_tree=absent"
        adb -s "$NSH_SERIAL" shell "TMPDIR=$remote $remote/probe --exact --test-threads=1 $*" > "$out/result"
        cat "$out/result"
        rg -Fq "test result: ok. $# passed; 0 failed" "$out/result"
    }
    echo "ALBUM $shared"
    run_exact pawko_album "$out/source/shared/album/Cargo.toml" "$@"
    personal=6c9e73ce710decaf9355f5781c3033a01e7c0af2
    echo "PERSONAL $personal"
    git archive "$personal" personal/shared personal/trust personal/policy.rs personal/split.rs | tar -x -C "$out/source"
    export CC_aarch64_linux_android="$ndk/bin/aarch64-linux-android30-clang" AR_aarch64_linux_android="$ndk/bin/llvm-ar"
    run_exact pawko_personal_trust "$out/source/personal/trust/Cargo.toml" \
        tests::rejects_expired_certificate_even_when_official_signature_verifies \
        tests::verifies_and_preserves_monotonic_floor_and_revocation
    run_exact pawko_personal_shared "$out/source/personal/shared/Cargo.toml" \
        policy::tests::scope_and_revocation_are_checked_on_every_use \
        page::tests::host_adapter_persists_inputs_and_rejects_revoked_writes
    exit 0
fi
if [ "$mode" = window-map ]; then
    sh tools/nsh-p08-window.sh "$out" "" "" "$mode"
    exit 0
fi
if [ "$mode" = window-voice ]; then
    python3 -B androidTest/p06/fixture.py "$out/source/shared/album/src"
    sh tools/nsh-p08-window.sh "$out" "" "" "$mode"
    exit 0
fi
if [ "$mode" = window-catalog ]; then
    python3 -B androidTest/p01/instrument.py "$out/source/shared/album"
fi
fixture --target aarch64-linux-android
phone="$out/target/aarch64-linux-android/debug/examples/p08-isolated"
if [ "$mode" = window-catalog ]; then
    sh tools/nsh-p08-window.sh "$out" "$phone" "" "$mode"
    exit 0
fi
if [ "$mode" = window-pair ] || [ "$mode" = window-interrupt ] || [ "$mode" = window-refusal ] || [ "$mode" = window-receipts-pair ] || [ "$mode" = window-scope ] || [ "$mode" = window-writer ]; then
    sh tools/nsh-p08-review-build.sh "$out" "$shared" "$mode"
    mac="$out/mac-window/PawkoReview.app/Contents/Helpers/p08-isolated"
    export P08_REVIEW_WINDOW="$out/mac-window/PawkoReview.app/Contents/MacOS/PawkoReview"
    [ -x "$P08_REVIEW_WINDOW" ]
else
    fixture --target aarch64-apple-darwin
    mac="$out/target/aarch64-apple-darwin/debug/examples/p08-isolated"
fi
file "$phone" | rg -q 'ELF 64-bit.*ARM aarch64'
file "$mac" | rg -q 'Mach-O 64-bit executable arm64'
export P08_PINNED_SOURCE="$out/source/shared/album/src/vault/p08/isolated.rs"
if [ "${mode%%-*}" = window ]; then
    sh tools/nsh-p08-window.sh "$out" "$phone" "$mac" "$mode"
    exit 0
fi
device_dir=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-p08-android-XXXXXXXX | tr -d '\r')
printf '%s\n' "$device_dir" | rg -qx '/data/local/tmp/pawko-p08-android-[A-Za-z0-9]{8}'
cleanup() {
    adb -s "$NSH_SERIAL" shell rm -r "$device_dir" >/dev/null 2>&1 || echo 'private device directory cleanup failed' >&2
    rm -r "$out"
}
trap cleanup EXIT
adb -s "$NSH_SERIAL" shell -T "test \$(stat -c %a $device_dir) = 700"
adb -s "$NSH_SERIAL" push "$phone" "$device_dir/phone" >/dev/null
[ "$(shasum -a 256 "$phone" | cut -d' ' -f1)" = "$(adb -s "$NSH_SERIAL" shell -T sha256sum "$device_dir/phone" | cut -d' ' -f1)" ]
if [ "$mode" = interrupt ] || [ "$mode" = restart ]; then
    scenario="$out/source/shared/album/tests/p034_restart.py"
    [ "$(git hash-object "$scenario")" = "$(git rev-parse "$shared:shared/album/tests/p034_restart.py")" ]
    set -- python3 -B androidTest/p08/restart.py "$NSH_SERIAL" "$device_dir" "$mac" "$scenario"
    if [ "$mode" = restart ]; then
        "$@"
    else
        for point in --agent-rebind --agent-staged --interrupt; do
            "$@" "$point"
        done
    fi
    exit 0
fi
if [ "$mode" = handoff ]; then
    relay="$out/source/shared/album/tests/p034_relay.py"
    [ "$(git hash-object "$relay")" = 4409e83ac33e208bfa9ead1ed31400d0d41da045 ]
    python3 -B androidTest/p08/handoff.py "$NSH_SERIAL" "$device_dir" "$mac" "$relay"
    exit 0
fi
if [ "$mode" = mac-verify ]; then
    verifier=38ecf564506fef3252a210578f4d6452f351df2e:tools/verify-mac-p08.py
    git show "$verifier" > "$out/verify-mac-p08.py"
    [ "$(git hash-object "$out/verify-mac-p08.py")" = b298c5ac17c1125e938937ed2c277be8018f7dc9 ]
    chmod 400 "$out/verify-mac-p08.py"
    export P08_MAC_CHECK="$out/verify-mac-p08.py"
fi
python3 -B androidTest/p08/relay.py "$NSH_SERIAL" "$device_dir" "$mac" "$mode"
