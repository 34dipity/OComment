import unittest

from tools.differential import OCAML, RUST, run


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
