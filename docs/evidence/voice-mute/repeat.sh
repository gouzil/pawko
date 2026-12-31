#!/bin/bash
set -euo pipefail
mkdir -p build
R="$(/usr/bin/mktemp -d "$PWD/build/voice-mute.XXXXXXXX")"
trap '/bin/rm -rf "$R"' EXIT
export CARGO_NET_OFFLINE=true
ref=c0b486e0b5aa76034eb5b4a686fbf0b1515e2592
phases=(voice native native-test features all-tests tree-default tree isolation)
case "${1:-}" in
  --baseline) ref=3fb1c9e44d9fcd9bf9c91c81c9f337c6e7ce1387; phases=(voice) ;;
  "") ;;
  *) exit 2 ;;
esac
echo "snapshot=$ref"
git archive "$ref" -- Makefile shared/album | /usr/bin/tar -xf - -C "$R"
/bin/mkdir -m 700 "$R/bin" "$R/tmp"
for tool in /usr/bin/{ar,as,awk,cc,clang,env,ld,perl,ranlib,sed,strip,uname,xcrun} /bin/sh
do
  /bin/ln -s "$tool" "$R/bin/"
done
/opt/homebrew/bin/python3 - "$R" "${1:-}" <<'SETUP'
import pathlib, sys
source = pathlib.Path("docs/evidence/no-java-core-8b7dc22/monitor.py").read_text()
root = pathlib.Path(sys.argv[1])
if sys.argv[2] == "--baseline":
    # Append the original two-route probe to the archived test module.
    tests = pathlib.Path("docs/evidence/voice-mute/control.rs").read_text()
    file = root / "shared/album/src/voice_service.rs"
    original = file.read_text()
    file.write_text(original[:original.rindex("}")] + tests + "}\n")
extra = """cargo_path=str(pathlib.Path(env['RUSTC']).with_name('cargo'))
base=['--offline','--locked','--manifest-path','shared/album/Cargo.toml']
commands['voice']=[cargo_path,'test',*base,'--lib','voice_service::','--','--nocapture','--test-threads=1']
commands['all-tests']=[cargo_path,'test',*base,'--all-features','--lib']
commands['isolation']=[sys.executable,'isolation.py']"""
assert source.count('seen={}') == 1
(root / 'monitor.py').write_text(source.replace('seen={}', extra + '\nseen={}'))
(root / "isolation.py").write_text("""
from pathlib import Path
import re
for phase in ['tree-default','tree']:
    tree = Path(phase+'.log').read_text()
    assert tree.strip() and not re.search('java|jni|jvm|jdk|gradle|kotlin', tree, re.I)
    print(phase, 'dependency_lines=',len(tree.splitlines()), 'java_markers=0')
markers = [b'VOICE_MUTE', b'VOICE_BASELINE', b'memory-ordered', b'memory-indexed', b'DurableMemory']
for ext in ['rlib','dylib','a']:
    lib = next(Path('target/debug').glob('lib*_album.'+ext))
    data = lib.read_bytes()
    assert not any(marker in data for marker in markers)
    print(lib.name, 'absent_markers=',len(markers))
assert any(b'VOICE_MUTE' in p.read_bytes() for p in Path('target/debug/deps').glob('*_album-*') if p.suffix == '')
print('test_binary_positive=1')
""")
SETUP
cd "$R"
for phase in "${phases[@]}"
do
  /opt/homebrew/bin/python3 monitor.py "$phase" || {
    /usr/bin/tail -n 24 "$phase.log"
    exit 1
  }
  case "$phase" in
    voice) /usr/bin/grep -E 'VOICE_(BASELINE|MUTE) ' "$phase.log" ;;
    isolation) /bin/cat "$phase.log" ;;
  esac
  case "$phase" in
    voice|native-test|all-tests) /usr/bin/grep '^test result: ok\.' "$phase.log" ;;
  esac
done
