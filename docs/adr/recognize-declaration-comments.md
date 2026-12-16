---
date: 2026-12-16
---

# Recognize Go documentation by declaration position

## Status

Proposed.

## Context

[Go documentation](https://go.dev/doc/comment) and local notes share the same markers.
A prefix misses valid documentation.

## Decision

Recognize groups before package, constant, function, method, type, and variable declarations.
Preserve licenses and directives.
Track nesting to exclude function bodies and literals.
Use `max_doc_lines` to limit physical documentation lines across languages.
Ignore removable inline notes.
Keep documentation runs separate across a full line of ordinary comments.

## Alternatives

A parser adds a dependency or a second grammar.
Joining runs across removable lines changed 64 of 2,592 examples on a second pass.
A layout choice must leave policy decisions unchanged.

## Consequences

The conservative policy keeps more Go comments.
The compact layout keeps a line ending when a removal would join separate documentation runs.

## Confirmation

Compare shared cases with Go parser output.
Apply the limit twice.
Compare incremental and full scans after declaration changes.
