import json
import unittest
from email.message import Message
from http.client import IncompleteRead
from io import BytesIO, StringIO
from unittest.mock import patch
from urllib.error import HTTPError

from tools import check_advisories


class LockedPackages(unittest.TestCase):
    def test_a_duplicate_version_fails_before_sending_a_query(self) -> None:
        cargo = '[[package]]\nname = "local"'
        npm = '{"packages":{"node_modules/one":{"version":"1.0.0","version":"2.0.0"}}}'
        with (
            patch("sys.argv", ["check_advisories.py", "--best-effort"]),
            patch("pathlib.Path.read_text", side_effect=[cargo, npm]),
            patch("urllib.request.urlopen", side_effect=TimeoutError("offline")) as request,
            patch("sys.stderr", new_callable=StringIO) as errors,
            patch("sys.stdout", new_callable=StringIO),
        ):
            self.assertEqual(check_advisories.main(), 1)
            self.assertIn("package-lock.json", errors.getvalue())
            self.assertIn("duplicate JSON field 'version'", errors.getvalue())
            request.assert_not_called()

    def test_best_effort_never_waives_an_invalid_local_file(self) -> None:
        cases = (
            ("", "{}", "Cargo.lock"),
            ('[[package]]\nname = "local"', "{}", "package-lock.json"),
            ('[[package]]\nname = "local"', "{", "package-lock.json"),
            ("[", "{}", "Cargo.lock"),
        )
        for cargo, npm, name in cases:
            with (
                self.subTest(cargo=cargo, npm=npm),
                patch("sys.argv", ["check_advisories.py", "--best-effort"]),
                patch("pathlib.Path.read_text", side_effect=[cargo, npm]),
                patch("urllib.request.urlopen") as request,
                patch("sys.stderr", new_callable=StringIO) as errors,
            ):
                self.assertEqual(check_advisories.main(), 1)
                self.assertIn(name, errors.getvalue())
                request.assert_not_called()

    def test_invalid_crate_queries_fail_before_the_batch_is_sent(self) -> None:
        locks = (
            "version = 4",
            'package = ["a"]',
            '[[package]]\nsource = "registry"\nname = "a"',
            '[[package]]\nsource = "registry"\nname = ""\nversion = "1.0.0"',
            '[[package]]\nsource = "registry"\nname = "a"\nversion = true',
        )
        for lock in locks:
            with (
                self.subTest(lock=lock),
                patch("pathlib.Path.read_text", return_value=lock),
                self.assertRaisesRegex(ValueError, "Cargo.lock"),
            ):
                check_advisories.crates()

    def test_an_incomplete_npm_lockfile_cannot_drop_queries(self) -> None:
        locks: tuple[object, ...] = (
            {},
            {"packages": []},
            {"packages": {"node_modules/a": None}},
            {"packages": {"node_modules/a": {"link": True, "resolved": "missing"}}},
            {"packages": {"node_modules/a": {}}},
            {"packages": {"node_modules/a": {"version": True}}},
            {"packages": {"node_modules/a": {"version": ""}}},
            {"packages": {"node_modules/a": {"name": None, "version": "1"}}},
        )
        for lock in locks:
            with (
                self.subTest(lock=lock),
                patch("pathlib.Path.read_text", return_value=json.dumps(lock)),
                self.assertRaisesRegex(ValueError, "package-lock.json"),
            ):
                check_advisories.npm_packages()

    def test_workspace_links_use_the_target_record_once(self) -> None:
        lock = {
            "packages": {
                "": {},
                "node_modules/a": {"link": True, "resolved": "packages/a"},
                "packages/a": {"name": "a", "version": "1.0.0"},
            },
        }
        with patch("pathlib.Path.read_text", return_value=json.dumps(lock)):
            self.assertEqual(check_advisories.npm_packages(), [("npm", "a", "1.0.0")])

    def test_registry_queries_must_match_the_downloaded_package(self) -> None:
        url = "https://registry.npmjs.org/semver/-/semver-7.8.6.tgz"
        records = (
            {"name": "other", "version": "7.8.6", "resolved": url},
            {"version": "7.8.5", "resolved": url},
            {"version": "7.8.6", "resolved": url.replace("semver", "other")},
            {"name": "other", "version": "7.8.6"},
            {"version": "7.8.6"},
        )
        for record in records:
            lock = {"packages": {"node_modules/semver": record}}
            with (
                self.subTest(record=record),
                patch("pathlib.Path.read_text", return_value=json.dumps(lock)),
                self.assertRaisesRegex(ValueError, "resolved.*node_modules/semver"),
            ):
                check_advisories.npm_packages()

    def test_aliases_resolve_to_the_published_name(self) -> None:
        lock = {
            "packages": {
                "": {"version": "1.0.0"},
                "node_modules/other-name": {
                    "name": "semver",
                    "version": "7.8.6",
                    "resolved": "https://registry.npmjs.org/semver/-/semver-7.8.6.tgz",
                },
                "node_modules/other-name/node_modules/@scope/pkg": {
                    "version": "2.0.0",
                    "resolved": "https://registry.npmjs.org/@scope/pkg/-/pkg-2.0.0.tgz",
                },
            },
        }
        with patch("pathlib.Path.read_text", return_value=json.dumps(lock)):
            self.assertEqual(
                check_advisories.npm_packages(),
                [("npm", "semver", "7.8.6"), ("npm", "@scope/pkg", "2.0.0")],
            )


class BatchReplies(unittest.TestCase):
    def test_duplicate_fields_cannot_hide_an_advisory(self) -> None:
        reply = rb'{"results":[{"vulns":[{"id":"unexpected"}],"vuln\u0073":[]}]}'
        with (
            patch.dict(check_advisories.ACCEPTED, clear=True),
            patch("urllib.request.urlopen", return_value=BytesIO(reply)),
            patch("sys.stderr", new_callable=StringIO) as errors,
            patch("sys.stdout", new_callable=StringIO),
        ):
            result = check_advisories.check_packages([("npm", "one", "1.0.0")], best_effort=True)
            self.assertEqual(result, 1)
            self.assertIn("invalid OSV response", errors.getvalue())
            self.assertIn("duplicate JSON field 'vulns'", errors.getvalue())

    def test_best_effort_does_not_waive_an_invalid_query(self) -> None:
        for code, status in ((400, 1), (422, 1), (429, 0), (503, 0)):
            error = HTTPError(check_advisories.OSV, code, "rejected", Message(), None)
            with (
                self.subTest(code=code),
                patch("sys.argv", ["check_advisories.py", "--best-effort"]),
                patch("urllib.request.urlopen", side_effect=error),
                patch("sys.stderr", new_callable=StringIO),
                patch("sys.stdout", new_callable=StringIO),
            ):
                self.assertEqual(check_advisories.main(), status)
                self.assertTrue(error.closed)

    def test_best_effort_still_reports_known_failures_when_the_next_page_times_out(self) -> None:
        first = BytesIO(b'{"results":[{"vulns":[{"id":"advisory"}],"next_page_token":"a"}]}')
        with (
            patch("sys.argv", ["check_advisories.py", "--best-effort"]),
            patch.object(check_advisories, "crates", return_value=[]),
            patch.object(check_advisories, "npm_packages", return_value=[("npm", "a", "1")]),
            patch("urllib.request.urlopen", side_effect=[first, TimeoutError("offline")]),
            patch("sys.stderr", new_callable=StringIO) as errors,
        ):
            self.assertEqual(check_advisories.main(), 1)
        self.assertIn("advisory is reported against npm:a", errors.getvalue())
        self.assertIn("offline", errors.getvalue())
        self.assertNotIn("no longer reports", errors.getvalue())

    def test_a_malformed_page_preserves_failures_from_complete_pages(self) -> None:
        first = BytesIO(b'{"results":[{"vulns":[{"id":"first"}],"next_page_token":"a"}]}')
        with (
            patch("urllib.request.urlopen", side_effect=[first, BytesIO(b'{"results":[]}')]),
            patch("sys.stderr", new_callable=StringIO) as errors,
        ):
            self.assertEqual(check_advisories.check_packages([("npm", "a", "1")], best_effort=True), 1)
        self.assertIn("first is reported against npm:a", errors.getvalue())
        self.assertIn("invalid OSV response", errors.getvalue())
        self.assertNotIn("no longer reports", errors.getvalue())

    def test_an_incomplete_http_body_fails_even_in_best_effort_mode(self) -> None:
        response = BytesIO()
        with (
            patch("urllib.request.urlopen", return_value=response),
            patch.object(response, "read", side_effect=IncompleteRead(b"{", 12)),
            patch("sys.stderr", new_callable=StringIO) as errors,
        ):
            status = check_advisories.check_packages([("npm", "a", "1")], best_effort=True)
        self.assertEqual(status, 1)
        self.assertIn("invalid OSV response", errors.getvalue())
        self.assertTrue(response.closed)

    def test_only_best_effort_allows_an_unreachable_service(self) -> None:
        for flags, status in (([], 1), (["--best-effort"], 0)):
            with (
                self.subTest(flags=flags),
                patch("sys.argv", ["check_advisories.py", *flags]),
                patch("urllib.request.urlopen", side_effect=TimeoutError("offline")),
                patch("sys.stderr", new_callable=StringIO),
                patch("sys.stdout", new_callable=StringIO),
            ):
                self.assertEqual(check_advisories.main(), status)

    def test_a_cycle_of_continuation_tokens_fails(self) -> None:
        pages = [
            BytesIO(b'{"results":[{"next_page_token":"a"}]}'),
            BytesIO(b'{"results":[{"next_page_token":"b"}]}'),
            BytesIO(b'{"results":[{"next_page_token":"a"}]}'),
            BytesIO(b'{"results":[{}]}'),
        ]
        with (
            patch("urllib.request.urlopen", side_effect=pages),
            self.assertRaisesRegex(ValueError, "OSV"),
        ):
            check_advisories.advisories([("npm", "one", "1")])

    def test_fresh_tokens_cannot_extend_a_scan_indefinitely(self) -> None:
        for token, expected in (("", 0), ("b", 1)):
            replies = [
                BytesIO(b'{"results":[{"next_page_token":"a"}]}'),
                BytesIO(json.dumps({"results": [{"next_page_token": token}]}).encode()),
                BytesIO(b'{"results":[{}]}'),
            ]
            with (
                self.subTest(token=token),
                patch.object(check_advisories, "MAX_BATCH_PAGES", 2, create=True),
                patch.dict(check_advisories.ACCEPTED, clear=True),
                patch("urllib.request.urlopen", side_effect=replies) as request,
                patch("sys.stderr", new_callable=StringIO) as errors,
                patch("sys.stdout", new_callable=StringIO),
            ):
                status = check_advisories.check_packages([("npm", "a", "1")], best_effort=True)
                self.assertEqual(status, expected)
                self.assertEqual(request.call_count, 2)
                if token:
                    self.assertIn("page limit", errors.getvalue())

    def test_identical_tokens_on_separate_queries_are_independent(self) -> None:
        pages = [
            BytesIO(b'{"results":[{"next_page_token":"a"},{"next_page_token":"a"}]}'),
            BytesIO(b'{"results":[{},{"vulns":[{"id":"third"}]}]}'),
        ]
        with patch("urllib.request.urlopen", side_effect=pages):
            found = check_advisories.advisories([("npm", "one", "1"), ("npm", "two", "1")])
        self.assertEqual(found, {"third": {("npm", "two")}})

    def test_pages_stay_with_each_package_version(self) -> None:
        packages = [("npm", "a", "1"), ("crates.io", "b", "1"), ("npm", "a", "2")]
        pages = [
            [
                {},
                {"vulns": [{"id": "first"}], "next_page_token": "b2"},
                {"next_page_token": "a2"},
            ],
            [{"vulns": [{"id": "second"}]}, {"next_page_token": "a3"}],
            [{"vulns": [{"id": "third"}]}],
        ]
        replies = [BytesIO(json.dumps({"results": page}).encode()) for page in pages]
        with patch("urllib.request.urlopen", side_effect=replies) as request:
            found = check_advisories.advisories(packages)
        self.assertEqual(
            found,
            {
                "first": {("crates.io", "b")},
                "second": {("crates.io", "b")},
                "third": {("npm", "a")},
            },
        )
        sent = [json.loads(call.args[0].data)["queries"] for call in request.call_args_list]
        self.assertEqual([len(batch) for batch in sent], [3, 2, 1])
        self.assertEqual(sent[1][0], {**sent[0][1], "page_token": "b2"})
        self.assertEqual(sent[1][1], {**sent[0][2], "page_token": "a2"})
        self.assertEqual(sent[2][0], {**sent[0][2], "page_token": "a3"})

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
