"""Integration of the existing public signed test packages; not model-generation acceptance."""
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

FIXTURE = os.environ.get("PAWKO_SPLIT_FIXTURE")
VERIFIER = os.environ.get("PAWKO_TEST_VERIFIER")
HASHES = {
    "1.nshpkg": "8ad6c2945879189efc15970ac1f170b99175db250c288ef64ecc5f7bab63be51",
    "2.nshpkg": "909a9c3d635d6955c7f3c29b5e45867af564bb5d6a1a3c8c410fc7b387b995b7",
    "root.pub": "8c1aeba473be9135e4a5e1ee9a3aea4cdd8ee7da862c4b3087a5f377ebcd40f1",
}


@unittest.skipUnless(FIXTURE and VERIFIER, "provide public signed fixture and verifier")
class HandoffTest(unittest.TestCase):
    def test_drafts_verified_restart_failed_candidate_and_rollback(self):
        fixture = Path(FIXTURE)
        raw = {name: (fixture / name).read_bytes() for name in HASHES}
        for name, data in raw.items():
            self.assertEqual(hashlib.sha256(data).hexdigest(), HASHES[name])
        v1, v2, root = raw["1.nshpkg"], raw["2.nshpkg"], raw["root.pub"].decode()
        length = struct.unpack_from("<I", v1, 8)[0]
        approved = json.loads(v1[12:12 + length])["capabilities"]
        app = "com.example.pawko.splitfixture"
        attested_hashes = {HASHES["1.nshpkg"], HASHES["2.nshpkg"]}
        def attested(user, app_id, request, blob):
            return user == "alice" and app_id == app and hashlib.sha256(blob).hexdigest() in attested_hashes
        with tempfile.TemporaryDirectory() as directory:
            db = str(Path(directory) / "state.sqlite")
            def store(user="alice", allow=True):
                return Versions(db, user, VERIFIER, root, "0.11.1", lambda *args: allow, attested)
            alice = store()
            alice.save(app, "Synthetic trip", "draft v1", {"total":30000,"weights":[2,2,1]})
            alice.enqueue(app, "one")
            alice.preview(app, "one", v1, approved)
            self.assertTrue(alice.enable(app, "one", approved))
            alice.save(app, "Synthetic trip", "draft v2", {"total":31000,"weights":[3,2,1]})
            alice.enqueue(app, "two")
            # Untrusted artifact fails before storage; old verified version and draft survive.
            tampered = v2[:-1] + bytes([v2[-1] ^ 1])
            with self.assertRaises(PermissionError): alice.preview(app, "two", tampered, approved)
            # Deliberately over-permissive test attestation isolates official signature rejection.
            simulated_bad_attestation = Versions(db, "alice", VERIFIER, root, "0.11.1", lambda *args: True, lambda *args: True)
            with self.assertRaises(ValueError): simulated_bad_attestation.preview(app, "two", tampered, approved)
            simulated_bad_attestation.close()
            self.assertEqual(alice.reopen(app, approved), v1)
            self.assertEqual(alice.open(app)[2], {"total":31000,"weights":[3,2,1]})
            alice.preview(app, "two", v2, approved)
            denied = store(allow=False)
            with self.assertRaises(PermissionError): denied.enable(app, "two", approved)
            denied.close()
            self.assertEqual(alice.reopen(app, approved), v1)
            bob = store("bob")
            self.assertIsNone(bob.open(app))
            self.assertIsNone(bob.reopen(app, approved))
            bob.save(app, "Bob synthetic", "private draft", {"total":9000,"weights":[1,1,1]})
            self.assertEqual(bob.open(app)[2]["total"], 9000)
            self.assertEqual(alice.open(app)[2]["total"], 31000)
            bob.close()
            alice.close()
            # Actual new interpreter process exercises persistence and idempotent upgrade retry.
            script = r'''import hashlib,json,sys
from versions import Versions
app='com.example.pawko.splitfixture'
allowed=set(json.loads(sys.argv[5]))
v=Versions(sys.argv[1],'alice',sys.argv[2],sys.argv[3],'0.11.1',lambda *a: True,
           lambda u,a,r,p: u=='alice' and a==app and hashlib.sha256(p).hexdigest() in allowed)
cap=json.loads(sys.argv[4])
assert v.open(app)[2]=={'total':31000,'weights':[3,2,1]}
assert hashlib.sha256(v.reopen(app,cap)).hexdigest()==sys.argv[6]
assert v.enable(app,'two',cap) is True
assert v.enable(app,'two',cap) is False
v.close()
'''
            env = dict(os.environ, PYTHONPATH=os.path.dirname(__file__), PYTHONDONTWRITEBYTECODE="1")
            subprocess.run([sys.executable,"-c",script,db,VERIFIER,root,json.dumps(approved),json.dumps(sorted(attested_hashes)),HASHES["1.nshpkg"]],
                           env=env,check=True,capture_output=True,text=True)
            alice = store()
            self.assertEqual(alice.reopen(app, approved), v2)
            self.assertEqual(alice.open(app)[2], {"total":31000,"weights":[3,2,1]})
            alice.enqueue(app, "rollback")
            alice.preview(app, "rollback", v1, approved)
            with self.assertRaises(ValueError): alice.enable(app, "rollback", approved)
            self.assertEqual(alice.reopen(app, approved), v2)
            self.assertEqual(alice.db.execute("SELECT count(*) FROM activations").fetchone()[0], 2)
            alice.close()
