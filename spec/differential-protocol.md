# Differential protocol

The Rust driver and `ocomment-ref` read one UTF-8 [JSON](https://www.rfc-editor.org/rfc/rfc8259) object per nonblank line.
The drivers skip empty lines and lines containing only spaces, tabs, or carriage returns.
Use distinct names in each object, including objects nested inside a request ID.
Compare names after decoding escapes, so `"id"` and `"\u0069d"` are the same name.
Strings must contain only Unicode scalar values.
Numbers must fit the finite range of binary64.
A request may contain at most 127 nested arrays and objects, including the request object.
A violation makes the line malformed.

Each request requires `id`, `operation`, `language`, and `source_base64`.
The drivers copy the JSON value of `id` into the reply.
Integer IDs keep their exact value even outside the 64-bit range.
An explicit `null` is valid.
A missing `id` is an error.

The optional `options` object defaults to policy `conservative` and layout `lines`.
Use a string for each policy, dialect, layout, and comment kind.
Use JSON booleans for the two force flags.
The drivers reject unknown fields, malformed options, and fields for a different operation.

## Operations

Use `scan` for a report or `transform` for a report and edits.
Both operations use only the common request fields.
The corresponding profile operations, `scan-profile` and `transform-profile`, require a declarative `profile` object.

For `transform-spans`, include a `spans` array.
Each entry needs `start`, `end`, and `kind`.
For `apply_edits`, include an `edits` array.
Each entry needs `replacement_base64` and a `span` object with `start` and `end`.
Order comments and edits by start offset and then by end offset.
Offsets count bytes and exclude the byte at `end`.

Binary fields use canonical [RFC 4648 Base64](https://www.rfc-editor.org/rfc/rfc4648#section-4) with padding.
Drivers reject whitespace, nonzero pad bits, and data after padding, including `YQ==Yg==`.

## Replies

Each driver replies once per request in input order and continues after a refusal.
Each reply contains `id` and either an `ok` object or an `error` string.
For a malformed JSON line or a missing request ID, the error reply uses `null` as the ID.
Invalid UTF-8 makes a request line malformed.
Base64 fields can still carry arbitrary source bytes.

The comparison checks JSON types, values, and array order.
Object key order has no effect.
The checks cover comment spans, classifications, dispositions, diagnostics, edits, output bytes, and source map segments.
The `kept_by_regex` field records a comment that a regular expression protects as part of a block.
Its `index` identifies the pattern in `keep_regex`, counting from zero.
Its `pattern` contains the configured text.

## Checking support for documentation limits

Build both drivers from the same revision that supports `options.allow.max_doc_lines`.
An earlier OCaml driver can return `ok` with the expected `id` while ignoring the limit.

When the driver revision is unknown, send the following request before relying on a documentation limit.

```json
{"id":"docs","operation":"transform","language":"rust","source_base64":"Ly8vIEEuCi8vLyBCLgpmbiBmKCkge30K","options":{"policy":"conservative","layout":"lines","allow":{"max_doc_lines":1}}}
```

Require a reply with `id` equal to `docs` and `ok.output_base64` equal to `CgpmbiBmKCkge30K`.
The output preserves the two line feeds and the function after removing both documentation lines.
Reject the driver if the probe fails.

## Where the requests come from

The version 1 cases in `spec/fixtures/v1/*.json` supply the inputs and expected results for both implementations.
The Python runner in `tools/differential.py` copies each case ID and language into the request.
It defaults the operation to `transform`, places the case dialect in `options.dialect`, and converts the source to `source_base64`.
It passes through the operation fields and omits `note` and `expect`.

The runner compares the replies from both drivers.
The agreed result must match `expect`.
The Rust tests in `rust/ocomment-core/tests/spec_fixtures.rs` check the recorded results independently.
See the [shared fixtures guide](fixtures/README.md) for the schema and recording procedure.
