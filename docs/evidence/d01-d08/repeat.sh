#!/bin/bash
set -eu
mkdir -p build
R="$(/usr/bin/mktemp -d "$PWD/build/d01-d08.XXXXXXXX")"
trap '/bin/rm -rf "$R"' EXIT
git archive 68f5a8455bf403fcd64c9ced621944a0adea6485 -- Makefile shared/album | /usr/bin/tar -xf - -C "$R"
/bin/mkdir -m 700 "$R/bin" "$R/tmp"
for tool in /usr/bin/{ar,as,awk,cc,clang,env,ld,perl,ranlib,sed,strip,uname,xcrun} /bin/sh
do
  /bin/ln -s "$tool" "$R/bin/"
done
/opt/homebrew/bin/python3 - "$R" <<'SETUP'
import pathlib, sys
source = pathlib.Path("docs/evidence/no-java-core-8b7dc22/monitor.py").read_text()
extra = """cargo_path=str(pathlib.Path(env['RUSTC']).with_name('cargo'))
base=['--offline','--locked','--manifest-path','shared/album/Cargo.toml']
commands['d']=[cargo_path,'test',*base,'--lib','d_scenarios','--','--nocapture','--test-threads=1']
commands['fixture-test']=[cargo_path,'test',*base,'--features','experimental-p08-fixture','--lib','--','--test-threads=1']
commands['default-example']=[cargo_path,'build',*base,'--example','p08-isolated']
commands['release-example']=[cargo_path,'check',*base,'--release','--features','experimental-p08-fixture','--example','p08-isolated']"""
assert source.count('seen={}') == 1
(pathlib.Path(sys.argv[1]) / 'monitor.py').write_text(source.replace('seen={}', extra + '\nseen={}'))
SETUP
cd "$R"
for phase in d native native-test features fixture-test
do
  /opt/homebrew/bin/python3 monitor.py "$phase"
  case "$phase" in
    d) /usr/bin/grep -E 'D0[1-8] ' "$phase.log" || true; /usr/bin/grep '^test result: ok\.' "$phase.log" | /usr/bin/sed -E 's/^(test result: ok\..*finished in [0-9.]+s).*/\1/' ;;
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
