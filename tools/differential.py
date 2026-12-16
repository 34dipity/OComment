#!/usr/bin/env python3
import base64
import json
import math
import pathlib
import subprocess
import sys
import unicodedata
from typing import Any

JsonObject = dict[str, Any]
Documents = list[tuple[pathlib.Path, JsonObject]]

ROOT = pathlib.Path(__file__).resolve().parents[1]
RUST = ROOT / "rust/target/debug/examples/ref_driver"
OCAML = ROOT / "ocaml/_build/default/bin/main.exe"
CORPUS = ROOT / "spec/fixtures/v1"

FLOOR = CORPUS / "floor.txt"

DEFAULT_OPTIONS = {"policy": "conservative", "layout": "lines"}
PAYLOAD_KEYS = ("spans", "edits", "profile")
FIELD_ORDER = ("id", "language", "dialect", "operation", "options", "spans", "edits", "profile",
               "source_utf8", "source_base64", "note", "expect")

MAX_RECORDED_OUTPUT = 1024

TEXT_SAFE_CONTROL = frozenset("\n\r\t")
TEXT_UNSAFE = frozenset("\u2028\u2029")


def load_floor() -> dict[str, int]:
    floor = {}
    for number, line in enumerate(FLOOR.read_text(encoding="utf-8").splitlines(), start=1):
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        parts = stripped.split()
        if len(parts) != 2 or not parts[1].isdigit():
            raise SystemExit(f"{FLOOR.name}:{number}: expected `name count`, got {line!r}")
        if parts[0] in floor:
            raise SystemExit(f"{FLOOR.name}:{number}: duplicate floor {parts[0]!r}")
        floor[parts[0]] = int(parts[1])
    for name in ("cases", "expectations"):
        if name not in floor:
            raise SystemExit(f"{FLOOR.name}: no `{name}` floor")
    return floor


def load_documents() -> Documents:
    documents = []
    for path in sorted(CORPUS.glob("*.json")):
        document = parse_object(path.read_text(encoding="utf-8"), path.name)
        if not same_json(document.get("version"), 1):
            raise SystemExit(f"{path.name}: unsupported corpus version {document.get('version')!r}")
        if not isinstance(document.get("cases"), list):
            raise SystemExit(f"{path.name}: expected an array of cases")
        documents.append((path, document))
    return documents


def unique_cases(documents: Documents) -> list[JsonObject]:
    cases = []
    origin: dict[str, str] = {}
    for path, document in documents:
        for position, case in enumerate(document["cases"], start=1):
            identifier = case.get("id") if isinstance(case, dict) else None
            if not isinstance(identifier, str) or not identifier.strip():
                raise SystemExit(f"{path.name}: expected a fixture id in case {position}")
            if identifier in origin:
                raise SystemExit(
                    f"duplicate fixture id `{identifier}` in {origin[identifier]} and {path.name}"
                )
            origin[identifier] = path.name
            cases.append(case)
    return cases


def load_cases(documents: Documents) -> list[JsonObject]:
    cases = unique_cases(documents)
    minimum = load_floor()["cases"]
    if len(cases) < minimum:
        raise SystemExit(
            f"the corpus holds {len(cases)} case(s), fewer than the {minimum} required by "
            f"{FLOOR.relative_to(ROOT)}; cases live in {CORPUS.relative_to(ROOT)}/*.json"
        )
    return cases


def decode_binary(field: str, value: object) -> bytes:
    try:
        return canonical_bytes(field, value)
    except (ValueError, TypeError) as error:
        raise SystemExit(str(error)) from error


def text_bytes(field: str, value: object) -> bytes:
    if not isinstance(value, str):
        raise SystemExit(f"{field}: expected a string")
    try:
        return value.encode("utf-8")
    except UnicodeEncodeError as error:
        raise SystemExit(f"{field}: invalid UTF-8 ({error})") from error


def source_bytes(case: JsonObject) -> bytes:
    encoded = "source_base64" in case
    text = "source_utf8" in case
    if encoded == text:
        raise SystemExit(f"{case['id']}: exactly one of `source_utf8` and `source_base64`")
    if encoded:
        return decode_binary("source_base64", case["source_base64"])
    return text_bytes("source_utf8", case["source_utf8"])


def operation_payload(case: JsonObject, operation: str) -> JsonObject:
    match operation:
        case "scan" | "transform":
            required = None
        case "transform-spans":
            required = "spans"
        case "apply_edits":
            required = "edits"
        case "scan-profile" | "transform-profile":
            required = "profile"
        case _:
            raise SystemExit(f"{case['id']}: unknown operation {operation!r}")
    payload = {key: case[key] for key in PAYLOAD_KEYS if key in case}
    if payload.keys() - {required}:
        raise SystemExit(f"{case['id']}: unexpected payload for {operation}")
    if required and not isinstance(payload.get(required), dict if required == "profile" else list):
        raise SystemExit(f"{case['id']}: expected {required} for {operation}")
    return payload


def request(case: JsonObject) -> JsonObject:
    if unknown := case.keys() - FIELD_ORDER:
        raise SystemExit(f"{case['id']}: unknown fixture fields {sorted(unknown)}")
    for name in ("language", "operation", "dialect", "note"):
        if (name == "language" or name in case) and not isinstance(case.get(name), str):
            raise SystemExit(f"{case['id']}: expected a string for {name}")
    overrides = case.get("options", {})
    if not isinstance(overrides, dict):
        raise SystemExit(f"{case['id']}: expected an options object")
    options = dict(DEFAULT_OPTIONS)
    options.update(overrides)
    if "dialect" in case:
        if "dialect" in overrides:
            raise SystemExit(f"{case['id']}: define dialect only once")
        options["dialect"] = case["dialect"]
    operation = case.get("operation", "transform")
    return {
        "id": case["id"],
        "operation": operation,
        "language": case["language"],
        "source_base64": base64.b64encode(source_bytes(case)).decode(),
        "options": options,
        **operation_payload(case, operation),
    }


def expected_bytes(expect: JsonObject) -> bytes | None:
    if "output_base64" in expect:
        return decode_binary("output_base64", expect["output_base64"])
    if "output_utf8" in expect:
        return text_bytes("output_utf8", expect["output_utf8"])
    return None


def observed_comments(report: JsonObject) -> list[JsonObject]:
    return [
        {
            "start": comment["span"]["start"],
            "end": comment["span"]["end"],
            "kind": comment["kind"],
            "action": comment["disposition"]["action"],
        }
        for comment in report["comments"]
    ]


def observed_runs(report: JsonObject) -> list[JsonObject]:
    return [
        {
            "start": run["span"]["start"],
            "end": run["span"]["end"],
            "origin": run["origin"],
            "rule": run["rule"],
            "replacement": run["replacement"],
        }
        for run in report.get("runs", [])
    ]


def observed_diagnostics(report: JsonObject) -> list[JsonObject]:
    return [
        {"code": item["code"], "start": item["span"]["start"], "end": item["span"]["end"]}
        for item in report["diagnostics"]
    ]


def check_expect(case: JsonObject, payload: JsonObject) -> list[str]:
    expect = case["expect"]
    if not isinstance(expect, dict):
        raise SystemExit("expect: expected an object")
    fields = {"valid", "comments", "runs", "diagnostics", "output_utf8", "output_base64"}
    if unknown := expect.keys() - fields:
        raise SystemExit(f"expect: unknown fields {sorted(unknown)}")
    if "output_base64" in expect and "output_utf8" in expect:
        raise SystemExit("expect: choose either output_base64 or output_utf8")
    report = payload.get("report", payload)
    failures = []
    if "valid" in expect and not same_json(report["valid"], expect["valid"]):
        failures.append(f"valid: expected {expect['valid']}, got {report['valid']}")
    for name, observed in (
        ("comments", observed_comments),
        ("runs", observed_runs),
        ("diagnostics", observed_diagnostics),
    ):
        if name in expect:
            actual = observed(report)
            if not same_json(actual, expect[name]):
                failures.append(
                    f"{name}: expected {json.dumps(expect[name])}, got {json.dumps(actual)}"
                )
    wanted = expected_bytes(expect)
    if wanted is not None:
        if "output_base64" not in payload:
            failures.append("output: this operation writes no bytes to pin")
        else:
            output = decode_binary("output_base64", payload["output_base64"])
            if output != wanted:
                failures.append(f"output: expected {wanted!r}, got {output!r}")
    return failures


def same_json(left: object, right: object) -> bool:
    return json.dumps(left, sort_keys=True) == json.dumps(right, sort_keys=True)


def parse_object(text: str, origin: str) -> JsonObject:
    def unique(pairs: list[tuple[str, object]]) -> JsonObject:
        fields: JsonObject = {}
        for key, value in pairs:
            if key in fields:
                raise SystemExit(f"{origin}: duplicate JSON field {key!r}")
            fields[key] = value
        return fields

    def finite(token: str) -> float:
        number = float(token)
        if not math.isfinite(number):
            raise SystemExit(f"{origin}: expected a finite number, got {token!r}")
        return number

    result = json.loads(text, object_pairs_hook=unique, parse_float=finite, parse_constant=finite)
    if not isinstance(result, dict):
        raise SystemExit(f"{origin}: expected a JSON object")
    return result


def complete_report(operation: str | None, payload: JsonObject) -> bool:
    if operation in (None, "apply_edits"):
        return True
    report = payload if operation in ("scan", "scan-profile") else payload.get("report")
    return (
        isinstance(report, dict)
        and isinstance(report.get("language"), str)
        and isinstance(report.get("valid"), bool)
        and isinstance(report.get("comments"), list)
        and isinstance(report.get("diagnostics"), list)
        and isinstance(report.get("runs", []), list)
    )


def run(executable: pathlib.Path | str, requests: list[JsonObject]) -> list[JsonObject]:
    payload = "".join(json.dumps(item, separators=(",", ":")) + "\n" for item in requests)
    completed = subprocess.run([str(executable)], input=payload, text=True, capture_output=True, check=True)
    replies = [parse_object(line, str(executable)) for line in completed.stdout.split("\n") if line]
    if len(replies) != len(requests):
        message = f"{executable}: {len(replies)} replies to {len(requests)} requests"
        raise SystemExit(message)
    for item, reply in zip(requests, replies, strict=True):
        if "id" not in reply or not same_json(reply["id"], item["id"]):
            message = f"{executable}: expected reply for {item['id']!r}, got {reply!r}"
            raise SystemExit(message)
        if ("ok" in reply) == ("error" in reply):
            message = f"{executable}: expected one outcome for {item['id']!r}"
            raise SystemExit(message)
        if ("ok" in reply and not isinstance(reply["ok"], dict)) or (
            "error" in reply and not isinstance(reply["error"], str)
        ):
            raise SystemExit(f"{executable}: invalid outcome for {item['id']!r}")
        if "ok" in reply and not complete_report(item.get("operation"), reply["ok"]):
            raise SystemExit(f"{executable}: malformed report for {item['id']!r}")
    return replies


def text_safe(raw: bytes) -> bool:
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        return False
    return all(
        character in TEXT_SAFE_CONTROL
        or (character not in TEXT_UNSAFE and unicodedata.category(character)[0] != "C")
        for character in text
    )


def recorded_expect(payload: JsonObject) -> JsonObject:
    report = payload.get("report", payload)
    expect: JsonObject = {}
    if "comments" in report:
        expect["valid"] = report["valid"]
        expect["comments"] = observed_comments(report)
        runs = observed_runs(report)
        if runs:
            expect["runs"] = runs
        expect["diagnostics"] = observed_diagnostics(report)
    if "output_base64" in payload:
        output = decode_binary("output_base64", payload["output_base64"])
        if len(output) <= MAX_RECORDED_OUTPUT:
            if text_safe(output):
                expect["output_utf8"] = output.decode("utf-8")
            else:
                expect["output_base64"] = base64.b64encode(output).decode()
    return expect


def record(documents: Documents, agreed: dict[str, JsonObject]) -> int:
    expectations = {
        case["id"]: recorded_expect(agreed[case["id"]])
        for case in unique_cases(documents)
        if "expect" not in case
    }
    for path, document in documents:
        missing = [case for case in document["cases"] if "expect" not in case]
        if not missing:
            continue
        for case in missing:
            case["expect"] = expectations[case["id"]]
        document["cases"] = [
            {key: case[key] for key in FIELD_ORDER if key in case} for case in document["cases"]
        ]
        text = json.dumps(document, indent=2, ensure_ascii=False) + "\n"
        if text != path.read_text(encoding="utf-8"):
            path.write_text(text, encoding="utf-8")
            print(f"{path.name}: rewritten")
    return len(expectations)


def check_edit_replay(case: dict[str, Any], payload: dict[str, Any]) -> str | None:
    if case.get("operation") in {"scan", "scan-profile"}:
        return None
    try:
        return _replay(case, payload)
    except (KeyError, TypeError, ValueError) as error:
        return f"malformed edit data ({error})"


def canonical_bytes(field: str, value: object) -> bytes:
    if not isinstance(value, str):
        message = f"{field}: expected a Base64 string"
        raise TypeError(message)
    try:
        raw = base64.b64decode(value, validate=True)
    except ValueError as error:
        message = f"{field}: invalid Base64 ({error})"
        raise ValueError(message) from error
    if base64.b64encode(raw).decode("ascii") != value:
        message = f"{field}: expected canonical Base64"
        raise ValueError(message)
    return raw


def _replay(case: dict[str, Any], payload: dict[str, Any]) -> str | None:
    source = source_bytes(case)
    applying = case.get("operation") == "apply_edits"
    edits = case["edits"] if applying else payload["edits"]
    if not isinstance(edits, list):
        return "edits must be an array"
    output = bytearray()
    segments = []
    cursor = 0

    def append(end: int, replacement: bytes | None = None) -> None:
        nonlocal cursor
        offset = len(output)
        output.extend(source[cursor:end] if replacement is None else replacement)
        segments.append({
            "original": {"start": cursor, "end": end},
            "output": {"start": offset, "end": len(output)},
            "exact": replacement is None,
        })
        cursor = end

    for edit in edits:
        start, end = edit["span"]["start"], edit["span"]["end"]
        if type(start) is not int or type(end) is not int:
            return "non-integer edit offset"
        if not cursor <= start <= end <= len(source):
            return "invalid edit order or bounds"
        if start != cursor:
            append(start)
        append(end, canonical_bytes("replacement_base64", edit["replacement_base64"]))
    if cursor < len(source) or not edits:
        append(len(source))
    if output != canonical_bytes("output_base64", payload["output_base64"]):
        return "output differs from edit replay"
    if not applying and not same_json(segments, payload.get("source_map")):
        return "source map differs from edit replay"
    return None


def main(argv: list[str]) -> int:
    unknown = [argument for argument in argv if argument != "--record"]
    if unknown:
        print(f"unsupported argument(s): {' '.join(unknown)}", file=sys.stderr)
        return 2
    documents = load_documents()
    cases = load_cases(documents)
    requests = [request(case) for case in cases]
    rust = run(RUST, requests)
    ocaml = run(OCAML, requests)
    failures = 0
    expected = 0
    for case, left, right in zip(cases, rust, ocaml, strict=True):
        label = f"{case['id']} ({case['language']})"
        if not same_json(left, right):
            failures += 1
            print(f"refinement: driver mismatch: {label}", file=sys.stderr)
            print(json.dumps({"rust": left, "ocaml": right}, indent=2), file=sys.stderr)
            continue
        if "ok" not in left:
            failures += 1
            print(f"refused: {label} {left.get('error')!r}", file=sys.stderr)
            continue
        if problem := check_edit_replay(case, left["ok"]):
            failures += 1
            print(f"refinement: {label} {problem}", file=sys.stderr)
            continue
        if "expect" not in case:
            continue
        expected += 1
        for problem in check_expect(case, left["ok"]):
            failures += 1
            print(f"expect: {label} {problem}", file=sys.stderr)
    if failures:
        print(f"{failures} differential fixture failure(s)", file=sys.stderr)
        return 1
    print(f"{len(requests)} Rust/OCaml differential fixtures passed, {expected} against a recorded expectation")
    if "--record" in argv:
        agreed = {
            case["id"]: response["ok"] for case, response in zip(cases, rust, strict=True)
        }
        added = record(documents, agreed)
        print(f"recorded {added} new expectation(s); {expected} were already recorded")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
