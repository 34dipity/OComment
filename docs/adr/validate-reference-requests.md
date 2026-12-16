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
Keep Yojson for exact integers.
Rust's `RawValue` rejects a valid ID whose first key is `$serde_json::private::RawValue`.

## Consequences

Both drivers may read the input twice.
[justjson](https://docs.rs/justjson/0.3.0/justjson/) preserves Rust request entries and number text for the ID.
Only the reference drivers need the extra parsers.
Revisit when a single decoder can check names and preserve exact IDs.

## Confirmation

Follow each invalid request with a valid one.
Check distinct replies, large integer IDs, escaped keys, and nested objects.
Compare both drivers on the shared fixtures.
