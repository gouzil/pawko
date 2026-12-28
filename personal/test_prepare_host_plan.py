import json
from pathlib import Path
import tempfile
import unittest
from prepare_host_plan import prepare

RECORD = Path(__file__).parent / 'evidence/plan-d8e6357c/travel-repair.json'

class PrepareHostPlanTest(unittest.TestCase):
    def test_retained_raw_and_invalid_revision(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            prepare(RECORD, root/'ok')
            for index in (1, 2):
                source=(root/f'ok/source-{index}/App.tsx').read_text()
                self.assertIn('host.call("pawko.split.open"', source)
                self.assertIn('host.call("pawko.split.update"', source)
            turns=json.loads(RECORD.read_text())
            plan=json.loads(turns[1]['raw'])
            plan['members'][2]['weight']=10
            turns[1]['raw']=json.dumps(plan)
            (root/'invalid.json').write_text(json.dumps(turns))
            with self.assertRaises(ValueError):
                prepare(root/'invalid.json',root/'rejected')
            self.assertFalse((root/'rejected').exists())
            turns=json.loads(RECORD.read_text())
            turns[1]['messages']=[m for m in turns[1]['messages'] if m.get('content')!=turns[0]['raw']]
            (root/'unlinked.json').write_text(json.dumps(turns))
            with self.assertRaisesRegex(ValueError,'revision does not follow'):
                prepare(root/'unlinked.json',root/'unlinked-output')
            self.assertFalse((root/'unlinked-output').exists())

if __name__ == '__main__':
    unittest.main()
