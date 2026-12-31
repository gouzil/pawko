set -eu
mkdir -p build
BASE=$PWD
D="$BASE/docs/evidence/p09-host-recheck"
R0="$(/usr/bin/mktemp -d "$PWD/build/p09-host.XXXXXXXX")"
cp "$D/mixed.py" "$D/decision.py" "$R0/"
for role in old new; do
  R="$R0/$role"
  if [ "$role" = old ]; then ref=fbd0e943defa216902f3ce5cce528ebc4b3806b8; else ref=543df7ddbb01296269c3633531d3f2144cdd582b; fi
  /bin/mkdir -m 700 "$R"
  git archive "$ref" -- Makefile shared/album | /usr/bin/tar -xf - -C "$R"
/bin/mkdir -m 700 "$R/bin" "$R/tmp"
for tool in /usr/bin/{ar,as,awk,cc,clang,env,ld,perl,ranlib,sed,strip,uname,xcrun} /bin/sh
do
  /bin/ln -s "$tool" "$R/bin/"
done
/opt/homebrew/bin/python3 - "$R" <<'SETUP'
import pathlib, sys
source = pathlib.Path("docs/evidence/no-java-core-8b7dc22/monitor.py").read_text()
extra = '''cargo_path=str(pathlib.Path(env['RUSTC']).with_name('cargo'))
base=['--offline','--locked','--manifest-path','shared/album/Cargo.toml']
commands['p09']=[cargo_path,'test',*base,'--lib','supervisor::tests::business::upgrade::p09','--','--nocapture','--test-threads=1']
commands['prior']=[cargo_path,'test',*base,'--lib','guarded_provider','--','--nocapture','--test-threads=1']
commands['example']=[cargo_path,'build',*base,'--features','experimental-p08-fixture','--example','p08-isolated']
commands['relay']=[sys.executable,'shared/album/tests/p034_relay.py',str(root/'target'/'debug'/'examples'/'p08-isolated')]
commands['outside']=[sys.executable,'shared/album/tests/p08_host.py',str(root/'target'/'debug'/'examples'/'p08-isolated')]
commands['mixed']=[sys.executable,str(root.parent/'mixed.py'),str(root.parent/'old'/'target/debug/examples/p08-isolated'),str(root/'target/debug/examples/p08-isolated')]
commands['decision']=[sys.executable,str(root.parent/'decision.py'),str(root.parent/'old'/'target/debug/examples/p08-isolated'),str(root/'target/debug/examples/p08-isolated')]
commands['fence']=[cargo_path,'test',*base,'--lib','both_launch_checks_fail','--','--nocapture','--test-threads=1']
commands['revoke']=[cargo_path,'test',*base,'--lib','synthetic_authority_gates_encrypted','--','--nocapture','--test-threads=1']
commands['fixture-test']=[cargo_path,'test',*base,'--features','experimental-p08-fixture','--lib','--','--test-threads=1']
commands['default-example']=[cargo_path,'build',*base,'--example','p08-isolated']
commands['release-example']=[cargo_path,'check',*base,'--release','--features','experimental-p08-fixture','--example','p08-isolated']'''
assert source.count('seen={}') == 1
(pathlib.Path(sys.argv[1]) / 'monitor.py').write_text(source.replace('seen={}', extra + '\nseen={}'))
SETUP

  if [ "$role" = old ]; then
    cases="example relay outside revoke prior native-test"
  else
    cases="native native-test example relay outside p09 prior fence revoke features fixture-test mixed decision"
  fi
  (
    cd "$R"
    for phase in $cases; do
      /opt/homebrew/bin/python3 "$R/monitor.py" "$phase"
    done
    [ "$role" = new ] || exit 0
    for phase in default-example release-example; do
      if /opt/homebrew/bin/python3 "$R/monitor.py" "$phase"; then exit 1; fi
      /usr/bin/tail -n 5 "$R/$phase.log"
    done
  )
done
