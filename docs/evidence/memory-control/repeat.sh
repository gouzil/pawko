#!/bin/bash
set -euo pipefail
mkdir -p build
R="$(/usr/bin/mktemp -d "$PWD/build/memory-control.XXXXXXXX")"
trap '/bin/rm -rf "$R"' EXIT
export CARGO_NET_OFFLINE=true
ref=59dd9d53284faf1076ff11eafec2e8bd1b994cec
phases=(memory native isolation native-test memory-feature features deps-compare)
case "${1:-}" in
  --baseline) ref=58f2b566bab19e23115d9bd66631111f674834f2; phases=(memory) ;;
  "") ;;
  *) exit 2 ;;
esac
git archive "$ref" -- Makefile shared/album | /usr/bin/tar -xf - -C "$R"
/bin/mkdir -m 700 "$R/bin" "$R/tmp"
for tool in /usr/bin/{ar,as,awk,cc,clang,env,ld,perl,ranlib,sed,strip,uname,xcrun} /bin/sh
do
  /bin/ln -s "$tool" "$R/bin/"
done
/opt/homebrew/bin/python3 - "$R" "${1:-}" <<'SETUP'
import pathlib, sys
root = pathlib.Path(sys.argv[1])
if sys.argv[2] == "--baseline":
    file = root / "shared/album/src/memory/durable.rs"
    original = file.read_text()
    probe = pathlib.Path("docs/evidence/memory-control/first-failure.txt").read_text().split("existing durable tests module\n")[1]
    file.write_text(original[:original.rindex("}")] + probe + "}\n")
source = pathlib.Path("docs/evidence/no-java-core-8b7dc22/monitor.py").read_text()
lib = str(root / 'target/debug/libpawko_album.dylib')
rlib = str(root / 'target/debug/libpawko_album.rlib')
isolation = '''import pathlib, sys
markers = [b"memory-ordered", b"memory-indexed", b"DurableMemory", b"AnchorStore", b"MemoryStatus", b"CommitPolicy"]
paths = sys.argv[1:]
for path in paths:
    data = pathlib.Path(path).read_bytes()
    for marker in markers:
        if marker in data:
            print("MEMORY_ISOLATION marker=%s artifact=%s" % (marker.decode(), pathlib.Path(path).name))
            sys.exit(1)
print("MEMORY_ISOLATION default_artifacts=%d markers_absent=%d" % (len(paths), len(markers)))
'''
deps_shell = '''set -eu
cargo="${RUSTC%/*}/cargo"
base="--offline --locked --manifest-path shared/album/Cargo.toml --edges normal,build"
"$cargo" tree $base > default.tree
"$cargo" tree $base --features experimental-memory > feature.tree
if /usr/bin/grep -Ei '(java|jni|jvm|jdk|gradle|kotlin)' default.tree feature.tree; then
  exit 1
fi
echo "MEMORY_DEPS java_markers=0"
if [ "$(/bin/cat default.tree)" = "$(/bin/cat feature.tree)" ]; then
  echo "MEMORY_DEPS default_equals_experimental_memory=1"
else
  echo "MEMORY_DEPS default_equals_experimental_memory=0"
  exit 1
fi
'''
extra = (
    "cargo_path=str(pathlib.Path(env['RUSTC']).with_name('cargo'))\n"
    "base=['--offline','--locked','--manifest-path','shared/album/Cargo.toml']\n"
    "commands['memory']=[cargo_path,'test',*base,'--lib','memory::','--','--nocapture','--test-threads=1']\n"
    "commands['memory-feature']=[cargo_path,'test',*base,'--features','experimental-memory','--lib','memory::','--','--nocapture','--test-threads=1']\n"
    "commands['deps-compare']=['/bin/sh','-c'," + repr(deps_shell) + "]\n"
    "commands['isolation']=['/opt/homebrew/bin/python3','-c'," + repr(isolation) + "," + repr(lib) + "," + repr(rlib) + "]"
)
assert source.count('seen={}') == 1
(pathlib.Path(sys.argv[1]) / 'monitor.py').write_text(source.replace('seen={}', extra + '\nseen={}'))
SETUP
cd "$R"
for phase in "${phases[@]}"
do
  /opt/homebrew/bin/python3 monitor.py "$phase" || {
    /usr/bin/grep 'BASELINE ' "$phase.log" || true
    /usr/bin/tail -n 12 "$phase.log"
    exit 1
  }
  case "$phase" in
    memory) /usr/bin/grep 'MEMORY_SWITCH ' "$phase.log" || true; /usr/bin/grep '^test result: ok\.' "$phase.log" | /usr/bin/sed -E 's/^(test result: ok\..*finished in [0-9.]+s).*/\1/' ;;
    native-test|memory-feature) /usr/bin/grep '^test result: ok\.' "$phase.log" | /usr/bin/sed -E 's/^(test result: ok\..*finished in [0-9.]+s).*/\1/' ;;
    isolation) /usr/bin/grep 'MEMORY_ISOLATION ' "$phase.log" || true ;;
    deps-compare) /usr/bin/grep 'MEMORY_DEPS ' "$phase.log" || true ;;
  esac
done
