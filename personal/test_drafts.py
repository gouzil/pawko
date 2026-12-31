import os
import tempfile
import unittest
from drafts import Drafts


class DraftTest(unittest.TestCase):
    def test_reopen_isolation_and_idempotent_queue(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "test.sqlite")
            alice = Drafts(path, "alice")
            alice.save("trip", "旅行分账", "version one", {"total": 30000, "weights": [2, 2, 1]})
            digest = alice.enqueue("trip", "request-1")
            self.assertEqual(alice.enqueue("trip", "request-1"), digest)
            alice.save("trip", "改名", "version one", {"total": 30000, "weights": [3, 2, 1]})
            self.assertEqual(len(alice.pending("trip")), 1)
            alice.close()
            bob = Drafts(path, "bob")
            self.assertIsNone(bob.open("trip"))
            self.assertEqual(bob.pending("trip"), [])
            bob.close()
            alice = Drafts(path, "alice")
            self.assertEqual(alice.open("trip")[2]["total"], 30000)
            self.assertEqual(alice.open("trip")[0], "改名")
            self.assertEqual(alice.pending("trip")[0][1], "version one")
            alice.save("trip", "改名", "version two", {})
            with self.assertRaises(ValueError):
                alice.enqueue("trip", "request-1")
            alice.close()


if __name__ == "__main__":
    unittest.main()
