import json
import subprocess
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


class DriverOptions(unittest.TestCase):
    def setUp(self) -> None:
        self.request = {
            "id": "valid",
            "operation": "transform",
            "language": "rust",
            "source_base64": "Ly8vIEEuCg==",
        }

    def assert_refused(self, options: object) -> None:
        for driver in (RUST, OCAML):
            with self.subTest(driver=driver, options=options):
                invalid = {**self.request, "id": "invalid", "options": options}
                valid = {**self.request, "options": {}}
                refusal, reply = run(driver, [invalid, valid])
                self.assertIn("error", refusal)
                self.assertEqual(reply["ok"]["output_base64"], self.request["source_base64"])

    def test_omitted_options_use_conservative_lines(self) -> None:
        for driver in (RUST, OCAML):
            with self.subTest(driver=driver):
                explicit = {"policy": "conservative", "layout": "lines"}
                expected = {**self.request, "id": "explicit", "options": explicit}
                default, reply = run(driver, [self.request, expected])
                self.assertEqual(default["ok"], reply["ok"])
                self.assertEqual(default["ok"]["output_base64"], self.request["source_base64"])

    def test_reject_invalid_options(self) -> None:
        options: object
        for options in (
            None,
            [],
            {"poliy": "all"},
            {"force_invalid": 1},
            {"force_protected": "true"},
            {"policy": "wrong"},
            {"layout": "wrong"},
            {"dialect": True},
            {"keep_kinds": None},
            {"remove_kinds": [False]},
            {"keep_regex": None},
            {"remove_regex": {}},
            {"protected": None},
            {"style": None},
            {"allow": None},
        ):
            self.assert_refused(options)

    def test_reject_invalid_allow(self) -> None:
        self.assert_refused({"allow": {"max_lins": 1}})
        self.assert_refused({"allow": {"max_lines": -1}})
        self.assert_refused({"allow": {"max_lines": 1.25}})
        self.assert_refused({"allow": {"trailing": 0}})
        self.assert_refused({"allow": {"tags": ["TODO", 0]}})
        self.assert_refused({"allow": {"tags": None}})
        self.assert_refused({"allow": {"expiry": []}})

    def test_reject_invalid_style(self) -> None:
        self.assert_refused({"style": {"warp": "sentence"}})
        self.assert_refused({"style": {"wrap": "sentences"}})
        self.assert_refused({"style": {"wrap": None}})
        self.assert_refused({"style": {"space_after_marker": 1}})
        self.assert_refused({"style": {"trailing_whitespace": "false"}})

    def test_reject_invalid_protected_patterns(self) -> None:
        self.assert_refused({"protected": [{"contains": "A", "reason": "A", "tierr": "tool"}]})
        self.assert_refused({"protected": [{"contains": "A", "reason": "A", "tier": "wrong"}]})
        self.assert_refused({"protected": [{"contains": "A", "reason": "A", "tier": None}]})
        self.assert_refused({"protected": [{"reason": "A"}]})
        self.assert_refused({"protected": [{"contains": "A"}]})

    def test_reject_invalid_option_records(self) -> None:
        self.assert_refused({"allow": []})
        self.assert_refused({"style": []})
        self.assert_refused({"protected": [["A", "reason"]]})

    def test_reject_invalid_enum_forms(self) -> None:
        self.assert_refused({"policy": {"standard": None}})
        self.assert_refused({"layout": {"lines": None}})
        self.assert_refused({"dialect": {"standard": None}})
        self.assert_refused({"keep_kinds": [{"line": None}]})
        self.assert_refused({"remove_kinds": [{"line": None}]})
        self.assert_refused({"style": {"wrap": {"preserve": None}}})
        self.assert_refused({"protected": [{"contains": "A", "reason": "A", "tier": {"tool": None}}]})

    def test_load_bearing_kind(self) -> None:
        for key in ("keep_kinds", "remove_kinds"):
            options = {key: ["load-bearing"]}
            for driver in (RUST, OCAML):
                with self.subTest(driver=driver, options=options):
                    reply, = run(driver, [{**self.request, "options": options}])
                    self.assertIn("ok", reply)

    def test_expiry_ranges(self) -> None:
        for age in (-1, 4294967296, "613566757w", "0x10", "1_0", "1.0d", "+", "", None, False, 2.5):
            self.assert_refused({"allow": {"expiry": {"TODO": age}}})
        for age in (0, 4294967295, "613566756W", "  +2\u2003w ", "010D", "0"):
            options = {"allow": {"expiry": {"TODO": age}}}
            for driver in (RUST, OCAML):
                with self.subTest(driver=driver, age=age):
                    reply, = run(driver, [{**self.request, "options": options}])
                    self.assertIn("ok", reply)

    def test_line_limit_boundaries(self) -> None:
        largest = 2 * sys.maxsize + 1
        self.assert_refused({"allow": {"max_lines": largest + 1}})
        for limit in (None, 0, (sys.maxsize + 1) // 2, largest):
            options = {"allow": {"max_lines": limit}}
            for driver in (RUST, OCAML):
                with self.subTest(driver=driver, limit=limit):
                    reply, = run(driver, [{**self.request, "options": options}])
                    self.assertIn("ok", reply)


class ProfileFields(unittest.TestCase):
    def test_profile_types(self) -> None:
        profile: dict[str, object] = {
            "name": "fixture",
            "filenames": ["Fixture"],
            "extensions": ["fx"],
            "line_comments": [{"start": "//"}],
        }
        changes: tuple[dict[str, object], ...] = (
            {"extensons": []},
            {"line_comments": [["//"]]},
            {"line_comments": [{"start": "//", "kind": {"line": None}}]},
            {"block_comments": [["/*", "*/"]]},
            {"strings": [["'", "'"]]},
            {"protected_patterns": [["A", "reason"]]},
            {"filenames": [None]},
            {"extensions": None},
            {"doc_continuation": 1},
            {"line_comments": [{"start": "//", "requires_boundary": 0}]},
            {"line_comments": [{"start": "//", "kind": None}]},
            {"block_comments": [{"start": "/*", "end": "*/", "mested": True}]},
            {"strings": [{"start": "'", "end": "'", "escape": False}]},
            {"protected_patterns": [{"contains": "A", "reason": "A", "tier": "typo"}]},
        )
        for change in changes:
            for driver in (RUST, OCAML):
                with self.subTest(driver=driver, change=change):
                    request = {
                        "id": "valid",
                        "operation": "scan-profile",
                        "language": "rust",
                        "source_base64": "Ly8gQQo=",
                        "profile": profile,
                    }
                    invalid = {**request, "id": "invalid", "profile": {**profile, **change}}
                    refusal, reply = run(driver, [invalid, request])
                    self.assertIn("error", refusal)
                    self.assertEqual(reply["ok"]["comments"][0]["kind"], "line")


class EditFields(unittest.TestCase):
    def test_edit_and_span_records(self) -> None:
        span = {"start": 0, "end": 2}
        edit = {"span": span, "replacement_base64": ""}
        invalid: tuple[dict[str, object], ...] = (
            {"operation": "transform-spans"},
            {"operation": "transform-spans", "spans": None},
            {"operation": "transform-spans", "spans": [{**span, "kind": {"line": None}}]},
            {"operation": "transform-spans", "spans": [{**span, "kind": "line", "offset": 1}]},
            {"operation": "apply_edits", "edits": [{**edit, "extra": True}]},
            {"operation": "apply_edits", "edits": [{**edit, "span": {**span, "offset": 1}}]},
        )
        common = {"language": "rust", "source_base64": "Ly8K"}
        positive = {**common, "id": "ok", "operation": "apply_edits", "edits": [edit]}
        for driver in (RUST, OCAML):
            for case in invalid:
                with self.subTest(driver=driver, case=case):
                    refusal, reply = run(driver, [{**common, "id": "bad", **case}, positive])
                    self.assertIn("error", refusal)
                    self.assertEqual(reply["ok"], {"output_base64": "Cg=="})


class RequestStream(unittest.TestCase):
    def assert_malformed_lines(self, *invalid: str) -> None:
        valid = '{"id":"ok","operation":"scan","language":"rust","source_base64":""}'
        for driver in (RUST, OCAML):
            for line in invalid:
                with self.subTest(driver=driver, line=line):
                    completed = subprocess.run(
                        [str(driver)],
                        input=f"{line}\n{valid}\n",
                        text=True,
                        capture_output=True,
                        check=False,
                    )
                    self.assertEqual(completed.returncode, 0, completed.stderr)
                    failure, reply = map(json.loads, completed.stdout.splitlines())
                    self.assertIsNone(failure["id"])
                    self.assertIsInstance(failure["error"], str)
                    self.assertEqual(reply["id"], "ok")
                    self.assertTrue(reply["ok"]["valid"])

    def test_nonfinite_ids_do_not_stop_later_replies(self) -> None:
        self.assert_malformed_lines(
            '{"id":1e999,"operation":"scan","language":"rust","source_base64":""}',
            '{"id":[-1e999],"operation":"scan","language":"rust","source_base64":""}',
        )

    def test_non_json_syntax_and_unpaired_surrogates_are_malformed(self) -> None:
        self.assert_malformed_lines(
            '{id:1,"operation":"scan","language":"rust","source_base64":""}',
            '{"id":1,/* note */"operation":"scan","language":"rust","source_base64":""}',
            r'{"id":"\udfff","operation":"scan","language":"rust","source_base64":""}',
            r'{"id":{"\ud800":1},"operation":"scan","language":"rust","source_base64":""}',
        )

    def test_duplicate_names_are_malformed_at_every_depth(self) -> None:
        scan = '"operation":"scan","language":"rust","source_base64":""}'
        self.assert_malformed_lines(
            '{"id":1,"id":2,' + scan,
            r'{"id":1,"\u0069d":2,' + scan,
            '{"id":[{"a":1,"a":1}],' + scan,
            '{"id":1,"options":{"policy":"all","policy":"none"},' + scan,
        )

    def test_largest_finite_integer_ids_survive_conversion(self) -> None:
        largest = int(sys.float_info.max)
        scan = {"operation": "scan", "language": "rust", "source_base64": ""}
        for value in (largest, -largest):
            self.assert_malformed_lines(json.dumps({**scan, "id": value * 2}))
            for driver in (RUST, OCAML):
                with self.subTest(driver=driver, value=value):
                    reply, = run(driver, [{**scan, "id": value}])
                    self.assertEqual(reply["id"], value)
                    self.assertTrue(reply["ok"]["valid"])

    def test_large_ids_keep_their_value_on_success_and_refusal(self) -> None:
        common = {"operation": "scan", "language": "rust", "source_base64": ""}
        for driver in (RUST, OCAML):
            for value in (2**64 + 1, -2**63 - 1, [{"id": 2**90 + 3}, {"id": "\U0001f642"}]):
                with self.subTest(driver=driver, value=value):
                    request = {**common, "id": value}
                    invalid = {**request, "operation": "invalid"}
                    success, refusal = run(driver, [request, invalid])
                    self.assertEqual(success["id"], value)
                    self.assertTrue(success["ok"]["valid"])
                    self.assertEqual(refusal["id"], value)
                    self.assertIsInstance(refusal["error"], str)

    def test_id_whitespace_does_not_split_a_reply(self) -> None:
        scan = '"operation":"scan","language":"rust","source_base64":""}'
        valid = '{"id":[1,\r2,"\\r"],' + scan
        self.assert_malformed_lines('{"id":"x\ry",' + scan)
        for driver in (RUST, OCAML):
            with self.subTest(driver=driver):
                completed = subprocess.run(
                    [str(driver)], input=valid + "\r\n", text=True, capture_output=True, check=True
                )
                self.assertEqual(len(completed.stdout.splitlines()), 1)
                reply = json.loads(completed.stdout)
                self.assertEqual(reply["id"], [1, 2, "\r"])
                self.assertTrue(reply["ok"]["valid"])

    def test_only_json_whitespace_counts_as_blank(self) -> None:
        self.assert_malformed_lines("\f", "\v", " \t\f\r")

    def test_both_drivers_allow_127_nested_containers_including_the_request(self) -> None:
        for opening, closing in (("[", "]"), ('{"v":', "}"), ('[{"v":', "}]")):
            levels = 126 // len(closing)
            value = json.loads(opening * levels + "1" + closing * levels)
            request = {"id": value, "operation": "scan", "language": "rust", "source_base64": ""}
            self.assert_malformed_lines(json.dumps({**request, "id": [value]}))
            for driver in (RUST, OCAML):
                with self.subTest(driver=driver, opening=opening):
                    reply, = run(driver, [request])
                    self.assertEqual(reply["id"], value)
                    self.assertTrue(reply["ok"]["valid"])

    def test_id_keys_are_data_even_when_a_decoder_uses_the_same_name(self) -> None:
        key = "$serde_json::private::RawValue"
        for driver in (RUST, OCAML):
            for value in ({key: "text"}, [{key: 2**64 + 1}]):
                with self.subTest(driver=driver, value=value):
                    request = {
                        "id": value,
                        "operation": "scan",
                        "language": "rust",
                        "source_base64": "",
                    }
                    reply, = run(driver, [request])
                    self.assertEqual(reply["id"], value)
                    self.assertTrue(reply["ok"]["valid"])

    def test_escaped_and_literal_names_share_the_same_scope(self) -> None:
        scan = '"operation":"scan","language":"rust","source_base64":""}'
        self.assert_malformed_lines(
            r'{"id":{"\u0008":1,"\b":2},' + scan,
            r'{"id":{"\udbff\udfff":1,"' + "\U0010ffff" + '":2},' + scan,
        )

    def test_invalid_utf8_has_its_own_error_reply(self) -> None:
        valid = b'{"id":"ok","operation":"scan","language":"rust","source_base64":""}'
        invalid = valid.replace(b'":""', b'":"\xff"')
        for driver in (RUST, OCAML):
            with self.subTest(driver=driver):
                result = subprocess.run(
                    [str(driver)],
                    input=b"\r\n".join((valid, b" \t", invalid, valid)),
                    capture_output=True,
                    check=True,
                )
                lines = result.stdout.splitlines()
                self.assertEqual(len(lines), 3)
                first, failure, last = map(json.loads, lines)
                self.assertEqual(first["id"], "ok")
                self.assertTrue(first["ok"]["valid"])
                self.assertIsNone(failure["id"])
                self.assertIsInstance(failure["error"], str)
                self.assertEqual(first, last)

    def test_continue_after_malformed_lines(self) -> None:
        valid = {"id": "valid", "operation": "scan", "language": "rust", "source_base64": ""}
        for driver in (RUST, OCAML):
            with self.subTest(driver=driver):
                result = subprocess.run(
                    [str(driver)],
                    input="{\n[]\nnull\n" + json.dumps(valid) + "\n",
                    text=True,
                    capture_output=True,
                    check=False,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                replies = [json.loads(line) for line in result.stdout.splitlines()]
                self.assertEqual(len(replies), 4)
                for reply in replies[:3]:
                    self.assertIsNone(reply["id"])
                    self.assertIsInstance(reply["error"], str)
                self.assertEqual(replies[3]["id"], "valid")
                self.assertTrue(replies[3]["ok"]["valid"])


    def test_require_named_request_fields(self) -> None:
        request = {"operation": "scan", "language": "rust", "source_base64": ""}
        valid = {**request, "id": None}
        for driver in (RUST, OCAML):
            with self.subTest(driver=driver):
                payload = [request, {**valid, "optons": {}}, {**valid, "spans": []}, valid]
                completed = subprocess.run(
                    [str(driver)],
                    input="".join(json.dumps(item) + "\n" for item in payload),
                    text=True,
                    capture_output=True,
                    check=True,
                )
                replies = [json.loads(line) for line in completed.stdout.splitlines()]
                self.assertEqual(len(replies), len(payload))
                for index, reply in enumerate(replies[:-1]):
                    with self.subTest(index=index):
                        self.assertIsNone(reply["id"])
                        self.assertIn("error", reply)
                self.assertTrue(replies[-1]["ok"]["valid"])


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
