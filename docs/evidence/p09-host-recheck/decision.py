import os,sys,tempfile,subprocess,json,secrets

def call(binary,role,action,code=0,**kwargs):
    raw=(json.dumps(dict(action=action,**kwargs))+"\n").encode()
    result=subprocess.run([binary,role,install],input=raw,capture_output=True,env=dict(os.environ,TMPDIR=tmp),timeout=8)
    assert result.returncode==code, (role,action,result.returncode)
    return json.loads(result.stdout) if not code else None

for index,binary in enumerate(sys.argv[1:]):
    with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as tmp:
        install=secrets.token_hex(16)
        phone=lambda *args,**kwargs:call(binary,"phone",*args,**kwargs)
        mac=lambda *args,**kwargs:call(binary,"mac",*args,**kwargs)
        request=phone("send")
        staged=mac("receive",frame=request["frame"])
        before=mac("stats")
        initial=phone("recover")
        assert mac("query",frame=initial["frame"])=={"status":"unknown","write_calls":0}
        answer=mac("reject",review=staged["review"])
        assert answer=={"status":"denied","write_calls":0}
        assert mac("approve",review=staged["review"])==answer
        state=phone("recover")
        assert state==initial and state["status"]=="pending"
        q=mac("query",frame=state["frame"])
        assert q=={"status":"unknown","write_calls":0}
        assert before==mac("stats") and not before["exports"]
        assert not phone("send")["submissions"]
        print(["old","new"][index],"revision",before["revision"],"reject",answer,"query",q,"initiator",state["status"],"exports",before["exports"],"replay=0")
