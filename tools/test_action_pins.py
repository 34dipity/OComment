import unittest
from email.message import Message
from io import StringIO
from unittest.mock import patch
from urllib.error import HTTPError

from tools import check_action_pins

COMMIT = "a" * 40
TAG = "b" * 40


class TagResolution(unittest.TestCase):
    def test_fetch_closes_missing_and_refused_responses(self) -> None:
        for code in (404, 503):
            error = HTTPError(check_action_pins.API, code, "refused", Message(), None)
            with (
                self.subTest(code=code),
                patch.object(check_action_pins, "github_token", return_value=None),
                patch("urllib.request.urlopen", side_effect=error),
            ):
                if code == 404:
                    self.assertIsNone(check_action_pins.fetch("/missing"))
                else:
                    with self.assertRaisesRegex(check_action_pins.Refused, "503 refused"):
                        check_action_pins.fetch("/unavailable")
                self.assertTrue(error.closed)

    def test_unavailable_refs_do_not_hide_mismatches(self) -> None:
        pins = dict.fromkeys(("a/x", "b/y"), (COMMIT, "v1.2.3"))
        mismatch = {"object": {"type": "commit", "sha": TAG}}
        offline = TimeoutError("offline")
        for replies in ([offline, mismatch], [mismatch, offline], [offline, offline]):
            with (
                self.subTest(replies=replies),
                patch.object(check_action_pins, "PINS", pins),
                patch.object(check_action_pins, "fetch", side_effect=replies),
                patch("sys.argv", ["check_action_pins.py", "--best-effort"]),
                patch("sys.stdout", new_callable=StringIO) as report,
                patch("sys.stderr", new_callable=StringIO) as errors,
            ):
                self.assertEqual(check_action_pins.main(), int(mismatch in replies))
                self.assertEqual(TAG in errors.getvalue(), mismatch in replies)
                self.assertEqual(report.getvalue().count("not checked"), replies.count(offline))
                self.assertNotIn("action pins are", report.getvalue())

    def test_an_untagged_action_must_match_the_commit_response(self) -> None:
        name = "dtolnay/rust-toolchain"
        for reply in (None, {}, {"sha": TAG}, {"sha": COMMIT}):
            with (
                self.subTest(reply=reply),
                patch.object(check_action_pins, "fetch", return_value=reply),
            ):
                failures = check_action_pins.check(name, COMMIT, "stable")
                self.assertEqual(bool(failures), reply != {"sha": COMMIT})

    def test_a_tag_must_resolve_to_a_commit(self) -> None:
        tag = {"object": {"type": "tag", "sha": TAG}}
        tree = {"object": {"type": "tree", "sha": COMMIT}}
        cases: tuple[list[object], ...] = (
            [None],
            [tree],
            [tag, None],
            [tag, tree],
            [tag, tag],
            [{}],
            [{"object": {"type": "commit", "sha": True}}],
            [{"object": {"type": "commit", "sha": "abc"}}],
        )
        for replies in cases:
            with (
                self.subTest(replies=replies),
                patch.object(check_action_pins, "fetch", side_effect=replies),
            ):
                self.assertIsNone(
                    check_action_pins.commit_for_tag("example/action", "v1.2.3"),
                )

    def test_both_tag_forms_resolve_to_the_commit(self) -> None:
        commit = {"object": {"type": "commit", "sha": COMMIT}}
        tag = {"object": {"type": "tag", "sha": TAG}}
        for replies in ([commit], [tag, commit]):
            with (
                self.subTest(replies=replies),
                patch.object(check_action_pins, "fetch", side_effect=replies),
            ):
                self.assertEqual(
                    check_action_pins.commit_for_tag("example/action", "v1.2.3"),
                    COMMIT,
                )
