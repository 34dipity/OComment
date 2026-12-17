import json
import unittest
from collections.abc import Mapping
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import ClassVar
from unittest.mock import patch

from tools import (
    check_directives,
    differential,
    fuzz_differential,
    gen_docs,
    gen_selftest_corpus,
)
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

    def test_tiers_and_language_entries_are_lists_of_marker_names(self) -> None:
        for names, survey in (
            ("lint", {}),
            ([1], {}),
            (["lint"], {"go": "lint"}),
            (["lint"], {"go": [True]}),
            (["lint"], []),
        ):
            with self.subTest(names=names, survey=survey), self.assertRaises(TypeError):
                sample_keys(
                    {"protected": names, "protected_by_language": survey},
                    "protected",
                    [("lint", "go")],
                )

    def test_duplicate_marker_identifies_the_marker_and_tier(self) -> None:
        table = {"protected": ["lint", "lint"], "protected_by_language": {}}
        with self.assertRaisesRegex(ValueError, "^duplicate marker 'lint' in protected$"):
            sample_keys(table, "protected", [])

    def test_missing_samples_name_the_marker_and_both_sources(self) -> None:
        cli = gen_docs.Cli(Path("ocomment"), Path.cwd())
        with (
            patch.object(gen_docs, "sample_keys", side_effect=[["missing"], []]),
            self.assertRaises(SystemExit) as failure,
        ):
            gen_docs.protected_table(cli, Path.cwd())
        self.assertEqual(
            str(failure.exception),
            f"`missing` is protected by {Path('spec', 'directives.toml')}"
            " and has no sample in gen_docs.py",
        )

    def test_the_reported_language_has_to_match_the_marker_key(self) -> None:
        cli = gen_docs.Cli(Path("ocomment"), Path.cwd())
        key = ("lint", "go")
        samples = {key: ("rust", None, b"// lint")}
        with (
            patch.object(gen_docs, "sample_keys", side_effect=[[key], []]),
            patch.object(gen_docs, "PROTECTED_SAMPLES", samples),
            self.assertRaises(SystemExit) as failure,
        ):
            gen_docs.protected_table(cli, Path.cwd())
        self.assertEqual(str(failure.exception), "('lint', 'go') uses a sample for rust")

    def test_sample_diagnostics_include_the_marker_and_scan_result(self) -> None:
        cli = gen_docs.Cli(Path("ocomment"), Path.cwd())
        sample = {"probe": ("rust", None, b"// probe")}
        removed = {"span": {"start": 0, "end": 8}, "disposition": {"action": "remove"}}
        for comments, reason in (
            ([], "sample for `probe` holds 0 comments"),
            ([removed], "`probe` is listed as protected.*remove.*// probe"),
        ):
            with (
                self.subTest(reason=reason),
                patch.object(gen_docs, "sample_keys", side_effect=[["probe"], []]),
                patch.object(gen_docs, "PROTECTED_SAMPLES", sample),
                patch.object(gen_docs, "scan_comments", return_value=comments),
                self.assertRaisesRegex(SystemExit, reason),
            ):
                gen_docs.protected_table(cli, Path.cwd())

    def test_interrupted_directive_probes_remove_their_temporary_home(self) -> None:
        sample = check_directives.SAMPLES["fish line continuation"]
        with (
            patch("subprocess.run", side_effect=OSError("interrupted")) as run,
            self.assertRaisesRegex(OSError, "interrupted"),
        ):
            check_directives.scan(Path("ocomment"), sample, sample.marker)
        arguments = run.call_args.kwargs
        home = arguments["env"]["HOME"]
        self.assertEqual(arguments["cwd"], home)
        self.assertEqual(arguments["env"]["XDG_CONFIG_HOME"], home)
        self.assertFalse(Path(home).exists())

    def test_directive_samples_require_one_valid_report(self) -> None:
        sample = check_directives.SAMPLES["fish line continuation"]
        item = {"report": {"valid": True, "comments": []}}
        cli = gen_docs.Cli(Path("ocomment"), Path.cwd())
        for files in ([], [item, item], [{"report": {"valid": False, "comments": []}}]):
            with self.subTest(files=files), patch("subprocess.run") as scan:
                scan.return_value.stdout = json.dumps({"files": files}).encode()
                scan.return_value.returncode = 0
                with self.assertRaisesRegex(ValueError, "report"):
                    check_directives.scan(cli.binary, sample, sample.marker)
                with self.assertRaisesRegex(ValueError, "report"):
                    gen_docs.scan_comments(cli, "go", None, b"// Doc", Path.cwd())

    def test_each_marker_appears_once_in_a_tier(self) -> None:
        table = {
            "protected": ["lint:ignore", "lint:ignore"],
            "protected_by_language": {"go": ["lint:ignore"], "puppet": ["lint:ignore"]},
        }
        with self.assertRaisesRegex(ValueError, "lint:ignore"):
            sample_keys(table, "protected", ["lint:ignore"])


class EditRefinement(unittest.TestCase):
    case: ClassVar = {"id": "at-zero", "language": "rust", "source_utf8": "ab"}
    edit: ClassVar = {"span": {"start": 0, "end": 1}, "replacement_base64": "WA=="}
    segments: ClassVar = [
        {"original": {"start": 0, "end": 1}, "output": {"start": 0, "end": 1}, "exact": False},
        {"original": {"start": 1, "end": 2}, "output": {"start": 1, "end": 2}, "exact": True},
    ]
    result: ClassVar = {"output_base64": "WGI=", "edits": [edit], "source_map": segments}

    @staticmethod
    def compare(
        case: Mapping[str, object], rust: Mapping[str, object], ocaml: Mapping[str, object],
    ) -> tuple[int, str]:
        replies = [[{"id": case["id"], "ok": reply}] for reply in (rust, ocaml)]
        with (
            patch.object(differential, "load_documents", return_value=[]),
            patch.object(differential, "load_cases", return_value=[case]),
            patch.object(differential, "run", side_effect=replies),
            patch("sys.stderr", new_callable=StringIO) as errors,
            patch("sys.stdout", new_callable=StringIO),
        ):
            return differential.main([]), errors.getvalue()

    def test_driver_mismatch_names_the_refinement_check(self) -> None:
        changed = {**self.result, "output_base64": "WGM="}
        code, message = self.compare(self.case, changed, self.result)
        self.assertEqual(code, 1)
        self.assertIn("refinement: driver mismatch: at-zero (rust)", message)

    def test_matching_replies_must_preserve_untouched_bytes(self) -> None:
        self.assertEqual(self.compare(self.case, self.result, self.result), (0, ""))
        corrupted = {**self.result, "output_base64": "WGM="}
        code, message = self.compare(self.case, corrupted, corrupted)
        self.assertEqual(code, 1)
        self.assertIn("at-zero", message)
        self.assertIn("edit replay", message)

    def test_matching_replies_must_map_the_exact_suffix(self) -> None:
        shifted = {**self.segments[1], "output": {"start": 0, "end": 1}}
        for segments in ([self.segments[0], shifted], self.segments[:1], [*self.segments, shifted]):
            with self.subTest(segments=segments):
                corrupted = {**self.result, "source_map": segments}
                code, message = self.compare(self.case, corrupted, corrupted)
                self.assertEqual(code, 1)
                self.assertIn("source map", message)

    def test_boolean_coordinates_cannot_pass_as_offsets(self) -> None:
        invalid = {**self.edit, "span": {"start": False, "end": True}}
        corrupted = {**self.result, "edits": [invalid]}
        for reply, other in [(corrupted, self.result), (corrupted, corrupted)]:
            with self.subTest(other=other):
                code, message = self.compare(self.case, reply, other)
                self.assertEqual(code, 1)
                self.assertIn("at-zero", message)

    def test_unchanged_output_still_requires_an_array_of_edits(self) -> None:
        span = {"start": 0, "end": 2}
        payload: dict[str, object] = {
            "output_base64": "YWI=",
            "source_map": [{"original": span, "output": span, "exact": True}],
            "edits": [],
        }
        self.assertEqual(self.compare(self.case, payload, payload), (0, ""))
        edits: object
        for edits in ("", {}):
            with self.subTest(edits=edits):
                malformed = {**payload, "edits": edits}
                code, message = self.compare(self.case, malformed, malformed)
                self.assertEqual(code, 1)
                self.assertIn("refinement: at-zero", message)
                self.assertIn("array", message)

    def test_edited_bytes_require_canonical_base64(self) -> None:
        for field, payload in (
            ("replacement_base64", {**self.result, "edits": [{**self.edit, "replacement_base64": "WB=="}]}),
            ("output_base64", {**self.result, "output_base64": "WGJ="}),
        ):
            with self.subTest(field=field):
                code, message = self.compare(self.case, payload, payload)
                self.assertEqual(code, 1)
                self.assertIn("refinement: at-zero", message)
                self.assertIn(field, message)

    def test_malformed_edits_report_the_case(self) -> None:
        duplicate = [self.edit, self.edit]
        invalid = {**self.edit, "replacement_base64": "!"}
        edits: object
        for edits in (None, [None], [{}], [invalid], duplicate):
            with self.subTest(edits=edits):
                payload = {**self.result, "edits": edits}
                code, message = self.compare(self.case, payload, payload)
                self.assertEqual(code, 1)
                self.assertIn("refinement: at-zero", message)


class Protocol(unittest.TestCase):
    def test_duplicate_driver_fields_cannot_hide_an_outcome(self) -> None:
        for line in (
            '{"id":"wrong","id":"a","ok":{}}',
            '{"id":"a","ok":null,"ok":{}}',
            '{"id":"a","ok":{"valid":false,"valid":true}}',
        ):
            with (
                self.subTest(line=line),
                patch("subprocess.run") as driver,
                self.assertRaisesRegex(SystemExit, "driver.*duplicate"),
            ):
                driver.return_value.stdout = line
                differential.run("driver", [{"id": "a"}])

    def test_nonfinite_numbers_cannot_compare_equal(self) -> None:
        with patch("subprocess.run") as driver:
            for number in ("NaN", "Infinity", "-Infinity", "1e999"):
                driver.return_value.stdout = '{"id":"a","ok":{"offset":' + number + "}}"
                with self.subTest(number=number), self.assertRaisesRegex(
                    SystemExit, "driver.*finite"
                ):
                    differential.run("driver", [{"id": "a"}])
            valid = {"id": 1.25, "ok": {}}
            driver.return_value.stdout = json.dumps(valid)
            self.assertEqual(differential.run("driver", [{"id": 1.25}]), [valid])

    def test_exactly_one_outcome_per_reply(self) -> None:
        with patch("subprocess.run") as driver:
            for reply in [{"id": "a"}, {"id": "a", "ok": {}, "error": "failure"}]:
                driver.return_value.stdout = json.dumps(reply)
                with self.assertRaisesRegex(SystemExit, "one outcome"):
                    differential.run("driver", [{"id": "a"}])

    def test_success_requires_the_report_for_the_requested_operation(self) -> None:
        report = {"language": "rust", "comments": [], "diagnostics": [], "valid": False}
        malformed: tuple[dict[str, object], ...] = (
            {},
            {**report, "language": None},
            {**report, "comments": {}},
            {**report, "diagnostics": False},
            {**report, "valid": 0},
            {**report, "runs": None},
        )
        for operation in ("scan", "scan-profile", "transform", "transform-profile", "transform-spans"):
            request = {"id": "one", "operation": operation}
            for invalid in malformed:
                result = invalid if operation.startswith("scan") else {"report": invalid}
                with (
                    self.subTest(operation=operation, invalid=invalid),
                    patch("subprocess.run") as driver,
                    self.assertRaisesRegex(SystemExit, "driver.*report.*one"),
                ):
                    driver.return_value.stdout = json.dumps({"id": "one", "ok": result})
                    differential.run("driver", [request])

    def test_outcome_values_must_match_the_driver_protocol(self) -> None:
        outcomes: tuple[dict[str, object], ...] = ({"ok": True}, {"ok": []}, {"error": None}, {"error": {}})
        for outcome in outcomes:
            with (
                self.subTest(outcome=outcome),
                patch("subprocess.run") as driver,
                self.assertRaisesRegex(SystemExit, "invalid outcome"),
            ):
                driver.return_value.stdout = json.dumps({"id": "a", **outcome})
                differential.run("driver", [{"id": "a"}])

    def test_identifiers_preserve_json_types_and_null_requires_a_key(self) -> None:
        for request_id, reply in (
            (1, {"id": True}),
            ({"number": [0]}, {"id": {"number": [False]}}),
            (None, {}),
        ):
            with (
                self.subTest(request_id=request_id),
                patch("subprocess.run") as driver,
                self.assertRaisesRegex(SystemExit, "expected reply"),
            ):
                driver.return_value.stdout = json.dumps({**reply, "ok": {}})
                differential.run("driver", [{"id": request_id}])

    def test_boolean_values_cannot_stand_in_for_numbers_in_expectations(self) -> None:
        diagnostic = {"code": "skip", "start": False, "end": 1}
        case = {"expect": {"valid": True, "diagnostics": [diagnostic]}}
        payload = {
            "valid": 1,
            "diagnostics": [{"code": "skip", "span": {"start": 0, "end": 1}}],
        }
        failures = differential.check_expect(case, payload)
        self.assertEqual(len(failures), 2)
        self.assertIn("valid", failures[0])
        self.assertIn("diagnostics", failures[1])

    def test_corpus_readers_reject_shadowed_fields(self) -> None:
        for source in (
            '{"version":1,"cases":[{"id":"x"}],"cases":[]}',
            r'{"version":1,"cases":[{"id":"x","\u0069d":"y"}]}',
        ):
            with TemporaryDirectory() as directory:
                path = Path(directory) / "shadowed.json"
                path.write_text(source, encoding="utf-8")
                for reader in (differential.load_documents, gen_selftest_corpus.corpus):
                    with (
                        self.subTest(source=source, reader=reader.__name__),
                        patch.object(Path, "glob", return_value=[path]),
                        self.assertRaisesRegex(SystemExit, "shadowed.json.*duplicate"),
                    ):
                        reader()

    def test_reject_malformed_corpus_envelopes(self) -> None:
        documents: tuple[object, ...] = (
            [],
            {"version": True, "cases": []},
            {"version": 1.0, "cases": []},
            {"version": 1},
            {"version": 1, "cases": {}},
        )
        for document in documents:
            with self.subTest(document=document), TemporaryDirectory() as directory:
                path = Path(directory) / "malformed.json"
                path.write_text(json.dumps(document), encoding="utf-8")
                with (
                    patch.object(differential, "CORPUS", path.parent),
                    self.assertRaisesRegex(SystemExit, path.name),
                ):
                    differential.load_documents()

    def test_floor_counts_cannot_override_earlier_limits(self) -> None:
        for repeated in ("cases", "expectations"):
            source = f"cases 10\nexpectations 8\n{repeated} 0\n"
            for reader in (differential.load_floor, gen_selftest_corpus.corpus):
                with (
                    self.subTest(name=repeated, reader=reader.__name__),
                    patch.object(Path, "glob", return_value=[]),
                    patch.object(Path, "read_text", return_value=source),
                    self.assertRaisesRegex(SystemExit, f"floor.txt:3.*duplicate.*{repeated}"),
                ):
                    reader()

    def test_selftest_generation_cannot_hide_duplicate_case_ids(self) -> None:
        case = {"id": "duplicate", "language": "go", "source_utf8": "", "expect": {"valid": True}}
        with TemporaryDirectory() as directory:
            path = Path(directory) / "duplicates.json"
            path.write_text(json.dumps({"version": 1, "cases": [case, case]}), encoding="utf-8")
            with (
                patch.object(Path, "glob", return_value=[path]),
                self.assertRaisesRegex(SystemExit, "duplicate fixture id.*duplicate"),
            ):
                gen_selftest_corpus.corpus()

    def test_generator_checks_both_floors_after_omitting_unrecorded_cases(self) -> None:
        cases = [{"id": "one", "expect": {"valid": True}}, {"id": "two"}]
        with TemporaryDirectory() as directory:
            path = Path(directory) / "subset.json"
            path.write_text(json.dumps({"version": 1, "cases": cases}), encoding="utf-8")
            for name in ("cases", "expectations"):
                bounds = {"cases": 1, "expectations": 1}
                bounds[name] = 2
                with (
                    self.subTest(name=name),
                    patch.object(Path, "glob", return_value=[path]),
                    patch.object(gen_selftest_corpus, "load_floor", return_value=bounds),
                    self.assertRaisesRegex(SystemExit, f"{name}.*2"),
                ):
                    gen_selftest_corpus.corpus()

    def test_fixture_ids_must_be_nonempty_strings(self) -> None:
        cases: tuple[object, ...] = (None, {}, {"id": ""}, {"id": []}, {"id": True}, {"id": "  "})
        for case in cases:
            with (
                self.subTest(case=case),
                self.assertRaisesRegex(SystemExit, "broken.json.*id"),
            ):
                differential.load_cases([(Path("broken.json"), {"cases": [case]})])

    def test_fixture_binary_fields_require_canonical_base64(self) -> None:
        for value in ("YR==", "YQ==Yg==", "ñ", 1, None):
            source = {"id": "a", "source_base64": value}
            output = {"output_base64": value}
            with (
                self.subTest(value=value, field="source"),
                self.assertRaisesRegex(SystemExit, "source_base64"),
            ):
                differential.source_bytes(source)
            with (
                self.subTest(value=value, field="expect"),
                self.assertRaisesRegex(SystemExit, "output_base64"),
            ):
                differential.expected_bytes(output)
            with (
                self.subTest(value=value, field="record"),
                self.assertRaisesRegex(SystemExit, "output_base64"),
            ):
                differential.recorded_expect(output)
            with (
                self.subTest(value=value, field="actual"),
                self.assertRaisesRegex(SystemExit, "output_base64"),
            ):
                differential.check_expect({"expect": {"output_utf8": "a"}}, output)

    def test_text_fields_must_represent_utf8_strings(self) -> None:
        for value in (None, 12, "\ud800"):
            with (
                self.subTest(value=value, field="source"),
                self.assertRaisesRegex(SystemExit, "source_utf8"),
            ):
                differential.source_bytes({"id": "a", "source_utf8": value})
            with (
                self.subTest(value=value, field="output"),
                self.assertRaisesRegex(SystemExit, "output_utf8"),
            ):
                differential.expected_bytes({"output_utf8": value})

    def test_expectations_cannot_ignore_or_shadow_a_field(self) -> None:
        expectations: tuple[object, ...] = (
            [],
            {"coments": []},
            {"output_utf8": "wrong", "output_base64": "YQ=="},
        )
        for expect in expectations:
            with (
                self.subTest(expect=expect),
                self.assertRaisesRegex(SystemExit, "expect"),
            ):
                differential.check_expect({"expect": expect}, {"output_base64": "YQ=="})

    def test_recording_preserves_files_with_no_missing_expectation(self) -> None:
        with TemporaryDirectory() as directory, patch("sys.stdout", new_callable=StringIO) as log:
            ready = Path(directory) / "ready.json"
            pending = Path(directory) / "pending.json"
            original = b'{"version":1,"cases":[{"id":"a","expect":{"valid":true}}]}\r\n'
            ready.write_bytes(original)
            pending.write_text('{"version":1,"cases":[{"id":"b"}]}', encoding="utf-8")
            with patch.object(differential, "CORPUS", ready.parent):
                documents = differential.load_documents()
                self.assertEqual(differential.record(documents, {"b": {"output_base64": "YQ=="}}), 1)
                self.assertEqual(differential.record(differential.load_documents(), {}), 0)
            self.assertEqual(ready.read_bytes(), original)
            result = json.loads(pending.read_text(encoding="utf-8"))
            self.assertEqual(result["cases"][0]["expect"], {"output_utf8": "a"})
            self.assertEqual(log.getvalue().splitlines(), ["pending.json: rewritten"])

    def test_invalid_later_output_cannot_partially_record_earlier_files(self) -> None:
        with TemporaryDirectory() as directory, patch("sys.stdout", new_callable=StringIO) as log:
            files = [Path(directory) / f"{name}.json" for name in ("a", "b")]
            for path in files:
                document = {"version": 1, "cases": [{"id": path.stem}]}
                path.write_text(json.dumps(document), encoding="utf-8")
            original = [path.read_bytes() for path in files]
            agreed: dict[str, differential.JsonObject] = {"a": {"output_base64": "YQ=="}, "b": {"output_base64": "bad!"}}
            with (
                patch.object(differential, "CORPUS", files[0].parent),
                self.assertRaisesRegex(SystemExit, "output_base64"),
            ):
                differential.record(differential.load_documents(), agreed)
            self.assertEqual([path.read_bytes() for path in files], original)
            self.assertEqual(log.getvalue(), "")

    def test_request_rejects_fields_that_recording_would_lose(self) -> None:
        overrides: tuple[dict[str, object], ...] = (
            {"optins": {}},
            {"options": []},
            {"options": [["policy", "all"]]},
            {"language": 1},
            {"operation": False},
            {"dialect": None},
            {"note": False},
            {"dialect": "standard", "options": {"dialect": "jsx"}},
            {"operation": "scna"},
            {"operation": "scan", "edits": []},
            {"operation": "transform", "spans": []},
            {"operation": "apply_edits"},
            {"operation": "apply_edits", "edits": [], "profile": {}},
            {"operation": "apply_edits", "edits": None},
            {"operation": "transform-spans", "spans": {}},
            {"operation": "scan-profile", "profile": []},
            {"operation": "transform-profile"},
        )
        for invalid in overrides:
            with (
                self.subTest(invalid=invalid),
                self.assertRaisesRegex(SystemExit, "broken-case"),
            ):
                differential.request(
                    {"id": "broken-case", "language": "rust", "source_utf8": "", **invalid},
                )

    def test_drivers_must_agree_on_types_without_recorded_expectations(self) -> None:
        case = {"id": "one", "language": "rust", "operation": "scan", "source_utf8": ""}
        left = {"id": "one", "ok": {"valid": True}}
        right = {"id": "one", "ok": {"valid": 1}}
        with (
            patch.object(differential, "load_documents", return_value=[]),
            patch.object(differential, "load_cases", return_value=[case]),
            patch.object(differential, "run", side_effect=[[left], [right]]),
            patch("sys.stdout", new_callable=StringIO),
            patch("sys.stderr", new_callable=StringIO) as errors,
        ):
            self.assertEqual(differential.main([]), 1)
            self.assertIn("mismatch: one", errors.getvalue())

    def test_default_policy_is_canonical(self) -> None:
        case = {"id": "a", "language": "rust", "source_utf8": ""}
        options = differential.request(case)["options"]
        self.assertEqual(options, {"policy": "conservative", "layout": "lines"})

    def test_one_reply_per_request_in_order(self) -> None:
        requests = [{"id": "a"}, {"id": "b"}]
        replies = [{"id": "a", "ok": {}}, {"id": "b", "ok": {}}]
        with patch("subprocess.run") as driver:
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
        with patch("subprocess.run") as driver:
            driver.return_value.stdout = json.dumps({"id": "a"})
            with self.assertRaisesRegex(SystemExit, "one outcome"):
                fuzz_differential.compare([{"id": "a"}])

    def test_fuzz_reports_the_build_command_for_each_missing_driver(self) -> None:
        for missing, command in (
            (
                "ref_driver",
                (
                    "cargo build --manifest-path rust/Cargo.toml "
                    "-p ocomment-core --example ref_driver --locked"
                ),
            ),
            ("main.exe", "opam exec -- dune build --root ocaml bin/main.exe"),
        ):
            with self.subTest(missing=missing), TemporaryDirectory() as directory:
                root = Path(directory)
                rust, ocaml = root / "ref_driver", root / "main.exe"
                for driver in (rust, ocaml):
                    if driver.name != missing:
                        driver.touch()
                with (
                    patch.multiple(
                        fuzz_differential,
                        ROOT=root,
                        RUST=rust,
                        OCAML=ocaml,
                    ),
                    patch("sys.stderr", new_callable=StringIO) as error,
                    patch("sys.stdout", new_callable=StringIO) as output,
                    self.assertRaises(SystemExit) as exit_status,
                ):
                    fuzz_differential.main([])
                self.assertEqual(exit_status.exception.code, 2)
                self.assertEqual(output.getvalue(), "")
                self.assertIn(f"{missing} is missing.", error.getvalue())
                self.assertIn(command, error.getvalue())

    def test_fuzz_preserves_boolean_differences_inside_reports(self) -> None:
        item = {"id": "one"}
        left = {"id": "one", "ok": {"report": {"valid": True}}}
        right = {"id": "one", "ok": {"report": {"valid": 1}}}
        with patch.object(fuzz_differential, "run", side_effect=[[left], [right]]):
            self.assertEqual(fuzz_differential.compare([item]), [(item, left, right)])

    def test_fuzz_rejects_empty_runs_and_negative_shrinking_budgets(self) -> None:
        for flag, value in (("--cases", "0"), ("--cases", "-1"), ("--shrink-probes", "-1")):
            with (
                self.subTest(flag=flag, value=value),
                patch.object(fuzz_differential, "built_in_languages", return_value=[]),
                patch("sys.stdout", new_callable=StringIO),
                patch("sys.stderr", new_callable=StringIO) as errors,
            ):
                with self.assertRaises(SystemExit) as status:
                    fuzz_differential.main([flag, value])
                self.assertEqual(status.exception.code, 2)
                self.assertIn(f"error: {flag}", errors.getvalue())

    def test_shrinking_keeps_the_mismatched_kind_after_a_shared_comment(self) -> None:
        item = fuzz_differential.request("a", "rust", b"ab", {}, "scan")

        def response(kind: str) -> differential.JsonObject:
            return {"ok": {"comments": [{"kind": "line"}, {"kind": kind}]}}

        first = (item, response("block"), response("doc"))
        other = (item, response("block"), response("directive"))
        key = fuzz_differential.mismatch_key(first)
        with patch.object(fuzz_differential, "compare", return_value=[other]):
            reduced = fuzz_differential.shrink(first, ["a", "b"], key, 2)
        self.assertEqual(reduced, (b"ab", *first))

    def test_signatures_ignore_unchanged_list_prefixes(self) -> None:
        def signature(shared: object) -> fuzz_differential.Signature:
            return fuzz_differential.signature(
                "lean",
                {"comments": [{"kind": shared}, {"kind": "block"}]},
                {"comments": [{"kind": shared}, {"kind": "doc"}]},
            )

        self.assertEqual(signature("line"), signature("tag"))
        self.assertIn(signature({"value": "line"}), {signature("line")})

    def test_signature_keeps_the_side_of_a_structural_disagreement(self) -> None:
        for left, right in (
            ({"valid": True}, {"valid": 1}),
            ({"code": "missing"}, {}),
            ({"edits": [1]}, {"edits": []}),
        ):
            with self.subTest(left=left, right=right):
                forward = fuzz_differential.signature("go", left, right)
                reverse = fuzz_differential.signature("go", right, left)
                self.assertNotEqual(forward, reverse)

    def test_shrinking_cannot_substitute_a_different_mismatch(self) -> None:
        item = fuzz_differential.request("a", "rust", b"ab", {}, "scan")
        first: fuzz_differential.Difference = (item, {"ok": {"valid": True}}, {"ok": {"valid": False}})
        other: fuzz_differential.Difference = (item, {"ok": {"edits": []}}, {"ok": {"edits": [1]}})
        with (
            TemporaryDirectory() as work,
            patch.multiple(
                fuzz_differential, RUST=Path(work) / "ref_driver", OCAML=Path(work) / "main.exe"
            ),
            patch.object(fuzz_differential, "built_in_languages", return_value=[("rust", [])]),
            patch.object(fuzz_differential, "sweep", return_value=(1, {"a": ["a", "b"]}, [first])),
            patch.object(fuzz_differential, "compare", return_value=[other]),
            patch("sys.stdout", new_callable=StringIO) as report,
        ):
            fuzz_differential.RUST.touch()
            fuzz_differential.OCAML.touch()
            self.assertEqual(fuzz_differential.main(["--cases", "1"]), 1)
            self.assertIn("source  =b'ab'", report.getvalue())
            self.assertIn('"valid": true', report.getvalue())

    def test_fuzz_exercises_the_removal_policies(self) -> None:
        self.assertCountEqual(
            fuzz_differential.POLICIES, ("conservative", "standard", "all")
        )

    def test_fuzz_bounds_batches_and_keeps_only_replay_inputs(self) -> None:
        languages = [("lean", ["standard"]), ("rocq", ["standard"])]
        batches: list[list[str]] = []

        def disagree_once(
            requests: list[differential.JsonObject],
        ) -> list[fuzz_differential.Difference]:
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
