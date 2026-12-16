#!/usr/bin/env python3
from __future__ import annotations

import argparse
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import tomllib


def _isolated_environment() -> dict[str, str]:
    environment = dict(os.environ)
    empty = tempfile.mkdtemp(prefix="ocomment-no-user-config-")
    environment.update({"HOME": empty, "XDG_CONFIG_HOME": empty})
    return environment


ISOLATED = _isolated_environment()



ROOT = pathlib.Path(__file__).resolve().parents[1]

SARIF_SCHEMA = "https://json.schemastore.org/sarif-2.1.0.json"
SARIF_LEVELS = frozenset({"none", "note", "warning", "error"})
SARIF_SRCROOT = "%SRCROOT%"
SARIF_STDIN_URI = "<stdin>"


SARIF_URI_CASES: tuple[tuple[str, str | None, bool], ...] = (
    ("a.rs", SARIF_SRCROOT, True),
    ("sub/doc.rs", SARIF_SRCROOT, True),
    (SARIF_STDIN_URI, None, True),
    ("/tmp/a.rs", None, True),
    ("C:/src/a.rs", None, True),
    ("../sibling/a.rs", None, True),
    ("sub/../../sibling/a.rs", None, True),
    ("a.rs", None, False),
    ("../sibling/a.rs", SARIF_SRCROOT, False),
    ("sub/../../sibling/a.rs", SARIF_SRCROOT, False),
    ("/tmp/a.rs", SARIF_SRCROOT, False),
    ("C:/src/a.rs", SARIF_SRCROOT, False),
    (SARIF_STDIN_URI, SARIF_SRCROOT, False),
    ("./a.rs", SARIF_SRCROOT, False),
    ("sub/./doc.rs", SARIF_SRCROOT, False),
    ("sub\\doc.rs", SARIF_SRCROOT, False),
    ("./c:/a.rs", SARIF_SRCROOT, True),
    ("c:/a.rs", SARIF_SRCROOT, False),
    ("./c:/a.rs", None, False),
    ("c:/a.rs", None, True),
)


def self_test() -> int:
    broken: list[str] = []
    for uri, base, valid in SARIF_URI_CASES:
        location: dict[str, object] = {"uri": uri}
        if base is not None:
            location["uriBaseId"] = base
        failures: list[str] = []
        check_sarif_uri(location, "self-test", failures)
        if valid and failures:
            broken.append(f"{location!r} is emitted by the CLI but rejected: {failures}")
        elif not valid and not failures:
            broken.append(f"{location!r} is accepted, but no reader can resolve it")
    if broken:
        print("tools/validate_schemas.py --self-test:")
        print("\n".join(f"  {failure}" for failure in broken))
        return 1
    return 0


def check_sarif_region(region: object, where: str, failures: list[str]) -> None:
    if not isinstance(region, dict):
        failures.append(f"{where} is not an object")
        return
    for field in ("startLine", "startColumn", "endLine", "endColumn"):
        value = region.get(field)
        if not isinstance(value, int) or isinstance(value, bool) or value < 1:
            failures.append(f"{where}.{field} is not a 1-based integer: {value!r}")
    start_line, end_line = region.get("startLine"), region.get("endLine")
    if isinstance(start_line, int) and isinstance(end_line, int) and end_line < start_line:
        failures.append(f"{where} ends on line {end_line} before line {start_line}")


def sarif_drive_letter(segment: str) -> bool:
    return len(segment) == 2 and segment[1] == ":" and segment[0].isalpha()


def sarif_uri_is_absolute(uri: str) -> bool:
    return uri.startswith("/") or sarif_drive_letter(uri.split("/", 1)[0])


def sarif_disambiguated_drive(uri: str) -> bool:
    head, separator, rest = uri.partition("/")
    return head == "." and bool(separator) and sarif_drive_letter(rest.split("/", 1)[0])


def check_sarif_uri(location: object, where: str, failures: list[str]) -> None:
    if not isinstance(location, dict):
        failures.append(f"{where} is not an object")
        return
    uri = location.get("uri")
    base = location.get("uriBaseId")
    if not isinstance(uri, str) or not uri:
        failures.append(f"{where}.uri is not a non-empty string: {uri!r}")
        return
    if "://" in uri:
        failures.append(f"{where}.uri is a URL rather than a path: {uri!r}")
        return
    if "\\" in uri:
        failures.append(f"{where}.uri uses a backslash separator: {uri!r}")
    if "/./" in uri or (uri.startswith("./") and not sarif_disambiguated_drive(uri)):
        failures.append(f"{where}.uri keeps a `.` segment: {uri!r}")
    if uri == SARIF_STDIN_URI or sarif_uri_is_absolute(uri) or ".." in uri.split("/"):
        if base is not None:
            failures.append(f"{where}.uriBaseId is {base!r}, but {uri!r} is under no base")
    elif base != SARIF_SRCROOT:
        failures.append(f"{where}.uriBaseId is {base!r}, expected {SARIF_SRCROOT!r}")


def check_sarif_rules(
    driver: dict[str, object], where: str, failures: list[str]
) -> dict[str, int]:
    rules = driver.get("rules")
    if not isinstance(rules, list) or not rules:
        failures.append(f"{where}.rules is not a non-empty array")
        return {}
    indices: dict[str, int] = {}
    for index, rule in enumerate(rules):
        spot = f"{where}.rules[{index}]"
        if not isinstance(rule, dict):
            failures.append(f"{spot} is not an object")
            continue
        identifier = rule.get("id")
        if not isinstance(identifier, str) or not identifier:
            failures.append(f"{spot}.id is not a non-empty string: {identifier!r}")
            continue
        if identifier in indices:
            failures.append(f"{spot}.id describes `{identifier}` a second time")
        else:
            indices[identifier] = index
        for field in ("shortDescription", "fullDescription"):
            described = rule.get(field)
            text = described.get("text") if isinstance(described, dict) else None
            if not isinstance(text, str) or not text:
                failures.append(f"{spot}.{field}.text is not a non-empty string: {text!r}")
        help_uri = rule.get("helpUri")
        if not isinstance(help_uri, str) or not help_uri.startswith("https://"):
            failures.append(f"{spot}.helpUri is not an https URL: {help_uri!r}")
        configuration = rule.get("defaultConfiguration")
        level = configuration.get("level") if isinstance(configuration, dict) else None
        if level not in SARIF_LEVELS:
            failures.append(f"{spot}.defaultConfiguration.level is {level!r}, not a SARIF level")
    return indices


def check_sarif(path: pathlib.Path) -> int:
    failures: list[str] = []
    try:
        document = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as error:
        print(f"{path}: {error}")
        return 1

    if not isinstance(document, dict):
        print(f"{path}: top level is not an object")
        return 1
    if document.get("version") != "2.1.0":
        failures.append(f"version is {document.get('version')!r}, expected '2.1.0'")
    if document.get("$schema") != SARIF_SCHEMA:
        failures.append(f"$schema is {document.get('$schema')!r}, expected {SARIF_SCHEMA!r}")

    runs = document.get("runs")
    if not isinstance(runs, list) or not runs:
        print(f"{path}: runs is not a non-empty array")
        return 1

    results_seen = 0
    rules_seen = 0
    for index, run in enumerate(runs):
        where = f"runs[{index}]"
        if not isinstance(run, dict):
            failures.append(f"{where} is not an object")
            continue
        driver = run.get("tool", {}).get("driver", {}) if isinstance(run.get("tool"), dict) else {}
        rules: dict[str, int] = {}
        if not isinstance(driver, dict) or driver.get("name") != "ocomment":
            failures.append(f"{where}.tool.driver.name is not 'ocomment'")
        else:
            if not isinstance(driver.get("informationUri"), str):
                failures.append(f"{where}.tool.driver.informationUri is missing")
            version = driver.get("version")
            if not isinstance(version, str) or not version:
                failures.append(f"{where}.tool.driver.version is not a non-empty string: {version!r}")
            rules = check_sarif_rules(driver, f"{where}.tool.driver", failures)
            rules_seen += len(rules)
        results = run.get("results")
        if not isinstance(results, list):
            failures.append(f"{where}.results is not an array")
            continue
        for position, result in enumerate(results):
            results_seen += 1
            spot = f"{where}.results[{position}]"
            if not isinstance(result, dict):
                failures.append(f"{spot} is not an object")
                continue
            rule_id = result.get("ruleId")
            if not isinstance(rule_id, str) or not rule_id:
                failures.append(f"{spot}.ruleId is not a non-empty string")
            else:
                rule_index = result.get("ruleIndex")
                if not isinstance(rule_index, int) or isinstance(rule_index, bool):
                    failures.append(f"{spot}.ruleIndex is not an integer: {rule_index!r}")
                elif rule_id not in rules:
                    failures.append(f"{spot}.ruleId `{rule_id}` is described by no rule")
                elif rules[rule_id] != rule_index:
                    failures.append(
                        f"{spot}.ruleIndex is {rule_index}, "
                        f"but `{rule_id}` is rules[{rules[rule_id]}]"
                    )
            message = result.get("message")
            if not isinstance(message, dict) or not isinstance(message.get("text"), str) or not message["text"]:
                failures.append(f"{spot}.message.text is not a non-empty string")
            if result.get("level") not in SARIF_LEVELS:
                failures.append(f"{spot}.level is {result.get('level')!r}, not a SARIF level")
            locations = result.get("locations")
            if not isinstance(locations, list) or not locations:
                failures.append(f"{spot}.locations is not a non-empty array")
                continue
            for slot, location in enumerate(locations):
                place = f"{spot}.locations[{slot}].physicalLocation"
                physical = location.get("physicalLocation") if isinstance(location, dict) else None
                if not isinstance(physical, dict):
                    failures.append(f"{place} is not an object")
                    continue
                check_sarif_uri(physical.get("artifactLocation"), f"{place}.artifactLocation", failures)
                if "region" in physical:
                    check_sarif_region(physical["region"], f"{place}.region", failures)
            for slot, fix in enumerate(result.get("fixes", []) or []):
                place = f"{spot}.fixes[{slot}]"
                changes = fix.get("artifactChanges") if isinstance(fix, dict) else None
                if not isinstance(changes, list) or not changes:
                    failures.append(f"{place}.artifactChanges is not a non-empty array")
                    continue
                for offset, change in enumerate(changes):
                    corner = f"{place}.artifactChanges[{offset}]"
                    if not isinstance(change, dict):
                        failures.append(f"{corner} is not an object")
                        continue
                    check_sarif_uri(change.get("artifactLocation"), f"{corner}.artifactLocation", failures)
                    replacements = change.get("replacements")
                    if not isinstance(replacements, list) or not replacements:
                        failures.append(f"{corner}.replacements is not a non-empty array")
                        continue
                    for edge, replacement in enumerate(replacements):
                        if not isinstance(replacement, dict):
                            failures.append(f"{corner}.replacements[{edge}] is not an object")
                            continue
                        check_sarif_region(
                            replacement.get("deletedRegion"),
                            f"{corner}.replacements[{edge}].deletedRegion",
                            failures,
                        )

    if failures:
        print(f"{path}:")
        print("\n".join(f"  {failure}" for failure in failures))
        return 1
    print(f"{path}: valid SARIF 2.1.0 with {results_seen} ocomment results under {rules_seen} rules")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary",
        type=pathlib.Path,
        default=(ROOT / "rust/target/debug/ocomment").with_suffix(".exe" if os.name == "nt" else ""),
    )
    parser.add_argument(
        "--sarif",
        type=pathlib.Path,
        help="validate this `--format sarif` document instead of the canonical schemas",
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="check the artifact-URI rule against the URIs the CLI emits, and stop",
    )
    args = parser.parse_args()
    if self_test() != 0:
        return 1
    if args.self_test:
        print(f"{len(SARIF_URI_CASES)} artifact URI cases agree with the emitter")
        return 0
    if args.sarif is not None:
        return check_sarif(args.sarif)

    import jsonschema

    config_schema = json.loads((ROOT / "spec/config.schema.json").read_text())
    result_schema = json.loads((ROOT / "spec/result.schema.json").read_text())
    trace_schema = json.loads((ROOT / "spec/trace.schema.json").read_text())
    summary_schema = json.loads((ROOT / "spec/summary.schema.json").read_text())
    jsonschema.Draft202012Validator.check_schema(config_schema)
    jsonschema.Draft202012Validator.check_schema(result_schema)
    jsonschema.Draft202012Validator.check_schema(trace_schema)
    jsonschema.Draft202012Validator.check_schema(summary_schema)
    limits = jsonschema.Draft202012Validator(config_schema)
    for value in (0, -1, 1.5, "1", True):
        policy = {"allow": {"max_doc_lines": value}}
        if limits.is_valid({"version": 1, "policy": policy}):
            print(f"max_doc_lines accepted {value!r}", file=sys.stderr)
            return 1
    limits.validate({"version": 1, "policy": {"allow": {"max_doc_lines": 1}}})

    with (ROOT / "spec/default-config.toml").open("rb") as stream:
        jsonschema.validate(tomllib.load(stream), config_schema)

    binary = args.binary.resolve()
    if not binary.is_file():
        parser.error(f"CLI binary does not exist: {binary}")
    with tempfile.TemporaryDirectory(prefix="ocomment-schema-") as raw:
        directory = pathlib.Path(raw)
        (directory / ".ocomment.toml").write_bytes(
            b'version = 1\n\n[policy]\nmode = "conservative"\n\n'
            b'[policy.allow]\ntags = ["NOTE"]\n\n'
            b'[style]\nwrap = "sentence"\nspace_after_marker = true\n'
            b"trailing_whitespace = false\n"
        )
        (directory / "removed.rs").write_bytes(b"let value = 1; // removable\n")
        (directory / "rewritten.rs").write_bytes(
            b"// NOTE: A first sentence wrapped to a\n"
            b"// NOTE: column. A second sentence in the same paragraph.\n"
            b"//NOTE: no space after the marker.\n"
            b"let value = 1;\n"
        )
        for argv in (
            ["scan", "removed.rs", "--format", "json"],
            ["scan", "rewritten.rs", "--format", "json"],
            ["check", ".", "--format", "json", "--explain"],
        ):
            completed = subprocess.run(
                [str(binary), *argv],
                cwd=directory,
                check=False,
                capture_output=True,
                env=ISOLATED,
            )
            document = json.loads(completed.stdout)
            jsonschema.validate(document, result_schema)

    with tempfile.TemporaryDirectory(prefix="ocomment-trace-") as raw:
        directory = pathlib.Path(raw)
        (directory / "schema.rs").write_bytes(b"let value = 1; // removable\n")
        (directory / "opaque.unknownext").write_bytes(b"not a language\n")
        completed = subprocess.run(
            [str(binary), "diff", ".", "--quiet", "--trace", "json"],
            cwd=directory,
            check=False,
            capture_output=True,
            env=ISOLATED,
        )
    seen: set[str] = set()
    for line in completed.stderr.decode().splitlines():
        if not line.strip():
            continue
        event = json.loads(line)
        jsonschema.validate(event, trace_schema)
        seen.add(event["event"])
    expected = {
        "config-resolved",
        "file-detected",
        "file-skipped",
        "comment-decided",
        "edit-planned",
        "file-summary",
    }
    with tempfile.TemporaryDirectory(prefix="ocomment-summary-") as raw:
        directory = pathlib.Path(raw)
        (directory / "schema.rs").write_bytes(b"let value = 1; // removable\n")
        (directory / "opaque.unknownext").write_bytes(b"not a language\n")
        (directory / "mise.lock").write_bytes(b"version = 1\n")
        runs = (
            (["check"], "check"),
            (["check", "--deny-skipped=generated-file"], "check"),
            (["scan"], "scan"),
            (["diff"], "diff"),
            (["fix"], "fix"),
            (["fix", "--tidy"], "tidy"),
        )
        for argv, operation in runs:
            summary_file = directory / f"{operation}.json"
            subprocess.run(
                [str(binary), *argv, ".", "--quiet", "--summary", str(summary_file)],
                cwd=directory,
                check=False,
                capture_output=True,
            )
            document = json.loads(summary_file.read_text())
            jsonschema.validate(document, summary_schema)
            if "--deny-skipped=generated-file" in argv and document.get("denied_skips") != 1:
                print("the summary omitted the denied generated file")
                return 1
            if document["operation"] != operation:
                print(f"the summary of a {operation} run says {document['operation']!r}")
                return 1

    if seen != expected:
        print(
            "the trace fixture reached "
            f"{sorted(seen)} but the schema describes {sorted(expected)}"
        )
        return 1
    print(
        "config, result, trace and summary schemas validate canonical runtime"
        f" examples ({len(seen)} trace events reached)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
