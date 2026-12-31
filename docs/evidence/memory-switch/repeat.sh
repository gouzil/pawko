#!/bin/bash
set -eu
mkdir -p build
R="$(/usr/bin/mktemp -d "$PWD/build/memory-switch.XXXXXXXX")"
trap '/bin/rm -rf "$R"' EXIT
git archive eb328f4c10eb6cb52a607db33e2e266163f94845 -- Makefile shared/album | /usr/bin/tar -xf - -C "$R"
/bin/mkdir -m 700 "$R/bin" "$R/tmp"
for tool in /usr/bin/{ar,as,awk,cc,clang,env,ld,perl,ranlib,sed,strip,uname,xcrun} /bin/sh
do
  /bin/ln -s "$tool" "$R/bin/"
done
/opt/homebrew/bin/python3 - "$R" <<'SETUP'
import pathlib, sys
root = pathlib.Path(sys.argv[1])
source = pathlib.Path("docs/evidence/no-java-core-8b7dc22/monitor.py").read_text()
lib = str(root / 'target/debug/libpawko_album.dylib')
rlib = str(root / 'target/debug/libpawko_album.rlib')
isolation = '''import pathlib, sys
markers = [b"memory-ordered", b"memory-indexed", b"DurableMemory", b"AnchorStore", b"MemoryStatus"]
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
for phase in memory native isolation native-test memory-feature features deps-compare
do
  /opt/homebrew/bin/python3 monitor.py "$phase"
  case "$phase" in
    memory) /usr/bin/grep 'MEMORY_SWITCH ' "$phase.log" || true; /usr/bin/grep '^test result: ok\.' "$phase.log" | /usr/bin/sed -E 's/^(test result: ok\..*finished in [0-9.]+s).*/\1/' ;;
    native-test|memory-feature) /usr/bin/grep '^test result: ok\.' "$phase.log" | /usr/bin/sed -E 's/^(test result: ok\..*finished in [0-9.]+s).*/\1/' ;;
    isolation) /usr/bin/grep 'MEMORY_ISOLATION ' "$phase.log" || true ;;
    deps-compare) /usr/bin/grep 'MEMORY_DEPS ' "$phase.log" || true ;;
  esac
done
