# Scanner decision assurance

`keep_regex` protects every member of a contiguous comment block of the same kind when any member matches.
The [configuration contract](configuration.md) defines its boundaries and precedence.
`PreparedScanner::scan`, explanation output, and incremental scans use this decision before shape rules.
Style rules still apply to kept comments.

## Checked properties

The [proof inventory](https://github.com/P4suta/OComment/blob/main/proofs/inventory.toml) imports byte-for-byte snapshots of the actual Rust decision modules and proof admission function.
It checks these bounded properties with Kani 0.68.0, pinned in [the proof tool configuration](https://github.com/P4suta/OComment/blob/main/proofs/mise.toml).

Kani checks adjacency for gaps of 0 to 16 bytes.
A gap must contain only whitespace and exactly one logical line ending.
The scanner counts `LF`, `CRLF`, and `CR` as one ending each.
For blocks of 0 to 8 members, each member inherits the earliest configured match from its connected run.
The checks vary every join flag and optional machine-sized pattern index.
The admission harness checks all combinations of the six conditions for accepting proof results.

Each nonempty block harness requires reachable kept and removed outcomes for its selected member.
The empty block has one possible outcome and requires its own reachable empty witness.
The adjacency and admission harnesses each require reachable acceptance and refusal witnesses.
Kani must confirm every contract assertion even if the compiler introduces unreachable library assertions.
Separate block harnesses cover each length from 0 through 8 while keeping member data and the selected index arbitrary.
Each nonempty case checks an arbitrary member, so it covers every index without repeating the specification for each index in one execution.
Unwind bounds are 17 for at most 16 gap bytes and the member count plus one for each block case, with unwinding assertions enabled.
Six separate rejecting probes assert specific false claims about boundaries, propagation, and admission.
The gate requires their named assertion failures rather than accepting an arbitrary panic, solver error, or unwinding failure.

## Haskell operators and edits

The scanner groups adjacent operator symbols before deciding whether a run starts a line comment.
Kani checks the ASCII symbol table for every byte and the dash rule for all runs up to 24 bytes.
The witnesses include `<--`, `-->`, and `--⊕`.
The GHC check covers token boundaries, Unicode classification in context, and layout.

Kani checks span order and bounds for every machine-sized offset and length.
For sources up to 8 bytes, Kani checks that bytes outside up to two edits survive at their shifted positions.
Each replacement can contain up to 4 bytes.

The position checks cover both directions and the end boundary.
They exercise an exact segment up to 8 bytes long after at most 8 input and 16 output bytes.
They also build maps from a prefix edit on sources up to 8 bytes and from two edits on an 8-byte source.
The prefix replacement ranges from 0 to 4 bytes.
The two edits replace `0..2` with 0 to 4 bytes and `7..8` with 1 byte.
Four probes reject operator removal, overlapping edits, a byte kept inside a deletion, and an offset that ignores an insertion.

## Edit decisions and source maps

The [edit decision tests](https://github.com/P4suta/OComment/blob/main/rust/xtask/tests/edit_decisions.rs) classify functions in `edits`, `transform`, `style`, and `reflow`.
Each function has one entry.
The tests reject duplicate entries, unlisted functions, stale names, and direct `Edit` literals in other core modules.
The syntax check can't resolve aliases or expand macros.

Bounds, byte preservation, and position mapping require a named Kani proof in the inventory.
Other entries describe span values, calls to checked functions, external input spans, layout decisions, or text formatting.
The last two depend on the length and contents of the input.

`cargo xtask differential` compares the Rust and OCaml responses for each shared fixture.
For each successful transformation it also replays the edits and checks the output and every source map segment.
The replay can catch a shared mistake even when both drivers return the same bytes.

`cargo xtask verify-local properties` runs the edit property five times.
Each case builds up to 31 edits from independent byte sequences.
The test checks every unchanged byte, both directions of the position map, and the end of each buffer.
These tests cover generated inputs and the committed examples.
The [decision record](adr/check-edit-refinement.md) describes the limits of the proof.

## Biome suppression headers

The classifier recognizes the four headers in [Biome's suppression syntax](https://biomejs.dev/analyzer/suppressions/).
Each header must begin a comment-content line and end at whitespace or the end of that line.
A block comment can put decorative stars before the header.
In a line comment, a prose prefix still disqualifies the header.
The existing comment normalization folds case before this decision.
Biome validates suppression categories, arguments, and range placement.
OComment classifies the header without duplicating those validations.
The common classifier also handles comments from a declared GraphQL profile.
This change adds no built-in GraphQL scanner.

The keyword check covers every byte sequence up to 24 bytes, including invalid UTF-8 and longer words that share a marker prefix.

The keyword harness uses an unwind bound of 25 with unwinding assertions enabled.
It requires a reachable witness for each of the four identities and for rejection.
Two probes check rejection of a longer word and an unknown keyword.
The proof imports the production keyword decision after token extraction.
Comment-line splitting, Unicode whitespace, and decorative-star handling use the standard library in the scanner adapter.
Native tests and the independent reference check those adapter semantics, language entry points, policies, and incremental edits.
The keyword proof supplies no formal verification of that adapter.

## Generic arrow functions in TypeScript

The scanner uses the [TypeScript 5.9.3 lookahead rule](https://github.com/microsoft/TypeScript/blob/v5.9.3/src/compiler/parser.ts#L5341) to distinguish a generic arrow head from JSX.
After an optional leading `const` and a parameter name, a comma or equals token selects type parameters.
An `extends` token does the same unless its next token is equals, greater-than, or slash.
Those three tokens can belong to JSX attributes.

The source-bound goal proof covers all seven states of the production `AfterName` type.
It requires both lexical goals to be reachable and checks two separate false-claim probes.
The goal proof covers the decision after token extraction.
A second proof compares the Unicode escape decoder with an independent hexadecimal scalar specification for every byte prefix up to 12 bytes.
It checks fixed-width and braced escapes, leading zeros, consumed width, malformed input, surrogate rejection, and the Unicode scalar limit.
Its unwind bound is 13, and separate false-claim probes require rejection of a surrogate and an out-of-range value.
The scalar syntax follows the [ECMAScript lexical grammar](https://tc39.es/ecma262/multipage/ecmascript-language-lexical-grammar.html#prod-UnicodeEscapeSequence).
This bounded decoder proof supplies no proof of Unicode identifier membership or of arbitrarily long escapes.
Tokenization, Unicode trivia, identifier classification, and full syntax validity remain separate integration checks.
The Rust and OCaml scanners identify tokens independently.
An editor unit test also passes the shared regression sources to the locked TypeScript compiler with diagnostic reporting enabled.
It checks both accepted sources and rejected syntax through that independent parser.

## Pinned action annotations

The YAML scanner protects same-line reference metadata beside a repository-shaped `uses:` value with a full hexadecimal commit pin.
This follows the [Renovate action annotation contract](https://docs.renovatebot.com/modules/manager/github-actions/).
Bare reference names follow [Git's reference naming rules](https://git-scm.com/docs/git-check-ref-format) with one-level names allowed.
Version-like metadata also supports `pin`, `tag=`, and a following explanation.
The classification recognizes syntax without resolving the reference or checking that it names the pinned commit.
It uses YAML token context rather than filenames, so an identical annotated `uses:` line in another YAML file has the same classification.

Kani checks every byte sequence up to 65 bytes for a 40-byte or 64-byte hexadecimal digest.
It checks the Git reference grammar and the numeric part of version tokens for inputs up to 24 bytes.
The metadata check uses every trimmed payload up to 24 bytes.
It checks the spans passed to the reference and version predicates and tries every combination of their results.

The proof checks eight ways to write a workflow line.
Six examples use the `uses` key with different quotes, indentation, and paths.
The proof rejects a `run` key and a missing space after the colon.
The prefix proof checks the key, path, and closing quote required by each form.
The context proof checks where the action name, digest, and annotation begin and end.
The proof covers up to 26 bytes before the first `@` and both digest widths.
It covers up to 24 bytes after `#` and the space that follows it.
The last digest byte must fall outside `u8::is_ascii_whitespace` so trimming preserves the token boundary.
The separate digest check covers all byte values.

The context proof uses both results of each predicate.
It requires a kept outcome at each width and rejection for an invalid pin, annotation, or context.
Four probes call the full decision with a short pin, a nonhexadecimal pin, a different key, and missing context.
The unwind bounds are 66 for pins, 25 for metadata, 28 for context, and 129 for the probes.
General YAML tokenization and unbounded line forms lie outside the proof.
Native tests compare bare reference decisions with the real Git checker and compare incremental edits with fresh scans.
The independent OCaml reader and shared transformation fixtures check quoted and block scalars, ordinary controls, BOM, line endings, policies, and metadata explanations.

## Local verification

Run `mise x -- cargo xtask verify-local` from a Git checkout with Docker available.
The command copies the working tree contents of tracked files into a temporary directory.
Add new inputs to the Git index before running the checks.
Each tracked path must name a regular file and contain no symbolic links.
The verifier opens each directory in the path in turn.
It copies the file through the same handle it checks.
The containers use disposable volumes and never edit the checkout.
The runner labels both Docker volumes with `io.github.p4suta.ocomment.verify-local` and prints the value for the run.
It removes the volumes on exit and reports removal failures.
Before the first copy, the verifier prints the path of the temporary directory on standard error.
The directory name starts with `ocomment-verify-` and serves as the Docker volume label value.
An interruption can leave a partial copy on the local machine before Docker creates any volumes.
After the process has stopped, remove only the exact directory in the message if it still exists.
Later interruptions can also leave copies on the Docker host.
Use a trusted local Docker daemon.

After an interruption, use the [volume label filter](https://docs.docker.com/reference/cli/docker/volume/ls/#label) to locate the run.

```sh
docker volume ls --filter label=io.github.p4suta.ocomment.verify-local --format '{{.Name}} {{.Labels}}'
```

Confirm that the matching run has ended before removing an unused volume by its exact name with `docker volume rm`.
A running check can release a volume between containers.

Tool installation and dependency downloads need network access.
Each group of checks that shares Docker volumes installs its tools and fetches dependencies before the first build.
After the first build starts, every container that uses the same volumes runs offline.
The proof suite uses separate volumes.
The checks run offline with two CPUs, 2 GiB of memory, a limit of 256 processes, and a 900-second timeout per container.
The proof suite requires support for Linux on x86-64.

Omit the suite name to run all six checks.
To repeat a single check, append its name to the command.

The `ghc` suite compares GHC tokens, including implicit layout tokens, and typechecks the original and edited Haskell modules in all three layouts.
The `Adjacent.hs` example disables multiline strings.
The `ExternalQuote.hs` example uses an external Template Haskell flag and a closing delimiter inside a string.
The `QuotesOnly.hs` example checks that `NoTemplateHaskell` leaves `TemplateHaskellQuotes` enabled.
The `BareReturn.lhs` example opens a multiline string after a bare carriage return on a Bird track.
The `LineMarkers.hs` example checks the line markers GHC reads inside block comments and the implicit separators they produce.
The `Splice.hs` example checks comments that separate an operator from a newline or continue across lines during preprocessing.
The `Joined.hs` example keeps bindings that would look like part of a block comment before preprocessing.
The `CommentEnds.hs` example checks form feeds, carriage returns, and CRLF line endings.
The `Forward.hs` example passes a flag to the preprocessor across two pragmas.
The `StringFlags.hs` example uses quoted compiler flags with a numeric escape.
The `Mixed.hs` example enables multiline strings after a warning flag in a second `OPTIONS_GHC` pragma.
The `External.hs` example must preserve the token stream and pass type checking with multiline strings enabled and disabled.
The verifier reads the argument types of dynamic flags from GHC.
It checks that passing an extension name as a flag argument leaves the selected string syntax unchanged.
The argument can appear in the same pragma or the following one.
The `git` suite tests partial staging, conflicting edits, index locks, rollback, and retries in temporary repositories and directories.

The `properties` suite runs the incremental scanning properties five times with `PROPTEST_CASES=5000`.
The `fuzz` suite checks 4,096 inputs with cargo-fuzz and AddressSanitizer.
Both suites compare incremental and full scans for every built-in language and every declared dialect.
The workspace tests compare `lexical_pool::language_dialects()` with `spec/languages.toml` and reject missing or duplicate pairs.

The `mutants` suite uses cargo-mutants 27.1.0 to change selected functions for edits, protection, incremental scanning, line breaks, and writeback.
The mutation check requires a successful baseline for each group and a test failure for every planned mutation.
Missing functions, skipped or duplicate results, build failures, and timeouts fail verification.
The `proofs` suite runs the same Kani harnesses as the release gate.

Run `cargo xtask preflight` for the project checks and the Rust and OCaml comparison.

## Commands and release gate

The normal `cargo xtask preflight` and pull-request Rust job run `cargo xtask proofs --check`.
This validates the inventory, input paths, pinned verifier, and harness syntax and formatting without running Kani.

Run the proof suite on the Linux verification runner with the pinned toolchain.

```sh
mise trust --quiet proofs/mise.toml
mise -C proofs x rust cargo:kani-verifier -- cargo kani setup
mise -C proofs x rust cargo:kani-verifier -- cargo run --locked --manifest-path ../rust/Cargo.toml -p xtask -- proofs
```

Run Kani inside a bounded Linux container for local verification.
The release metadata job runs the same project command before packaging can begin.
`cargo xtask release-check` also runs it after preflight.
The gate requires Kani 0.68.0 with `CBMC 6.11.0` on `x86_64-unknown-linux-gnu`.
Every declared harness must finish with the expected assertions and coverage witnesses.
The gate checks input hashes and writes source snapshots and results under `rust/target/assurance/`.
A timeout after 180 seconds per harness fails the run.
Each invocation starts from fresh results.

## Limits and complementary checks

The proofs cover the imported Rust functions within the stated bounds.
They trust Kani, its compiler and solver, the lexical token boundaries, comment normalization, and the regular expression adapter.
They also assume a trusted local toolchain and filesystem.
The receipt parser and filesystem adapter have ordinary success and refusal tests.
The independent OCaml implementation, recorded differential fixtures, explanation tests, and full-versus-incremental comparisons check observable integration behavior.
The block fixtures cover matching at the first, middle, and last member, separation by blank lines, code and comment kind, line ending variants, style precedence, and declared language profiles.
The gate counts only completed proofs.
When a pure decision changes, update its inventory entry and harnesses.
Expand the bounds or supply an unbounded argument before extending a claim.
The [decision record](adr/verify-comment-block-decisions.md) explains the verification boundary.
