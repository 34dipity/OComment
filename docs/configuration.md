# Configuration

OComment reads `.ocomment.toml` version 1. Values are merged in this order:
built-in defaults, the XDG user file, the nearest project file, matching path overrides, and command-line flags.
Unknown keys and incompatible dialects are errors.
`ocomment config locate`, `show`, `explain`, and `schema` expose the resolved state.

The user file is `$XDG_CONFIG_HOME/ocomment/config.toml`, or the platform's standard config directory when `XDG_CONFIG_HOME` is unset.

```toml
version = 1

[files]
max_size = 33554432
hidden = false
follow_symlinks = false
ignore = true
include = []
exclude = ["vendor/**"]

[policy]
mode = "conservative"
layout = "lines"
keep_kind = ["directive"]
remove_kind = []
keep_regex = ["(?i)generated"]
remove_regex = []
force_invalid = false
force_protected = false

[git]
staged = false
index_only = false

[lsp]
on_save = false
diagnostics = true
code_lens = true

[languages.sql]
dialect = "postgresql"

[[overrides]]
paths = ["fixtures/**"]
policy = "all"
layout = "compact"
```

Normal repository walks honor `.gitignore`, `.ignore`, and `.ocommentignore`,
skip hidden files, binary files, symlinks, and files larger than 32 MiB.
An explicit file or directory bypasses the hidden and size limits.
Binary and symlink safety checks still apply.

Setting `files.follow_symlinks = true` permits read-only `check`, `scan`,
`diff`, and `fix --dry-run` operations to follow links.
A real `fix`, including an interactive one, refuses the whole transaction with exit code 2 if any selected path is a symbolic link; neither the link nor its target is changed.

A command that names no path walks the current directory under those normal limits; naming a path explicitly (`ocomment .`, `ocomment src`) is a request rather than a default, so it bypasses the hidden-file and size limits.

`files.include`, `files.exclude`, and every `[[overrides]].paths` glob is relative to the project root — the directory holding `.ocomment.toml`, or the repository above it — however deep in the tree the command is run from.

Passing `--config FILE` replaces normal XDG and project discovery: only the built-in defaults and that file are loaded.
Its parent directory becomes the root for globs and the plugin lock, while path arguments written on the command line remain relative to the directory in which OComment was invoked.

## Layouts

`layout` decides what a removal leaves behind.
It moves bytes, never decisions:
no comment is kept or removed because of it.

| Layout | What a removal leaves in place of the comment |
| --- | --- |
| `lines` | The default. The line terminators the comment spanned, so every following line keeps its number, and a single space where the comment was all that kept two tokens apart. |
| `columns` | As `lines`, plus spaces of the comment's own display width, so every following column keeps its number as well. A tab counts to the next multiple of eight. |
| `compact` | As `lines`, except that a line which held nothing but a removed comment goes away with it, terminator included, and the whitespace a removal would leave at the end of a line is trimmed. |

The table describes ordinary removals.
When removing a comment would join separate documentation runs, `compact` keeps a blank line between them.
When code shares a line with a comment, `compact` normally keeps the line ending, including CRLF or a missing final newline.
A line with two removed comments keeps its terminator because neither comment was alone on the original line.

Language rules take precedence when replacing a comment with whitespace would change the value or the parse.

- A YAML block scalar can absorb the line left behind by a comment that ends the scalar.
  Every layout removes the complete line in that case.
  See the [YAML rules](languages.md#anything-else) for the effect of trailing blank lines.
- Haskell and layout-sensitive proof languages preserve significant indentation and line breaks even under `compact`.
- Makefile comments leave line endings without padding that could change a variable value.
  In Bazel configuration files, `lines` and `compact` can remove a comment spanning multiple physical lines.
- XML, Jinja, and Go template comments leave no padding in any layout.
  Removing a multiline comment can change the next line number.

See [layout and migration](languages.md#layout-and-migration) for format-specific guidance.

[Policies and layouts](policies.md) shows all three on one sample.

## What a comment has to be, beyond its kind

A policy decides by kind, and a kind is a coarse thing to decide by.
A one-line `// NOTE:` explaining a decision and a forty-line essay above a function are both `line`, and a project that wants the first and not the second cannot say so with a policy.
`[policy.allow]` is the other axes.

```toml
[policy.allow]
tags = ["NOTE", "SAFETY", "INVARIANT"]
max_lines = 1
trailing = false
```

- **`tags`** keeps a comment the policy would have removed, when its text opens with one of these.
  Matched against the comment's *text* — delimiters removed,
  and the `*` a block comment's continuation lines carry removed with them — so one rule holds in every language.
  This is what `keep_regex` cannot do: a pattern is matched against the whole raw token, so `^//\s*NOTE` protects a Rust comment and silently fails to protect the identical rule written in Lua,
  where the token opens `--`.

  A tag is a word rather than a prefix: `NOTE` allows a note and does not allow
  `NOTEBOOK`. What may follow it is punctuation or space — `NOTE:`,
  `TODO(alice)`, `FIXME -` — or nothing at all.
- **`max_lines`** removes a comment, or a run of comments on consecutive lines,
  that occupies more lines than this.
  A run is measured rather than a single token because four consecutive `//` lines are four comments to a scanner and one paragraph to a reader, and the reader is right.

  A blank line ends a run: that is how a writer says the next remark is a
  separate remark. A limit that counted across one would be measuring the gap
  as well as the prose.
- **`trailing = false`** removes a comment sitting after code on the same line.
  It closes the obvious way around a rule about comments above code, which is to put the comment beside it instead.

### Limiting documentation

Set `max_doc_lines` to a positive integer to limit documentation in any language that recognizes it.
For example, the configuration keeps at most one line of documentation per run.

```toml
version = 1

[policy]
mode = "conservative"

[policy.allow]
max_doc_lines = 1
```

OComment counts consecutive `doc-line` and `doc-block` comments together.
The count includes each physical line once, even when two blocks share a line.
Adjacent comments can have spaces, horizontal tabs, form feeds, carriage returns, and at most one line feed between them.
A line without documentation ends the run.
Intervening code or a retained comment outside the documentation also ends the run.
A removable note beside a documentation comment leaves the count unchanged.
For example, two adjacent documentation lines exceed a limit of one even with a removable note beside the first line.
A full line of ordinary comments separates the runs.
A directive beside the documentation keeps its own protection and doesn't count toward the limit.
If a run exceeds the limit, `check` reports the entire run and `fix` removes the comments subject to the limit.
Wrapping respects the limit so a later pass can keep the text.

The default leaves documentation length unrestricted.
The `none` policy ignores the limit.
An explicit `keep_kind` or `keep_regex` still takes precedence.
Use `conservative` without an explicit documentation exemption to enforce the limit.
The ordinary `max_lines` and `trailing` rules still exempt documentation.

### Which comments the limits cover

They cut across the policy rather than under it: a comment failing one is removed whatever the *policy* said about its kind, a tag included.
A tagged comment still has to be short enough and still may not sit beside code.

Two things are out of their reach, and both for the same reason — the rules are about commentary, and neither of these is commentary.

**A comment somebody named outright.** `keep_kind` names a kind, and `keep_regex` matches complete raw comment tokens.
A regex match keeps the whole contiguous run of comments of the same kind.
A blank line, intervening code, or a kind change ends that run.
These named comments remain outside shape rules.
Style rules still apply to their surviving text.
This repository pins every GitHub Action to a SHA and writes the version beside it as a comment that Renovate rewrites — a `keep_regex` names it, and it has to sit beside the line it annotates.

**Protected comments.** License notices remain outside the line limits.
A directive is *addressed* to a tool, and a tool reads it where it sits: `x = 1  # noqa` silences a warning about that line and silences nothing a line above it.
The protections no policy reaches — a shebang, an encoding line, a directive the language or its build reads — are out for the reason they are always out.

## How a comment that survives is written

The rules above decide what stays.
`[style]` decides how what stays reads, and it is a table of its own for that reason: a comment that fails one of the rules above is *removed*, and a comment that fails one of these is *rewritten*.
One table whose entries have two different consequences is a table nobody can add to safely.

```toml
[style]
wrap = "sentence"
space_after_marker = true
trailing_whitespace = false
```

Every rule here is off unless you turn it on.
A formatter that starts reformatting a repository because it was installed is a formatter somebody uninstalls.

- **`wrap`** decides where the line breaks in a paragraph of comment prose go.
  `"preserve"` is the default and leaves every break where it is.
  `"unwrap"` undoes a break that only exists to keep a line short.
  `"sentence"` undoes those and puts one back after every sentence, so a diff reviews one sentence at a time and a line break means something.

  With `wrap = "sentence"`, OComment keeps a Rust documentation summary on one line if splitting the line could trigger [Clippy's `too_long_first_doc_paragraph`](https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/doc/too_long_first_doc_paragraph.rs).
  The `space_after_marker` and `trailing_whitespace` rules can still change spacing on the summary line.
  The check counts Unicode characters in the source after the comment marker.
  A proposed split in a summary longer than 200 characters produces a `rust-summary` warning.
  If `max_doc_lines` blocks the split, OComment skips the warning.
  Choose a shorter summary or start a separate paragraph.
  Later paragraphs still wrap.
  Use `--tidy` to fix formatting and leave removals for review.
  Both `check` and `fix` exit with status `1` when a Rust summary needs a decision.
  After `fix` writes changes, `review`, `human`, and `agent` show the new line number of each pending summary.
  The `agent` format lists only decisions that still need an answer.
  JSON reports keep the original byte offsets and line numbers.

  The unit is the *run*, not the comment.
  Four consecutive `///` lines are four comments to a scanner and one paragraph to a reader, and joining two of them moves the newline and the indentation between them — bytes that belong to neither comment.
  That is why a rewritten run is reported as one finding rather than as several, and why it is the one rule whose verdict is not any comment's.

  **A break after a clause is left where its writer put it.**
  A comma, a colon or a dash ends a clause, the rule allows a break after one, and a fixer that removed breaks its own checker accepts would not be a fixer whose output is its checker's fixed point.

  A great deal is passed through byte for byte, and deliberately: a fenced code block, an indented example, a table, a block quote, a heading — which in a Rust doc comment is a rustdoc section — a list item's own indentation, a documentation tag such as `@param`, and a link reference definition.
  A formatter that reflowed any of those has not tidied a comment; it has broken the page the comment was.

  A sentence ends at `。`, `！` or `？` wherever they occur, and at `.`, `!` or `?` only where white space follows and the word in front is not one that always carries one.
  That is what tells a sentence from a host name, a version number, an abbreviation and an initial in a name.
  Two lines of Japanese are joined without a space put between them.
- **`space_after_marker = true`** rewrites `//text` as `// text`.
  It says nothing about a comment that already has a space, and nothing about a marker with no text after it: a bare `//` is a blank line in a paragraph rather than a comment missing its space.
  It is deliberately timid about what counts as text — it acts only when the first character is neither white space nor ASCII punctuation — so a ruler like `////////` or `#####` or `//------` comes back unchanged.
- **`trailing_whitespace = false`** strips white space from the end of every line a comment covers, the last one included.
  A line comment's span ends where its text ends, so the spaces `// note   ` trails are inside it.
  What a *removal* leaves behind is the layout's business and is not touched here.

An `[[overrides]]` entry may carry its own `[style]`, which replaces the global one whole rather than merging into it, for the reason `[policy.allow]` does.

### What the style rules reach

Almost the mirror of the rules above, and the one place they disagree is the point.

| Kind | `max_lines` and `trailing` | `[style]` |
| --- | --- | --- |
| `line`, `block`, `html-comment` | yes | yes |
| `doc-line`, `doc-block` | no | **yes** |
| `license` | no | no |
| `directive`, `shebang`, `encoding`, `load-bearing`, `optimizer-hint`, `version-comment` | no | no |

The formatter preserves Rocq and EasyCrypt documentation blocks, including the EasyCrypt delimiters `(*& … &*)` and `(*^ … ^*)`.
In Rust, wrapping keeps `/*!` for inner documentation and leaves `/***` on ordinary blocks.
The formatter skips wrapping a block that contains a lone carriage return or would change again on a second pass.

An allowed tag can keep a documentation comment when the active policy would remove it.
For example, `||| NOTE: public API` in Idris starts with the tag `NOTE`.

A documentation comment is exempt from the length rule *because* it is documentation — it is as long as its content requires.
That same fact is why it is the first thing the style rules should reach: it is the prose in a repository that most readers actually read, and it is the prose nobody has a tool for.

A licence notice is out, and out more firmly than anything else.
It is a legal text quoted verbatim, and verbatim is the whole of its value; a formatter that tidied one would be changing a document the project does not own.
The directives and the preamble are out for the reason they are always out: a tool reads them, a tool is not a reader, and rewriting bytes something parses is how a tidy-up changes what a build does.

A comment whose bytes are not valid UTF-8 is never rewritten.
The engine does not decode a whole source, and a boundary guessed at inside bytes it could not read is how a formatter corrupts a file it was asked to tidy.

### Removing nothing

`mode = "none"` is the policy for a repository that wants the style rules and not the removals.

```toml
[policy]
mode = "none"

[style]
space_after_marker = true
trailing_whitespace = false
```

It sits at the weak end of the scale the other three already form, and it answers before the kind table rather than inside it, so every kind is kept for the same reason.
Saying this used to mean listing every comment kind under `keep_kind`, which is a setting that has to be revisited each time a kind is added: it said "these twelve kinds" when what it meant was "all of them".

It is the policy default and not the first word.
`remove_kind` and `remove_regex` still name comments outright, and a comment they name still goes.

### Taking stock of the convention

```console
$ ocomment tags
  INVARIANT	101
  NOTE	1482
  PERF	7
! XXX	4

Allowed and never written: SAFETY.

Written and not allowed: XXX (4). These are comments this run removes today;
add one to `[policy.allow] tags` to keep it, or to `[policy.allow.expiry]` to
keep it for a while.
```

A convention drifts in two directions and the report looks both ways.
A tag nobody writes any more is a line of configuration that protects nothing and reads like a rule; a tag people write that nobody configured is a comment the run removes today, which is usually the first anybody hears of it.
The `!` is the second kind.

An unconfigured tag alone leaves the exit status unchanged.
A skip named by `--deny-skipped` makes `tags` and `coverage` exit with status 1 after printing their reports.
`--format json` gives the same four lists as fields.

`tags --staged` and `coverage --staged` inspect each selected file in the Git index.
They read the whole file, including lines outside the patch.
Both reports inspect the working tree by default, even with `staged = true` under `[git]`.
Pass `--base REV` to select changed working files.
Relative paths start in the directory where you run the command.
Coverage lists unvisited files only for a directory walk.

A tag inventory with `--staged`, `--base`, or explicit paths reports its selection.
The JSON field `scope` holds `staged`, `base`, or `paths`, respectively.
The `unused` list covers only the files scanned in that selection.
Run `ocomment tags` from the repository root and check for skips before removing an allowance.

For checks and fixes, `staged = true` keeps the index as the input even if you pass `--base REV`.
Set `staged = false` before comparing working files with a revision.

The question it asks is not quite the one `tags` matches.
The rule asks *does this comment carry the tag `NOTE`?*, and `// NOTEBOOK entry` does not; the inventory asks *what word does this comment open with?*, and the answer there is `NOTEBOOK` — which is what you want to see, because that comment is one the run removes and the listing is where you would find out.

### Tags that are promises

A `TODO` is not the same kind of thing as a `SAFETY`.
One records why the code is the way it is and is true for as long as the code is; the other says somebody will do something, and saying so is not doing it.

A rule that treats them alike has to pick a bad answer.
Forbid the `TODO`, and nobody obeys it — the note is lost along with the nagging.
Permit it, and the repository ends up carrying one from four years ago that everybody has learned to read past.

```toml
[policy.allow.expiry]
TODO = "30d"
FIXME = "14d"
```

A tag here is allowed exactly as one in `tags` is, until the line carrying it reaches that age — and is a finding after that, every run, until somebody either does it or deletes it:

```console
$ ocomment check --explain src/pool.rs
src/pool.rs:44:1: removable line comment: // TODO: retry on timeout
    removed: `TODO` is a promise with 30d to keep it, and this line is 61d old ([policy.allow] in .ocomment.toml); do it, or delete the comment
...
1 comment past its deadline: 1 TODO. Do it or delete it.
```

The age is the age of the commit that introduced the line, read from `git blame`.
Writing one therefore costs nothing: a `TODO` you typed a minute ago belongs to no commit and has not started counting, and `"0d"` means the deadline starts at the next commit.
Ages are written `"14d"`, `"2w"`, or as a bare number of days; an hour is not a meaningful deadline for a line of source and a month is not a fixed number of days, so neither is accepted.

Three consequences worth knowing:

- **`ocomment fix` deletes an overdue promise**, because the rule is the same rule and `fix` applies the rules.
  That is the half of "do it or delete it" a machine can do.
- **`ocomment check --staged` never reports one.** A staged run judges the lines the commit adds, and a line the commit adds is new.
  The pre-commit gate is about what you are writing; the deadline is about what the repository has been carrying.
- **No repository, no clock.** Outside a Git repository, or on a file Git does not track, the age cannot be read and the comment is left alone.
  A deadline nobody can measure has not passed.

## Getting to a rule you cannot turn on today

A repository with eleven thousand comments and a rule it wants to reach has two bad options: turn the rule on and fail every commit, or leave it off and never arrive.
A ledger is the third.

```toml
[ratchet]
ledger = ".ocomment-ledger"
```

`ocomment ratchet --update` records what each file holds today.
`ocomment ratchet` checks the tree against that record and fails when a file holds **more** — and fails when it holds **fewer**, asking for the ledger to be updated.

Run `ratchet` with the same paths each time.
The command rejects `--staged`, `--base`, and a configured index selection.
A skip named by `--deny-skipped` stops the command before it reads or writes the ledger.

That second direction is what makes it different from a baseline file.
A baseline forgives what it recorded and says nothing once the work is done; a ledger that only noticed growth would eventually describe a repository that no longer exists.
Checked both ways, the number in the file is always the number in the tree, and the distance left to go is readable at a glance:

```
# 1674 comment(s) in 78 file(s) left to remove.
3 .dockerignore
54 src/legacy/session.c
```

It is deliberately not a suppression mechanism.
The entries carry no reasons,
no expiry dates and no per-comment granularity — a ledger is a measurement, and the moment it starts explaining itself it has become a second configuration file arguing with the first.

This repository does **not** run one, and that is deliberate.
It reached its own rules by fixing every comment that broke them rather than by recording how many did: `ocomment` over this tree exits 0, and the CI job that runs it is a gate rather than a report.
A ledger is for a repository that cannot get there today; a tool's own repository does not get to be that repository.

## Files another tool writes

A filename, suffix, or header can mark a file as generated.
OComment reads the rules from `spec/generated.toml`.
The header search ignores case and covers the first five lines.
The limit lets a file describe a generator marker later in its text without triggering a skip.

By default, OComment skips generated files, including files you name on the command line.
A staged run checks the contents of the index.
The default `--deny-skipped` accepts generated file skips.
Use `--deny-skipped=generated-file` to fail a check when a filename or header causes a skip.
Use `--include-generated` to scan the file instead.

To include generated files in all runs, use the project configuration.

```toml
[files]
include_generated = true
```

## Language exclusions

Set `enabled = false` for a language to exclude its files, even when a [plugin](plugins.md) handles the extension.
The [migration guide](languages.md#layout-and-migration) explains how shell exclusions affect Dockerfiles and Makefiles.

## Declarative language profiles

Profiles cover delimiter-based syntaxes.
An explicit language setting takes precedence over a configured profile.
A configured profile takes precedence over automatic detection, including the editor language identifier.
Within each set of profiles, an exact filename takes precedence over an extension.
A `filenames` entry can include directories, as in `.github/CODEOWNERS`.
Use `/` between components and omit empty components, `.`, and `..`.
OComment resolves relative filenames from the working directory and removes `.` and `..` components before matching.
Staged paths start at the Git worktree root.
The longest matching sequence of complete components at the end of the path wins.
Empty definitions are rejected while loading configuration, and so are two delimiters spelled the same way — nothing could choose between them.

One comment token being the *start* of another is not ambiguous and is not refused.
It is how a language spells a documentation comment: Gleam writes `//`, `///` and `////`, Haskell writes `--` and `-- |`, WIT writes `//` and `///`.
The scan takes the longest token that matches, so the order the delimiters are written in carries no meaning and an author cannot get it wrong.

```toml
[profiles.lisp]
extensions = ["lisp", "cl"]

[[profiles.lisp.line_comments]]
start = ";"
kind = "line"

[[profiles.lisp.block_comments]]
start = "#|"
end = "|#"
nested = true
kind = "block"

[[profiles.lisp.strings]]
start = "\""
end = "\""
escape = "\\"

[[profiles.lisp.protected_patterns]]
contains = "ocomment: keep"
reason = "local directive"

[[profiles.lisp.protected_patterns]]
contains = "lisp-build:"
reason = "read by the build"
tier = "load-bearing"
```

A protected pattern says how strongly it asks.
`tier = "tool"` is the default and the weaker one: the comment is recorded as a `directive`, every policy but `all` keeps it, and `all` is entitled to take it.
`tier = "load-bearing"` records it as `load-bearing`, which no policy removes and only `--force-protected` does.

The distinction is the one the built-in languages already draw, and a profile needs it for the same reason.
A profile describes a syntax OComment has no scanner for, so its author is the only one who knows whether a marker is read by their toolchain or by their linter — and removing the first changes what the build produces while removing the second changes what a tool reports.
Declaring the stronger tier is deliberate: a pattern that says nothing gets the weaker one, which is what every profile written before this field meant.

Complex lexical grammars should use a WASM scanner plugin instead.
A plugin returns the comment kind itself, so it can return `load-bearing` directly.

### The profiles OComment ships with

`spec/profiles.toml` defines the bundled profiles.
Run `ocomment profiles` to list the bundled and project profiles.
Run `ocomment coverage` to see which scanner or profile handled each file.

A profile can bring files into a check for the first time.
The configured policy applies to their comments.
For example, an override can preserve comments in selected pattern files.

```toml
[[overrides]]
paths = [".gitignore", ".gitattributes", ".github/CODEOWNERS"]
keep_kind = ["line"]
```

- **`github-codeowners`** recognizes [inline comments](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners) after whitespace in `.github/CODEOWNERS`.
  In other locations, `CODEOWNERS` uses the `hash-line` profile because [GitLab](https://docs.gitlab.com/user/project/codeowners/reference/) can read names after a hash on the same line.
- **`editorconfig`** reads `#` and `;` after spaces or tabs at the start of a line in [EditorConfig files](https://spec.editorconfig.org/#file-format).
  Markers inside a value stay in the value.
- **`indented-hash`** accepts spaces and tabs before `#` in `.gitattributes` and [`.helmignore`](https://helm.sh/docs/chart_template_guide/helm_ignore_file/).
- **`hash-line`** requires `#` in the first column.
  The profile covers `.gitignore`, `.ignore`, `.rgignore`, `.bazelignore`, and the OComment ledger.
  [Docker exclusions](https://docs.docker.com/build/concepts/context/#dockerignore-files) include `.dockerignore` and names such as `Dockerfile.prod.dockerignore`.
  Patterns such as `file#name` and `\#literal` keep their hashes.
- **`rocq-project`** handles `_RocqProject` and `_CoqProject`.
  A hash starts a comment outside a double-quoted argument.
  Quoted arguments can span lines.
- **`go-module`** is `go.mod` and `go.work`: `//` to end of line, no block comment, no string form a `//` could hide inside.
  Two markers in them are kept, at the strength each has earned.
  `// indirect` is addressed to `go mod tidy`, which puts it back, so it is a directive — every policy but `all` keeps it.
  `// Deprecated:` is put back by nothing: before the module declaration it is what `go get` warns with and what a proxy serves to everyone downstream, and inside a `retract` block it is the reason `go list -m -retracted` prints, so no policy reaches it.
  A profile matches a substring, so each also claims a comment that merely opens with the same words — which is the tier's other job, because a line of prose caught by `// indirect` is kept by a gate rather than put beyond every policy there is.
  `go.sum` and `go.work.sum` are not here: they are lock files, and `spec/generated.toml` is where a file another tool writes belongs.
- **`wit`** is the Component Model's interface language, which OComment's own plugin contract is written in.
  `///` documents the item below it and `//` is a remark, and the two are listed side by side.
  They could not be, once: a delimiter that was the start of another was refused as ambiguous, so WIT's documentation comments were reported as ordinary line comments and a default policy was entitled to remove them.
- **`gleam`** has three line comment forms and nothing else: `//` is a remark,
  `///` documents the item below it, and `////` documents the module.
  All three share a prefix, which is exactly what the longest-token rule exists for.

Reports now identify `.editorconfig` and `.gitattributes` with the `editorconfig` and `indented-hash` profiles.
Update filters that expected `hash-line` for either filename.
The human output of `ocomment profiles` lists `.dockerignore` for the exact name and `*.dockerignore` for the extension.

A `[profiles.<name>]` entry in your configuration wins over the shipped profile of the same name.

### Migrating from the bundled Haskell profile

OComment now detects `.hs`, `.hs-boot`, `.hsig` and scripts with a `runghc` or `runhaskell` shebang as `haskell`.
The `.lhs` and `.lhs-boot` extensions select the `literate-haskell` dialect.
Selecting `--language haskell` keeps the dialect inferred from the filename.
Use `--dialect standard` to read a literate file as plain Haskell.
Use `ocomment strip --language haskell --dialect literate-haskell` for literate source on standard input.
OComment runs without GHC.

OComment reads `TemplateHaskell`, `TemplateHaskellQuotes`, `QuasiQuotes`, and `MultilineStrings` in leading `LANGUAGE` pragmas.
It reads `-X` flags in order in `OPTIONS_GHC` pragmas, even when other options appear between them.
Pragma names can use any letter case, including the deprecated spelling `OPTIONS`.
The scanner recognizes quoted arguments and lists such as `["-Wall", "-XMultilineStrings"]`.
A flag passed to another tool through `-optP` leaves the Haskell extensions unchanged.
An option at the end of a pragma can take its argument from the next `OPTIONS_GHC` or `LANGUAGE` pragma.
`TemplateHaskell` and `TemplateHaskellQuotes` enable [Template Haskell brackets](https://downloads.haskell.org/ghc/9.14.1/docs/users_guide/exts/template_haskell.html) such as `[e| … |]`.
A qualified quasiquoter such as `[QQ.e| … |]` takes raw text.
A compact list comprehension such as `[x|x <- xs]` can start like a quasiquotation.

[MultilineStrings](https://downloads.haskell.org/~ghc/9.14.1/docs/users_guide/exts/multiline_strings.html) gives three consecutive double quotes a single role as a delimiter.
With `NoMultilineStrings`, adjacent quoted strings remain separate.
When project settings could change the interpretation, OComment edits only comments shared by the valid readings.

The line count, trailing comment, and `keep_regex` rules ignore Bird prefixes when deciding which comments belong together or share a line with code.
External scanners determine the comment boundaries for their compiler settings.
External scanner spans preserve line endings even when a span includes a line terminator.

Reports from the built-in scanner use `haskell` in place of `unknown`.
Update language filters and exhaustive Rust matches for `Language::Haskell` and `Dialect::LiterateHaskell`.
A project profile for the same paths still wins over automatic detection.
Remove that profile to use the built-in scanner, or select `--language haskell` explicitly.
