"""Build the corpus `ocomment selftest` carries inside the binary."""

from __future__ import annotations

import argparse
import json
import pathlib
import sys
from typing import TYPE_CHECKING

if TYPE_CHECKING or __package__:
    from .differential import load_documents, load_floor, unique_cases
else:
    from differential import load_documents, load_floor, unique_cases

ROOT = pathlib.Path(__file__).resolve().parents[1]
TARGET = ROOT / "rust/ocomment/assets/selftest-corpus.json"

CASE_KEYS = (
    "id",
    "language",
    "dialect",
    "operation",
    "options",
    "profile",
    "source_utf8",
    "source_base64",
)

EXPECT_KEYS = ("valid", "comments", "output_utf8", "output_base64")


def corpus() -> str:
    cases = []
    for case in unique_cases(load_documents()):
        if "expect" not in case:
            continue
        slim = {key: case[key] for key in CASE_KEYS if key in case}
        slim["expect"] = {
            key: case["expect"][key] for key in EXPECT_KEYS if key in case["expect"]
        }
        cases.append(slim)
    floors = load_floor()
    for name in ("cases", "expectations"):
        if len(cases) < floors[name]:
            raise SystemExit(
                f"The {name} floor is {floors[name]}, but the embedded count is {len(cases)}."
            )
    document = {"version": 1, "floors": floors, "cases": cases}
    return json.dumps(document, separators=(",", ":"), ensure_ascii=False) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--check",
        action="store_true",
        help="fail instead of writing when the embedded corpus is out of date",
    )
    args = parser.parse_args()

    expected = corpus()
    actual = TARGET.read_text(encoding="utf-8") if TARGET.is_file() else None
    if args.check:
        if actual != expected:
            print(
                f"{TARGET.relative_to(ROOT)} is not what spec/fixtures/v1 would"
                " produce; regenerate it with"
                " `python3 tools/gen_selftest_corpus.py`",
                file=sys.stderr,
            )
            return 1
        print("the embedded self-test corpus matches spec/fixtures/v1")
        return 0
    if actual == expected:
        print("the embedded self-test corpus is already current")
        return 0
    TARGET.write_text(expected, encoding="utf-8")
    print(f"wrote {TARGET.relative_to(ROOT)} ({len(expected):,} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
