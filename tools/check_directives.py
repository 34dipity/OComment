from __future__ import annotations

import argparse
import dataclasses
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

def _isolated_environment() -> dict[str, str]:
    environment = dict(os.environ)
    empty = tempfile.mkdtemp(prefix="ocomment-no-user-config-")
    environment.update({"HOME": empty, "XDG_CONFIG_HOME": empty})
    return environment


ISOLATED = _isolated_environment()



ROOT = pathlib.Path(__file__).resolve().parents[1]
DIRECTIVES = ROOT / "spec/directives.toml"

KEPT_AS_PREAMBLE = "required source preamble"
KEPT_AS_DIRECTIVE = "tool or language directive"
KEPT_AS_LOAD_BEARING = "required by the language or its build"

SLOT = "{}"

NEGATIVE_SUFFIX = "ish note"


@dataclasses.dataclass(frozen=True)
class Sample:
    language: str
    dialect: str | None
    template: str
    marker: str
    near_miss: str
    reason: str

    def source(self, comment: str) -> bytes:
        return self.template.replace(SLOT, comment, 1).encode()


SAMPLES: dict[SampleKey, Sample] = {
    "fish line continuation": Sample(
        "fish",
        None,
        f"echo ok {SLOT}\nmore # control\n",
        "\\\n# continued",
        "# continued",
        KEPT_AS_LOAD_BEARING,
    ),
    "Makefile backslash pair": Sample(
        "makefile",
        None,
        f"X := value{SLOT}\n# control\n",
        r"\\# after a backslash pair",
        r"\\ # after a backslash pair",
        KEPT_AS_LOAD_BEARING,
    ),
    "Go template whitespace control": Sample(
        "gotemplate",
        None,
        f"a{SLOT}b{{{{/* control */}}}}c\n",
        "{{- /* trim */ -}}",
        "{{/* trim */}}",
        KEPT_AS_LOAD_BEARING,
    ),
    "Jinja whitespace control": Sample(
        "jinja",
        None,
        f"a{SLOT}b{{# control #}}c\n",
        "{#- trim -#}",
        "{# trim #}",
        KEPT_AS_LOAD_BEARING,
    ),
    "XML conditional": Sample(
        "xml",
        None,
        f"{SLOT}\n<!-- control -->\n",
        "<!--[if IE]-->",
        "<!-- note about if -->",
        KEPT_AS_LOAD_BEARING,
    ),
    ("lint:ignore", "puppet"): Sample(
        "puppet",
        None,
        f"{SLOT}\n# control\n",
        "# lint:ignore:140chars",
        "# note about lint:ignore",
        KEPT_AS_DIRECTIVE,
    ),
    "#region": Sample(
        "powershell",
        None,
        f"{SLOT}\n# control\n",
        "#region Helpers",
        "# note about region",
        KEPT_AS_DIRECTIVE,
    ),
    "PowerShell signature": Sample(
        "powershell",
        None,
        f"{SLOT}\n# control\n",
        "# SIG # Begin signature block\n# ZGF0YQ==\n# SIG # End signature block",
        "# note about SIG",
        KEPT_AS_LOAD_BEARING,
    ),
    "#Requires": Sample(
        "powershell",
        None,
        f"{SLOT}\n# control\n",
        "#Requires -Version 7.0",
        "# note about Requires",
        KEPT_AS_LOAD_BEARING,
    ),
    "groovylint": Sample(
        "groovy",
        None,
        f"{SLOT}\n// control\n",
        "// groovylint-disable-next-line LineLength",
        "// note about groovylint-disable-next-line",
        KEPT_AS_DIRECTIVE,
    ),
    "#restore-diagnostics": Sample(
        "bicep",
        None,
        f"{SLOT}\n// control\n",
        "#restore-diagnostics no-unused-vars",
        "// note about #restore-diagnostics",
        KEPT_AS_LOAD_BEARING,
    ),
    "#disable-diagnostics": Sample(
        "bicep",
        None,
        f"{SLOT}\n// control\n",
        "#disable-diagnostics no-unused-vars",
        "// note about #disable-diagnostics",
        KEPT_AS_LOAD_BEARING,
    ),
    "#disable-next-line": Sample(
        "bicep",
        None,
        f"{SLOT}\n// control\n",
        "#disable-next-line no-unused-vars",
        "// note about disable-next-line",
        KEPT_AS_LOAD_BEARING,
    ),
    **{
        ("nix-shell", language): Sample(
            language,
            None,
            f"\n{SLOT}\n# control\n",
            f"#! nix-shell -i {program} -p git",
            "#! nix-shell-info",
            KEPT_AS_LOAD_BEARING,
        )
        for language, program in NIX_SHELL_INTERPRETERS.items()
    },
    ("nix-shell", "nix"): Sample(
        "nix",
        None,
        f"let x = 1;\n{SLOT}\n# control\n",
        "#! nix-shell -i bash -p git",
        "# note about nix-shell",
        KEPT_AS_LOAD_BEARING,
    ),
    "tfsec:ignore": Sample(
        "hcl",
        None,
        f"{SLOT}\n# control\n",
        "# tfsec:ignore:example",
        "# note about tfsec:ignore",
        KEPT_AS_DIRECTIVE,
    ),
    "terrascan:skip": Sample(
        "hcl",
        None,
        f"{SLOT}\n# control\n",
        "# terrascan:skip=example",
        "# note about terrascan:skip",
        KEPT_AS_DIRECTIVE,
    ),
    "tflint-ignore": Sample(
        "hcl",
        None,
        f"{SLOT}\n# control\n",
        "# tflint-ignore: terraform_unused_declarations",
        "# note about tflint-ignore",
        KEPT_AS_DIRECTIVE,
    ),
    "regal": Sample(
        "rego",
        None,
        f"{SLOT}\n# control\n",
        "# regal ignore:prefer-some-in-iteration",
        "# note about regal",
        KEPT_AS_DIRECTIVE,
    ),
    "Rego metadata": Sample(
        "rego",
        None,
        f"{SLOT}\npackage example\n# control\n",
        "# METADATA",
        "# note about METADATA",
        KEPT_AS_LOAD_BEARING,
    ),
    "buf:lint:ignore": Sample(
        "protobuf",
        None,
        f"{SLOT}\n// control\n",
        "// buf:lint:ignore PACKAGE_VERSION_SUFFIX",
        "// note about buf:lint:ignore",
        KEPT_AS_DIRECTIVE,
    ),
    "buildifier:": Sample(
        "starlark",
        None,
        f"{SLOT}\n# control\n",
        "# buildifier: disable=unused-variable",
        "# note about buildifier: disable",
        KEPT_AS_DIRECTIVE,
    ),
    "keep": Sample(
        "starlark",
        None,
        f"{SLOT}\n# control\n",
        "# keep",
        "# note about keep",
        KEPT_AS_LOAD_BEARING,
    ),
    "gazelle:": Sample(
        "starlark",
        None,
        f"{SLOT}\n# control\n",
        "# gazelle:prefix example.test/app",
        "# note about gazelle:prefix",
        KEPT_AS_LOAD_BEARING,
    ),
    "KEEPDUPS": Sample(
        "gn",
        None,
        f"{SLOT}\n# control\n",
        "# KEEPDUPS",
        "# note about KEEPDUPS",
        KEPT_AS_DIRECTIVE,
    ),
    "NOSORT": Sample(
        "gn",
        None,
        f"{SLOT}\n# control\n",
        "# NOSORT",
        "# note about NOSORT",
        KEPT_AS_DIRECTIVE,
    ),
    "cmake-format:": Sample(
        "cmake",
        None,
        f"{SLOT}\n# control\n",
        "# cmake-format: off",
        "# note about cmake-format: off",
        KEPT_AS_DIRECTIVE,
    ),
    "check=": Sample(
        "dockerfile",
        None,
        f"{SLOT}\n# control\n",
        "# check=error=true",
        "# note about check",
        KEPT_AS_LOAD_BEARING,
    ),
    "escape=": Sample(
        "dockerfile",
        None,
        f"{SLOT}\n# control\n",
        "# escape=`",
        "# note about escape",
        KEPT_AS_LOAD_BEARING,
    ),
    "model counting": Sample(
        "dimacs",
        None,
        f"{SLOT}\nc control\n",
        "c p show 1 0",
        "c about p show",
        KEPT_AS_LOAD_BEARING,
    ),
    "independent support": Sample(
        "dimacs",
        None,
        f"{SLOT}\nc control\n",
        "c ind 1 0",
        "c an ind note",
        KEPT_AS_LOAD_BEARING,
    ),
    "VUnit": Sample(
        "vhdl",
        None,
        f"{SLOT}\n-- control\n",
        "-- vunit: run_all_in_same_sim",
        "-- note about vunit",
        KEPT_AS_LOAD_BEARING,
    ),
    "PSL": Sample(
        "vhdl",
        None,
        f"{SLOT}\n-- control\n",
        "-- psl assert always ready;",
        "-- note about psl",
        KEPT_AS_LOAD_BEARING,
    ),
    "ProB pragma": Sample(
        "bmethod",
        None,
        f"{SLOT}\n// control\n",
        "/*@symbolic */",
        "/* note about symbolic */",
        KEPT_AS_LOAD_BEARING,
    ),
    "Abella clause": Sample(
        "abella",
        None,
        f"{SLOT}\n% control\n",
        "%:step:",
        "% about step",
        KEPT_AS_LOAD_BEARING,
    ),
    "synthesis": Sample(
        "systemverilog",
        None,
        f"{SLOT}\n// control\n",
        "// synthesis translate_off",
        "// note about synthesis",
        KEPT_AS_LOAD_BEARING,
    ),
    "Libadalang test": Sample(
        "ada",
        None,
        f"{SLOT}\n-- control\n",
        "--% node.kind_name",
        "-- note about node.kind_name",
        KEPT_AS_LOAD_BEARING,
    ),
    "SPARK": Sample(
        "ada",
        None,
        f"{SLOT}\n-- control\n",
        "--# global in A;",
        "-- note about global",
        KEPT_AS_LOAD_BEARING,
    ),
    "TPTP command": Sample(
        "tptp",
        None,
        f"{SLOT}\n% control\n",
        "%$ set options",
        "% note about set",
        KEPT_AS_LOAD_BEARING,
    ),
    "Metamath command": Sample(
        "metamath",
        None,
        f"{SLOT}\n$( control $)\n",
        "$( $t htmldef \"x\" as \"x\"; $)",
        "$( note about $t $)",
        KEPT_AS_LOAD_BEARING,
    ),
    "PVS proof": Sample(
        "pvs",
        None,
        f"{SLOT}\n% control\n",
        "%|- example: PROOF (grind) QED",
        "% note about example",
        KEPT_AS_LOAD_BEARING,
    ),
    "SMT-LIB test": Sample(
        "smtlib",
        None,
        f"{SLOT}\n; control\n",
        "; EXPECT: sat",
        "; a note about EXPECT",
        KEPT_AS_LOAD_BEARING,
    ),
    "TLA+ annotation": Sample(
        "tla",
        None,
        f"{SLOT}\n\\* control\n",
        "\\* @type: Int;",
        "\\* note about type",
        KEPT_AS_LOAD_BEARING,
    ),
    "PlusCal": Sample(
        "tla",
        None,
        f"{SLOT}\n\\* control\n",
        "(* --algorithm Example begin skip; end algorithm; *)",
        "(* note about algorithm *)",
        KEPT_AS_LOAD_BEARING,
    ),
    "TLA+ translation": Sample(
        "tla",
        None,
        f"{SLOT}\n\\* control\n",
        "\\* BEGIN TRANSLATION",
        "\\* note about BEGIN TRANSLATION",
        KEPT_AS_LOAD_BEARING,
    ),
    "#line": Sample(
        "sml",
        None,
        f"{SLOT}\n(* control *)\n",
        "(*#line 20.1 \"file.sml\"*)",
        "(* note about line *)",
        KEPT_AS_LOAD_BEARING,
    ),
    "Isabelle document": Sample(
        "isabelle",
        None,
        f"{SLOT}\n(* control *)\n",
        "(*<*)",
        "(* plain *)",
        KEPT_AS_LOAD_BEARING,
    ),
    "Rocq printing": Sample(
        "rocq",
        None,
        f"{SLOT}\nCheck nat. (* control *)\n",
        "(** printing nat #Number# *)",
        "(* printing nat #Number# *)",
        KEPT_AS_LOAD_BEARING,
    ),
    "Rocq visibility": Sample(
        "rocq",
        None,
        f"{SLOT}\n(* control *)\n",
        "(* begin hide *)",
        "(* a note about begin hide *)",
        KEPT_AS_LOAD_BEARING,
    ),
    "proof test": Sample(
        "lean",
        None,
        f"{SLOT}\n-- control\n",
        "-- RUN: lean %s",
        "-- note about RUN",
        KEPT_AS_LOAD_BEARING,
    ),
    "#guard_msgs": Sample(
        "lean",
        None,
        f"{SLOT}\n#guard_msgs in\n#eval 2\n-- control\n",
        "/-- info: 2 -/",
        "/- expected info -/",
        KEPT_AS_LOAD_BEARING,
    ),
    "zizmor:": Sample(
        "yaml",
        None,
        f"{SLOT}\n# control\n",
        "# zizmor: ignore[artipacked]",
        "# note about zizmor: ignore[artipacked]",
        KEPT_AS_DIRECTIVE,
    ),
    "{-@": Sample(
        "haskell",
        None,
        f"{SLOT}\n-- control\n",
        "{-@ measure size @-}",
        "{- note about measure -}",
        KEPT_AS_LOAD_BEARING,
    ),
    "JML": Sample(
        "java",
        None,
        f"{SLOT}\n// control\n",
        "/*@ ensures true; @*/",
        "/* note about ensures */",
        KEPT_AS_LOAD_BEARING,
    ),
    "ACSL": Sample(
        "c",
        None,
        f"{SLOT}\n// control\n",
        "//@ requires n > 0;",
        "// note about requires",
        KEPT_AS_LOAD_BEARING,
    ),
    "shebang": Sample(
        "shell",
        None,
        f"{SLOT}\n# control\n",
        "#!/bin/sh",
        "# !/bin/shish note",
        KEPT_AS_PREAMBLE,
    ),
    "encoding": Sample(
        "python",
        None,
        f"{SLOT}\n# control\n",
        "# -*- coding: utf-8 -*-",
        "# -*- codingish: utf-8 -*-",
        KEPT_AS_PREAMBLE,
    ),
    "cgo export": Sample(
        "go",
        None,
        f'package p\nimport "C"\n{SLOT}\n// control\n',
        "//export F\nfunc F() {}",
        "//export F\n\nfunc F() {}",
        KEPT_AS_LOAD_BEARING,
    ),
    "cgo attachment": Sample(
        "go",
        None,
        f"package p\n{SLOT}\n// control\n",
        '// int f(void);\nimport "C"',
        '// int f(void);\nimport "fmt"',
        KEPT_AS_LOAD_BEARING,
    ),
    "go:": Sample(
        "go",
        None,
        f"{SLOT}\n// control\n",
        "//go:build linux",
        "// a note about go:build linux",
        KEPT_AS_LOAD_BEARING,
    ),
    "+build": Sample(
        "go",
        None,
        f"{SLOT}\n// control\n",
        "// +build linux",
        "// a note about +build linux",
        KEPT_AS_LOAD_BEARING,
    ),
    "triple-slash-reference": Sample(
        "typescript",
        None,
        f"{SLOT}\n// control\n",
        '/// <reference path="types.d.ts" />',
        '// <reference path="types.d.ts" />',
        KEPT_AS_LOAD_BEARING,
    ),
    "sourceMappingURL": Sample(
        "javascript",
        None,
        f"{SLOT}\n// control\n",
        "//# sourceMappingURL=bundle.js.map",
        f"//# sourceMappingURL{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "sourceURL": Sample(
        "javascript",
        None,
        f"{SLOT}\n// control\n",
        "//# sourceURL=bundle.js",
        f"//# sourceURL{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "#__PURE__": Sample(
        "javascript",
        None,
        f"const value = {SLOT} factory();\n// control\n",
        "/*#__PURE__*/",
        "/* a note about #__PURE__ elsewhere */",
        KEPT_AS_LOAD_BEARING,
    ),
    "@__PURE__": Sample(
        "javascript",
        None,
        f"const value = {SLOT} factory();\n// control\n",
        "/*@__PURE__*/",
        "/* a note about @__PURE__ elsewhere */",
        KEPT_AS_LOAD_BEARING,
    ),
    "#__NO_SIDE_EFFECTS__": Sample(
        "javascript",
        None,
        f"{SLOT}\nexport function f() {{}}\n// control\n",
        "/*#__NO_SIDE_EFFECTS__*/",
        "/* a note about #__NO_SIDE_EFFECTS__ elsewhere */",
        KEPT_AS_LOAD_BEARING,
    ),
    "webpack": Sample(
        "javascript",
        None,
        f'const m = import({SLOT} "./m");\n// control\n',
        '/* webpackChunkName: "x" */',
        '/* webpackChunkName "x" */',
        KEPT_AS_LOAD_BEARING,
    ),
    "vite-ignore": Sample(
        "javascript",
        None,
        f"const m = import({SLOT} url);\n// control\n",
        "/* @vite-ignore */",
        "/* @vite-ignoreish */",
        KEPT_AS_LOAD_BEARING,
    ),
    "lint-and-formatter": Sample(
        "javascript",
        None,
        f"{SLOT}\n// control\n",
        "// eslint-disable-next-line no-eval",
        "// a note about eslint-disable-next-line",
        KEPT_AS_DIRECTIVE,
    ),
    "gitleaks:allow": Sample(
        "go",
        None,
        f"const value = 7 {SLOT}\n// control\n",
        "//gitleaks:allow",
        "//gitleaks:alloy",
        KEPT_AS_DIRECTIVE,
    ),
    "biome-ignore": Sample(
        "typescript",
        None,
        f"{SLOT}\n// control\n",
        "// biome-ignore lint/suspicious/noExplicitAny: external data",
        "// biome-ignoreish lint: ordinary prose",
        KEPT_AS_DIRECTIVE,
    ),
    "biome-ignore-all": Sample(
        "javascript",
        None,
        f"{SLOT}\n// control\n",
        "// biome-ignore-all lint: fixture",
        "// biome-ignore-alligator lint: ordinary prose",
        KEPT_AS_DIRECTIVE,
    ),
    "biome-ignore-start": Sample(
        "css",
        None,
        f"{SLOT}\n/* control */\n",
        "/* biome-ignore-start lint: fixture */",
        "/* biome-ignore-started lint: ordinary prose */",
        KEPT_AS_DIRECTIVE,
    ),
    "biome-ignore-end": Sample(
        "jsonc",
        None,
        f"{SLOT}\n// control\n",
        "// biome-ignore-end lint: fixture",
        "// biome-ignore-ending lint: ordinary prose",
        KEPT_AS_DIRECTIVE,
    ),
    "type-checker": Sample(
        "python",
        None,
        f"value = 1  {SLOT}\n# control\n",
        "# type: ignore",
        "# typeish: ignore",
        KEPT_AS_DIRECTIVE,
    ),
    "optimizer-hint": Sample(
        "sql",
        "oracle",
        f"select {SLOT} 1 from dual; -- control\n",
        "/*+ index(t) */",
        "/* + index(t) */",
        KEPT_AS_LOAD_BEARING,
    ),
    "version-comment": Sample(
        "sql",
        "mysql",
        f"{SLOT} -- control\n",
        "/*!40101 SET NAMES utf8 */",
        "/* !40101 SET NAMES utf8 */",
        KEPT_AS_LOAD_BEARING,
    ),
    "syntax=": Sample(
        "shell",
        None,
        f"{SLOT}\n# control\n",
        "# syntax=docker/dockerfile:1",
        "# a note about syntax=docker/dockerfile:1",
        KEPT_AS_LOAD_BEARING,
    ),
    "MISE": Sample(
        "shell",
        None,
        f"{SLOT}\n# control\n",
        '#MISE description="Audit the signing posture"',
        "# mise installs the runtime this task needs",
        KEPT_AS_LOAD_BEARING,
    ),
    "USAGE": Sample(
        "javascript",
        None,
        f"{SLOT}\n// control\n",
        '//USAGE flag "--fix" help="Repair what the audit finds"',
        "// Usage: node audit.js [--fix]",
        KEPT_AS_LOAD_BEARING,
    ),
    "hadolint": Sample(
        "shell",
        None,
        f"{SLOT}\n# control\n",
        "# hadolint ignore=DL3018",
        f"# hadolint{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    ":schema": Sample(
        "toml",
        None,
        f"{SLOT}\n# control\n",
        "#:schema https://example.test/pyproject.json",
        f"#:schema{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "taplo:": Sample(
        "toml",
        None,
        f"{SLOT}\n# control\n",
        "# taplo: array_auto_expand = false",
        "# a note about taplo: array_auto_expand",
        KEPT_AS_DIRECTIVE,
    ),
    "---@diagnostic": Sample(
        "lua",
        None,
        f"{SLOT}\n-- control\n",
        "---@diagnostic disable-next-line: undefined-global",
        "-- a note about ---@diagnostic disable-next-line",
        KEPT_AS_DIRECTIVE,
    ),
    "luacheck:": Sample(
        "lua",
        None,
        f"{SLOT}\n-- control\n",
        "-- luacheck: ignore 212",
        f"-- luacheck{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "selene:": Sample(
        "lua",
        None,
        f"{SLOT}\n-- control\n",
        "-- selene: allow(unused_variable)",
        f"-- selene{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "stylua:": Sample(
        "lua",
        None,
        f"{SLOT}\n-- control\n",
        "-- stylua: ignore",
        f"-- stylua{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "luacov:": Sample(
        "lua",
        None,
        f"{SLOT}\n-- control\n",
        "-- luacov: disable",
        f"-- luacov{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "yaml-language-server:": Sample(
        "yaml",
        None,
        f"{SLOT}\n# control\n",
        "# yaml-language-server: $schema=https://example.test/schema.json",
        "# a note about yaml-language-server: $schema",
        KEPT_AS_DIRECTIVE,
    ),
    "yamllint": Sample(
        "yaml",
        None,
        f"{SLOT}\n# control\n",
        "# yamllint disable-line rule:line-length",
        f"# yamllint{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "renovate:": Sample(
        "yaml",
        None,
        f"{SLOT}\n# control\n",
        "# renovate: datasource=docker depName=alpine",
        "# a note about renovate: datasource",
        KEPT_AS_DIRECTIVE,
    ),
    "github-action-ref": Sample(
        "yaml",
        None,
        (
            "  - uses: owner/repo@3d3c42e5aac5ba805825da76410c181273ba90b1 "
            f"{SLOT}\n# control\n"
        ),
        "# v2",
        "# a note about v2",
        KEPT_AS_DIRECTIVE,
    ),
    "checkov:skip": Sample(
        "yaml",
        None,
        f"{SLOT}\n# control\n",
        "# checkov:skip=CKV_AWS_20:public by design",
        "# a note about checkov:skip=CKV_AWS_20",
        KEPT_AS_DIRECTIVE,
    ),
    "trivy:ignore": Sample(
        "yaml",
        None,
        f"{SLOT}\n# control\n",
        "# trivy:ignore:AVD-AWS-0089",
        "# a note about trivy:ignore:AVD-AWS-0089",
        KEPT_AS_DIRECTIVE,
    ),
    "nosec": Sample(
        "yaml",
        None,
        f"{SLOT}\n# control\n",
        "# nosec",
        f"# nosec{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "kics-scan": Sample(
        "yaml",
        None,
        f"{SLOT}\n# control\n",
        "# kics-scan ignore-line",
        f"# kics-scan{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "phpcs:": Sample(
        "php",
        None,
        f"<?php\n{SLOT}\n// control\n",
        "// phpcs:ignore Squiz.Commenting.FunctionComment",
        f"// phpcs{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "@phpstan-ignore": Sample(
        "php",
        None,
        f"<?php\n{SLOT}\n// control\n",
        "// @phpstan-ignore-next-line",
        "// a note about @phpstan-ignore-next-line",
        KEPT_AS_DIRECTIVE,
    ),
    "@psalm-suppress": Sample(
        "php",
        None,
        f"<?php\n{SLOT}\n// control\n",
        "/** @psalm-suppress InvalidReturnType */",
        f"/* @psalm-suppress{NEGATIVE_SUFFIX} */",
        KEPT_AS_DIRECTIVE,
    ),
    "@codeCoverageIgnore": Sample(
        "php",
        None,
        f"<?php\n{SLOT}\n// control\n",
        "// @codeCoverageIgnoreStart",
        "// a note about @codeCoverageIgnoreStart",
        KEPT_AS_DIRECTIVE,
    ),
    "frozen_string_literal:": Sample(
        "ruby",
        None,
        f"{SLOT}\n# control\n",
        "# frozen_string_literal: true",
        f"# frozen_string_literal{NEGATIVE_SUFFIX}",
        KEPT_AS_LOAD_BEARING,
    ),
    "warn_indent:": Sample(
        "ruby",
        None,
        f"{SLOT}\n# control\n",
        "# warn_indent: true",
        f"# warn_indent{NEGATIVE_SUFFIX}",
        KEPT_AS_LOAD_BEARING,
    ),
    "shareable_constant_value:": Sample(
        "ruby",
        None,
        f"{SLOT}\n# control\n",
        "# shareable_constant_value: literal",
        f"# shareable_constant_value{NEGATIVE_SUFFIX}",
        KEPT_AS_LOAD_BEARING,
    ),
    "rubocop:": Sample(
        "ruby",
        None,
        f"{SLOT}\n# control\n",
        "# rubocop:disable Style/Documentation",
        "# a note about rubocop:disable Style/Documentation",
        KEPT_AS_DIRECTIVE,
    ),
    "standard:": Sample(
        "ruby",
        None,
        f"{SLOT}\n# control\n",
        "# standard:disable Style/StringLiterals",
        "# a note about standard:disable Style/StringLiterals",
        KEPT_AS_DIRECTIVE,
    ),
    "typed:": Sample(
        "ruby",
        None,
        f"{SLOT}\n# control\n",
        "# typed: strict",
        "# a note about typed: strict",
        KEPT_AS_DIRECTIVE,
    ),
    "zig fmt:": Sample(
        "zig",
        None,
        f"{SLOT}\n// control\n",
        "// zig fmt: off",
        f"// zig fmt: off{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "styler:": Sample(
        "r",
        None,
        f"{SLOT}\n# control\n",
        "# styler: off",
        "# a note about styler: off",
        KEPT_AS_DIRECTIVE,
    ),
    "nocov": Sample(
        "r",
        None,
        f"{SLOT}\n# control\n",
        "# nocov start",
        f"# nocov{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "@dart": Sample(
        "dart",
        None,
        f"{SLOT}\n// control\n",
        "// @dart = 2.12",
        f"// @dart{NEGATIVE_SUFFIX}",
        KEPT_AS_LOAD_BEARING,
    ),
    "dart format": Sample(
        "dart",
        None,
        f"{SLOT}\n// control\n",
        "// dart format off",
        f"// dart format off{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "ignore:": Sample(
        "dart",
        None,
        f"{SLOT}\n// control\n",
        "// ignore: unused_local_variable",
        "// a note about ignore: unused_local_variable",
        KEPT_AS_DIRECTIVE,
    ),
    "ignore_for_file:": Sample(
        "dart",
        None,
        f"{SLOT}\n// control\n",
        "// ignore_for_file: unused_import",
        "// a note about ignore_for_file: unused_import",
        KEPT_AS_DIRECTIVE,
    ),
    "{-#": Sample(
        "haskell",
        None,
        f"{SLOT}\n-- control\n",
        "{-# LANGUAGE LambdaCase #-}",
        "{- # LANGUAGE LambdaCase #-}",
        KEPT_AS_LOAD_BEARING,
    ),
    "Dune OCaml script": Sample(
        "dune",
        None,
        f"{SLOT}\nlet () = (); () (* control *)\n",
        "(* -*- tuareg -*- *)",
        "; -*- tuareg -*-",
        KEPT_AS_LOAD_BEARING,
    ),
    "GHC line marker": Sample(
        "haskell",
        None,
        f"x = 1\n{SLOT}\ny = x -- control\n",
        '{-\n#line 42 "Source.hs"\n-}',
        '{-\n #line 42 "Source.hs"\n-}',
        KEPT_AS_LOAD_BEARING,
    ),
    "cabal:": Sample(
        "haskell",
        None,
        f"{SLOT}\n-- control\n",
        "{- cabal: build-depends: base -}",
        "{- cabal notes -}",
        KEPT_AS_LOAD_BEARING,
    ),
    "project:": Sample(
        "haskell",
        None,
        f"{SLOT}\n-- control\n",
        "{- project: packages: . -}",
        "{- projected -}",
        KEPT_AS_LOAD_BEARING,
    ),
    "stack": Sample(
        "haskell",
        None,
        f"{SLOT}\n-- control\n",
        "-- stack script --snapshot lts-22.0",
        "-- stacked values",
        KEPT_AS_LOAD_BEARING,
    ),
    "swift-tools-version:": Sample(
        "swift",
        None,
        f"{SLOT}\n// control\n",
        "// swift-tools-version:5.9",
        "// a note about swift-tools-version:5.9",
        KEPT_AS_LOAD_BEARING,
    ),
    "swiftlint:": Sample(
        "swift",
        None,
        f"{SLOT}\n// control\n",
        "// swiftlint:disable force_cast",
        "// a note about swiftlint:disable force_cast",
        KEPT_AS_DIRECTIVE,
    ),
    "swiftformat:": Sample(
        "swift",
        None,
        f"{SLOT}\n// control\n",
        "// swiftformat:disable redundantSelf",
        "// a note about swiftformat:disable redundantSelf",
        KEPT_AS_DIRECTIVE,
    ),
    "swift-format-ignore": Sample(
        "swift",
        None,
        f"{SLOT}\nlet control = 1 // control\n",
        "// swift-format-ignore",
        f"// swift-format-ignore{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "<auto-generated": Sample(
        "csharp",
        None,
        f"{SLOT}\n// control\n",
        "// <auto-generated/>",
        "// a note about auto-generated code",
        KEPT_AS_DIRECTIVE,
    ),
    "ReSharper": Sample(
        "csharp",
        None,
        f"{SLOT}\n// control\n",
        "// ReSharper disable once UnusedMember.Local",
        "// a note about ReSharper disable once",
        KEPT_AS_DIRECTIVE,
    ),

    "$non-nls": Sample(
        "java",
        None,
        f"{SLOT}\n// control\n",
        "//$NON-NLS-1$",
        "// a note about $NON-NLS-1$",
        KEPT_AS_DIRECTIVE,
    ),
    "checkstyle:": Sample(
        "java",
        None,
        f"{SLOT}\n// control\n",
        "// CHECKSTYLE:OFF",
        "// checkstyle is configured in the build file",
        KEPT_AS_DIRECTIVE,
    ),
    "nosonar": Sample(
        "java",
        None,
        f"{SLOT}\n// control\n",
        "// NOSONAR the cast is checked above",
        "// nosonarqube is what the product is called",
        KEPT_AS_DIRECTIVE,
    ),
    "formatter:": Sample(
        "java",
        None,
        f"{SLOT}\n// control\n",
        "// @formatter:off",
        "// formatters are configured elsewhere",
        KEPT_AS_DIRECTIVE,
    ),

    "pylint:": Sample(
        "python",
        None,
        f"{SLOT}\n# control\n",
        "# pylint: disable=invalid-name",
        "# pylint is run in the pipeline",
        KEPT_AS_DIRECTIVE,
    ),
    "pragma:": Sample(
        "python",
        None,
        f"{SLOT}\n# control\n",
        "# pragma: no cover",
        "# pragmatism about naming",
        KEPT_AS_DIRECTIVE,
    ),

    "no critic": Sample(
        "perl",
        None,
        f"{SLOT}\n# control\n",
        "## no critic (ProhibitMagicNumbers)",
        "# no criticism intended",
        KEPT_AS_DIRECTIVE,
    ),
    "use critic": Sample(
        "perl",
        None,
        f"{SLOT}\n# control\n",
        "## use critic",
        "# use critical thinking",
        KEPT_AS_DIRECTIVE,
    ),

    "cppcheck-suppress": Sample(
        "c",
        None,
        f"{SLOT}\n// control\n",
        "// cppcheck-suppress nullPointer",
        "// a note about cppcheck-suppress",
        KEPT_AS_DIRECTIVE,
    ),
    ("lint:ignore", "go"): Sample(
        "go",
        None,
        f"{SLOT}\n// control\n",
        "//lint:ignore SA1000 the pattern is checked",
        "// lint: we should add one",
        KEPT_AS_DIRECTIVE,
    ),
    "format:": Sample(
        "scala",
        None,
        f"{SLOT}\n// control\n",
        "// format: off",
        "// format: off for now",
        KEPT_AS_DIRECTIVE,
    ),
    "csharpier-ignore": Sample(
        "csharp",
        None,
        f"{SLOT}\nvar control = 1; // control\n",
        "// csharpier-ignore",
        f"// csharpier-ignore{NEGATIVE_SUFFIX}",
        KEPT_AS_DIRECTIVE,
    ),
    "//> using": Sample(
        "scala",
        None,
        f"{SLOT}\n// control\n",
        "//> using scala \"3.3.0\"",
        "// a note about //> using scala",
        KEPT_AS_LOAD_BEARING,
    ),
    "@schema": Sample(
        "yaml",
        None,
        f"{SLOT}\n# control\n",
        "# @schema type: string",
        "# a note about @schema type",
        KEPT_AS_DIRECTIVE,
    ),
}


def protected_names() -> tuple[list[str], list[str]]:
    with DIRECTIVES.open("rb") as stream:
        table = tomllib.load(stream)
    tiers = []
    for key in ("protected", "load_bearing"):
        names = table.get(key)
        if not isinstance(names, list) or not names:
            raise SystemExit(f"{DIRECTIVES.relative_to(ROOT)} lists nothing under `{key}`")
        tiers.append(names)
    return tiers[0], tiers[1]


def check_language_survey(binary: pathlib.Path, failures: list[str]) -> None:
    with DIRECTIVES.open("rb") as stream:
        table = tomllib.load(stream)

    listing = subprocess.run(
        [str(binary), "languages"],
        capture_output=True,
        check=True,
        text=True,
        cwd=ISOLATED["HOME"],
        env=ISOLATED,
    ).stdout.splitlines()
    languages = {line.split("\t", 1)[0] for line in listing[1:] if line.strip()}
    protected, load_bearing = protected_names()

    for key, tier, label in (
        ("load_bearing_by_language", load_bearing, "load-bearing tier"),
        ("protected_by_language", protected, "tool tier"),
    ):
        survey = table.get(key)
        if not isinstance(survey, dict):
            failures.append(f"{DIRECTIVES.relative_to(ROOT)} has no `[{key}]` table")
            continue
        for language in sorted(languages - set(survey)):
            failures.append(
                f"`{language}` is a built-in language but {DIRECTIVES.relative_to(ROOT)}"
                f" does not say what it holds in the {label}; add it to `[{key}]`,"
                " with an empty list if it holds nothing of its own"
            )
        for language in sorted(set(survey) - languages):
            failures.append(
                f"`{language}` is in `[{key}]` but is not a built-in language"
            )
        for language in sorted(set(survey) & languages):
            for marker in survey[language]:
                if marker not in tier:
                    failures.append(
                        f"`{language}` names `{marker}` in `[{key}]`, but"
                        f" `{key.removesuffix('_by_language')}` does not list it"
                    )


def marker_word(marker: str) -> str:
    match = re.search(r"[A-Za-z_][A-Za-z_0-9-]*", marker)
    return match.group() if match else ""


def scan(
    binary: pathlib.Path, sample: Sample, comment: str, policy: str | None = None
) -> list[dict[str, Any]]:
    arguments = [str(binary), "scan", "--format", "json", "--language", sample.language]
    if policy is not None:
        arguments += ["--policy", policy]
    if sample.dialect is not None:
        arguments += ["--dialect", sample.dialect]
    completed = subprocess.run(
        arguments + ["-"],
        input=sample.source(comment),
        check=True,
        capture_output=True,
        cwd=ISOLATED["HOME"],
        env=ISOLATED,
    )
    return scan_report(completed.stdout)


def check_sample(binary: pathlib.Path, key: SampleKey, failures: list[str]) -> None:
    sample = SAMPLES[key]
    name = key
    if isinstance(key, tuple):
        name, language = key
        if sample.language != language:
            failures.append(f"{key} uses a sample for {sample.language}")
            return
    where = f"`{name}` ({sample.language})"
    word = marker_word(sample.marker)
    if word and word.lower() not in sample.near_miss.lower():
        failures.append(
            f"{where}: the near-miss `{sample.near_miss}` keeps no word of"
            f" `{sample.marker}`, so it tests nothing about that marker"
        )
    comments = scan(binary, sample, sample.marker)
    if len(comments) != 2:
        failures.append(
            f"{where}: {len(comments)} comments found, expected 2:"
            f" {sample.source(sample.marker)!r}"
        )
        return
    protected, control = comments
    disposition = protected["disposition"]
    if disposition.get("action") != "keep":
        failures.append(f"{where}: `{sample.marker}` is {disposition}, expected a keep")
    elif disposition.get("reason") != sample.reason:
        failures.append(
            f"{where}: kept as {disposition.get('reason')!r}, expected {sample.reason!r}"
        )
    if control["disposition"].get("action") != "remove":
        failures.append(
            f"{where}: the ordinary comment beside it was kept too,"
            " so the run protected the file rather than the marker"
        )
    near_miss = scan(binary, sample, sample.near_miss)
    if len(near_miss) != 2:
        failures.append(
            f"{where}: {len(near_miss)} comments found in the near-miss, expected 2:"
            f" {sample.source(sample.near_miss)!r}"
        )
        return
    if near_miss[0]["disposition"].get("action") != "remove":
        failures.append(
            f"{where}: `{sample.near_miss}` was kept in the marker's own place,"
            " so the marker is matched loosely enough to protect a comment that"
            " is only about it"
        )
    check_policy_all(binary, sample, where, failures)


def check_policy_all(
    binary: pathlib.Path, sample: Sample, where: str, failures: list[str]
) -> None:
    comments = scan(binary, sample, sample.marker, policy="all")
    if len(comments) != 2:
        failures.append(
            f"{where}: {len(comments)} comments found under --policy all, expected 2"
        )
        return
    action = comments[0]["disposition"].get("action")
    if sample.reason in (KEPT_AS_LOAD_BEARING, KEPT_AS_PREAMBLE):
        if action != "keep":
            failures.append(
                f"{where}: `{sample.marker}` is {sample.reason} and --policy all"
                f" {action}s it; the language or its build reads that comment, so"
                " a run that took it would change the code rather than a report"
                " about it"
            )
    elif action != "remove":
        failures.append(
            f"{where}: `{sample.marker}` is in the tool tier and --policy all"
            f" {action}s it; `all` promised to take every comment a tool merely"
            " reads, and a marker it holds back belongs under `load_bearing`"
        )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary",
        type=pathlib.Path,
        default=(ROOT / "rust/target/debug/ocomment").with_suffix(".exe" if os.name == "nt" else ""),
    )
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file():
        parser.error(f"CLI binary does not exist: {binary}")

    with DIRECTIVES.open("rb") as stream:
        table = tomllib.load(stream)
    tool_tier = sample_keys(table, "protected", SAMPLES)
    load_bearing = sample_keys(table, "load_bearing", SAMPLES)
    names = tool_tier + load_bearing
    failures: list[str] = []
    for name in sorted(set(names) - set(SAMPLES), key=str):
        failures.append(
            f"`{name}` is protected by {DIRECTIVES.relative_to(ROOT)}"
            f" and has no sample; add one to {pathlib.Path(__file__).name}"
        )
    for name in sorted(set(SAMPLES) - set(names), key=str):
        failures.append(
            f"`{name}` has a sample but {DIRECTIVES.relative_to(ROOT)} does not protect it"
        )
    for name in sorted(set(load_bearing) & set(SAMPLES), key=str):
        if SAMPLES[name].reason != KEPT_AS_LOAD_BEARING:
            failures.append(
                f"`{name}` is under `load_bearing` in {DIRECTIVES.relative_to(ROOT)}"
                f" but its sample expects {SAMPLES[name].reason!r}"
            )
    for name in sorted(set(tool_tier) & set(SAMPLES), key=str):
        if SAMPLES[name].reason == KEPT_AS_LOAD_BEARING:
            failures.append(
                f"`{name}` expects {KEPT_AS_LOAD_BEARING!r} but"
                f" {DIRECTIVES.relative_to(ROOT)} files it under `protected`"
            )
    for name in names:
        if name in SAMPLES:
            check_sample(binary, name, failures)
    check_language_survey(binary, failures)

    if failures:
        print("\n".join(failures))
        return 1
    print(
        f"{len(names)} directive samples from spec/directives.toml are recognised"
        f" ({len(load_bearing)} of them load-bearing and out of reach of"
        " --policy all), and none of them protects the near-miss written in its"
        " place"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
