import os,sys,tempfile,subprocess,json,secrets

def call(binary,role,action,code=0,**kwargs):
    raw=(json.dumps(dict(action=action,**kwargs))+"\n").encode()
    result=subprocess.run([binary,role,install],input=raw,capture_output=True,env=dict(os.environ,TMPDIR=tmp),timeout=8)
    assert result.returncode==code, (role,action,result.returncode)
    return json.loads(result.stdout) if not code else None

legacy,current=sys.argv[1:]
for past, present in [(legacy,current),(current,legacy)]:
    with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as tmp:
        install=secrets.token_hex(16)
        def phone(binary,*args,**kwargs):
            return call(binary,"phone",*args,**kwargs)
        def mac(binary,*args,**kwargs):
            return call(binary,"mac",*args,**kwargs)
        sent=phone(current,"send")
        review=mac(past,"receive",frame=sent["frame"])["review"]
        query=phone(current,"recover")["frame"]
        assert mac(past,"reject",review=review)=={"status":"denied","write_calls":0}
        assert mac(present,"query",frame=query)=={"status":"unknown","write_calls":0}
        if past==current:
            answer=mac(current,"query",frame=query)
            assert answer["status"]=="rejected"
            phone(legacy,"accept",code=2,frame=answer["frame"])
            assert phone(legacy,"recover")["status"]=="pending"
            assert phone(current,"accept",frame=answer["frame"])["status"]=="rejected"
            assert phone(current,"send")["submissions"]==0
            phone(legacy,"send",code=2)
            assert phone(current,"recover")["status"]=="rejected"
            print("new_record old_query=unknown old_phone=closed new_phone=rejected rollback_send=closed")
        else:
            assert phone(current,"recover")["status"]=="pending"
            print("legacy_record new_query=unknown phone=pending")
        assert mac(present,"stats")["exports"]==0
