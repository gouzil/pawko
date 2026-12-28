#!/usr/bin/env python3
raise SystemExit("Legacy Android or Java path is paused during native migration.")
"""Isolated cross-client runner; pairing values exist only in private pipes and memory."""
import hashlib, json, os, pathlib, queue, re, shutil, signal, subprocess, sys, tempfile, threading, time

MAC_TAGS={'LOGIN_READY','MAIN_READY','RECEIVER_NO_LOCAL_TASK','RECEIVER_READY','TARGET_FIXTURE_SECOND_MATCH','PAIR_CONFIRMED','PAIR_REJECTED','MAC_HANDOFF_PENDING','TRANSFER_SUMMARY_OBSERVED','LOCAL_TRANSFER_GRANTED','TARGET_NSH_REVIEW_ZERO_WRITES','TARGET_NSH_CONFIRM_PRESSED','REMOTE_COMPLETION_OBSERVED','REMOTE_RECEIPT_UNCONFIRMED','EXEC_RECEIPT_OK','EXEC_RECEIPT_UNCONFIRMED','TEST_STOP'}
ANDROID_TAGS={'ANDROID_PAIR_CONFIRMED','ANDROID_REVERSE_COMPLETE','ANDROID_FORWARD_COMPLETE','ANDROID_NSH_REVIEW_ZERO_WRITES','ANDROID_NSH_CONFIRM_PRESSED','ANDROID_ORIGIN_COVER_MATCH','ANDROID_TRANSFER_SUMMARY_OBSERVED','ANDROID_REMOTE_WRITE_READBACK_OK','ANDROID_PRECONFIRM_ZERO_WRITE','ANDROID_HANDOFF_PENDING','ANDROID_REMOTE_COMPLETION_ZERO_WRITE','CROSS_CONTROL_FAIL','ANDROID_CROSS_COMPLETE'}
MAC_TAGS.update({'MAC_TRANSFER_ZERO_WRITES','MAC_PEER_REVIEW_REPORTED','MAC_TARGET_REVIEW_SUMMARY','MAC_LINK_BASELINE','MAC_LINK_DOWN','MAC_LINK_RESTORED','MAC_DISCONNECT_REQUEST_ACCEPTED','MAC_SOURCE_ZERO_WRITES','MAC_REVIEW_PRESERVED','MAC_SOURCE_ZERO_WRITES_AFTER'})
ANDROID_TAGS.update({'ANDROID_LINK_BASELINE','ANDROID_LINK_DOWN','ANDROID_LINK_RESTORED'})
FORWARD_REQUIRED={('MAC','MAC_HANDOFF_PENDING'),('MAC','TRANSFER_SUMMARY_OBSERVED'),('MAC','SYNTHETIC_MAC_SECOND_SHA256'),('MAC','REMOTE_COMPLETION_OBSERVED'),('ANDROID','ANDROID_PRECONFIRM_ZERO_WRITE'),('ANDROID','ANDROID_NSH_REVIEW_ZERO_WRITES'),('ANDROID','ANDROID_NSH_CONFIRM_PRESSED'),('ANDROID','ANDROID_REMOTE_WRITE_READBACK_OK')}
FAIL={'PAIR_REJECTED','REMOTE_RECEIPT_UNCONFIRMED','EXEC_RECEIPT_UNCONFIRMED','CROSS_CONTROL_FAIL','TEST_STOP','EARLY_LINK_EVENT'}
def classify(source,line):
    import re
    if source=='MAC':
        digest=re.fullmatch(r'SIGNAL (SYNTHETIC_MAC_SECOND_SHA256|SYNTHETIC_MAC_RESULT_FIRST_SHA256)=([0-9a-f]{64})',line.strip())
        if digest:return digest.group(1)+'='+digest.group(2)
        m=re.fullmatch(r'SIGNAL ([A-Z_]+)',line.strip())
        if not m and re.fullmatch(r'TEST_STOP [A-Z_]+ [A-Za-z]+(?: .*)?',line.strip()):return 'TEST_STOP'
        tags=MAC_TAGS
    elif source=='ANDROID':
        m=re.fullmatch(r'INSTRUMENTATION_(?:STATUS|RESULT): (?:stage|result)=([A-Z_]+)(?: [A-Za-z]+)?',line.strip())
        tags=ANDROID_TAGS
        if m and m.group(1).startswith('CROSS_CONTROL_FAIL_'):return 'CROSS_CONTROL_FAIL'
    else:return None
    return m.group(1) if m and m.group(1) in tags else None
class Evidence:
    def __init__(self,events,expected=None,reconnect_gate=None):self.events=events;self.seen=set();self.closed=set();self.expected=expected;self.reconnect_gate=reconnect_gate
    def observe(self,source,tag):
        if tag in FAIL:raise RuntimeError('client stopped at '+tag)
        if self.reconnect_gate is not None and tag in ('MAC_LINK_DOWN','MAC_LINK_RESTORED','ANDROID_LINK_DOWN','ANDROID_LINK_RESTORED'):
            if (source,source+'_LINK_BASELINE') not in self.seen:raise RuntimeError('link signal without baseline')
            self.reconnect_gate.observe(self.reconnect_gate.round,source,tag)
        if tag.startswith('SYNTHETIC_MAC_'):
            name,digest=tag.split('=',1)
            if source!='MAC' or self.expected is None or digest!=self.expected:raise RuntimeError('synthetic image mismatch')
            tag=name
        prerequisites={('MAC','TARGET_NSH_CONFIRM_PRESSED'):('MAC','TARGET_NSH_REVIEW_ZERO_WRITES'),('ANDROID','ANDROID_NSH_CONFIRM_PRESSED'):('ANDROID','ANDROID_NSH_REVIEW_ZERO_WRITES')}
        needed=prerequisites.get((source,tag))
        if needed is not None and needed not in self.seen:raise RuntimeError('confirmation before review evidence')
        if tag=='EOF':self.closed.add(source)
        else:self.seen.add((source,tag))
    def wait(self,required,seconds,verbose=True):
        deadline=time.monotonic()+seconds
        while not required<=self.seen:
            if any(source in self.closed and (source,tag) not in self.seen for source,tag in required):raise RuntimeError('client exited before required signal')
            remaining=deadline-time.monotonic()
            if remaining<=0:raise TimeoutError('missing required signal')
            try:source,tag=self.events.get(timeout=remaining)
            except queue.Empty:raise TimeoutError('missing required signal')
            if verbose:print(source,tag,flush=True)
            self.observe(source,tag)
    def flush(self):
        while True:
            try:source,tag=self.events.get_nowait()
            except queue.Empty:return
            print(source,tag,flush=True)
            self.observe(source,tag)
    def complete(self):
        return {('MAC','TRANSFER_SUMMARY_OBSERVED'),('MAC','SYNTHETIC_MAC_SECOND_SHA256'),('MAC','SYNTHETIC_MAC_RESULT_FIRST_SHA256'),('MAC','LOCAL_TRANSFER_GRANTED'),('MAC','TARGET_NSH_REVIEW_ZERO_WRITES'),('MAC','TARGET_NSH_CONFIRM_PRESSED'),('ANDROID','ANDROID_ORIGIN_COVER_MATCH'),('ANDROID','ANDROID_TRANSFER_SUMMARY_OBSERVED'),('MAC','REMOTE_COMPLETION_OBSERVED'),('ANDROID','ANDROID_PRECONFIRM_ZERO_WRITE'),('ANDROID','ANDROID_REMOTE_WRITE_READBACK_OK'),('ANDROID','ANDROID_REMOTE_COMPLETION_ZERO_WRITE'),('MAC','EXEC_RECEIPT_OK'),('ANDROID','ANDROID_CROSS_COMPLETE')}<=self.seen

class ReconnectGate:
    def __init__(self,round_id,deadline):
        if not re.fullmatch(r'[a-f0-9]{32}',round_id):raise ValueError('invalid round')
        self.round=round_id;self.deadline=deadline;self.state={'MAC':0,'ANDROID':0};self.released=False;self.armed=False
    def observe(self,round_id,source,tag):
        if round_id!=self.round or source not in self.state or not self.armed:raise RuntimeError('wrong round, source or phase')
        phase=self.state[source];expected=(source+'_LINK_DOWN',source+'_LINK_RESTORED')
        if phase>=2 or tag!=expected[phase]:raise RuntimeError('duplicate or out of order link signal')
        self.state[source]+=1
    def release(self,round_id,now,preconditions,send):
        if self.released or round_id!=self.round or now>=self.deadline or self.state!={'MAC':2,'ANDROID':2} or not preconditions:return False
        self.released=True;send((self.round+'\n').encode());return True

if sys.argv[1:]==['--self-test']:
    assert classify('MAC','SIGNAL PAIR_CONFIRMED')=='PAIR_CONFIRMED'
    assert classify('MAC','SIGNAL ANDROID_PAIR_CONFIRMED') is None
    assert classify('ANDROID','INSTRUMENTATION_STATUS: stage=ANDROID_PAIR_CONFIRMED')=='ANDROID_PAIR_CONFIRMED'
    assert classify('ANDROID','INSTRUMENTATION_STATUS: stage=XANDROID_PAIR_CONFIRMED') is None
    assert classify('ANDROID','INSTRUMENTATION_STATUS: stage=ANDROID_PAIR_CONFIRMED_EXTRA') is None
    assert classify('ANDROID','SIGNAL PAIR_CONFIRMED') is None
    assert ('MAC','EXEC_RECEIPT_OK') not in FORWARD_REQUIRED
    assert ('ANDROID','ANDROID_NSH_REVIEW_ZERO_WRITES') in FORWARD_REQUIRED
    q=queue.Queue(); expected='a'*64; ev=Evidence(q,expected)
    for item in [('ANDROID','ANDROID_PAIR_CONFIRMED'),('MAC','LOGIN_READY'),('MAC','LOGIN_READY'),('MAC','MAIN_READY'),('MAC','PAIR_CONFIRMED')]:q.put(item)
    ev.wait({('MAC','LOGIN_READY')},1,False);ev.wait({('MAC','MAIN_READY')},1,False);ev.wait({('ANDROID','ANDROID_PAIR_CONFIRMED'),('MAC','PAIR_CONFIRMED')},1,False)
    for item in [('MAC','TRANSFER_SUMMARY_OBSERVED'),('MAC','SYNTHETIC_MAC_SECOND_SHA256='+expected),('MAC','SYNTHETIC_MAC_RESULT_FIRST_SHA256='+expected),('MAC','LOCAL_TRANSFER_GRANTED'),('MAC','TARGET_NSH_REVIEW_ZERO_WRITES'),('MAC','TARGET_NSH_CONFIRM_PRESSED'),('ANDROID','ANDROID_ORIGIN_COVER_MATCH'),('ANDROID','ANDROID_TRANSFER_SUMMARY_OBSERVED'),('MAC','REMOTE_COMPLETION_OBSERVED'),('ANDROID','ANDROID_PRECONFIRM_ZERO_WRITE'),('ANDROID','ANDROID_REMOTE_WRITE_READBACK_OK'),('ANDROID','ANDROID_REMOTE_COMPLETION_ZERO_WRITE'),('ANDROID','ANDROID_CROSS_COMPLETE')]:q.put(item)
    ev.wait({('ANDROID','ANDROID_CROSS_COMPLETE')},1,False);assert not ev.complete()
    try:ev.wait({('MAC','EXEC_RECEIPT_OK')},0.01,False);raise AssertionError('missing receipt accepted')
    except TimeoutError:pass
    q.put(('MAC','EXEC_RECEIPT_OK'));ev.wait({('MAC','EXEC_RECEIPT_OK')},1,False);assert ev.complete()
    assert classify('MAC','SIGNAL SYNTHETIC_MAC_SECOND_SHA256='+expected)=='SYNTHETIC_MAC_SECOND_SHA256='+expected
    assert classify('ANDROID','SIGNAL SYNTHETIC_MAC_SECOND_SHA256='+expected) is None
    q=queue.Queue();q.put(('MAC','SYNTHETIC_MAC_SECOND_SHA256='+'b'*64))
    try:Evidence(q,expected).wait({('MAC','SYNTHETIC_MAC_SECOND_SHA256')},1,False);raise AssertionError('wrong fixture accepted')
    except RuntimeError:pass
    assert classify('MAC','SIGNAL RECEIVER_READY')=='RECEIVER_READY'
    assert classify('ANDROID','SIGNAL RECEIVER_READY') is None
    q=queue.Queue();reverse=Evidence(q,expected)
    for item in [('MAC','RECEIVER_READY'),('ANDROID','ANDROID_PAIR_CONFIRMED'),('MAC','RECEIVER_NO_LOCAL_TASK'),('MAC','PAIR_CONFIRMED')]:q.put(item)
    reverse.wait({('MAC','PAIR_CONFIRMED'),('ANDROID','ANDROID_PAIR_CONFIRMED')},1,False)
    reverse.wait({('MAC','RECEIVER_READY'),('MAC','RECEIVER_NO_LOCAL_TASK')},1,False)
    q.put(('MAC','TARGET_NSH_CONFIRM_PRESSED'))
    try:reverse.wait({('MAC','TARGET_NSH_REVIEW_ZERO_WRITES')},1,False);raise AssertionError('reverse missing review accepted')
    except RuntimeError:pass
    q=queue.Queue();q.put(('MAC','PAIR_REJECTED'))
    try:Evidence(q).wait({('MAC','PAIR_CONFIRMED')},1,False);raise AssertionError('rejection accepted')
    except RuntimeError:pass
    sent=[];round_id='a'*32;gate=ReconnectGate(round_id,100)
    assert not gate.release(round_id,1,True,sent.append) and not sent
    try:gate.observe(round_id,'MAC','MAC_LINK_RESTORED');raise AssertionError('out of order accepted')
    except RuntimeError:pass
    gate.armed=True
    try:gate.observe(round_id,'MAC','MAC_LINK_RESTORED');raise AssertionError('restore before disconnect accepted')
    except RuntimeError:pass
    for src,tag in [('MAC','MAC_LINK_DOWN'),('ANDROID','ANDROID_LINK_DOWN'),('ANDROID','ANDROID_LINK_RESTORED'),('MAC','MAC_LINK_RESTORED')]:gate.observe(round_id,src,tag)
    assert not gate.release('b'*32,1,True,sent.append) and not gate.release(round_id,100,True,sent.append) and not gate.release(round_id,1,False,sent.append) and not sent
    assert gate.release(round_id,2,True,sent.append) and not gate.release(round_id,3,True,sent.append) and len(sent)==1
    for bad in [(round_id,'MAC','MAC_LINK_RESTORED'),('b'*32,'ANDROID','ANDROID_LINK_DOWN')]:
        try:gate.observe(*bad);raise AssertionError('duplicate or wrong round accepted')
        except RuntimeError:pass
    q=queue.Queue();g=ReconnectGate(round_id,100);g.armed=True;ev=Evidence(q,expected,g)
    for item in [('MAC','MAC_LINK_BASELINE'),('ANDROID','ANDROID_LINK_BASELINE'),('ANDROID','ANDROID_LINK_DOWN'),('MAC','MAC_LINK_DOWN'),('MAC','MAC_LINK_RESTORED'),('ANDROID','ANDROID_LINK_RESTORED')]:q.put(item)
    ev.wait({('ANDROID','ANDROID_LINK_RESTORED'),('MAC','MAC_LINK_RESTORED')},1,False);assert g.state=={'MAC':2,'ANDROID':2}
    q=queue.Queue();g=ReconnectGate(round_id,100);g.armed=True;q.put(('ANDROID','ANDROID_LINK_DOWN'))
    try:Evidence(q,expected,g).wait({('ANDROID','ANDROID_LINK_DOWN')},1,False);raise AssertionError('missing baseline accepted')
    except RuntimeError:pass
    print('SIGNAL_REPLAY_PASS');sys.exit(0)
if len(sys.argv)!=4 or sys.argv[3] not in ('--forward','--reverse','--reconnect'): raise SystemExit('usage: runner MAC_APP SYNTHETIC_PHOTOS --forward|--reverse|--reconnect')
reconnect=sys.argv[3]=='--reconnect';forward_only=sys.argv[3] in ('--forward','--reconnect');reverse_only=sys.argv[3]=='--reverse'
app,photos=map(pathlib.Path,sys.argv[1:3]); serial='emulator-5598'; pkg='local.pawko.crosscontrol'
adb=['adb','-s',serial]; output=queue.Queue(); processes=[]; installed=False; reverse=False; fixture=False; work=None;interruption_armed=threading.Event()

def run(*args,**kw): return subprocess.run([*adb,*args],check=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,**kw)
def watch(name,stream):
    for line in iter(stream.readline,''):
        if name=='ANDROID' and re.fullmatch(r'INSTRUMENTATION_STATUS: evidence=stage=(?:accepted|preconfirm|afterconfirm|exit) state=(?:review|done|other|unknown) writes=(?:[0-9]+|unknown) readback=(?:true|false|unknown) second=(?:true|false|invalid|unknown) receipt=unknown',line.strip()):
            print('ANDROID_EVIDENCE '+line.strip().split('evidence=',1)[1],flush=True)
        failure=re.fullmatch(r'INSTRUMENTATION_RESULT: result=(CROSS_CONTROL_FAIL_[A-Z_]+) [A-Za-z]+',line.strip()) if name=='ANDROID' else None
        if failure:print('ANDROID_FAILURE_STAGE '+failure.group(1),flush=True)
        tag=classify(name,line)
        if reconnect and tag in ('MAC_LINK_DOWN','MAC_LINK_RESTORED','ANDROID_LINK_DOWN','ANDROID_LINK_RESTORED') and not interruption_armed.is_set():tag='EARLY_LINK_EVENT'
        if tag:output.put((name,tag))
    output.put((name,'EOF'))

def read_fifo(path,q):
    try:
        with open(path,'rb',buffering=0) as f:q.put(f.readline(256))
    except Exception as e:q.put(e)
def get(q,seconds):
    value=q.get(timeout=seconds)
    if isinstance(value,Exception):raise value
    if not value or len(value)>128:raise RuntimeError('invalid channel input')
    return value

def pipe_write(pipe,data):
    p=subprocess.Popen([*adb,'shell',f"run-as {pkg} sh -c 'cat > cross-probe/{pipe}'"],stdin=subprocess.PIPE,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL);processes.append(p)
    p.communicate(data,timeout=150)
    if p.returncode:raise RuntimeError('private input unavailable')
def pipe_read(pipe):
    p=subprocess.Popen([*adb,'shell',f"run-as {pkg} sh -c 'cat cross-probe/{pipe}'"],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL);processes.append(p)
    data,_=p.communicate(timeout=150)
    if p.returncode or not data or len(data)>128:raise RuntimeError('private output unavailable')
    return data
def mac_pipe_write(path,data):
    deadline=time.monotonic()+150
    while True:
        try:fd=os.open(path,os.O_WRONLY|os.O_NONBLOCK);break
        except OSError as e:
            if e.errno!=6 or time.monotonic()>=deadline:raise
            time.sleep(.05)
    try:
        if os.write(fd,data)!=len(data):raise RuntimeError('short FIFO write')
    finally:os.close(fd)
try:
    if subprocess.run(['lsof','-nP','-iTCP:42615'],stdout=subprocess.DEVNULL).returncode==0:raise RuntimeError('42615 occupied')
    if '42615' in run('reverse','--list',text=True).stdout:raise RuntimeError('reverse already present')
    if run('emu','avd','name',text=True).stdout.splitlines()[0].strip()!='pawko_nsh_test':raise RuntimeError('unexpected AVD')
    if run('emu','avd','path',text=True).stdout.splitlines()[0].strip()!=str(pathlib.Path.cwd()/'build/nsh-avd/pawko_nsh_test.avd'):raise RuntimeError('unexpected AVD directory')
    if 'package:' in subprocess.run([*adb,'shell','pm','path',pkg],capture_output=True,text=True).stdout:raise RuntimeError('test package already installed')
    if reverse_only:
        apk_hash=hashlib.sha256(pathlib.Path('build/nsh-cross-control/control.apk').read_bytes()).hexdigest()
        proof_path=pathlib.Path('build/nsh-cross-control/picker-proof-'+apk_hash+'.json')
        proof=json.loads(proof_path.read_text())
        expected={'apk':apk_hash,'first':hashlib.sha256((photos/'1.png').read_bytes()).hexdigest(),'second':hashlib.sha256((photos/'2.png').read_bytes()).hexdigest(),'result':'PICKER_FIXTURE_PASS'}
        if proof!=expected:raise RuntimeError('picker evidence missing or mismatched')
    fixture_path='/sdcard/Download/pawko-cross-fixture'
    if not forward_only and subprocess.run([*adb,'shell','test','-e',fixture_path],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL).returncode==0:raise RuntimeError('fixture directory already exists')
    if not forward_only:
        run('shell','mkdir',fixture_path);fixture=True
        run('push',str(photos/'1.png'),fixture_path+'/pawko-cross-01.png')
        run('push',str(photos/'2.png'),fixture_path+'/pawko-cross-02.png')
    run('install','build/nsh-cross-control/control.apk');installed=True
    run('shell',f"run-as {pkg} sh -c 'umask 077; mkdir cross-probe && mkfifo cross-probe/code cross-probe/sas cross-probe/decision cross-probe/start cross-probe/release cross-probe/completion'")
    modes=run('shell',f"run-as {pkg} sh -c 'stat -c %a cross-probe cross-probe/code cross-probe/sas cross-probe/decision cross-probe/start cross-probe/release cross-probe/completion'",text=True).stdout.split()
    if modes != ['700','600','600','600','600','600','600']:raise RuntimeError('private channel mode mismatch')
    run('reverse','--no-rebind','tcp:42615','tcp:42615');reverse=True
    work=pathlib.Path(tempfile.mkdtemp(prefix='pawko-cross-channel-'));os.chmod(work,0o700)
    for name in ('code','mac-sas','peer-sas','review','control'):os.mkfifo(work/name,0o600)
    values={name:queue.Queue() for name in ('code','mac-sas')}
    for name in values:threading.Thread(target=read_fifo,args=(work/name,values[name]),daemon=True).start()
    cover_hash=hashlib.sha256((photos/'2.png').read_bytes()).hexdigest()
    first_hash=hashlib.sha256((photos/'1.png').read_bytes()).hexdigest()
    round_id=os.urandom(16).hex();gate=ReconnectGate(round_id,time.monotonic()+540) if reconnect else None
    android_args=[*adb,'shell','am','instrument','-w','-e','mode','cross','-e','expected_cover',cover_hash,'-e','expected_first',first_hash,'-e','direction','forward' if forward_only else 'reverse']
    if reconnect:android_args+=['-e','reconnect','true','-e','round',round_id]
    android=subprocess.Popen([*android_args,pkg+'/pawko.CrossProbe'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,bufsize=1);processes.append(android)
    threading.Thread(target=watch,args=('ANDROID',android.stdout),daemon=True).start()
    env=os.environ.copy();env.update(PAWKO_TEST_CROSS_MODE='cross' if forward_only else 'receive',PAWKO_TEST_PHOTOS=str(photos),PAWKO_TEST_CODE_FIFO=str(work/'code'),PAWKO_TEST_SAS_FIFO=str(work/'mac-sas'),PAWKO_TEST_PEER_SAS_FIFO=str(work/'peer-sas'))
    if reconnect:env.update(PAWKO_TEST_CROSS_MODE='reconnect',PAWKO_TEST_ROUND=round_id,PAWKO_TEST_REVIEW_FIFO=str(work/'review'),PAWKO_TEST_CONTROL_FIFO=str(work/'control'))
    mac=subprocess.Popen([str(app/'Contents/MacOS/Pawko')],env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,bufsize=1,start_new_session=True);processes.append(mac)
    threading.Thread(target=watch,args=('MAC',mac.stdout),daemon=True).start()
    evidence=Evidence(output,cover_hash,gate)
    evidence.wait({('MAC','LOGIN_READY')},90);evidence.wait({('MAC','MAIN_READY')},90)
    code=get(values['code'],150);pipe_write('code',code);del code
    android_sas=pipe_read('sas');mac_sas=get(values['mac-sas'],150)
    match=android_sas.strip()==mac_sas.strip()
    with open(work/'peer-sas','wb',buffering=0) as f:f.write(android_sas)
    pipe_write('decision',b'allow\n' if match else b'deny\n');del android_sas,mac_sas
    if not match:raise RuntimeError('verification mismatch')
    evidence.wait({('MAC','PAIR_CONFIRMED'),('ANDROID','ANDROID_PAIR_CONFIRMED')},180)
    if reconnect:
        evidence.wait({('MAC','MAC_HANDOFF_PENDING'),('MAC','TRANSFER_SUMMARY_OBSERVED'),('MAC','MAC_TRANSFER_ZERO_WRITES'),('MAC','SYNTHETIC_MAC_SECOND_SHA256'),('ANDROID','ANDROID_PRECONFIRM_ZERO_WRITE'),('ANDROID','ANDROID_NSH_REVIEW_ZERO_WRITES')},260)
        mac_pipe_write(work/'review',('ANDROID_NSH_REVIEW_ZERO_WRITES '+round_id+'\n').encode())
        evidence.wait({('MAC','MAC_PEER_REVIEW_REPORTED'),('MAC','MAC_TARGET_REVIEW_SUMMARY'),('MAC','MAC_LINK_BASELINE'),('ANDROID','ANDROID_LINK_BASELINE')},150)
        gate.armed=True
        interruption_armed.set()
        mac_pipe_write(work/'control',('DISCONNECT '+round_id+'\n').encode())
        evidence.wait({('MAC','MAC_DISCONNECT_REQUEST_ACCEPTED'),('MAC','MAC_LINK_DOWN'),('ANDROID','ANDROID_LINK_DOWN')},180)
        evidence.wait({('MAC','MAC_LINK_RESTORED'),('ANDROID','ANDROID_LINK_RESTORED'),('MAC','MAC_SOURCE_ZERO_WRITES'),('MAC','MAC_REVIEW_PRESERVED')},180)
        if not gate.release(round_id,time.monotonic(),True,lambda token:pipe_write('release',token)):raise RuntimeError('release denied')
        evidence.wait({('ANDROID','ANDROID_NSH_CONFIRM_PRESSED'),('ANDROID','ANDROID_REMOTE_WRITE_READBACK_OK'),('MAC','REMOTE_COMPLETION_OBSERVED'),('MAC','MAC_SOURCE_ZERO_WRITES_AFTER')},260)
        pipe_write('completion',(round_id+'\n').encode())
        evidence.wait({('ANDROID','ANDROID_FORWARD_COMPLETE')},30)
        evidence.flush();print('RECONNECT_FORWARD_COMPLETE',flush=True)
    elif forward_only:
        evidence.wait(FORWARD_REQUIRED,300)
        evidence.wait({('ANDROID','ANDROID_FORWARD_COMPLETE')},30)
        evidence.flush();print('MAC_TO_ANDROID_SUMMARY_COMPLETE',flush=True)
    else:
        evidence.wait({('MAC','RECEIVER_NO_LOCAL_TASK'),('MAC','RECEIVER_READY')},150)
        pipe_write('start',b'go\n')
        evidence.wait({('ANDROID','ANDROID_ORIGIN_COVER_MATCH'),('ANDROID','ANDROID_HANDOFF_PENDING'),('ANDROID','ANDROID_TRANSFER_SUMMARY_OBSERVED'),('MAC','LOCAL_TRANSFER_GRANTED'),('MAC','TARGET_FIXTURE_SECOND_MATCH'),('MAC','TARGET_NSH_REVIEW_ZERO_WRITES'),('MAC','TARGET_NSH_CONFIRM_PRESSED')},300)
        evidence.wait({('MAC','EXEC_RECEIPT_OK'),('MAC','SYNTHETIC_MAC_RESULT_FIRST_SHA256'),('ANDROID','ANDROID_REMOTE_COMPLETION_ZERO_WRITE'),('ANDROID','ANDROID_REVERSE_COMPLETE')},300)
        evidence.flush();print('ANDROID_TO_MAC_SUMMARY_COMPLETE',flush=True)

except Exception as e:
    print('STOP',type(e).__name__,str(e),flush=True);sys.exit(1)
finally:
    for p in processes:
        if p.poll() is None:
            if 'mac' in locals() and p is mac:
                try:os.killpg(p.pid,signal.SIGTERM)
                except ProcessLookupError:pass
            else:p.terminate()
    for p in processes:
        try:p.wait(timeout=5)
        except subprocess.TimeoutExpired:p.kill();p.wait()
    if reverse:subprocess.run([*adb,'reverse','--remove','tcp:42615'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    if installed:subprocess.run([*adb,'uninstall',pkg],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    if fixture:
        subprocess.run([*adb,'shell','rm',fixture_path+'/pawko-cross-01.png',fixture_path+'/pawko-cross-02.png'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        subprocess.run([*adb,'shell','rmdir',fixture_path],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    if work is not None:shutil.rmtree(work)
