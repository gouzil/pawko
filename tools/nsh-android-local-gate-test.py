#!/usr/bin/env python3
raise SystemExit("Legacy Android or Java path is paused during native migration.")
"""Exercise the test APK through its private FIFO, without network or peer signals."""
import os, queue, subprocess, sys, threading

serial=sys.argv[1]; pkg='local.pawko.crosscontrol'; adb=['adb','-s',serial]
apk='build/nsh-cross-control/control.apk'; round_id='0123456789abcdef0123456789abcdef'
def run(*args): return subprocess.run([*adb,*args],check=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
for scenario in ('none','wrong','closed','revoke','switch','ok'):
    run('install',apk)
    proc=None
    try:
        run('shell',f"run-as {pkg} sh -c 'umask 077; mkdir cross-probe && mkfifo cross-probe/release cross-probe/completion'")
        modes=run('shell',f"run-as {pkg} sh -c 'stat -c %a cross-probe cross-probe/release cross-probe/completion'").stdout.decode().split()
        if modes!=['700','600','600']:raise RuntimeError('incorrect channel permissions')
        proc=subprocess.Popen([*adb,'shell','am','instrument','-w','-e','mode','localgate','-e','scenario',scenario,'-e','round',round_id,pkg+'/pawko.CrossProbe'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,bufsize=1)
        lines=queue.Queue()
        def reader():
            for line in proc.stdout: lines.put(line)
            lines.put(None)
        threading.Thread(target=reader,daemon=True).start()
        seen=[]
        def wait_for(marker):
            while True:
                line=lines.get(timeout=45)
                if line is None:raise RuntimeError('test process exited before '+marker+': '+''.join(seen))
                seen.append(line)
                if marker in line:return
        wait_for('stage=LOCAL_GATE_READY')
        if scenario in ('revoke','switch'):wait_for('stage=LOCAL_GATE_CHANGED')
        if scenario!='none':
            payload=b'' if scenario=='closed' else ((('1'*32) if scenario=='wrong' else round_id)+'\n').encode()
            if scenario=='ok':payload+=payload
            writer=subprocess.run([*adb,'shell',f"run-as {pkg} sh -c 'cat > cross-probe/release'"],input=payload,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,timeout=10)
            if writer.returncode:raise RuntimeError('private FIFO writer failed')
        if scenario=='ok':
            wait_for('stage=LOCAL_GATE_WRITTEN')
            writer=subprocess.run([*adb,'shell',f"run-as {pkg} sh -c 'cat > cross-probe/completion'"],input=(round_id+'\n').encode(),stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,timeout=10)
            if writer.returncode:raise RuntimeError('completion barrier unavailable')
        wait_for('result=LOCAL_GATE_PASS')
        proc.wait(timeout=10)
        proof=next((line.strip() for line in seen if 'local_gate=' in line),'')
        if not proof:raise RuntimeError('missing evidence')
        print(proof,flush=True)
    finally:
        if proc is not None and proc.poll() is None:proc.terminate();proc.wait(timeout=5)
        run('uninstall',pkg)
print('LOCAL_GATE_PROCESS_PASS')
