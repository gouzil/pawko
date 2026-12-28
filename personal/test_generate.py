import unittest
from pathlib import Path
from generate import classify, classify_repair, classify_fragment, classify_inline, classify_business_view, FIRST, SECOND, BUSINESS_FIRST, BUSINESS_SECOND


class GenerationTest(unittest.TestCase):
    def test_business_failure_samples_are_not_accepted(self):
        evidence = Path(__file__).parent / "evidence" / "business-1890"
        for name in ("turn-1.txt", "turn-2.txt", "repair.txt"):
            self.assertEqual(classify_repair((evidence / name).read_text(), "stop"), "invalid_signal_api")

    def test_business_view_failure_samples_are_not_accepted(self):
        evidence = Path(__file__).parent / "evidence" / "business-1890"
        for name in ("view-1.txt", "view-2.txt"):
            self.assertEqual(classify_business_view((evidence / name).read_text(), "stop"), "incompatible_nsh_api")

    def test_failed_old_output_and_untrusted_imports(self):
        old = 'nsh\nSplit Page:\nAdult 1: 100\nAdult 2: 100\nChild: 100 (half weight)\nTotal: 300'
        self.assertEqual(classify(old, 'stop'), 'not_tsx')
        self.assertEqual(classify('import {Slider} from "evil"; const total=signal(300); <Slider onChange={f}/> <Slider/> <Slider/>; mount(App)', 'stop'), 'unsupported_dependency')
        self.assertEqual(classify('import {Slider} from "nsh/base"; <Slider onChange={f}/>; mount(App)', 'length'), 'incomplete')
        self.assertEqual(classify('import {Slider} from "nsh/base"; <Slider onChange={f}/> <Slider/>; mount(App)', 'stop'), 'missing_three_sliders')
        self.assertEqual(classify_repair('import {Canvas} from "nsh"; <Canvas/>; mount(App)', 'stop'), 'manual_semantic_and_isolation_checks_required')
        self.assertEqual(classify_repair('<View/>; mount(App)', 'length'), 'incomplete')
        self.assertEqual(classify_repair('const [x, setX] = signal(1); <View/>; mount(App)', 'stop'), 'invalid_signal_api')
        self.assertEqual(classify_repair('Storage.getItem("total"); <View/>; mount(App)', 'stop'), 'missing_storage_import')
        self.assertEqual(classify_fragment("plain text", "stop"), "not_tsx")
        self.assertEqual(classify_inline("<View onPress={resetHalf}/>", "length"), "incomplete")
        self.assertEqual(classify_inline("<View onPress={resetHalf}/>", "stop"), "manual_semantic_and_isolation_checks_required")
        self.assertNotEqual(FIRST, SECOND)
        self.assertNotEqual(BUSINESS_FIRST, BUSINESS_SECOND)
        self.assertIn("split", BUSINESS_FIRST)
        self.assertIn("storage key", BUSINESS_SECOND)


if __name__ == '__main__': unittest.main()
