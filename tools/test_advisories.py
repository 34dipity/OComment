import json
import unittest
from io import BytesIO
from unittest.mock import patch

from tools import check_advisories


class BatchReplies(unittest.TestCase):
    def test_bad_replies_fail_with_a_diagnostic(self) -> None:
        replies: tuple[object, ...] = (
            None,
            [],
            {},
            {"results": {}},
            {"results": []},
            {"results": [{}, {}]},
            {"results": [None]},
            {"results": [{"error": "offline"}]},
            {"results": [{"vulns": {}}]},
            {"results": [{"vulns": [None]}]},
            {"results": [{"vulns": [{}]}]},
            {"results": [{"vulns": [{"id": False}]}]},
            {"results": [{"vulns": [{"id": " "}]}]},
            {"results": [{"next_page_token": True}]},
        )
        for reply in replies:
            with (
                self.subTest(reply=reply),
                patch("urllib.request.urlopen", return_value=BytesIO(json.dumps(reply).encode())),
                self.assertRaisesRegex(ValueError, "OSV"),
            ):
                check_advisories.advisories([("npm", "one", "1.0.0")])


class AdvisoryExceptions(unittest.TestCase):
    def test_a_crate_exemption_does_not_cover_an_npm_namesake(self) -> None:
        response = b'{"results":[{"vulns":[{"id":"RUSTSEC-2025-0141"}]}]}'
        with patch("urllib.request.urlopen", return_value=BytesIO(response)):
            found = check_advisories.advisories([("npm", "bincode", "1.0.0")])
        failures = check_advisories.judge(found)
        self.assertTrue(any("npm:bincode" in failure for failure in failures), failures)

    def test_an_exemption_does_not_extend_to_another_package(self) -> None:
        one = ("crates.io", "one")
        two = ("crates.io", "two")
        with patch.object(check_advisories, "ACCEPTED", {"advisory": (one, "reason")}):
            self.assertEqual(check_advisories.judge({"advisory": {one}}), [])
            failures = check_advisories.judge({"advisory": {one, two}})
            self.assertEqual(len(failures), 1)
            self.assertIn("two", failures[0])
