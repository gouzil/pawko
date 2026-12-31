#!/bin/bash
set -euo pipefail
mkdir -p build
R="$(/usr/bin/mktemp -d "$PWD/build/p034-writer.XXXXXXXX")"
trap '/bin/rm -rf "$R"' EXIT
mkdir -p "$R/baseline"
snapshot=0c7b0d20adb8de9f4fe03eda51c9b8a5eb102e5a
base=5a4893c7dd7ef4fa8bc661c4c47d9f87c8dfd660
mode="${1:-}"
case "$mode" in
  --album-control) snapshot=63e5a6ef1a2fc7a08ad604425c0f61c899229775; base=c3dc68368783407a6c24e4c9820f44b4b91f447d ;;
  --album-combined) snapshot=a08a3e6c897757bf4ed8973784f13f8e4fa9d444; base=b2600c282ca9e9d85a74743f68e4fcb58fcfd15e ;;
  --album-baseline)
    case "${2:-}" in
      9992965|c0b486e|c3dc683) snapshot="$(git rev-parse "$2^{commit}")"; base=63e5a6ef1a2fc7a08ad604425c0f61c899229775 ;;
      *) exit 2 ;;
    esac ;;
  "") ;;
  *) exit 2 ;;
esac
echo "snapshot=$snapshot"
git archive "$snapshot" -- Makefile shared/album docs/evidence/no-java-core-8b7dc22/monitor.py | /usr/bin/tar -xf - -C "$R"
git archive "$base" -- Makefile shared/album | /usr/bin/tar -xf - -C "$R/baseline"
/bin/mkdir -m 700 "$R/bin" "$R/tmp"
for tool in /usr/bin/{ar,as,awk,cc,clang,env,ld,perl,ranlib,sed,strip,uname,xcrun} /bin/sh
do
  /bin/ln -s "$tool" "$R/bin/"
done
/opt/homebrew/bin/python3 - "$R" "$mode" <<'SETUP'
import pathlib, sys
mode = sys.argv[2]
if mode == "--album-baseline":
    module=pathlib.Path(sys.argv[1])/"shared/album/src/task.rs"
    original=module.read_text()
    probe=pathlib.Path("docs/evidence/album-pause/probe.txt").read_text()
    module.write_text(original[:original.rindex("}")]+probe+"}\n")
source = (pathlib.Path(sys.argv[1]) / "docs/evidence/no-java-core-8b7dc22/monitor.py").read_text()
audit = """import pathlib, subprocess, sys
root=pathlib.Path.cwd()
cargo=sys.argv[1]
for features in ([], ['--features','experimental-p08-fixture']):
    def tree(prefix):
        path=prefix/'shared/album/Cargo.toml'
        data=subprocess.check_output([cargo,'tree','--offline','--locked','--manifest-path',str(path),
                                      '--edges','normal,build',*features])
        return data.replace(str(prefix).encode(), b'<root>')
    assert tree(root)==tree(root/'baseline')
    if len(sys.argv)>2 and (b'java' in tree(root).lower() or b'jni' in tree(root).lower()):
        raise AssertionError("unexpected Java dependency")
if len(sys.argv)>2:
    assert any(b'ALBUM_CONTROL' in p.read_bytes() for p in pathlib.Path("target/debug/deps").glob("*_album-*") if not p.suffix)
    print("ALBUM_ISOLATION test_binary_positive=1 dependency_java_markers=0")
for ext in ('rlib','dylib','a'):
    data=(root/'target/debug'/('libpawko_album.'+ext)).read_bytes()
    for marker in (b'recover-agent',b'P034_HOST_INSTALL',b'switch_submitted_agent',b'P034 exports ',b'P034_HOST_ROOT',b'pawko-p08-writer-lock-'):
        assert marker not in data, ext
    if len(sys.argv)>2: assert b'ALBUM_CONTROL' not in data and b'continue_synthetic_voice' not in data
print("locked_tree_matches_baseline=default,fixture default_artifacts=3 fixture_markers_absent=6")
"""
extra = """cargo_path=str(pathlib.Path(env['RUSTC']).with_name('cargo'))
base=['--offline','--locked','--manifest-path','shared/album/Cargo.toml']
binary=str(root/'target'/'debug'/'examples'/'p08-isolated')
baseline_binary=str(root/'baseline-target'/'debug'/'examples'/'p08-isolated')
commands['baseline-example']=['/usr/bin/env','CARGO_TARGET_DIR='+str(root/'baseline-target'),cargo_path,'build','--offline','--locked','--manifest-path',str(root/'baseline'/'shared'/'album'/'Cargo.toml'),'--features','experimental-p08-fixture','--example','p08-isolated']
commands['example']=[cargo_path,'build',*base,'--features','experimental-p08-fixture','--example','p08-isolated']
commands['before']=[sys.executable,'shared/album/tests/p034_restart.py',baseline_binary,'--writer-before']
commands['submitted']=[sys.executable,'shared/album/tests/p034_restart.py',binary,'--submitted']
commands['writer']=[sys.executable,'shared/album/tests/p034_restart.py',binary,'--writer']
commands['rollback-current']=[sys.executable,'shared/album/tests/p034_rollback_probe.py',binary,'current']
commands['host-rebind']=[sys.executable,'shared/album/tests/p034_restart.py',binary,'--host-rebind']
commands['host-recover']=[sys.executable,'shared/album/tests/p034_restart.py',binary,'--host-recover']
commands['gap']=[sys.executable,'shared/album/tests/p034_restart.py',binary,'--agent-rebind']
commands['staged']=[sys.executable,'shared/album/tests/p034_restart.py',binary,'--agent-staged']
commands['cut']=[sys.executable,'shared/album/tests/p034_restart.py',binary,'--interrupt']
commands['restart']=[sys.executable,'shared/album/tests/p034_restart.py',binary]
commands['relay']=[sys.executable,str(root/'redact.py'),'shared/album/tests/p034_relay.py',binary]
commands['outside']=[sys.executable,'shared/album/tests/p08_host.py',binary]
commands['refused']=[sys.executable,'shared/album/tests/p08_refusal.py',binary]
commands['fixture-test']=[cargo_path,'test',*base,'--features','experimental-p08-fixture','--lib','--','--test-threads=1']
commands['default-example']=[cargo_path,'build',*base,'--example','p08-isolated']
commands['release-example']=[cargo_path,'check',*base,'--release','--features','experimental-p08-fixture','--example','p08-isolated']"""
extra += "\ncommands['boundary']=[sys.executable,'audit.py',cargo_path]"
(pathlib.Path(sys.argv[1]) / 'audit.py').write_text(audit)
if mode.startswith("--album-"):
    extra += "\ncommands['album']=[cargo_path,'test',*base,'--lib','album_pause','--','--nocapture','--test-threads=1']"
    extra += "\ncommands['d07']=[cargo_path,'test',*base,'--lib','d07_lost_receipt','--','--nocapture','--test-threads=1']"
    extra += "\ncommands['boundary'].append('control')"
assert source.count('seen={}') == 1
(pathlib.Path(sys.argv[1]) / 'monitor.py').write_text(source.replace('seen={}', extra + '\nseen={}'))
SETUP
cat > "$R/redact.py" <<'REDACT'
import sys, io, runpy, contextlib
sys.argv=sys.argv[1:]
with contextlib.redirect_stdout(io.StringIO()) as out:
    runpy.run_path(sys.argv[0],run_name='__main__')
log=out.getvalue().splitlines()
assert len([l for l in log if l.startswith('pid ')])==41
assert 'independent roles passed' in log[-1]
print(log[-1])
REDACT
cd "$R"
if [[ "$mode" == --album-baseline ]]; then
  if /opt/homebrew/bin/python3 monitor.py album; then exit 1; fi
  if [[ "$snapshot" == 9992965* ]]; then
    /usr/bin/sed -n 's/^.*LEGACY_TASK //p' album.log > legacy.json
    /usr/bin/cmp legacy.json baseline/shared/album/tests/fixtures/album-running.json
    echo "legacy_checkpoint_bytes_match=1"
  fi
  /usr/bin/grep -F "ALBUM_BASE state=Running queue=Some(0) direct=Written writes=1" album.log
  /usr/bin/grep -F "test result: FAILED." album.log
  exit 1
fi
phases=(baseline-example before example writer submitted rollback-current host-rebind host-recover gap staged cut restart relay outside refused native boundary native-test features fixture-test)
if [[ "$mode" == --album-control ]]; then
  phases=(album d07 example writer submitted rollback-current host-rebind host-recover gap staged cut restart relay native boundary native-test features fixture-test)
fi
if [[ "$mode" == --album-combined ]]; then
  phases=(album d07 example native boundary native-test features fixture-test)
fi
for phase in "${phases[@]}"
do
  /opt/homebrew/bin/python3 monitor.py "$phase" || {
    echo "phase failed: $phase" >&2
    exit 1
  }
  case "$phase" in
    album|d07) /usr/bin/grep -E 'ALBUM_CONTROL |ALBUM_COMBINED |D07 |^test result: ok' "$phase.log" ;;
    before|writer|submitted|boundary|rollback-current|host-rebind|host-recover|gap|staged|cut|restart|relay|refused) cat "$phase.log" ;;
    outside) /usr/bin/grep -E '^case |^P08 external scenarios passed' "$phase.log" ;;
    native-test|fixture-test) /usr/bin/grep '^test result: ok\.' "$phase.log" | /usr/bin/sed -E 's/^(test result: ok\..*finished in [0-9.]+s).*/\1/' ;;
  esac
done
for phase in default-example release-example
do
  if /opt/homebrew/bin/python3 monitor.py "$phase"; then exit 1; fi
  if [ "$phase" = default-example ]; then
    /usr/bin/grep -F 'requires the features:' "$phase.log"
  else
    /usr/bin/grep -F 'synthetic hosts require a debug build' "$phase.log"
  fi
done
