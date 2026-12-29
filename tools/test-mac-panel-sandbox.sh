#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
: "${PAWKO_SANDBOX_TEST_ROOT:?Set a private isolated test root}"
: "${PAWKO_NATIVE_TEST_APP:?Set an isolated PawkoTest.app produced by tools/test-mac-native.sh}"
case "$PAWKO_SANDBOX_TEST_ROOT:$PAWKO_NATIVE_TEST_APP" in /*:/*) ;; *) exit 1;; esac
id=$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$PAWKO_NATIVE_TEST_APP/Contents/Info.plist")
case "$id" in local.pawko.native.PawkoTest.*) ;; *) echo 'Not an isolated test app' >&2; exit 1;; esac
umask 077
mkdir -p "$PAWKO_SANDBOX_TEST_ROOT"
work=$(mktemp -d "$PAWKO_SANDBOX_TEST_ROOT/panel.XXXXXXXX")
suffix=$(basename "$work" | tr -cd '[:alnum:]')
mkdir -p "$work/fixtures" "$work/Probe.app/Contents/MacOS"
python3 - "$work/fixtures" <<'PY'
import base64, pathlib, sys
out = pathlib.Path(sys.argv[1])
for index, value in enumerate((
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC',
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC')):
    (out / f'{index}.png').write_bytes(base64.b64decode(value))
PY
/usr/bin/swiftc -parse-as-library -target "$(uname -m)-apple-macosx15.2" "$root/test/mac-panel-sandbox/Probe.swift" -framework AppKit -o "$work/Probe.app/Contents/MacOS/Probe"
cat > "$work/Probe.app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>local.pawko.panelprobe.$suffix</string><key>CFBundleExecutable</key><string>Probe</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleName</key><string>Probe</string></dict></plist>
PLIST
cp -R "$PAWKO_NATIVE_TEST_APP" "$work/PawkoTest.app"
/usr/bin/plutil -replace CFBundleIdentifier -string "local.pawko.native.PawkoTest.sandbox$suffix" "$work/PawkoTest.app/Contents/Info.plist"
for app in "$work/Probe.app" "$work/PawkoTest.app"; do
  /usr/bin/codesign --force --sign - --entitlements "$root/test/mac-panel-sandbox/entitlements.plist" "$app"
  /usr/bin/codesign --verify --strict "$app"
  /usr/bin/codesign -d --entitlements :- "$app" > "$work/actual-entitlements.plist" 2> "$work/codesign.log"
  python3 - "$work/actual-entitlements.plist" <<'PY'
import plistlib, sys
with open(sys.argv[1], 'rb') as f: entitlements = plistlib.load(f)
assert entitlements == {'com.apple.security.app-sandbox': True, 'com.apple.security.files.user-selected.read-only': True}
PY
done
python3 - "$work" <<'PY'
import os, pathlib, subprocess, sys
root = pathlib.Path(sys.argv[1]).resolve()
probe = root / 'Probe.app/Contents/MacOS/Probe'
for mode in ('window', 'panel'):
    env = dict(os.environ, PROBE_FIXTURE=str(root / 'fixtures'), PROBE_NEW_FILE=str(root / ('external-' + mode)))
    try:
        proc = subprocess.run([str(probe)] + (['--' + mode] if mode != 'window' else []), env=env, capture_output=True, text=True, timeout=20)
    except subprocess.TimeoutExpired as e:
        (root / ('probe-' + mode + '.log')).write_bytes((e.stdout or b'') + (e.stderr or b''))
        raise
    (root / ('probe-' + mode + '.log')).write_text(proc.stdout + proc.stderr)
    assert proc.returncode == 0 and 'EXTERNAL_CREATE_DENIED=1' in proc.stdout
    assert ('PROBE_WINDOW' if mode == 'window' else 'PROBE_CANCEL') in proc.stdout
    assert not (root / ('external-' + mode)).exists()
env = dict(os.environ, TMPDIR=str(root))
proc = subprocess.run([str(root / 'PawkoTest.app/Contents/MacOS/Pawko')], env=env, capture_output=True, text=True, timeout=50)
(root / 'native.log').write_text(proc.stdout + proc.stderr)
assert proc.returncode == 0
for marker in ('NATIVE_WINDOW_PASS', 'NATIVE_NSH_RENDER_PASS', 'NATIVE_PANEL_CANCEL_PASS', 'NATIVE_PANEL_STALE_PASS'):
    assert marker in proc.stdout
if str(root).startswith('/private/tmp/'):
    alias_root = pathlib.Path('/tmp') / root.relative_to('/private/tmp')
    canonical_app = root / 'PawkoTest.app/Contents/MacOS/Pawko'
    alias_app = alias_root / 'PawkoTest.app/Contents/MacOS/Pawko'
    assert os.path.samefile(alias_app, canonical_app)
    for name, executable in (('alias', alias_app), ('canonical', canonical_app)):
        result = subprocess.run([str(executable)], env=env, capture_output=True, text=True, timeout=50)
        (root / ('path-' + name + '.log')).write_text(result.stdout + result.stderr)
        assert result.returncode == 0 and 'NATIVE_PANEL_CANCEL_PASS' in result.stdout
        warning = 'sandbox_extension_issue_file_to_process failed' in result.stderr
        if name == 'canonical':
            assert not warning, 'Canonical startup still emitted sandbox extension warning'
        print('SANDBOX_PATH_' + name.upper() + '_WARNING=' + str(warning))
print('SANDBOX_ENTITLEMENTS_PASS: App Sandbox and user-selected read-only only')
print('SANDBOX_PROBE_PASS: external synthetic creation denied; window and panel cancellation')
print('SANDBOX_NATIVE_PASS: copied isolated test app, NSH panel cancellation and existing regressions')
print('Diagnostic warning present:', any('sandbox_extension_issue_file_to_process failed' in (root / (name + '.log')).read_text() for name in ('probe-window', 'probe-panel', 'native')))
if os.environ.get('PAWKO_PANEL_MANUAL') == '1':
    env = dict(os.environ, PROBE_FIXTURE=str(root / 'fixtures'), PROBE_NEW_FILE=str(root / 'external-manual'), PROBE_MANUAL='1')
    print('Choose one of the two synthetic PNG files in the isolated system panel, or cancel.', flush=True)
    try:
        manual = subprocess.run([str(probe), '--panel'], env=env, capture_output=True, text=True, timeout=120)
    except subprocess.TimeoutExpired as e:
        (root / 'probe-manual.log').write_bytes((e.stdout or b'') + (e.stderr or b''))
        raise
    (root / 'probe-manual.log').write_text(manual.stdout + manual.stderr)
    print(manual.stdout, end='')
    if manual.returncode != 0:
        raise SystemExit('Manual panel probe failed')
PY
printf 'Private diagnostic output: %s\n' "$work"
