---
date: 2026-12-14
---

# Batch staged object reads

## Status

Proposed.

## Context

A [382-path check](https://github.com/P4suta/OComment/issues/119) launched 1,530 Git commands.
The CLI needs each file's mode and staged bytes.
Size limits apply before the CLI requests content.

## Decision

Read destination modes and object IDs from [raw diffs](https://git-scm.com/docs/git-diff#_raw_output_format).
Use [batch queries](https://git-scm.com/docs/git-cat-file#_batch_output) for sizes and contents.
Send object IDs so that filenames stay out of the line protocol.
Request one reply at a time and check its ID, type, and length.
Keep per-file diffs for selecting added lines when needed.

## Alternatives

Individual commands simplify framing but repeat process startup.
Reading every blob together would load excluded content into memory.

## Consequences

The CLI must reject incomplete replies and wait for Git before writing.
Revisit the choice if diff queries dominate runtime.

## Confirmation

Count commands and compare staged results with file scans.
Exercise partial staging, unusual paths, size limits, and Git failures.
