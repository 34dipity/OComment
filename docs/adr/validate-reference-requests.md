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
Match the [Rust decoder](https://docs.rs/serde_json/latest/src/serde_json/de.rs.html) limit of 127 nested containers.
Reject a malformed line with a null ID and continue.

## Alternatives

Keeping the parser defaults leaves duplicate keys ambiguous.
[Jsonm](https://erratique.ch/software/jsonm/doc/Jsonm/index.html) checks syntax but reads numbers as floats.
Keep Yojson for exact integers and check Rust maps during deserialization.

## Consequences

Both drivers may read the input twice.
Rust echoes the validated ID with [RawValue](https://docs.rs/serde_json/latest/serde_json/value/struct.RawValue.html) to preserve large integers.
Only the OCaml reference executable requires Jsonm.
Revisit the choice when one decoder can check the syntax and preserve integers.

## Confirmation

Follow each invalid request with a valid one.
Check distinct replies, large integer IDs, escaped keys, and nested objects.
Compare both drivers on the shared fixtures.
