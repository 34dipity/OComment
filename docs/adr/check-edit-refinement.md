---
date: 2026-12-16
---

# Verify edit decisions and source maps

## Status

Proposed.

## Context

The [production proofs](verify-comment-block-decisions.md) cover bounded Rust decisions.
Two implementations can agree on incorrect bytes.

## Decision

Match Rust edit functions to a Kani harness or a reason from a closed set.
Reject missing and stale entries.
Compare both driver replies for every committed vector.
Replay edits on the input and check each resulting map segment.
Test longer batches and unchanged offsets with generated inputs.

## Alternatives

Comparing final bytes misses incorrect spans.
Exhaustive verification of rendering would bound text length and allocation.

## Consequences

Function changes require classification review.
The comparison covers only the inputs it runs.
Reconsider the boundary if another module constructs edits.

## Confirmation

Reject an unknown function and a stale harness.
Change a Rust replacement in isolation and require a mismatch with OCaml.
Reject matching replies that corrupt untouched bytes or shift a segment.
