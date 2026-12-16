import unittest
from unittest.mock import patch

from tools import check_advisories


class AdvisoryExceptions(unittest.TestCase):
    def test_an_exemption_does_not_extend_to_another_package(self) -> None:
        with patch.object(check_advisories, "ACCEPTED", {"advisory": ("one", "reason")}):
            self.assertEqual(check_advisories.judge({"advisory": {"one"}}), [])
            failures = check_advisories.judge({"advisory": {"one", "two"}})
            self.assertEqual(len(failures), 1)
            self.assertIn("two", failures[0])
