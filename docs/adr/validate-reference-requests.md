---
date: 2026-12-17
---

# Validate each reference request before scanning

## Status

Proposed.

## Context

Duplicate fields can give the drivers different instructions.
An ID of `1e999` stops the OCaml writer and loses the following replies.

## Decision

Require unique field names at every depth, Unicode scalar values, and finite numbers.
[RFC 8259](https://www.rfc-editor.org/rfc/rfc8259#section-4) recommends unique names.
The [driver protocol](../../spec/differential-protocol.md) requires them.
Reject a malformed line with a null ID and continue.

## Alternatives

Keeping the parser defaults leaves duplicate keys ambiguous.
[Jsonm](https://erratique.ch/software/jsonm/doc/Jsonm/index.html) checks syntax but reads numbers as floats.
Keep Yojson for exact integers and check Rust maps during deserialization.

## Consequences

The OCaml driver reads each line twice.
The extra dependency applies only to the reference executable.
Revisit the choice when one decoder can check the syntax and preserve integers.

## Confirmation

Follow each invalid request with a valid one.
Check distinct replies, large integer IDs, escaped keys, and nested objects.
Compare both drivers on the shared fixtures.
