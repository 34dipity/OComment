import unittest
from unittest.mock import patch

from tools import check_action_pins

COMMIT = "a" * 40
TAG = "b" * 40


class TagResolution(unittest.TestCase):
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
