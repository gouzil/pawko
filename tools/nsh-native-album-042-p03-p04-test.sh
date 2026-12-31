#!/bin/sh
set -eu
: "${NSH_SERIAL:?isolated emulator required}"
case "$NSH_SERIAL" in emulator-*) ;; *) exit 1;; esac
[ "$(adb -s "$NSH_SERIAL" emu avd name | tr -d '\r' | head -n1)" = pawko_nsh_test ]
[ "$(adb -s "$NSH_SERIAL" emu avd path | tr -d '\r' | head -n1)" = "$PWD/build/nsh-avd/pawko_nsh_test.avd" ]
[ "$(adb -s "$NSH_SERIAL" shell getprop ro.product.cpu.abi | tr -d '\r')" = arm64-v8a ]
out=$(mktemp -d "$PWD/build/native-album-042.XXXXXX")
mkdir -p "$out/source" "$out/tmp"
git archive 04271ff shared/album | tar -x -C "$out/source"
# Add assertions only to the isolated copy of the existing test, never to shared logic.
python3 - "$out/source/shared/album/src/vault.rs" <<'PYTEST'
import sys
p=sys.argv[1]
with open(p) as f: s=f.read()
old='''        assert!(!dir.join(format!("out_{ID}")).exists());
        let answer=second.respond(&task,&policy,&confirm,&current,"草稿和确认步骤？").unwrap();'''
new='''        assert!(!dir.join(format!("out_{ID}")).exists());
        assert_eq!(task.snapshot().status,Status::Review);
        let answer=second.respond(&task,&policy,&confirm,&current,"草稿和确认步骤？").unwrap();'''
assert s.count(old)==1
s=s.replace(old,new)
old='drop(segments);assert_eq!(vault.read_output(ID).unwrap(),html);assert_eq!(interview.join().unwrap(),["访谈第一段","访谈第二段","访谈第三段"]);'
new='''drop(segments);let output=vault.read_output(ID).unwrap();assert_eq!(output,html);
        let output=std::str::from_utf8(&output).unwrap();
        let second="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC";
        let first="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
        assert!(output.find(second).unwrap()<output.find(first).unwrap());
        assert_eq!(interview.join().unwrap(),["访谈第一段","访谈第二段","访谈第三段"]);'''
assert s.count(old)==1
s=s.replace(old,new)
with open(p,'w') as f: f.write(s)
PYTEST
ndk="${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/27.1.12297006/toolchains/llvm/prebuilt/darwin-x86_64"
rust=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin
export CARGO_HOME="$PWD/build/pawko-native-929-cargo" CARGO_TARGET_DIR="$out/target" TMPDIR="$out/tmp" RUSTC="$rust/rustc"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=0
for test in vault::tests::dialogue_agents_handoff_while_interview_text_continues vault::tests::native_process_exit_after_album_write; do
    /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' "$rust/cargo" test --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --lib "$test" -- --exact
done
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/bin/aarch64-linux-android30-clang"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' "$rust/cargo" test --offline --locked --manifest-path "$out/source/shared/album/Cargo.toml" --target aarch64-linux-android --lib --no-run
binary=; count=0
for file in "$out"/target/aarch64-linux-android/debug/deps/pawko_album-*; do
    case "$file" in *.d) ;; *) if [ -f "$file" ] && [ -x "$file" ]; then binary=$file; count=$((count+1)); fi;; esac
done
[ "$count" -eq 1 ]
device_dir=$(adb -s "$NSH_SERIAL" shell mktemp -d /data/local/tmp/pawko-revoke-XXXXXXXX | tr -d '\r')
case "$device_dir" in /data/local/tmp/pawko-revoke-????????) ;; *) exit 1;; esac
cleanup(){ adb -s "$NSH_SERIAL" shell rm -f "$device_dir/probe" >/dev/null 2>&1 || true; adb -s "$NSH_SERIAL" shell rmdir "$device_dir" >/dev/null 2>&1 || true; }
trap cleanup EXIT
adb -s "$NSH_SERIAL" push "$binary" "$device_dir/probe" >/dev/null
for test in vault::tests::dialogue_agents_handoff_while_interview_text_continues vault::tests::native_process_exit_after_album_write; do
    adb -s "$NSH_SERIAL" shell "TMPDIR=$device_dir $device_dir/probe --exact $test --nocapture --test-threads=1"
done
