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
Share quote and delimiter rules within each implementation.
Check language exclusions before invoking plugins so an extension route cannot restore edits to excluded files.
Keep semantic directives under load-bearing protection.
Preserve columns where layout determines the parse and protect text outside literate code.
Refuse edits when a literal or region has no established end.

## Alternatives

Reuse existing scanners for equivalent syntax, including YAML workflows.
Delimiter profiles lack recipe state and computed terminators.
Compiler subprocesses require I/O and installed toolchains.

## Consequences

Explicit language settings, project profiles and configured plugin routes precede detection in that order.
Language variants affect exhaustive Rust matches and generated command help.
Stateful scans may restart from the beginning.
Revisit the design if tokenization needs project context.

## Confirmation

Compare scanners with recorded expectations and incremental scans with full scans.
Exercise detection and edits through the CLI, Git index, and language server.
Validate representative edited files with the corresponding compilers and build tools.
