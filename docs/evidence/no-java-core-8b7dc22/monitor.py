import os, pathlib, subprocess, sys, time
root=pathlib.Path(__file__).resolve().parent
phase=sys.argv[1]
env={k:v for k,v in os.environ.items() if not any(word in k.upper() for word in ('JAVA','JDK','JRE','GRADLE')) and k not in ('CLASSPATH','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER','CARGO_BUILD_RUSTC_WRAPPER','CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER','RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS')}
env.update(PATH=str(root/'bin'),TMPDIR=str(root/'tmp'),CARGO_INCREMENTAL='0',RUSTDOC='/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustdoc',RUSTC='/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc',CARGO_TARGET_DIR=str(root/'target'))
assert all(not any(word in k.upper() for word in ('JAVA','JDK','JRE','GRADLE')) and k!='CLASSPATH' for k in env)
assert not any((root/'bin'/name).exists() for name in ('java','javac','jar','jarsigner','jcmd','jshell'))
commands={'native':['/usr/bin/make','native','NATIVE_TARGET='+str(root/'target')], 'native-test':['/usr/bin/make','native-test','NATIVE_TARGET='+str(root/'target')], 'features':['/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo','check','--offline','--locked','--manifest-path','shared/album/Cargo.toml','--all-features','--lib'], 'tree-default':['/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo','tree','--offline','--locked','--manifest-path','shared/album/Cargo.toml','--edges','normal,build'], 'tree-all':['/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo','tree','--offline','--locked','--manifest-path','shared/album/Cargo.toml','--edges','all','--all-features','--target','all'], 'tree':['/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo','tree','--offline','--locked','--manifest-path','shared/album/Cargo.toml','--edges','all','--all-features']}
seen={};start=time.monotonic();error=None
with (root/(phase+'.log')).open('wb') as out:
    child=subprocess.Popen(commands[phase],env=env,stdout=out,stderr=subprocess.STDOUT)
    while child.poll() is None:
        scan=subprocess.run(['/bin/ps','-axo','pid=,ppid=,comm='],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
        if scan.returncode: error='ps returned nonzero';break
        rows={}
        for line in scan.stdout.splitlines():
            cols=line.strip().split(None,2)
            if len(cols)==3:
                try: rows[int(cols[0])]=(int(cols[1]),cols[2])
                except ValueError: pass
        descendants={child.pid};changed=True
        while changed:
            before=len(descendants);descendants.update(pid for pid,(ppid,_) in rows.items() if ppid in descendants);changed=len(descendants)!=before
        for pid in descendants:
            if pid in rows:
                parent,comm=rows[pid];seen.setdefault((pid,parent,comm),round(time.monotonic()-start,3))
        time.sleep(.01)
    if error: child.terminate()
    rc=child.wait()
lines=[f'{phase}\t{t}\t{pid}\t{parent}\t{comm}' for (pid,parent,comm),t in seen.items()]
(root/(phase+'.processes')).write_text('\n'.join(sorted(lines))+'\n')
def is_java(line):
    import re
    path=line.split('\t')[-1].lower()
    name=path.rsplit('/',1)[-1].strip('()')
    parts=path.split('/')
    return bool(re.match(r'^(java|javac|jar|jarsigner|jcmd|jshell|jlink|jpackage|jmod|jdb|keytool|jvm|jni|gradle|kotlin)([0-9.]*)$',name)) or any(p in ('java','jdk','jre','javavirtualmachines') or p.endswith('.jdk') or p.startswith('openjdk') for p in parts)
java=[line for line in lines if is_java(line)]
print(f'{phase} exit={rc} observed_processes={len(seen)} java_matches={len(java)} elapsed_s={time.monotonic()-start:.2f} sampling_error={error}')
if java: print('\n'.join(java))
if error or rc or java: sys.exit(1)
