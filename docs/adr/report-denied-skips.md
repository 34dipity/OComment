---
date: 2026-12-16
---

# Distinguish denied skips from findings

## Status

Proposed.

## Context

A [denied skip](https://github.com/P4suta/OComment/issues/136) and a removable comment can both produce exit status 1.
The GitHub Action can ignore findings.
Zero findings can mean that the scanner skipped every file.

## Decision

Use the selected skip reasons for working files, staged files, interactive fixes, and hook decisions.
Keep the existing exit codes.
When a run requests a coverage check, include `denied_skips` in its [summary](../../spec/summary.schema.json).
Expose the count as a separate [action output](https://docs.github.com/en/actions/reference/workflows-and-actions/metadata-syntax#outputs-for-composite-actions).
A denied skip still fails the step when the action ignores findings.
Treat a missing count as unknown when a caller requests the check.

## Alternatives

A separate exit code would change shell scripts.
Parsing diagnostics would break quiet runs.

## Consequences

Consumers that validate summaries with the previous strict schema need the updated schema when using `--deny-skipped`.
A fix can still apply accepted edits to other files.

## Confirmation

Run the action with and without the waiver.
Check divergent working and staged inputs, terminal answers, and both hook events.
