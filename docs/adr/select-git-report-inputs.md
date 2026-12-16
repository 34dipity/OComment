---
date: 2026-12-16
---

# Select Git inputs for tree reports

## Status

Proposed.

## Context

[Coverage counted a working copy](https://github.com/P4suta/OComment/issues/138) when the requested index entry had a generated header.

## Decision

Keep coverage and tags on the working tree unless the command names a Git selection.
Use the [staged object reader](batch-staged-objects.md) for whole index entries and the merge base for changed working files.
Identify partial tag inventories.
Reserve unvisited counts for directory walks.
Preserve staged checks and writes.

Reject Git selections for ratchets.
Stop ledger updates on denied skips.

## Alternatives

Rejecting every Git selection would prevent index inventories.
Applying configured staging could let an empty index selection pass a working tree gate.

## Consequences

Partial reports say nothing about unselected files.
A partial ledger could erase counts for unchanged files.

## Confirmation

Compare divergent working and staged bytes.
Check empty selections, failed Git commands, and unchanged ledger bytes.
