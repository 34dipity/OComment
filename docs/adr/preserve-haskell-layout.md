---
date: 2026-12-13
---

# Preserve Haskell layout in the built-in scanners

## Status

Accepted.

## Context

The bundled profile removed pragmas and read part of `<--` as a comment.
[Haskell lexical rules](https://www.haskell.org/onlinereport/haskell2010/haskellch2.html) distinguish an entire operator from a run of dashes.
[Layout](https://www.haskell.org/onlinereport/haskell2010/haskellch10.html) depends on the column of the first token after a keyword.

## Decision

Write independent Haskell scanners in Rust and OCaml.
Resolve explicit language settings before configured profiles, then use built-in detection.
Preserve newlines, tabs, and the character columns of following code in every layout.
Keep pragmas and build headers under the existing load-bearing policy.
Exclude prose and delimiters from [literate source](https://www.haskell.org/onlinereport/literate.html) edits.
Leave uncertain regions untouched.

## Alternatives

Extending the profile would require operator, quotation, and layout rules in the generic delimiter engine.
Invoking GHC would require users to install a compiler and introduce I/O into scanning.

## Consequences

Reports identify Haskell by name.
Exhaustive Rust matches need arms for `Language::Haskell` and `Dialect::LiterateHaskell`.
Compact output can keep whitespace.
Reconsider the scanner boundary if a compiler extension makes comment boundaries depend on project settings.

## Confirmation

Run `cargo xtask differential` to compare both implementations with the recorded fixtures.
Run `cargo xtask verify-local ghc` to compare tokens and virtual separators and typecheck each module before and after editing.
