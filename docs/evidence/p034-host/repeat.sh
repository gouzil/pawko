#!/bin/bash
set -eu
mkdir -p build
R="$(/usr/bin/mktemp -d "$PWD/build/p034-host.XXXXXXXX")"
trap '/bin/rm -rf "$R"' EXIT
mkdir -p "$R/baseline"
git archive 4590f0a0e1d10af643df60e29f14588078a28da0 -- Makefile shared/album | /usr/bin/tar -xf - -C "$R"
git archive d266e16ca9c01a51008de14f26df6901886d748b -- Makefile shared/album | /usr/bin/tar -xf - -C "$R/baseline"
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
binary=str(root/'target'/'debug'/'examples'/'p08-isolated')
baseline_binary=str(root/'baseline-target'/'debug'/'examples'/'p08-isolated')
commands['baseline-example']=['/usr/bin/env','CARGO_TARGET_DIR='+str(root/'baseline-target'),cargo_path,'build','--offline','--locked','--manifest-path',str(root/'baseline'/'shared'/'album'/'Cargo.toml'),'--features','experimental-p08-fixture','--example','p08-isolated']
commands['example']=[cargo_path,'build',*base,'--features','experimental-p08-fixture','--example','p08-isolated']
commands['rollback-baseline']=[sys.executable,'shared/album/tests/p034_rollback_probe.py',baseline_binary,'baseline']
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
for phase in baseline-example example rollback-baseline rollback-current host-rebind host-recover gap staged cut restart relay outside refused native native-test features fixture-test
do
  /opt/homebrew/bin/python3 monitor.py "$phase"
  case "$phase" in
    rollback-baseline|rollback-current|host-rebind|host-recover|gap|staged|cut|restart|relay|refused) cat "$phase.log" ;;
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
