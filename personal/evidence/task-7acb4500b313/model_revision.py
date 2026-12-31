"""Synthetic revision only; local CPU server, bounded structured output."""
import argparse, copy, json, os, socket, subprocess, sys, time, urllib.error, urllib.request
from pathlib import Path
sys.path.insert(0, os.environ['PAWKO_PERSONAL_ROOT'])
from plan_probe import SCHEMA_ID, SYSTEM_ID, validate_id, check_travel
PROMPT='保留原分账成员、总额、默认权重和现有输入，新增一个滑杆，用户操作时将所有成员的权重设置为相同数值。'
a=argparse.ArgumentParser(); a.add_argument('--server',required=True); a.add_argument('--model',required=True); a.add_argument('--prior',type=Path,required=True); a.add_argument('--job',type=Path,required=True); a=a.parse_args()
job=json.loads((a.job/'model-request.json').read_text()); assert job['prompt']==PROMPT and job['base']['build']==1
prior=json.loads(a.prior.read_text())['raw_plan']; checked=check_travel(validate_id(prior),False)
schema=copy.deepcopy(SCHEMA_ID); schema['properties']['members'].update(minItems=3,maxItems=3); schema['properties']['layout'].update(minItems=4,maxItems=4); schema['properties']['interaction']={'type':'object','properties':{'kind':{'type':'string','enum':['equal_weight_slider']}},'required':['kind'],'additionalProperties':False}; schema['required'].append('interaction')
messages=[{'role':'system','content':SYSTEM_ID+' For the requested extra interaction provide interaction.kind equal_weight_slider. Preserve the previous member IDs, names and default weights.'},{'role':'user','content':'创建旅行分账页，总额300元，两名成人和一名儿童，各人初始均分，可独立调整并显示图形。'},{'role':'assistant','content':json.dumps(prior,ensure_ascii=False)},{'role':'user','content':PROMPT}]
with socket.socket() as sock: sock.bind(('127.0.0.1',0)); port=sock.getsockname()[1]
if port in (42615,42616): raise RuntimeError('reserved port')
results=[]; out=a.job/'model.json'; log=(a.job/'server.log').open('w'); proc=subprocess.Popen([a.server,'-m',a.model,'--host','127.0.0.1','--port',str(port),'-t','2','-ngl','0','--device','none','--fit','off','--no-op-offload','-c','4096','--parallel','1'],stdout=log,stderr=log)
try:
    endpoint=f'http://127.0.0.1:{port}'; deadline=time.monotonic()+90
    while time.monotonic()<deadline:
        if proc.poll() is not None: raise RuntimeError('local model exited')
        try:
            with urllib.request.urlopen(endpoint+'/health',timeout=2) as response:
                if response.status==200: break
        except (OSError,urllib.error.URLError): time.sleep(1)
    else: raise TimeoutError('local model startup')
    for _ in range(3):
        payload={'messages':messages,'temperature':0,'max_tokens':700,'cache_prompt':False,'chat_template_kwargs':{'enable_thinking':False},'response_format':{'type':'json_schema','json_schema':{'name':'revision_plan','schema':schema}}}
        req=urllib.request.Request(endpoint+'/v1/chat/completions',data=json.dumps(payload,ensure_ascii=False).encode(),headers={'Content-Type':'application/json'}); started=time.monotonic()
        with urllib.request.urlopen(req,timeout=180) as response: answer=json.load(response)
        choice=answer['choices'][0]; raw=choice['message'].get('content') or ''; error=None; plan=None; interaction=None
        try:
            if choice.get('finish_reason')!='stop': raise ValueError('incomplete output')
            data=json.loads(raw)
            if set(data)!=set(SCHEMA_ID['properties'])|{'interaction'}: raise ValueError('revision fields')
            interaction=data.pop('interaction')
            if interaction!={'kind':'equal_weight_slider'}: raise ValueError('missing requested interaction')
            plan=check_travel(validate_id(data),False)
            if plan['members']!=checked['members']: raise ValueError('members or defaults changed')
        except (ValueError,TypeError,KeyError) as e: error=str(e); plan=None
        results.append({'messages':copy.deepcopy(messages),'raw':raw,'error':error,'finish_reason':choice.get('finish_reason'),'usage':answer.get('usage'),'seconds':round(time.monotonic()-started,2)})
        out.write_text(json.dumps({'accepted':plan is not None,'plan':plan,'interaction':interaction if plan else None,'attempts':results},ensure_ascii=False))
        if plan is not None: print('MODEL_ACCEPTED attempts='+str(len(results))); break
        messages.extend([{'role':'assistant','content':raw},{'role':'user','content':'Validation failed: '+error+'. Preserve the complete original members and add the requested interaction; return the full JSON.'}])
    else: raise SystemExit('model candidate rejected')
finally:
    proc.terminate()
    try: proc.wait(timeout=10)
    except subprocess.TimeoutExpired: proc.kill(); proc.wait()
    log.close()
