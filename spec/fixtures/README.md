# Shared fixtures

The cases in `v1/*.json` define the expected behavior for both implementations.
Keep the input bytes in the corpus so every runner reads the same examples.
The loaders read the JSON files in filename order.
Each case needs an ID unique across the corpus.

The Python runner in `tools/differential.py` sends each case to the Rust engine and the OCaml reference through the [differential protocol](../differential-protocol.md).
The replies must agree and match the recorded fields in `expect`.
The Rust tests in `rust/ocomment-core/tests/spec_fixtures.rs` also check the recorded fields without the OCaml toolchain.

The file `v1/floor.txt` sets two lower bounds.
The `cases` entry counts inputs and `expectations` counts cases with recorded results.
Define each entry once.
The Python runner checks the case count and lets you record missing expectations.
The Rust tests check both counts.
The generator in `tools/gen_selftest_corpus.py` checks both counts after it omits unrecorded cases.

The Python tools reject duplicate JSON fields, repeated IDs, and repeated floor entries.
Driver replies must include one outcome for each request in input order.
Use finite numbers in the corpus and replies.

## Case schema

```json
{
  "version": 1,
  "cases": [
    {
      "id": "sql-mysql-dash-boundary",
      "language": "sql",
      "dialect": "mysql",
      "operation": "transform",
      "options": { "policy": "safe", "layout": "lines" },
      "source_utf8": "select 1--2; -- remove\n",
      "note": "MySQL treats two dashes followed by a space as a comment opener.",
      "expect": {
        "valid": true,
        "comments": [{ "start": 13, "end": 22, "kind": "line", "action": "remove" }],
        "diagnostics": [],
        "output_utf8": "select 1--2; \n"
      }
    }
  ]
}
```

Use a stable `id` in kebab case and supply a built-in `language` for every case.
The runners use `id` to identify a failure.
The optional `dialect` selects a grammar within the language.
Choose the policy and layout in `options`.
The defaults are `conservative` and `lines`.
Use either `dialect` or `options.dialect` to select a grammar.
Both drivers reject unknown option names and values of the wrong type.

The default `operation` is `transform`.
Use `scan` to inspect the report alone.
The `scan-profile` and `transform-profile` operations require a declarative `profile`.
Give `transform-spans` an ordered list of `spans` with `start`, `end`, and `kind`.
Each `apply_edits` request needs ordered `edits` with a half-open byte `span` and a `replacement_base64` value.
Each span includes the byte at `start` and excludes the byte at `end`.

### Source encoding

Choose exactly one source field.
Use `source_utf8` for ordinary UTF-8 text.
Tabs and line endings are valid in `source_utf8`.
Use `source_base64` for other control characters, invalid UTF-8, Unicode line and paragraph separators, and formatting characters.
Encode private-use, surrogate, and unassigned code points as bytes too.
Store generated inputs as fixed Base64 values so generator changes leave the cases intact.
Use canonical Base64 with padding.

### `expect`

Each field in `expect` checks one part of the result.
Omit a field to leave that part unchecked.
An empty array requires the corresponding list to be empty.

The `valid` field checks `ScanReport::valid`.
The `comments` array checks every comment in order by `start`, `end`, `kind`, and `action`.
The action can be `keep`, `rewrite`, or `remove`.
The `diagnostics` array checks each `code`, `start`, and `end`.
The `runs` array checks the `start`, `end`, `origin`, `rule`, and `replacement` of each rewritten passage.

Use `output_utf8` or `output_base64` to check the output bytes.
The encoding rules match the source fields.
The `scan` and `scan-profile` operations produce only a report.
The `apply_edits` operation produces only output bytes.

The Rust tests check every transformation, including cases without an `expect` block.
Edits must be in order, stay within the source, and cover nonoverlapping spans.
Applying the edits once must reproduce the output.

## Adding a case

Choose the file that covers the behavior under test.
Use `builtins.json` for basic language coverage and `hazards.json` for cases that cross language boundaries.
Write a `note` naming the rule, its source, and the expected behavior.

Leave out `expect` and run `opam exec -- cargo xtask differential`.
Resolve any disagreement between the two implementations before recording a result.
After recording the result, run both test suites again and update the embedded cases with `python3 tools/gen_selftest_corpus.py`.

When reorganizing the corpus, update both counts in `v1/floor.txt` to protect the recorded coverage.
You can also raise the counts when adding cases.

## Recording an `expect` block

Run the recorder to generate `expect` blocks.

```sh
cargo build --manifest-path rust/Cargo.toml -p ocomment-core --example ref_driver --locked
opam exec -- dune build --root ocaml bin/main.exe
python3 tools/differential.py --record
```

The recorder compares all driver replies and validates every missing expectation before writing files.
It updates only files with missing expectations.
A fully recorded file keeps its original bytes.

The recorder omits output longer than 1,024 bytes.
The differential comparison still checks the complete output.
Use `output_base64` for binary output and text that contains control characters outside tabs and line endings.

To change an expectation, remove its `expect` block and record the case again.
Describe the rule in the case note and document the behavior change in `CHANGELOG.md`.
Include the updated expectation in the same commit.
