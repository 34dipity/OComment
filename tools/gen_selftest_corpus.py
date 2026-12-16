"""Build the corpus `ocomment selftest` carries inside the binary."""

from __future__ import annotations

import argparse
import json
import pathlib
import sys
from typing import TYPE_CHECKING

if TYPE_CHECKING or __package__:
    from .differential import load_documents
else:
    from differential import load_documents

ROOT = pathlib.Path(__file__).resolve().parents[1]
CORPUS = ROOT / "spec/fixtures/v1"
FLOOR = CORPUS / "floor.txt"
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


def floors() -> dict[str, int]:
    found: dict[str, int] = {}
    for number, line in enumerate(FLOOR.read_text(encoding="utf-8").splitlines(), 1):
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        fields = stripped.split()
        if len(fields) != 2:
            raise SystemExit(f"floor.txt:{number}: expected `name count`, got {line!r}")
        found[fields[0]] = int(fields[1])
    for name in ("cases", "expectations"):
        if name not in found:
            raise SystemExit(f"floor.txt names no `{name}`")
    return found


def corpus() -> str:
    cases = []
    for _, document in load_documents():
        for case in document["cases"]:
            if "expect" not in case:
                continue
            slim = {key: case[key] for key in CASE_KEYS if key in case}
            slim["expect"] = {
                key: case["expect"][key] for key in EXPECT_KEYS if key in case["expect"]
            }
            cases.append(slim)
    document = {"version": 1, "floors": floors(), "cases": cases}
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
