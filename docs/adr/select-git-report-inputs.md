---
date: 2026-12-16
---

# Select Git inputs for tree reports

## Status

Proposed.

## Context

[Coverage counted a working copy](https://github.com/P4suta/OComment/issues/138) when the requested index entry had a generated header.
The same path can refer to different bytes in each source.

## Decision

Use the [staged object reader](batch-staged-objects.md) for coverage and tag reports.
Inspect entire selected blobs because both reports describe files.
Keep the added line filter for checks and fixes.
Use the existing merge base comparison for changed working files.
Limit the count of unvisited files to directory walks.

Refuse Git selections for ratchet operations.
A partial ledger could erase counts for unchanged files.
A denied skip must stop a ledger update before any write.

## Alternatives

Rejecting Git selections for all reports would leave scripts without an index inventory.
Reading the working tree can hide an indexed change.

## Consequences

A selected report omits files outside its selection.
A ratchet run requires a separate invocation without Git selection flags.

## Confirmation

Compare reports for divergent indexed and working bytes.
Test path filters, empty selections, failed Git commands, and unchanged ledger bytes.
