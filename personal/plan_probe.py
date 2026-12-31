"""Synthetic local structured-planning experiment; never executes model output.

The narrow experimental IR is not a product component whitelist. Unknown plans
fail closed and require a more capable generator. Only synthetic requests are sent.
"""
import argparse
import hashlib
import json
import socket
import subprocess
import time
import urllib.request
from pathlib import Path

MEMBER = {"type":"object","properties":{"id":{"type":"string"},"name":{"type":"string"},"weight":{"type":"integer"}},"required":["id","name","weight"],"additionalProperties":False}
NODE = {"type":"object","properties":{"kind":{"type":"string","enum":["total","member"]},"index":{"type":"integer"},"bar":{"type":"boolean"}},"required":["kind","index","bar"],"additionalProperties":False}
SCHEMA = {"type":"object","properties":{"title":{"type":"string"},"total_cents":{"type":"integer"},"members":{"type":"array","items":MEMBER},"layout":{"type":"array","items":NODE}},"required":["title","total_cents","members","layout"],"additionalProperties":False}
SYSTEM = ("You design an interactive personal application. Return only a JSON plan matching the schema. "
          "Each member has a unique stable id, display name and integer weight 1..10. "
          "layout is ordered and includes one total control and exactly one member control for each member; "
          "member indices are zero-based. Set bar true when that member needs a visual amount graph. "
          "A total node uses index 0 and bar false. The host implements editable total, draggable member "
          "weights, computed currency amounts, bars, and private per-user persistence. "
          "All data are synthetic; no external data or credentials.")
SHORT = ("Plan a bill for four people: Ada, Bo, Cy and Dee. Total 240.00 currency units; all pay equal shares. "
         "Show a graph for each person and make every share adjustable.")
TRAVEL = ("Create a travel split page for two adults and one child, total 300.00 currency units. "
          "All start with equal weights; show each person's adjustable share and a visual graph.")
REVISION = ("Revise the travel plan: new users should have the child pay half of one adult. "
            "Keep the same member ids, total control, adjustable shares and graphs; rename the title. "
            "Existing user inputs are preserved by the host and must not be replaced. Return the full revised plan.")


NODE_ID = {"type":"object","properties":{"kind":{"type":"string","enum":["total","member"]},"ref":{"type":"string"},"bar":{"type":"boolean"}},"required":["kind","ref","bar"],"additionalProperties":False}
SCHEMA_ID = dict(SCHEMA, properties=dict(SCHEMA["properties"], layout={"type":"array","items":NODE_ID}))
SYSTEM_ID = ("Design an interactive personal application as JSON. Members have unique stable ASCII "
             "letter/digit ids, display names and integer weights 1..10. The ordered layout has one "
             "total node and one member node for each member. Each member node ref must equal that "
             "member's id, not a number; total node ref is the empty string. Set bar true for visual "
             "amount graphs; the total node bar is false. The host implements the named controls, "
             "computed amounts and per-user persistence. All data are synthetic.")


def validate_id(plan):
    if not isinstance(plan,dict) or set(plan)!={"title","total_cents","members","layout"}: raise ValueError("plan fields")
    if not isinstance(plan["members"],list) or not isinstance(plan["layout"],list): raise ValueError("plan lists")
    ids=[m.get("id") if isinstance(m,dict) else None for m in plan["members"]]
    nodes=[]
    for node in plan["layout"]:
        if not isinstance(node,dict) or set(node)!={"kind","ref","bar"}: raise ValueError("node")
        if node["kind"]=="total" and node["ref"]=="":
            nodes.append({"kind":"total","index":0,"bar":node["bar"]})
        elif node["kind"]=="member" and isinstance(node["ref"],str) and node["ref"] in ids:
            nodes.append({"kind":"member","index":ids.index(node["ref"]),"bar":node["bar"]})
        else: raise ValueError("unknown member reference")
    return validate(dict(plan,layout=nodes))


def validate(plan):
    if not isinstance(plan,dict) or set(plan)!={"title","total_cents","members","layout"}: raise ValueError("plan fields")
    if not isinstance(plan["title"],str) or not 1<=len(plan["title"])<=80: raise ValueError("title")
    total=plan["total_cents"]
    if type(total) is not int or not 1<=total<=1000000: raise ValueError("total")
    people=plan["members"]
    if not isinstance(people,list) or not 1<=len(people)<=12: raise ValueError("members")
    seen=set()
    for person in people:
        if not isinstance(person,dict) or set(person)!={"id","name","weight"}: raise ValueError("member fields")
        if not isinstance(person["id"],str) or not person["id"].isascii() or not person["id"].isalnum() or not 1<=len(person["id"])<=24 or person["id"] in seen: raise ValueError("member id")
        if not isinstance(person["name"],str) or not 1<=len(person["name"])<=40: raise ValueError("member name")
        if type(person["weight"]) is not int or not 1<=person["weight"]<=10: raise ValueError("weight")
        seen.add(person["id"])
    layout=plan["layout"]
    if not isinstance(layout,list) or len(layout)!=len(people)+1: raise ValueError("layout length")
    indices=[];totals=0
    for node in layout:
        if not isinstance(node,dict) or set(node)!={"kind","index","bar"} or type(node["index"]) is not int or type(node["bar"]) is not bool: raise ValueError("node")
        if node["kind"]=="total":
            if node["index"]!=0 or node["bar"]: raise ValueError("total node")
            totals+=1
        elif node["kind"]=="member":
            if not 0<=node["index"]<len(people): raise ValueError("member index")
            indices.append(node["index"])
        else: raise ValueError("unsupported node")
    if totals!=1 or sorted(indices)!=list(range(len(people))): raise ValueError("layout bindings")
    return plan


def check_short(plan):
    """Evaluate this synthetic request, independently from structural validity."""
    plan = validate(plan)
    if plan["total_cents"] != 24000 or [m["name"] for m in plan["members"]] != ["Ada","Bo","Cy","Dee"]:
        raise ValueError("short request participants or total mismatch")
    if len({m["weight"] for m in plan["members"]}) != 1:
        raise ValueError("equal shares requested but weights differ")
    if not all(node["bar"] for node in plan["layout"] if node["kind"] == "member"):
        raise ValueError("requested graphs missing")
    return plan


def check_travel(plan, revision=False):
    plan = validate(plan)
    people = plan["members"]
    if plan["total_cents"] != 30000 or len(people) != 3:
        raise ValueError("travel request participants or total mismatch")
    if not all(n["bar"] for n in plan["layout"] if n["kind"] == "member"):
        raise ValueError("requested graphs missing")
    children = [p for p in people if any(role in (p["id"] + " " + p["name"]).lower() for role in ("child", "儿童", "孩子", "小孩"))]
    if len(children) != 1:
        raise ValueError("cannot identify the requested child")
    child = children[0]
    adults = [p for p in people if p is not child]
    if revision:
        if adults[0]["weight"] != adults[1]["weight"] or adults[0]["weight"] != 2 * child["weight"]:
            raise ValueError("child must have half an adult weight")
    elif len({p["weight"] for p in people}) != 1:
        raise ValueError("initial weights must be equal")
    return plan


def run(server,model,out,mode,repair=None,by_id=False):
    out.mkdir(mode=0o700,parents=True,exist_ok=False)
    sock=socket.socket();sock.bind(("127.0.0.1",0));port=sock.getsockname()[1];sock.close()
    with (out/"server.log").open("w") as log:
        p=subprocess.Popen([server,"-m",model,"--host","127.0.0.1","--port",str(port),"-t","2","-ngl","0","-c","4096"],stdout=log,stderr=log)
        try:
            base=f"http://127.0.0.1:{port}";deadline=time.monotonic()+60
            while time.monotonic()<deadline:
                if p.poll() is not None: raise RuntimeError("local server exited")
                try:
                    with urllib.request.urlopen(base+"/health",timeout=2) as r:
                        if r.status==200:break
                except (OSError,urllib.error.URLError):time.sleep(1)
            else: raise TimeoutError("model startup")
            if repair:
                prior=json.loads(Path(repair).read_text())
                expected=[{"role":"system","content":SYSTEM_ID if by_id else SYSTEM},{"role":"user","content":SHORT if mode=="short" else TRAVEL}]
                if len(prior)!=1 or prior[0]["messages"]!=expected or len(prior[0]["raw"])>20000:
                    raise ValueError("repair history mismatch")
                feedback = ("The child cannot be identified from the prior plan. Label the child as Child in its name and preserve all other requested behavior; return the full plan." if mode == "travel" else "The prior plan did not satisfy equal shares: weights 8, 7, 9, 6 are unequal. Correct the four weights to be equal, each 1..10; keep the existing ids, graph bindings and total. Return a full plan." if by_id else
                    "The plan failed validation: ids must be unique ASCII letters/digits with no punctuation, each weight must be 1..10, and member indices are zero-based 0..3. Correct all failures while retaining the four requested equal shares and four graphs. Return the full plan as JSON.")
                messages=expected+[{"role":"assistant","content":prior[0]["raw"]},{"role":"user","content":feedback}]
            else:
                messages=[{"role":"system","content":SYSTEM_ID if by_id else SYSTEM},{"role":"user","content":SHORT if mode=="short" else TRAVEL}]
            results=[]
            for turn in range(1 if mode=="short" else 2):
                if turn:messages.append({"role":"user","content":REVISION})
                payload={"messages":messages,"temperature":0,"max_tokens":600,"cache_prompt":False,
                         "chat_template_kwargs":{"enable_thinking":False},
                         "response_format":{"type":"json_schema","json_schema":{"name":"page_plan","schema":SCHEMA_ID if by_id else SCHEMA}}}
                data=json.dumps(payload,ensure_ascii=False).encode();start=time.monotonic()
                req=urllib.request.Request(base+"/v1/chat/completions",data=data,headers={"Content-Type":"application/json"})
                with urllib.request.urlopen(req,timeout=180) as r: answer=json.load(r)
                choice=answer["choices"][0];raw=choice["message"].get("content") or "";error=None;plan=None
                try:
                    if choice.get("finish_reason")!="stop":raise ValueError("truncated")
                    plan=(validate_id if by_id else validate)(json.loads(raw))
                    if mode=="short": check_short(plan)
                    else: check_travel(plan, bool(turn))
                    if turn and [x["id"] for x in plan["members"]]!=[x["id"] for x in results[0]["plan"]["members"]]: raise ValueError("revision member ids changed")
                except (ValueError,TypeError,KeyError) as exc:error=str(exc);plan=None
                results.append({"messages":json.loads(json.dumps(messages)),"payload_sha256":hashlib.sha256(data).hexdigest(),"seconds":round(time.monotonic()-start,2),"usage":answer.get("usage"),"finish_reason":choice.get("finish_reason"),"raw":raw,"plan":plan,"error":error})
                (out/"results.json").write_text(json.dumps(results,ensure_ascii=False,indent=2))
                if plan is None:break
                messages.append({"role":"assistant","content":raw})
            return [(x["finish_reason"],x["error"]) for x in results]
        finally:
            p.terminate()
            try:p.wait(timeout=10)
            except subprocess.TimeoutExpired:p.kill();p.wait()


if __name__=="__main__":
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument("--server",required=True);ap.add_argument("--model",required=True);ap.add_argument("--out",type=Path,required=True);ap.add_argument("--mode",choices=["short","travel"],required=True);ap.add_argument("--repair");ap.add_argument("--by-id",action="store_true");a=ap.parse_args()
    print(json.dumps(run(a.server,a.model,a.out,a.mode,a.repair,a.by_id)))
