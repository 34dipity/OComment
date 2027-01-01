# Hooks and CI

OComment ships two integrations: a [pre-commit](https://pre-commit.com) hook manifest at `.pre-commit-hooks.yaml`, and a composite GitHub Action at `action.yml`.
Both integrations use the CLI exit codes.
Status `1` can flag a removal, a rewrite, a Rust summary warning, a patch, or a change to the index.
Status `2` indicates a command failure.
Other successful runs return `0`.

## This repository's checks

Every pull request runs workflow validation, the required-check rejection cases, and the documentation build.
Source changes select Linux tests, independent reference checks, action tests, editor checks, and container checks from `.github/filters/ci.yml`.
The action smoke test uses one Linux runner.
The release matrix runs the full workspace suite and the composite action on each native Linux, macOS, and Windows target before publication.
The required summary rejects a selected job that fails, is cancelled, or is skipped.

Ordinary verification runs on pull requests and merge queues.
The documentation deployment runs after changes reach the default branch.
Manual workflow runs check every selected contract, and the protected release workflow keeps its own checks.

Run the native checks before pushing:

```sh
mise x -- uv run --with-requirements tools/requirements-ci.txt cargo xtask preflight
```

## pre-commit

### Install the CLI first

The hooks declare `language: system`, so `ocomment` must already be on `PATH` when pre-commit runs them.
pre-commit's `language: rust` runs `cargo install --path .` at the checkout root, and this repository's manifest lives in `rust/`, so it cannot build these hooks.
Install the CLI once per machine and CI image:

```sh
cargo install ocomment --locked
```

A future release may publish a wheel so `language: python` can install the binary itself.
Until then, a missing `ocomment` fails the hook with a "command not found" error rather than silently passing.

### Recommended configuration

```yaml
repos:
  - repo: https://github.com/34dipity/OComment
    rev: v0.2.0
    hooks:
      - id: ocomment-check
```

`ocomment-check` reports removable comments in the staged source files and exits 1, which blocks the commit and leaves the fix to you.
That is the safe default: nothing is rewritten behind your back.

To let the hook write what a machine can settle, add `ocomment-tidy` in front of it:

```yaml
repos:
  - repo: https://github.com/34dipity/OComment
    rev: v0.2.0
    hooks:
      - id: ocomment-tidy
      - id: ocomment-check
```

`ocomment-tidy` runs `ocomment fix --tidy`, which applies the style axis — a paragraph reflowed to one sentence per line, a missing space after a marker — and takes no comment away.
Every removal it found is still reported by the `ocomment-check` behind it, so the gate is no weaker for the rewrite.
It is the pairing to reach for when OComment runs on every commit: the half nobody has to think about is written, and the half only its author can answer is left to them.

`ocomment-fix` is the blunt one.
It applies the removals too, including the comments above that were worth keeping, so run it when that is what you mean:

```yaml
repos:
  - repo: https://github.com/34dipity/OComment
    rev: v0.2.0
    hooks:
      - id: ocomment-fix
      - id: ocomment-check
```

All three hooks pass `args` to the command in their `entry` field.
Use options supported by the selected command, such as `args: ["--policy", "standard"]` or `args: ["--config", "ci/.ocomment.toml"]`.

### Judging the commit rather than the disk

pre-commit passes the staged file names to the hook and stashes unstaged changes before running it, so by default OComment reads the working tree that pre-commit has already reduced to the staged content.
Add `--staged` to read the Git index blobs directly — the exact bytes the commit will contain:

```yaml
      - id: ocomment-check
        args: ["--staged"]
```

For a partially staged file the difference is visible: the working tree shows every comment, the index shows only the ones being committed.

```console
$ ocomment check a.rs
a.rs:2:16: removable line comment: // staged comment
a.rs:3:16: removable line comment: // unstaged comment
Found 2 removable comments in 1 file (1 file scanned). Run `ocomment fix` to remove them.

$ ocomment check --staged a.rs
a.rs:2:16: removable line comment: // staged comment
Found 1 removable comment in 1 file (1 file scanned). Run `ocomment fix` to remove it.
```

OComment reads staged blobs by object ID and checks size limits before loading file contents.
It uses one batch for sizes and another for contents.
Git resolves relative [`GIT_DIR` and `GIT_WORK_TREE` paths](https://git-scm.com/docs/git) from the directory where you run OComment.
Git applies [pathspec settings](https://git-scm.com/docs/git) such as `GIT_GLOB_PATHSPECS` and `GIT_ICASE_PATHSPECS` to all the filters together.
For example, `ocomment check --staged src ':(exclude)src/generated'` checks staged files in `src` and skips `src/generated`.
An [exclusion](https://git-scm.com/docs/gitglossary#def_pathspec) alone leaves the limits on hidden files and file size in place.
With `GIT_LITERAL_PATHSPECS=1`, Git treats the filter as a literal path.

For files with comments or edits, OComment asks Git which lines the staged change added.
OComment treats each selected filename literally.
For example, the diff for `p[1].rs` excludes changes to `p1.rs`.
When [Git detects a rename or copy](https://git-scm.com/docs/diff-format#_raw_output_format), OComment compares the original and staged blobs even if you name only the destination.
A rename with no content change leaves every comment intact.
If Git reports an addition, every line counts as new.
OComment ignores [`GIT_DIFF_OPTS`](https://git-scm.com/docs/git#_git_diffs), `diff.interHunkContext`, text conversion, and external diff tools when selecting lines.

OComment leaves a paragraph unchanged when reflow would rewrite lines outside the staged addition.
Separate paragraphs that lie entirely on added lines remain eligible for reflow.
If a comment spans both added and unchanged lines, a request to remove it fails with `staged-existing-block-comment` and exit status 2.
The index and working tree stay unchanged even with `--force-invalid`.
Use `diff --tidy --staged` to preview style edits alone.

A staged fix locks the selected Git index while it prepares and writes the changes.
If the index has changed since the scan began, inspect `git diff --cached` and retry the fix.
If another Git process holds the lock, wait for it to finish.

Two caveats come with `--staged`, and both are worth knowing before you enable it.

**pre-commit cannot see that `fix --staged` changed anything, so the exit code is what stops the commit.** pre-commit decides that "files were modified by this hook" by comparing the unstaged diff before and after the hook.
After its stash the working tree already equals the index, and `ocomment fix --staged` moves both sides by the same edits, so the unstaged diff is empty both before and after:

```console
$ git status --short
M  a.rs                     # staged, working tree clean
```

That detection never fires.
A staged fix therefore exits 1 whenever it rewrote the index: the bytes the commit will carry have stopped being the bytes their author staged, and with pre-commit's own check blind to it the exit code is the only place that can say so.
The commit stops, `git diff --cached` shows what changed, and committing again records it.

Outside pre-commit, where a file really is partially staged, `fix --staged` refuses rather than guessing:

```console
$ ocomment fix --staged a.rs
ocomment: unstaged changes in a.rs make the staged fix ambiguous; no files were
modified (use --index-only): edit context does not have one unique working-tree
mapping
```

**`--staged` sees nothing outside the `pre-commit` stage.** Under `pre-commit run --all-files`, or in a `pre-push` or `manual` stage, there is no staged change set, so the run scans zero files and exits 0:

```console
$ ocomment check --staged
No removable comments in 0 files.
```

That is a hook which always passes, not a hook which found nothing.
Use a separate entry without `--staged` for those stages, or gate the `--staged` entry with `stages: [pre-commit]`.

### Keeping the hook manifest honest

All three published hooks use `types: [text]` without a `files` filter.
Pre-commit selects the text files and OComment's own detector decides which ones it understands.
That keeps reserved names such as `Dockerfile` and extensionless shebang scripts on the same path as an ordinary CLI run.
`tools/check_hooks.py` runs [pre-commit validate-manifest](https://pre-commit.com/#pre-commit-validate-manifest) and checks the three entries, text selection, and serial writes.
The hook tests run pre-commit with the debug build in a temporary Git repository.

```sh
mise x -- cargo build --manifest-path rust/Cargo.toml --locked -p ocomment
mise x -- uv run --with-requirements tools/requirements-ci.txt python tools/check_hooks.py
mise x -- uv run --with-requirements tools/requirements-ci.txt python -m unittest tools/test_hooks.py
```

## GitHub Action

`action.yml` at the repository root is a composite action.
It resolves a release, downloads the archive for the runner, verifies its SHA-256 and its build provenance, runs `ocomment check` or `ocomment diff`, and publishes the CLI result.

### Annotate a pull request

`format: github` is the default and writes annotations that GitHub renders on the changed lines.

By default, `check` and `diff` annotate removals and rewrites as errors.
`scan` and `fix` annotate removals and rewrites as notices.
Use `--annotation-level <error|warning|notice>` to select a different level.
Rust summary warnings and parse errors keep their diagnostic levels.

```yaml
name: Comments
on: [pull_request]

permissions:
  contents: read

jobs:
  ocomment:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: 34dipity/OComment@v0.2.0
        with:
          paths: src tests
```

### Upload SARIF to code scanning

```yaml
jobs:
  ocomment:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      security-events: write
    steps:
      - uses: actions/checkout@v7
      - uses: 34dipity/OComment@v0.2.0
        with:
          format: sarif
          upload-sarif: "true"
          fail-on-findings: "false"
```

`upload-sarif: "true"` requires `format: sarif`; any other format is a usage error rather than a silent skip.
The SARIF is uploaded under the `ocomment` category, so it does not collide with other tools' results.

### Inputs

| Input | Default | Meaning |
| --- | --- | --- |
| `version` | `""` | Release tag to download. Empty uses the tag the action was referenced by when that looks like a version, and otherwise the latest release. |
| `command` | `check` | `check` or `diff`. |
| `paths` | `""` | Files or directories, split on whitespace. Empty processes the working directory. |
| `policy` | `""` | Value for `--policy`. Empty leaves the configured policy alone. |
| `format` | `github` | Value for `--format`. |
| `args` | `""` | Extra arguments, split on whitespace. |
| `fail-on-findings` | `"true"` | Fail the step on findings or a diff. |
| `upload-sarif` | `"false"` | Upload the SARIF file to code scanning. |
| `sarif-file` | `ocomment.sarif` | Where SARIF output is written. |
| `verify-attestation` | `"true"` | Run `gh attestation verify`; the action fails closed when `gh` is unavailable. Set `false` only as an explicit opt-out. |
| `binary-path` | `""` | Use an already-built binary and download nothing. |
| `working-directory` | `.` | Directory the command runs in. |
| `token` | `${{ github.token }}` | Used to resolve the latest release and verify attestations. |

`paths` and `args` are split on whitespace with globbing disabled; quoting inside them is not interpreted, so a path containing a space needs a separate run or a `--config` file.

The action checks for removable comments and rejects `--tidy` before it runs the scan or writes a SARIF file.
Run `ocomment diff --tidy` directly to preview style edits.
A clean style preview can still contain comments that the removal policy rejects.

Older releases of the action can pass `--tidy` through to the CLI.
For example, [the action at v0.2.0](https://github.com/34dipity/OComment/blob/20655a95658732851f2177d52ada74f6e28b7085/action.yml#L272-L280) sets `OCOMMENT_BIN` to the binary path, `INPUT_COMMAND` to `diff` for a diff run, and `INPUT_UPLOAD_SARIF` to `true` or `false`.
With all three settings, the CLI rejects `diff --tidy` with exit status 2.
The action can truncate the SARIF file before calling the CLI, but the failed run produces no report and skips the upload.
Use a separate workflow step for style previews and leave the action variables unset in that step.

### Outputs

| Output | Meaning |
| --- | --- |
| `exit-code` | `0` for success, `1` for findings, a diff or denied skips, `2` for failure. |
| `version` | Release tag downloaded, or the version the supplied binary reported. |
| `sarif-file` | Absolute path of the SARIF file, empty when `format` is not `sarif`. |

The action checks both the CLI exit status and the number of files with findings.
A `diff` run can return `0` with a pending Rust summary and no patch.
The action still fails the step when `fail-on-findings` is `"true"`.
The `exit-code` output always records the CLI status.

Use `fail-on-findings: "false"` to let a later step handle findings.
A denied skip still fails the step.
Use a binary that reports `denied_skips` when passing `--deny-skipped` to the action.
The action fails if the binary omits a requested coverage result.

```yaml
      - id: comments
        uses: 34dipity/OComment@v0.2.0
        with:
          fail-on-findings: "false"
      - if: steps.comments.outputs.exit-code == '1'
        run: echo "Removable comments are present but not blocking."
```

### What the action verifies

Every downloaded archive is checked against the release `SHA256SUMS` before it is unpacked, and the run stops with exit 2 on a mismatch or on an archive that the checksum file does not list.
With `verify-attestation: "true"`, the default, the action also runs `gh attestation verify` on the GitHub build-provenance attestation of the archive.
It stops with exit 2 when the certificate holds the number of another repository, so [the first release](verify.md#the-first-release) passes under its former name.
At the tag of the first release, and before commit `b85b8b48d2ac3da2e1deffaa8f5e5507a15ce402`, the action compares only the former name.
Until a newer release exists, pin that commit or a later one to compare the number.
A runner without the `gh` CLI fails closed; `verify-attestation: "false"` is the only explicit opt-out.
The action also validates SARIF structure before invoking the upload action, and reports a CLI exit 2 before any upload failure can obscure it.
Inputs and binary version output containing line breaks are rejected before they can become workflow outputs.

Runner platforms map to the published targets as follows.
Linux uses the statically linked musl archives, so no glibc version is required.

| Runner | Target | Archive |
| --- | --- | --- |
| Linux x64 | `x86_64-unknown-linux-musl` | `.tar.gz` |
| Linux arm64 | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS x64 | `x86_64-apple-darwin` | `.tar.gz` |
| macOS arm64 | `aarch64-apple-darwin` | `.tar.gz` |
| Windows x64 | `x86_64-pc-windows-msvc` | `.zip` |

Any other combination fails with exit 2 and points at `binary-path`.

### Runners without a published archive

`binary-path` skips resolution and download entirely and uses a binary you already have.
A missing path is retried with an `.exe` suffix, so one value works across the runner matrix.
This is how the repository's own `action-smoke` job tests the action against a freshly built CLI:

```yaml
      - run: cargo build --manifest-path rust/Cargo.toml --locked -p ocomment
      - uses: ./
        with:
          binary-path: rust/target/debug/ocomment
          paths: action-fixture
```

### Pinning

Version tags are immutable under the repository's release-tag ruleset, so `34dipity/OComment@v0.2.0` is a stable reference and there is no moving `v0` tag to follow.
Pin to a full version, or to a commit SHA with a version comment if your policy requires it.

## Keeping the protected directives honest

`spec/directives.toml` publishes the markers that take a comment out of reach of a `remove` policy — `# syntax=`, `//go:build`, `# hadolint ignore=`, and the rest — so a consumer can read the contract without reading the scanner.
`tools/check_directives.py` is what keeps the two the same thing.
It feeds every name to the built binary as the comment a project would really write, and the answer has to be a `keep` with the reason that says why; a name in the spec with no sample fails, and so does a sample the spec does not list.

Each sample carries two comments the scanner has to remove: an ordinary one,
which catches a run that protected the whole file, and a near-miss derived from the name — `hadolint` against `hadolintish note` — which catches a marker matched so loosely that prose merely opening with those letters is protected too.

```sh
cargo build --manifest-path rust/Cargo.toml --locked -p ocomment
python3 tools/check_directives.py
python3 tools/check_directives.py --binary rust/target/release/ocomment
```

The `rust` CI job runs it next to `tools/check_hooks.py` and `tools/check_embedded_specs.py`, and `cargo xtask release-check` runs it again against the release binary before a tag is pushed.

## Putting this on a repository that already exists

A repository with eleven thousand comments cannot turn the rule it wants on today.
The order below tightens one axis at a time, and each step leaves a gate that passes.

**1. Find out what is there.** `ocomment coverage` says which files were read and which were passed over; a gate over 85% of a tree is not the gate you think it is, so close that first with `[files]` and, where a format has no built-in scanner, a `[profiles.<name>]` entry.
`ocomment tags` says which tags your comments already open with — that list, not a list you invent, is the one to start `[policy.allow] tags` from.

**2. Protect what your own tools read.** `[policy] protected` names the markers your build, your linter or your test runner reads.
This is the step that has to come before any removal, because it is the only one whose omission changes what the code *does*. `ocomment scan --policy all --explain` over a directory you know well is a quick way to find what you have been relying on.

**3. Gate the new work, not the old.** `ocomment check --base main` in a pull request checks only what the branch changed.
The tree stays as it is and nothing new is added to it, which is most of the value and costs no cleanup at all.

**4. Record the distance, and close it.** `[ratchet] ledger` counts what each file holds today and fails when a file holds more — and when it holds fewer,
asking to be updated, so the number in the file is always the number in the tree.
See [the configuration guide](configuration.md#getting-to-a-rule-you-cannot-turn-on-today).

**5. Tighten one axis.** `max_lines`, then `trailing = false`, then deadlines on the tags that are promises.
Each is a separate number the ledger can carry to zero.
`ocomment check --format agent` is the report to hand somebody — or something — that is going to do the editing.

**6. Drop the ledger.** When it reaches zero, delete it and make the bare run the gate.
A ledger that has nothing left to say is a file that describes a repository that no longer exists.

## What the gate never looked at

```console
$ ocomment coverage
1 of 3 files scanned (33.3%)
2: hidden file or directory ([files] hidden = false)
       1  .yml
       1  .toml
```

The percentage is of the tree and not of the walk.
A file the walk *reached* and passed over is a skip and has always been reported; a file the walk's own limits kept out was met by nothing, so nothing reported it — and `hidden = false` is the default, which means every `.github/workflows/*.yml` a project has.
A run that read one of three files used to say `100.0%`, which was a true sentence about the walk and a false assurance about the repository.

Three settings can keep a file out, and each is named with the line a reader would change: `[files] hidden`, `[files] include`/`exclude`, and `[files] max_size`.
A file a `.gitignore` excludes is deliberately not counted — that is build output, and a percentage taken over a hundred thousand object files would mean nothing.

When more than one kind of reader answered, the scanned share is split by which one did:

```console
$ ocomment coverage .
184 of 221 files scanned (83.2%)
181: read by a built-in language
  ...
  3: read by the `hash-line` profile
       2  .gitignore
       1  CODEOWNERS
```

This is what makes an upgrade legible.
A release that adds a profile reads files the previous one passed over, and those files move out of a skip reason and into a named reader — so the gate covers more than it did, and the size of the change is a number rather than a wall of findings nobody asked for.
The verdict on a comment does not depend on which reader found it: a line of prose is prose in a `.gitignore` as much as in a `.py`, and a rule that softened for one would mean the same bytes getting different answers from different readers.
A project that wants the prose in those files kept says so the way it says everything else, with a [path override](configuration.md#the-profiles-ocomment-ships-with).

## A cached gate is not a gate

A test that runs `ocomment` is a test whose answer depends on a program the test runner did not build.
Most runners cache on what a test *read*, and a process a test *started* is not a file it read — so the gate keeps returning its last answer after the tool underneath it has changed, or broken.

The shape is worth stating on its own, because the tool is rarely the thing anyone suspects:

> A gate that only execs an external program can go on passing after that
> program starts giving wrong answers. Nothing in the gate's inputs changed, so
> nothing invalidates its result — and a cached pass is printed in the same
> words as a real one.

The fix is to make the tool part of what the gate reads.
Reading the binary is enough, because that is the thing that changed — Go invalidates a cached result on the files a test read, so opening the binary puts it in the key:

```go
binary, err := exec.LookPath("ocomment")
if err != nil {
	t.Fatalf("find the comment gate's tool: %v", err)
}
if _, err := os.ReadFile(binary); err != nil {
	t.Fatalf("read the comment gate's own tool: %v", err)
}
```

Read the binary rather than recording `ocomment --version`.
Two builds can answer `ocomment 0.2.0` and disagree about the same file — one from a release,
one from a working tree — and a version string cannot tell them apart.
`ocomment doctor` says which one answered:

```console
$ ocomment doctor
ocomment 0.2.0
binary: /usr/local/bin/ocomment (sha256:19010bf16aa8983d95a7f6d83b8aae9854369961ecd8dc1edff12c8a40a7208b)
``` This is
not hypothetical: it is how the licence bug that `[policy] mode` fixed was reported as a failing gate in one shell and a passing one in another, on the same machine, on the same day, with `mise exec` and a bare `PATH` resolving to different `0.2.0`s.

The same hole is not Go's.
Any runner that caches on declared inputs has it: a Cargo build script needs `cargo:rerun-if-changed` for a tool it shells out to,
and a CI cache keyed on a lockfile is keyed on a lockfile rather than on the toolchain the job installed.

## Gating a branch on what it changed

```console
$ ocomment check --base main
```

Only the working-tree files that differ from `git merge-base HEAD main`.
The merge base and not the branch tip: on a branch several commits behind its trunk, a plain diff against the trunk reports every file the trunk changed as well, and a gate that reported those would be asking this branch to answer for somebody else's work.
A deleted file is dropped rather than reported — there is nothing left to read, and failing on one would refuse the change that cleaned it up.

A path named beside it narrows it further: `--base main src` is the files under `src` that the branch changed.
Use `--deny-skipped=generated-file` to report generated files that a branch would skip.
A contributor can add a header to an ordinary source file.
Run a check before rewriting files when every changed file needs review.

```sh
ocomment check --base main --deny-skipped=unknown-language,unreadable,generated-file
ocomment check --staged --deny-skipped=generated-file
```

The default `--deny-skipped` checks only unknown languages and unreadable files.
An explicit list replaces the default reasons.
Use `--include-generated` to scan generated files in the same run.

### A gate that examined nothing says so

```
--base main: no changed files to check, so nothing was examined.
--staged: nothing is staged, so nothing was examined. A runner that stages
nothing of its own -- `pre-commit run --all-files`, say -- needs a run without
--staged.
```

Both runs are correct and both exit 0, which reads exactly like a clean branch.
That is how `--staged` under `pre-commit run --all-files` becomes a gate that is green forever.
The run stays right; the silence goes.

## Numbers a later step can read

`--summary <FILE>` writes the end-of-run counts as one JSON object, whatever `--format` the run wrote its product in:

```console
$ ocomment check --format sarif --summary counts.json > ocomment.sarif
$ jq .removable_comments counts.json
14
```

`spec/summary.schema.json` is the schema.
The counts are the ones the run already made, so there is no second scan to pay for and no parsing of the product to get at them — and `comments_removed` is non-zero only for a `fix` that reached the disk.

With `--deny-skipped`, the summary includes `denied_skips` for working and staged files.
The count includes only skips that match the selected reasons.
Interactive fixes report denied skips after applying the edits you accept.
They leave skipped files untouched.

The GitHub Action exposes the count as `denied-skips`.
A denied skip leaves `findings-count` and `files-with-findings` empty.
The summary file still includes counts for the files the scanner read.

The `findings-count` output counts removable comments.
The `files-with-findings` output also includes files with rewrites or Rust summary warnings.
Use `exit-code` to decide whether `check` passed.
`findings-count`,
`files-with-findings`, `files-scanned`, `removed-count` and `summary-file` are available to later steps, and the job summary carries a table of the same numbers unless `step-summary: false`:

```yaml
- uses: 34dipity/OComment@v0
  id: comments
- if: steps.comments.outputs.findings-count != '0'
  run: echo "still ${{ steps.comments.outputs.findings-count }} to go"
```

A run that failed before it finished reports those outputs as **empty** rather than as zero: "none found" and "never looked" are different answers, and a gate downstream must not read the second as the first.

### Counting Rust summary decisions

Earlier versions counted files with removals or rewrites in the JSON field `files_with_findings`.
The count now includes files with a pending `rust-summary` decision.
A file with both a warning and an edit counts once.
To count only files with removals or rewrites, run `ocomment check --format json` with the same targets.
Count each file where `report.runs` contains a paragraph or a comment in `report.comments` has a `disposition.action` of `remove` or `rewrite`.

When sentence wrapping would split a long Rust summary, earlier versions proposed a rewrite.
For a file with only that change, `check` returned `1`, `diff` returned `1`, and `fix` returned `0` after writing the split.
Now `check` and `fix` return `1` until you resolve the warning.
Without a patch, `diff` returns `0`.
Use `ocomment check` in CI to require a decision even when no patch remains.

## Threads

`--jobs <N>` sets how many threads the run uses to walk, read and scan; `0` chooses one per core, which is the default.
The walk, the reads and the scans all take it from the same place, so one flag is the whole knob.
It was previously settable only through `RAYON_NUM_THREADS`, which is an implementation detail leaking as a user interface.

Output order does not depend on it.
The candidates a walk finds are sorted before any of them is opened, so two runs over the same tree write the same bytes however many threads they used.

## The published pre-commit hooks

The [hook manifest](https://github.com/34dipity/OComment/blob/main/.pre-commit-hooks.yaml) defines `ocomment-check`, `ocomment-tidy`, and `ocomment-fix`.
Each hook accepts text files, including proof sources, build scripts, and CI workflows.
See [choosing a scanner](languages.md#choosing-a-scanner) for ambiguous names such as `Proof.v`.
See [manifest checks](#keeping-the-hook-manifest-honest) for the validation commands.

## The YAML round trip

The one invariant no byte-level fixture can state: a YAML block scalar reads the lines below it, so the hole a removal leaves on a comment's line can be read back as part of a value.
`tools/yaml_roundtrip.py` strips thousands of generated documents under every layout and every policy and asks a real YAML parser whether they still mean the same thing.

The corpus and both enumerated sweeps run in full in CI: they are where the hazard lives, and they are the same documents on every run.
Only the pseudo-random set is cut there, because its cost is linear and its value is not — `python3 tools/yaml_roundtrip.py` runs the whole 2400 on demand, and `--seed` moves it.
Every pass is one `fsync` per rewritten file, so the tool overlaps them rather than waiting on them in turn.
