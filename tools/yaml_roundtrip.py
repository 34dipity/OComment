"""Removing a comment from a YAML document must not change what it parses to."""

import argparse
import base64
import itertools
import json
import math
import pathlib
import random
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

try:
    import yaml
except ModuleNotFoundError:
    raise SystemExit("yaml_roundtrip.py needs PyYAML: pip install pyyaml")

ROOT = pathlib.Path(__file__).resolve().parents[1]
DEFAULT_BINARY = (ROOT / "rust/target/debug/ocomment").with_suffix(".exe" if sys.platform == "win32" else "")
CORPUS = ROOT / "spec/fixtures/v1"
LAYOUTS = ("lines", "columns", "compact")
POLICIES = ("safe", "legal", "all")

DEFAULT_CASES = 2400

MINIMUM_CHECKED = 2000

MINIMUM_PARSE_RATE = MINIMUM_CHECKED / DEFAULT_CASES

DEFAULT_JOBS = 24


def minimum_checked(cases: int) -> int:
    if cases >= DEFAULT_CASES:
        return MINIMUM_CHECKED
    return math.ceil(MINIMUM_PARSE_RATE * cases)


MINIMUM_REWRITTEN = 0.5

BLOCK_HEADERS = ("|", "|-", "|+", ">", ">-", ">+", "|2", "|2+", "|+2", ">2-")

DIRECTIVE = "# yamllint disable-line rule:line-length"

SCHEMA = "# yaml-language-server: $schema=https://example.test/schema.json"
LICENSE = "# SPDX-License-Identifier: MIT"

SURVIVORS = (DIRECTIVE, SCHEMA, LICENSE)


Document = tuple[str, str]
Run = tuple[str, str]


def corpus_documents() -> list[Document]:
    documents = []
    for path in sorted(CORPUS.glob("*.json")):
        for case in json.loads(path.read_text(encoding="utf-8"))["cases"]:
            if case.get("language") != "yaml":
                continue
            if "source_utf8" in case:
                source = case["source_utf8"]
            else:
                try:
                    source = base64.b64decode(case["source_base64"]).decode("utf-8")
                except UnicodeDecodeError:
                    continue
            documents.append((f"corpus-{case['id']}", source))
    return documents


def swept_documents() -> list[Document]:
    documents = []
    patterns = [""]
    for width in range(1, 5):
        patterns.extend("".join(item) for item in itertools.product("BC", repeat=width))
    for width in range(1, 4):
        patterns.extend(
            "".join(item)
            for item in itertools.product("BCD", repeat=width)
            if "D" in item
        )
    for header in BLOCK_HEADERS:
        for pattern in patterns:
            for lead in ("", "B"):
                for tail in ("z: 1", ""):
                    lines = [f"k: {header}", "  a", "  b"]
                    for index, item in enumerate(lead + pattern):
                        if item == "B":
                            lines.append("")
                        elif item == "D":
                            lines.append(DIRECTIVE)
                        else:
                            lines.append(f"# c{index}")
                    if tail:
                        lines.append(tail)
                    identifier = (
                        f"sweep-{header}-{lead or 'x'}-{pattern or 'none'}-{tail or 'eof'}"
                    )
                    documents.append((identifier, "\n".join(lines) + "\n"))
    return documents


def structural_documents() -> list[Document]:
    documents = []
    survivors = {"D": DIRECTIVE, "S": SCHEMA, "L": LICENSE}
    alphabet = ("B", "C", "c", "D", "d", "S", "s", "L", "l")
    patterns: list[str] = []
    for width in (1, 2):
        patterns.extend(
            "".join(item)
            for item in itertools.product(alphabet, repeat=width)
            if any(item.islower() for item in item)
        )
    for header in BLOCK_HEADERS:
        for depth in (2, 3):
            for pattern in patterns:
                lines = [f"k: {header}", " " * depth + "a"]
                for index, item in enumerate(pattern):
                    if item == "B":
                        lines.append("")
                        continue
                    indent = " " * depth if item.islower() else ""
                    body = survivors.get(item.upper(), f"# c{index}")
                    lines.append(indent + body)
                lines.append("z: 1")
                documents.append(
                    (f"structural-{header}-{depth}-{pattern}", "\n".join(lines) + "\n")
                )
    return documents


class Generator:
    def __init__(self, rng: random.Random) -> None:
        self.rng = rng
        self.counter = 0

    def name(self, prefix: str) -> str:
        self.counter += 1
        return f"{prefix}{self.counter}"

    def comment_line(self, limit: int) -> str:
        indent = self.rng.randrange(0, max(limit, 0) + 1)
        if self.rng.random() < 0.3:
            return " " * indent + self.rng.choice(SURVIVORS)
        return " " * indent + f"# {self.name('note')}"

    def separators(self, lines: list[str], limit: int) -> None:
        for _ in range(self.rng.randrange(0, 3)):
            if self.rng.random() < 0.45:
                lines.append("")
            else:
                lines.append(self.comment_line(limit))

    def scalar(self) -> str:
        return self.rng.choice(
            [
                "1",
                "true",
                "null",
                "plain text",
                '"quoted # hash"',
                "'single # hash'",
                "[1, 2]",
                "{a: 1}",
                "0.5",
            ]
        )

    def header(self, extra: int) -> str:
        style = self.rng.choice("|>")
        chomping = self.rng.choice(["", "", "-", "+", "+"])
        indicator = str(extra) if self.rng.random() < 0.3 else ""
        if indicator and chomping and self.rng.random() < 0.5:
            return style + chomping + indicator
        return style + indicator + chomping

    def block_scalar(
        self, lines: list[str], head: str, owner_indent: int, *, own_line: bool
    ) -> None:
        extra = self.rng.choice([1, 2, 2, 3])
        header = self.header(extra)
        comment = f" # {self.name('head')}" if self.rng.random() < 0.2 else ""
        if own_line:
            lines.append(head.rstrip())
            lines.append(" " * (owner_indent + 2) + header + comment)
        else:
            lines.append(head + header + comment)
        body = " " * (owner_indent + extra)
        for _ in range(self.rng.randrange(1, 4)):
            lines.append(body + self.name("line"))
            if self.rng.random() < 0.25:
                lines.append("")
        for _ in range(self.rng.randrange(0, 4)):
            if self.rng.random() < 0.5:
                lines.append("")
            else:
                lines.append(self.comment_line(owner_indent + extra + 2))

    def value(self, lines: list[str], indent: int, depth: int, prefix: str) -> None:
        roll = self.rng.random()
        if depth <= 0 or roll < 0.4:
            trailing = f" # {self.name('eol')}" if self.rng.random() < 0.3 else ""
            lines.append(" " * indent + prefix + self.scalar() + trailing)
        elif roll < 0.65:
            lines.append(" " * indent + prefix.rstrip())
            self.separators(lines, indent + 2)
            self.node(lines, indent + 2, depth - 1)
        else:
            self.block_scalar(
                lines, " " * indent + prefix, indent, own_line=self.rng.random() < 0.25
            )

    def node(self, lines: list[str], indent: int, depth: int) -> None:
        if self.rng.random() < 0.55:
            for index in range(self.rng.randrange(1, 4)):
                if index:
                    self.separators(lines, indent)
                self.value(lines, indent, depth, f"{self.name('k')}: ")
        else:
            for index in range(self.rng.randrange(1, 4)):
                if index:
                    self.separators(lines, indent)
                self.value(lines, indent, depth, "- ")

    def document(self) -> str:
        lines: list[str] = []
        for index in range(self.rng.randrange(1, 3)):
            if index:
                lines.append("---")
            self.separators(lines, 0)
            self.node(lines, 0, self.rng.randrange(1, 4))
            self.separators(lines, 0)
        text = "\n".join(lines) + "\n"
        if self.rng.random() < 0.25:
            text = text.replace("\n", "\r\n")
        return text


def generated_documents(count: int, seed: int) -> list[Document]:
    rng = random.Random(seed)
    generator = Generator(rng)
    return [(f"gen-{index:05d}", generator.document()) for index in range(count)]


def parse(text: str) -> list[object] | None:
    try:
        return list(yaml.safe_load_all(text))
    except (yaml.YAMLError, ValueError, OverflowError):
        return None


def strip_chunk(
    binary: pathlib.Path,
    layout: str,
    policy: str,
    sources: list[str],
    room: pathlib.Path,
) -> list[str]:
    if room.exists():
        shutil.rmtree(room)
    room.mkdir(parents=True)
    config = room / "ocomment.toml"
    config.write_text("version = 1\n", encoding="utf-8")
    paths = []
    for index, source in enumerate(sources):
        path = room / f"doc{index:06d}.yaml"
        path.write_bytes(source.encode("utf-8"))
        paths.append(path)
    result = subprocess.run(
        [
            str(binary),
            "fix",
            "--language",
            "yaml",
            "--policy",
            policy,
            "--layout",
            layout,
            "--force-protected",
            "--config",
            str(config),
            str(room),
        ],
        capture_output=True,
        check=False,
    )
    report = result.stdout.decode("utf-8", "replace")
    if result.returncode not in (0, 1) or "invalid syntax" in report:
        raise SystemExit(
            f"ocomment fix --policy {policy} --layout {layout} exited "
            f"{result.returncode}\n{report}{result.stderr.decode('utf-8', 'replace')}"
        )
    return [path.read_bytes().decode("utf-8", "replace") for path in paths]


def strip_all(
    binary: pathlib.Path,
    runs: list[Run],
    sources: list[str],
    workdir: pathlib.Path,
    jobs: int,
) -> dict[Run, list[str]]:
    chunks = max(1, -(-jobs // len(runs)))
    size = max(1, -(-len(sources) // chunks))
    tasks = [
        (layout, policy, start, sources[start : start + size])
        for layout, policy in runs
        for start in range(0, max(len(sources), 1), size)
    ]

    def run(task: tuple[str, str, int, list[str]]) -> tuple[Run, int, list[str]]:
        layout, policy, start, chunk = task
        room = workdir / f"{layout}-{policy}-{start:07d}"
        return (layout, policy), start, strip_chunk(binary, layout, policy, chunk, room)

    outputs: dict[Run, list[tuple[int, list[str]]]] = {pair: [] for pair in runs}
    with ThreadPoolExecutor(max_workers=max(jobs, 1)) as pool:
        for pair, start, chunk in pool.map(run, tasks):
            outputs[pair].append((start, chunk))
    return {
        pair: [output for _, chunk in sorted(pieces) for output in chunk]
        for pair, pieces in outputs.items()
    }


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    parser.add_argument("--cases", type=int, default=DEFAULT_CASES)
    parser.add_argument("--seed", type=int, default=11)
    parser.add_argument(
        "--show", type=int, default=10, help="how many failures to print in full"
    )
    parser.add_argument(
        "--jobs",
        type=int,
        default=DEFAULT_JOBS,
        help="how many `ocomment fix` runs may be in flight at once",
    )
    arguments = parser.parse_args(argv)
    if arguments.cases < 0:
        parser.error("--cases cannot be negative")
    if arguments.show < 0:
        parser.error("--show cannot be negative")
    if arguments.jobs <= 0:
        parser.error("--jobs must be positive")
    if not arguments.binary.exists():
        raise SystemExit(
            f"{arguments.binary} is not built: "
            "cargo build --manifest-path rust/Cargo.toml -p ocomment"
        )

    generated = generated_documents(arguments.cases, arguments.seed)
    documents = (
        corpus_documents() + swept_documents() + structural_documents() + generated
    )
    generated_ids = {identifier for identifier, _ in generated}
    live = [
        (identifier, source, parsed)
        for identifier, source in documents
        for parsed in [parse(source)]
        if parsed is not None
    ]
    skipped = len(documents) - len(live)
    sources = [source for _, source, _ in live]
    failures = []
    rewritten = 0
    runs = [(layout, policy) for layout in LAYOUTS for policy in POLICIES]
    with tempfile.TemporaryDirectory(prefix="ocomment-yaml-roundtrip-") as room:
        stripped = strip_all(
            arguments.binary, runs, sources, pathlib.Path(room), arguments.jobs
        )
    for layout, policy in runs:
        for (identifier, source, parsed), output in zip(
            live, stripped[layout, policy], strict=True
        ):
            rewritten += output != source
            after = parse(output)
            if after is None or yaml.safe_dump_all(after) != yaml.safe_dump_all(parsed):
                failures.append(
                    (layout, policy, identifier, source, output, parsed, after)
                )

    pairs = len(live) * len(runs)
    for layout, policy, identifier, source, output, parsed, after in failures[
        : arguments.show
    ]:
        print(f"--- {identifier} [{policy}/{layout}]")
        print(f"    before {source!r}")
        print(f"     after {output!r}")
        print(f"    parsed {parsed!r}")
        print(f"        -> {after!r}" if after is not None else "        -> did not parse")
    if failures:
        tally: dict[Run, int] = {}
        for failure in failures:
            tally[failure[1], failure[0]] = tally.get((failure[1], failure[0]), 0) + 1
        breakdown = ", ".join(
            f"{count} under {policy}/{layout}"
            for (policy, layout), count in sorted(tally.items())
        )
        print(
            f"{len(failures)} YAML round-trip failure(s) over {pairs} parsed "
            f"document/layout/policy triples ({breakdown}; {skipped} of "
            f"{len(documents)} documents PyYAML rejected before)"
        )
        return 1
    generated_live = sum(1 for identifier, _, _ in live if identifier in generated_ids)
    floor = minimum_checked(arguments.cases)
    if generated_live < floor:
        print(
            f"only {generated_live} generated document(s) parsed, fewer than the "
            f"{floor} this gate requires; raise --cases or fix the generator"
        )
        return 1
    if rewritten < MINIMUM_REWRITTEN * pairs:
        print(
            f"only {rewritten} of {pairs} runs changed the document at all, under the "
            f"{MINIMUM_REWRITTEN:.0%} this gate requires: the sweep is not exercising a removal"
        )
        return 1
    print(
        f"YAML round-trip holds: {pairs} parsed document/layout/policy triples "
        f"({len(live)} documents, {generated_live} of them generated, over "
        f"{len(LAYOUTS)} layouts and {len(POLICIES)} policies; {rewritten} of the "
        f"triples were actually rewritten, and {skipped} of {len(documents)} "
        f"documents were rejected by PyYAML before the removal)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
