import unittest

from tools import differential


class Protocol(unittest.TestCase):
    def test_default_policy_is_canonical(self) -> None:
        case = {"id": "a", "language": "rust", "source_utf8": ""}
        options = differential.request(case)["options"]
        self.assertEqual(options, {"policy": "conservative", "layout": "lines"})
