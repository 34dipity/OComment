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
Request sizes and contents [in batches](https://git-scm.com/docs/git-cat-file#_batch_output) by object ID.
Validate each reply's ID, type, and length.
Select added lines with literal paths and zero context.
Detect renames and copies before filtering, then [compare both blobs](https://git-scm.com/docs/git-diff).
A diff limited to the destination can report an addition.

Apply [pathspecs](https://git-scm.com/docs/gitglossary#Documentation/gitglossary.txt-pathspec) together.
To identify explicit matches, omit root selectors and add the [untrackable path `.git`](https://github.com/git/git/blob/v2.56.0/read-cache.c#L895-L918).
Git then treats exclusions alone as naming no files.

Snapshot the selected index before scanning.
Verify the snapshot and apply edits under the [index lock](https://git-scm.com/docs/api-lockfile).

## Alternatives

Individual commands simplify framing but repeat process startup.
Reading every blob would load excluded content.

## Consequences

Reject incomplete replies and wait for Git before writing.
Even unrelated index changes can require a retry.
Revisit if diffs dominate runtime.

## Confirmation

Count commands and compare file and index scans.
Exercise partial staging, exclusions, unusual paths, size limits, concurrent writers, and Git failures.
