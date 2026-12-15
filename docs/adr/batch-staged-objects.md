---
date: 2026-12-14
---

# Batch staged object reads

## Status

Proposed.

## Context

A [382-path check](https://github.com/P4suta/OComment/issues/119) launched 1,530 Git commands.
Size checks must precede content reads.

## Decision

Read destination modes and object IDs from [raw diffs](https://git-scm.com/docs/git-diff#_raw_output_format).
Use [batch queries](https://git-scm.com/docs/git-cat-file#_batch_output) for sizes and contents.
Query by object ID to avoid filename escaping.
Validate each reply's ID, type, and length.
Select added lines with literal paths and zero context.
Detect renames and copies before filtering paths.
[Compare the two blobs](https://git-scm.com/docs/git-diff) because a diff limited to the destination can report an addition.
Snapshot the selected index before scanning.
Hold the [index lock](https://git-scm.com/docs/api-lockfile) during the write transaction and verify the snapshot before applying edits.

## Alternatives

Individual commands simplify framing but repeat process startup.
Reading every blob together would load excluded content into memory.

## Consequences

The CLI must reject incomplete replies and wait for Git before writing.
Even unrelated index changes can require a retry.
Revisit the choice if diff queries dominate runtime.

## Confirmation

Count commands and compare staged results with file scans.
Exercise partial staging, unusual paths, size limits, concurrent writers, and Git failures.
