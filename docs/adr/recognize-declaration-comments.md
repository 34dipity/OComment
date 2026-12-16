---
date: 2026-12-16
---

# Recognize Go documentation by declaration position

## Status

Proposed.

## Context

[Go documentation](https://go.dev/doc/comment) attaches a comment group to a declaration.
Documentation and local notes share the same marker.

## Decision

Recognize groups immediately before package, constant, function, method, type, and variable declarations.
Preserve licenses and directives within the group.
Track lexical nesting to exclude function bodies and literals.
Use an optional `max_doc_lines` limit for documentation runs across languages.
Keep explicit protections and ordinary length limits independent.

## Alternatives

A Go parser can resolve more syntax but would add a runtime dependency or a second grammar.
A prefix rule misses valid documentation.

## Consequences

The conservative policy keeps more Go comments.
Revisit the boundary if valid declarations escape detection.

## Confirmation

Compare shared cases with Go parser output.
Change a declaration under a comment and compare incremental and full scans.
