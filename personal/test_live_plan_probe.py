import json
from pathlib import Path
import tempfile
import unittest
from live_plan_probe import run

class LivePlanProbeTest(unittest.TestCase):
    def test_resume_rejects_non_synthetic_history_before_starting_server(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            invalid=[{"turn":1,"error":"cannot identify the requested child","raw":"{}","messages":[{"role":"user","content":"not the synthetic request"}]}]*2
            (root/'history.json').write_text(json.dumps(invalid))
            with self.assertRaisesRegex(ValueError,"synthetic request"):
                run('/nonexistent-server','/nonexistent-model',root/'output',root/'history.json')
            self.assertFalse((root/'output/server.log').exists())

if __name__=='__main__': unittest.main()
