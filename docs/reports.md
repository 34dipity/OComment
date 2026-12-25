# Reading a report

Choose a format for the next step.
Use `review` to compare changes, `human` to locate comments, and `agent` to get commands for the same selection.
The default is `review`, including in a pipeline.

## `review`

Each group asks for one decision.
The report shows the current lines, a possible replacement, and the code that follows.
For example, two adjacent comments on a public type form one finding.

```console
$ ocomment check --format review src/budget.rs
  NO  5 comments in 1 file · 1 file scanned · policy conservative

  DECIDE  make it a documentation comment                 2 comments
    src/budget.rs:3-4
      - // The retry budget is per connection, not per request, because the
      - // server counts attempts against the socket it sees.
      + /// The retry budget is per connection, not per request, because the
      + /// server counts attempts against the socket it sees.
        pub struct Budget {
    or keep them  [policy.allow]
                  tags = ["NOTE"]
```

A comment beside a statement gets a separate finding.
The `or keep them` section suggests a setting you can change to keep the comment.
Check whether path overrides replace the setting.

Add `--explain` to see which rule and setting led to each decision.
The end of the report lists the comments that passed.

```text
  ALLOWED 1 comment this run did not report
    src/budget.rs:13  /// A fresh budget.
      kept: policy conservative protects documentation comments, and this is a `doc-line` (built-in defaults)

  ──────────────────────────────────────────────────────────────────────
   Review 5 removal candidates before applying changes.
```

### When there are thousands

With more than 20 findings, the report lists up to five files and two examples per group.
If one file accounts for at least 5% of the comments in the groups, the report suggests where to start.

```text
   Start with rust/ocomment-core/src/scanner.rs   2259 comments to review
```

## `human`

Each line starts with the path, line number, and column.
The first two comments from the same file appear on separate lines.

```console
$ ocomment check --format human src/budget.rs
src/budget.rs:3:1: removable line comment: // The retry budget is per connection, not per request, because the
src/budget.rs:4:1: removable line comment: // server counts attempts against the socket it sees.
```

Both `human` and `review` write a summary to standard error.
For a check with paths, Git options, or policy settings, pass the same arguments to `fix`.
For standard input, review the proposed changes in the buffer.

## `agent`

Each line starts with a marker.
The last lines of a report can include commands as JSON argument arrays.

```console
$ ocomment check --format agent src/budget.rs
RECHECK ["ocomment","check","--","src/budget.rs"]
REMOVE-ALL ["ocomment","fix","--","src/budget.rs"] removes 5 comments, including any above that were worth keeping
```

Run the commands from the original directory.
`KEEP` names the file selected by `--config` or the project configuration relative to that directory.
The hint removes `directory/..` pairs in `--config` paths just as the configuration loader does.
A hook uses an absolute path if the working directory includes a symbolic link.
A path with control characters or invalid UTF-8 has no file hint.
A clean check writes nothing.
See [Agents](agents.md) for examples with buffers and staged files.

## `json`, `jsonl`, `sarif`, `github`

`--format json` writes a report that follows the [result schema](https://github.com/34dipity/OComment/blob/main/spec/result.schema.json).
Each file identifies the language and the scanner in `language` and `read_by`.
A profile or plugin can read a file even when the language is `unknown`.

```json
{ "path": ".gitignore", "language": "unknown",
  "read_by": { "kind": "profile", "name": "hash-line" } }
```

For `ocomment check --format json src/budget.rs`, the first entry in `decisions` describes the two adjacent comments.
The optional `keep_instead.file` follows the same rules as `KEEP`.

```json
{
  "decision": "explains-the-item-below",
  "instruction": "make it a documentation comment",
  "comments": 2,
  "findings": [
    {
      "path": "src/budget.rs",
      "span": { "start": 26, "end": 147 },
      "line": 3,
      "column": 1,
      "end_line": 4,
      "old": [
        "// The retry budget is per connection, not per request, because the",
        "// server counts attempts against the socket it sees."
      ],
      "new": [
        "/// The retry budget is per connection, not per request, because the",
        "/// server counts attempts against the socket it sees."
      ],
      "subject": "pub struct Budget {"
    }
  ],
  "keep_instead": { "file": ".ocomment.toml", "add": "[policy.allow]\ntags = [\"NOTE\"]" }
}
```

Use the path and byte span to identify a finding.
Two comments on one line can have different spans.
The text formats include a column when a comment follows code.

For `ocomment fix --tidy --dry-run --format json sample.rs`, the `decisions` array includes only planned style edits.
With `wrap = "sentence"`, a paragraph in `sample.rs` produces the following decision.
The `old` and `new` lines show excerpts for review.
The `keep_instead` setting disables the rewrite.

```json
{
  "decision": "wrap",
  "instruction": "use excerpts only for review and get the full patch with `--format human` for the same selection",
  "comments": 1,
  "findings": [
    {
      "path": "sample.rs",
      "span": { "start": 0, "end": 74 },
      "line": 1,
      "column": 1,
      "end_line": 2,
      "old": ["// NOTE: A first sentence wrapped to a", "// NOTE: column. A second sentence."],
      "new": ["// NOTE: A first sentence wrapped to a column.", "// NOTE: A second sentence."]
    }
  ],
  "keep_instead": { "file": ".ocomment.toml", "add": "[style]\nwrap = \"preserve\"" }
}
```

The file report records the whole paragraph in `runs`.
Match the file and byte span to `files[].edits` for the complete replacement.

```json
{
  "runs": [
    {
      "span": { "start": 0, "end": 74 },
      "line": 1,
      "column": 1,
      "end_line": 2,
      "end_column": 36,
      "origin": "comments",
      "rule": "wrap",
      "replacement": "// NOTE: A first sentence wrapped to a column.\n// NOTE: A second sentence."
    }
  ]
}
```

The `origin` field contains `comments` for adjacent comments and `document` for Markdown prose.
The report omits `runs` when no paragraph rules apply.

`--format jsonl` writes one object per file or skipped path.
JSON Lines omits the top-level `decisions` array.

The GitHub and SARIF formats distinguish removals from rewrites.
For a rewrite, the SARIF result includes the replacement in `fixes[]`.
See [CI and hooks](ci.md).

## Previewing style edits

`ocomment diff --tidy` and `ocomment fix --tidy --dry-run` select the edits that `ocomment fix --tidy` would apply.
In the `human` and `review` formats, standard output contains only the patch.
File and parse errors go to standard error, even with `--quiet`.

Exit status 1 means the preview has style edits.
With no style edits, valid input returns 0 even if the file contains removal candidates.
Invalid input or a file error returns 2.

In JSON, `files[].edits` and `decisions` describe only the selected style edits.
The scan report still includes comments marked for removal so callers can inspect every decision.
JSON Lines keeps the same distinction between the report and edits in each file.
SARIF and GitHub annotations cover planned edits and diagnostics.
The agent format and the `old` and `new` lines in JSON decisions show excerpts for review.
Use the full patch from `--format human` to check whitespace and long lines.
In JSON, match the file and byte span to `files[].edits` for the complete replacement.

## After a fix

`fix` reports what it removed and then what it left.

```console
$ ocomment fix src/budget.rs
  OK  5 comments removed from 1 file · 1 file scanned

  KEPT    1 comment, still in the files
    src/budget.rs:13  /// A fresh budget.
```

The example shows a documentation comment that survived the edit.
Both `human` and `review` print a patch for `diff`.
