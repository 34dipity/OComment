import unittest
from unittest.mock import patch

from tools import yaml_roundtrip


class Parse(unittest.TestCase):
    def test_invalid_documents_do_not_enter_the_comparison(self) -> None:
        for document in ("[", "invalid: 1999-02-29", "a: !!int bad"):
            with self.subTest(document=document):
                self.assertIsNone(yaml_roundtrip.parse(document))
        self.assertEqual(yaml_roundtrip.parse("null\n---\n1"), [None, 1])

    def test_unexpected_loader_failures_are_visible(self) -> None:
        with (
            patch.object(
                yaml_roundtrip.yaml, "safe_load_all", side_effect=RuntimeError("loader")
            ),
            self.assertRaisesRegex(RuntimeError, "loader"),
        ):
            yaml_roundtrip.parse("valid")
