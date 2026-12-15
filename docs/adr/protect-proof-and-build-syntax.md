---
date: 2026-12-13
---

# Protect proof and build syntax during comment edits

## Status

Proposed.

## Context

[Lean](https://lean-lang.org/doc/reference/latest/Source-Files-and-Modules/) treats documentation as syntax.
[PlusCal](https://lamport.azurewebsites.net/tla/p-manual.pdf) embeds algorithms in `TLA+` comments.
[Dockerfile](https://docs.docker.com/reference/dockerfile/) instructions can include literal hashes.
A shell scan can truncate an instruction.

## Decision

Write independent Rust and OCaml scanners.
Check language exclusions before plugins.
Apply language policies to plugin spans.
Preserve shell exclusions for [existing build filenames](../languages.md#layout-and-migration).
Protect required directives, including partial overlaps with plugin spans.
Use native layout for matching spans and preserve prose outside literate code.
Refuse edits when a literal or region has no established end.

## Alternatives

Reuse scanners for equivalent syntax.
Delimiter profiles lack recipe state and computed terminators.
Compiler subprocesses require I/O and installed toolchains.

## Consequences

Explicit language settings, project profiles and configured plugin routes precede detection in that order.
Language variants affect exhaustive Rust matches and generated command help.
Stateful scans may restart.
Checking plugin spans can require a second scan.
Revisit the design if tokenization needs project context.

## Confirmation

Check recorded outputs and compare full and incremental scans.
Test the CLI, Git index, and language server.
Check edits with compilers and build tools.
