"""Synthetic-only local-model worker for the offline recovery integration test."""
import argparse
import json
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from plan_probe import SYSTEM_ID, SCHEMA_ID, validate_id, check_travel

CREATE='创建旅行分账页，总额300元，两名成人和一名儿童，各人初始均分，可独立调整并显示图形。'
REVISE='保留参与者和已有输入，改版让新安装时儿童按成人半份，并修改标题。'
ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument('--server',required=True);ap.add_argument('--model',required=True);ap.add_argument('--output',type=Path,required=True);a=ap.parse_args()
job=json.load(sys.stdin)
if set(job)!={'prompt','base','approved_base'} or job['prompt'] not in (CREATE,REVISE): raise ValueError('synthetic test request only')
revision=job['prompt']==REVISE
if revision:
    base=job['base']; prior=job['approved_base']
    if not isinstance(base,dict) or base.get('build')!=1 or len(base.get('sha256',''))!=64: raise ValueError('base reference')
    checked=check_travel(validate_id(prior),False)
else:
    if job['base'] is not None or job['approved_base'] is not None: raise ValueError('unexpected base')
    checked=None
# No saved user inputs, signing keys or account identifiers are model inputs.
messages=[{'role':'system','content':SYSTEM_ID}]
if revision:
    messages.extend([{'role':'user','content':CREATE},{'role':'assistant','content':json.dumps(prior,ensure_ascii=False)}])
messages.append({'role':'user','content':job['prompt']})
while True:
    with socket.socket() as s:
        s.bind(('127.0.0.1',0));port=s.getsockname()[1]
    if port not in (42615,42616):break
attempts=[]
# Create the evidence file before model I/O and never replace an earlier run.
with a.output.open('x') as evidence:
    proc=subprocess.Popen([a.server,'-m',a.model,'--host','127.0.0.1','--port',str(port),'-t','2','-ngl','0','-c','4096','--parallel','1'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        baseurl=f'http://127.0.0.1:{port}';deadline=time.monotonic()+90
        while time.monotonic()<deadline:
            if proc.poll() is not None: raise RuntimeError('local model exited')
            try:
                with urllib.request.urlopen(baseurl+'/health',timeout=2) as r:
                    if r.status==200:break
            except (OSError,urllib.error.URLError):time.sleep(1)
        else:raise TimeoutError('local model startup')
        for number in range(3):
            payload={'messages':messages,'temperature':0,'max_tokens':600,'cache_prompt':False,'chat_template_kwargs':{'enable_thinking':False},'response_format':{'type':'json_schema','json_schema':{'name':'page_plan','schema':SCHEMA_ID}}}
            data=json.dumps(payload,ensure_ascii=False).encode();started=time.monotonic()
            request=urllib.request.Request(baseurl+'/v1/chat/completions',data=data,headers={'Content-Type':'application/json'})
            with urllib.request.urlopen(request,timeout=180) as r: answer=json.load(r)
            choice=answer['choices'][0];raw=choice['message'].get('content') or '';error=None;plan=None
            try:
                if choice.get('finish_reason')!='stop':raise ValueError('incomplete output')
                plan=check_travel(validate_id(json.loads(raw)),revision)
                if revision and [x['id'] for x in plan['members']]!=[x['id'] for x in checked['members']]:raise ValueError('revision member ids changed')
            except (ValueError,TypeError,KeyError) as e:plan=None;error=str(e)
            attempts.append({'messages':json.loads(json.dumps(messages)),'raw':raw,'error':error,'finish_reason':choice.get('finish_reason'),'usage':answer.get('usage'),'seconds':round(time.monotonic()-started,2)})
            record={'accepted':plan is not None,'plan':plan,'raw_plan':json.loads(raw) if plan is not None else None,'attempts':attempts}
            evidence.seek(0);evidence.write(json.dumps(record,ensure_ascii=False));evidence.truncate();evidence.flush()
            if plan is not None:
                print(json.dumps(record,ensure_ascii=False));break
            messages.append({'role':'assistant','content':raw})
            feedback=f'The plan failed validation: {error}. Correct it and return the complete plan while preserving the request.'
            if error=='cannot identify the requested child': feedback='The requested participant roles cannot be distinguished. Make each role explicit in its name or ID and return the complete plan.'
            if error=='member id': feedback='Member IDs must use ASCII letters and digits only, without underscores or punctuation. Update every corresponding layout reference and return the complete plan.'
            if revision and error=='travel request participants or total mismatch': feedback='The revision changed total_cents or participant count. Copy total_cents and all members exactly from the previously approved structure, then return the complete revised plan.'
            messages.append({'role':'user','content':feedback})
        else:sys.exit(1)
    finally:
        proc.terminate()
        try:proc.wait(timeout=10)
        except subprocess.TimeoutExpired:proc.kill();proc.wait()
