"""Disposable offline builder process for one synthetic queued revision."""
import argparse, hashlib, json, os, socket, subprocess
from pathlib import Path
p=argparse.ArgumentParser(); p.add_argument('--job',type=Path,required=True); p.add_argument('--root',type=Path,required=True); a=p.parse_args()
sockpath=a.job/'builder.sock'
with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as server:
    server.bind(str(sockpath)); os.chmod(sockpath,0o600); server.listen(4)
    print('BUILDER_READY pid='+str(os.getpid()),flush=True)
    while True:
        conn,_=server.accept()
        with conn:
            data=b''
            while not data.endswith(b'\n') and len(data)<4096:
                part=conn.recv(4096)
                if not part: break
                data+=part
            request=json.loads(data)
            if request=={'op':'health'}:
                conn.sendall(b'{"ready":true}\n'); continue
            assert set(request)=={'op','id','base_sha256'} and request['op']=='build' and request['id']=='offline-revision'
            claimed=json.loads((a.job/'model-request.json').read_text())
            assert claimed['base']['sha256']==request['base_sha256'] and claimed['base']['build']==1
            assert claimed['prompt']=='保留原分账成员、总额、默认权重和现有输入，新增一个滑杆，用户操作时将所有成员的权重设置为相同数值。'
            record=a.job/'model.json'; assert hashlib.sha256(record.read_bytes()).hexdigest()=='ed57ada7eab3fb1e75329bbaf758ab44d46110990d5cbaa641cebef8cbeac2dd'
            source=a.job/'source'; output=a.job/'built'; output.mkdir(); output.chmod(0o777)
            subprocess.run(['/usr/bin/python3',str(a.root/'personal/evidence/task-7acb4500b313/compile_revision.py'),str(record),str(source)],check=True)
            mounts=[f'type=bind,src={source},dst=/input,readonly',f'type=bind,src={output},dst=/output']
            cmd=['/Users/gouzi/.local/bin/docker','run','--rm','--pull=never','--network','none','--read-only','--cap-drop','ALL','--security-opt','no-new-privileges','--pids-limit','64','--memory','1g','--cpus','2','--user','65534:65534','--tmpfs','/tmp:rw,nosuid,nodev,size=256m','--mount','type=bind,src=/tmp/pawko-nsh-v08-100/linux/nsh,dst=/tool,readonly','--mount','type=bind,src=/tmp/pawko-nsh-v08-100/typescript-linux-arm64,dst=/compiler,readonly','--mount',mounts[0],'--mount',mounts[1],'--env','HOME=/tmp','--env','XDG_CACHE_HOME=/tmp/cache','--env','NSH_TSC=/compiler/package/lib/tsc','bbf0c3acf77c','/bin/sh','-c','cp -R /input /tmp/app && /tool/bin/nsh check /tmp/app --offline && /tool/bin/nsh build /tmp/app --offline -o /output/build']
            subprocess.run(cmd,check=True)
            bundle=output/'build/bundle.js'
            record={'id':'offline-revision','base_sha256':request['base_sha256'],'model_sha256':hashlib.sha256(record.read_bytes()).hexdigest(),'bundle_sha256':hashlib.sha256(bundle.read_bytes()).hexdigest(),'pid':os.getpid()}
            for path,content in [(a.job/'build-record.json',json.dumps(record).encode()),(a.job/'builder-count',b'1')]:
                with path.open('xb') as f:
                    f.write(content); f.flush(); os.fsync(f.fileno())
            print('BUILDER_EXIT_BEFORE_RECEIPT pid='+str(os.getpid())+' count=1',flush=True)
            os._exit(73)
