---
date: 2026-12-16
---

# Report Rust summary splits that need a decision

## Status

Proposed.

## Context

[Rustdoc](https://doc.rust-lang.org/rustdoc/how-to-write-documentation.html) uses the first paragraph as a summary.
[Clippy in Rust 1.100.1](https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/doc/too_long_first_doc_paragraph.rs) can reject a summary when a formatter splits one physical line into two.
A blank line would change the paragraph structure.

## Decision

Preserve a Rust documentation summary if sentence wrapping would split a line longer than 200 characters.
Warn only when the documentation limit permits the split across the whole run.
Use the source text after the comment marker as a conservative estimate.
Count Unicode characters.
Leave the paragraph boundary to the writer.
Keep short summaries and later paragraphs eligible for wrapping.

## Alternatives

Inserting a paragraph break changes the rendered documentation.
Skipping every summary would hide issues and prevent safe edits.
An external Clippy process would require a complete Rust project.

## Consequences

The scanner can flag markup and private items that Clippy excludes.
Report the need for a decision without predicting a compiler result.
Revisit the threshold when the pinned Rust toolchain changes.

## Confirmation

Test the 200-character boundary with the pinned Clippy version.
Check the resulting bytes, warning, and exit status through both implementations and the CLI.
