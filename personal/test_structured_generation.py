import unittest
from structured_generation import FIRST, SECOND, parse_result

class StructuredGenerationTest(unittest.TestCase):
    def test_json_framing_only(self):
        self.assertEqual(parse_result('{"source":"example"}'), "example")
        with self.assertRaises(ValueError): parse_result('{"source":"x","extra":1}')
        with self.assertRaises(ValueError): parse_result('{"source":3}')
        self.assertNotEqual(FIRST, SECOND)

if __name__ == "__main__": unittest.main()
