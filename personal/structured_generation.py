"""Synthetic local-model JSON-schema experiment; never loads generated code.

The grammar constrains JSON framing only. NSH syntax, types, dependencies,
capabilities and behavior must be checked independently before any build/load.
"""
import argparse
import hashlib
import json
import socket
import subprocess
import time
import urllib.request
from pathlib import Path

SYSTEM = ("You are writing a Native Shell 0.11.1 TSX module, not React or HTML. "
          "Return JSON with one key source whose value is the entire TSX module. "
          "Do not use markdown, React, external packages, network, host calls, or secrets. "
          "You may choose any NSH component and layout. A helper ./split exports named "
          "split(totalCents:number,weights:number[]):number[]; it supports exactly three "
          "integer weights 1..10 and preserves integer cents. From official NSH declarations: "
          "signal<T>(value:T): Signal<T>, a signal is read as x() and updated as x.set(value); "
          "mount<P extends object>(app:Component<P>,props?:P):()=>void; "
          "Storage.getItem(key:string):Promise<string|null>, setItem(key:string,value:string):Promise<void>, "
          "all from nsh. Slider from nsh/base has numeric or [number,number] value, min/max/step, "
          "onChange(event:{value:number|[number,number]}), accessibilityLabel, trackClass, "
          "indicatorClass and thumbStyle; size the track and thumb. Do not fabricate APIs.")
FIRST = ("Create an original travel split page for two adults and one child. A user can change "
         "the total and each of three independent weights, and see three calculated currency "
         "amounts and proportional graphical bars update. Start at 300.00 and equal weights. "
         "Reuse split and save/restore inputs using app Storage; make data changes only after "
         "restore completes. All calculation results must follow inputs, never hardcode them.")
SECOND = ("Revise your previous module: new installations start with the child half of one "
          "adult, while upgrades/reopens preserve existing stored total and each weight. "
          "Keep all three independently draggable weights, total editing, live amounts and "
          "graphs. For 300.00 and weights [2,2,1], the shares are 120.00,120.00,60.00. "
          "Return the entire updated module in the same JSON format.")
SEGMENT = ("First generate only a reusable component for one participant row in the requested "
           "two-adult one-child split page. Export function MemberRow with props label:string, "
           "weight:number, amountCents:number, totalCents:number, onWeight:(value:number)=>void. "
           "It must display the label, payable amount and a proportional visible bar, and offer "
           "a draggable control that invokes onWeight. Host supplies state/calculation; do not "
           "hardcode monetary results, use external APIs or create the parent page yet. "
           "Choose the layout and any compatible NSH components yourself. Return source in JSON.")
SCHEMA = {"type":"object", "properties":{"source":{"type":"string"}},
          "required":["source"], "additionalProperties":False}


def parse_result(content):
    value = json.loads(content)
    if not isinstance(value, dict) or set(value) != {"source"} or not isinstance(value["source"], str):
        raise ValueError("response does not meet schema")
    return value["source"]


def run(server, model, out, segment=False, repair=None):
    out.mkdir(mode=0o700, parents=True, exist_ok=False)
    sock=socket.socket();sock.bind(("127.0.0.1",0));port=sock.getsockname()[1];sock.close()
    with (out/"server.log").open("w") as log:
        proc=subprocess.Popen([server,"-m",model,"--host","127.0.0.1","--port",str(port),
                               "-t","2","-ngl","0","-c","4096"],stdout=log,stderr=log)
        try:
            base=f"http://127.0.0.1:{port}";deadline=time.monotonic()+60
            while time.monotonic()<deadline:
                if proc.poll() is not None: raise RuntimeError("local server exited")
                try:
                    with urllib.request.urlopen(base+"/health",timeout=2) as r:
                        if r.status==200: break
                except (OSError,urllib.error.URLError): time.sleep(1)
            else: raise TimeoutError("local server startup")
            if repair:
                prior=json.loads(Path(repair).read_text())
                expected=[{"role":"system","content":SYSTEM},{"role":"user","content":SEGMENT}]
                if len(prior)!=1 or prior[0]["messages"]!=expected or prior[0]["source"] is None or len(prior[0]["source"])>20000:
                    raise ValueError("segment repair history mismatch")
                messages=expected+[{"role":"assistant","content":prior[0]["raw"]},
                    {"role":"user","content":"The official NSH 0.11.1 type checker rejected the module: nsh/base has no Box, Text or useMountEffect exports; onChange provides an object with value, not a number. Use the supplied declarations, retain the MemberRow props and a proportional visual bar. Repair the source and return the full module as JSON."}]
            else:
                messages=[{"role":"system","content":SYSTEM},{"role":"user","content":SEGMENT if segment else FIRST}]
            results=[]
            for turn in range(1 if segment or repair else 2):
                if turn: messages.append({"role":"user","content":SECOND})
                payload={"messages":messages,"temperature":0,"max_tokens":800 if segment or repair else 1200,"cache_prompt":False,
                         "chat_template_kwargs":{"enable_thinking":False},
                         "response_format":{"type":"json_schema","json_schema":{"name":"nsh_source","schema":SCHEMA}}}
                raw=json.dumps(payload,ensure_ascii=False).encode();start=time.monotonic()
                request=urllib.request.Request(base+"/v1/chat/completions",data=raw,headers={"Content-Type":"application/json"})
                with urllib.request.urlopen(request,timeout=180) as response: data=json.load(response)
                choice=data["choices"][0];text=choice["message"].get("content") or ""
                try: source=parse_result(text); parse_error=None
                except (ValueError,TypeError) as e: source=None;parse_error=str(e)
                results.append({"messages":json.loads(json.dumps(messages)),"payload_sha256":hashlib.sha256(raw).hexdigest(),
                                "seconds":round(time.monotonic()-start,2),"usage":data.get("usage"),
                                "finish_reason":choice.get("finish_reason"),"raw":text,"source":source,"parse_error":parse_error})
                (out/"results.json").write_text(json.dumps(results,ensure_ascii=False,indent=2))
                messages.append({"role":"assistant","content":text})
                if source is None or choice.get("finish_reason")!="stop": break
            return [(x["finish_reason"],x["parse_error"]) for x in results]
        finally:
            proc.terminate()
            try:proc.wait(timeout=10)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server",required=True);parser.add_argument("--model",required=True)
    parser.add_argument("--out",required=True,type=Path);mode=parser.add_mutually_exclusive_group();mode.add_argument("--segment",action="store_true");mode.add_argument("--segment-repair");args=parser.parse_args()
    print(json.dumps(run(args.server,args.model,args.out,args.segment,args.segment_repair)))
