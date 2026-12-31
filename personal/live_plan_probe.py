"""Synthetic local-model experiment with bounded semantic feedback and retained attempts."""
import argparse
import hashlib
import json
import socket
import subprocess
import time
import urllib.error
import urllib.request
from pathlib import Path
from plan_probe import SYSTEM_ID, TRAVEL, REVISION, SCHEMA_ID, validate_id, check_travel


def run(server, model, out, resume=None):
    out.mkdir(mode=0o700, parents=True, exist_ok=False)
    while True:
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0)); port=sock.getsockname()[1]
        if port not in (42615,42616): break
    attempts=[];accepted=[]
    if resume:
        attempts=json.loads(Path(resume).read_text())
        if len(attempts)!=2 or any(a.get("turn")!=1 or a.get("error")!="cannot identify the requested child" or not isinstance(a.get("raw"),str) or len(a["raw"])>20000 for a in attempts):
            raise ValueError("unexpected repair history")
        expected=[{"role":"system","content":SYSTEM_ID},{"role":"user","content":TRAVEL}]
        correction={"role":"user","content":"The previous plan failed validation: cannot identify the requested child. Correct the error and return the complete plan, preserving the request."}
        if attempts[0].get("messages")!=expected or attempts[1].get("messages")!=expected+[{"role":"assistant","content":attempts[0]["raw"]},correction]:
            raise ValueError("repair history did not originate from synthetic request")
    with (out/"server.log").open("w") as log:
        proc=subprocess.Popen([server,"-m",model,"--host","127.0.0.1","--port",str(port),"-t","2","-ngl","0","-c","4096","--parallel","1"],stdout=log,stderr=log)
        try:
            base=f"http://127.0.0.1:{port}";deadline=time.monotonic()+90
            while time.monotonic()<deadline:
                if proc.poll() is not None: raise RuntimeError("model server exited")
                try:
                    with urllib.request.urlopen(base+"/health",timeout=2) as r:
                        if r.status==200: break
                except (OSError,urllib.error.URLError): time.sleep(1)
            else: raise TimeoutError("local model startup")
            messages=[{"role":"system","content":SYSTEM_ID}]
            if resume:
                messages=attempts[-1]["messages"]+[{"role":"assistant","content":attempts[-1]["raw"]},{"role":"user","content":"The requested participant roles cannot be distinguished. Make each relevant role explicit in its name or ID, and return the complete plan."}]
            for turn,prompt in enumerate((TRAVEL,REVISION)):
                if not (resume and turn==0): messages.append({"role":"user","content":prompt})
                for attempt in (range(2,3) if resume and turn==0 else range(2)):
                    payload={"messages":messages,"temperature":0,"max_tokens":600,"cache_prompt":False,"chat_template_kwargs":{"enable_thinking":False},"response_format":{"type":"json_schema","json_schema":{"name":"page_plan","schema":SCHEMA_ID}}}
                    data=json.dumps(payload,ensure_ascii=False).encode();start=time.monotonic()
                    req=urllib.request.Request(base+"/v1/chat/completions",data=data,headers={"Content-Type":"application/json"})
                    with urllib.request.urlopen(req,timeout=180) as response: answer=json.load(response)
                    choice=answer["choices"][0];raw=choice["message"].get("content") or "";plan=None;error=None
                    try:
                        if choice.get("finish_reason")!="stop": raise ValueError("truncated")
                        plan=check_travel(validate_id(json.loads(raw)),bool(turn))
                        if turn and [x["id"] for x in plan["members"]]!=[x["id"] for x in accepted[0]["plan"]["members"]]: raise ValueError("revision member ids changed")
                    except (ValueError,TypeError,KeyError) as exc: plan=None;error=str(exc)
                    record={"turn":turn+1,"attempt":attempt+1,"messages":json.loads(json.dumps(messages)),"payload_sha256":hashlib.sha256(data).hexdigest(),"seconds":round(time.monotonic()-start,2),"usage":answer.get("usage"),"finish_reason":choice.get("finish_reason"),"raw":raw,"plan":plan,"error":error}
                    attempts.append(record);(out/"attempts.json").write_text(json.dumps(attempts,ensure_ascii=False,indent=2))
                    messages.append({"role":"assistant","content":raw})
                    if plan is not None: accepted.append(record); break
                    if attempt==0:
                        messages.append({"role":"user","content":f"The previous plan failed validation: {error}. Correct the error and return the complete plan, preserving the request."})
                else:
                    return False
            (out/"results.json").write_text(json.dumps(accepted,ensure_ascii=False,indent=2))
            return True
        finally:
            proc.terminate()
            try: proc.wait(timeout=10)
            except subprocess.TimeoutExpired: proc.kill();proc.wait()


if __name__=="__main__":
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument("--server",required=True);ap.add_argument("--model",required=True);ap.add_argument("--out",required=True,type=Path);ap.add_argument("--resume");a=ap.parse_args()
    print(json.dumps({"accepted":run(a.server,a.model,a.out,a.resume)}))
