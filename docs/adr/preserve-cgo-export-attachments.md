---
date: 2026-12-16
---

# Preserve the attachment of cgo exports

## Status

Proposed.

## Context

[cgo](https://pkg.go.dev/cmd/cgo#hdr-C_references_to_Go) exports a function when its [documentation group](https://go.dev/src/cmd/cgo/ast.go) contains `//export` followed by a space and the function name.
A blank line after the marker breaks the attachment.
The program can then fail to link.

## Decision

Use the [Go declaration scanner](recognize-declaration-comments.md) to recognize the marker before a function.
Protect the marker and any comments between the marker and the function.
Leave earlier prose subject to the configured policy.
Keep the explicit override for protected code.

## Alternatives

Protecting only the marker lets a deletion leave a blank line.
Protecting the entire group would exempt unrelated prose before the marker.

## Consequences

A comment after the marker can survive even when its text has no effect on the build.
Revisit the rule if cgo changes how it selects exports or a layout can remove intervening comments without breaking the attachment.

## Confirmation

Compare the generated C header before and after editing.
Call the exported function from C.
Check a second pass and compare full and incremental scans.
