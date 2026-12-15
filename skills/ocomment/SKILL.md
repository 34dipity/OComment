---
name: ocomment
description: >-
  Use OComment to check, explain, and edit source comments under the project's policy.
  Use for comment findings, partial staging, machine reports, and agent editing hooks.
---

# OComment

Use the target project's pinned or installed `ocomment` and inspect its version and relevant `--help` when uncertain.
When changing OComment itself, follow `AGENTS.md` and `CONTRIBUTING.md` and run the workspace binary rather than a stale installed copy.
The [agent manual](../../docs/agents.md) explains reports, hooks, traces, and exit status.
The [configuration manual](../../docs/configuration.md) defines policy and path selection.

Preview findings and proposed edits before changing a file.

```sh
ocomment check --format agent PATH
ocomment check --explain PATH
ocomment diff PATH
ocomment fix --dry-run PATH
```

For an [editor buffer](../../docs/agents.md#reading-an-editor-buffer), check whether `ocomment check --help` lists `--stdin-filename`.
If available, pipe the buffer to `ocomment check --format agent --stdin-filename Proof.lean -` with the actual filename.
The name selects a scanner and path settings.
The final `-` reads standard input.
When the command lacks the option, use `--language` with a supported language and set `--dialect` for literate code.
Check the [selection rules](../../docs/languages.md#choosing-a-scanner) for ambiguous names.
Run the project's compiler, proof checker, or build tests after edits.

Respect the repository's policy instead of changing it to pass a report.
Prefer expressing an invariant through types and executable behavior to adding prose about it.
Preserve necessary legal notices, safety arguments, API usage documentation, and directives.
Resolve the underlying work behind a promise or a safety argument.
Preserve any contract the project requires.

Use `ocomment fix --tidy PATH` for policy-driven rewrites that leave removals unapplied.
Apply `ocomment fix PATH` only after reviewing the proposed removals.
Inspect the resulting diff and run the checks affected by the edit.
Never use `--force-invalid` or `--force-protected` as a routine way past a refusal.
An invalid scan can include uncertain comment boundaries.
Leave the affected code intact.

For partial staging, use the documented index-aware `--staged` flow and review any index changes before recommitting.
Don't use Lefthook `stage_fixed` or stage the whole file to hide an index change.
Use `--index-only` only when its intentionally separate working-tree behavior is appropriate.

Use `--format agent` for instructions an agent reads and `--format json`, `jsonl`, or `sarif` when a consumer needs fields.
Findings and machine output go to stdout.
Summaries and diagnostics go to stderr.
`check` exits 0 for clean, 1 for findings, and 2 for invalid input or execution failure.
`diff` and `fix --dry-run` exit 1 when they propose a change.
Read the hook's JSON decision using the host protocol.
The exit status of `check` describes a separate command.

Use `ocomment doctor`, `ocomment selftest`, or `--trace json` to investigate configuration, installation, or scanner behavior.
Keep private source and trace payloads out of public artifacts.
Install a client-specific editing hook only within the user's authorized configuration scope and preserve unrelated host settings.
A hook grants no permission to edit files, remove comments, or submit an approval.
