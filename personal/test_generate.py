import unittest
from generate import classify, FIRST, SECOND


class GenerationTest(unittest.TestCase):
    def test_failed_old_output_and_untrusted_imports(self):
        old = 'nsh\nSplit Page:\nAdult 1: 100\nAdult 2: 100\nChild: 100 (half weight)\nTotal: 300'
        self.assertEqual(classify(old, 'stop'), 'not_tsx')
        self.assertEqual(classify('import {Slider} from "evil"; const total=signal(300); <Slider onChange={f}/> <Slider/> <Slider/>; mount(App)', 'stop'), 'unsupported_dependency')
        self.assertEqual(classify('import {Slider} from "nsh/base"; <Slider onChange={f}/>; mount(App)', 'length'), 'incomplete')
        self.assertEqual(classify('import {Slider} from "nsh/base"; <Slider onChange={f}/> <Slider/>; mount(App)', 'stop'), 'missing_three_sliders')
        self.assertNotEqual(FIRST, SECOND)


if __name__ == '__main__': unittest.main()
