import json
import unittest
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from tools import check_directives, differential, fuzz_differential, gen_docs
from tools.directive_samples import sample_keys


class DirectiveSamples(unittest.TestCase):
    def test_shared_lint_marker_runs_both_language_examples(self) -> None:
        table = {
            "protected": ["lint:ignore"],
            "protected_by_language": {"go": ["lint:ignore"], "puppet": ["lint:ignore"]},
        }
        for name, samples in (
            ("checks", check_directives.SAMPLES),
            ("guide", gen_docs.PROTECTED_SAMPLES),
        ):
            with self.subTest(name=name):
                keys = sample_keys(table, "protected", samples)
                self.assertCountEqual(
                    keys, [("lint:ignore", "puppet"), ("lint:ignore", "go")]
                )
                self.assertTrue(all(key in samples for key in keys))

    def test_each_marker_appears_once_in_a_tier(self) -> None:
        table = {
            "protected": ["lint:ignore", "lint:ignore"],
            "protected_by_language": {"go": ["lint:ignore"], "puppet": ["lint:ignore"]},
        }
        with self.assertRaisesRegex(ValueError, "lint:ignore"):
            sample_keys(table, "protected", ["lint:ignore"])


class Protocol(unittest.TestCase):
    def test_exactly_one_outcome_per_reply(self) -> None:
        with patch.object(differential.subprocess, "run") as driver:
            for reply in [{"id": "a"}, {"id": "a", "ok": {}, "error": "failure"}]:
                driver.return_value.stdout = json.dumps(reply)
                with self.assertRaisesRegex(SystemExit, "one outcome"):
                    differential.run("driver", [{"id": "a"}])

    def test_default_policy_is_canonical(self) -> None:
        case = {"id": "a", "language": "rust", "source_utf8": ""}
        options = differential.request(case)["options"]
        self.assertEqual(options, {"policy": "conservative", "layout": "lines"})

    def test_one_reply_per_request_in_order(self) -> None:
        requests = [{"id": "a"}, {"id": "b"}]
        replies = [{"id": "a", "ok": {}}, {"id": "b", "ok": {}}]
        with patch.object(differential.subprocess, "run") as driver:
            driver.return_value.stdout = "".join(json.dumps(r) + "\n" for r in replies)
            self.assertEqual(differential.run("driver", requests), replies)
            for ids in [[], ["a"], ["a", "b", "b"], ["a", "a"], ["b", "a"], ["a", "c"]]:
                with (
                    self.subTest(ids=ids),
                    self.assertRaisesRegex(SystemExit, "driver"),
                ):
                    driver.return_value.stdout = "".join(
                        json.dumps({"id": key, "ok": {}}) + "\n" for key in ids
                    )
                    differential.run("driver", requests)

    def test_fuzz_rejects_the_same_invalid_replies_from_both_drivers(self) -> None:
        with patch.object(differential.subprocess, "run") as driver:
            driver.return_value.stdout = json.dumps({"id": "a"})
            with self.assertRaisesRegex(SystemExit, "one outcome"):
                fuzz_differential.compare([{"id": "a"}])

    def test_fuzz_shows_how_to_build_a_missing_rust_driver(self) -> None:
        with TemporaryDirectory() as directory:
            root = Path(directory)
            driver = root / "ref_driver"
            with (
                patch.multiple(fuzz_differential, ROOT=root, RUST=driver),
                patch("sys.stderr", new_callable=StringIO) as error,
                patch("sys.stdout", new_callable=StringIO) as output,
                self.assertRaises(SystemExit) as exit_status,
            ):
                fuzz_differential.main([])
            self.assertEqual(exit_status.exception.code, 2)
            self.assertEqual(output.getvalue(), "")
            self.assertIn(driver.name, error.getvalue())
            self.assertIn(
                "cargo build --manifest-path rust/Cargo.toml -p ocomment-core --example ref_driver --locked",
                error.getvalue(),
            )

    def test_fuzz_shows_how_to_build_a_missing_ocaml_driver(self) -> None:
        with TemporaryDirectory() as directory:
            root = Path(directory)
            driver = root / "main.exe"
            rust = root / "ref_driver"
            rust.touch()
            with (
                patch.multiple(fuzz_differential, ROOT=root, RUST=rust, OCAML=driver),
                patch("sys.stderr", new_callable=StringIO) as error,
                patch("sys.stdout", new_callable=StringIO) as output,
                self.assertRaises(SystemExit) as exit_status,
            ):
                fuzz_differential.main([])
            self.assertEqual(exit_status.exception.code, 2)
            self.assertEqual(output.getvalue(), "")
            self.assertIn(driver.name, error.getvalue())
            self.assertIn("opam exec -- dune build --root ocaml bin/main.exe", error.getvalue())

    def test_fuzz_exercises_the_removal_policies(self) -> None:
        self.assertCountEqual(
            fuzz_differential.POLICIES, ("conservative", "standard", "all")
        )

    def test_fuzz_bounds_batches_and_keeps_only_replay_inputs(self) -> None:
        languages = [("lean", ["standard"]), ("rocq", ["standard"])]
        batches = []

        def disagree_once(requests):
            batches.append([item["language"] for item in requests])
            return [(requests[1], {"ok": 1}, {"ok": 2})]

        with patch.object(fuzz_differential, "compare", disagree_once):
            count, sources, differences = fuzz_differential.sweep(7, 3, languages)
        self.assertEqual(batches, [["lean"] * 3, ["rocq"] * 3])
        self.assertEqual(count, 6)
        self.assertEqual(set(sources), {"lean-7-1", "rocq-7-1"})
        self.assertEqual(
            [item["id"] for item, _, _ in differences], ["lean-7-1", "rocq-7-1"]
        )
        for item, _, _ in differences:
            replay = fuzz_differential.request(
                item["id"],
                item["language"],
                fuzz_differential.assemble(sources[item["id"]]),
                item["options"],
                item["operation"],
            )
            self.assertEqual(item, replay)
