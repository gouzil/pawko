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

host, work = map(Path, sys.argv[1:])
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

install=work/"install-record";recovery=work/"recovery-record";db=work/"success.sqlite"
a=Session("success-a",install,recovery)
try:
    a.open(db,0,0,True,"personal-create-failed")  # no protected first-install approval
    assert not db.exists()
    marker(install,b"test-first-install")
    a.open(db,0,0,False,"personal-create-failed")  # missing database is never initialized by open
    assert not db.exists()
    legacy=work/"legacy.sqlite"
    with sqlite3.connect(legacy) as c:c.execute("CREATE TABLE legacy (value TEXT)");c.execute("INSERT INTO legacy VALUES ('safe')")
    a.open(legacy,0,0,False,"personal-create-failed")
    assert query(legacy,"SELECT value FROM legacy")=="safe"
    assert query(legacy,"SELECT count(*) FROM sqlite_master WHERE name='authority_gate'")==0
    a.open(db,0,0,True,"personal-result:1");a.press(3)
    saved=inputs(db)
    b=Session("success-b",install,recovery)
    try:
        b.open(db,0,1,True,"personal-create-failed")  # existing install cannot be initialized twice
        b.open(db,0,1,False,"personal-result:3")
        pause(a,b);arm(a);assert gate(db)==1
        b.press(4)  # supervisor is stopped while the durable gate is armed
        a.command("test-personal-revoke","personal-revoked");assert gate(db)==0
        resume(b);b.press(4)  # old callback in the other process is stale
        pause(b);a.command("test-personal65-refresh","personal-refreshed")
        resume(b);b.press(4)  # regrant does not resurrect the old ticket
        pause(b);arm(a);a.command("test-personal-switch","personal-switched");assert gate(db)==0
        resume(b);b.press(4)  # old identity in another process rejected
        resume(a);a.press(4)  # old identity in this process rejected
        assert inputs(db)==saved
        b.close_view()
    finally:b.stop()
    a.close_view()
finally:a.stop()
# Return to Alice only after controlled peers have stopped; explicit identity switch.
c=Session("success-c",install,recovery)
try:
    c.open(db,1,1,False,"personal-result:2")  # Bob sees no Alice draft
    c.press(1,"保存另一组");c.close_view()
    c.open(db,1,1,False,"personal-result:1")
    pause(c);arm(c);c.command("test-personal-switch","personal-switched");c.close_view()
    c.open(db,0,1,False,"personal-result:3")
    assert inputs(db)==saved;c.close_view()
finally:c.stop()
print("Controlled cross-process successful revoke/switch PASS: stale callbacks denied and inputs preserved")

# Fault injection: lock only this new synthetic SQLite file after the stop marker commits.
install2=work/"failure-install";recovery2=work/"failure-recovery";db2=work/"failure.sqlite"
marker(install2,b"test-first-install")
x=Session("failure-x",install2,recovery2);y=None
try:
    x.open(db2,0,0,True,"personal-result:1");x.press(3);saved2=inputs(db2)
    y=Session("failure-y",install2,recovery2);y.open(db2,0,1,False,"personal-result:3")
    pause(x,y);arm(x);assert gate(db2)==1
    lock=sqlite3.connect(db2,timeout=1);lock.execute("BEGIN IMMEDIATE")
    try:x.command("test-personal-revoke","personal-revoke-failed")
    finally:lock.rollback();lock.close()
    assert gate(db2)==1 and inputs(db2)==saved2
    x.close_view();x.stop();x=None  # the failed origin process has exited
    resume(y,False);y.press(4)  # paused host refuses the old callback
    z=Session("failure-reopen",install2,recovery2)
    try:z.open(db2,0,1,False,"personal-create-failed")
    finally:z.stop()
    assert gate(db2)==1 and inputs(db2)==saved2
    y.close_view();y.stop();y=None
    r=Session("failure-recovery",install2,recovery2)
    try:
        r.command("test-personal65-recover","personal-recovery-denied",f"{db2}\t0")
        assert gate(db2)==1
        marker(recovery2,b"test-recovery-approved")
        r.command("test-personal65-recover","personal-recovered",f"{db2}\t0")
        assert gate(db2)==0 and inputs(db2)==saved2
        r.open(db2,0,1,False,"personal-result:3");r.close_view()
    finally:r.stop()
finally:
    if y is not None:y.stop()
    if x is not None:x.stop()
print("Controlled persisted-marker failure PASS: peer stopped, old callbacks denied, explicit recovery preserved inputs")
