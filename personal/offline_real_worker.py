"""Synthetic-only local-model worker for the offline recovery integration test."""
import argparse
import json
import os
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
LIVE_CREATE = ('创建旅行分账页，默认 300 元。成员依次为 adult1 成人A、adult2 成人B、child 儿童，'
               '三个初始权重都是 10，各自可拖动且有金额图。布局从上到下为总额、成人A、成人B、儿童。')
LIVE_REVISE = ('改版旅行分账页，保留总额 300 元。members 是数据顺序，必须原样保持 adult1、adult2、child，'
               '成人权重仍为 10，child 权重改为 5（成人半份）。只在 layout 数组调整显示顺序：总额、child、adult1、adult2。'
               '修改标题，保留每个成员的金额图；总额节点不画图。')


def check_live(plan, revision):
    members = [(p['id'], p['name'], p['weight']) for p in plan['members']]
    if members != [('adult1', '成人A', 10), ('adult2', '成人B', 10), ('child', '儿童', 5 if revision else 10)]:
        raise ValueError('成员顺序必须为 adult1 成人A、adult2 成人B、child 儿童；成人权重为 10，儿童初版 10、改版 5')
    order = [node['index'] if node['kind']=='member' else -1 for node in plan['layout']]
    if order != ([-1, 2, 0, 1] if revision else [-1, 0, 1, 2]):
        expected = '总额、child、adult1、adult2' if revision else '总额、adult1、adult2、child'
        raise ValueError(f'layout 的 ref 必须按顺序排列：{expected}，总额 ref 为空字符串')
    return plan


ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument('--server',required=True);ap.add_argument('--model',required=True);ap.add_argument('--output',type=Path,required=True)
ap.add_argument('--live-layout', action='store_true')
ap.add_argument('--port', type=int)
ap.add_argument('--server-log', type=Path)
a=ap.parse_args()
create, revise = (LIVE_CREATE, LIVE_REVISE) if a.live_layout else (CREATE, REVISE)
job=json.load(sys.stdin)
if set(job)!={'prompt','base','approved_base'} or job['prompt'] not in (create,revise): raise ValueError('synthetic test request only')
revision=job['prompt']==revise
if revision:
    base=job['base']; prior=job['approved_base']
    if not isinstance(base,dict) or base.get('build')!=1 or len(base.get('sha256',''))!=64: raise ValueError('base reference')
    checked=check_travel(validate_id(prior),False)
    if a.live_layout:
        check_live(checked, False)
else:
    if job['base'] is not None or job['approved_base'] is not None: raise ValueError('unexpected base')
    checked=None
# No saved user inputs, signing keys or account identifiers are model inputs.
messages=[{'role':'system','content':SYSTEM_ID}]
if revision:
    messages.extend([{'role':'user','content':create},{'role':'assistant','content':json.dumps(prior,ensure_ascii=False)}])
messages.append({'role':'user','content':job['prompt']})
port = a.port
if port is not None and (not 1024 <= port <= 65535 or port in (42615,42616)):
    raise ValueError('invalid isolated model port')
while port is None:
    with socket.socket() as s:
        s.bind(('127.0.0.1',0));candidate=s.getsockname()[1]
    if candidate not in (42615,42616):port=candidate
opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
attempts=[]
# Create the evidence file before model I/O and never replace an earlier run.
with a.output.open('x') as evidence:
    server_log = a.server_log.open('xb') if a.server_log else None
    spawned = time.monotonic()
    try:
        proc=subprocess.Popen([a.server,'-m',a.model,'--host','127.0.0.1','--port',str(port),'-t','2','-ngl','0','-c','4096','--parallel','1'],stdout=subprocess.DEVNULL,stderr=server_log or subprocess.DEVNULL)
    finally:
        if server_log:
            server_log.close()
    print(f'MODEL_PROCESS worker={os.getpid()} server={proc.pid} port={port}', file=sys.stderr, flush=True)
    try:
        baseurl=f'http://127.0.0.1:{port}';deadline=time.monotonic()+90
        while time.monotonic()<deadline:
            if proc.poll() is not None: raise RuntimeError('local model exited')
            try:
                with opener.open(baseurl+'/health',timeout=2) as r:
                    if r.status==200:break
            except (OSError,urllib.error.URLError):time.sleep(1)
        else:raise TimeoutError('local model startup')
        print(f'MODEL_READY seconds={time.monotonic()-spawned:.3f}', file=sys.stderr, flush=True)
        for number in range(3):
            payload={'messages':messages,'temperature':0,'max_tokens':600,'cache_prompt':False,'chat_template_kwargs':{'enable_thinking':False},'response_format':{'type':'json_schema','json_schema':{'name':'page_plan','schema':SCHEMA_ID}}}
            data=json.dumps(payload,ensure_ascii=False).encode();started=time.monotonic()
            request=urllib.request.Request(baseurl+'/v1/chat/completions',data=data,headers={'Content-Type':'application/json'})
            with opener.open(request,timeout=180) as r: answer=json.load(r)
            choice=answer['choices'][0];raw=choice['message'].get('content') or '';error=None;plan=None
            try:
                if choice.get('finish_reason')!='stop':raise ValueError('incomplete output')
                plan=check_travel(validate_id(json.loads(raw)),revision)
                if revision and [x['id'] for x in plan['members']]!=[x['id'] for x in checked['members']]:raise ValueError('revision member ids changed')
                if a.live_layout:
                    plan = check_live(plan, revision)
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
            if a.live_layout and error=='total node': feedback='总额节点的 ref 必须为空字符串、bar 必须为 false。金额图只给 member 节点。返回完整计划。'
            if a.live_layout and error=='revision member ids changed': feedback='members 的 id 和顺序必须保持 adult1、adult2、child；只在 layout 中把 child 提到两位成人前。返回完整计划。'
            messages.append({'role':'user','content':feedback})
        else:sys.exit(1)
    finally:
        proc.terminate()
        try:proc.wait(timeout=10)
        except subprocess.TimeoutExpired:proc.kill();proc.wait()
