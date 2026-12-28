"""Synthetic test worker: starts a local model and never builds or loads output.

Only for the fixed synthetic integration test. Production must use a trusted,
isolated model adapter behind conversation::claim and protected host lifecycle.
"""
import argparse
import json
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from authorized_plan import generate

PROMPT='做一个旅行分账工具，三人可独立调整比例'
ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument('--server',required=True);ap.add_argument('--model',required=True);a=ap.parse_args()
job=json.load(sys.stdin)
if job!={'prompt':PROMPT,'base':None}: raise ValueError('synthetic test request only')
while True:
    with socket.socket() as s:
        s.bind(('127.0.0.1',0));port=s.getsockname()[1]
    if port not in (42615,42616): break
proc=subprocess.Popen([a.server,'-m',a.model,'--host','127.0.0.1','--port',str(port),'-t','2','-ngl','0','-c','4096','--parallel','1'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
response_record={}
try:
    address=f'http://127.0.0.1:{port}';deadline=time.monotonic()+90
    while time.monotonic()<deadline:
        if proc.poll() is not None: raise RuntimeError('local model exited')
        try:
            with urllib.request.urlopen(address+'/health',timeout=2) as r:
                if r.status==200: break
        except (OSError,urllib.error.URLError): time.sleep(1)
    else: raise TimeoutError('local model startup')
    def infer(messages,schema):
        data=json.dumps({'messages':messages,'temperature':0,'max_tokens':600,'cache_prompt':False,'chat_template_kwargs':{'enable_thinking':False},'response_format':{'type':'json_schema','json_schema':{'name':'page_plan','schema':schema}}},ensure_ascii=False).encode()
        req=urllib.request.Request(address+'/v1/chat/completions',data=data,headers={'Content-Type':'application/json'})
        with urllib.request.urlopen(req,timeout=180) as r: answer=json.load(r)
        choice=answer['choices'][0]
        response_record.update({'content':choice['message'].get('content') or '', 'finish_reason':choice.get('finish_reason'), 'usage':answer.get('usage')})
        return response_record
    try:
        plan=generate(job,None,infer)
        print(json.dumps({'accepted':True,'response':response_record,'plan':plan},ensure_ascii=False))
    except (ValueError,TypeError,KeyError) as e:
        print(json.dumps({'accepted':False,'response':response_record,'error':str(e)},ensure_ascii=False));sys.exit(1)
finally:
    proc.terminate()
    try:proc.wait(timeout=10)
    except subprocess.TimeoutExpired:proc.kill();proc.wait()
