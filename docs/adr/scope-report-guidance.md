---
date: 2026-12-17
---

# Keep edit guidance within the selected files and settings

## Status

Proposed.

## Context

[A staged check](https://github.com/P4suta/OComment/issues/161) points to the right file and suggests a command that edits three working files.
The settings hint also names the default file when the user chose a different one.

## Decision

Use the [same selection](restrict-agent-commands.md) for human reports and agent commands.
Print a bare command only when it repeats the original selection and settings.
Tell readers to reuse the same targets and options for a narrower scope.
Omit commands when the input includes a buffer.

Resolve the settings hint before the [Git index](https://git-scm.com/docs/git-diff) changes the base directory for paths.
Use the explicit configuration file or the project file.
Skip hints that would give a different path after display.

## Alternatives

A shell command needs quoting rules for each shell.
Listing files with findings loses the original path arguments.

## Consequences

Readers can use the agent report for a JSON argument array.
The JSON settings hint can now name a file other than `.ocomment.toml`.

## Confirmation

Compare reports for the default scope, explicit files, a directory, the index, a revision, and a buffer.
Test a custom configuration and a project file in a parent directory.
