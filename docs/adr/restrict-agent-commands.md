---
date: 2026-12-17
---

# Preserve the selection in agent commands

## Status

Proposed.

## Context

[A one-file check](https://github.com/P4suta/OComment/issues/160) suggests a fix that also edits a second file.
A bare fix also loses the distinction between the [index and the working tree](https://git-scm.com/docs/git-diff).

## Decision

Build the argument list from the parsed options and original paths.
Keep Git selection and policy settings.
Use JSON arrays and separate positional paths with `--`.
Omit commands for buffer input, [proposed edits](https://code.claude.com/docs/en/hooks), and paths that [lack a UTF-8 representation](https://doc.rust-lang.org/std/path/struct.Path.html#method.to_str).

## Alternatives

A file list built from findings loses the original [pathspec](https://git-scm.com/docs/gitglossary#Documentation/gitglossary.txt-aiddefpathspecapathspec).
Copying every argument can repeat unrelated effects such as writing a summary file.
Dropping all commands removes a useful way to repeat a check.

## Consequences

The user must run each command from the same directory.
Files and configuration can change between commands.
Review the argument list when a selection option changes.

## Confirmation

Replay the reported commands with an unrelated file present.
Check the index, working files, and remaining findings.
