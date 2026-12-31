"""Offline queue recovery using the original public test packages, no real account."""
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
from versions import Versions
from test_version_handoff import HASHES

FIXTURE = os.environ.get("PAWKO_SPLIT_FIXTURE")
VERIFIER = os.environ.get("PAWKO_TEST_VERIFIER")


@unittest.skipUnless(FIXTURE and VERIFIER, "provide original public test package and verifier")
class OfflineResumeTest(unittest.TestCase):
    def test_offline_reconnect_and_process_interruption(self):
        files = {name: (Path(FIXTURE)/name).read_bytes() for name in HASHES}
        for name, data in files.items(): self.assertEqual(hashlib.sha256(data).hexdigest(), HASHES[name])
        first, second = files["1.nshpkg"], files["2.nshpkg"]
        root = files["root.pub"].decode()
        caps = json.loads(first[12:12+struct.unpack_from("<I", first, 8)[0]])["capabilities"]
        app = "com.example.pawko.splitfixture"
        allowed = {HASHES["1.nshpkg"], HASHES["2.nshpkg"]}
        def attested(user, app_id, request, package):
            return user == "alice" and app_id == app and hashlib.sha256(package).hexdigest() in allowed
        with tempfile.TemporaryDirectory() as d:
            db = str(Path(d)/"state.sqlite")
            def open_store(user="alice"):
                return Versions(db, user, VERIFIER, root, "0.11.1", lambda *args: True, attested)
            a = open_store()
            a.save(app,"Trip","synthetic-v1",{"total":30000,"weights":[2,2,1]})
            a.enqueue(app,"base")
            self.assertEqual(a.resume(app,"base",first,caps,True),"enabled")
            a.save(app,"Trip offline","synthetic-v2",{"total":31000,"weights":[3,2,1]})
            a.enqueue(app,"upgrade")
            with self.assertRaises(ValueError): a.resume(app,"upgrade",None,caps,"false")
            self.assertEqual(a.resume(app,"upgrade",None,caps,False),"waiting")
            self.assertEqual([r[0] for r in a.pending(app)],["upgrade"])
            self.assertEqual(a.reopen(app,caps),first)
            b = open_store("bob")
            self.assertEqual(b.pending(app),[])
            self.assertIsNone(b.open(app))
            b.save(app,"Other","other-draft",{"total":9000,"weights":[1,1,1]})
            b.close();a.close()
            script = r'''import hashlib,json,os,sys
from versions import Versions
app='com.example.pawko.splitfixture';allowed=set(json.loads(sys.argv[6]))
v=Versions(sys.argv[1],'alice',sys.argv[2],sys.argv[3],'0.11.1',lambda *a: True,
 lambda u,a,r,p: u=='alice' and a==app and hashlib.sha256(p).hexdigest() in allowed)
cap=json.loads(sys.argv[4]);pkg=open(sys.argv[5],'rb').read()
if sys.argv[7]=='after-preview':
 v.preview(app,'upgrade',pkg,cap);os._exit(71)
if sys.argv[7]=='during-enable':
 v.db.create_function('abrupt_exit',0,lambda:os._exit(72))
 v.db.execute('CREATE TEMP TRIGGER interrupt_activation BEFORE INSERT ON activations BEGIN SELECT abrupt_exit(); END')
 v.enable(app,'upgrade',cap)
raise AssertionError('interruption not reached')
'''
            env = dict(os.environ, PYTHONPATH=os.path.dirname(__file__), PYTHONDONTWRITEBYTECODE="1")
            args = [sys.executable,"-c",script,db,VERIFIER,root,json.dumps(caps),str(Path(FIXTURE)/"2.nshpkg"),json.dumps(sorted(allowed))]
            for phase, exitcode in (("after-preview",71),("during-enable",72)):
                child = subprocess.run(args+[phase],env=env,capture_output=True,text=True)
                self.assertEqual(child.returncode,exitcode,child.stderr)
                a = open_store()
                self.assertEqual(a.reopen(app,caps),first)
                self.assertEqual(a.open(app)[2],{"total":31000,"weights":[3,2,1]})
                self.assertEqual([r[0] for r in a.pending(app)],["upgrade"])
                self.assertEqual(a.db.execute("SELECT count(*) FROM activations").fetchone()[0],1)
                a.close()
            bad = second[:-1]+bytes([second[-1]^1])
            # Force the attestation failure and signature failure separately.
            a = open_store()
            with self.assertRaises(PermissionError): a.resume(app,"upgrade",bad,caps,True)
            self.assertEqual(a.reopen(app,caps),first)
            a.close()
            permissive = Versions(db,"alice",VERIFIER,root,"0.11.1",lambda *args: True,lambda *args: True)
            with self.assertRaises(ValueError): permissive.resume(app,"upgrade",bad,caps,True)
            permissive.close()
            a = open_store()
            self.assertEqual(a.resume(app,"upgrade",second,caps,True),"enabled")
            self.assertEqual(a.resume(app,"upgrade",second,caps,True),"already_enabled")
            self.assertEqual(a.reopen(app,caps),second)
            self.assertEqual(a.open(app)[2],{"total":31000,"weights":[3,2,1]})
            self.assertEqual(a.pending(app),[])
            self.assertEqual(a.db.execute("SELECT count(*) FROM activations").fetchone()[0],2)
            b = open_store("bob")
            self.assertEqual(b.open(app)[2]["total"],9000)
            self.assertIsNone(b.reopen(app,caps))
            b.close();a.close()
