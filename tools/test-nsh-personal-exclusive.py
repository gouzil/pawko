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

install=work/"install-record";recovery=work/"recovery-record";directory=work/"installation";db=directory/"state.sqlite"
marker(install,b"test-first-install")
a=Session("owner",install,recovery)
try:
    a.open(directory,0,0,False,"personal-create-failed")
    assert not directory.exists()
    subprocess.run([str(provision),str(directory)],check=True)
    a.open(directory,0,0,False,"personal-create-failed") # recovery approval absent
    assert db.exists()
    marker(recovery,b"test-recovery-approved")
    a.open(directory,0,0,False,"personal-result:1");a.press(3);saved=inputs(db)
    b=Session("contender",install,recovery)
    try:
        b.open(directory,0,1,False,"personal-create-failed")
        assert inputs(db)==saved
        pause(a);a.press(4)  # a request queued before revoke is denied while paused
        arm(a);a.command("test-personal-revoke","personal-revoked")
        a.command("test-personal65-refresh","personal-refreshed")  # grant again without replacing the old view ticket
        resume(a);a.press(4)  # old request rejected; execute now fail-closed
        assert inputs(db)==saved
        b.open(directory,0,1,False,"personal-create-failed")
    finally:b.stop()
    a.close_view()
finally:a.stop()
# Acquiring a released lock is insufficient without explicit recovery approval.
recovery.unlink()
c=Session("takeover",install,recovery)
try:
    c.open(directory,0,1,False,"personal-create-failed")
    marker(recovery,b"test-recovery-approved")
    c.open(directory,0,1,False,"personal-result:3")
    assert inputs(db)==saved
    pause(c)
    # Simulate a failed stop-marker write on this synthetic database.
    lock=sqlite3.connect(db,timeout=1);lock.execute("BEGIN IMMEDIATE")
    try:c.command("test-personal65-arm","personal-arm-failed")
    finally:lock.rollback();lock.close()
    resume(c,False)
    d=Session("failed-owner-contender",install,recovery)
    try:d.open(directory,0,1,False,"personal-create-failed")
    finally:d.stop()
    assert inputs(db)==saved
    c.close_view()
finally:c.stop()
e=Session("after-failure-exit",install,recovery)
try:
    e.open(directory,0,1,False,"personal-result:3")
    assert inputs(db)==saved
    e.close_view()
finally:e.stop()
print("Exclusive host controlled AppView PASS: contention, revoke, failed marker, exit and explicit recovery")
