"""Regenerate the documentation pages that are derived rather than written."""

from __future__ import annotations

import argparse
import difflib
import itertools
import os
import pathlib
import re
import subprocess
import tempfile
import tomllib
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING or __package__:
    from .directive_samples import (
        NIX_SHELL_INTERPRETERS,
        SampleKey,
        sample_keys,
        scan_report,
    )
else:
    from directive_samples import (
        NIX_SHELL_INTERPRETERS,
        SampleKey,
        sample_keys,
        scan_report,
    )


ROOT = pathlib.Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"
LANGUAGES = ROOT / "spec/languages.toml"
DIRECTIVES = ROOT / "spec/directives.toml"
MAN_PAGE = DOCS / "ocomment.1"
DEFAULT_BINARIES = (
    (ROOT / "rust/target/debug/ocomment").with_suffix(".exe" if os.name == "nt" else ""),
    (ROOT / "rust/target/release/ocomment").with_suffix(".exe" if os.name == "nt" else ""),
)

PROTECTED_SAMPLES: dict[SampleKey, tuple[str, str | None, bytes]] = {
    "fish line continuation": ("fish", None, b"echo ok \\\n# continued\n| string trim\n"),
    "Makefile backslash pair": ("makefile", None, b"X := value\\\\# after a backslash pair\n"),
    "Go template whitespace control": ("gotemplate", None, b"{{- /* trim */ -}}\n"),
    "Jinja whitespace control": ("jinja", None, b"{#- trim -#}\n"),
    "XML conditional": ("xml", None, b"<!--[if IE]-->\n"),
    ("lint:ignore", "puppet"): ("puppet", None, b"# lint:ignore:140chars\n"),
    "#region": ("powershell", None, b"#region Helpers\n"),
    "PowerShell signature": (
        "powershell",
        None,
        b"# SIG # Begin signature block\n# ZGF0YQ==\n# SIG # End signature block\n",
    ),
    "#Requires": ("powershell", None, b"#Requires -Version 7.0\n"),
    "groovylint": ("groovy", None, b"// groovylint-disable-next-line LineLength\n"),
    "#restore-diagnostics": ("bicep", None, b"#restore-diagnostics no-unused-vars\n"),
    "#disable-diagnostics": ("bicep", None, b"#disable-diagnostics no-unused-vars\n"),
    "#disable-next-line": ("bicep", None, b"#disable-next-line no-unused-vars\n"),
    ("nix-shell", "nix"): ("nix", None, b"let x = 1;\n#! nix-shell -i bash -p git\n"),
    **{
        ("nix-shell", language): (
            language,
            None,
            f"\n#! nix-shell -i {program} -p git\n".encode(),
        )
        for language, program in NIX_SHELL_INTERPRETERS.items()
    },
    "tfsec:ignore": ("hcl", None, b"# tfsec:ignore:example\n"),
    "terrascan:skip": ("hcl", None, b"# terrascan:skip=example\n"),
    "tflint-ignore": ("hcl", None, b"# tflint-ignore: terraform_unused_declarations\n"),
    "regal": ("rego", None, b"# regal ignore:prefer-some-in-iteration\n"),
    "Rego metadata": ("rego", None, b"# METADATA\npackage example\n"),
    "buf:lint:ignore": ("protobuf", None, b"// buf:lint:ignore PACKAGE_VERSION_SUFFIX\n"),
    "buildifier:": ("starlark", None, b"# buildifier: disable=unused-variable\n"),
    "keep": ("starlark", None, b"# keep\n"),
    "gazelle:": ("starlark", None, b"# gazelle:prefix example.test/app\n"),
    "KEEPDUPS": ("gn", None, b"# KEEPDUPS\n"),
    "NOSORT": ("gn", None, b"# NOSORT\n"),
    "cmake-format:": ("cmake", None, b"# cmake-format: off\n"),
    "check=": ("dockerfile", None, b"# check=error=true\n"),
    "escape=": ("dockerfile", None, b"# escape=`\n"),
    "model counting": ("dimacs", None, b"c p show 1 0\n"),
    "independent support": ("dimacs", None, b"c ind 1 0\n"),
    "VUnit": ("vhdl", None, b"-- vunit: run_all_in_same_sim\n"),
    "PSL": ("vhdl", None, b"-- psl assert always ready;\n"),
    "ProB pragma": ("bmethod", None, b"/*@symbolic */\n"),
    "Abella clause": ("abella", None, b"%:step:\n"),
    "synthesis": ("systemverilog", None, b"// synthesis translate_off\n"),
    "Libadalang test": ("ada", None, b"--% node.kind_name\n"),
    "SPARK": ("ada", None, b"--# global in A;\n"),
    "TPTP command": ("tptp", None, b"%$ set options\n"),
    "Metamath command": ("metamath", None, b"$( $t htmldef \"x\" as \"x\"; $)\n"),
    "PVS proof": ("pvs", None, b"%|- example: PROOF (grind) QED\n"),
    "SMT-LIB test": ("smtlib", None, b"; EXPECT: sat\n"),
    "TLA+ annotation": ("tla", None, b"\\* @type: Int;\n"),
    "PlusCal": ("tla", None, b"(* --algorithm Example begin skip; end algorithm; *)\n"),
    "TLA+ translation": ("tla", None, b"\\* BEGIN TRANSLATION\n"),
    "#line": ("sml", None, b"(*#line 20.1 \"file.sml\"*)\n"),
    "Isabelle document": ("isabelle", None, b"(*<*)\n"),
    "Rocq printing": ("rocq", None, b"(** printing nat #Number# *)\n"),
    "Rocq visibility": ("rocq", None, b"(* begin hide *)\n"),
    "proof test": ("lean", None, b"-- RUN: lean %s\n"),
    "#guard_msgs": ("lean", None, b"/-- info: 2 -/\n#guard_msgs in\n#eval 2\n"),
    "zizmor:": ("yaml", None, b"# zizmor: ignore[artipacked]\n"),
    "{-@": ("haskell", None, b"{-@ measure size @-}\n"),
    "JML": ("java", None, b"/*@ ensures true; @*/\n"),
    "ACSL": ("c", None, b"//@ requires n > 0;\n"),
    "shebang": ("shell", None, b"#!/bin/sh\n"),
    "encoding": ("python", None, b"# -*- coding: utf-8 -*-\n"),
    "cgo export": ("go", None, b'package p\nimport "C"\n//export F\nfunc F() {}\n'),
    "cgo attachment": ("go", None, b'package p\n// int f(void);\nimport "C"\n'),
    "go:": ("go", None, b"//go:build linux\n"),
    "+build": ("go", None, b"// +build linux\n"),
    "triple-slash-reference": (
        "typescript",
        None,
        b'/// <reference path="types.d.ts" />\n',
    ),
    "sourceMappingURL": ("javascript", None, b"//# sourceMappingURL=bundle.js.map\n"),
    "sourceURL": ("javascript", None, b"//# sourceURL=bundle.js\n"),
    "#__PURE__": ("javascript", None, b"const value = /*#__PURE__*/ factory();\n"),
    "@__PURE__": ("javascript", None, b"const value = /*@__PURE__*/ factory();\n"),
    "#__NO_SIDE_EFFECTS__": (
        "javascript",
        None,
        b"/*#__NO_SIDE_EFFECTS__*/\nexport function f() {}\n",
    ),
    "webpack": (
        "javascript",
        None,
        b'const m = import(/* webpackChunkName: "x" */ "./m");\n',
    ),
    "vite-ignore": ("javascript", None, b"const m = import(/* @vite-ignore */ url);\n"),
    "lint-and-formatter": (
        "javascript",
        None,
        b"// eslint-disable-next-line no-eval\n",
    ),
    "gitleaks:allow": ("go", None, b"const value = 7 //gitleaks:allow\n"),
    "biome-ignore": (
        "typescript",
        None,
        b"// biome-ignore lint/suspicious/noExplicitAny: external data\n",
    ),
    "biome-ignore-all": (
        "javascript",
        None,
        b"// biome-ignore-all lint: fixture\n",
    ),
    "biome-ignore-start": (
        "css",
        None,
        b"/* biome-ignore-start lint: fixture */\n",
    ),
    "biome-ignore-end": (
        "jsonc",
        None,
        b"// biome-ignore-end lint: fixture\n",
    ),
    "type-checker": ("python", None, b"value = 1  # type: ignore\n"),
    "optimizer-hint": ("sql", "oracle", b"select /*+ index(t) */ 1 from dual;\n"),
    "version-comment": ("sql", "mysql", b"/*!40101 SET NAMES utf8 */\n"),
    "syntax=": ("shell", None, b"# syntax=docker/dockerfile:1\n"),
    "MISE": ("shell", None, b'#MISE description="Audit the signing posture"\n'),
    "USAGE": ("shell", None, b'#USAGE flag "--fix" help="Repair what the audit finds"\n'),
    "hadolint": ("shell", None, b"# hadolint ignore=DL3018\n"),
    ":schema": ("toml", None, b"#:schema https://example.test/pyproject.json\n"),
    "taplo:": ("toml", None, b"# taplo: array_auto_expand = false\n"),
    "---@diagnostic": (
        "lua",
        None,
        b"---@diagnostic disable-next-line: undefined-global\n",
    ),
    "luacheck:": ("lua", None, b"-- luacheck: ignore 212\n"),
    "selene:": ("lua", None, b"-- selene: allow(unused_variable)\n"),
    "stylua:": ("lua", None, b"-- stylua: ignore\n"),
    "luacov:": ("lua", None, b"-- luacov: disable\n"),
    "yaml-language-server:": (
        "yaml",
        None,
        b"# yaml-language-server: $schema=https://example.test/schema.json\n",
    ),
    "yamllint": ("yaml", None, b"# yamllint disable-line rule:line-length\n"),
    "renovate:": ("yaml", None, b"# renovate: datasource=docker depName=alpine\n"),
    "github-action-ref": (
        "yaml",
        None,
        b"  - uses: owner/repo@3d3c42e5aac5ba805825da76410c181273ba90b1 # v2\n",
    ),
    "checkov:skip": ("yaml", None, b"# checkov:skip=CKV_AWS_20:public by design\n"),
    "trivy:ignore": ("yaml", None, b"# trivy:ignore:AVD-AWS-0089\n"),
    "nosec": ("yaml", None, b"# nosec\n"),
    "kics-scan": ("yaml", None, b"# kics-scan ignore-line\n"),
    "@schema": ("yaml", None, b"# @schema type: string\n"),
    "phpcs:": ("php", None, b"<?php\n// phpcs:ignore Squiz.Commenting.FunctionComment\n"),
    "@phpstan-ignore": ("php", None, b"<?php\n// @phpstan-ignore-next-line\n"),
    "@psalm-suppress": (
        "php",
        None,
        b"<?php\n/** @psalm-suppress InvalidReturnType */\n",
    ),
    "@codeCoverageIgnore": ("php", None, b"<?php\n// @codeCoverageIgnoreStart\n"),
    "frozen_string_literal:": ("ruby", None, b"# frozen_string_literal: true\n"),
    "warn_indent:": ("ruby", None, b"# warn_indent: true\n"),
    "shareable_constant_value:": (
        "ruby",
        None,
        b"# shareable_constant_value: literal\n",
    ),
    "rubocop:": ("ruby", None, b"# rubocop:disable Style/Documentation\n"),
    "standard:": ("ruby", None, b"# standard:disable Style/StringLiterals\n"),
    "typed:": ("ruby", None, b"# typed: strict\n"),
    "zig fmt:": ("zig", None, b"// zig fmt: off\n"),
    "styler:": ("r", None, b"# styler: off\n"),
    "nocov": ("r", None, b"# nocov start\n"),
    "@dart": ("dart", None, b"// @dart = 2.12\n"),
    "dart format": ("dart", None, b"// dart format off\n"),
    "ignore:": ("dart", None, b"// ignore: unused_local_variable\n"),
    "ignore_for_file:": ("dart", None, b"// ignore_for_file: unused_import\n"),
    "{-#": ("haskell", None, b"{-# LANGUAGE LambdaCase #-}\n"),
    "Dune OCaml script": ("dune", None, b"(* -*- tuareg -*- *)\n"),
    "GHC line marker": ("haskell", None, b'{-\n#line 42 "Source.hs"\n-}\n'),
    "cabal:": ("haskell", None, b"{- cabal: build-depends: base -}\n"),
    "project:": ("haskell", None, b"{- project: packages: . -}\n"),
    "stack": ("haskell", None, b"-- stack script --snapshot lts-22.0\n"),
    "swift-tools-version:": ("swift", None, b"// swift-tools-version:5.9\n"),
    "swiftlint:": ("swift", None, b"// swiftlint:disable force_cast\n"),
    "swiftformat:": ("swift", None, b"// swiftformat:disable redundantSelf\n"),
    "swift-format-ignore": ("swift", None, b"// swift-format-ignore\n"),
    "<auto-generated": ("csharp", None, b"// <auto-generated/>\n"),
    "ReSharper": ("csharp", None, b"// ReSharper disable once UnusedMember.Local\n"),
    "csharpier-ignore": ("csharp", None, b"// csharpier-ignore\n"),
    "//> using": ("scala", None, b'//> using scala "3.3.0"\n'),
    "formatter:": ("java", None, b"// @formatter:off\n"),
    "nosonar": ("java", None, b'String s = "x"; // NOSONAR\n'),
    "pylint:": ("python", None, b"value = 1  # pylint: disable=invalid-name\n"),
    "pragma:": ("python", None, b"def f():  # pragma: no cover\n    pass\n"),
    "$non-nls": ("java", None, b'String s = "x"; //$NON-NLS-1$\n'),
    "checkstyle:": ("java", None, b"// CHECKSTYLE:OFF\n"),
    "no critic": ("perl", None, b"my $x = 1;  ## no critic\n"),
    "use critic": ("perl", None, b"my $x = 1;  ## use critic\n"),
    "cppcheck-suppress": ("c", None, b"// cppcheck-suppress nullPointer\n"),
    ("lint:ignore", "go"): ("go", None, b"//lint:ignore SA1000 the pattern is checked\n"),
    "format:": ("scala", None, b"// format: off\n"),
}

BANNER = (
    "<!-- Generated by tools/gen_docs.py; edit that generator, not this page. -->"
)
REGENERATE = "python3 tools/gen_docs.py"


class Cli:
    def __init__(self, binary: pathlib.Path, home: pathlib.Path) -> None:
        self.binary = binary
        self.environment = dict(os.environ)
        self.environment.update(
            {
                "NO_COLOR": "1",
                "TERM": "dumb",
                "HOME": str(home),
                "XDG_CONFIG_HOME": str(home / "config"),
            }
        )

    def run(
        self,
        arguments: list[str],
        *,
        source: bytes | None = None,
        cwd: pathlib.Path | None = None,
        expected: tuple[int, ...] = (0,),
    ) -> subprocess.CompletedProcess[bytes]:
        completed = subprocess.run(
            [str(self.binary), *arguments],
            input=source,
            cwd=None if cwd is None else str(cwd),
            capture_output=True,
            env=self.environment,
            check=False,
        )
        if completed.returncode not in expected:
            raise SystemExit(
                f"`ocomment {' '.join(arguments)}` exited {completed.returncode},"
                f" expected one of {expected}\n"
                + completed.stderr.decode("utf-8", "replace")
            )
        return completed

    def text(
        self,
        arguments: list[str],
        *,
        source: bytes | None = None,
        cwd: pathlib.Path | None = None,
        expected: tuple[int, ...] = (0,),
    ) -> str:
        output = self.run(arguments, source=source, cwd=cwd, expected=expected)
        return output.stdout.decode("utf-8")


def fence(language: str, body: str) -> str:
    return f"```{language}\n{body.rstrip(chr(10))}\n```"


def anchor(heading: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", heading.lower()).strip("-")


def cell(text: str) -> str:
    return text.replace("|", "\\|").replace("\n", "\\n")


def count(number: int, singular: str, plural: str | None = None) -> str:
    return f"{number} {singular if number == 1 else (plural or singular + 's')}"


def commands_in(help_text: str) -> list[str]:
    names: list[str] = []
    lines = help_text.splitlines()
    if "Commands:" not in lines:
        return names
    for line in lines[lines.index("Commands:") + 1 :]:
        if not line.strip():
            break
        match = re.match(r"^ {2}([a-z][a-z0-9-]*)(?:\s|$)", line)
        if match is not None and match.group(1) != "help":
            names.append(match.group(1))
    return names


def command_paths(cli: Cli, path: tuple[str, ...] = ()) -> list[tuple[str, ...]]:
    found = [path]
    for name in commands_in(cli.text([*path, "--help"])):
        found.extend(command_paths(cli, (*path, name)))
    return found


COMMANDS_INTRO = """\
# Commands

Each block below is the exact `--help` text of the binary this page was
generated from, so a flag documented here is a flag the tool has, and a flag
that is missing here does not exist.

`ocomment` with no command is `ocomment check`, and a command with no path is
the current directory. Findings, patches, listings, and every machine format go
to standard output; the run summary and every note go to standard error, so
`ocomment diff src > fix.patch` keeps the patch clean.

`check` exits with status `1` for removals, rewrites, or Rust summaries that need a decision.
When `diff` prints a patch, it exits with status `1`.
`fix` exits with status `1` for a Rust summary warning, a removal left by `--tidy`, or a change to the index.
With `--deny-skipped`, a matching skip also sets the exit status to `1`.
Each command exits with status `2` for invalid source, configuration, plugin, or I/O errors.
Other successful runs return `0`.

At the end of an interactive session, `fix -i` reports pending Rust summaries with line numbers that reflect the edits you accepted.
Aborting with `x` leaves files unchanged and returns `0`.

The `Policy` and `Output` option groups are global. Every command that can act
on them accepts them, which is why the same two groups appear under most of the
blocks below. `ocomment man` renders the same material as a manual page."""


def commands_page(cli: Cli) -> str:
    paths = command_paths(cli)
    titles = [" ".join(("ocomment", *path)) for path in paths]
    lines = [BANNER, "", COMMANDS_INTRO, "", "## Contents", ""]
    lines.extend(f"- [`{title}`](#{anchor(title)})" for title in titles)
    for path, title in zip(paths, titles):
        help_text = cli.text([*path, "--help"])
        lines.extend(
            ["", f"## `{title}`", "", fence("console", f"$ {title} --help\n{help_text}")]
        )
    return "\n".join(lines) + "\n"


LANGUAGES_INTRO = """\
# Languages and dialects

`spec/languages.toml` lists the built-in languages, file extensions, reserved names, and dialects.
Run `ocomment languages` to inspect the embedded table or `ocomment languages --format json` to process it in a script.
The pre-commit hooks send every text file to the detector, including scripts without an extension.

A dialect selects lexical rules within a language.
For example, the `mysql` dialect of SQL treats `/*!40101 ... */` as executable syntax.

Use `--language` to override detection and `--dialect` to choose a dialect.
Set `dialect` under `[languages.<name>]` in `.ocomment.toml` for a project default.

When reading standard input, pass a name such as `--stdin-filename Proof.lean` to apply file detection and path overrides.
Use the option with `strip` or with `-` in `check`, `scan`, or `diff`.
OComment reads the bytes from standard input and keeps `<stdin>` in reports.
See [checking proofs and build files](#checking-proofs-and-build-files) for examples and ambiguous extensions.

OComment reports the available dialects when a selection is invalid.

```console
$ ocomment strip --language rust --dialect mysql
ocomment: invalid effective language/dialect selection: unsupported dialect `mysql` for rust; supported: standard
```
"""


NAMED_INTRO = """\
OComment checks the file extension, then the file name, then the shebang.
File names match regardless of case.
For an interpreter path, OComment reads the executable name.
For `/usr/bin/env`, OComment processes options, assignments, `--`, and `-S` or `--split-string` to find the executable.
A name in a parent directory, an option value, or a script argument does not select an interpreter.
For [`nix-shell`](https://nix.dev/manual/nix/2.36/command-ref/nix-shell), OComment reads a single `-i` interpreter from the `#! nix-shell` lines.
For example, `#! nix-shell -i bash -p git` selects Bash and keeps the package declaration.
OComment recognizes shell, Python, Ruby, Perl, R, fish, Nushell and PowerShell programs in the table below.
If the interpreter is missing, ambiguous or unsupported, pass `--language` explicitly."""


GO_DOCUMENTATION = """\
## Go documentation

OComment follows [Go documentation conventions](https://go.dev/doc/comment) for packages, functions, methods, types, constants, and variables.
A group of comments immediately before a declaration counts as documentation, even for an unexported name.
A blank line or intervening code breaks the connection.
Within a declaration group, a comment can document one specification.

OComment uses tokens and nesting without running a Go parser.
A line comment becomes `doc-line` and a block comment becomes `doc-block`.
License notices and tool directives keep their own classifications.
OComment protects a [cgo preamble](https://pkg.go.dev/cmd/cgo) as `load-bearing` because `import "C"` uses the preceding comment as C source.
For grouped imports, a comment on the `"C"` specification takes precedence over the group header.
The header can serve as a preamble only when `"C"` is the sole import in the group.
The [cgo export directive](https://pkg.go.dev/cmd/cgo#hdr-C_references_to_Go) starts with `//export` followed by a space.
OComment protects the directive and any comments between the directive and its function.
Removing an intervening comment can leave a blank line that breaks the export.
The rule uses the declaration position without checking the import path or the function name.
The policy still applies to prose before the directive.
The `cgo attachment` label covers import preambles and comments that keep an export attached.
The `conservative` policy now keeps attached Go comments.
Set [`max_doc_lines`](configuration.md#limiting-documentation) to limit their length.

### Go comment rules after an upgrade

Review `keep_kind` and `remove_kind` before running `fix`, even if you leave `max_doc_lines` unset.
Ordinary `//` comments on declarations change from `line` to `doc-line`.
Ordinary `/* … */` comments on declarations change from `block` to `doc-block`.

Under `standard`, a project that kept every `line` comment can now lose documentation during `fix`.
The example keeps both kinds of line comments in a Go project.

```toml
version = 1

[policy]
mode = "standard"
keep_kind = ["line", "doc-line"]
```

For block comments, pair `block` with `doc-block`.
An explicit exemption takes precedence over `max_doc_lines`.
Use `keep_regex` to protect only specific comments.

Even under `none`, `remove_kind = ["doc-line"]` can now remove a comment attached to a declaration.
Run `ocomment diff` to check the proposed edits before applying them.
"""


PROOF_AND_BUILD_GUIDE = """\
## Checking proofs and build files

Preview proposed changes with `ocomment diff`.
Run `ocomment check --explain` to see which rules keep a comment.
Both commands exit with status 1 when they find comments to remove.
The examples use the default `conservative` policy.
Pass `--policy conservative` to override a different project or user setting.

```sh
ocomment diff Proof.lean Proof.v Proof.lagda.md
ocomment check --explain .github/workflows/ci.yml .gitlab-ci.yml
ocomment check Jenkinsfile Dockerfile Makefile BUILD.bazel main.tf
ocomment strip --stdin-filename Proof.lhs < Proof.lhs
```

Pass hidden paths explicitly or set `hidden = true` under `[files]` in `.ocomment.toml` for directory searches.
Check the [exclusions](configuration.md) before scanning a whole repository.

### Choosing a scanner

An explicit `--language` takes precedence over project profiles.
A project profile takes precedence over automatic detection.
Selecting Haskell, Agda, Idris, or Cryptol preserves the literate dialect implied by a matching filename unless you specify a dialect.
Use `--dialect standard` to read ordinary source in a file with a literate extension.

| Input | Automatic selection | Explicit selection |
| --- | --- | --- |
| `.v` | Rocq unless the opening syntax indicates Verilog | `--language rocq` or `--language verilog` |
| `.mm` | Metamath for a database opener such as `$c`, otherwise Objective-C++ | `--language metamath` or `--language cpp --dialect objective-cpp` |
| `.cnf` | DIMACS for a `p cnf` or `p wcnf` header with numeric counts after any leading comments | `--language dimacs` for a fragment |
| `.lagda.md`, `.idr.md`, `.cry.md` | Literate Agda, Idris, or Cryptol, even when an editor reports Markdown | `--language markdown` for a regular Markdown document |

The reserved names `BUILD`, `WORKSPACE`, `BUCK`, `TARGETS`, and `ROOT` require uppercase letters.
For a script named `build`, OComment reads the shebang.

When a suffix has no language of its own, OComment recognizes names such as `Dockerfile.test`, `Makefile.ci`, and `Jenkinsfile.release`.
A known suffix takes precedence, so `Jenkinsfile.yaml` selects YAML.
A Docker ignore file such as `Dockerfile.test.dockerignore` does not select the Dockerfile scanner.

### Proofs, specifications, and solver inputs

OComment identifies comment boundaries without invoking a compiler or prover.
Run the project's verifier on the edited source before accepting a change.

The [Lean](https://lean-lang.org/doc/reference/latest/Source-Files-and-Modules/) scanner recognizes nested `/- … -/` comments, escaped identifiers, raw strings, and documentation.
A documentation comment supplying the expected output of `#guard_msgs` stays in place under `--policy all`.
The [Lean lexer](https://github.com/leanprover/lean4/blob/v4.35.0/src/Lean/Parser/Basic.lean#L515-L539) ends a line comment at a line feed.
OComment replaces tabs, form feeds, and isolated carriage returns in removed Lean blocks with spaces and preserves CRLF pairs.
The [Rocq](https://rocq-prover.org/doc/V9.3.0/refman/language/core/basic.html) scanner handles nested comments and quoted delimiters.
OComment keeps visibility and printing commands for [rocq doc](https://rocq-prover.org/doc/V9.3.0/refman/using/tools/coqdoc.html) under every policy.
The formatter leaves Rocq documentation blocks intact so that command examples and verbatim text keep their layout.
Isabelle cartouches keep their contents.

OComment edits the code in literate sources and preserves the surrounding prose and delimiters.
[Literate Agda](https://agda.readthedocs.io/en/latest/tools/literate-programming.html) supports TeX, Markdown, Org, reStructuredText, Typst, and Forester.
The [Agda reader](https://github.com/agda/agda/blob/v2.9.0/src/full/Agda/Utils/IO/UTF8.hs#L20-L36) treats form feeds, carriage returns, U+0085, U+2028, and U+2029 as line breaks.
The [Agda parser](https://github.com/agda/agda/blob/v2.9.0/src/full/Agda/Syntax/Parser/Literate.hs#L191-L294) accepts vertical tabs around Markdown and Typst fences, Org markers and reStructuredText literal block markers.
A line containing only Unicode whitespace leaves a pending reStructuredText literal block open.
By default, OComment leaves a literate Agda file unchanged if a fence has no closing marker.
The [Idris package lexer](https://github.com/idris-lang/Idris2/blob/v0.8.0/src/Parser/Lexer/Package.idr#L99-L119) allows consecutive dashes in names such as `base--extra`.
OComment selects `idris-package` for `.ipkg` files and preserves package and dependency names.
In Idris source, `<--` is an operator and `%cg` passes its arguments to a code generator.
The [Idris lexer](https://github.com/idris-lang/Idris2/blob/v0.8.0/src/Parser/Lexer/Common.idr#L10-L14) reads past a bare carriage return inside a line comment.
Literate Idris processes line breaks before tokenization.
[Literate Idris](https://idris2.readthedocs.io/en/latest/reference/literate.html) supports visible and hidden Bird tracks, Markdown, Djot, Org, Typst, and TeX.
Literate Cryptol supports Markdown, reStructuredText, and TeX.

In TLA+, OComment protects [PlusCal](https://lamport.azurewebsites.net/tla/p-manual.pdf) algorithms, translation markers, and type annotations.
SMT-LIB quoted symbols preserve semicolons.
In DIMACS, model counting instructions survive removal of ordinary comments.

The C and C++ scanners recognize ACSL annotations.
The Java scanner protects JML annotations and the Haskell scanner protects Liquid Haskell annotations.
Rust verification tools use the Rust scanner.

### Pipelines, manifests, and templates

[GitHub Actions](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax) and [GitLab CI/CD](https://docs.gitlab.com/ci/yaml/) workflows use the YAML scanner.
A block scalar can contain a script whose hashes are part of the YAML value.
OComment leaves the script intact.
Scan a standalone script in its own language.

The [Dockerfile](https://docs.docker.com/reference/dockerfile/) scanner recognizes parser directives in the header and preserves hashes in instruction arguments and heredoc bodies.
Earthfile has its own rules for inline comments and quoted arguments.
Make and Just recipes contain command text.
The [CMake](https://cmake.org/cmake/help/latest/manual/cmake-language.7.html) scanner preserves bracket arguments.
Starlark handles Bazel build definitions, while the [Bazel configuration](https://bazel.build/run/bazelrc) scanner joins continued lines before recognizing comments.

[Xcode build configuration files](https://developer.apple.com/documentation/xcode/adding-a-build-configuration-file-to-your-project/) use `//` for line comments.
In a [setting value](https://github.com/swiftlang/swift-build/blob/f73113b154a7a06bbbaf1d3166562befd34914ec/Sources/SWBMacro/MacroConfigFileParser.swift#L380-L441), `//` starts a comment even inside quotes.
OComment preserves those slashes inside an include path or a setting condition.
It follows continued values across line breaks and stops on an unclosed include path or condition.

Xcode schemes and workspace files use XML.
OComment detects XML property lists, entitlements, and privacy manifests and skips binary and OpenStep property lists.
Xcode test plans use the JSON scanner.

Jenkins pipelines and Groovy build scripts use the Groovy scanner.
Gradle files ending in `.gradle.kts` use Kotlin.
Terraform and OpenTofu use the HCL scanner for [string templates and heredocs](https://developer.hashicorp.com/terraform/language/expressions/strings).

In [Git configuration](https://git-scm.com/docs/git-config) and `.gitmodules`, both `#` and `;` can start comments outside double quotes.
The [Dune](https://dune.readthedocs.io/en/stable/reference/lexical-conventions.html) scanner reads semicolon comments and preserves hashes and pipes inside atoms.
All three layouts keep adjacent block strings separate when a comment line divides them.
Files that start with the [OCaml script marker](https://github.com/ocaml/dune/blob/3.24.2/src/dune_lang/dune_file_script.mll) use OCaml comment syntax.
OComment keeps the marker even under `--policy all`.
The [opam](https://opam.ocaml.org/doc/Manual.html) scanner handles ordinary and triple-quoted strings, line comments, and nested block comments.
It preserves URL fragments and Markdown headings inside quoted fields.
Jinja and Go templates keep comments that control whitespace.

PowerShell accepts [typographic quotation marks](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_quoting_rules) in strings and here-strings.
OComment preserves hashes inside braced variable names and protects verbatim input after the [stop-parsing token](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_parsing#the-stop-parsing-token) `--%`.
In command arguments, a hash can belong to the text before it.
OComment leaves ambiguous suffixes such as `item[0]#part` intact.
Separate a trailing comment from the argument with a space.
The default policy keeps [PowerShell help](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_comment_based_help) and `#Requires` directives.
OComment recognizes a trailing [signature block](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_signing) and preserves the script by default.
OComment does not validate signatures.

### Layout and migration

All layouts preserve significant indentation and line boundaries in layout-sensitive proof sources.
In [fish](https://github.com/fish-shell/fish-shell/blob/4.0.2/src/tokenizer.rs#L300-L339), a backslash at an argument boundary can continue a command across comment lines.
OComment keeps the comments because a blank line would end the command.
Makefile removals avoid padding that would change a variable value.
[GNU Make](https://github.com/mirror/make/blob/4.4.1/src/read.c#L2237-L2250) counts each pair of backslashes immediately before a comment marker as one backslash.
OComment keeps the comment because removing the marker would change the value.
XML and template comments can span lines.
Removing their complete spans can change line numbers even with `lines` or `columns`.

Dockerfile and Makefile now use dedicated scanners in place of the shell scanner.
If you set `enabled = false` under `[languages.shell]`, OComment still skips files named `Dockerfile`, `Containerfile`, `Makefile`, or `GNUmakefile` regardless of case.
To scan either pair, set `enabled = true` under `[languages.dockerfile]` or `[languages.makefile]`.
The shell exclusion covers only the four names that used the shell scanner.
To skip all inputs for either scanner, including `Dockerfile.dev` or `rules.mk`, set `enabled = false` for the corresponding language.
Move any shell policy settings you want to keep for build files to the corresponding language section.

Reports for `dune`, `dune-project` and `dune-workspace` now identify the built-in `dune` scanner instead of a profile.
The `gitconfig` and `opam` scanners replace the bundled `hash-anywhere` profile for `.gitmodules` and `.opam` files.
Update report filters and exhaustive matches on the public Rust enums `Language` and `Dialect`.
Use `Language::dialects()` to list the accepted dialects for a language.
See [protected comments](why-kept.md) for the effects of policy and explicit overrides.
"""


def languages_page() -> str:
    with LANGUAGES.open("rb") as stream:
        table = tomllib.load(stream)
    entries = table["languages"]
    extensions = sorted({item for entry in entries for item in entry["extensions"]})
    dialects = sorted({item for entry in entries for item in entry["dialects"]})
    lines = [
        BANNER,
        "",
        LANGUAGES_INTRO,
        (
            f"OComment has {count(len(entries), 'built-in language')} covering "
            f"{count(len(extensions), 'file extension')} and"
            f" {count(len(dialects), 'named dialect')}."
        ),
        "",
        "| Language | Extensions | Dialects |",
        "| --- | --- | --- |",
    ]
    for entry in entries:
        dialect_of = entry.get("extension_dialects", {})
        suffixes = ", ".join(
            f"`.{item}` (`{dialect_of[item]}`)" if item in dialect_of else f"`.{item}`"
            for item in entry["extensions"]
        )
        forms = ", ".join(f"`{item}`" for item in entry["dialects"])
        lines.append(f"| `{cell(entry['name'])}` | {cell(suffixes)} | {cell(forms)} |")
    lines.extend(["", "## Detected without an extension", ""])
    lines.extend(NAMED_INTRO.splitlines())
    lines.extend(["", "| Language | File names | Shebangs |", "| --- | --- | --- |"])
    for entry in entries:
        names = ", ".join(f"`{item}`" for item in entry.get("reserved_names", ()))
        shebangs = ", ".join(f"`{item}`" for item in entry.get("shebangs", ()))
        if not names and not shebangs:
            continue
        lines.append(
            f"| `{cell(entry['name'])}` | {cell(names) or '—'} | {cell(shebangs) or '—'} |"
        )
    lines.extend(
        [
            "",
            GO_DOCUMENTATION,
            PROOF_AND_BUILD_GUIDE,
            "## Anything else",
            "",
            "HTML is scanned recursively: the contents of a `<script>` element are",
            "scanned as JavaScript and the contents of a `<style>` element as CSS,",
            "each with the comment forms of that language rather than of HTML.",
            "",
            "PHP is scanned in the code half of the file only. What sits between",
            "`<?php` (or `<?=`) and `?>` is scanned for PHP comments; the inline",
            "HTML around those tags is content, so an HTML `<!-- ... -->` comment",
            "in a PHP file is not reported and is never removed. Which mode a byte",
            "sits in is decided by everything above it, so only a line break in",
            "inline HTML is a point an editor may rescan a PHP file from: a file",
            "that is all PHP is rescanned from the top.",
            "",
            "Ruby is scanned with a lexer that keeps four states, because four",
            "of Ruby's tokens are spelled with a byte that is also an operator",
            "and only where the token stands decides which: `/` is a regular",
            "expression or a division, `%` a literal or a modulo, `?` a",
            "one-character string or a ternary, and `<<` a here document or an",
            "append. The fourth state is the one `alias` and `undef` leave Ruby",
            "in, where `%s` opens a symbol literal however it is spaced while",
            "`%w`, `%q` and `/` after the same keyword stay operators.",
            "Ruby's own parser answers those from a lexer state that a",
            "symbol table feeds -- it knows whether `a` is a local variable or a",
            "method -- and a scanner has no symbol table, so a bare word is",
            "always read as a method that may take a command argument. `a /b/ c`",
            "is therefore a pattern here where Ruby, knowing `a` to be a",
            "variable, reads two divisions. The reading that differs is the one",
            "that keeps more bytes inside a literal, so a comment is never",
            "invented out of a division; it is a comment left unfound, not a",
            "byte removed.",
            "",
            "Three smaller readings go the same way. A `/` inside a character",
            "class stays inside the pattern, where Ruby's own lexer ends the",
            "literal at it, so `/[/]/` is one regular expression. `$#`, which",
            "Ruby refuses outright as a global variable name, is read as a `$`",
            "and then the comment that `#` opens everywhere else. And a here",
            "document terminator may be spelled with digits, because Ruby",
            "builds an unquoted one out of name bytes and a digit is one of",
            "those from the first byte on: `puts <<2` opens a here document",
            "that runs to a line reading `2`, and every line between the two",
            "is body rather than code. Where the same `<<` follows an operand",
            "-- `a[0] <<2`, `p 1 <<2` -- it is the shift operator it looks",
            "like, and the rest of that line is code.",
            "",
            "Zig is the one built-in language with no block comment. `/*` is the",
            "division operator followed by multiplication, so a `/* ... */`",
            "written in a Zig file is code: it is not reported and it is never",
            "removed. `///` and `//!` are documentation comments and a fourth",
            "slash takes the marker back, so `////` is an ordinary one. A",
            "multiline string literal is read one line at a time: a `\\\\`",
            "wherever a token may begin runs to the end of that line as string",
            "content, and the line under it starts in code again. `zig fmt: off`",
            "and `zig fmt: on` are kept, and they are matched as the whole",
            "phrase the formatter compares rather than as a prefix of it.",
            "",
            "R has one comment token and `#` opens it, so what the scanner has",
            "to know is the four literals that carry a `#` as content. Two are",
            "quoted strings and both may run over a line break; the third is a",
            "backquoted name, which is lexed the same way; and the fourth is",
            "the `%...%` operator, whose name is every byte up to the next `%`",
            "on the same line -- `x %a # b% y` is one operator, and a `%` with",
            "no second `%` before the line break is an error rather than a",
            "comment opener. A raw string is `r` or `R`, a quote, any run of",
            "dashes and one of `(`, `[` or `{`, and it closes only on the",
            "matching bracket with the same run of dashes and the same quote.",
            "The `r` opens one only where it begins a token, so the quote in",
            "`xr\"(a)\"` opens an ordinary string instead. `#'` is roxygen2's",
            "documentation marker and is a `doc-line`; R's own parser calls",
            "every one of these a comment and draws no distinction.",
            "",
            "Dart is the one built-in C-family language whose block comment",
            "nests, so `/* /* */ */` is one comment and commenting out a region",
            "that already holds one works. Its documentation markers are `///`",
            "and `/**`, decided at the single byte behind the opener: a fourth",
            "slash leaves `////` documentation, where Lua's `----` and Zig's",
            "`////` take the marker back, and `//!` and `/*!` document nothing.",
            "A string is written six ways -- either quote, single-line or",
            "triple-quoted, raw or not -- and only the `r` of a raw one takes",
            "away the `\\` escape and `${ ... }` interpolation. That",
            "interpolation is code, so a comment written inside one is a",
            "comment, and a `//` there ends at the line break while the string",
            "around it carries on below. `#` opens a symbol literal and is a",
            "comment only as the `#!` script tag at the very first byte of a",
            "file. `// @dart = 2.12` is kept because the language version it",
            "names changes what the rest of the file means, and",
            "`// dart format off` and `// dart format on` are matched as the",
            "whole phrase `dart_style` compares rather than as a prefix.",
            "",
            "Swift's block comment nests as Dart's does, `///` and `/**`",
            "document -- `////` still does and the empty `/**/` does not, since",
            "its second `*` is the first byte of its own terminator -- and `//!`",
            "and `/*!` document nothing. A string is written four ways: single",
            "line or `\"\"\"`, each of them raw or not, where raw is a run of `#`",
            "in front of the quote. Those hashes do not take the escape and the",
            "interpolation away, they *rename* them: with one hash the escape",
            "is `\\#` and `\\#(` opens the interpolation, the closing delimiter",
            "needs the same run behind the quote, and a bare `\\(` is content.",
            "The interpolation is code, so a comment written inside one is a",
            "comment.",
            "",
            "The regular expression literal is the one thing in Swift that can",
            "carry a `//` with no quote in front of it, and only JavaScript's",
            "scanner faces the construct at all besides this one. `#/ ... /#`",
            "is the extended form, which may hold an unescaped `/` and, when",
            "its opener ends the line, may span lines. The bare `/ ... /` ends at",
            "the first unescaped `/`, never crosses a line, and may not begin",
            "with a space or a tab (The Swift Programming Language, Lexical",
            "Structure) -- and its last two bytes may still spell `//`, because",
            "`/a\\//` is a literal whose content is `a\\/`. One rule cannot be",
            "had from the bytes alone: whether a `/` in an ambiguous position",
            "is a literal at all is settled in Swift by the *parser*, and this",
            "is a lexer. It reads a `/` as a literal exactly where a prefix",
            "operator may stand and where the content closes on the same line;",
            "every case that decides differently from the compiler is a file",
            "`swiftc` rejects, where the compiler is lexing a literal it has",
            "already diagnosed and this reads the comment inside it instead --",
            "so a `fix` on a file that does not compile can take the two bytes",
            "of a comment opener a repaired file would have kept. The corpus",
            "case `swift-bare-regex-limitation` records one.",
            "`'` is no delimiter of the language, but the compiler",
            "lexes `'...'` anyway so that it can offer a fix-it, and this",
            "follows it for the same reason.",
            "",
            "C# is the one built-in language whose *lines* are lexed two ways.",
            "A line whose first non-blank byte is `#` is a pre-processing",
            "directive, and ECMA-334 6.5.1 ends one with",
            "`PP_Whitespace? SINGLE_LINE_COMMENT? New_Line`: a `//` is the only",
            "comment it can carry, a `/*` on it opens nothing, and a `\"` opens",
            "a string that takes no `\\` escape and ends at the line -- which is",
            "what keeps the `//` inside `#line 1 \"a//b.cs\"` out of reach. Four",
            "directives take the rest of their line as a message instead:",
            "`#error` and `#warning` carry the text a diagnostic quotes, and",
            "`#region` and `#endregion` the label an editor folds under, so",
            "`#region // x` carries a comment and `#region x // y` does not. A",
            "conditional section is scanned as ordinary code rather than",
            "skipped, for the reason `#if 0` is in C and C++: which symbols a",
            "build defines is not in the file, and code is what an `#if DEBUG`",
            "body is in every build that defines the symbol. The price is a",
            "section written to be skipped rather than compiled -- prose, or",
            "another language -- whose bytes are not C#: an apostrophe in one",
            "opens a character literal its line does not close, so the file is",
            "called invalid and no edit is offered for it, where Roslyn reports",
            "the whole section as one blob of disabled text and finds nothing",
            "in it. Refusing to edit is the safe half of being wrong, and two",
            "files of the 70,630 measured are affected -- both of them a block",
            "of prose under an `#if false`, and the only two this scanner calls",
            "invalid that Roslyn does not. The corpus case",
            "`csharp-conditional-section-limitation` records one.",
            "",
            "A string is written eight ways -- plain, verbatim, raw, and each of",
            "those interpolated -- and the three rules differ in what closes",
            "them. A plain one takes the `\\` escape, which carries the",
            "character behind it in whatever it is, a line terminator included;",
            "a verbatim `@\"...\"` spells its quote `\"\"`, takes no escape, and",
            "carries line breaks; and a raw one is opaque until a run of at",
            "least as many quotes as its opener carried comes back, carrying",
            "line breaks only when its opener ends a line. Interpolation is a",
            "switch on top of all three: a run of `n` `$` in front of the quote",
            "makes a run of `n` braces the thing that opens a hole, so `{` is",
            "content in a `$$\"\"\"` literal and `{{` is code. A hole is code, so",
            "a comment written in one is a comment and may carry a line break",
            "the text around it could not -- but the format clause behind the",
            "first `:` of a hole is text again, which is why the `//` in",
            "`$\"{x:D4 // n}\"` is not a comment and why `$\"{global::X}\"` needs",
            "the parentheses the compiler asks for.",
            "",
            "C# also counts five line terminators where every other C-family",
            "scanner here counts two: ECMA-334 6.3.1 adds U+0085, U+2028 and",
            "U+2029 to the carriage return and line feed, and Roslyn ends a",
            "`//` comment at all five. A scanner that read on past one would",
            "swallow the code behind it on the same physical line, and a",
            "removal would take that code with it.",
            "",
            "Scala's block comment nests as Dart's does, and its documentation",
            "comment is the one the Scala 3 compiler's comment reader answers to:",
            "a comment is documentation exactly when its text starts with `/**`",
            "(`Comment.isDocComment`), so `/**/` and `/***/` are documentation",
            "comments and `///` -- which scaladoc does not read -- is an ordinary",
            "line comment.",
            "",
            "A Scala string is interpolated exactly when an identifier stands",
            "directly before its quote: the compiler's lexer turns that",
            "identifier into `INTERPOLATIONID`, so `s\"...\"`, `raw\"...\"` and a",
            "custom interpolator such as `xml\"...\"` interpolate, while a",
            "keyword -- its own token -- and a number leave the quote to a plain",
            "string whose `$` is content. Inside an interpolated string `$$` and",
            "`$\"` write a literal `$` and `\"`, `${ ... }` opens an expression",
            "that is code -- a comment written there is a comment -- and `$`",
            "followed by an identifier starts another one. A triple-quoted",
            "string closes on the first three quotes of a run and makes any",
            "further quotes of the run part of its value, so `\"\"\"a\"\"\"\"` is",
            "the string `a\"`; a backquoted identifier may hold `//` without it",
            "being a comment.",
            "",
            "The XML literal is the one Scala construct whose text is not code:",
            "the compiler's *lexer* emits an `XMLSTART` token and the parser",
            "re-reads the literal with an XML scanner, so this scanner reads it",
            "the way the parser does. Element text, CDATA and processing",
            "instructions are opaque, `{ ... }` in text or an attribute is code,",
            "`<!-- ... -->` is an XML comment, and the literal ends at the close",
            "tag matching its root or at a self-closing `/>`. A literal begins",
            "exactly where the lexer says one does: a `<` preceded by space,",
            "tab, line feed, `{`, `(` or `>` and followed by an XML name start,",
            "`!` or `?`.",
            "",
            "In Vue and Svelte templates, `<!-- ... -->` marks an HTML comment.",
            "OComment checks JavaScript comments inside `{{ ... }}` in Vue and `{ ... }` in Svelte.",
            "The `lang` attribute selects the language of a `<script>` or `<style>` block.",
            "Use `ts` or `tsx` for TypeScript, `jsx` for JavaScript with JSX, and `scss` or `sass` for Sass.",
            "OComment leaves unsupported block languages and Vue custom blocks unchanged.",
            "",
            "Vue closes an interpolation at the first `}}`.",
            "OComment leaves an expression unchanged when HTML character references could change how Vue reads it.",
            "For example, a pair of `&quot;` references can enclose `/* text */` in a string.",
            "In a directive attribute, `mask&ampValue` keeps its bitwise `&`, so the scanner still checks the expression.",
            "The scanner preserves raw text inside HTML `script` and `style` elements.",
            "In `title` and `textarea`, it checks interpolations and preserves other markup as text.",
            "Inside SVG and MathML, Vue can treat the same markup as child elements.",
            "",
            "On a root `<template v-pre>`, the HTML comment policy still applies.",
            "OComment skips expressions and directive values under `v-pre` and leaves nested `v-pre` elements unchanged.",
            "OComment checks closing tag names and the order of nested elements.",
            "Like Vue, OComment ignores closing tags for lowercase void elements such as `</br>` and `</img>`.",
            "Missing or mismatched end tags prevent edits by default.",
            "OComment also stops edits if a trailing line comment in an interpolation contains a complete tag.",
            "A comment can quote a tag when the JavaScript expression continues on the next line.",
            "For example, `x // </template>` can continue with `<limit === (actual > floor)` on the next line.",
            "",
            "SCSS and the indented Sass syntax are CSS plus two rules: `//`",
            "opens a silent comment, and `#{ ... }` opens an interpolation",
            "whose expression is code. An unquoted `url( ... )` is read the way",
            "dart-sass reads it — its bytes are URL text until the `)` that",
            "ends them, a protocol-relative `url(//cdn/x.png)` included — with",
            "`#{ ... }` inside it code.",
            "",
            "Markdown is scanned per CommonMark: an HTML comment is a comment,",
            "a fenced code block is scanned as the language its info string",
            "names — ```rust, `{r}` and `c++` all reach their scanners — and an",
            "inline code span or an indented code block is opaque, so a `//` or",
            "a `/*` inside one is code text, not a comment.",
            "",
            "Haskell reads each [operator](https://www.haskell.org/onlinereport/haskell2010/haskellch2.html) as a whole, so `<--` and `--⊕` remain code.",
            "GHC pragmas and Cabal and Stack headers are load-bearing.",
            "GHC also reads line markers inside block comments.",
            "OComment preserves the whole block when a line starts with `#line`, a hash followed by a digit, or a hash followed by one space and a digit.",
            "A backslash before a newline can join two lines during preprocessing.",
            "OComment keeps comments that prevent a line splice and line comments that continue across a newline.",
            "OComment also checks external Haskell spans for line markers and backslashes at line breaks.",
            "The built-in scanner compares the physical lines with the text after line splicing.",
            "It edits only comments with matching boundaries and kinds.",
            "[Haskell 2010](https://www.haskell.org/onlinereport/haskell2010/haskellch2.html) and GHC 9.14.1 disagree on whether a form feed or a lone carriage return ends a line comment.",
            "OComment leaves comments with ambiguous endings untouched.",
            "All layouts preserve [binding columns](https://www.haskell.org/onlinereport/haskell2010/haskellch10.html), tabs and line endings.",
            "Haddock continuations belong to the preceding documentation comment.",
            "In [literate source](https://www.haskell.org/onlinereport/literate.html), only Bird tracks and LaTeX code blocks are scanned.",
            "",
            "Perl comments begin with `#` outside literals, quote operators, here-documents, and POD blocks.",
            "OComment recognizes the [defined-or operator](https://perldoc.perl.org/perlop#Logical-Defined-Or) in `$steps[0] // q{# fallback}` and preserves the hash in the quoted value.",
            "A single slash after a closing parenthesis, bracket, or brace can start a regular expression or denote division.",
            "OComment reports ambiguous inputs such as `f() /a#b/` and `(2) / 2` and leaves the file unchanged by default.",
            "",
            "YAML is scanned lexically, and `valid` is a lexical answer: the",
            "shapes a YAML *parser* rejects are not all shapes a lexer can see.",
            "A comment line inside a multi-line plain scalar makes the file a",
            "parse error while it is there, and taking it away leaves a scalar",
            "that parses and folds the two halves into one value; that comment",
            "is reported and removed like any other.",
            "",
            "The block scalar is the other way round, and it is the one place",
            "in any language where the *hole* a removal leaves carries meaning.",
            "A block scalar decides where its body ends from the lines below it",
            "(YAML 1.2.2, 8.1.1), so a whole-line comment under a body is what",
            "terminates it -- and whatever a removal writes on that line is read",
            "back as part of the value. A line of spaces as wide as the comment,",
            "which `columns` writes, is indented at least as deep as the body",
            "whenever the comment was wide enough. An empty line, which `lines`",
            "writes, is content under `|+` and `>+`, which keep every empty line",
            "trailing a body (8.1.1.2).",
            "",
            "So the rule is one rule, and it holds whatever the block scalar",
            "chomps: **a whole-line comment sitting in the run of blank and",
            "comment lines under a block scalar body is removed by taking its",
            "whole line, terminator and all, under every layout.** Those lines",
            "are the one place `lines` does not keep a line's number and",
            "`columns` does not keep a column's -- both give that up rather than",
            "give up the value. Under `|+` and `>+` the removal also takes the",
            "blank lines the comment was sheltering, which become content the",
            "moment it is gone; the blank lines *above* the first comment were",
            "content already and are left exactly where they were.",
            "",
            "There is one comment that rule cannot reach, and it is kept instead.",
            "The line a body ends at is a comment shallower than the body's own",
            "content; take it away and the lines under it are read against the body",
            "again. When one of those is a comment the run *keeps*, and it is",
            "indented to the content depth, the body swallows it and the value",
            "grows a line. No removal preserves the value there, so the comment",
            "that ends the body is kept, with the reason `structural in a YAML",
            "block scalar trail` -- the one keep `--policy all` does not overrule.",
            "",
            "The depth this is measured at is the body's *content* indentation:",
            "the explicit indentation indicator when the header spells one out, and",
            "otherwise the indentation of the body's first non-empty line (YAML",
            "1.2.2, 8.1.1.1). A surviving comment shallower than that is outside",
            "the scalar before and after the removal, so nothing above it is kept.",
            "",
            "`tools/yaml_roundtrip.py` is what holds this to its word: it strips",
            "thousands of generated YAML documents under every layout and every",
            "policy and asserts that PyYAML reads the same value out of each one",
            "before and after.",
            "",
            "A delimiter-based syntax that is not in the table above can be described",
            "declaratively as a profile in `.ocomment.toml`, which needs no code; see",
            "[Configuration](configuration.md). A syntax whose comments cannot be",
            "described by delimiters alone needs a scanner plugin instead; see",
            "[Plugins](plugins.md).",
        ]
    )
    return "\n".join(lines) + "\n"


POLICIES = ("none", "conservative", "standard", "all")
LAYOUTS = ("lines", "columns", "compact")


def check_value_lists(cli: Cli) -> None:
    help_text = cli.run(["check", "--help"]).stdout.decode("utf-8")
    for flag, expected in (("--policy", POLICIES), ("--layout", LAYOUTS)):
        found = possible_values(help_text, flag)
        if found != list(expected):
            message = (
                f"tools/gen_docs.py lists {list(expected)} for `{flag}`, but the"
                f" binary accepts {found}; update the list in this file"
            )
            raise SystemExit(message)


def possible_values(help_text: str, flag: str) -> list[str]:
    lines = help_text.splitlines()
    for index, line in enumerate(lines):
        if line.strip().startswith(flag):
            break
    else:
        message = f"`{flag}` is not in the help text"
        raise SystemExit(message)
    values: list[str] = []
    seen_header = False
    for line in lines[index + 1 :]:
        stripped = line.strip()
        if stripped == "Possible values:":
            seen_header = True
            continue
        if not seen_header:
            if stripped and not line.startswith(" " * 10):
                break
            continue
        if stripped.startswith("- "):
            values.append(stripped[2:].split(":", 1)[0].strip())
            continue
        if not stripped:
            break
    return values

POLICY_SAMPLE = """\
// SPDX-License-Identifier: MIT OR Apache-2.0

// rustfmt::skip
/// Adds two numbers.
pub fn add(a: u32, b: u32) -> u32 {
    let total = a + /* NOTE: widen */ b; // TODO: check for overflow
    /* NOTE: Everything from here down is one block comment
       that runs across three lines, so each layout has
       something to show. */
    total
}
"""

POLICIES_INTRO = """\
# Policies and layouts

Two settings decide what a run does, and they are independent of each other. A
**policy** decides which comments may be removed at all. A **layout** decides
what is left behind where a removed comment used to be. Both are available as
`--policy` and `--layout` on the command line, as `mode` and `layout` under
`[policy]` in `.ocomment.toml`, and as `policy` and `layout` on an
`[[overrides]]` entry that matches a path.

Every before-and-after pair on this page was produced by running the sample
below through `ocomment strip`, so the outputs are the real bytes, trailing
spaces included."""


def policies_page(cli: Cli, workspace: pathlib.Path) -> str:
    source = POLICY_SAMPLE.encode("utf-8")
    lines = [
        BANNER,
        "",
        POLICIES_INTRO,
        "",
        "## The sample",
        "",
        fence("rust", POLICY_SAMPLE),
        "",
        "It carries a licence header, a tool directive, a documentation comment,",
        "an inline block comment between two tokens, a trailing comment, and a",
        "block comment that spans several lines.",
        "",
        "## What each policy removes",
        "",
        "Each of these is `ocomment strip --language rust --policy <mode>` reading",
        "the sample on standard input.",
    ]
    for policy in POLICIES:
        output = cli.text(
            ["strip", "--language", "rust", "--policy", policy],
            source=source,
            cwd=workspace,
        )
        lines.extend(
            [
                "",
                f"### `{policy}`",
                "",
                fence("text", output),
            ]
        )
    lines.extend(
        [
            "",
            "`none` is the mode for a repository that wants the style rules and not the",
            "removals: it returns the sample unchanged.",
            "`conservative` and `standard` differ over the licence header alone, and `all`",
            "is the only one that takes the `// rustfmt::skip` directive out.",
            "`all` still refuses to touch a shebang or an encoding preamble until",
            "`--force-protected` is given as well; see",
            "[Why was this comment kept?](why-kept.md).",
            "",
            "## What each layout leaves behind",
            "",
            "Each of these is `ocomment strip --language rust --layout <layout>`",
            "reading the same sample, under the default `conservative` policy.",
        ]
    )
    outputs = {}
    for layout in LAYOUTS:
        outputs[layout] = cli.text(
            ["strip", "--language", "rust", "--layout", layout],
            source=source,
            cwd=workspace,
        )
        lines.extend(["", f"### `{layout}`", "", fence("text", outputs[layout])])
    expected_lines = POLICY_SAMPLE.count(chr(10))
    for layout, output in outputs.items():
        counted = output.count(chr(10))
        if layout == "compact":
            if counted >= expected_lines:
                message = (
                    f"layout `compact` left all {expected_lines} lines standing;"
                    " docs/policies.md claims it drops the lines a removed comment"
                    " had to itself"
                )
                raise SystemExit(message)
        elif counted != expected_lines:
            message = (
                f"layout `{layout}` turned {expected_lines} lines into"
                f" {counted}; docs/policies.md claims the line count is preserved"
            )
            raise SystemExit(message)
    same = [
        f"`{first}` and `{second}`"
        for first, second in itertools.combinations(LAYOUTS, 2)
        if outputs[first] == outputs[second]
    ]
    lines.append("")
    if same:
        lines.extend(
            [
                f"On this sample {' and '.join(same)} leave the same bytes.",
                "",
            ]
        )
    lines.extend(
        [
            "For the Rust example above, `lines` and `columns` preserve the original line count.",
            "The `columns` layout pads removals with spaces to keep following code aligned.",
            "A formatter may trim the resulting trailing spaces.",
            "",
            "The `compact` layout drops lines that held only a removed comment and trims whitespace exposed by a removal.",
            "When removing a comment would join separate documentation runs, `compact` keeps a blank line between them.",
            "A surviving line keeps its original ending, including CRLF or a missing final newline.",
            "",
            "[Language rules](configuration.md#layouts) take precedence when whitespace affects the program or its output.",
            "For example, an XML comment between two text fragments leaves no padding under any layout.",
            "",
            "### Which one a formatter accepts",
            "",
            "`compact`, and only `compact`. This is measured rather than argued:",
            "`rust/ocomment-core/tests/layout_format.rs` strips a source that",
            "`gofmt` and `rustfmt` already call normal, in every position a",
            "comment can sit, and asks each formatter about the result. `lines`",
            "and `columns` never conform and are not meant to - the empty line",
            "and the padding are the promise - so a pipeline that runs",
            "`gofmt -l` or `cargo fmt --check` beside OComment wants `compact`.",
            "",
            "The test pins that table in both directions, so a layout that",
            "stopped conforming fails and so does one that started: the second",
            "is a layout that has quietly changed what it promises.",
            "",
            "## Where they are set",
            "",
            "```toml",
            "version = 1",
            "",
            "[policy]",
            'mode = "conservative"',
            'layout = "lines"',
            "",
            "[[overrides]]",
            'paths = ["generated/**"]',
            'policy = "all"',
            'layout = "compact"',
            "```",
            "",
            "The flag wins over the file, and an `[[overrides]]` entry whose globs",
            "match the path wins over `[policy]`. `ocomment config explain` prints",
            "the resolved values and where each came from, and `ocomment --explain`",
            "names the rule and the setting behind any one comment.",
        ]
    )
    return "\n".join(lines) + "\n"


WHY_CONFIG = r"""version = 1

[policy]
mode = "conservative"
keep_regex = ['^//\s*NOTE\b']

[[overrides]]
paths = ["gen/**"]
policy = "all"
keep_regex = ["(?i)generated"]
"""

WHY_FIXTURE = {
    "gen/api.rs": "/* generated by build.rs */\npub const VERSION: u32 = 1; // bump me\n",
    "src/app.js": "// eslint-disable-next-line no-console\nconsole.log(1); // TODO: drop\n",
    "src/lib.rs": "// NOTE: the retry budget is what the server documents.\nfn main() {}\n",
}

WHY_INTRO = """\
# Why was this comment kept?

A run that reports fewer comments than you expected has not lost them: it
decided to keep them, and it can say which rule decided. `--explain` lists every
comment a human `check` or `scan` met, the kept ones included, and puts the rule
and the setting behind that rule on the line under each one.

`--explain` annotates a report of comments, so it belongs to the two commands
that write one. Asking for it with `--format json`, or any other machine format,
or with a command that writes no report of comments, is a usage error rather
than a flag that quietly does nothing."""

WHY_WALKTHROUGH = """\
## Ask the binary

This project has a generated directory, a JavaScript file with a lint
directive, and a house rule that a `NOTE:` comment is deliberate:

```toml
%(config)s```

```text
%(tree)s```

`--explain` names the rule and the setting behind every comment it meets —
%(comments)s in this project:

```console
$ ocomment check --explain
%(transcript)s```

Read the second line of each pair as the answer. A `keep_regex` match kept the
first comment even though `[[overrides]]` puts the whole `gen/**` tree under the
`all` policy; a marker the scanner recognises kept the lint directive with no
configuration at all; and the setting in brackets is named where it was written,
so `[policy] in .ocomment.toml` and `[[overrides]] #0` point at the two places
that decided this run. A comment no setting decided is left with the flag that
would overrule the built-in rule instead."""


def scan_comments(
    cli: Cli, language: str, dialect: str | None, source: bytes, cwd: pathlib.Path
) -> list[dict[str, Any]]:
    arguments = ["scan", "--format", "json", "--language", language]
    if dialect is not None:
        arguments += ["--dialect", dialect]
    return scan_report(cli.text(arguments + ["-"], source=source, cwd=cwd))


def policy_matrix() -> list[str]:
    with DIRECTIVES.open("rb") as stream:
        table = tomllib.load(stream)
    policies = {name: table["policy"][name] for name in POLICIES}
    kinds: list[str] = []
    for name in POLICIES:
        for key in ("remove", "keep", "keep_without_force_protected"):
            for kind in policies[name].get(key, []):
                if kind not in kinds:
                    kinds.append(kind)
    header = " | ".join(f"`{name}`" for name in POLICIES)
    lines = [
        f"| Comment kind | {header} |",
        "| --- | " + " | ".join(["---"] * len(POLICIES)) + " |",
    ]
    for kind in kinds:
        cells = []
        for name in POLICIES:
            policy = policies[name]
            if kind in policy.get("remove", []):
                cells.append("removed")
            elif kind in policy.get("keep", []):
                cells.append("kept")
            elif kind in policy.get("keep_without_force_protected", []):
                cells.append("kept unless `--force-protected`")
            else:
                message = (
                    f"`{kind}` is in no list of policy `{name}` in"
                    f" {DIRECTIVES.relative_to(ROOT)}"
                )
                raise SystemExit(message)
        lines.append(f"| `{cell(kind)}` | " + " | ".join(cells) + " |")
    return lines


def protected_table(cli: Cli, cwd: pathlib.Path) -> list[str]:
    with DIRECTIVES.open("rb") as stream:
        table = tomllib.load(stream)
    keys = sample_keys(table, "load_bearing", PROTECTED_SAMPLES)
    keys.extend(sample_keys(table, "protected", PROTECTED_SAMPLES))
    lines = [
        "| Marker | Language | Written as | Kind | Kept because |",
        "| --- | --- | --- | --- | --- |",
    ]
    for key in keys:
        if key not in PROTECTED_SAMPLES:
            message = (
                f"`{key}` is protected by {DIRECTIVES.relative_to(ROOT)} and has no"
                f" sample in {pathlib.Path(__file__).name}"
            )
            raise SystemExit(message)
        language, dialect, source = PROTECTED_SAMPLES[key]
        if isinstance(key, tuple):
            name, expected = key
            if language != expected:
                message = f"{key} uses a sample for {language}"
                raise SystemExit(message)
        else:
            name = key
        comments = scan_comments(cli, language, dialect, source, cwd)
        if len(comments) != 1:
            message = (
                f"the sample for `{name}` holds {count(len(comments), 'comment')},"
                " so the row would describe the wrong one"
            )
            raise SystemExit(message)
        comment = comments[0]
        span = comment["span"]
        text = source[span["start"] : span["end"]].decode("utf-8")
        disposition = comment["disposition"]
        if disposition.get("action") != "keep":
            message = (
                f"`{name}` is listed as protected but the binary reports"
                f" {disposition} for {text!r}"
            )
            raise SystemExit(message)
        lines.append(
            f"| `{cell(name)}` | `{cell(language if dialect is None else dialect)}` |"
            f" `{cell(text)}` | `{cell(comment['kind'])}` |"
            f" {cell(disposition['reason'])} |"
        )
    return lines


def why_kept_page(cli: Cli, workspace: pathlib.Path) -> str:
    fixture = workspace / "why-kept"
    for name, body in WHY_FIXTURE.items():
        path = fixture / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body, encoding="utf-8", newline="\n")
    (fixture / ".ocomment.toml").write_text(WHY_CONFIG, encoding="utf-8", newline="\n")
    completed = cli.run(["check", "--explain"], cwd=fixture, expected=(1,))
    transcript = completed.stdout.decode("utf-8") + completed.stderr.decode("utf-8")
    for name in WHY_FIXTURE:
        transcript = transcript.replace(str(pathlib.Path(name)), name)
    tree = "".join(f"{name}\n" for name in [".ocomment.toml", *WHY_FIXTURE])
    reported = sum(
        1
        for line in completed.stdout.decode("utf-8").splitlines()
        if line and not line.startswith(" ")
    )

    lines = [
        BANNER,
        "",
        WHY_INTRO,
        "",
        WHY_WALKTHROUGH
        % {
            "config": WHY_CONFIG,
            "tree": tree,
            "transcript": transcript,
            "comments": count(reported, "comment"),
        },
        "",
        "## What each policy removes",
        "",
        "`spec/directives.toml` is the shared table both implementations are",
        "checked against, and this is that table. `--policy` and `[policy] mode`",
        "choose a column, and the settings in the next sections move a single",
        "comment out of the column its kind lands in.",
        "",
    ]
    lines.extend(policy_matrix())
    lines.extend(
        [
            "",
            "## Markers that survive a removal",
            "",
            "Some comments are not commentary at all: a build tag, a lint control,",
            "or an optimiser hint changes what a compiler, a linter, or a database",
            "does with the file. Each row below is scanned by the binary that built",
            "this page, so the table cannot claim a protection that is not there.",
            "",
            "The `Kept because` column says which of two protections a marker has,",
            "and the difference is what `--policy all` does to it. A marker kept as",
            "a *tool or language directive* is addressed to something that reports",
            "on the code -- a linter, a formatter, a coverage tool -- so losing it",
            "makes that tool noisier and leaves the program alone, and `all` is",
            "free to take it. A marker kept as *required by the language or its",
            "build* is read by the language itself, by its compiler or by its",
            "package manager, and losing it changes what compiles or what the code",
            "does: `//go:build linux` decides whether the file is compiled at all,",
            "and `// swift-tools-version:` decides whether a `Package.swift` is a",
            "manifest. No policy is offered that choice, and `--force-protected`",
            "is the only way to give one up.",
            "",
        ]
    )
    lines.extend(protected_table(cli, workspace))
    lines.extend(
        [
            "",
            "`--remove-kind directive` or `--policy all` removes a directive anyway.",
            "A shebang and an encoding preamble need `--force-protected` on top of",
            "`--policy all`, because removing one changes how the file is executed",
            "or decoded rather than how it reads.",
            "",
            "### GitHub Actions reference annotations",
            "",
            "A YAML `uses:` line with a full commit pin gives its comment context.",
            "Workflows and composite actions can use this form.",
            "`# v2`, `# v7.0.1`, and `# master` are reference metadata there.",
            "The same comments elsewhere remain ordinary comments.",
            "Quoted keys, values, and action subpaths have the same behavior.",
            "Version-like annotations can include a trailing explanation.",
            "Renovate reads this metadata to track the pinned reference.",
            (
                "See [Renovate's action documentation]"
                "(https://docs.renovatebot.com/modules/manager/github-actions/)."
            ),
            "Dependency tools resolve the reference; OComment keeps its syntax.",
            "Other YAML files with the same line get the same classification.",
            "",
            "## The one keep no setting reaches",
            "",
            "Every rule above is about what a comment *says*. One is about where it",
            "sits, and it is the only keep no flag overrules:",
            "",
            "```yaml",
            "k: |",
            "  a",
            "# ends the block",
            "  # yamllint disable",
            "z: 1",
            "```",
            "",
            "A YAML block scalar decides where its body ends from the lines below",
            "it, so `# ends the block` is not commentary: it is what terminates the",
            "body, and the directive under it is indented deep enough to be content",
            "of that body. Remove the terminating line -- and a removal there takes",
            "the whole line, which is the least it can take -- and the directive",
            "rejoins the scalar, so `k` changes from `a` to two lines. No removal",
            "preserves the value, so the comment stays, and `--explain` writes the",
            "reason under it:",
            "",
            "```text",
            "k.yaml:3:1: kept line comment: # ends the block",
            (
                "    kept: it separates a `yaml` block scalar from the kept comment"
                " below it; the comment under it has to go first"
            ),
            "```",
            "",
            "`--policy all` is not a way out: it removes the directive as well, and",
            "with nothing left standing under the body both comments go. What holds",
            "the first one in place is whatever comment survives *under* it, so that",
            "is the line to take first. A surviving comment shallower than the",
            "body's own content ends the scalar on its own and keeps nothing above",
            "it -- see [Languages](languages.md) for the depth this is measured at.",
            "",
            "## Keeping more",
            "",
            "```toml",
            "version = 1",
            "",
            "[policy]",
            "keep_kind = [\"doc-line\", \"doc-block\"]",
            r"keep_regex = ['^(//|\(\*|/\*|#)\s*(NOTE|SAFETY|INVARIANT|PERF)\b']",
            "",
            "[[overrides]]",
            'paths = ["vendor/**"]',
            'policy = "conservative"',
            "```",
            "",
            "`keep_kind` matches whole kinds from the first column of the table above.",
            "For example, `keep_kind = [\"doc-line\", \"doc-block\"]` keeps documentation under every policy.",
            "`keep_regex` matches the entire token, including delimiters, so `^//` matches the start of a line comment.",
            "Both settings take lists.",
            "`--explain` reports the matching index, starting with `keep_regex #0` for the first pattern.",
            "",
            "That the pattern is matched against the whole token is the detail",
            "worth reading twice, because a pattern written against the text",
            "inside the comment silently protects nothing: `^\\s*rustfmt::`",
            "anchors in front of a `//` that is always there and can never",
            "match. A setting that protects nothing is the one failure that",
            "looks like success, so a run that walks a directory names every",
            "`keep_kind`, `remove_kind`, `keep_regex` and `remove_regex` that",
            "met no comment:",
            "",
            "```console",
            "$ ocomment check",
            (
                "keep_regex #0 `^\\s*rustfmt::` matched none of the 2 comments this "
                "run scanned; it is set in [policy] in .ocomment.toml"
            ),
            (
                "A pattern is matched against the whole comment token, so `^` is the "
                "comment's own first byte — the `//`, `#` or `/*` — and not the text "
                "after it."
            ),
            "```",
            "",
            "The report goes to standard error beside the summary, so a",
            "`--format json` consumer keeps a clean pipe, and `-q` drops it with",
            "every other note. A run over named files stays quiet: a walk is the",
            "caller saying *everything under here*, so a pattern that met",
            "nothing in it is a pattern doing no work, while a run over one file",
            "is a question about that file and a pattern with nothing to say",
            "about it has not thereby failed.",
            "",
            "The same walk names an `[[overrides]]` block whose globs matched no",
            "file. A pattern that protects nothing is one failure that looks",
            "like success; a path glob that matches nothing is the other, and it",
            "is the one that fails in the direction of removing more. An",
            "override is how a project exempts files from a rule it keeps",
            "everywhere else, so a glob a character off the name of a file",
            "sitting right there leaves that rule in force over exactly the",
            "files somebody decided it should not cover:",
            "",
            "```console",
            "$ ocomment check",
            (
                "[[overrides]] #0 (`.gitignor`) matched none of the 3 files this run "
                "reached, so everything it sets was left unapplied"
            ),
            "```",
            "",
            "## Keeping less",
            "",
            "`--remove-kind` is the mirror of `keep_kind` and removes a kind the",
            "policy would have kept. `--policy all` removes every kind at once.",
            "`--force-protected` is needed on top of it for a shebang or an encoding",
            "preamble. `--force-invalid` edits the part of a file that scanned",
            "when the rest of it did not, and is the only one of these that is",
            "about a broken file rather than about a policy. It stops at the",
            "failure: past that point the scanner is guessing where tokens end,",
            "and the bytes it calls a comment may be code. The verdicts on those",
            "comments still stand in the report -- they are removable, and they",
            "are still in the file, which is what a file that does not lex earns.",
            "",
            "## When the answer is still surprising",
            "",
            "`ocomment config explain` prints the resolved configuration and where",
            "each value came from, naming every kind and pattern it resolved with",
            "the index the reports above count from, `ocomment doctor` reports the",
            "environment around it, and `ocomment scan --format json` gives the",
            "span, the line, the column and the text of every comment for a tool",
            "to read.",
            "",
            "## `--explain` and `--trace` answer different questions",
            "",
            "`--explain` is about one comment: the rule that decided it and the",
            "setting behind that rule, printed under the finding it belongs to. It",
            "is part of the report, so it goes to standard output and only the two",
            "commands that write a report of comments accept it.",
            "",
            "`--trace` is about the run: which layer of configuration applied, what",
            "evidence chose each file's language, which files were never scanned and",
            "why, what was decided for every comment, and which edits were planned",
            "from those decisions. It is a diagnostic rather than a product, so it",
            "goes to **standard error** and every command accepts it.",
            "",
            "That separation is what lets the two be combined with anything else:",
            "`--trace json` beside `--format json` leaves the document on standard",
            "output byte-for-byte identical to the one the same run writes without",
            "it. Standard error also carries the run summary, so a reader that needs",
            "every line to parse should add `--quiet`:",
            "",
            "```console",
            "$ ocomment check --quiet --trace json 2>trace.jsonl >/dev/null",
            "$ head -2 trace.jsonl",
            '{"event":"config-resolved","root":"/repo","sources":["built-in defaults"]}',
            (
                '{"event":"file-detected","path":"src/main.rs","language":"rust",'
                '"dialect":"standard","how":"extension","bytes":18}'
            ),
            "```",
            "",
            "The stream is described by `spec/trace.schema.json`. What it does not",
            "record is the scanner's recursion into an embedded language — a",
            "`<script>` body read as JavaScript, a Markdown fence read as the",
            "language its info string names. Those comments are reported at their",
            "byte span in the outer file, as they are everywhere else.",
        ]
    )
    return "\n".join(lines) + "\n"


def render(cli: Cli, workspace: pathlib.Path) -> dict[pathlib.Path, str]:
    return {
        DOCS / "commands.md": commands_page(cli),
        DOCS / "languages.md": languages_page(),
        DOCS / "policies.md": policies_page(cli, workspace),
        DOCS / "why-kept.md": why_kept_page(cli, workspace),
    }


def difference(path: pathlib.Path, expected: str, actual: bytes | None) -> str:
    relative = path.relative_to(ROOT)
    if actual is None:
        return f"{relative} does not exist"
    diff = difflib.unified_diff(
        actual.decode("utf-8", "replace").splitlines(keepends=True),
        expected.splitlines(keepends=True),
        fromfile=f"{relative} (checked in)",
        tofile=f"{relative} (regenerated)",
        n=1,
    )
    body = "".join(itertools.islice(diff, 40))
    return f"{relative} is out of date\n{body.rstrip(chr(10))}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--binary",
        type=pathlib.Path,
        help="the ocomment to generate from (default: the debug or release build)",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="fail instead of writing when a page is missing or out of date",
    )
    args = parser.parse_args()

    binary = args.binary
    if binary is None:
        binary = next((path for path in DEFAULT_BINARIES if path.is_file()), None)
        if binary is None:
            parser.error(
                "no ocomment binary was found; build one with"
                " `cargo build --manifest-path rust/Cargo.toml --locked -p ocomment`"
                " or name one with --binary"
            )
    binary = binary.resolve()
    if not binary.is_file():
        parser.error(f"CLI binary does not exist: {binary}")

    failures: list[str] = []
    with tempfile.TemporaryDirectory() as directory:
        workspace = pathlib.Path(directory)
        (workspace / "config").mkdir()
        cli = Cli(binary, workspace)
        check_value_lists(cli)

        rendered = cli.run(["man"]).stdout
        if not MAN_PAGE.is_file():
            failures.append(f"{MAN_PAGE.relative_to(ROOT)} does not exist")
        elif MAN_PAGE.read_bytes() != rendered:
            failures.append(
                f"{MAN_PAGE.relative_to(ROOT)} is not what `ocomment man` renders;"
                " regenerate it with `python3 tools/release_extras.py"
                " --binary rust/target/debug/ocomment` and copy"
                " release-extras/ocomment.1 to docs/"
            )

        pages = render(cli, workspace)
        written = 0
        stale = 0
        for path, expected in pages.items():
            wanted = expected.encode("utf-8")
            actual = path.read_bytes() if path.is_file() else None
            if actual == wanted:
                continue
            if args.check:
                failures.append(difference(path, expected, actual))
                stale += 1
            else:
                path.write_bytes(wanted)
                written += 1

    if failures:
        print("\n".join(failures))
        if stale:
            print(f"Regenerate with: {REGENERATE}")
        return 1
    if args.check:
        print(
            f"{count(len(pages), 'generated documentation page')}"
            " and the manual page match the binary and spec/"
        )
    else:
        print(
            f"{count(written, 'generated documentation page')} rewritten;"
            f" {count(len(pages) - written, 'page')} already current"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
