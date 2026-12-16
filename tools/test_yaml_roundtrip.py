import sys
import unittest
from io import StringIO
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
            patch("yaml.safe_load_all", side_effect=RuntimeError("loader")),
            self.assertRaisesRegex(RuntimeError, "loader"),
        ):
            yaml_roundtrip.parse("valid")


class Transform(unittest.TestCase):
    def test_reject_invalid_limits_before_opening_the_binary(self) -> None:
        for flag, value in (
            ("--jobs", "0"),
            ("--jobs", "-1"),
            ("--show", "-1"),
            ("--cases", "-1"),
        ):
            with (
                self.subTest(flag=flag, value=value),
                patch("sys.stderr", new_callable=StringIO) as errors,
            ):
                with self.assertRaises(SystemExit) as status:
                    yaml_roundtrip.main([flag, value, "--binary", "missing-test-binary"])
                self.assertEqual(status.exception.code, 2)
                self.assertIn(f"error: {flag}", errors.getvalue())

    def compare(self, outputs: list[str]) -> int:
        inputs = [("a", "true # first"), ("b", "1 # second")]
        with (
            patch.object(yaml_roundtrip, "corpus_documents", return_value=inputs),
            patch.object(yaml_roundtrip, "swept_documents", return_value=[]),
            patch.object(yaml_roundtrip, "structural_documents", return_value=[]),
            patch.object(yaml_roundtrip, "strip_chunk", return_value=outputs),
            patch("sys.stdout", new=StringIO()),
        ):
            return yaml_roundtrip.main(
                ["--cases", "0", "--jobs", "1", "--binary", sys.executable]
            )

    def test_each_input_needs_exactly_one_output(self) -> None:
        self.assertEqual(self.compare(["true", "1"]), 0)
        for outputs in (["true"], ["true", "1", "2"]):
            with self.subTest(outputs=outputs), self.assertRaises(ValueError):
                self.compare(outputs)

    def test_boolean_integer_and_float_values_stay_distinct(self) -> None:
        for outputs in (["1", "1"], ["true", "true"], ["true", "1.0"]):
            with self.subTest(outputs=outputs):
                self.assertEqual(self.compare(outputs), 1)
