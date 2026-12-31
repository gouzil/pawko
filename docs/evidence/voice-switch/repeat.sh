#!/bin/bash
set -eu
mkdir -p build
R="$(/usr/bin/mktemp -d "$PWD/build/voice-switch.XXXXXXXX")"
trap '/bin/rm -rf "$R"' EXIT
git archive 1d0f9842488b823beba2bb2afdfb3970fc2f5c93 -- Makefile shared/album | /usr/bin/tar -xf - -C "$R"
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
commands['voice']=[cargo_path,'test',*base,'--lib','voice_service','--','--nocapture','--test-threads=1']"""
assert source.count('seen={}') == 1
(pathlib.Path(sys.argv[1]) / 'monitor.py').write_text(source.replace('seen={}', extra + '\nseen={}'))
SETUP
cd "$R"
for phase in voice native native-test features
do
  /opt/homebrew/bin/python3 monitor.py "$phase"
  case "$phase" in
    voice) /usr/bin/grep 'VOICE_SWITCH ' "$phase.log" || true; /usr/bin/grep '^test result: ok\.' "$phase.log" | /usr/bin/sed -E 's/^(test result: ok\..*finished in [0-9.]+s).*/\1/' ;;
    native-test) /usr/bin/grep '^test result: ok\.' "$phase.log" | /usr/bin/sed -E 's/^(test result: ok\..*finished in [0-9.]+s).*/\1/' ;;
  esac
done
