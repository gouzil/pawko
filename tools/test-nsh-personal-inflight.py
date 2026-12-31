#!/usr/bin/env python3
"""Controlled packaged AppViews and shared Rust authority, synthetic data only."""
import base64
import os
from pathlib import Path
import selectors
import sqlite3
import subprocess
import sys
import time

host, work, provision = map(Path, sys.argv[1:])
class Session:
    def __init__(self, name, marker, recovery):
        env = os.environ.copy()
        env["PAWKO_NSH_TEST_DATA"] = str(work / (name + "-view"))
        env["PAWKO_NSH_FIRST_INSTALL"] = str(marker)
        env["PAWKO_NSH_RECOVERY_APPROVED"] = str(recovery)
        self.p = subprocess.Popen([str(host)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
        self.sel = selectors.DefaultSelector(); self.sel.register(self.p.stdout, selectors.EVENT_READ)
        self.buffer = b""; self.pending = []
        assert self.read(time.monotonic()+20)[0] == "ready"
    def send(self, kind, value=""):
        self.p.stdin.write(kind.encode()+b"\t"+base64.b64encode(value.encode())+b"\n");self.p.stdin.flush()
    def read(self, deadline):
        while time.monotonic()<deadline:
            if b"\n" in self.buffer:
                line,self.buffer=self.buffer.split(b"\n",1);kind,_,payload=line.partition(b"\t")
                return kind.decode(),base64.b64decode(payload).decode()
            if self.sel.select(.25):
                chunk=os.read(self.p.stdout.fileno(),65536)
                if not chunk:raise RuntimeError("controlled host exited")
                self.buffer+=chunk
        raise TimeoutError("controlled host did not respond")
    def expect(self, value):
        deadline=time.monotonic()+20
        while time.monotonic()<deadline:
            if value in self.pending:
                self.pending.remove(value);return
            kind,result=self.read(deadline)
            if kind=="test-report":
                if result==value:return
                if result=="personal-result:0":raise AssertionError(result)
                self.pending.append(result)
        raise TimeoutError(value)
    def command(self, name, result, value=""):
        self.send(name,value);self.expect(result)
    def open(self, db, user, defaults, initialize, result):
        self.command("test-personal65-open",result,f"{db}\t{user}\t{defaults}\t{int(initialize)}")
    def press(self, result, label="调整测试分账"):
        deadline=time.monotonic()+20
        while time.monotonic()<deadline:
            self.send("test-personal-press",label);kind,value=self.read(deadline)
            if kind=="test-report" and value=="personal-pressed":
                self.expect("personal-result:"+str(result));return
            if kind=="test-report" and value.startswith("personal-result:"):self.pending.append(value)
            time.sleep(.15)
        raise TimeoutError("controlled button unavailable")
    def close_view(self): self.command("test-personal-close","personal-closed")
    def stop(self):
        self.p.stdin.close()
        try:self.p.wait(timeout=8)
        except subprocess.TimeoutExpired:self.p.terminate();self.p.wait(timeout=3)
        if self.p.returncode!=0:
            sys.stderr.write(self.p.stderr.read().decode(errors="replace")[-3000:]);raise RuntimeError("controlled host failed")
def query(db, sql, args=()):
    with sqlite3.connect(f"file:{db}?mode=ro",uri=True) as c:return c.execute(sql,args).fetchone()[0]
def gate(db):return query(db,"SELECT blocked FROM authority_gate WHERE id=1")
def inputs(db):return query(db,"SELECT inputs FROM drafts WHERE user='alice' AND app='test-app'")
def marker(path, value):
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,"wb") as out:out.write(value)
def pause(*sessions):
    for s in sessions:s.command("test-personal65-pause","personal-paused")
def resume(s,ok=True):s.command("test-personal65-resume","personal-resumed" if ok else "personal-resume-denied")
def arm(s):s.command("test-personal65-arm","personal-armed")

def setup(name):
    install=work/(name+"-install");recovery=work/(name+"-recovery");directory=work/(name+"-db")
    marker(install,b"test-first-install");marker(recovery,b"test-recovery-approved")
    subprocess.run([str(provision),str(directory)],check=True)
    return install,recovery,directory,directory/"state.sqlite"
def hold(s):
    s.command("test-exclusive-hold","exclusive-holding")
    s.press(5) # actual page update reached the host; reply is retained

def release(s):
    s.command("test-exclusive-release","exclusive-released")
    s.expect("personal-result:4")

install,recovery,directory,db=setup("revoke")
a=Session("revoke",install,recovery)
try:
    a.open(directory,0,0,False,"personal-result:1");a.press(3);saved=inputs(db)
    hold(a);pause(a);arm(a);a.command("test-personal-revoke","personal-revoked")
    a.command("test-personal65-refresh","personal-refreshed")
    resume(a);release(a);assert inputs(db)==saved
    a.close_view();a.open(directory,0,1,False,"personal-result:3");a.press(1,"保存另一组");a.close_view()
finally:a.stop()
print("Pending page update after revoke and regrant rejected; new authorized update succeeded")

install,recovery,directory,db=setup("switch")
b=Session("switch",install,recovery)
try:
    b.open(directory,0,0,False,"personal-result:1");b.press(3);saved=inputs(db)
    hold(b);pause(b);arm(b);b.command("test-personal-switch","personal-switched")
    resume(b);release(b);assert inputs(db)==saved
    b.close_view();b.open(directory,1,1,False,"personal-result:2");b.press(1,"保存另一组");b.close_view()
    assert inputs(db)==saved
finally:b.stop()
print("Pending page update after identity switch rejected; new identity update succeeded")

install,recovery,directory,db=setup("crash")
c=Session("crash-owner",install,recovery)
try:
    c.open(directory,0,0,False,"personal-result:1");c.press(3);saved=inputs(db)
    hold(c)
    assert c.p.poll() is None
    c.p.kill();c.p.wait(timeout=8) # only this test-owned child, while it holds the lock
    assert c.p.returncode != 0
finally:
    if c.p.poll() is None:c.stop()
recovery.unlink()
d=Session("crash-takeover",install,recovery)
try:
    d.open(directory,0,1,False,"personal-create-failed");assert inputs(db)==saved
    marker(recovery,b"test-recovery-approved")
    d.open(directory,0,1,False,"personal-result:3");assert inputs(db)==saved
    d.press(1,"保存另一组");d.close_view()
finally:d.stop()
print("Killed owning child; takeover requires explicit recovery and preserves prior input")
