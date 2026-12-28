import json
import os
import subprocess
import tempfile
import threading
import unittest
from versions import Versions

NSH = os.environ.get("PAWKO_TEST_NSH")
VERIFIER = os.environ.get("PAWKO_TEST_VERIFIER")


@unittest.skipUnless(NSH and VERIFIER, "set PAWKO_TEST_NSH and PAWKO_TEST_VERIFIER")
class VersionTest(unittest.TestCase):
    def test_signed_candidates_restart_and_concurrent_retry(self):
        with tempfile.TemporaryDirectory() as d:
            def cmd(*args):
                return subprocess.run([NSH, *args], cwd=d, check=True, capture_output=True, text=True)
            cmd("init", "sample", "--template", "ts")
            cmd("keygen", "root")
            cmd("keygen", "release")
            cmd("certify", "--root", "root.secret", "--key", "release.pub", "--apps", "com.example.test", "--out", "release.cert")
            def package(number, capability=None):
                config_path = os.path.join(d, "sample", "nsh.json")
                with open(config_path) as f: config = json.load(f)
                if capability is not None:
                    config["capabilities"] = capability
                else:
                    config.pop("capabilities", None)
                with open(config_path, "w") as f: json.dump(config, f)
                cmd("publish", "sample", "--offline", "--id", "com.example.test", "--build", str(number),
                    "--key", "release.secret", "--cert", "release.cert", "-o", f"{number}.nshpkg")
                with open(os.path.join(d, f"{number}.nshpkg"), "rb") as f: return f.read()
            v1 = package(1)
            permission = {"network": {"hosts": ["api.example.com"]}}
            v2 = package(2, permission)
            import struct
            header = json.loads(v2[12:12 + struct.unpack_from("<I", v2, 8)[0]])
            permission = header["capabilities"]
            with open(os.path.join(d, "root.pub")) as f: root = f.read()
            db = os.path.join(d, "versions.sqlite")
            def store(user="alice", allowed=True):
                return Versions(db, user, VERIFIER, root, "0.11.1", lambda *args: allowed, lambda *args: True)
            app = "com.example.test"
            a = store()
            a.save(app, "trip", "draft one", {"total":30000})
            a.enqueue(app, "r1")
            denied = Versions(db, "alice", VERIFIER, root, "0.11.1", lambda *args: True, lambda *args: False)
            with self.assertRaises(PermissionError): denied.preview(app, "r1", v1, None)
            denied.close()
            a.preview(app, "r1", v1, None)
            self.assertTrue(a.enable(app, "r1", None))
            self.assertFalse(a.enable(app, "r1", None))
            self.assertEqual(a.reopen(app, None), v1)
            a.save(app, "trip", "draft two", {"total":30000})
            a.enqueue(app, "r2")
            with self.assertRaises(ValueError): a.preview(app, "r2", v2, None)
            self.assertEqual(a.reopen(app, None), v1)
            self.assertEqual(a.open(app)[1], "draft two")
            candidate2 = a.preview(app, "r2", v2, permission)
            denied = store(allowed=False)
            with self.assertRaises(PermissionError): denied.enable(app, "r2", permission)
            denied.close()
            with self.assertRaises(ValueError): a.enable(app, "r2", None)
            self.assertEqual(a.reopen(app, None), v1)
            other = store("bob")
            self.assertIsNone(other.reopen(app, None))
            self.assertIsNone(other.open(app))
            other.close()
            a.close()
            # Two connections race the first activation of the approved candidate.
            barrier = threading.Barrier(2)
            outcomes = []
            def retry():
                obj = store()
                barrier.wait()
                outcomes.append(obj.enable(app, "r2", permission))
                obj.close()
            threads = [threading.Thread(target=retry) for _ in range(2)]
            for t in threads: t.start()
            for t in threads: t.join()
            self.assertEqual(sorted(outcomes), [False, True])
            a = store()
            self.assertEqual(a.reopen(app, permission), v2)
            self.assertEqual(a.open(app)[2]["total"], 30000)
            self.assertEqual(a.db.execute("SELECT count(*) FROM activations").fetchone()[0], 2)
            a.enqueue(app, "r3")
            a.preview(app, "r3", v1, None)
            with self.assertRaises(ValueError): a.enable(app, "r3", None)
            self.assertEqual(a.reopen(app, permission), v2)
            a.close()
            script = """import json, sys
from versions import Versions
v=Versions(sys.argv[1], 'alice', sys.argv[2], sys.argv[3], '0.11.1', lambda *args: True, lambda *args: True)
assert v.enable('com.example.test', 'r2', json.loads(sys.argv[4])) is False
assert v.reopen('com.example.test', json.loads(sys.argv[4])) is not None
v.close()
"""
            env = dict(os.environ, PYTHONPATH=os.path.dirname(__file__))
            subprocess.run([os.sys.executable, "-c", script, db, VERIFIER, root, json.dumps(permission)],
                           env=env, check=True, capture_output=True, text=True)
            cmd("revoke", "--root", "root.secret", "--sequence", "1", "--package", candidate2["identity"], "--out", "revocations.json")
            with open(os.path.join(d, "revocations.json")) as f: revoked = f.read()
            obj = Versions(db, "alice", VERIFIER, root, "0.11.1", lambda *args: True, lambda *args: True, revoked)
            with self.assertRaises(ValueError): obj.reopen(app, permission)
            self.assertEqual(obj.open(app)[2]["total"], 30000)
            obj.close()
