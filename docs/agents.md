# Agents

Run `ocomment check --format agent` before you edit a file.
A clean check with the default output settings exits with status 0 and writes nothing.
Use [JSON reports](#reading-a-report-as-data) for automation.

See the [library guide](library.md) for the Rust API and [CI guide](ci.md) for build checks.
To work on OComment, read [AGENTS.md](../AGENTS.md).

## `--format agent`

Pass the paths you plan to edit.

```sh
ocomment check --format agent src/budget.rs
```

In the following excerpt, `DECIDE` asks you to review a task on line 9.
The minus sign introduces the current text.
The `KEEP` section shows the file and setting to consider if you want to keep the comment.
It names the configuration file selected by `--config` or the project file relative to the directory where you ran the check.
For example, `--config subdir/../settings.toml` reads and suggests `settings.toml`.
When the hook's working directory passes through a symbolic link, `KEEP` uses an absolute path.
A filename with control characters or invalid UTF-8 has no `KEEP` section.
In JSON, the optional `keep_instead.file` uses the same path.

```text
DECIDE do what it promises, or delete it | 1 comment
FINDING src/budget.rs:9
- // TODO: make this configurable
KEEP .ocomment.toml
| [policy.allow]
| tags = ["TODO"]
```

Read each `FINDING` under the decision.
A range covers the first and last lines of a comment.
A column marks a comment that starts after code.
A plus sign introduces a proposed replacement.
An equals sign introduces related code.

Check [deadlines for tags](configuration.md#tags-that-are-promises) before deleting a reminder.
If a Rust documentation summary needs a paragraph break, choose the break yourself.
For example, a check of `summary.rs` with sentence wrapping can report a long summary.

```text
DECIDE choose where the Rust summary ends | 1 comment
FINDING summary.rs:1
```

The report can list a shared rule when the files use the same settings.
The last lines of the budget example offer two commands.

```text
RECHECK ["ocomment","check","--","src/budget.rs"]
REMOVE-ALL ["ocomment","fix","--","src/budget.rs"] removes 5 comments, including any above that were worth keeping
```

Review each JSON array before running the command.
Pass its elements as separate arguments from the same working directory.
The first element names the executable.
The `--` separator keeps paths such as `-draft.rs` separate from options.

`RECHECK` checks the selection again.
`TIDY-ALL` runs `fix --tidy` to apply style changes and keep removal candidates.
`REMOVE-ALL` runs `fix` to apply style changes and remove all candidates in the selection.

Commands preserve the original path arguments, Git selection, configuration file, and policy options.
For example, `--staged --index-only` limits writes to the [Git index](https://git-scm.com/docs/gitglossary#Documentation/gitglossary.txt-aiddefindexaindex).
A command with `--base` compares the working tree with the merge base again.
Output options such as `--summary` stay out of the suggested commands.

A directory can gain files between a check and a fix.
The index and configuration can change too.
Review the selection again if any inputs change.
OComment omits commands when the input includes a buffer or an argument lacks a UTF-8 representation.

## Reading an editor buffer

Use `--stdin-filename` to select the language, dialect, profile, and path overrides.
OComment reads the buffer from standard input and reports the path as `<stdin>`.
The named file stays unchanged.

```sh
ocomment scan --quiet --format jsonl --stdin-filename Proof.lean - < Proof.lean
ocomment diff --stdin-filename .github/workflows/ci.yml - < proposed.yml
ocomment strip --language agda --stdin-filename Proof.lagda.md < proposed.md
```

For tags with deadlines, `check`, `diff`, and `scan` compare the buffer with the named file's Git history.
Relative names start in the working directory.
An uncommitted line has no age.
Omit the name to skip the history lookup.

Pair `--stdin-filename` with `-` for `check`, `diff`, and `scan`.
Use file paths for `fix`, `--staged`, and `--base`.
The `strip` command always reads standard input.
Pass `--language lean` to select Lean without a filename.

## Previewing style changes

Use `ocomment diff --tidy` to preview style edits.
The preview leaves the working tree and the Git index unchanged.

```sh
ocomment diff --tidy src/lib.rs
ocomment fix --tidy --dry-run src/lib.rs
ocomment diff --tidy --staged src/lib.rs
ocomment diff --tidy --stdin-filename src/lib.rs - < proposed.rs
```

The first two commands print the same patch.
A preview exits with status 1 for pending style edits and 0 for a clean result.
Removal candidates alone leave the status at 0.
Invalid input or a read error returns 2.

With `--format agent`, a `TIDY` excerpt can omit text or expand tabs.
The preview omits commands that write files.
Repeat the preview with `--format human` and the same inputs for the full patch.

## Editing hooks

The command `ocomment hook <SURFACE>` reads JSON from standard input.
The hook checks the file with the project policy and any command-line overrides.
Relative paths start in the host's `cwd` when the event provides a working directory.

### Claude Code

Add a [Claude Code hook](https://code.claude.com/docs/en/hooks) to `.claude/settings.json` for one project or `~/.claude/settings.json` for all projects.

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Write|Edit|MultiEdit",
        "hooks": [{ "type": "command", "command": "ocomment hook claude-code" }]
      }
    ]
  }
}
```

With `PreToolUse`, the hook checks the proposed contents before the write.
For `Write`, the hook reads the full text.
For `Edit` and `MultiEdit`, the hook applies matching replacements in memory.
The hook leaves the file unchanged.
If any replacement fails to match, the hook skips the proposed edit.

A clean proposal leaves the permission decision to Claude Code.
For a finding, the hook returns `deny` with the report in `permissionDecisionReason`.
The report omits commands because the proposed text exists only in memory.

To check the file after an edit, change `PreToolUse` to `PostToolUse` in the settings.
The hook reads the file on disk.
A finding produces a report on standard error and exit status 2.
Suggested commands target the edited file.
The hook omits commands when the configuration selects the index.
It also omits commands if the working directory passes through a symbolic link or the edited path doesn't name a regular file.
A repeated check could load different settings, and `fix` refuses to replace a symbolic link.
Other events and tools outside the edit list produce no report.

Add `--deny-skipped=generated-file` to reject a skipped generated file.
The report marks the check as `INCOMPLETE`.
Use `--include-generated` to inspect generated files.

### Another host

Add the host protocol to [hook.rs](../rust/ocomment/src/hook.rs).
Add a `Surface` variant and handle the event in the CLI.
Keep the scanner independent of host protocols.

## Exit status

A clean check exits with status 0.
Status 1 can mean pending edits, a Rust summary decision, a skipped file that violates `--deny-skipped`, or an index update that needs review.
A `fix --tidy` run also returns 1 when removal candidates remain.
Status 2 signals invalid input or a configuration, plugin, or I/O error.

For Claude Code, `PreToolUse` returns 0 for both a clean proposal and a denial in JSON.
A `PostToolUse` correction returns 2.

## Reading a report as data

Run `ocomment scan --format json src/budget.rs` for a structured report.
The [result schema](../spec/result.schema.json) describes the JSON fields.
Use `--format jsonl` for one record per file or skip.
The command `ocomment config schema` prints the configuration schema.

### Uncertain comment boundaries

When `valid` is false, check `established` before acting on each comment.
A missing `established` field means the scanner confirmed the comment.

```python
for comment in report["comments"]:
    if comment.get("established", True):
        act_on(comment)
```

An unterminated block comment can cover source code through the end of the file.
The scanner marks the uncertain range with `established: false`.
Even `fix --force-invalid` skips comments in that range.
A comment after an unterminated single-line C# string can still have a reliable boundary.

## Finding out why

Use `ocomment check --explain src/budget.rs` to see which rule decided each comment and where the setting came from.
Use `--trace json` to follow language detection, scanning, classification, and planned edits.
The [trace](../spec/trace.schema.json) goes to standard error as JSON Lines.
Standard output stays unchanged.

Run `ocomment doctor` to inspect configuration files, the Git repository, and plugins.
Run `ocomment selftest` to check the installed binary with its embedded examples.
