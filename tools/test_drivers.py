import sys
import unittest

from tools.differential import OCAML, RUST, run


class DocumentationLimits(unittest.TestCase):
    def test_positive_machine_word_limits(self) -> None:
        first_above_ocaml_int = (sys.maxsize + 1) // 2
        largest = 2 * sys.maxsize + 1
        limits = (None, 1, first_above_ocaml_int, largest, 0, -1, largest + 1)
        for limit in limits:
            request = {
                "id": "docs",
                "operation": "transform",
                "language": "rust",
                "source_base64": "Ly8vIEEuCi8vLyBCLgpmbiBmKCkge30K",
                "options": {
                    "policy": "conservative",
                    "layout": "lines",
                    "allow": {"max_doc_lines": limit},
                },
            }
            with self.subTest(limit=limit):
                rust, = run(RUST, [request])
                ocaml, = run(OCAML, [request])
                if limit is None or 1 <= limit <= largest:
                    self.assertIn("ok", rust)
                    self.assertIn("ok", ocaml)
                    expected = "CgpmbiBmKCkge30K" if limit == 1 else request["source_base64"]
                    self.assertEqual(ocaml["ok"]["output_base64"], expected)
                    self.assertEqual(ocaml, rust)
                else:
                    self.assertIn("error", rust)
                    self.assertIn("error", ocaml)


class BinaryFields(unittest.TestCase):
    def test_binary_payloads(self) -> None:
        for driver in (RUST, OCAML):
            for payload in ("YQ==Yg==", "YQ", "YR==", "Y!Q=", "YQ= ", "YQ=A", "=AAA"):
                for field in ("source", "replacement"):
                    edit = {
                        "span": {"start": 0, "end": 0},
                        "replacement_base64": payload if field == "replacement" else "",
                    }
                    valid = {
                        "id": "valid",
                        "operation": "apply_edits",
                        "language": "rust",
                        "options": {},
                        "source_base64": "/wA=",
                        "edits": [],
                    }
                    invalid = {
                        **valid,
                        "id": "invalid",
                        "source_base64": payload if field == "source" else "",
                        "edits": [edit],
                    }
                    with self.subTest(driver=driver, field=field, payload=payload):
                        refusal, reply = run(driver, [invalid, valid])
                        self.assertIn("error", refusal)
                        self.assertEqual(reply["ok"], {"output_base64": "/wA="})
