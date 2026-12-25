# Changelog

All notable changes to OComment will be documented here. The project follows
[Semantic Versioning](https://semver.org/) after the first public release.

## Unreleased

## [0.2.0](https://github.com/34dipity/OComment/compare/v0.1.0...v0.2.0) - 2026-12-25

### Added

- *(go)* recognize declaration comments and limit documentation runs ([#154](https://github.com/34dipity/OComment/pull/154))
- *(cli)* let checks reject generated file skips ([#143](https://github.com/34dipity/OComment/pull/143))
- *(cli)* preview style changes with diff --tidy ([#124](https://github.com/34dipity/OComment/pull/124))
- *(scanner)* protect proof and build syntax during comment edits ([#122](https://github.com/34dipity/OComment/pull/122))
- *(haskell)* preserve operators and layout across comment edits ([#115](https://github.com/34dipity/OComment/pull/115))
- [**breaking**] decide what a comment says, and write the half a machine can settle ([#64](https://github.com/34dipity/OComment/pull/64))
- read Go's module files ([#52](https://github.com/34dipity/OComment/pull/52))
- say which binary answered, and why a cached gate is not one ([#47](https://github.com/34dipity/OComment/pull/47))
- make `--explain` answer under the report it is asked of ([#44](https://github.com/34dipity/OComment/pull/44))
- make a report too large to read into one to navigate ([#43](https://github.com/34dipity/OComment/pull/43))
- [**breaking**] report the decisions a run asks for, not the lines it found ([#42](https://github.com/34dipity/OComment/pull/42))
- [**breaking**] make the deletion tool decide by what a comment promises, and answer the agent writing it ([#30](https://github.com/34dipity/OComment/pull/30))

### Fixed

- name the current GitHub login in links and release checks ([#179](https://github.com/34dipity/OComment/pull/179))
- *(cli)* locate review decisions before shortening the preview ([#172](https://github.com/34dipity/OComment/pull/172))
- *(cli)* keep edit guidance within the selected files and settings ([#171](https://github.com/34dipity/OComment/pull/171))
- *(agent)* keep suggested commands within the original selection ([#169](https://github.com/34dipity/OComment/pull/169))
- *(style)* report Rust summaries that need an editorial decision ([#162](https://github.com/34dipity/OComment/pull/162))
- *(edits)* keep blank lines and tab stops consistent after rewrites ([#159](https://github.com/34dipity/OComment/pull/159))
- *(go)* keep cgo export directives attached to functions ([#158](https://github.com/34dipity/OComment/pull/158))
- *(go)* protect cgo preambles on direct and grouped imports ([#156](https://github.com/34dipity/OComment/pull/156))
- *(scanner)* preserve inline Gitleaks allowances ([#152](https://github.com/34dipity/OComment/pull/152))
- *(cli)* honor Git file selections in tree reports ([#147](https://github.com/34dipity/OComment/pull/147))
- *(policy)* limit runtime comment exclusions to imported libraries ([#126](https://github.com/34dipity/OComment/pull/126))
- *(vue)* keep template comments within their source region ([#120](https://github.com/34dipity/OComment/pull/120))
- *(git)* apply the generated-file policy to staged files ([#86](https://github.com/34dipity/OComment/pull/86))
- *(detect)* let a profile claim outrank HTML markers ([#103](https://github.com/34dipity/OComment/pull/103))
- *(style)* keep a doubled opener out of the sentence reflow ([#101](https://github.com/34dipity/OComment/pull/101))
- *(core)* collapse inline comment whitespace ([#95](https://github.com/34dipity/OComment/pull/95))
- *(yaml)* preserve pinned action reference comments ([#93](https://github.com/34dipity/OComment/pull/93))
- *(core)* distinguish generic arrows from JSX ([#92](https://github.com/34dipity/OComment/pull/92))
- *(core)* preserve Biome suppression directives ([#91](https://github.com/34dipity/OComment/pull/91))
- *(core)* preserve comment blocks matched by keep patterns ([#90](https://github.com/34dipity/OComment/pull/90))
- *(markdown)* remove a fence's indentation before scanning its body ([#72](https://github.com/34dipity/OComment/pull/72))
- keep mise task headers as directives, and keep the suite off an inherited GIT_DIR ([#68](https://github.com/34dipity/OComment/pull/68))
- *(go)* require //go: and //line to begin at the comment marker ([#62](https://github.com/34dipity/OComment/pull/62))
- a `#` inside a pattern is not a comment ([#54](https://github.com/34dipity/OComment/pull/54))
- a gate that is off says so ([#51](https://github.com/34dipity/OComment/pull/51))
- say which one — which reader answered, which comment a finding is ([#48](https://github.com/34dipity/OComment/pull/48))
- when the policy is stricter than the kind, say so instead of guessing ([#46](https://github.com/34dipity/OComment/pull/46))
- give a profile's reader the classification every other reader runs ([#41](https://github.com/34dipity/OComment/pull/41))
- read what a `<style>` says it holds, and stop claiming it says nothing ([#37](https://github.com/34dipity/OComment/pull/37))
- read what a `<script>` says it holds before reading it as JavaScript ([#36](https://github.com/34dipity/OComment/pull/36))
- stop --force-invalid removing the code under an unterminated comment ([#35](https://github.com/34dipity/OComment/pull/35))
- count the files the walk never reached ([#33](https://github.com/34dipity/OComment/pull/33))
- ask whether a scan failed, rather than naming the severity that means it ([#45](https://github.com/34dipity/OComment/pull/45))
- ask every language what its toolchain reads, not just the load-bearing tier ([#38](https://github.com/34dipity/OComment/pull/38))

### Other

- *(cli)* verify diagnostic paths without a package-only warning ([#168](https://github.com/34dipity/OComment/pull/168))
- *(style)* replay the exact Rust reflow counterexample ([#150](https://github.com/34dipity/OComment/pull/150))
- *(rust)* limit core parser dependencies to development targets ([#140](https://github.com/34dipity/OComment/pull/140))
- *(deps)* update the similar crate to 3.3.0 ([#109](https://github.com/34dipity/OComment/pull/109))
- *(git)* batch staged object reads and protect partial edits ([#125](https://github.com/34dipity/OComment/pull/125))
- *(policy)* reject optional comments in project source ([#117](https://github.com/34dipity/OComment/pull/117))
- streamline maintenance and refresh dependencies ([#63](https://github.com/34dipity/OComment/pull/63))
- [**breaking**] make the task runner code, and let the compiler refuse a variant nobody classified ([#32](https://github.com/34dipity/OComment/pull/32))
- automate preparation and publish only product crates ([#17](https://github.com/34dipity/OComment/pull/17))
- *(tools)* type check all Python helpers and tests ([#176](https://github.com/34dipity/OComment/pull/176))
- *(assurance)* verify edit decisions with proofs and reference cases ([#174](https://github.com/34dipity/OComment/pull/174))
- name Renovate as the pin updater ([#74](https://github.com/34dipity/OComment/pull/74))
- name every field of every verdict, so a new one cannot go unsaid ([#40](https://github.com/34dipity/OComment/pull/40))

### Added

`ocomment diff --tidy` previews style changes in files, staged content, and standard input.
Run the preview in a separate step from the [GitHub Action](docs/ci.md#inputs).
The CLI prevents older action releases from treating a style preview as a removal check.

- OComment scans 104 built-in languages.
  [Proof files](docs/languages.md#checking-proofs-and-build-files) include Lean, Rocq, Agda, Idris, Isabelle, TLA+, and SMT-LIB.
  The CLI and editors recognize GitHub Actions, GitLab CI/CD, Jenkins, Dockerfile, Makefile, Bazel, and Terraform inputs.
  [Shell exclusions](docs/languages.md#layout-and-migration) still protect `Dockerfile`, `Containerfile`, `Makefile`, and `GNUmakefile`.
  Xcode support covers build settings, schemes, workspaces, test plans, and XML property lists.
  The `idris-package` dialect preserves dashes in package and dependency names in `.ipkg` files.
  Rust callers can list supported dialects with `Language::dialects()`.
  [Plugin routes](docs/plugins.md) preserve the comment rules for the detected language.
  Rust callers can use `PreparedScanner::scan_plugin_spans` to protect directives and preserve layout for matching comments.
  Staged fixes stop when a comment edit would cross an unchanged line.
  The `ratchet` command counts comments from the selected plugin.
- OComment recognizes `.ignore`, `.rgignore`, `.helmignore`, and Dockerfile-specific ignore files.
- The VS Code extension recognizes 154 language identifiers.
- Use `--stdin-filename` with `check`, `scan`, `diff`, and `strip` to select a language and configuration for a buffer.
  The command reads standard input and leaves the named file untouched.

- A second axis: what a comment *says*, as well as whether it stays.
  `[style]` is a table beside `[policy.allow]` rather than inside it, because
  the two have different consequences — a comment that fails a condition of
  survival is removed, and a comment that fails a style rule is rewritten — and
  a reader adding a rule to a table whose entries meant two different things
  would have to guess which they were adding.

  `wrap = "sentence"` is the rule this was built for: one sentence per line.
  A break that only exists to keep a line short is undone, a break after a
  sentence is put back, and a break after a clause is left where its writer put
  it — the checker accepts one, so the fixer may not remove it, or its output
  would not be its own checker's fixed point.
  `space_after_marker` and `trailing_whitespace` are the two cheap rules beside
  it. Every default is "do nothing": a formatter that starts formatting because
  it was installed is a rude one.

  A verdict is three-valued now. `Action` is `Keep`, `Rewrite` or `Remove`, and
  `Disposition::Rewrite` carries the bytes it would write, so the rule and the
  replacement cannot disagree. Where the answer is about a paragraph rather than
  a comment it is not on any comment at all: `ScanReport::runs` holds it, because
  joining two comment lines moves the newline and the indentation between them
  and those belong to neither.

  What a rewrite may touch is unchanged from what a removal may touch. The crate
  promises that the only bytes that move are the ones a comment occupied, and a
  reflow keeps that promise literally — the code around a paragraph, the
  indentation in front of it and the line ending after it are the same bytes
  afterwards. A fenced block, a table, a list item and its indentation, a
  rustdoc section heading, a link reference definition and a documentation tag
  are passed through byte for byte, and a paragraph ends at each of them.

- `[policy] mode = "none"`, which removes nothing.
  The way to say "tidy, do not delete" was to list every comment kind under
  `keep_kind`, which is a setting that reads as a list of exceptions to a
  decision nobody made.

- Markdown pages are prose too. `ProseOrigin::Document` is the same answer about
  a page's own paragraphs, which are not comments, and `docs/` is where the rule
  was first proved on something other than a comment.

- Haskell has a built-in scanner for scripts, modules, signatures, and literate source.
  GHC pragmas, script metadata, and Haddock documentation survive the default policy.
  Reports and Rust enums have changed as described in the [migration guide](docs/configuration.md#migrating-from-the-bundled-haskell-profile).
- The Gleam profile distinguishes ordinary, item, and module comments.

### Changed

Go comments that document declarations now count as `doc-line` or `doc-block`.
The `conservative` policy keeps them.
Set `policy.allow.max_doc_lines` to limit adjacent documentation lines.
Check [Go comment rules](docs/languages.md#go-comment-rules-after-an-upgrade) before running `fix` with `keep_kind` or `remove_kind`.

Rust code that lists every field in `AllowRules` must add `max_doc_lines: None` to keep the previous behavior.
The OCaml `allow_rules` record adds `max_doc_lines = None` for the same purpose.

[Style previews](docs/reports.md#previewing-style-edits) with `ocomment fix --tidy --dry-run` now report only planned style edits and diagnostics.
The `human` and `review` formats reserve standard output for the patch and send parse errors to standard error.
The summary counts files with style edits and omits removal advice.
JSON `decisions` and SARIF results omit removal findings, as do GitHub annotations.
The scan report still lists removal candidates.
JSON and agent instructions now label excerpts and point to the full patch.
Match the file and byte span to `files[].edits` for the complete replacement.
The agent format omits `RECHECK`, `TIDY-ALL`, and `REMOVE-ALL`.
In the `github` and `agent` formats, a valid working file with only removal candidates now yields exit status 0 instead of 1.

### Fixed

The `--staged` option batches Git object reads and treats each selected filename literally.
A staged fix ignores display settings when selecting added lines and stops if the index changes during the scan.
When Git detects a rename or copy, staged checks preserve comments on unchanged lines.
Staged commands respect relative `GIT_DIR` and `GIT_WORK_TREE` paths in subdirectories.

- The `editorconfig` and `indented-hash` profiles recognize comments after spaces and tabs.
  [The configuration guide](docs/configuration.md#the-profiles-ocomment-ships-with) lists affected files and report changes.
  Rust callers can use [the updated `LineDelimiter` fields](docs/library.md#versioning).
- The Dune scanner preserves `#|...|#` inside names.
- Git configuration files and opam manifests now use dedicated scanners that preserve comment markers in quoted values.
- Git and unified diff headers in `.patch` and `.diff` files prevent accidental detection of HTML in patch hunks.
- The Perl scanner recognizes the defined-or operator after array indexing and parenthesized expressions.
- Sentence wrapping keeps an isolated list marker separate from the following paragraph.
- The differential runner now uses `conservative` for fixtures that omit the policy.
- The previous policy table incorrectly listed `doc-line` and `doc-block` for removal under `conservative`.
  The CLI kept both kinds and license notices by default.
  The corrected table matches the existing behavior of the CLI and `Policy::default()`.
  To remove documentation and keep license notices, pass `--remove-kind doc-line --remove-kind doc-block`.
  `ScanOptions::default()` and `TransformOptions::default()` still use `standard` and remove both.
  To remove both with the CLI, pass `--policy standard`.

- The language server now honors explicit language and dialect settings when a file also matches a configured profile.
- Vue template scans now respect nested templates, quoted attributes, HTML comments, and `v-pre` regions.
  The scanner preserves markup displayed as text and recognizes child elements in SVG and MathML.
  It leaves Vue custom blocks and expressions with possible HTML character references unchanged.
  The HTML comment policy still applies inside a root `<template v-pre>`.
  Incomplete block end tags and mismatched template elements prevent edits by default.
  An unfinished expression can no longer produce overlapping comment ranges in a later block.
- The Rust scanner recognizes a vertical tab after a Perl POD directive, matching the OCaml scanner.

Compact layout now retains the longer whitespace run around an inline block comment.
Removing `1 + /* note */ 2` produces `1 + 2` while preserving indentation, token boundaries, and the other layouts.
HTML comments keep their existing whitespace behavior.

- GitHub Actions version, tag, and branch annotations beside full commit pins remain tool directives.
  Ordinary YAML comments and annotations beside unpinned values retain their policy behavior.
  Workflows and composite actions no longer need a `keep_regex` workaround for those annotations.

- TSX generic arrows with constraints, commas, or default types keep their TypeScript lexical goal.
  Plain JSX and its unfinished-tag diagnostics keep their existing behavior.
  Type-parameter comments remain visible to full and incremental scans.

- Biome suppression headers remain tool directives in built-in readers and declared profiles.
  Exact keywords protect all four forms without protecting longer words or mentions inside prose.
  Block comment lines and incremental edits follow the same classification.

- A `keep_regex` match preserves its whole contiguous same-kind comment block.
  Blank lines, intervening code, and kind changes end the block.
  Explanations and incremental edits follow the same decision, while style rules still apply to the kept text.

- A fenced code block indented under a list item is read the way CommonMark reads it.
  Up to as many spaces as the opening fence is indented come off each line of the body, and a tab that crosses that column leaves the rest of its width as spaces.
  The body was scanned with the indentation still on, so a heredoc terminator written at the fence's indentation was not one, and the page was reported as invalid syntax with exit status 2.
  Spans still name the bytes on the page, so `fix` removes a comment in such a block where it stands.

- A mise file task's header is a load-bearing directive in every language.
  mise and its `usage` library read `#MISE`, `#USAGE`, `#[MISE]` and `#[USAGE]` — and the same after `//` — case-sensitively from the raw line, and `#MISE depends=`, `dir=` and `#USAGE flag` decide what the task runs and which arguments it accepts.
  They were read as prose, so `ocomment fix --tidy` under `wrap = "sentence"` joined a `#MISE` line and the `#USAGE flag` line under it into one `# MISE` line, and the task stopped declaring the flag.
  They are now kept by every policy, including `--policy all` without `--force-protected`, and end a paragraph as `# shellcheck` does, while `# mise installs the runtime` and `# Usage: audit` stay prose.

- The test suite runs on the systems this repository publishes a binary for.
  `cargo test` ran on Linux alone while `release.yml` shipped
  `x86_64-pc-windows-msvc`; what Windows CI measured was that the crate builds
  and prints its version. Because that job went green the whole run went green,
  and a reader takes a green run for *Windows passes* — which is worse than
  claiming nothing, because the ground for it is nowhere in the output.

  The first thing it found was already known to one person who had run it by
  hand: `a_first_segment_that_reads_as_a_drive_letter_is_disambiguated` asked a
  question with two right answers. `c:/a.rs` names a directory called `c:` in a
  POSIX checkout and the root of a drive on Windows, `std::path` says so, and
  the SARIF location follows — under `%SRCROOT%` with a `./` on one system,
  under no base on the other. The implementation was right on both; the test
  held one system's answer and nothing had ever asked the other. It now asks
  each, and a second case pins `under_source_root` itself, because both halves
  would pass if that function simply stopped answering.

- `sync_parent` is split by system instead of guarding its body, so the Windows
  build no longer warns about a parameter the arm that does nothing cannot use.
  Taken from an abandoned branch.

### Fixed

- A Go comment that opens with the word `go:` or `line ` after a space is
  prose, and both implementations were reading it as something the build
  requires. `// go:generate is what this line is about` was kept as
  load-bearing — out of reach of every policy short of `--force-protected` —
  and `--explain` said the language or its build required it. The suppression
  worked and its reason was false, which is the harder half to notice: nothing
  misbehaves, a sentence simply cannot be deleted and the tool explains why in
  terms of a rule that does not apply to it.

  Go reads `//go:` and `//line ` only at the marker itself. `// +build` is the
  opposite — the older build constraint, where the space is part of the form —
  and staticcheck's `lint:ignore` and `lint:file-ignore` stay on the trimmed
  text, because they are a tool's directives rather than the compiler's, which
  is the distinction the whole fix is about.

  The rule is Go's rather than this repository's, so it is recorded in
  `spec/fixtures/v1/` as a case rather than only in two scanners: two readers
  written from the same wrong understanding agree with each other perfectly,
  which is how this passed 509 differential fixtures.

### Changed

The repository permits only comments required for builds, public APIs, CLI help, licenses, or tool behavior.
Tests and specifications keep their input comments.

- The three dependency groups Dependabot proposed, taken after checking them
  rather than because a bot asked.

  **Rust** (#23): `smallvec`, `toml`, `wasm-encoder`, `wasmparser`, `wast`,
  `wat`. Scoped to what the bot named rather than a full `cargo update`, which
  moved 54 packages.

  **Actions** (#24): `actions/deploy-pages` v5.0.1, `anchore/sbom-action`
  v0.24.2, `docker/setup-qemu-action` v4.3.0, `github/codeql-action` v4.38.0,
  `ocaml/setup-ocaml` v3.8.0. Every new digest was checked against the tag its
  publisher says it is; the `setup-ocaml` one carried a `v3` label, and asking
  which release it actually is turned up v3.8.0.

  **npm** (#50): `vscode-languageclient` ^10.1.1, `@types/node` ^22.20.2,
  `ovsx` ^1.2.0, `typescript-eslint` ^8.70.0.

  Both lockfiles were asked again afterwards: 733 pinned versions, the same
  three recorded advisories, nothing new.

### Added

- `tools/check_advisories.py` holds both lockfiles to a ledger of advisories
  somebody decided about. Dependabot raises alerts here and they are worth
  having, but an alert arrives after a merge and can be triaged away: both `qs`
  advisories had been raised and auto-dismissed as low-impact development
  dependencies, so a run asking for open alerts saw none while the lockfile
  still carried them.

  It asks OSV — which aggregates RustSec and the GitHub Advisory Database —
  about every version in `rust/Cargo.lock` and
  `editors/vscode/package-lock.json`, and fails in both directions. An advisory
  nobody has written down fails, because somebody has to decide about it. A
  ledger entry OSV no longer reports fails too, because a list that only grows
  ends up describing a repository that no longer exists, and an exemption kept
  past its reason is one nobody is reading.

  Nothing is classified automatically. OSV does not carry RustSec's
  `informational` flag, and the difference between "unmaintained" and
  "exploitable tomorrow" is a judgement about this project rather than a field
  to read — so the three unmaintained crates reached through the WASM plugin
  host each carry the argument for themselves.


- `tools/check_action_pins.py` asks the upstream repositories whether the
  reviewed action pins are true. The table beside it settles everything a file
  here can be wrong about — SHA-pinned, reviewed, same digest, same version
  comment — and cannot settle the one thing that matters most: whether a digest
  really is the version it is labelled with, which lives in somebody else's
  repository. A mistyped digest that happens to be a real commit, or a bump
  whose label does not match the commit it carries, leaves this repository
  perfectly self-consistent and running code nobody looked at.

  It runs in CI without a flag and in `preflight` with `--best-effort`, because
  a laptop is allowed to be in a tunnel and a gate is not. `--best-effort` names
  the pin it could not read rather than folding the gap into a count, and reads
  with the token `gh` already holds when the environment has none: twenty pins
  exhaust an unauthenticated hour in three runs, and a local gate that fails for
  that reason is one a developer learns to ignore.

  It found one on its first run. `ocaml/setup-ocaml` was pinned as `v3`, a
  moving major that names whatever its publisher last pointed it at rather than
  the commit under review; the pin is `v3.7.2` and now says so.

### Fixed

- `qs` moves to 6.16.0, past two moderate advisories: a denial of service
  through an attacker-controlled `isBuffer`, and an array-limit bypass through
  comma parsing in bracket keys. It reaches the extension through
  `typed-rest-client` under `@vscode/vsce`, which is a development dependency
  and is also what packages and publishes the `.vsix`.

  Both had been raised here and **auto-dismissed** as low-impact development
  dependencies, so a run asking for open alerts saw none. That triage is
  defensible — the tool talks to a marketplace rather than to anybody's input —
  but `^6.9.1` already permitted the fixed version, so the whole of the exposure
  was a lockfile that had not been asked.

- A `#` inside a `.gitignore` pattern is part of the pattern, and a default
  `fix` was removing it along with the rest of the line. Git gives `#` one rule
  in these files — it opens a comment as the first byte of a line and nowhere
  else — and the profile that reads them opened one anywhere:

  | before | after `ocomment fix` |
  |---|---|
  | `file#name` | `file` |
  | `\#literal-hash` | `\` |
  | `trailing  # not a comment in git` | `trailing` |

  So the file stopped ignoring what those lines named, which is a change to
  what every later run of every tool sees. The re-scan that guards each write
  passed, because the result still lexed and was still idempotent: nothing in
  it could know the file now means something else.

  Both scanners support `requires_line_start` on `LineDelimiter`.
  The `hash-line` profile applies the rule to ignore files, the ledger, and most `CODEOWNERS` files.
  The `github-codeowners` profile recognizes inline comments in `.github/CODEOWNERS`.
  Git configuration and opam scanners handle inline comments in `.gitmodules` and `.opam`.

  **If you ran `ocomment fix` over a pattern file with a build that had the
  bundled profiles, check it.** The lines at risk are the ones with a `#` in
  them that does not open the line, and a diff is the quickest way to see
  whether any were shortened:

  ```console
  $ git log -p --  .gitignore .gitattributes .dockerignore CODEOWNERS
  ```

  Nothing else could have been touched: a file with no such line was already
  read correctly, and every other reader in the tool already applied this rule.

- `--deny-skipped` refuses a reason it does not know. It matched free text
  against the label the report gives a skip — and that label contains a space,
  so `--deny-skipped unknown-language`, the spelling of every other value this
  tool takes and the one its own help implies, matched nothing, was accepted,
  and left the gate open at exit 0. A gate that is off because of a typo is the
  failure this flag exists to prevent, one level up from where it prevents it.

  The reasons are now a closed list that `--help` prints — `unknown-language`,
  `unreadable`, `too-large`, `binary`, `language-disabled` — and a test holds
  each of them to a skip the report actually produces, so a reason cannot be
  added to the flag and to nothing else. A generated file stays absent
  deliberately: being passed over is what should happen to one.

  The value now needs an `=`. An optional value that is not anchored to one
  eats the path behind it: `--deny-skipped .` read `.` as a reason and the run
  walked the default target by luck rather than by request. `--deny-skipped`
  bare and `--deny-skipped=unknown-language .` both work; the form without the
  `=` fails loudly on the path it cannot find.

- An `[[overrides]]` block whose globs match no file is reported. The check
  that catches a `keep_regex` written against text no comment holds was silent
  about the globs that decide which files a policy applies to — and that is the
  worse one to get wrong quietly, because an override is how a project exempts
  files from a rule it keeps everywhere else. A glob one character off the name
  of a file sitting right there leaves the wider rule in force over exactly the
  files somebody had decided it should not cover, while the settings under it
  still read as though they were doing something.

  Said with the count it was measured against — `matched none of the 218 files
  this run reached` — because it is a statement about the run: a glob for
  `.gitignore` is right to match nothing in a walk that met no `.gitignore`.

- A report headline no longer counts the files it skipped as files it scanned.
  `files + skipped` was being printed as `scanned` in three places — the
  `review` headline, the `fix` headline, and the first line of `--format
  agent` — so a run that could read two of seven files opened with `7 scanned`
  while `ocomment coverage` said `28.5%` and the end-of-run summary, three
  lines below, said `2`. The error was always in the direction that makes a
  gate look wider than it is, and the `agent` line carried it to the reader
  least able to check it. The headline now reads `2 of 7 files scanned`, the
  agent line names the unread files beside the count rather than inside it,
  and a source guard keeps the addition to the one function that knows what to
  call the result.

- Every report says which reader answered for a file. A file read by a
  declarative profile carries `Language::Unknown`, because no built-in language
  claimed it, and `ProcessedFile` dropped the profile — so `--format json`
  reported `"language": "unknown"` for a file the run had just read from end to
  end, and `coverage` counted it as scanned with nothing to distinguish it from
  a `.rs`. `read_by` is now on every file in the machine formats
  (`{"kind": "profile", "name": "hash-line"}`), and `ocomment coverage` splits
  its scanned total by reader. This is what makes a release that adds a profile
  legible: the files it newly reads move out of a skip reason and into a named
  reader, and the size of that move is the size of the change to what the gate
  covers.

- A finding is identified by the comment it was built from, not by the line
  that comment sits on. Two removable comments share a line whenever one of
  them sits beside code — `let x = 1; /* directive */ /* prose */` is two
  findings — and every report named both of them `a.js:1`:

  - `--explain` fetched the verdict by line, got the first comment for both,
    and explained the plain comment as `this one a \`directive\``. That is the
    one thing `--explain` exists to be checked on, and everything around it —
    the decision, the setting that would keep it, the code above it — was
    right, which is what kept it standing.
  - `--format json` produced two findings identical in every field, so a
    reader could neither tell them apart nor act on either.
  - `review` and `agent` printed the same locator twice with the same source
    line under it.

  A finding now carries the bytes it covers. The machine format gained `span`
  and `column`, and the text formats put the column after the line when
  something other than whitespace is in front of the comment — which is exactly
  when a line stops naming one finding, and never for a merely indented one.

- `docs/configuration.md` said `ocomment languages` lists the shipped profiles
  beside the built-in languages. It never did, and no test asked it to.

- `ocomment ratchet` printed `1 file(s)` and `1 entr(ies)`. The pluralizer every
  other count goes through documents itself as the one every noun passes, and
  these two were written by hand around it — one because the verb had to agree
  and one because `entry` is irregular. Both now read as sentences: `1 file
  holds more than the ledger allows`, `The ledger is out of date in 1 place`.

- `ocomment coverage` counts the files the walk never reached. It reported the
  share of what it *walked*, so a run that read one file of three said
  `100.0%` — and since `[files] hidden = false` is the default, the files it
  had not walked were every `.github/workflows/*.yml` in the repository. A skip
  is a file the walk reached and passed over and has always been reported; this
  is the other thing, and nothing reported it because nothing met it.

  Each reason names the line a reader would change: `[files] hidden`,
  `[files] include`/`exclude`, `[files] max_size`. A file a `.gitignore`
  excludes is deliberately not counted — that is build output, and a percentage
  over a hundred thousand object files would mean nothing.

  Found by walking a fresh project through its first five minutes with the
  tool, which is the one thing this repository's own gate can never do for
  itself: it has `hidden = true`.

### Added

- `go.mod` and `go.work` are read, by a bundled `go-module` profile. They take
  `//` to end of line and nothing else — no block comment, no string form a
  `//` could hide inside — so a delimiter list describes them completely. A
  repository gating on this tool was not reading them at all; in the one this
  came from that is 32 of the 166 files a run passed over.

  Two markers in them are kept, at the strength each has earned.
  `// indirect` is addressed to `go mod tidy`, which writes it and puts it back
  when it is gone, so it is a directive: every policy but `all` keeps it, and a
  default `fix` no longer proposes deleting it from every `require` line.
  `// Deprecated:` is put back by nothing — before the module declaration it is
  what `go get` warns with and what a proxy serves to everyone downstream, and
  inside a `retract` block it is the reason `go list -m -retracted` prints — so
  no policy reaches it.

  A profile matches a substring and cannot say *this is the whole comment*, so
  each marker also claims a comment that merely opens with the same words. That
  is the tier's other job: a line of prose caught by `// indirect` is kept by a
  gate rather than put beyond every policy there is.

- `go.work.sum` joins `go.sum` in the generated catalogue. Both are written by
  the Go toolchain and neither is anybody's to edit.

- `ocomment profiles` lists the declarative profiles this build and this project
  can read with — `hash-line`, `dune`, `wit`, and any the configuration adds —
  with the ones the project declared or replaced marked as its own, compared by
  value rather than by name so a replacement is not reported as the shipped
  one. It is a listing of its own rather than rows in `ocomment languages`,
  which is `spec/languages.toml` rendered and stays that: a profile is not a
  built-in language and `--language` does not take its name.

- `--base <REV>` checks only the working-tree files that differ from that
  revision's merge base with HEAD. The merge base and not the tip: on a branch
  several commits behind its trunk a plain diff reports every file the trunk
  changed as well, and a gate that reported those would be asking this branch
  to answer for somebody else's work. A path named beside it narrows it
  further, and unlike a path named on its own it keeps the walk's limits — a
  generated file the branch touched is still passed over.

- A run that examined nothing says so. `--base` with no changed files and
  `--staged` with nothing staged both report nothing and exit 0, which reads
  exactly like a clean tree; that is how `--staged` under
  `pre-commit run --all-files` becomes a gate that is green forever. Both runs
  stay correct and the silence goes.

- `--summary <FILE>` writes the end-of-run counts as one JSON object, whatever
  `--format` the run wrote its product in, against the new
  `spec/summary.schema.json`. The counts are the ones the run already made, so
  there is no second scan and no parsing of the product to get at them.

  The GitHub Action uses it for `findings-count`, `files-with-findings`,
  `files-scanned`, `removed-count` and `summary-file`, and writes a table of
  the same numbers to the job summary unless `step-summary: false`. A run that
  failed before it finished reports those outputs as empty rather than as zero:
  "none found" and "never looked" are different answers.

- `--jobs <N>` sets how many threads the run uses to walk, read and scan. The
  walk is parallel now — `ignore`'s own parallel walker, then the reads and the
  language detection across a thread pool — where it used to read every file on
  one thread before any scanning began. Measured on this repository, 176 files:
  33 ms on one thread, 16 ms on eight. Output order does not move: the
  candidates are sorted before any of them is opened, so two runs over the same
  tree write the same bytes however many threads they used. The count was
  previously settable only through `RAYON_NUM_THREADS`, which is an
  implementation detail leaking as a user interface and was documented nowhere.

- `--explain` works with `--format json` and `--format jsonl`, which carry the
  rule as fields rather than as the sentence the human report composes: `rule`
  to match on, `detail` as prose, `setting` naming the table and file it was
  written in, and `next_step` when a flag would overrule it. SARIF and the
  GitHub workflow commands still refuse it, because neither has anywhere to put
  it.

- `rust/ocomment-core/tests/layout_format.rs` asks `gofmt` and `rustfmt`
  whether the bytes a removal leaves are bytes they still call normal. The
  answer is `compact` and only `compact`, in every position a comment can sit;
  `lines` and `columns` never conform and are not meant to, because the empty
  line and the padding are what they promise. That table is pinned in both
  directions, so a layout that stopped conforming fails and so does one that
  started.

- `cargo xtask verify-local` checks edits, comment protection, incremental scans, and write recovery with targeted mutations.
  Rejection tests exercise invalid inputs and incomplete results directly.

- `cargo xtask preflight` runs everything CI checks that a laptop can, in the
  order that fails soonest, and `lefthook install` wires it into `pre-push`.
  Waiting eight minutes to be told about a stale manual page is not a review
  cycle. `tools/check_ci_contracts.py` holds the script against
  `.github/workflows/ci.yml`, so a gate added to CI cannot quietly stop running
  locally — and it now also fails when `docs/SUMMARY.md` lists a chapter Git
  does not track, which is how `docs/agents.md` reached CI unpushed, hidden by
  a global ignore that most repositories want.

  `differential`, `release-check` and `package-list` are tasks too, so the only
  shell script left in `tools/` is the one the release workflow runs, and
  `check_ci_contracts.py` fails on a new one. A task runner is code: the code
  that decides what a gate does should be read and typed by the same toolchain
  as what it gates, and a shell step is the one thing here that would not
  survive the Windows job it stands in for.

- `ocomment tags` counts what this tree's comments actually open with and says
  which way the convention has drifted: a tag the configuration allows that
  nothing writes, and a tag people write that nothing allows — the second being
  comments the run removes today, which is usually the first anybody hears of
  it. It reports rather than gates, as `coverage` does. `ocomment_core::comment_text`
  is published so a caller reads a comment's text the way the tag rule does.

- `[policy] protected` names the markers your own tools read, and decides what
  those comments *are*. The catalogue knows the tools everybody uses and cannot
  know yours, and `keep_regex` cannot stand in for one: a pattern holds a
  comment back and leaves it an ordinary line comment, so `--policy all` —
  having said it would take every comment — takes it, and a build that read the
  marker stops reading it. An entry records it under a kind instead:
  `tier = "tool"` makes it a `directive`, which every policy but `all` keeps,
  and `tier = "load-bearing"` makes it one no policy reaches. `reason` is what
  the report prints, in your words. The same field a declarative profile
  carries, applied to every file rather than to one format.

### Changed

- `clippy::wildcard_enum_match_arm` is denied across the workspace, and the
  `ocomment` crate inherits the workspace lints at all — it never had, so
  `missing_docs` had not applied to it either. Twenty-one arms went; five of
  them were latent wrong answers rather than noise, including a `_ =>` that
  explained any comment kind added later as *load-bearing* and another that
  gave one the keep reason of a policy that had not decided it. Two `_ =>`
  arms over `Language` became lookup tables instead, which is better code than
  the twenty-nine-variant arm the lint asks for.

  The internal runtime is the one exception and it is a path rather than a
  judgement: it is upstream-derived, so a rule about the decisions *this*
  program makes does not reach it, and rewriting its match arms would put a
  patch between us and every version we take next.
  `rust_sources_do_not_suppress_lints` now carries that one path, compares the
  list exactly, and requires the suppression to be an `expect` rather than an
  `allow`: a suppression that has outlived its subject is indistinguishable
  from one that is still working, and `expect` fails the build the day the lint
  stops firing.

  `check_ci_contracts.py` fails when a workspace member does not inherit the
  lints at all. `[workspace.lints]` does nothing on its own — a member has to
  opt in — so a member that forgets is silently outside every rule the
  workspace states, which is what had happened. Both that rule and the
  shell-script one are watched refusing something on every run: a rule whose
  subject has been removed reports `ok` for the same reason an empty room is
  quiet, and that is not the gate working.

- `--format json` and `--format jsonl` no longer carry the source map unless
  `--source-map` asks for it. It is one segment per unchanged run of bytes, so
  a file with twenty-five comments in it produced several hundred lines of a
  report the caller had chosen *because* it was the machine format. `edits` is
  unchanged and still always present.

- This repository passes its own gate at zero. It previously ran a ledger
  against `max_lines = 1` with 1674 comments above the line, which is the
  feature working as designed and the wrong use of it here: a tool whose own
  repository cannot pass its own rules is arguing that the rules are
  unreasonable. The rules are now a tag on every comment, `max_lines = 8`,
  `trailing = false`, and deadlines on `TODO`, `FIXME` and `HACK` — and every
  comment that broke one was fixed rather than recorded.

  What made that reachable is that documentation is exempt from the length
  rule, because it is documentation. The long rationale that used to sit in
  `# NOTE:` blocks at the head of `spec/*.toml` is in `docs/` now, where a
  reader finds it; the long `// NOTE:` blocks in front of a Rust item are `///`
  doc comments, the OCaml ones are `(**`, and the Python ones are module
  docstrings. The rest was compressed. The rule is not "explain less", it is
  "explain where a reader will look".

  The ledger itself is unchanged and still documented: it is for a repository
  that cannot get there today.

- `[[overrides]]` may carry its own `[policy.allow]`, replacing the global one
  whole for the paths it matches. A subtree with a different convention could
  set a policy and a pattern list and not the rules about a comment's shape,
  which is the half a tag convention actually lives in.

### Fixed

- `--explain` no longer contradicts the line above it. A comment kept by
  `[policy.allow] tags` was reported as `kept line comment` with
  `removed: policy \`conservative\` removes ordinary comments` underneath, and
  one taken by `max_lines` was explained as an ordinary policy removal with no
  mention of length. The cause was structural: the three shape rules are
  decided over the whole file — how long a run is, whether code sits before a
  comment — and the explanation was re-derived from the comment's own bytes,
  which cannot see any of that. The scanner now records the rule it reached
  (`ShapeRule`) and the explanation reads it, so the two cannot disagree. Both
  fields are written from one value, and the option sweep that was supposed to
  catch this now destructures `ScanOptions` exhaustively, so a rule added later
  fails to compile until it is covered.

- A blank line ends a run of comments. `max_lines` measures a run of adjacent
  comments as one paragraph, and it was counting across blank lines: `// a`,
  five blank lines and `// b` came to seven lines of commentary with nobody
  having written a long comment. A blank line is how a writer says the next
  remark is a separate remark.

- A tag is a word rather than a prefix. `tags = ["NOTE"]` allowed `NOTE` and
  also allowed `NOTEBOOK`, which is a way through a project's own convention
  that reads like a typo. What may follow a tag is punctuation, space, or the
  end of the text.

- The shape rules no longer reach a comment somebody named outright or one that
  is not prose. `keep_kind` and `keep_regex` are a project saying *keep exactly
  this* and a shape rule is a project saying *keep things like this*; the
  specific wins. This repository pins every GitHub Action to a SHA and writes
  the version beside it as a comment Dependabot rewrites, and `trailing = false`
  was taking all of them with no way to have both settings mean what they say.
  Directives are out for a sharper reason: `x = 1  # noqa` silences a warning
  about the line it is on and silences nothing a line above it, so removing one
  for being trailing would change what the build does.


- A `keep_regex`, `remove_regex`, `keep_kind` or `remove_kind` that matched
  nothing is reported instead of being left silent. This is the failure that
  looks like success: a pattern you believe is holding a comment back, which is
  not, and which `fix` therefore removes. The one this came from was
  `^\s*swiftlint:` — written against the text of the comment and matched
  against the whole token, so the `^` is anchored in front of a `//` that is
  always there and the pattern can never match. Nothing said a word about it.
  A run now names every setting that met no comment, says where it was written,
  and adds the sentence that turns the report into a fix: a pattern is matched
  against the whole comment token, so `^` is the comment's own first byte.

  The report goes to standard error beside the summary, so a `--format json`
  consumer keeps a clean pipe, and `-q` drops it with every other note. It is
  asked of a run that walked a directory and not of one over named files: a
  walk is the caller saying *everything under here*, so a pattern that met
  nothing in it is doing no work, while a pattern with nothing to say about one
  named file has not thereby failed.

- `ocomment config explain` names every `keep_kind`, `remove_kind`,
  `keep_regex` and `remove_regex` it resolved, and where each one was written,
  with the index the reports above count from. It used to print three lines —
  precedence, root, policy and layout — and so explained a configuration
  without naming anything the configuration said.

- `layout = "compact"` no longer lengthens a run of blank lines. A comment set
  off by a blank line above and another below is three lines of file for one
  comment; taking only the middle one left the two blanks touching, a run one
  line longer than the file ever had. A removal now leaves `max(before, after)`
  blank lines behind, where `before` and `after` are the runs it was standing
  between — so the blank lines above a removal are never touched, no more are
  taken than followed the comment, and two lines of code that had a blank line
  between them still do. `swift-format` reported the old output as `[RemoveLine]
  remove line break`, `gofmt` closed the gap and `rustfmt` collapsed it, which
  meant `ocomment fix` had to be followed by a formatter to finish its own edit.
  On OComment's own Rust sources under `--policy all`, this takes back 12 blank
  lines across 6 of 59 files.

- The JSON formats carry the position and the text of every comment and
  diagnostic: `line`, `column`, `end_line`, `end_column`, and the comment's own
  bytes under `text`. A byte span is what a patcher needs and not what a
  reporter needs, so a caller that chose `--format json` because it was the
  machine format had to reopen the file and count line breaks to say where a
  finding was — work the run had already done for the prose it does not read.
  Positions are one-based, columns are counted in bytes as everywhere else, and
  `end_line`/`end_column` address the byte after the last one, matching the
  half-open span beside them. `--no-preview` leaves `text` out, which is how a
  report over a large tree stays small.

- `--format github` annotates a removable comment at the level its run's exit
  status justifies: `::error` from `check` and `diff`, which answer a finding
  with 1, and `::notice` from `scan` and `fix`, which end at 0 whatever they
  find. A gate that failed on the 1 was posting notices about the very comments
  it failed over, which reads in the checks tab as though nothing had gone
  wrong — and GitHub folds a notice away where it surfaces an error. The new
  `--annotation-level <error|warning|notice>` overrules it for a job that posts
  annotations without gating on them, or gates without wanting the red; a
  diagnostic stays an `::error` regardless.

- `--policy all` no longer removes a directive the language or its build reads
  as part of the program. Those are now their own comment kind,
  `load-bearing`, held back from every `remove` policy the way a shebang and an
  encoding declaration already were; `--force-protected` is the one way to give
  one up, and a run that keeps one says so on standard error. The kind covers
  `//go:build`, `// +build` and the rest of Go's `go:` namespace,
  `// swift-tools-version:`, Ruby's `# frozen_string_literal:`,
  `# shareable_constant_value:` and `# warn_indent:` magic comments, a
  Dockerfile's `# syntax=`, Dart's `// @dart=`, Scala CLI's `//> using`, and
  TypeScript's `/// <reference ... />`.

  Until now `ocomment fix --policy all` deleted all of them. The failure was
  quiet in the worst way: a `Package.swift` that lost its tools version stopped
  being a manifest SwiftPM could read, and a Go file that lost its build
  constraint still compiled — on every platform, rather than the one it was
  written for. Lint suppressions such as `// swiftlint:` and `# rubocop:` are
  unchanged and `all` still removes them, because a run that loses one gets a
  noisier tool rather than a different program.

  `spec/directives.toml` now files every protected marker under `protected` or
  `load_bearing`, and `tools/check_directives.py` runs each one under
  `--policy all` to hold the two tiers to that promise.

### Changed

- `--keep-kind` and `--remove-kind` accept `load-bearing`, machine formats
  report it, and a WASM scanner plugin may return it. Anything that pinned the
  eleven comment kinds sees a twelfth.

## 0.1.0

### Added

- `--format agent`, a report for a reader that is going to act on it. One line
  per comment, location first and the verb second, where the verb is the rule
  that decided it: a comment that is only too long says `shorten to 1 line` and
  one that only sits in the wrong place says `move above the code`. Then the
  rule the project judges by, once, so the next comment is written differently;
  then the way through. A clean run writes nothing at all on either stream,
  which is what makes the format usable as the body of a hook decision.

- `ocomment hook claude-code` answers an agent host's editing hook in that
  host's protocol. `PreToolUse` is asked before the edit lands: the hook works
  out what the file would become — `Write` carries the whole file, `Edit` and
  `MultiEdit` carry replacements it applies in memory — judges it with the same
  machinery `check` uses, and denies the edit with the agent report as the
  reason. Nothing is written and the file is untouched. `PostToolUse` reports
  back on what already landed. Every event that is not an edit gets no answer,
  and a clean edit gets no answer either: the hook never says `allow`, because
  waving an edit past its user's permission rules is not what it was asked
  about. One file holds every line specific to a host.

- `[policy.allow.expiry]` gives a tag a deadline. A `TODO` is not the same kind
  of thing as a `SAFETY`: one records why the code is the way it is and is true
  for as long as the code is, and the other says somebody will do something.
  Treating them alike forces a bad answer — forbid the `TODO` and nobody obeys
  it, permit it and the repository carries one from four years ago that
  everybody reads past. A tag under `expiry` is allowed exactly as any other
  until the line carrying it reaches the configured age, and is a finding after
  that, every run, until somebody does it or deletes it.

  The clock is the repository's: the age of a line is the age of the commit
  that introduced it. Writing one therefore costs nothing, `"0d"` means the
  deadline starts at the next commit, and `check --staged` never reports one —
  the pre-commit gate is about what you are adding, and what you are adding is
  new. Outside a repository the age cannot be read and nothing is removed on a
  guess.


- Byte-oriented scanners and transformations for 30 built-in languages and the documented dialects.
- CLI, staged Git fixes, LSP 3.18 server, declarative profiles, and sandboxed
  WASM component plugins.
- Independent OCaml reference implementation and byte-for-byte differential
  fixtures.
- Cross-platform CI, packaging definitions, and release verification gates.
- Full `--help` for every command and every possible value, an exit-status,
  files, and examples epilogue, and an `ocomment man` subcommand that renders
  the manual page.
- `-q`/`--quiet`, `-v`/`--verbose`, a `--progress` live scanning counter, and a
  one-line preview of the reported comment that `--no-preview` turns off.
- `-` as a target: `check`, `diff`, and `scan` read standard input under the
  `<stdin>` pseudo-path.
- `fix --dry-run`, which prints the patch `fix` would apply and writes nothing.
  Skipped paths are reported on standard error, so its standard output stays a
  patch that `git apply` accepts.
- `fix -i`/`--interactive`, which asks about each removable comment in turn —
  showing it with three lines of context either side and the line the removal
  would leave behind, capped at its first and last three lines so a tall comment
  cannot push the question off the screen — and writes only the accepted ones,
  through the same rollback-backed transaction a plain `fix` uses. `y`, `n`,
  `a` (the rest of this file), `d` (keep the rest of this file), `q` (stop
  asking and apply), `x` (abort and write nothing) and `?`. It needs a terminal
  on standard input and standard output, and refuses `--staged`, `--dry-run`,
  `-q`, and the machine formats rather than quietly ignoring one of the two
  flags.
- `ocomment doctor` probes the optional tools OComment shells out to — `curl`,
  `gh`, `oras`, and `cosign`, alongside `git` — and reports the environment it
  resolved: the working directory, the root, the configuration files it merged,
  and whether its output is a terminal. A missing tool is a row in the report
  naming what needs it, never a failing run.
- `init --force` and `init --stdout`; `init` otherwise refuses to overwrite an
  existing file and notes a configuration that already applies to the directory.
- `--explain`, which lists every comment a human `check` or `scan` met, kept
  ones included, and names the rule that decided each one together with the
  setting behind it: the `[policy]` table of a named file, a
  `[languages.<name>]` table, the `[[overrides]]` entry whose globs matched, the
  command-line flag, or the built-in default. A comment a built-in rule decided
  is left with the flag that would overrule it. The machine formats refuse the
  flag rather than ignoring it, and so does every command that writes no report
  of comments for it to annotate.
- The repository checks itself. `.ocomment.toml` runs the `legal` policy with
  `doc-line` and `doc-block` kept and protects any comment headed `NOTE`,
  `SAFETY`, `INVARIANT`, `PERF`, `TODO`, `FIXME`, or `HACK`, so an explanatory
  comment that says why it is there survives and one that only restates the
  line below it does not. Every such comment in `rust/` and `ocaml/` carries
  its tag, as does every one in the Python and shell tooling and in the
  `Dockerfile`; the only paths left out of the gate are vendored crates,
  fixture bytes, and packaging and benchmark scratch. `SAFETY` is reserved for
  its Rust-wide meaning — justifying an `unsafe` block — and a rationale about
  bytes or spoofing is an `INVARIANT`. `lefthook.yml` runs `ocomment check
  --staged` before each commit, and the `dogfood` CI job runs a bare `ocomment`
  over the tree, reports the environment through `doctor` and `config explain`,
  and then strips every comment out of a copy of the sources with `fix --policy
  all --force-protected` and rebuilds it: the Rust workspace builds and
  `ocomment-core` still passes its tests, and the `reference` job does the same
  for the OCaml reference. `CONTRIBUTING.md` documents the tags.
- A source-only VS Code extension under `editors/vscode`. It is a client only:
  it launches the separately installed `ocomment lsp`,
  attaches it to the thirty-five language identifiers OComment scans, and
  exposes the server's quick fixes, `source.fixAll.ocomment`, code lens, and
  pull diagnostics, plus `OComment: Remove comments in file`, `... in
  workspace`, `OComment: Restart server`, `OComment: Show output`, and a status
  bar count. `ocomment.path` resolves a relative path against the workspace and
  expands a leading `~`; a missing binary is a notification pointing at the
  install instructions rather than a silent failure. The extension is disabled
  in untrusted workspaces, because that setting names an executable it
  launches. A `vscode` CI job lints, compiles, builds the binary the extension
  launches, drives a real VS Code under `xvfb-run`, and packages a test VSIX.
  The CLI v0.1.0 release does not attach or publish that artifact; extension
  versioning and publication are independent. The extension holds one file
  system watcher for its lifetime rather than one per start, and
  every start, stop, and restart is queued behind the last, so a settings
  change during a restart cannot leave a second server running with nothing
  holding it.
- Item-by-item documentation for `ocomment-core` and `ocomment-plugin-sdk`,
  and a gate that keeps it. `missing_docs` is denied through
  `[workspace.lints]` for both library crates, so a public type, field,
  variant, or method added without a doc comment fails `cargo clippy`. The
  crate documentation states what byte-preserving means, that spans are
  half-open and edits sorted and non-overlapping, and gives the policy
  against comment-kind table; `scan`, `transform`, `transform_spans`,
  `apply_edits`, `detect_language`, `explain_disposition`,
  `DeclarativeProfile`, `SourceMap` and `IncrementalDocument` each carry a
  runnable example, and `# Errors` and `# Panics` sections say what a call
  refuses and what it asserts. CI now runs `cargo test --doc` — which
  `--all-targets` silently skips — and `cargo doc` with `-D warnings`, so an
  example that stops compiling or a broken intra-doc link fails the build.
  `IncrementalError`, `LineDelimiter`, `BlockDelimiter`, `StringDelimiter`
  and `ProtectedPattern` are exported from the crate root: each appeared in a
  public signature that no downstream caller could name. Four runnable
  examples under `rust/ocomment-core/examples` — `strip`, `external_spans`,
  `incremental`, `profile` — and both library crates carry
  `[package.metadata.docs.rs]`.
- `ocomment languages` is generated from `spec/languages.toml`, which the
  binary now embeds, and `--format json` writes that table as an array of
  objects: `name`, `extensions`, `dialects`, and, where a row has them,
  `extension_dialects`, `reserved_names`, `shebangs`, and `notes`. The shared
  table now records the dialect an extension selects — `.m` is Objective-C,
  `.mm` Objective-C++, `.cu` CUDA — the whole file names that carry no
  extension at all (`Dockerfile`, `Containerfile`, `Makefile`, `GNUmakefile`,
  `.profile`, `.bashrc`, `.zshrc`, `tsconfig.json`, `jsconfig.json`), and the
  interpreter names a `#!` line is read for, and `docs/languages.md` is
  generated with them. The published pre-commit hooks pass every text file to
  that detector instead of maintaining an extension-only regex, so reserved
  names and extensionless shebang scripts reach it too.
  `tools/check_embedded_specs.py` holds the embedded copy to the canonical file,
  and `rust/ocomment/tests/spec_languages.rs` checks
  every claim the table makes against the code that has to honour it: each
  extension, reserved name, and shebang against `detect_language`, each row of
  dialects against the list the binary prints when it refuses one, the schema
  enumerations against the same vocabulary, and both listings against the table
  itself.
- TOML is a built-in language, scanned by a lexer of its own rather than by the
  profile engine. `#` opens the only comment form there is, and every string
  form hides one: basic and literal strings, the multi-line forms of both —
  where the closing delimiter is the last three of a run of up to five quotes —
  and the quoted keys written in either. `.toml` selects it, as do the lock
  files written in TOML that carry no extension of their own (`Cargo.lock`,
  `Pipfile`, `poetry.lock`, `uv.lock`, `pdm.lock`; `Pipfile.lock` is JSON and
  is not among them). Taplo's `#:schema` and `# taplo:` lines are directives a
  removal keeps.
- Lua is a built-in language, scanned by a lexer of its own. `--` opens a short
  comment and a long bracket after it — `--[[`, `--[==[` — a long one, which
  ends only at the closing bracket of its own level; the same brackets without
  the `--` are long strings, and `a[b[1]]` is neither, because a long bracket
  needs its second `[`. Short strings carry `\z`, which swallows the whitespace
  and newlines after it, and a backslash before a line ending, which carries it
  into the string. `---` is the documentation comment of LDoc and the Lua
  language server, a fourth dash makes an ordinary divider, and `---@diagnostic`
  is a directive where the other annotations are documentation, alongside the
  `-- luacheck:`, `-- selene:`, `-- stylua:` and `-- luacov:` lines. `.lua` and
  `.rockspec` select it, as does a `lua` or `luajit` `#!` line — which, like any
  first line that opens with `#`, the loader skips.
- YAML is a built-in language, scanned by a lexer of its own. `#` opens the
  only comment form there is, and only where white space separates it from the
  token in front of it, so the `#` of a URL fragment and the one inside a plain
  `a#b` are content. Both quoted styles hide it, over a line break included,
  and so does a block scalar: `|` and `>` with their indentation and chomping
  indicators take a comment on the header line and then swallow every following
  line more indented than the node they hang off, empty lines and document
  markers decided in column zero. `.yml` and `.yaml` select it, as do the
  configuration files written in YAML that carry no extension of their own
  (`.clang-format`, `.clang-tidy`, `.yamllint`). The `# yaml-language-server:`,
  `# yamllint`, `# renovate:`, `# checkov:skip`, `# trivy:ignore`, `# nosec`,
  `# kics-scan` and `# @schema` lines are directives a removal keeps.
- PHP is a built-in language, scanned by a lexer of its own. A PHP file is two
  languages at once: it opens in inline HTML, where every byte is output
  verbatim and nothing is a comment, and `<?php` with white space behind it or
  the short echo tag `<?=` enters PHP mode, which `?>` leaves again — carrying
  one line break away with it. A bare `<?` opens nothing, because
  `short_open_tag` is off by default, so an XML declaration stays inline text.
  In code, `//` and `#` open a one-line comment that ends at the line break or
  at the closing tag, whichever comes first; `#[` is an attribute rather than a
  comment; `/* */` is a block comment and `/**` with white space behind it is a
  PHPDoc block, as the tokenizer decides it. Single-quoted, double-quoted and
  backtick strings, heredocs and nowdocs hide every comment opener inside them,
  including a closing tag, and the braces of `{$...}` are opaque. `.php`,
  `.phtml` and `.phpt` select it, as does a `php` `#!` line — which the CLI
  strips, so it is a preamble a removal keeps. The `phpcs:`,
  `@phpstan-ignore`, `@psalm-suppress` and `@codeCoverageIgnore` markers are
  directives a removal keeps. Inline HTML is opaque in v1: an HTML
  `<!-- ... -->` comment in a PHP file is not reported, which
  `docs/languages.md` says out loud. It is also the only place an editor may
  restart a scan from, because which mode a byte sits in is decided by
  everything above it, so a file that is all PHP is rescanned from the top.
- Ruby is a built-in language, scanned by a lexer of its own. Four of Ruby's
  tokens are spelled with a byte that is also an operator, and only where the
  token stands decides which, so the scanner keeps the four states Ruby's own
  lexer answers those questions from: `/` is a regular expression where a value
  is expected and division after an operand, `%` opens `%q %Q %w %W %i %I %s %r
  %x` and the bare `%(...)` in the first place and is modulo in the second, `?`
  is a one-character string or the ternary operator, and `<<` opens a here
  document or appends — with a bare word between the two, where white space in
  front and none behind makes `puts /x/` a pattern and `a <<EOS` a here
  document. The fourth state is `EXPR_FNAME|EXPR_FITEM`, where `alias` and
  `undef` leave Ruby: `parse_percent` opens a symbol literal on `%s` there
  whatever the spacing, so `alias%s(a)` is a symbol while `alias%w[a]`,
  `alias%q(a)` and `alias/a/` stay operators. `#` opens the only one-line form;
  `=begin` and `=end` at column zero delimit an embedded document; a `__END__`
  alone on its line ends the source and leaves the DATA section behind it
  opaque. Single-quoted, backtick, symbol, character, percent,
  regular-expression and here-document literals all hide a `#`, and the
  interpolating ones read `#{ ... }` as code, so a comment written inside one
  is a comment. A `#!` line at the first byte is a preamble and a `coding:`
  declaration in the first two lines is an encoding, the same two positional
  rules Python has; `# frozen_string_literal:`, `# warn_indent:`,
  `# shareable_constant_value:`, `# rubocop:`, `# standard:` and `# typed:` are
  directives a removal keeps. `.rb` and its eight siblings select it, as do the
  fourteen project files named after the tool that reads them — `Gemfile`,
  `Rakefile`, `Vagrantfile` and the rest — and a `ruby`, `jruby` or
  `truffleruby` `#!` line.
- Zig is a built-in language, and the one built-in with no block comment at
  all: `/*` is the division operator followed by multiplication, which
  `std.zig.Tokenizer` reports as two ordinary tokens, so a `/* ... */` written
  in a Zig file is code and is never removed. `//` opens the only comment form;
  `///` documents the declaration under it and `//!` the container the file is,
  and both are doc-line comments, while a fourth slash takes the marker back —
  `////` is an ordinary comment, exactly as the tokenizer has it. String and
  character literals take backslash escapes and may not cross a line break, and
  `@"quoted identifier"` is lexed as the string it is spelled as, so each of
  them hides a `//`. A multiline string literal is one line at a time: `\\`
  wherever a token may begin runs to the end of that line as content, which is
  why `\\ // not a comment` reports nothing, and consecutive such lines are
  one literal to the parser. `// zig fmt: off` and `// zig fmt: on` are
  directives a removal keeps, matched as the whole phrase `zig fmt` compares
  rather than as a prefix. `.zig` and the `.zon` of Zig Object Notation select
  it; it has no `#!` line and no reserved file names.
- R is a built-in language. `#` opens its one comment form and runs to the end
  of the line; `#'` is roxygen2's documentation marker and is a doc-line, which
  R's own parser does not distinguish — `utils::getParseData` calls every one of
  them a `COMMENT`. Four literals hide a `#`: the two quoted strings and the
  backquoted name, all three of which take backslash escapes and carry a line
  break as content, and the `%...%` operator, whose name is every byte up to the
  next `%` on the same line — `x %a # b% y` is one operator, and a `%` that
  reaches the line break without a second one is an error rather than a comment
  opener. A raw string is `r` or `R`, either quote, any run of dashes and one of
  `(`, `[` or `{`, and it closes only on the matching bracket with the same run
  of dashes and the same quote; the `r` opens one only where it begins a token,
  so `xr"(a)"` is a name and then an ordinary string. `# nolint`, `# styler:
  off` and `# nocov start` are directives a removal keeps, and a `#!` line at
  the first byte is a preamble. `.r` in either case selects it, as do a
  `.Rprofile` name and an `Rscript` or `r` `#!` line — the second of which is
  the one interpreter name the `#!` table compares against whole words rather
  than searching for as a substring, because a bare `r` is carried by `/usr/`
  and by half the interpreter paths on disk.
- Dart is a built-in language, and the one built-in C-family language whose
  block comment nests: `tokenizeMultiLineComment` counts `/*` up and `*/` down,
  so `/* /* */ */` is one comment and commenting out a region that already holds
  one works. `///` and `/** */` are documentation comments and `//` and `/* */`
  ordinary ones; the scanner decides which at the single byte behind the opener,
  which is why a fourth slash leaves `////` documentation — the opposite of what
  Lua's `----` and Zig's `////` do — and why `//!` and `/*!` document nothing.
  Six string forms hide a `//`: either quote, single-line or triple-quoted, raw
  or not. A raw one is the quote behind an `r`, and only where that `r` begins a
  token, so `xr'a'` is a name and then an ordinary string while `1r'a'` is a
  number and then a raw one; a raw string takes neither a backslash escape nor
  interpolation. `${ ... }` is code, so a comment written inside a string is a
  comment, and a `//` one there ends at the line break while the string carries
  on below it. `#` opens a symbol literal and is a comment only as the `#!`
  script tag at the very first byte of a file, which is where `tokenizeTag`
  reads one and nowhere else. `// @dart = 2.12` is kept because the language
  version it names changes what the rest of the file means; `// dart format off`
  and `// dart format on` are kept and are matched as the whole phrase
  `dart_style` compares rather than as a prefix; and the analyzer's `// ignore:`
  and `// ignore_for_file:` are kept as well. `.dart` and a `dart` `#!` line
  select it; it has no dialects and no reserved file names.
- Swift is a built-in language. Its block comment nests as Dart's does; `///`
  and `/** */` are documentation comments, where `////` still is one and the
  empty `/**/` is not — its second `*` is the first byte of its own terminator —
  and `//!` and `/*!` document nothing. Four string forms hide a `//`: single
  line or `"""`, each of them raw or not, where raw is a run of `#` in front of
  the quote. Those hashes do not take the escape and the interpolation away,
  they rename them: with one hash the escape is `\#`, `\#(` opens the
  interpolation, the closing delimiter needs the same run behind the quote, and
  a bare `\(` is content. `#"""#` is the shape that reads as two things at once
  and is the single-line raw string holding one quote. The interpolation is
  code, so a comment written inside a string is a comment.
- Swift is the second built-in language with a regular expression literal —
  JavaScript's is the other — and the first whose literal may span lines and
  hold an *unescaped* `/`. It is a byte-removal hazard rather than a curiosity:
  `#/https://x/#` carries a `//` outright, and the bare `/a\//` ends with two
  slashes because its content is `a\/`, so a scanner that read either as a
  comment would delete the rest of the line. The extended form closes on `/#`,
  and it opens a multi-line literal exactly when its opener ends the line; the
  bare `/ ... /` ends at the first unescaped `/`, never crosses a line, and may
  not open with a space or a tab. Whether a `/` in an ambiguous position opens
  a literal at all is settled in Swift by the parser, and this is a lexer: it
  reads one exactly where a prefix operator may stand and where the content
  closes on the same line, and `docs/languages.md` records that every case
  which decides differently from the compiler is a file `swiftc` rejects, where
  the compiler is lexing a literal it has already diagnosed and the scanner
  reads the comment inside it instead; `swift-bare-regex-limitation` is the
  corpus case that records one. `'` is no delimiter of the language, but the
  compiler lexes `'...'` anyway so that it can offer a fix-it, and the scanner
  follows it for the same reason: it costs a valid file nothing and keeps a
  `//` inside one out of a removal. `// swift-tools-version:` is kept because
  SwiftPM reads it before it reads a manifest at all, and `// swiftlint:`,
  `// swiftformat:` and `// swift-format-ignore` are kept as the instructions
  their tools read;
  `// MARK:` is not one of them. `.swift` and a `swift` `#!` line select it —
  the interpreter is met before `sh`, which a toolchain path contains — and it
  has no dialects and no reserved file names. Ground truth is the SwiftSyntax
  parser the Swift 6.3.3 toolchain ships: over the 3,962 Swift files of
  swift-syntax, swift-format, swift-nio, swift-algorithms, swift-collections,
  swift-experimental-string-processing, swift-protobuf,
  swift-composable-architecture and the toolchain's own module interfaces, all
  207,959 comments it reports come back with the same byte span and kind, and
  no file is called invalid.
- C# is a built-in language, and the first whose *lines* are lexed two ways. A
  line whose first non-blank byte is `#` is a pre-processing directive, and
  ECMA-334 6.5.1 ends one with `PP_Whitespace? SINGLE_LINE_COMMENT? New_Line`: a
  `//` is the only comment it can carry, a `/*` on it opens nothing at all, and
  a `"` opens a string that takes no `\` escape and ends at the line, which is
  what keeps the `//` inside `#line 1 "a//b.cs"` out of a removal. `#error`,
  `#warning`, `#region` and `#endregion` take the rest of their line as a
  message instead, so `#region // x` carries a comment and `#region x // y` does
  not. A `#` that some other byte on its line came before is not a directive and
  carries no comment either, which is what Roslyn makes of one. A conditional
  section is scanned as ordinary code rather than skipped, for the reason `#if 0`
  is in C and C++: which symbols a build defines is not in the file.
- C# writes a string eight ways — plain, verbatim, raw, and each of those
  interpolated — and the three rules differ in what closes them. A plain one
  takes the `\` escape, which carries the character behind it in whatever it is,
  a line terminator included, so `"a\` and a line feed is a string that carries
  on below; a verbatim `@"..."` spells its quote `""`, takes no escape at all,
  and carries line breaks; and a raw one is opaque until a run of at least as
  many quotes as its opener carried comes back, carrying line breaks only when
  its opener ends a line. Interpolation is a switch on top of all three rather
  than a fourth rule: a run of `n` `$` in front of the quote makes a run of `n`
  braces the thing that opens a hole, so a single `{` is content in a `$$"""`
  literal and `{{` is code. A hole is code, so a comment written in one is a
  comment and may carry a line break the text around it could not — C# 11 let an
  expression span lines — while the format clause behind the first `:` of a hole
  is text again, which is why the `//` in `$"{x:D4 // n}"` is not a comment.
  `@` in front of anything but a quote is a verbatim identifier and opens no
  literal.
- C# counts five line terminators where every other C-family scanner here counts
  two: ECMA-334 6.3.1 adds U+0085, U+2028 and U+2029, and Roslyn ends a `//`
  comment, a string and a character literal at all five. A scanner that read on
  past one would swallow the code behind it on the same physical line and a
  removal would take that code with it, so the scanner ends a line at all five —
  and still offers a restart point after `\r` and `\n` alone, because the
  incremental engine's line rules are written in those two.
- `///` and `/** */` are C#'s documentation comments, each with a spelling that
  takes it back: `////` is an ordinary line comment, as it is in Java and unlike
  Dart and Swift, and `/**/`, `/***/` and `/*** x */` are ordinary block
  comments. `/*!` is Doxygen's marker and documents nothing here, and a block
  comment does not nest. `// <auto-generated/>` is kept because Roslyn's own
  `GeneratedCodeUtilities.BeginsWithAutoGeneratedComment` searches the comments
  in front of a file's first token for it and exempts a file that carries one
  from every analyzer that opts out of generated code; `// ReSharper disable` and
  `// ReSharper restore` are kept as the bounds of the region an inspection is
  turned off over; and `// csharpier-ignore`, `-start` and `-end` are kept as the
  whole comments CSharpier compares against. `.cs` and `.csx` select the
  language, as does a `dotnet-script` `#!` line, and `#!` at the very first byte
  is the script preamble; it has no dialects and no reserved file names. Ground
  truth is the Roslyn lexer the .NET SDK 10.0.400 ships, with `csharpier` 1.3.0
  for the formatter marker: over the 70,630 C# files of dotnet/runtime,
  dotnet/roslyn, dotnet/aspnetcore, dotnet/efcore, Newtonsoft.Json, Serilog and
  ImageSharp, all 1,946,012 comments it reports come back with the same byte
  span and the same kind. Four of those files are called invalid: two are not
  C# at all — one is Visual Basic under a `.cs` name and one a deliberate
  parser-error fixture, and Roslyn raises 236 and 4 errors against them — and
  two are the conditional-section limitation above, an apostrophe in a block of
  prose written under an `#if false`. 23,510 of those files were additionally
  stripped of every comment and handed back to Roslyn: all 650,360 removals
  left a file that still parses with no error, so no code byte was read as
  comment.
- The C++ raw-string delimiter search is bounded by the d-char class instead of
  searching the document for a `(` that may never come, so a stray `R"` in C++
  code no longer costs every line under it its restart point. The four give-up
  paths whose bytes the scan then consumes — an unterminated OCaml quoted
  string, C++ raw string, PostgreSQL dollar quote and Oracle q-quote — record
  nothing, which leaves only the reads the scan really does rewind behind
  recording one: the here-document delimiter parse and Swift's two searches for
  the end of a regular expression literal. `ocaml_quoted_string` no longer
  records the byte the scan is standing on, which `scan_ocaml` asks of every
  byte of a document. Full-scan results are unchanged; what changes is how many
  checkpoints an incremental rescan may start from.
- Scala is a built-in language. Its block comment nests as Dart's does, and the
  documentation comment is the one the Scala 3 compiler's comment reader
  answers to: a comment is documentation exactly when its text starts with
  `/**` (`Comment.isDocComment`), so `/**/` and `/***/` are documentation
  comments and `///` — which scaladoc does not read — is an ordinary line
  comment, as is `//!`.
- A Scala string is interpolated exactly when an identifier stands directly
  before its quote: the compiler's lexer turns that identifier into
  `INTERPOLATIONID`, so `s"..."`, `raw"..."` and a custom interpolator such as
  `xml"..."` interpolate, while a keyword — its own token — and a number leave
  the quote to a plain string whose `$` is content. Inside an interpolated
  string `$$` and `$"` write a literal `$` and `"` — the quote after a `$`
  never closes the string — and `${ ... }` opens an expression that is code,
  so a comment written there is a comment and may carry a line break a
  single-line string's text could not. A triple-quoted string closes on the
  first three quotes of a run and makes any further quotes of the run part of
  its value, so `"""a""""` is the string `a"`, which is where Scala parts
  company with Kotlin's existing scanner; a backquoted identifier may hold
  `//` without it being a comment; and a character literal or symbol holds a
  single character or an identifier, so it can never hide one.
- The XML literal is the one Scala construct whose text is not code: the
  compiler's lexer emits an `XMLSTART` token at the `<` and the parser
  re-reads the literal with an XML scanner, so this scanner follows the
  parser — a `//` in element text is protected rather than removed. Element
  text, CDATA and processing instructions are opaque, `{ ... }` in text or an
  attribute is code, `<!-- ... -->` is an XML comment, and the literal ends at
  the close tag matching its root or at a self-closing `/>`. A literal begins
  exactly where the lexer says one does: a `<` preceded by space, tab, line
  feed, `{`, `(` or `>` and followed by an XML name start, `!` or `?`, so
  `x<a>` stays a comparison and `x <a>` opens a literal.
- Vue and Svelte are built-in languages. A component's `<script>` and
  `<style>` bodies are scanned as their own languages, the `lang` attribute
  choosing which — `ts` and `tsx` select TypeScript, `jsx` JavaScript with
  JSX, and `scss` and the indented `sass` the SCSS dialect — and a `lang`
  this scanner has no rules for, such as `coffee`, `less` or `pug`, makes
  the whole block opaque. A template is HTML with code in it: `<!-- ... -->`
  is an HTML comment, and `{{ ... }}` in Vue or `{ ... }` in Svelte opens an
  expression whose comments are comments, while a Vue `v-pre` element makes
  its whole content raw text.
- SCSS and the indented Sass syntax join CSS as the `scss` dialect: `//`
  opens a silent comment, `#{ ... }` opens an interpolation whose expression
  is code, and an unquoted `url( ... )` is read the way dart-sass reads it —
  a protocol-relative `url(//cdn/x.png)` is URL text, not a comment. `.scss`
  and `.sass` select the dialect.
- Markdown is a built-in language, scanned per CommonMark: an HTML comment
  is a comment that `safe` keeps as DOM-observable, a fenced code block is
  scanned as the language its info string names — a ```rust fence as Rust, a
  `{r}` chunk as R — and an inline code span or an indented code block is
  opaque, so a `//` or a `/*` inside one is code text, not a comment. `.md`,
  `.markdown` and the `.Rmd` of an R Markdown document select it.
- `//> using` is kept because scala-cli reads a directive line before it reads
  a manifest at all. `.scala` and the `.sc` of a script select the language,
  as do `scala` and `scala-cli` `#!` lines, and `#!` at the very first byte
  (a byte order mark permitting) is the script preamble; `.sbt` is
  deliberately absent, a build definition being a file of its own. It has no
  dialects and no reserved file names. Ground truth is the lexer and parser of
  the Scala 3.8.4 toolchain, read for the comment spans and kinds over the
  2,115 Scala files of ammonite, munit, scala-js and scalafmt: of the 1,768
  files that hold a comment, all 18,555 this scanner reports come back with
  the same byte span and the same documentation classification, except for
  three files that hold an XML literal, where the compiler's lexer reports a
  `//` in the element text as a comment and the parser reads it as text — this
  scanner follows the parser and protects it — and one file whose opening
  copyright comment is classified as a licence rather than documentation.
- `tools/fuzz_differential.py`, an on-demand cross-implementation fuzz. It
  builds random sources out of the delimiters, escapes, quotes and directive
  words the built-in scanners care about, asks both implementations across
  every language, dialect, policy and layout, and collapses whatever disagreed
  into one line per *kind* of disagreement — the fields that differ, not the
  source that reached them — with a shrunken repro beside each. `--seed` and
  `--cases` size the sweep; the language list comes from `spec/languages.toml`,
  so it cannot fall behind a language someone adds. It is not a CI gate and
  `CONTRIBUTING.md` says why: what it finds belongs in
  `spec/fixtures/v1/hazards.json` as a named case, which is what turns a run
  someone remembers into a gate.
- Every written-out count of languages, and of the editor language identifiers
  the VS Code extension attaches to, is checked against `Language::ALL` and
  against the extension's own selector. Six sentences across the documentation,
  the changelogs, and the extension description said a number nothing
  verified; three of them were already wrong. The claims are matched with the
  file's line wrapping collapsed, so re-flowing a paragraph is not a failure
  and changing what it says is. The extension's `activationEvents` are checked
  against the languages it attaches the server to as well.

### Changed

- A command that names no path now checks the current directory rather than the
  repository or configuration root, matching every other file-walking developer
  tool. `ocomment fix` run from a subdirectory rewrites that subdirectory, and a
  stray `.git` above the tree no longer widens a run to everything under it. To
  check a whole repository, run a bare `ocomment` from its root: the directory a
  run with no PATH stands in for is walked with the ordinary hidden-file and
  size limits, while a path named explicitly (`ocomment .`, `ocomment src`)
  still bypasses both. `-v` names both the root and the target, and a bare `fix`
  below the root says which directory it is writing to.
- `files.include`, `files.exclude`, and `[[overrides]].paths` globs are matched
  against the path relative to the project root from any working directory.
  They were previously matched against the path as typed, so an override or an
  exclusion silently stopped applying whenever the command was run from
  anywhere but the root.
- Human output names comment kinds in their canonical kebab-case spelling
  (`doc-block`, `html-comment`) rather than leaking Rust `Debug` spellings.
- The manual page and the shell completions are generated from the binary, and
  the checked-in copies are verified against it.
- Run summaries and notes go to standard error, leaving standard output to the
  findings, patches, and machine formats alone.
- Failures say what to do next: how to add `version = 1`, which flag forces a
  language, how to clear a stale `.git/index.lock`, and which missing tool
  `ocomment doctor` diagnoses.
- `--format sarif` describes the rules it reports. `tool.driver` names the
  version that produced the run and carries a `rules` array: one entry for
  every comment kind — a title, a sentence, a link, and a default level — plus
  an entry for each scan diagnostic, skipped file, and unreadable file the run
  actually met. Every result points at its own entry through `ruleIndex`. A
  code-scanning UI titles a finding, describes it, and links out of it through
  that entry, so a finding used to arrive as a bare rule id and nothing else.
- `layout = "compact"` is a layout of its own. A line that held nothing but a
  removed comment now goes away with it, terminator included, and the
  whitespace a removal would leave at the end of a line is trimmed, so a run of
  whole-line comments disappears instead of becoming a run of blank lines;
  until now `compact` produced exactly what `lines` produces, on every input.
  Code keeps its own lines: a line that code survives on keeps its terminator
  and its CRLF or LF style, a comment running across several lines with code
  before or after it closes up to a single line rather than joining two
  statements, and a surviving line keeps the ending it had in the source — the
  same LF or CRLF, from inside the comment if that is where it was, or none at
  all if the file stopped there without one. Being alone on a line is judged
  from the original bytes, so a line holding two comments and nothing else
  keeps its terminator. `lines` and `columns` are unchanged byte for byte, and
  fourteen `compact-*` cases in the shared fixture corpus pin the new bytes in
  both implementations.
- An apostrophe opens a string in `jsonc`. That language is documented as `JSON
  with comments, including JSON5` and owns `.json5`, and JSON5 4.4 writes a
  string with either quote, so `{ 'note': '// not a comment' }` holds no
  comment. An apostrophe is already invalid in the stricter dialect, so the
  only thing the change hides is a `//` that dialect could not have meant as a
  comment.
- A directive named after the tool that reads it survives a missing argument.
  The keyword ends at a boundary so that prose merely opening with those
  letters is not protected, and the end of the comment is now such a boundary:
  a bare `#:schema`, `# shellcheck`, or `# hadolint` is the instruction it is
  about to be. The comment text arrives trimmed, so refusing the empty
  remainder protected the directive or not depending on a trailing space.
  `#:schemata are plural` is still prose.
- A UTF-8 byte order mark no longer hides the first line. CPython's `check_bom`
  and Lua's `skipBOM` both run before the first line is read, so a `#!` line
  behind a mark is still a preamble, and Lua's loader still skips a first line
  opening with `#`. `is_python_encoding_declaration` had always skipped the same
  three bytes; now the shebang rule does too. A shell is deliberately not
  included: `#` opens a comment only where no word has begun, and the mark's
  bytes begin one — `bash` reads the whole line as a command name, and the
  kernel does not honour the shebang either.
- A here-document delimiter ends at `>`. POSIX Shell Command Language 2.7.4
  makes the delimiter a word, and a word ends at an unquoted operator
  character, so `cat <<EOF>out` is a here-document named `EOF` and a
  redirection. It read as a delimiter `EOF>out` that no line ever matches,
  which swallowed the rest of the file.
- The vertical tab is whitespace to JavaScript and is not whitespace to the C++
  raw string delimiter. ECMA-262 12.2 lists <VT> as `WhiteSpace`, so
  `a\u{b}<div>` is a comparison rather than the start of a JSX element that
  would swallow the file; C++ [lex.string] excludes it from the d-chars, so
  `R"a\u{b}b(...)a\u{b}b"` is no raw string at all. Both had been asked of
  `u8::is_ascii_whitespace`, which answers neither question: it is the set that
  leaves the vertical tab out.

### Fixed

- `ocomment languages` lists every extension the detector knows. The listing was
  a table written by hand beside the detector rather than generated from the
  shared spec, so `.m`, `.mm`, `.cu`, and `.xhtml` were scanned but never
  listed, and `--format json` was accepted and quietly answered with the human
  table; the machine formats that have nowhere to put a language table are now
  refused. `spec/languages.toml` was itself missing `standard` from the shell
  dialects, and listed C's and C++'s in an order the binary does not use, so a
  dialect the binary accepts read as unsupported.
- The LSP server places the `shellscript` and `cuda-cpp` language identifiers.
  Neither parses as an OComment language name, so a buffer the editor called
  either of them fell back to detection by path and bytes, and one that carried
  no telling extension — a shell hook with no suffix, a CUDA scratch file — was
  left `unknown` and answered with `a language is required` instead of its
  comments. `shellscript` takes the dialect from the path when the path agrees
  it is a shell script, because that one identifier covers sh, Bash, and zsh
  alike and `$'...'` is an ANSI-C quoted string in only the last two.
- `--staged` honours `files.include` and `files.exclude`. It read every path
  `git diff --cached` named, so a commit that touched an excluded tree — a
  vendored crate, generated tooling — was reported by the pre-commit hook, and
  `fix --staged` rewrote its index blob. A staged path is a walked path rather
  than a named one: it is measured against the project root exactly as a walk
  measures one, from whichever directory the command was typed in.
- A Rust string or byte-string literal may carry a bare newline, so a scan no
  longer ends one at the end of its line. `ocomment` reported its own
  `rust/ocomment/src/cli.rs` as invalid — two `unterminated-string`
  diagnostics for a multi-line `&str` constant — and then read the rest of the
  literal as source, finding comments inside it and refusing to write anything
  for the file. A Rust character literal still ends at the line, which is what
  keeps a lifetime from swallowing the rest of the source, and C, C++, Go, and
  Java literals are unchanged. The OCaml reference agrees.
- A walk never descends into `.git`, whatever lifted the hidden-file rule.
  Naming a directory does lift it, and so does `files.hidden`, so `ocomment fix
  .` in a fresh repository used to rewrite the sample hooks git had just
  written into `.git/hooks`. The exclusion covers the `.git` *file* a submodule
  or a linked worktree keeps in place of the directory. A path named inside
  `.git` is still a request and is still answered.
- SARIF and GitHub annotations spell a reported path the way the checkout
  spells it: forward slashes on every platform, and none of the `.` segments a
  typed target leaves behind — `ocomment check sub/./doc.rs` reported
  `sub/./doc.rs`, which matches no file in any repository, so the annotation
  landed on nothing and the SARIF result located nothing. A relative
  `artifactLocation` now also carries `uriBaseId: "%SRCROOT%"`; a SARIF reader
  given no base id has nothing to resolve the path against. An absolute path, a
  path that climbs out of the tree through `..`, and the `<stdin>` pseudo-path
  carry no base id, because none of them is under the source root.
- `# syntax=` and `# hadolint ignore=` are directives. A Dockerfile is scanned
  as shell, and both lines are read by a tool rather than by a person: removing
  the first changes which Dockerfile frontend builds the image, and removing
  the second turns a linter rule back on. `hadolint` and `shellcheck` are whole
  words, so each ends at a boundary rather than at one particular byte:
  `# hadolint\tignore=DL3018` is the directive written with a tab and is kept,
  while `# hadolintish note` and `# shellcheckish note` are prose about the
  tool and stay removable. The OCaml reference agrees, and the differential
  harness carries the case.
- `tools/check_directives.py` gives every marker in `spec/directives.toml` a
  near-miss the scanner has to remove. The check proved that each marker is
  protected; nothing proved it protects no more than itself. The near-miss is
  written from the marker's own text — `# hadolint ignore=DL3018` against
  `# hadolintish note` — rather than from the name the spec files it under,
  which for seven of the fifteen was a word appearing nowhere in the marker and
  so tested nothing about it. It is also scanned in the marker's own place
  rather than appended below it, because a shebang is a shebang only at the
  first byte of the first line and an Oracle hint only when its `+` touches the
  `/*`: a near-miss further down the file could never have been protected
  whatever it said. Feeding each marker back in as its own near-miss now fails
  for all fifteen, where five of them used to pass. It also runs from
  `tools/release-check.sh` now, against the release binary.
- A staged path the caller names is checked whatever `files.hidden` and
  `files.max_size` say about it, the way a named path is on a walk.
  `ocomment check --staged .hidden/x.rs` answered about zero files, which reads
  as a clean file rather than as a path outside the project's bounds; a path
  nobody named is still bounded by both.
- A staged pathspec is put to `git` rather than compared as text, so it names
  the paths it covers however it is written. An absolute path and a wildcard
  `git` expands matched nothing against the root-relative path
  `git diff --cached` answers with, so `ocomment check --staged .hidden/*.rs`
  was read as naming no path at all and the file it named stayed bounded by the
  limits a named path lifts. A relative pathspec is also resolved where it was
  typed, so `--staged .` from `src/` means that subtree, as `ocomment check .`
  does — it reached the whole repository. The one pathspec that names nothing
  in particular is the one that covers everything: `--staged .` from the top is
  the bare run it looks like, `[files]` limits included, where it used to lift
  `hidden` and `max_size` from the whole tree at once.
- A staged blob with no built-in language, and one that turns out to be binary,
  are counted in the end-of-run summary — `2 files skipped (binary: 1, unknown
  language: 1)` — and listed by `-v`, exactly as a walk reports them. A hook
  that staged a PNG beside its source passed both over without a word. One the
  caller named is answered on its own line instead, the way a walk answers a
  named path: `ocomment check --staged notes.md` that says only "nothing to
  check" reads as a clean file rather than as a file nothing could read.
- An invalid `.ocomment.toml` is reported on one line and in full. `toml`
  quotes the line it stopped on, with a caret under the byte that is wrong with
  it, so a control character in a project file reached the terminal verbatim
  over four lines of diagram; the verdict is folded onto one line and every
  byte of it is printable, as an invalid `[policy]` regex already was. The path
  in front of the colon is held to the same rule and for the same reason: it
  names a directory the project chose, so a `\x07` in that name rang the
  terminal's bell on the way past.
- Every example on the library page is compiled and run. `docs/library.md` says
  it is, but the page is hand-written prose and `cargo test --doc` reads only
  what is in the crate sources, so nothing had checked it since it was written;
  CI hands the page to `rustdoc --test` against the built `ocomment-core`. The
  docs job also pins mdBook, so the published HTML changes only when a commit
  changes it.
- The README links to the Markdown under `docs/`, which GitHub renders, rather
  than to a Pages site that is not published yet; one line names the site and
  says so. `docs/verify.md` says which version its examples pin, the way
  `docs/installation.md` does — the tag inside a signing identity is part of
  what the check proves.
- `--format github` folds a walked skip away unless `-v` asks for it, the way
  the human report already did. A run over a repository annotated every file it
  had no scanner for, so the checks tab filled with notices about Markdown and
  YAML. An I/O error and a path the caller named are still always annotated,
  `-q` included: `-q` trims the human report, and an annotation is the product
  of a machine format rather than commentary about it.
- An invalid `[policy]` regex is reported on one line and in full. The `regex`
  crate writes a parse error over four lines with a caret under the byte it
  stopped at; the report replaced the newlines with U+FFFD instead of folding
  them, so a single failure arrived as one unreadable line of replacement
  characters.
- `tools/release_manifests.py` defaults `--repository` to `P4suta/OComment`.
  The release workflow passes `$GITHUB_REPOSITORY`, so the old default only
  ever reached someone generating the definitions by hand — and pointed the
  Homebrew formula, the Scoop manifest, and the WinGet manifest it wrote at a
  repository that is not this one.
- Eleven ways the OCaml reference and the Rust engine disagreed, each now a
  named case in `spec/fixtures/v1/hazards.json`. The reference gave one generic
  `unterminated literal` message where the engine names the construct per
  language; read every `'` as a literal opener, where Rust Reference,
  *Lifetimes and loop labels* makes `'a` a lifetime that opens nothing;
  consumed an unterminated `r"` raw string to the end of the file in silence;
  took a vertical tab for layout whitespace, where `u8::is_ascii_whitespace`
  does not; trimmed only ASCII whitespace before looking for a directive word,
  so a `region` marker behind U+00A0 or U+2028 was removed rather than kept;
  read a C++ `R"` in the middle of an identifier as a raw string opener; gave
  up on a whole OCaml file at the first unterminated character literal; called
  every byte below space a shell blank, an HTML tag-name terminator, and a
  profile boundary; and read a `#!` at the start of an embedded `<script>` as
  the page's preamble. `tools/fuzz_differential.py` found the last seven; the
  first four came from the fuzz the Lua and TOML work ran.
- Two more, from the fuzz the YAML work ran. A `-->` behind a byte order mark
  closed an HTML-like comment in one implementation and not in the other, where
  ECMA-262 12.2 lists U+FEFF among `WhiteSpace` wherever it sits: both now walk
  the line in front of a `-->` treating the mark as the white space it is, so a
  space before it no longer hides the comment either. And the reference read
  `'\c` inside an OCaml comment as a character literal, where the manual makes
  one only of an apostrophe, a character or an escape sequence, and a closing
  apostrophe: the string that followed it was swallowed rather than left
  unterminated, and a comment that never closes came back valid. The comment
  scan now asks the same question the top-level scan already asked.
- A YAML block scalar body is measured from the node it hangs off, never from
  the column its own `|` or `>` sits in (YAML 1.2.2, 8.1.1.1). The header may
  stand anywhere past that owner: `key: !!str |` and `key: &x |` put node
  properties (6.9) in front of it, and `key:` may leave the indicator for the
  line below, indented as deeply as it likes. Reading the header's own column
  as the floor took a body indented less than the header for the end of the
  scalar, so every `#` line in it was reported as a comment and `ocomment fix`
  deleted the body under the default policy — and a `|` behind a tag or an
  anchor was not read as a header at all, which lost the whole body. Both
  implementations now carry the owner's indentation across the line break and
  read a property as the node property it is. A restart at the start of a line
  under a live carry is refused, because that owner is the one thing such a
  line does not say about itself. Eleven cases in
  `spec/fixtures/v1/hazards.json` pin the shapes.
- Removing comments from a YAML document never changes what it parses to, under
  any layout. A block scalar decides where its body ends from the lines *below*
  it (YAML 1.2.2, 8.1.1), which makes the lines under a body the one place in
  any language where the hole a removal leaves carries meaning — and it carried
  it in three ways. A line of spaces as wide as the comment, which `columns`
  writes, is indented at least as deep as the body it was terminating and is
  read back as content of it, whatever the header chomps. An empty line, which
  `lines` writes, is content under `|+` and `>+`, which keep the empty lines
  trailing a body (8.1.1.2). And the empty lines *between* a removed comment
  and the next line are `l-comment` only while the comment shelters them: once
  it is gone the `+` claims them too. So a whole-line comment sitting in the run
  of blank and comment lines under a block scalar body now goes with its whole
  line, terminator and all, under every layout and every chomping indicator, and
  under `|+`/`>+` it takes the blank run it was sheltering with it — never the
  blank lines above it, which were content already. `lines` gives up those
  lines' numbers and `columns` their columns rather than give up the value; it
  is the one exception either layout makes, and `docs/languages.md` states it.
  A phantom header is gone with it: `key: a |+` ends a plain scalar, and the
  trail is now hung off the headers the scanner itself recognises rather than
  off any `|` or `>` that ends a line. Sixteen cases in
  `spec/fixtures/v1/hazards.json` pin the shapes, and `tools/yaml_roundtrip.py`
  holds the invariant to PyYAML over thousands of generated documents.
- The other half of that invariant: the trail comment a block scalar leans on is
  now *kept*, because no removal there preserves the value. The line a body ends
  at is a comment shallower than the body's content (YAML 1.2.2, 8.1.1), and
  taking it — whole line and all, which is the least a removal can take — hands
  the lines under it back to the body. When one of those is a comment the run
  keeps and it is indented to the content depth, the body swallows it and the
  value grows a line; blanking the line instead is no better, since an empty
  line is content of the scalar whatever its indentation (8.1.1.2). Both
  implementations now weigh a block scalar's trail after the scan and give that
  one comment a sixth frozen keep reason, `structural in a YAML block scalar
  trail`, which `--explain` renders as a sentence naming the block scalar under
  the comment and the line that has to go before this one can. It is the one
  keep no setting reaches: `--policy all` removes the comment below it and the
  question with it, but a `keep_regex` that spares that comment leaves this one
  load-bearing. The depth is the body's *content* indentation — the
  explicit indentation indicator, or the first non-empty line's column
  (8.1.1.1) — not the floor a body line has to clear, so a surviving comment
  shallower than the content keeps nothing above it and the comment above it is
  removed as before. `DispositionExplanation::KeptStructural` and
  `explain_comment` name the rule for a library caller. Nine cases in
  `spec/fixtures/v1/hazards.json` pin the shapes, and `tools/yaml_roundtrip.py`
  gained a sweep of trails written on both sides of the body's own indentation —
  the old generator capped a trail comment one column short of it, so this whole
  half of the hazard was ungenerated.
- `tools/yaml_roundtrip.py` runs its layout and policy passes together instead
  of one after another. A pass costs one `fsync` per rewritten file, which is
  latency rather than work, so overlapping them is what pays: the full sweep now
  covers three policies rather than two and a third more documents in under half
  the wall time. CI runs the corpus and both enumerated sweeps in full and cuts
  only the pseudo-random set, whose cost is linear and whose value is not; the
  whole 2400 is one command away.
- A Ruby here document opened inside an interpolation takes the lines under the
  line it was written on. `puts "#{ <<EOS }"` queued the body on the
  interpolation's own scan, which the `}` returned from and dropped, so the body
  was read as code and a `#` line inside it was reported as a comment and
  removed. The queue now belongs to the physical line rather than to the scan
  reading it: openers are consumed left to right across the whole line whether
  they stand before an interpolation, inside one, inside a nested one, or inside
  an interpolation on another here document's body line — the order Ruby 3.3.12
  `Ripper.lex` gives — and it is drained wherever the lexer meets the line
  break, so a break inside an interpolation drains the openers written before it
  too. Eight cases in `spec/fixtures/v1/hazards.json` pin the shapes, each with
  the `Ripper.lex` output it was recorded against. The OCaml reference agrees.
- The two corpus runners hold `spec/fixtures/v1` to the same floors. Each
  carried its own copy of the numbers and they had drifted apart —
  `tools/differential.py` required 308 cases and
  `rust/ocomment-core/tests/spec_fixtures.rs` 306 — so two cases could have gone
  missing without either runner saying so. Both now read
  `spec/fixtures/v1/floor.txt`, which is the only place the numbers are written.
- The randomised property suites draw from one alphabet. `src/incremental.rs`
  said its pool was the one in `tests/properties.rs` and that the two were meant
  to stay the same list; they were not, and the incremental suite was missing
  sixteen of the multi-byte openers the whole-file suite had — every Lua long
  bracket, every triple-quoted string, and every PHP fragment among them, which
  are exactly the states a restart must never land inside. Both now draw from
  `ocomment_core::lexical_pool`, which also carries the Ruby interpolation
  boundary a here document header may be written across.
- A safe checkpoint may only stand where no decision made before it read past
  it, and that is a mechanism now rather than an audit. Every lookahead that
  can read beyond the byte the scan resumes at reports the furthest one it
  consulted — the here-document delimiter parse, the search for the `|` that
  ends an OCaml `{tag|`, the second `$` of a PostgreSQL dollar quote, the `(`
  of a C++ raw string, the `'` of an Oracle q-quote, and the bounded windows
  that tell a character literal from a lifetime — and `add_safe_checkpoint`
  refuses any position below that watermark, the end of the document included,
  because an append is an edit exactly there. Shell's quoted here-document
  delimiter is the shape that asked for it: `<<"EO`, a line break and `F"` name
  the delimiter `EO\nF`, so the parse has no line bound at all, and the path
  that gives up on an unterminated quote rewinds the scan to the byte after the
  operator and lexes those bytes again — which reached the same end only
  because two lexers happened to agree, which is a coincidence and not a
  guarantee. The checkpoint-soundness property asserts the watermark per
  language before it tries any restart, and caught OCaml offering three
  checkpoints inside what a `{`'s tag search had already read. No full-scan
  result changes; what changes is which restarts an incremental rescan may
  take.
- A bounded lookahead never decides a token across a line terminator. Rust's
  character-literal test read up to six bytes past the apostrophe and OCaml's
  up to eight, and both windows were allowed to run past a line break that the
  scanner offers a restart point behind — so the reading of a token on one line
  depended on bytes the incremental engine is entitled to rescan on their own,
  and an edit to the line below left a reused prefix describing a literal a
  full scan no longer sees. Both windows now stop at the terminator. Nothing
  valid is given up: `rustc` 1.97 reads `'ä` with its closing quote on the next
  line as a lifetime and reports `E0762` against that next line, `\` before a
  line terminator is a string continuation and no character escape, and
  `ocamlc` 5.5.0 rejects `'\` before a line break outright. What the stop costs
  is the reading and no report: an apostrophe before a non-ASCII character with
  no second apostrophe before the line ends cannot be told, within its line,
  from a Unicode lifetime or loop label. A Rust identifier is `XID_Start
  XID_Continue*` and has been since 1.53, so `fn f<'ä>() {}` and
  `'ä: loop { break 'ä }` both compile, and `rustc` separates them in the
  parser, which is where its `E0762` is raised. A lexer with a line-bounded
  window has no such judgement to make, so it reports neither and keeps such a
  file valid: over-keeping a comment on a file another tool will reject costs
  that file one comment, and calling a valid one invalid costs it its whole
  transformation. The cross-edit property test found the windows at 5,000
  cases; `rust-char-literal-across-newline` and
  `ocaml-char-literal-across-newline` pin the readings. The OCaml reference
  agrees.
- A lookahead is bounded by what its grammar allows rather than by the end of
  the file. The search for the `|` that ends an OCaml `{tag|` and the search for
  the second `$` of a PostgreSQL dollar-quoted string each read the whole
  document before giving up, and the watermark that keeps a checkpoint out of
  what a decision has read then withdrew every restart point below them — one
  stray `{` in an OCaml file cost the rest of that file its incremental
  restarts, and so did one `$` in a query. Each search now reads its tag's own
  character class and one byte more: `[a-z_]*` and then `|` (OCaml manual,
  Lexical conventions), an identifier or nothing and then `$` (PostgreSQL
  4.1.2.4). An Oracle q-quote already read one delimiter byte and no further. No
  reading changes — the same tags are accepted and the same ones rejected, and
  the differential corpus is untouched — only how far a rejection had to look;
  `a_class_bounded_tag_search_keeps_the_checkpoints_under_it` asserts the
  watermarks against the scan directly.
- The reach a here-document delimiter parse reports is pinned by tests that fail
  without it. A quoted delimiter word may carry a line terminator — `<<"EO`, a
  break, `F"` names the delimiter `EO` + newline + `F` — so the parse is a
  lookahead with no line bound, and the paths that give up rewind the scan to
  the byte after the operator and lex those bytes again. The document that
  covered this was invalid, and an invalid report is never reused, so the case
  passed with every `reach` call in the parse deleted. `cat <<#"` is the valid
  one: `#` is an ordinary word character to the delimiter parse and a comment
  opener to the scan that rewinds past it, so closing the quote two lines down
  turns the file from two comments into one unterminated here-document — and a
  rescan restarted from a line start the parse had read keeps both comments and
  calls it valid. A `scanner` unit test asserts the parse's reach on its own as
  well, so the instrumentation cannot go quiet again behind a document whose
  checkpoints move for some other reason.
- `alias%s(...)` and `undef%s(...)` are symbol literals. Ruby's `parse_percent`
  tests `EXPR_FNAME|EXPR_FITEM` before it reaches the spacing rule, so `%s`
  opens one after either keyword whether or not white space stands before the
  `%`; the scanner refused every percent literal in that position and read
  `alias%s(baz # x) %s(bar)` as a modulo, which made the `#` inside the first
  symbol a comment and, under a policy that removes one, took bytes Ruby has
  inside a literal. Only `s` is the exception — `%w`, `%q` and `/` after the
  same keyword are still operators, and `def` has no exception at all. Ground
  truth is `Ripper.lex` under Ruby 3.3.12, recorded in the note of
  `ruby-alias-percent-s`. The OCaml reference agrees.
