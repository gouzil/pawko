"""Experimental generator adapter; only a trusted authorized host may call it.

The callable is intentionally transport-neutral. It does not authenticate users,
call a model, sign, build, or enable code. Its caller must pass a prompt only
from conversation::claim and bind any prior plan to the locally verified base.
"""
import json
from plan_probe import SYSTEM_ID, SCHEMA_ID, validate_id


def generate(job, approved_base, infer):
    if not isinstance(job,dict) or set(job)!={"prompt","base"}:
        raise ValueError("invalid authorized job")
    prompt=job["prompt"]
    if not isinstance(prompt,str) or not prompt.strip() or len(prompt.encode())>8192 or "\x00" in prompt:
        raise ValueError("invalid prompt")
    messages=[{"role":"system","content":SYSTEM_ID}]
    if job["base"] is not None:
        base=job["base"]
        if not isinstance(base,dict) or set(base)!={"build","sha256"} or type(base["build"]) is not int or base["build"]<=0 or not isinstance(base["sha256"],str) or len(base["sha256"])!=64 or any(c not in "0123456789abcdef" for c in base["sha256"]):
            raise ValueError("invalid version reference")
        if approved_base is None: raise ValueError("verified revision context missing")
        validate_id(approved_base)
        messages.extend([{"role":"user","content":"The following is the selected approved application structure."},{"role":"assistant","content":json.dumps(approved_base,ensure_ascii=False)}])
    elif approved_base is not None:
        raise ValueError("unexpected revision context")
    messages.append({"role":"user","content":prompt})
    response=infer(messages,SCHEMA_ID)
    if not isinstance(response,dict) or response.get("finish_reason")!="stop" or not isinstance(response.get("content"),str):
        raise ValueError("model output missing or incomplete")
    raw=response["content"]
    # Structural validity alone is not a semantic, dependency, capability or safety approval.
    return validate_id(json.loads(raw))
