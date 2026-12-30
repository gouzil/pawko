#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
base=${PAWKO_NATIVE_BUILD_ROOT:-"$root/build/native-mac-tests"}
mkdir -p "$base"
run=$(mktemp -d "$base/test.XXXXXXXX");run=$(cd "$run" && pwd -P)
profile='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jarsigner|jpackage|jlink|javadoc|jmod|gradle|gradlew|kotlinc|kotlin|jvm)$"))'
if ! PAWKO_NATIVE_BUILD_ROOT="$run" PAWKO_NATIVE_TEST_BUILD=1 /usr/bin/sandbox-exec -p "$profile" sh "$root/tools/build-mac-native.sh" > "$run/build.log" 2>&1; then
  cat "$run/build.log"; exit 1
fi
cat "$run/build.log"
formal=$(find "$run" -path '*/Pawko.app/Contents/MacOS/Pawko' -type f -print)
[ -n "$formal" ] && [ "$(printf '%s\n' "$formal" | wc -l | tr -d ' ')" = 1 ]
if strings "$formal" | grep -Eq 'NATIVE_P04_|scheduler-switch|scheduler-handoff|scheduler-query|scheduler-offline|scheduler-audit|p04-late|NATIVE_P03_|agent-switch|agent-audit|interview_handoff|NATIVE_M06_|NATIVE_M05_|voice-interview|pawko_m05_executor|m05-executor|interview_read|InterviewWorker|m05-dispatch|NATIVE_M04_|p06.album-changed|p06.pause-album|p06.resume-album|album_control_fixture|pawko_album.*checklist|voice-cross|voice-cold|albumControl|interactionAlbum|presentSyntheticVoice|interactionControl|合成半句保留在原会话|NATIVE_P06_|voice-switch|pawko_nsh_test_interaction|interaction_fixture|p06.switch|p06-preserved|synthetic-clear|synthetic-guided|voice_service|NATIVE_P09_|upgrade-rollback|upgrade-reinstall|upgrade-preview|upgrade-stop|upgrade-deny|staged_album|upgrade_fixture|testUpgrade|新增联网|NATIVE_P07_|auth-callback|auth-delay|auth-missing|mock_auth|pawko_test_album_entries|PAWKO_M02_PHASE|NATIVE_M02_PASS|NATIVE_M02_MENU_PASS|NATIVE_M02_DISCOVERY_PASS|pawko-album-discovery|fixture-discovery|fixture-menu-export|NATIVE_ALBUM_SELECT_PASS|PAWKO_SKIP_PANEL|NATIVE_ENTRIES_PASS|PAWKO_M03_PHASE|NATIVE_M03_SAVED|NATIVE_M03_REOPEN_PASS|m03-private-install|NATIVE_M03_PASS|synthetic-chat-user|pawko_desktop_chat_test|NATIVE_TASK_VIEW_NSH_PASS|NATIVE_TASK_VIEW_PASS|pawko_desktop_test_case|pawko_desktop_test_reads|test-private-index-draft|fixture-user|NATIVE_LOCKED_SESSION_PASS|test-private-history|test-private-draft|NATIVE_NSH_RENDER_PASS|NATIVE_PANEL_CANCEL_PASS|NATIVE_PANEL_STALE_PASS|fixture-0.png|隔离相册|iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1Pe|pawko_services_create|pawko_services_update|pawko_services_read|pawko_services_test|pawko_services_invalidate|NATIVE_SERVICES_|services.snapshot|services.view|services.control|可信服务清单|remote-mac|legacy-platform|auth-provider|notes-provider|cycle-provider|album.auth|album.notes|NATIVE_P10_|fault-setup|fault-restore|fault-start-fail|fault-enable|fault-crash-child|pawko-service-p10|p10-task|p10-peer|故障隔离与恢复|画册：重启失败|紧凑：用户停用'; then
  echo 'Test fixture found in formal app' >&2; exit 1
fi
app=$(find "$run" -path '*/PawkoTest.app/Contents/MacOS/Pawko' -type f -print)
[ -n "$app" ] && [ "$(printf '%s\n' "$app" | wc -l | tr -d ' ')" = 1 ]
work=${app%/PawkoTest.app/Contents/MacOS/Pawko}
for features in desktop-view desktop-view-test; do
  source=nsh-host-source
  if [ "$features" = desktop-view-test ]; then source=nsh-host-source-test; fi
  RUSTC="$RUST_TOOLCHAIN_BIN/rustc" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= \
    /usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" tree --offline --locked \
    --manifest-path "$work/source/build/$source/Cargo.toml" --features "task-list,chat-ui,$features" \
    -e normal,build --prefix none > "$run/$features.tree"
done
if grep -Eiq '^(jni|java|jvm|gradle|kotl(in|inc))([-_ ]|$)' "$run"/*.tree ||
   grep -Eiq '(^|[ /])(java|javac|jar|jarsigner|jpackage|gradle|gradlew|kotlinc)( |$)' "$run/build.log"; then
  echo 'Unexpected JVM tool in dependencies or build log' >&2; exit 1
fi
for binary in "$formal" "$app"; do
  bundle=${binary%/Contents/MacOS/Pawko}
  codesign --verify --deep --strict "$bundle"
  otool -L "$binary" > "$run/$(basename "$bundle").links"
  if grep -Eiq 'lib(jvm|java|jli)|JavaVM.framework' "$run/$(basename "$bundle").links" ||
     find "$bundle" \( -iname '*.jar' -o -iname '*.class' -o -iname '*.jmod' -o -iname '*.jdk' -o -iname 'java' -o -iname 'libjvm*' -o -iname 'libjli*' \) -print | grep -q .; then
    echo 'Unexpected Java artifact or dependency' >&2; exit 1
  fi
  file "$binary"
done
/usr/bin/python3 "$root/test/mac-m03-restart.py" "$app" "$run" "$profile"
printf 'Isolated native test directory: %s\n' "$run"
