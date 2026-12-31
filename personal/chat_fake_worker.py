"""Synthetic process used only by the Rust integration test; no real model."""
import json
import sys
from authorized_plan import generate

job=json.load(sys.stdin)
expected='做一个旅行分账工具，三人可独立调整比例'
def fake(messages,_schema):
    if messages[-1]!={'role':'user','content':expected}: raise ValueError('prompt changed')
    return {'finish_reason':'stop','content':json.dumps({'title':'Synthetic','total_cents':30000,'members':[{'id':'person','name':'Person','weight':1}],'layout':[{'kind':'total','ref':'','bar':False},{'kind':'member','ref':'person','bar':True}]})}
plan=generate(job,None,fake)
print(json.dumps({'validated':plan['members'][0]['id']}))
