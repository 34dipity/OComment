use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt, str::FromStr};

use crate::{ByteSpan, Edit, SourceMap};

fn fold_compact(value: &str) -> String {
    value.to_ascii_lowercase().replace(['_', '-'], "")
}

fn fold_kebab(value: &str) -> String {
    value.to_ascii_lowercase().replace('_', "-")
}

fn fold_lower(value: &str) -> String {
    value.to_ascii_lowercase()
}

fn lookup<T: Copy>(
    all: &[T],
    folded: &str,
    name: fn(T) -> &'static str,
    aliases: fn(T) -> &'static [&'static str],
) -> Option<T> {
    all.iter()
        .copied()
        .find(|value| name(*value) == folded || aliases(*value).contains(&folded))
}

/// A language OComment has a built-in scanner for.
///
/// The serde representation is the canonical name [`Self::as_str`] returns.
/// [`FromStr`] accepts that name and every spelling in [`Self::aliases`],
/// case-folded and with `-` and `_` ignored, so `C++`, `cxx` and `cpp` all name [`Self::Cpp`].
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    /// Rust, detected from `.rs`.
    Rust,
    /// OCaml, detected from `.ml` and `.mli`.
    Ocaml,
    /// C, detected from `.c` and `.h`; `.m` selects [`Dialect::ObjectiveC`].
    C,
    /// C++, detected from `.cpp` and its siblings; `.mm` and `.cu` select [`Dialect::ObjectiveCpp`] and [`Dialect::Cuda`].
    Cpp,
    /// Go, detected from `.go`.
    Go,
    /// Java, detected from `.java`.
    Java,
    /// JavaScript, detected from `.js`, `.mjs` and `.cjs`; `.jsx` selects [`Dialect::Jsx`].
    #[serde(rename = "javascript")]
    JavaScript,
    /// TypeScript, detected from `.ts`, `.mts` and `.cts`; `.tsx` selects [`Dialect::Tsx`].
    #[serde(rename = "typescript")]
    TypeScript,
    /// Python, detected from `.py`, `.pyw` and `.pyi`.
    Python,
    /// Shell, detected from `.sh`, `.bash` and `.zsh`.
    Shell,
    /// HTML, detected from `.html` and its siblings.
    /// `<script>` and `<style>` bodies are scanned as JavaScript and CSS.
    Html,
    /// CSS, detected from `.css`.
    Css,
    /// JSON with comments, detected from `.jsonc`, `.json5`, and from a `tsconfig.json` or `jsconfig.json` name.
    Jsonc,
    /// SQL, detected from `.sql`.
    /// The [`Dialect`] decides the string and comment rules.
    Sql,
    /// Kotlin, detected from `.kt` and `.kts`.
    Kotlin,
    /// TOML, detected from `.toml` and from the lock file names written in it, such as `Cargo.lock`.
    Toml,
    /// Lua, detected from `.lua` and `.rockspec`, and from a `lua` or `luajit` `#!` line.
    Lua,
    /// YAML, detected from `.yml` and `.yaml`, and from the extensionless configuration names written in it, such as `.clang-format`.
    Yaml,
    /// PHP, detected from `.php`, `.phtml` and `.phpt`, and from a `php` `#!` line.
    /// The inline HTML around the `<?php ... ?>` tags is content.
    Php,
    /// Ruby, detected from `.rb` and its siblings, from the extensionless project files written in it, such as `Gemfile`, and from a `ruby` `#!` line.
    Ruby,
    /// Zig, detected from `.zig` and from the `.zon` of Zig Object Notation.
    /// It has no block comment: `/*` is two operators.
    Zig,
    /// R, detected from `.r` in either case, from a `.Rprofile` name, and from an `Rscript` or `r` `#!` line.
    R,
    /// Dart, detected from `.dart` and from a `dart` `#!` line.
    /// Its block comments nest.
    Dart,
    /// Swift, detected from `.swift` and from a `swift` `#!` line.
    /// Its block comments nest and `#/ ... /#` is an opaque regular expression literal.
    Swift,
    /// C#, detected from `.cs` and from the `.csx` of a script.
    /// A line whose first non-blank byte is `#` is a preprocessor directive and carries at most a `//` comment.
    #[serde(rename = "csharp")]
    CSharp,
    /// Scala, detected from `.scala` and from the `.sc` of a script, and from a `scala` or `scala-cli` `#!` line.
    /// Its block comments nest, a string is interpolated when an identifier stands directly before its quote,
    /// and a `<` with the shape of an XML literal opens one.
    Scala,
    /// Vue, detected from the `.vue` of a single-file component.
    /// Its template is HTML with `{{ ... }}` code, and its `<script>` and `<style>` bodies are scanned as their own languages, the `lang` attribute choosing which.
    Vue,
    /// Svelte, detected from the `.svelte` of a component.
    /// Its template is HTML with `{ ... }` code, and its `<script>` and `<style>` bodies are scanned as their own languages.
    Svelte,
    /// Markdown, detected from `.md`, `.markdown` and the `.Rmd` of an R Markdown document.
    /// HTML comments are comments, fenced code blocks are scanned as the language their info string names, and inline and indented code are opaque.
    Markdown,
    /// Perl, detected from `.pl`, `.pm` and `.t`, and from a `perl` `#!` line.
    /// Its quote words, here-documents and regular expressions hide a `#`, its POD blocks are opaque, and a `/` the parse context alone settles is reported as lexically ambiguous.
    Perl,
    /// Haskell source, boot modules and signatures.
    Haskell,
    /// Lean proofs, programs, and Lake build definitions.
    Lean,
    /// Rocq and Coq vernacular files.
    Rocq,
    /// Agda modules, pragmas, and literate proofs.
    Agda,
    /// Idris modules, packages, and Bird-style literate sources.
    Idris,
    /// Isabelle theories with nested cartouches.
    Isabelle,
    /// Standard ML and HOL4 sources.
    Sml,
    /// F* modules and interfaces.
    Fstar,
    /// Why3 theories and WhyML programs.
    Whyml,
    /// Dafny programs and specifications.
    Dafny,
    /// Boogie verification programs.
    Boogie,
    /// Viper verification programs.
    Viper,
    /// TLA+ specifications with embedded PlusCal algorithms.
    Tla,
    /// Quint specifications.
    Quint,
    /// Alloy models.
    Alloy,
    /// SMT-LIB scripts and SyGuS problems.
    Smtlib,
    /// PVS theories and embedded proof scripts.
    Pvs,
    /// ACL2 books and Common Lisp sources.
    Acl2,
    /// Metamath databases with delimited comments.
    Metamath,
    /// Mizar articles.
    Mizar,
    /// Twelf signatures and logic programs.
    Twelf,
    /// TPTP problems and axioms.
    Tptp,
    /// NuSMV and nuXmv models.
    Nusmv,
    /// Promela models for SPIN.
    Promela,
    /// Ada programs, SPARK contracts, and GPR projects.
    Ada,
    /// SystemVerilog and Verilog hardware descriptions.
    Systemverilog,
    /// Cryptol specifications.
    Cryptol,
    /// SAWScript verification scripts.
    Saw,
    /// Dedukti signatures and rewrite rules.
    Dedukti,
    /// Lambdapi modules and proof scripts.
    Lambdapi,
    /// Abella proofs and theorem declarations.
    Abella,
    /// Beluga and Harpoon proofs.
    Beluga,
    /// EasyCrypt theories.
    Easycrypt,
    /// ProVerif source and library files.
    Proverif,
    /// Tamarin theory files.
    Tamarin,
    /// PRISM probabilistic models and properties.
    Prism,
    /// B machines, refinements, and implementations.
    Bmethod,
    /// VHDL with embedded property specifications.
    Vhdl,
    /// DIMACS and quantified constraint files.
    Dimacs,
    /// Cabal packages and project files.
    Cabal,
    /// Ninja build descriptions.
    Ninja,
    /// Java and Gradle properties.
    Properties,
    /// INI configuration and section files.
    Ini,
    /// Windows batch scripts.
    Batch,
    /// Dockerfiles and Containerfiles with parser directives.
    Dockerfile,
    /// Makefiles with continued lines and recipe bodies.
    Makefile,
    /// CMake lists, scripts, and bracket arguments.
    Cmake,
    /// Meson builds and option declarations.
    Meson,
    /// GN build descriptions.
    Gn,
    /// Bazel, Buck, and Tilt build definitions.
    Starlark,
    /// Just recipes and expressions.
    Just,
    /// Git configuration and submodule files.
    Gitconfig,
    /// opam packages with quoted fields and nested block comments.
    Opam,
    /// Dune build files with semicolon comments and quoted arguments.
    Dune,
    /// Environment files with quoted values.
    Dotenv,
    /// Earthly build recipes.
    Earthly,
    /// fish shell scripts.
    Fish,
    /// Nushell pipelines and scripts.
    Nushell,
    /// Protocol Buffers definitions.
    Protobuf,
    /// Rego policies and metadata.
    Rego,
    /// Terraform, OpenTofu, Terragrunt, and HCL configuration.
    Hcl,
    /// Nix expressions and derivations.
    Nix,
    /// Dhall configuration expressions.
    Dhall,
    /// Jsonnet templates and libraries.
    Jsonnet,
    /// CUE configuration and constraints.
    Cue,
    /// Bicep deployments and parameters.
    Bicep,
    /// Groovy scripts, Jenkins pipelines, and Gradle builds.
    Groovy,
    /// PowerShell scripts, modules, and data files.
    Powershell,
    /// Puppet manifests with regular expressions and heredocs.
    Puppet,
    /// XML files including Maven, Ant, MSBuild, and NuGet projects.
    Xml,
    /// Jinja templates with raw blocks.
    Jinja,
    /// Go templates and Helm helper definitions.
    Gotemplate,
    /// Bazel options and configuration files.
    Bazelrc,
    /// Xcode build configuration files.
    Xcconfig,
    /// No built-in scanner, and the default.
    ///
    /// Scanning it yields no comments and one `unknown-language` error diagnostic.
    /// A syntax with no built-in scanner is handled by a [`DeclarativeProfile`](crate::DeclarativeProfile) or by [`transform_spans`](crate::transform_spans) instead.
    #[default]
    Unknown,
}

impl Language {
    pub(crate) const fn preserves_layout(self) -> bool {
        matches!(
            self,
            Self::Haskell
                | Self::Lean
                | Self::Agda
                | Self::Idris
                | Self::Fstar
                | Self::Cryptol
                | Self::Saw
                | Self::Cabal
                | Self::Ninja
                | Self::Properties
                | Self::Ini
                | Self::Batch
                | Self::Dockerfile
                | Self::Makefile
                | Self::Just
                | Self::Gitconfig
                | Self::Dune
                | Self::Dotenv
                | Self::Earthly
                | Self::Fish
                | Self::Powershell
                | Self::Puppet
                | Self::Xml
                | Self::Jinja
                | Self::Gotemplate
                | Self::Bazelrc
                | Self::Xcconfig
        )
    }

    /// The dialects supported by this scanner, including the default.
    pub const fn dialects(self) -> &'static [Dialect] {
        match self {
            Self::JavaScript => &[Dialect::Standard, Dialect::Jsx],
            Self::TypeScript => &[Dialect::Standard, Dialect::Tsx],
            Self::C => &[Dialect::Standard, Dialect::ObjectiveC, Dialect::GnuC],
            Self::Cpp => &[
                Dialect::Standard,
                Dialect::ObjectiveCpp,
                Dialect::GnuCpp,
                Dialect::Cuda,
            ],
            Self::Css => &[Dialect::Standard, Dialect::Scss, Dialect::Sass],
            Self::Haskell => &[Dialect::Standard, Dialect::LiterateHaskell],
            Self::Idris => &[
                Dialect::Standard,
                Dialect::LiterateIdris,
                Dialect::IdrisMarkdown,
                Dialect::IdrisTypst,
                Dialect::IdrisOrg,
                Dialect::IdrisTex,
                Dialect::IdrisPackage,
            ],
            Self::Agda => &[
                Dialect::Standard,
                Dialect::LiterateAgda,
                Dialect::AgdaMarkdown,
                Dialect::AgdaTypst,
                Dialect::AgdaOrg,
                Dialect::AgdaRst,
                Dialect::AgdaForester,
            ],
            Self::Cryptol => &[
                Dialect::Standard,
                Dialect::CryptolTex,
                Dialect::CryptolRst,
                Dialect::CryptolMarkdown,
            ],
            Self::Shell => &[
                Dialect::Standard,
                Dialect::PosixSh,
                Dialect::Bash53,
                Dialect::Zsh,
            ],
            Self::Sql => &[
                Dialect::Standard,
                Dialect::PostgreSql,
                Dialect::MySql,
                Dialect::Sqlite,
                Dialect::TSql,
                Dialect::Oracle,
            ],
            Self::Rust
            | Self::Ocaml
            | Self::Go
            | Self::Java
            | Self::Python
            | Self::Html
            | Self::Jsonc
            | Self::Kotlin
            | Self::Toml
            | Self::Lua
            | Self::Yaml
            | Self::Php
            | Self::Ruby
            | Self::Zig
            | Self::R
            | Self::Dart
            | Self::Swift
            | Self::CSharp
            | Self::Scala
            | Self::Vue
            | Self::Svelte
            | Self::Markdown
            | Self::Perl
            | Self::Lean
            | Self::Rocq
            | Self::Isabelle
            | Self::Sml
            | Self::Fstar
            | Self::Whyml
            | Self::Dafny
            | Self::Boogie
            | Self::Viper
            | Self::Tla
            | Self::Quint
            | Self::Alloy
            | Self::Smtlib
            | Self::Pvs
            | Self::Acl2
            | Self::Metamath
            | Self::Mizar
            | Self::Twelf
            | Self::Tptp
            | Self::Nusmv
            | Self::Promela
            | Self::Ada
            | Self::Systemverilog
            | Self::Saw
            | Self::Dedukti
            | Self::Lambdapi
            | Self::Abella
            | Self::Beluga
            | Self::Easycrypt
            | Self::Proverif
            | Self::Tamarin
            | Self::Prism
            | Self::Bmethod
            | Self::Vhdl
            | Self::Dimacs
            | Self::Cabal
            | Self::Ninja
            | Self::Properties
            | Self::Ini
            | Self::Batch
            | Self::Dockerfile
            | Self::Makefile
            | Self::Cmake
            | Self::Meson
            | Self::Gn
            | Self::Starlark
            | Self::Just
            | Self::Gitconfig
            | Self::Opam
            | Self::Dune
            | Self::Dotenv
            | Self::Earthly
            | Self::Fish
            | Self::Nushell
            | Self::Protobuf
            | Self::Rego
            | Self::Hcl
            | Self::Nix
            | Self::Dhall
            | Self::Jsonnet
            | Self::Cue
            | Self::Bicep
            | Self::Groovy
            | Self::Powershell
            | Self::Puppet
            | Self::Xml
            | Self::Jinja
            | Self::Gotemplate
            | Self::Bazelrc
            | Self::Xcconfig
            | Self::Unknown => &[Dialect::Standard],
        }
    }

    /// Every CLI-visible language; `Unknown` is deliberately excluded.
    pub const ALL: [Self; 104] = [
        Self::Rust,
        Self::Ocaml,
        Self::C,
        Self::Cpp,
        Self::Go,
        Self::Java,
        Self::JavaScript,
        Self::TypeScript,
        Self::Python,
        Self::Shell,
        Self::Html,
        Self::Css,
        Self::Jsonc,
        Self::Sql,
        Self::Kotlin,
        Self::Toml,
        Self::Lua,
        Self::Yaml,
        Self::Php,
        Self::Ruby,
        Self::Zig,
        Self::R,
        Self::Dart,
        Self::Swift,
        Self::CSharp,
        Self::Scala,
        Self::Vue,
        Self::Svelte,
        Self::Markdown,
        Self::Perl,
        Self::Haskell,
        Self::Lean,
        Self::Rocq,
        Self::Agda,
        Self::Idris,
        Self::Isabelle,
        Self::Sml,
        Self::Fstar,
        Self::Whyml,
        Self::Dafny,
        Self::Boogie,
        Self::Viper,
        Self::Tla,
        Self::Quint,
        Self::Alloy,
        Self::Smtlib,
        Self::Pvs,
        Self::Acl2,
        Self::Metamath,
        Self::Mizar,
        Self::Twelf,
        Self::Tptp,
        Self::Nusmv,
        Self::Promela,
        Self::Ada,
        Self::Systemverilog,
        Self::Cryptol,
        Self::Saw,
        Self::Dedukti,
        Self::Lambdapi,
        Self::Abella,
        Self::Beluga,
        Self::Easycrypt,
        Self::Proverif,
        Self::Tamarin,
        Self::Prism,
        Self::Bmethod,
        Self::Vhdl,
        Self::Dimacs,
        Self::Cabal,
        Self::Ninja,
        Self::Properties,
        Self::Ini,
        Self::Batch,
        Self::Dockerfile,
        Self::Makefile,
        Self::Cmake,
        Self::Meson,
        Self::Gn,
        Self::Starlark,
        Self::Just,
        Self::Gitconfig,
        Self::Opam,
        Self::Dune,
        Self::Dotenv,
        Self::Earthly,
        Self::Fish,
        Self::Nushell,
        Self::Protobuf,
        Self::Rego,
        Self::Hcl,
        Self::Nix,
        Self::Dhall,
        Self::Jsonnet,
        Self::Cue,
        Self::Bicep,
        Self::Groovy,
        Self::Powershell,
        Self::Puppet,
        Self::Xml,
        Self::Jinja,
        Self::Gotemplate,
        Self::Bazelrc,
        Self::Xcconfig,
    ];

    /// The canonical name, identical to the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Ocaml => "ocaml",
            Self::C => "c",
            Self::Cpp => "cpp",
            Self::Go => "go",
            Self::Java => "java",
            Self::JavaScript => "javascript",
            Self::TypeScript => "typescript",
            Self::Python => "python",
            Self::Shell => "shell",
            Self::Html => "html",
            Self::Css => "css",
            Self::Jsonc => "jsonc",
            Self::Sql => "sql",
            Self::Kotlin => "kotlin",
            Self::Toml => "toml",
            Self::Lua => "lua",
            Self::Yaml => "yaml",
            Self::Php => "php",
            Self::Ruby => "ruby",
            Self::Zig => "zig",
            Self::R => "r",
            Self::Dart => "dart",
            Self::Swift => "swift",
            Self::CSharp => "csharp",
            Self::Scala => "scala",
            Self::Vue => "vue",
            Self::Svelte => "svelte",
            Self::Markdown => "markdown",
            Self::Perl => "perl",
            Self::Haskell => "haskell",
            Self::Lean => "lean",
            Self::Rocq => "rocq",
            Self::Agda => "agda",
            Self::Idris => "idris",
            Self::Isabelle => "isabelle",
            Self::Sml => "sml",
            Self::Fstar => "fstar",
            Self::Whyml => "whyml",
            Self::Dafny => "dafny",
            Self::Boogie => "boogie",
            Self::Viper => "viper",
            Self::Tla => "tla",
            Self::Quint => "quint",
            Self::Alloy => "alloy",
            Self::Smtlib => "smtlib",
            Self::Pvs => "pvs",
            Self::Acl2 => "acl2",
            Self::Metamath => "metamath",
            Self::Mizar => "mizar",
            Self::Twelf => "twelf",
            Self::Tptp => "tptp",
            Self::Nusmv => "nusmv",
            Self::Promela => "promela",
            Self::Ada => "ada",
            Self::Systemverilog => "systemverilog",
            Self::Cryptol => "cryptol",
            Self::Saw => "saw",
            Self::Dedukti => "dedukti",
            Self::Lambdapi => "lambdapi",
            Self::Abella => "abella",
            Self::Beluga => "beluga",
            Self::Easycrypt => "easycrypt",
            Self::Proverif => "proverif",
            Self::Tamarin => "tamarin",
            Self::Prism => "prism",
            Self::Bmethod => "bmethod",
            Self::Vhdl => "vhdl",
            Self::Dimacs => "dimacs",
            Self::Cabal => "cabal",
            Self::Ninja => "ninja",
            Self::Properties => "properties",
            Self::Ini => "ini",
            Self::Batch => "batch",
            Self::Dockerfile => "dockerfile",
            Self::Makefile => "makefile",
            Self::Cmake => "cmake",
            Self::Meson => "meson",
            Self::Gn => "gn",
            Self::Starlark => "starlark",
            Self::Just => "just",
            Self::Gitconfig => "gitconfig",
            Self::Opam => "opam",
            Self::Dune => "dune",
            Self::Dotenv => "dotenv",
            Self::Earthly => "earthly",
            Self::Fish => "fish",
            Self::Nushell => "nushell",
            Self::Protobuf => "protobuf",
            Self::Rego => "rego",
            Self::Hcl => "hcl",
            Self::Nix => "nix",
            Self::Dhall => "dhall",
            Self::Jsonnet => "jsonnet",
            Self::Cue => "cue",
            Self::Bicep => "bicep",
            Self::Groovy => "groovy",
            Self::Powershell => "powershell",
            Self::Puppet => "puppet",
            Self::Xml => "xml",
            Self::Jinja => "jinja",
            Self::Gotemplate => "gotemplate",
            Self::Bazelrc => "bazelrc",
            Self::Xcconfig => "xcconfig",
            Self::Unknown => "unknown",
        }
    }

    /// Accepted spellings besides [`Self::as_str`], already case- and separator-folded.
    pub const fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::Rust => &["rs", "verus", "kani", "creusot"],
            Self::Ocaml => &["ml"],
            Self::C => &["acsl"],
            Self::Java => &["jml"],
            Self::Haskell => &["liquidhaskell"],
            Self::Css
            | Self::Sql
            | Self::Toml
            | Self::Lua
            | Self::Php
            | Self::Zig
            | Self::Dart
            | Self::Swift
            | Self::Scala
            | Self::Vue
            | Self::Svelte
            | Self::Markdown
            | Self::Perl
            | Self::Agda
            | Self::Dafny
            | Self::Boogie
            | Self::Quint
            | Self::Alloy
            | Self::Pvs
            | Self::Metamath
            | Self::Mizar
            | Self::Tptp
            | Self::Cryptol
            | Self::Dedukti
            | Self::Lambdapi
            | Self::Abella
            | Self::Easycrypt
            | Self::Proverif
            | Self::Prism
            | Self::Cabal
            | Self::Ninja
            | Self::Ini
            | Self::Cmake
            | Self::Meson
            | Self::Gn
            | Self::Opam
            | Self::Fish
            | Self::Nix
            | Self::Dhall
            | Self::Jsonnet
            | Self::Cue
            | Self::Bicep
            | Self::Puppet
            | Self::Bazelrc
            | Self::Xcconfig
            | Self::Unknown => &[],
            Self::Lean => &["lean4"],
            Self::Rocq => &["coq"],
            Self::Idris => &["idris2"],
            Self::Isabelle => &["isar"],
            Self::Sml => &["standardml", "hol4"],
            Self::Fstar => &["f*"],
            Self::Whyml => &["why3"],
            Self::Viper => &["silver"],
            Self::Tla => &["tlaplus", "tla+", "pluscal"],
            Self::Smtlib => &["smt2", "smtlib2", "smt", "sygus", "z3"],
            Self::Acl2 => &["lisp", "commonlisp"],
            Self::Twelf => &["lf"],
            Self::Nusmv => &["smv", "nuxmv"],
            Self::Promela => &["spin"],
            Self::Ada => &["spark"],
            Self::Systemverilog => &["verilog"],
            Self::Saw => &["sawscript"],
            Self::Beluga => &["harpoon"],
            Self::Tamarin => &["spthy"],
            Self::Bmethod => &["prob"],
            Self::Vhdl => &["vhdl2008"],
            Self::Dimacs => &["cnf", "qdimacs"],
            Self::Properties => &["javaproperties"],
            Self::Batch => &["bat", "cmd"],
            Self::Dockerfile => &["docker", "containerfile"],
            Self::Makefile => &["make", "gnumake"],
            Self::Starlark => &["bazel", "buck", "tilt"],
            Self::Just => &["justfile"],
            Self::Gitconfig => &["gitmodules"],
            Self::Dune => &["duneproject", "duneworkspace"],
            Self::Dotenv => &["env"],
            Self::Earthly => &["earthfile"],
            Self::Nushell => &["nu"],
            Self::Protobuf => &["proto", "proto3"],
            Self::Rego => &["opa"],
            Self::Hcl => &[
                "terraform",
                "tf",
                "opentofu",
                "terragrunt",
                "tfvars",
                "terraformvars",
            ],
            Self::Groovy => &["jenkinsfile", "jenkins", "gradle"],
            Self::Powershell => &["pwsh", "ps1"],
            Self::Xml => &["maven", "msbuild", "ant"],
            Self::Jinja => &["jinja2"],
            Self::Gotemplate => &["gotmpl", "helm"],
            Self::Cpp => &["c++", "cxx"],
            Self::Go => &["golang"],
            Self::JavaScript => &["js", "jsx", "ecmascript"],
            Self::TypeScript => &["ts", "tsx"],
            Self::Python => &["py"],
            Self::Shell => &["sh", "bash", "zsh"],
            Self::Html => &["htm"],
            Self::Jsonc => &["json5"],
            Self::Kotlin => &["kt", "kts"],
            Self::Yaml => &[
                "yml",
                "githubactionsworkflow",
                "githubactions",
                "gitlabci",
                "azurepipelines",
                "ansible",
                "circleci",
                "buildkite",
                "travisci",
                "bitbucketpipelines",
            ],
            Self::Ruby => &["rb"],
            Self::R => &["rscript"],
            Self::CSharp => &["cs", "c#"],
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Language {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        lookup(
            &Self::ALL,
            &fold_compact(value),
            Self::as_str,
            Self::aliases,
        )
        .ok_or_else(|| format!("unsupported language `{value}`"))
    }
}

/// A vendor or extension variant of a [`Language`]'s lexical rules.
///
/// A dialect never changes the file type: [`Self::MySql`] is still [`Language::Sql`].
/// It changes what counts as a string, an identifier, or a comment while scanning.
/// Naming one a language does not support is an error rather than a silent fallback.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dialect {
    /// The language's own rules, with no vendor extension.
    /// The default.
    #[default]
    Standard,
    /// JavaScript with JSX syntax enabled.
    Jsx,
    /// TypeScript with TSX syntax enabled.
    Tsx,
    /// Objective-C.
    /// The comment rules are C's; the dialect records the flavour of the file.
    #[serde(rename = "objective-c")]
    ObjectiveC,
    /// Objective-C++.
    /// The comment rules are C++'s.
    #[serde(rename = "objective-cpp")]
    ObjectiveCpp,
    /// C with the GNU extensions.
    /// The comment rules are C's.
    #[serde(rename = "gnu-c")]
    GnuC,
    /// C++ with the GNU extensions.
    /// The comment rules are C++'s.
    #[serde(rename = "gnu-cpp")]
    GnuCpp,
    /// CUDA C++.
    /// The comment rules are C++'s.
    Cuda,
    /// POSIX `sh`, which has no `$'...'` ANSI-C quoted strings.
    #[serde(rename = "posix-sh")]
    PosixSh,
    /// Bash 5.3, which adds `$'...'` ANSI-C quoted strings.
    #[serde(rename = "bash53")]
    Bash53,
    /// Zsh, which also has `$'...'` ANSI-C quoted strings.
    Zsh,
    /// PostgreSQL: nested `/* ... */`, `$tag$ ... $tag$` dollar-quoted strings, and backslash escapes inside `E'...'`.
    #[serde(rename = "postgresql")]
    PostgreSql,
    /// MySQL: `#` line comments, `--` only when a boundary follows, strings in double quotes, and backslash escapes.
    #[serde(rename = "mysql")]
    MySql,
    /// SQLite, which uses the standard SQL rules.
    Sqlite,
    /// Transact-SQL: nested `/* ... */` and `[bracketed]` identifiers.
    #[serde(rename = "t-sql")]
    TSql,
    /// Oracle, which adds `q'[...]'` quoted literals.
    Oracle,
    /// SCSS: CSS with `//` line comments and `#{ ... }` interpolation.
    Scss,
    /// The indentation-based Sass syntax.
    /// Silent comments also own their more-deeply-indented body lines.
    Sass,
    /// Bird tracks and LaTeX code blocks in literate Haskell.
    LiterateHaskell,
    /// Idris code in visible and hidden Bird tracks.
    LiterateIdris,
    /// Agda code in TeX environments.
    LiterateAgda,
    /// Agda code in Markdown fences.
    AgdaMarkdown,
    /// Idris code in Markdown or Djot.
    IdrisMarkdown,
    /// Agda code in Typst fences.
    AgdaTypst,
    /// Idris code in Typst blocks.
    IdrisTypst,
    /// Agda code in Org source blocks.
    AgdaOrg,
    /// Idris code in Org source and comment blocks.
    IdrisOrg,
    /// Idris code in TeX environments.
    IdrisTex,
    /// Idris package descriptions in `.ipkg` files.
    IdrisPackage,
    /// Agda code in reStructuredText literal blocks.
    AgdaRst,
    /// Agda code in Forester documents.
    AgdaForester,
    /// Cryptol code in TeX environments.
    CryptolTex,
    /// Cryptol code in reStructuredText directives.
    CryptolRst,
    /// Cryptol code in Markdown blocks.
    CryptolMarkdown,
}

impl Dialect {
    /// Every CLI-visible dialect.
    pub const ALL: [Self; 34] = [
        Self::Standard,
        Self::Jsx,
        Self::Tsx,
        Self::ObjectiveC,
        Self::ObjectiveCpp,
        Self::GnuC,
        Self::GnuCpp,
        Self::Cuda,
        Self::PosixSh,
        Self::Bash53,
        Self::Zsh,
        Self::PostgreSql,
        Self::MySql,
        Self::Sqlite,
        Self::TSql,
        Self::Oracle,
        Self::Scss,
        Self::Sass,
        Self::LiterateHaskell,
        Self::LiterateIdris,
        Self::LiterateAgda,
        Self::AgdaMarkdown,
        Self::IdrisMarkdown,
        Self::AgdaTypst,
        Self::IdrisTypst,
        Self::AgdaOrg,
        Self::IdrisOrg,
        Self::IdrisTex,
        Self::IdrisPackage,
        Self::AgdaRst,
        Self::AgdaForester,
        Self::CryptolTex,
        Self::CryptolRst,
        Self::CryptolMarkdown,
    ];

    /// The canonical name, identical to the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Jsx => "jsx",
            Self::Tsx => "tsx",
            Self::ObjectiveC => "objective-c",
            Self::ObjectiveCpp => "objective-cpp",
            Self::GnuC => "gnu-c",
            Self::GnuCpp => "gnu-cpp",
            Self::Cuda => "cuda",
            Self::PosixSh => "posix-sh",
            Self::Bash53 => "bash53",
            Self::Zsh => "zsh",
            Self::PostgreSql => "postgresql",
            Self::MySql => "mysql",
            Self::Sqlite => "sqlite",
            Self::TSql => "t-sql",
            Self::Oracle => "oracle",
            Self::Scss => "scss",
            Self::Sass => "sass",
            Self::LiterateHaskell => "literate-haskell",
            Self::LiterateIdris => "literate-idris",
            Self::LiterateAgda => "literate-agda",
            Self::AgdaMarkdown => "agda-markdown",
            Self::IdrisMarkdown => "idris-markdown",
            Self::AgdaTypst => "agda-typst",
            Self::IdrisTypst => "idris-typst",
            Self::AgdaOrg => "agda-org",
            Self::IdrisOrg => "idris-org",
            Self::IdrisTex => "idris-tex",
            Self::IdrisPackage => "idris-package",
            Self::AgdaRst => "agda-rst",
            Self::AgdaForester => "agda-forester",
            Self::CryptolTex => "cryptol-tex",
            Self::CryptolRst => "cryptol-rst",
            Self::CryptolMarkdown => "cryptol-markdown",
        }
    }

    /// Accepted spellings besides [`Self::as_str`], already case- and separator-folded.
    pub const fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::Standard
            | Self::Jsx
            | Self::Tsx
            | Self::Cuda
            | Self::Zsh
            | Self::MySql
            | Self::Sqlite
            | Self::Oracle
            | Self::Scss
            | Self::Sass
            | Self::LiterateHaskell
            | Self::LiterateIdris
            | Self::LiterateAgda
            | Self::AgdaMarkdown
            | Self::IdrisMarkdown
            | Self::AgdaTypst
            | Self::IdrisTypst
            | Self::AgdaOrg
            | Self::IdrisOrg
            | Self::IdrisTex
            | Self::IdrisPackage
            | Self::AgdaRst
            | Self::AgdaForester
            | Self::CryptolTex
            | Self::CryptolRst
            | Self::CryptolMarkdown => &[],
            Self::ObjectiveC => &["objc"],
            Self::ObjectiveCpp => &["objective-c++", "objcpp"],
            Self::GnuC => &["gnuc"],
            Self::GnuCpp => &["gnu-c++", "gnucpp"],
            Self::PosixSh => &["posix", "sh"],
            Self::Bash53 => &["bash-5.3", "bash"],
            Self::PostgreSql => &["postgres", "pgsql"],
            Self::TSql => &["tsql"],
        }
    }
}

impl fmt::Display for Dialect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Dialect {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        lookup(&Self::ALL, &fold_kebab(value), Self::as_str, Self::aliases)
            .ok_or_else(|| format!("unknown dialect `{value}`"))
    }
}

/// What a comment is, which is what a [`Policy`] decides against.
///
/// The kind is lexical to begin with and then refined by the comment's own bytes and position: a `//` token is [`Self::Line`] until it turns out to carry an SPDX identifier ([`Self::License`]) or a build tag ([`Self::Directive`]).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CommentKind {
    /// An ordinary one-line comment: `// ...`, `# ...`, `-- ...`.
    #[default]
    Line,
    /// An ordinary delimited comment: `/* ... */`, `(* ... *)`.
    Block,
    /// A one-line documentation comment, such as Rust's `///` and `//!`.
    DocLine,
    /// A delimited documentation comment, such as `/** ... */`.
    DocBlock,
    /// A comment addressed to a tool or to the compiler: a build tag, a linter suppression, a type-checker pragma.
    /// `spec/directives.toml` is the catalogue.
    Directive,
    /// A license or copyright notice, such as an SPDX identifier. Only
    /// [`Policy::Conservative`] keeps one.
    License,
    /// An HTML `<!-- ... -->` comment, which the DOM exposes to scripts.
    HtmlComment,
    /// A `#!` interpreter line at the very start of the file.
    Shebang,
    /// A Python source-encoding declaration in the first two lines.
    Encoding,
    /// A SQL optimizer hint, `/*+ ... */`, which the planner reads.
    OptimizerHint,
    /// A SQL version-gated comment, `/*! ... */`, whose body the server executes.
    VersionComment,
    /// A directive the language or its build reads as part of the program:
    /// `//go:build`, `# frozen_string_literal:`, `// swift-tools-version:`.
    /// Removing one changes what compiles or what the code does, rather than what a tool reports about it, so a `remove` policy does not reach it and only [`ScanOptions::force_protected`] gives it up.
    LoadBearing,
}

/// How strongly a [`CommentKind`] is held back from every policy.
///
/// This is a property of the kind rather than a decision any run makes: a shebang is required by the file's own syntax whatever anyone configures,
/// and a `//go:build` is read by the compiler whatever anyone configures.
/// The only way past either is [`ScanOptions::force_protected`], which is a sentence someone types.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Protection {
    /// No protection.
    /// The policy has the last word.
    None,
    /// A line the source needs in order to be read at all.
    Preamble,
    /// Read by the language, its build, or the server that executes it.
    LoadBearing,
}

impl Protection {
    /// The reason a report gives for a comment held back at this tier.
    ///
    /// Two of the strings the differential protocol freezes, which is why they live beside the tier rather than beside the code that prints them.
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Preamble => Some("required source preamble"),
            Self::LoadBearing => Some("required by the language or its build"),
        }
    }
}

impl CommentKind {
    /// Every CLI-visible comment kind.
    pub const ALL: [Self; 12] = [
        Self::Line,
        Self::Block,
        Self::DocLine,
        Self::DocBlock,
        Self::Directive,
        Self::License,
        Self::HtmlComment,
        Self::Shebang,
        Self::Encoding,
        Self::OptimizerHint,
        Self::VersionComment,
        Self::LoadBearing,
    ];

    /// Which protection this kind carries, before any policy is consulted.
    ///
    /// Exhaustive on purpose: a new kind does not compile until somebody has decided whether removing one changes what the toolchain produces.
    /// That question is the whole of the distinction, and leaving it to be answered later has meant, twice, that it was answered by accident.
    pub const fn protection(self) -> Protection {
        match self {
            Self::Shebang | Self::Encoding => Protection::Preamble,
            Self::LoadBearing | Self::OptimizerHint | Self::VersionComment => {
                Protection::LoadBearing
            }
            Self::Line
            | Self::Block
            | Self::DocLine
            | Self::DocBlock
            | Self::Directive
            | Self::License
            | Self::HtmlComment => Protection::None,
        }
    }

    /// The canonical name, identical to the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Block => "block",
            Self::DocLine => "doc-line",
            Self::DocBlock => "doc-block",
            Self::Directive => "directive",
            Self::License => "license",
            Self::HtmlComment => "html-comment",
            Self::Shebang => "shebang",
            Self::Encoding => "encoding",
            Self::OptimizerHint => "optimizer-hint",
            Self::VersionComment => "version-comment",
            Self::LoadBearing => "load-bearing",
        }
    }

    /// Accepted spellings besides [`Self::as_str`], already case- and separator-folded.
    pub const fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::Line
            | Self::Block
            | Self::DocBlock
            | Self::Shebang
            | Self::Encoding
            | Self::OptimizerHint
            | Self::VersionComment
            | Self::LoadBearing => &[],
            Self::DocLine => &["doc"],
            Self::Directive => &["pragma"],
            Self::License => &["legal"],
            Self::HtmlComment => &["html"],
        }
    }
}

impl fmt::Display for CommentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for CommentKind {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        lookup(&Self::ALL, &fold_kebab(value), Self::as_str, Self::aliases)
            .ok_or_else(|| format!("unknown comment kind `{value}`"))
    }
}

/// What the run decided about one comment.
///
/// Two of these are the policy's answer and the third is the style axis's.
/// A comment is never both removed and rewritten: the style rules are asked only about comments something else decided to keep, so "write it differently" is an answer to a question that only arises once the comment is staying.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum Disposition {
    /// The comment is removed.
    Remove,
    /// The comment stays, and `reason` says in a few words why.
    Keep {
        /// Which rule protected the comment, phrased for a human.
        reason: String,
    },
    /// The comment stays and its bytes are rewritten.
    ///
    /// The replacement travels with the verdict rather than being recomputed by whoever plans the edit.
    /// It was a parameter, and a parameter is a second chance to answer a question that already had an answer: a caller that planned with different rules from the ones that decided would have written bytes the report did not describe, and nothing would have said so.
    Rewrite {
        /// The style rule that found something to change.
        /// The first one that did, where several applied.
        rule: StyleRule,
        /// The bytes that replace the comment's span, delimiters included.
        #[serde(with = "bytes_serde")]
        replacement: Vec<u8>,
    },
}

impl Disposition {
    /// The verdict alone.
    /// See [`Action::changes_bytes`] for the question a caller planning an edit is actually asking.
    pub const fn action(&self) -> Action {
        match self {
            Self::Remove => Action::Remove,
            Self::Keep { .. } => Action::Keep,
            Self::Rewrite { .. } => Action::Rewrite,
        }
    }

    /// The bytes this verdict puts in the comment's place, when it puts any there.
    ///
    /// `None` for a keep and for a removal alike, and the two are not the same answer: a removal's replacement is the layout's to decide and is not carried here.
    /// This is only ever the rewrite's own bytes.
    pub fn replacement(&self) -> Option<&[u8]> {
        match self {
            Self::Rewrite { replacement, .. } => Some(replacement),
            Self::Keep { .. } | Self::Remove => None,
        }
    }
}

impl fmt::Display for Disposition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Remove => f.write_str("remove"),
            Self::Keep { reason } => write!(f, "keep ({reason})"),
            Self::Rewrite { rule, .. } => write!(f, "rewrite ({})", rule.detail()),
        }
    }
}

pub(crate) const STRUCTURAL_TRAIL: &str = "structural in a YAML block scalar trail";

/// A rule about a comment's *shape* rather than its kind, and the verdict it reached.
///
/// These are decided over the whole file — how many lines a run of adjacent comments covers, whether code sits before one on its line — so unlike every other rule they cannot be re-derived from a comment's own bytes.
/// Recording the rule here is what lets an explanation state the one that actually applied instead of falling back to the policy and contradicting the verdict on the line above it.
///
/// [`ScanOptions::allow`] is the only thing that produces one.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "kebab-case")]
pub enum ShapeRule {
    /// [`AllowRules::tags`]: kept for the tag its text opens with.
    Tagged {
        /// The configured tag it matched, in the configured spelling.
        tag: String,
    },
    /// [`AllowRules::expiry`]: the tag allowed it, and its time is up.
    ///
    /// Produced by a caller that can read a repository, never by the scan —
    /// see [`AllowRules::expiry`] for why the two are separate.
    Expired {
        /// The configured tag it matched.
        tag: String,
        /// How old the line carrying it is, in days.
        age: Age,
        /// How old the configuration lets it get.
        limit: Age,
    },
    /// [`AllowRules::trailing`] is `false`: removed for sitting after code.
    Trailing,
    /// The run exceeds [`AllowRules::max_lines`] or [`AllowRules::max_doc_lines`].
    TooLong {
        /// How many lines the run covers.
        lines: usize,
        /// The configured line limit for the run.
        limit: usize,
    },
}

impl ShapeRule {
    /// The verdict this rule reaches, which is fixed per rule.
    ///
    /// A [`Comment`] carrying a rule always carries the matching [`Disposition`]: both are written from this one value, so the two cannot drift apart.
    pub const fn action(&self) -> Action {
        match self {
            Self::Tagged { .. } => Action::Keep,
            Self::Trailing | Self::TooLong { .. } | Self::Expired { .. } => Action::Remove,
        }
    }

    /// The disposition a comment this rule decided carries.
    pub fn disposition(&self) -> Disposition {
        match self {
            Self::Tagged { tag } => Disposition::Keep {
                reason: format!("tagged `{tag}`"),
            },
            Self::Trailing | Self::TooLong { .. } | Self::Expired { .. } => Disposition::Remove,
        }
    }

    /// The explanation this rule writes for the comment it decided.
    pub fn explanation(&self) -> DispositionExplanation {
        match self {
            Self::Tagged { tag } => DispositionExplanation::KeptByTag { tag: tag.clone() },
            Self::Trailing => DispositionExplanation::RemovedAsTrailing,
            Self::TooLong { lines, limit } => DispositionExplanation::RemovedByLength {
                lines: *lines,
                limit: *limit,
            },
            Self::Expired { tag, age, limit } => DispositionExplanation::RemovedAsExpired {
                tag: tag.clone(),
                age: *age,
                limit: *limit,
            },
        }
    }
}

/// A [`DispositionExplanation`] with the reasoning taken away: the verdict on its own.
///
/// Three-valued rather than two, because a run reaches three different outcomes about a comment and only two of them leave its bytes alone.
/// The third is the whole of the style axis: a comment the policy keeps, written differently from how it was found.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Action {
    /// The comment stays, byte for byte.
    Keep,
    /// The comment stays, and its bytes are rewritten.
    Rewrite,
    /// The comment goes.
    Remove,
}

impl Action {
    /// The canonical name, matching the `action` tag [`Disposition`] serialises.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Rewrite => "rewrite",
            Self::Remove => "remove",
        }
    }

    /// Whether this verdict takes the comment away.
    ///
    /// One of exactly two questions about a verdict, and the pair is the whole vocabulary on purpose.
    /// It was spelled `is_remove` and it lived on [`Disposition`] as well, which is two names for one question on two types — and the one on `Disposition` was the one every caller reached for, including the callers that meant [`Self::changes_bytes`].
    /// There is now one place to ask, and asking requires having said which question.
    pub const fn removes(self) -> bool {
        matches!(self, Self::Remove)
    }

    /// Whether a comment this verdict decided has different bytes afterwards.
    ///
    /// Not `!= Keep`, and not `is_remove()` either, and the difference is the one this repository keeps finding: a comparison that names one variant while meaning a category answers wrongly the day the category gains a member.
    /// Every caller planning an edit is asking this question — it had been spelled `is_remove()` because removal was the only way a byte moved, and that stopped being true here.
    pub const fn changes_bytes(self) -> bool {
        matches!(self, Self::Remove | Self::Rewrite)
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which rule decided one comment's fate.
///
/// A [`Disposition`] says what happens and gives a short reason a machine cannot take apart; an explanation names the branch, so a caller can quote the pattern, kind or directive that actually applied.
/// The variants are listed in the order the rules are tested, and the first rule that applies is the variant returned — `keep` overrides always win, and the policy default is the last word.
///
/// Regex indices are zero-based positions in [`ScanOptions::keep_regex`] and [`ScanOptions::remove_regex`], and `pattern` is that entry verbatim.
///
/// One rule is not about the comment's bytes at all and so is not a branch of that table: [`Self::KeptStructural`] is decided by where the comment sits in the file, is tested after every other rule, and is the answer only [`explain_comment`](crate::explain_comment) can give.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DispositionExplanation {
    /// The kind is listed in [`ScanOptions::keep_kinds`].
    KeptByKind(CommentKind),
    /// A [`ScanOptions::keep_regex`] entry matched this comment or another member of its contiguous same-kind run.
    KeptByRegex {
        /// Position of the entry in [`ScanOptions::keep_regex`].
        index: usize,
        /// That entry, verbatim.
        pattern: String,
    },
    /// A shebang or encoding declaration the source needs to keep working;
    /// only [`ScanOptions::force_protected`] gives it up.
    ProtectedPreamble,
    /// An HTML comment, which the DOM exposes to scripts.
    KeptHtml,
    /// A directive the language or its build reads as part of the program.
    /// Removing it would change what compiles or what the code does, so no `remove` policy reaches it and only [`ScanOptions::force_protected`] gives it up.
    KeptLoadBearing {
        /// The directive's name, when the catalogue could name it.
        name: Option<&'static str>,
    },
    /// A directive addressed to a tool or to the compiler.
    KeptDirective {
        /// The kind that was classified as a directive.
        kind: CommentKind,
        /// The directive's name, when the catalogue could name it.
        name: Option<&'static str>,
    },
    /// A documentation comment under [`Policy::Conservative`].
    ///
    /// It is the API documentation rather than a remark about the code, so removing it takes something published: a page on docs.rs, an entry on pkg.go.dev, a javadoc section.
    KeptDocumentation {
        /// Which of the two documentation kinds it is.
        kind: CommentKind,
    },
    /// A license or copyright notice under [`Policy::Conservative`].
    KeptLicense {
        /// The marker that identified it, such as `spdx-license-identifier`.
        marker: Option<&'static str>,
    },
    /// The kind is listed in [`ScanOptions::remove_kinds`].
    RemovedByKind(CommentKind),
    /// A [`ScanOptions::remove_regex`] entry matched the whole comment token.
    RemovedByRegex {
        /// Position of the entry in [`ScanOptions::remove_regex`].
        index: usize,
        /// That entry, verbatim.
        pattern: String,
    },
    /// The policy removes every comment it is offered.
    RemovedByPolicy {
        /// The policy that removed it.
        policy: Policy,
        /// The kind it was removed as.
        kind: CommentKind,
    },
    /// Nothing named the comment, so the policy default kept it.
    ///
    /// [`Policy::None`] is the only policy that answers this way, and it answers it for every kind that reaches this far.
    /// It is the counterpart of [`Self::RemovedByDefault`] and carries the same two fields for the same reason: a reader is being told which setting decided, and the mode alone does not say what it decided *about*.
    KeptByPolicy {
        /// The policy that kept it.
        policy: Policy,
        /// The kind it was kept as.
        kind: CommentKind,
    },
    /// Nothing protected the comment, so the policy default removed it.
    ///
    /// A policy removes several kinds and removes them for different reasons,
    /// so the kind is part of the answer: it is what tells a reader which setting they would have to change to keep this one.
    /// Without it a license notice and an ordinary line comment give the same explanation.
    RemovedByDefault {
        /// The policy whose default applied.
        policy: Policy,
        /// The kind it was removed as.
        kind: CommentKind,
    },
    /// [`AllowRules::tags`] matched the tag the comment's text opens with.
    KeptByTag {
        /// The configured tag it matched.
        tag: String,
    },
    /// [`AllowRules::trailing`] is `false` and code sits before this comment on its line.
    RemovedAsTrailing,
    /// The tag allowed the comment, and [`AllowRules::expiry`] gave it a deadline the line has now passed.
    RemovedAsExpired {
        /// The configured tag it matched.
        tag: String,
        /// How old the line carrying it is.
        age: Age,
        /// How old the configuration lets it get.
        limit: Age,
    },
    /// The comment run exceeds [`AllowRules::max_lines`] or [`AllowRules::max_doc_lines`].
    RemovedByLength {
        /// How many lines the run covers.
        lines: usize,
        /// How many the configuration permits.
        limit: usize,
    },
    /// A comment every rule above would have removed, kept because a block scalar's body ends at it and a comment the run keeps sits below it,
    /// deep enough that the body would take that comment back.
    ///
    /// No option overrules this one: `--policy all` removes the comment below it and the question with it, but a comment an override still keeps leaves the value depending on this line.
    KeptStructural {
        /// The language whose layout rule decided it, which is [`Language::Yaml`] wherever this is returned today.
        language: Language,
    },
    /// A comment something else kept, which a style rule then rewrote.
    ///
    /// Tested after every rule above, and never in competition with one: those decide whether the comment stays, and this one is asked only about a comment that is staying.
    /// It is the only verdict here that reports [`Action::Rewrite`].
    RewrittenByStyle {
        /// The style rule that found something to change.
        rule: StyleRule,
    },
}

impl DispositionExplanation {
    /// The verdict alone.
    /// Equal to the [`Disposition`] the scanner records for the same comment under the same options.
    pub const fn action(&self) -> Action {
        match self {
            Self::KeptByKind(_)
            | Self::KeptByRegex { .. }
            | Self::ProtectedPreamble
            | Self::KeptLoadBearing { .. }
            | Self::KeptHtml
            | Self::KeptDirective { .. }
            | Self::KeptDocumentation { .. }
            | Self::KeptLicense { .. }
            | Self::KeptByTag { .. }
            | Self::KeptByPolicy { .. }
            | Self::KeptStructural { .. } => Action::Keep,
            Self::RewrittenByStyle { .. } => Action::Rewrite,
            Self::RemovedByKind(_)
            | Self::RemovedByRegex { .. }
            | Self::RemovedByPolicy { .. }
            | Self::RemovedAsTrailing
            | Self::RemovedAsExpired { .. }
            | Self::RemovedByLength { .. }
            | Self::RemovedByDefault { .. } => Action::Remove,
        }
    }
}

const fn kind_noun(kind: CommentKind) -> &'static str {
    match kind {
        CommentKind::Line | CommentKind::Block => "ordinary comments",
        CommentKind::DocLine | CommentKind::DocBlock => "doc comments",
        CommentKind::License => "license comments",
        CommentKind::HtmlComment => "HTML comments",
        CommentKind::Directive => "tool and language directives",
        CommentKind::OptimizerHint => "optimizer hints",
        CommentKind::VersionComment => "version-gated comments",
        CommentKind::Shebang => "shebang lines",
        CommentKind::Encoding => "encoding declarations",
        CommentKind::LoadBearing => "comments the language or its build reads",
    }
}

impl fmt::Display for DispositionExplanation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeptByKind(kind) => {
                write!(f, "kept: comment kind `{kind}` is listed in keep_kinds")
            }
            Self::KeptByRegex { index, pattern } => {
                write!(f, "kept: matched keep_regex #{index} `{pattern}`")
            }
            Self::ProtectedPreamble => {
                f.write_str("kept: required source preamble, removable only with force_protected")
            }
            Self::KeptLoadBearing { name } => match name {
                Some(name) => write!(
                    f,
                    "kept: `{name}` is read by the language or its build, so removing it would change the code rather than a report about it"
                ),
                None => f.write_str(
                    "kept: the language or its build reads this comment, so removing it would change the code rather than a report about it",
                ),
            },
            Self::KeptHtml => f.write_str("kept: HTML comments are DOM-observable"),
            Self::KeptDirective { kind, name } => match name {
                Some(name) => write!(f, "kept: tool or language directive `{name}`"),
                None => write!(f, "kept: `{kind}` is a tool or language directive"),
            },
            Self::KeptDocumentation { kind } => write!(
                f,
                "kept: policy {} protects documentation comments, and this is a `{kind}`",
                Policy::Conservative
            ),
            Self::KeptLicense { marker } => {
                let policy = Policy::Conservative;
                match marker {
                    Some(marker) => write!(
                        f,
                        "kept: policy {policy} protects license comments, and this one says `{marker}`"
                    ),
                    None => write!(f, "kept: policy {policy} protects license comments"),
                }
            }
            Self::RemovedByKind(kind) => {
                write!(
                    f,
                    "removed: comment kind `{kind}` is listed in remove_kinds"
                )
            }
            Self::RemovedByRegex { index, pattern } => {
                write!(f, "removed: matched remove_regex #{index} `{pattern}`")
            }
            Self::RemovedByPolicy { policy, kind } => {
                write!(
                    f,
                    "removed: policy `{policy}` removes every comment, this one a `{kind}`"
                )
            }
            Self::RemovedByDefault { policy, kind } => {
                write!(f, "removed: policy `{policy}` removes {}", kind_noun(*kind))
            }
            Self::KeptByPolicy { policy, kind } => {
                write!(f, "kept: policy `{policy}` keeps {}", kind_noun(*kind))
            }
            Self::RewrittenByStyle { rule } => write!(f, "rewritten: {}", rule.detail()),
            Self::KeptByTag { tag } => {
                write!(f, "kept: its text opens with the allowed tag `{tag}`")
            }
            Self::RemovedAsTrailing => {
                f.write_str("removed: code comes before it on its line, and trailing comments are not allowed")
            }
            Self::RemovedAsExpired { tag, age, limit } => write!(
                f,
                "removed: `{tag}` is a promise with {limit} to keep it, and this line is {age} old"
            ),
            Self::RemovedByLength { lines, limit } => write!(
                f,
                "removed: it belongs to a run of {lines} adjacent comment lines, and at most {limit} is allowed"
            ),
            Self::KeptStructural { language } => write!(
                f,
                "kept: it separates a `{language}` block scalar from the kept comment below it"
            ),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct RegexKeep {
    index: usize,
    pattern: String,
}

/// One comment the scanner found, and what the policy decided about it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    /// Where the comment's bytes are, delimiters included.
    pub span: ByteSpan,
    /// What the comment turned out to be.
    pub kind: CommentKind,
    disposition: Disposition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shape: Option<ShapeRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kept_by_regex: Option<RegexKeep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) literate_gaps: Option<Box<[ByteSpan]>>,
    #[serde(flatten, with = "layout_fields")]
    pub(crate) embedded_layout: Option<Language>,
}

mod layout_fields {
    use super::Language;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Fields {
        #[serde(skip_serializing_if = "Option::is_none")]
        embedded_layout: Option<Language>,
        #[serde(skip_serializing_if = "Option::is_none")]
        embedded_haskell: Option<bool>,
    }

    pub(super) fn serialize<S: Serializer>(
        layout: &Option<Language>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        Fields {
            embedded_layout: *layout,
            embedded_haskell: (*layout == Some(Language::Haskell)).then_some(true),
        }
        .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Language>, D::Error> {
        let fields = Fields::deserialize(deserializer)?;
        match (fields.embedded_layout, fields.embedded_haskell) {
            (None, Some(true)) => Ok(Some(Language::Haskell)),
            (Some(language), Some(flag)) if flag != (language == Language::Haskell) => Err(
                serde::de::Error::custom("embedded_layout contradicts embedded_haskell"),
            ),
            (layout, _) => Ok(layout),
        }
    }
}

impl Comment {
    pub(crate) const fn new(span: ByteSpan, kind: CommentKind, disposition: Disposition) -> Self {
        Self {
            span,
            kind,
            disposition,
            shape: None,
            kept_by_regex: None,
            literate_gaps: None,
            embedded_layout: None,
        }
    }

    /// What the run decided.
    pub const fn disposition(&self) -> &Disposition {
        &self.disposition
    }

    /// The verdict alone, which is the question every caller planning an edit is asking.
    pub const fn action(&self) -> Action {
        self.disposition.action()
    }

    /// The shape rule that settled whether the comment stays, when one did.
    pub const fn shape(&self) -> Option<&ShapeRule> {
        self.shape.as_ref()
    }

    /// The keep pattern that matched another comment in this comment's contiguous run.
    pub fn kept_by_regex(&self) -> Option<(usize, &str)> {
        self.kept_by_regex
            .as_ref()
            .map(|matched| (matched.index, matched.pattern.as_str()))
    }

    pub(crate) fn keep_by_regex(&mut self, index: usize, pattern: &str) {
        self.disposition = Disposition::Keep {
            reason: "kept by keep_regex".into(),
        };
        self.kept_by_regex = Some(RegexKeep {
            index,
            pattern: pattern.into(),
        });
    }

    /// The style rule that asked for the rewrite, when the comment is being rewritten.
    ///
    /// Read out of the verdict rather than stored beside it.
    /// It was a field,
    /// and a field is a second place for the same fact: a comment could be recorded as rewritten by one rule while carrying a verdict written by another, and both halves would serialise happily.
    pub const fn style(&self) -> Option<StyleRule> {
        match &self.disposition {
            Disposition::Rewrite { rule, .. } => Some(*rule),
            Disposition::Keep { .. } | Disposition::Remove => None,
        }
    }

    /// Settle this comment with a rule about its shape, verdict and all.
    ///
    /// The only way a shape rule reaches a comment, and the reason it is the only way: a caller that wrote the verdict by hand could write one the rule it recorded disagrees with, and then `--explain` would say "removed" under a line reading "kept".
    /// Both come from the one value here, so a rule added later cannot reintroduce that.
    pub fn decide_by_shape(&mut self, rule: ShapeRule) {
        self.disposition = rule.disposition();
        self.shape = Some(rule);
    }

    /// Keep a comment because of where it sits in a YAML block scalar trail.
    ///
    /// The one keep with no rule value behind it, and the one this type has to name itself.
    /// It is recognised by its reason string — see [`Self::is_structural_keep`] — and a reason recognised by its spelling is a reason that must be spelled in exactly one place.
    /// It was spelled in three.
    pub fn keep_as_structural(&mut self) {
        self.disposition = Disposition::Keep {
            reason: STRUCTURAL_TRAIL.to_owned(),
        };
    }

    /// Whether this is the keep [`Self::keep_as_structural`] records.
    pub fn is_structural_keep(&self) -> bool {
        matches!(&self.disposition, Disposition::Keep { reason } if reason == STRUCTURAL_TRAIL)
    }

    pub(crate) fn restyle(
        &mut self,
        source: &[u8],
        rules: &StyleRules,
        markers: crate::Markers<'_>,
    ) {
        match &self.disposition {
            Disposition::Keep { .. } => {
                let Some(raw) = source.get(self.span.start..self.span.end) else {
                    return;
                };
                if let Some((rule, replacement)) = crate::style::restyle(raw, rules, markers) {
                    self.disposition = Disposition::Rewrite { rule, replacement };
                }
            }
            Disposition::Rewrite { .. } | Disposition::Remove => {}
        }
    }
}

/// How serious a [`Diagnostic`] is.
///
/// Only [`Self::Error`] changes what a transformation writes: it makes [`ScanReport::valid`] false, and nothing is edited unless [`ScanOptions::force_invalid`] is set.
///
/// The variants are declared from most to least severe and the ordering is derived from that, so `severity <= Severity::Error` reads as "at least as severe as an error" rather than "exactly an error".
/// [`Self::ALL`] states the same order, and `the_severities_are_declared_most_severe_first` holds the two to each other.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Severity {
    /// The source could not be lexed: an unterminated comment or string.
    Error,
    /// Something the caller should look at, which still lexed.
    Warning,
    /// Ordinary information, and the default.
    #[default]
    Info,
    /// The mildest note.
    Hint,
}

impl Severity {
    /// Every severity, ordered from most to least severe.
    pub const ALL: [Self; 4] = [Self::Error, Self::Warning, Self::Info, Self::Hint];

    /// Whether a diagnostic of this severity means the scan did not succeed.
    ///
    /// Not `== Error`, and the difference is the one this repository keeps finding: a comparison that names one variant while meaning a category answers wrongly the day the category gains a member.
    /// A severity added above `Error` would make a source fail to lex and leave every `== Error` saying it had not.
    #[must_use]
    pub fn is_failure(self) -> bool {
        self <= Self::Error
    }

    /// The canonical name, identical to the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
            Self::Hint => "hint",
        }
    }

    /// Accepted spellings besides [`Self::as_str`], already case-folded.
    pub const fn aliases(self) -> &'static [&'static str] {
        &[]
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Severity {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        lookup(&Self::ALL, &fold_lower(value), Self::as_str, Self::aliases)
            .ok_or_else(|| format!("unknown severity `{value}`"))
    }
}

/// Something the scanner has to say about the source it was given.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// A stable machine identifier, such as `unterminated-string`.
    pub code: String,
    /// The human sentence.
    pub message: String,
    /// How serious it is.
    pub severity: Severity,
    /// The bytes it is about.
    pub span: ByteSpan,
}

/// How far the damage from a diagnostic reaches.
///
/// A scanner that reports an error has already decided how to carry on, and the two ways it can do that are not the same for anyone acting on what it found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Damage {
    /// Confined to the bytes the diagnostic names.
    /// A C# string that never closes ends at the newline, and line two is lexed by a scanner that knows exactly where it is.
    Span,
    /// Everything from where the diagnostic starts.
    /// The scan stopped there, or carried on from a position it guessed, and what it reports past that point is a reading it cannot defend.
    Rest,
}

/// Every error a scan can report, and how far each one reaches.
///
/// Two lists in one, so that the check worth making is that no code is in neither: `error_codes_are_all_classified` reads the scanners' own source and fails on a code this does not name, which is the only way a rule about errors survives the next error being added.
/// A code that reaches [`Diagnostic::damage`] without appearing here is treated as [`Damage::Rest`] -- the direction that declines to edit rather than the one that edits on a guess.
///
/// Most errors are [`Damage::Span`], because most of them are a token that did not end: the scanner consumed as far as it was willing to, said so, and resumed after it.
/// An unterminated block comment names bytes running to the end of the file and so covers all of them; an unterminated single-line string names bytes running to the newline and covers only those.
/// Both fall out of the same rule, which is why neither needs an entry of its own.
///
/// The three exceptions are the scans that cannot say where they stopped being right.
/// `lexical-ambiguity` is a `/` the scanner could not tell from a division and read as a regex; if that was the wrong reading, every token after it is wrong too.
/// `nesting-limit` abandons the rest of the source and names no bytes at all.
/// `unknown-language` scans nothing.
pub const ERROR_CODES: [(&str, Damage); 19] = [
    ("invalid-unicode-escape", Damage::Span),
    ("lexical-ambiguity", Damage::Rest),
    ("nesting-limit", Damage::Rest),
    ("unknown-language", Damage::Rest),
    ("unterminated-comment", Damage::Span),
    ("unterminated-embedded-language", Damage::Span),
    ("unterminated-fstring-expression", Damage::Span),
    ("unterminated-heredoc", Damage::Span),
    ("unterminated-html-tag", Damage::Span),
    ("unterminated-identifier", Damage::Span),
    ("unterminated-interpolation", Damage::Span),
    ("unterminated-jsx-element", Damage::Span),
    ("unterminated-jsx-tag", Damage::Span),
    ("unterminated-operator", Damage::Span),
    ("unterminated-profile-comment", Damage::Span),
    ("unterminated-profile-string", Damage::Span),
    ("unterminated-regex", Damage::Span),
    ("unterminated-string", Damage::Span),
    ("unterminated-template-expression", Damage::Span),
];

impl Diagnostic {
    const SUMMARY_CODE: &str = "rust-summary";

    /// Whether sentence wrapping needs a decision about a Rust summary.
    #[must_use]
    pub fn is_rust_summary(&self) -> bool {
        self.severity == Severity::Warning && self.code == Self::SUMMARY_CODE
    }

    pub(crate) fn rust_summary(span: ByteSpan) -> Self {
        Self {
            code: Self::SUMMARY_CODE.into(),
            severity: Severity::Warning,
            message: "Choose where the Rust summary ends before wrapping the first paragraph."
                .into(),
            span,
        }
    }

    /// How far this reaches, for a caller deciding what it may still act on.
    ///
    /// Anything milder than an error damages nothing by construction: a warning is something the caller should look at in a source that lexed.
    #[must_use]
    pub fn damage(&self) -> Option<Damage> {
        if !self.severity.is_failure() {
            return None;
        }
        Some(
            ERROR_CODES
                .iter()
                .find(|(code, _)| *code == self.code)
                .map_or(Damage::Rest, |&(_, damage)| damage),
        )
    }
}

/// Everything a scan found.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct ScanReport {
    /// The language it was scanned as.
    pub language: Language,
    /// Every comment, in source order, non-overlapping.
    pub comments: Vec<Comment>,
    /// The runs of adjacent comments a style rule rewrote, in source order.
    ///
    /// Empty unless a rule reached one, which is every scan that asked for no rule about how a paragraph is broken.
    ///
    /// A run is here and not on the comments because the bytes it replaces are not any one comment's.
    /// Joining two comment lines moves the newline and the indentation between them, and those belong to neither.
    /// The unit was already the run everywhere it mattered — a length limit counts one, a reader reads one — and this is the first rule that has to *write* one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<ProseRun>,
    /// Everything the scanner had to say about the source.
    pub diagnostics: Vec<Diagnostic>,
    /// False when any diagnostic is a [`Severity::Error`].
    pub valid: bool,
}

/// Where a stretch of prose was found.
///
/// A source file keeps its prose in comments and a Markdown document *is* prose, and the rule about where a paragraph breaks is the same rule for both.
/// What differs is what a rewrite is allowed to move: in a source file it is the bytes the comments occupied, and in a document it is the bytes of the paragraph — never a fence, a table, a heading or anything else the document's own structure is made of.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProseOrigin {
    /// A run of comments on consecutive lines.
    #[default]
    Comments,
    /// A paragraph of a document whose content is prose.
    Document,
}

impl ProseOrigin {
    /// The canonical name, identical to the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Comments => "comments",
            Self::Document => "document",
        }
    }
}

impl fmt::Display for ProseOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A stretch of prose a style rule rewrote, and the bytes it makes of it.
///
/// Only a run something rewrote is recorded.
/// A run with nothing to say about it is the ordinary case, and a report that listed every one of them would be a report of where the prose is, which is what the comments already are.
///
/// Was `CommentRun`, which named where every run came from at the time.
/// A paragraph of a Markdown document is prose by the same rule and is not a comment.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ProseRun {
    /// From the first comment's first byte to the last comment's last byte.
    ///
    /// The whitespace between them is inside this and is the point: it is what a rewrite has to be allowed to move.
    /// Nothing before the first byte is, so the indentation the run sits at is read rather than written, and the code around it cannot be reached.
    pub span: ByteSpan,
    /// Where the prose was found.
    pub origin: ProseOrigin,
    /// The style rule that asked for it.
    pub rule: StyleRule,
    /// The bytes that replace [`Self::span`].
    #[serde(with = "bytes_serde")]
    pub replacement: Vec<u8>,
}

impl ScanReport {
    /// Whether this run has anything to do to the source.
    ///
    /// The question every caller deciding whether a file changed is asking,
    /// in one place rather than at each of them.
    /// It was a fold over the comments, which was the whole answer until a rule arrived whose verdict is not any comment's.
    pub fn changes_bytes(&self) -> bool {
        self.comments
            .iter()
            .any(|comment| comment.action().changes_bytes())
            || !self.runs.is_empty()
    }

    /// Whether this scan established what it reported about `span`.
    ///
    /// [`valid`](Self::valid) says whether the lex failed.
    /// It cannot say where,
    /// and anyone acting on a verdict needs that: a comment the scanner delimited away from the failure is worth exactly what a comment in a clean file is worth, while one inside it rests on a guess about where the token ends.
    /// An unterminated block opener is reported as a comment running to the end of the file, and the code under it is not a comment.
    ///
    /// Removing the first is removing a comment.
    /// Removing the second is removing bytes nobody established were one.
    #[must_use]
    pub fn established(&self, span: ByteSpan) -> bool {
        self.diagnostics
            .iter()
            .all(|diagnostic| match diagnostic.damage() {
                None => true,
                Some(Damage::Span) => {
                    span.end <= diagnostic.span.start || span.start >= diagnostic.span.end
                }
                Some(Damage::Rest) => span.end <= diagnostic.span.start,
            })
    }

    /// Whether every comment in this report is one the scan established.
    ///
    /// The cheap answer for a caller that only wants to know whether the distinction applies at all, so that a clean report costs nothing to ask about and carries nothing extra when it is written out.
    #[must_use]
    pub fn established_everything(&self) -> bool {
        self.diagnostics
            .iter()
            .all(|diagnostic| diagnostic.damage().is_none())
    }
}

/// Validation failure for comments supplied by an external scanner.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ExternalSpanError {
    /// A span reaches past the end of the source.
    #[error("external comment #{index} is outside the {source_len}-byte source")]
    OutOfBounds {
        /// Position of the offending comment in the slice handed over.
        index: usize,
        /// The length of the source it had to fit in.
        source_len: usize,
    },
    /// A span covers no bytes.
    #[error("external comment #{index} has an empty span")]
    Empty {
        /// Position of the offending comment in the slice handed over.
        index: usize,
    },
    /// A span starts before its predecessor ends.
    #[error("external comment #{index} is out of order or overlaps its predecessor")]
    OrderOrOverlap {
        /// Position of the offending comment in the slice handed over.
        index: usize,
    },
    /// A `keep_regex` or `remove_regex` entry would not compile.
    #[error("invalid external-scan policy regex: {0}")]
    InvalidPattern(String),
}

/// Which comments survive by default.
///
/// A policy is the last word, not the first: [`ScanOptions::keep_kinds`],
/// [`ScanOptions::keep_regex`], [`ScanOptions::remove_kinds`] and [`ScanOptions::remove_regex`] are all tested before it.
/// The full table of policy against [`CommentKind`] is in the crate documentation.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Policy {
    /// Removes nothing.
    /// Every comment is kept, whatever its kind.
    ///
    /// The mode for a repository that wants the style rules and not the removals.
    /// Saying so used to mean listing every [`CommentKind`] under `keep_kind`, which is a configuration that has to be revisited each time a kind is added — the setting said "these twelve kinds" when what it meant was "all of them".
    ///
    /// It takes less than [`Self::Conservative`], so it sits at the weak end of the scale the other three already form.
    None,
    /// Removes ordinary line and block comments by default.
    /// Keeps documentation and license notices, directives, and HTML comments.
    #[default]
    #[serde(alias = "legal")]
    Conservative,
    /// Also removes documentation and license notices, including copyright notices.
    /// Keeps directives and HTML comments like [`Self::Conservative`].
    #[serde(alias = "safe")]
    Standard,
    /// Removes every comment, directives and HTML comments included.
    /// The shebang and encoding preamble survive, and so does a [`CommentKind::LoadBearing`] directive the language or its build reads as part of the program; all three go only when [`ScanOptions::force_protected`] is set.
    All,
}

impl Policy {
    /// Every CLI-visible policy, weakest first.
    ///
    /// The order is the order of how much a policy takes, so that a list of them reads as a scale.
    /// It is also the order help output uses, which is where a reader forms the expectation that the names have an order at all.
    pub const ALL: [Self; 4] = [Self::None, Self::Conservative, Self::Standard, Self::All];

    /// The canonical name, identical to the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Conservative => "conservative",
            Self::Standard => "standard",
            Self::All => "all",
        }
    }

    /// Accepted spellings besides [`Self::as_str`], already case-folded.
    ///
    /// The former names are kept so that an existing configuration and an existing command line both still resolve.
    /// They resolve to the same behaviour they always named; what changed is which one is the default.
    pub const fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::None => &[],
            Self::Conservative => &["legal"],
            Self::Standard => &["safe"],
            Self::All => &[],
        }
    }

    /// Whether this policy keeps a comment of `kind`, absent every other rule.
    ///
    /// This is the table in the crate documentation, as code.
    /// It was prose in one place and a chain of `if`s in another, and a reader asking "would a weaker policy have kept this?"
    /// had nothing to ask — so the CLI answered with a hand-written guess about kinds, which was wrong in the only case that occurs: a Rust crate with both documentation and a licence header.
    ///
    /// This is the policy's own answer and not the last word.
    /// A shebang, an encoding line, a load-bearing directive and the two SQL forms a server reads are held back from every policy by [`CommentKind::protection`],
    /// which is tested before this — and given up by [`ScanOptions::force_protected`], which is what lets `all` reach them.
    /// Answering `true` here for those kinds would close that door, and the first version of this did.
    ///
    /// The match is exhaustive, which is the point: a new [`CommentKind`] does not compile until every policy has an answer for it.
    pub const fn keeps(self, kind: CommentKind) -> bool {
        if matches!(self, Self::None) {
            return true;
        }
        match kind {
            CommentKind::Line | CommentKind::Block => false,
            CommentKind::DocLine | CommentKind::DocBlock | CommentKind::License => {
                matches!(self, Self::Conservative)
            }
            CommentKind::Directive | CommentKind::HtmlComment => !matches!(self, Self::All),
            CommentKind::Shebang
            | CommentKind::Encoding
            | CommentKind::LoadBearing
            | CommentKind::OptimizerHint
            | CommentKind::VersionComment => false,
        }
    }

    /// The policy that keeps every one of `kinds` while taking the most, if any does.
    ///
    /// The strongest rather than the weakest, because the caller is someone removing comments: of the policies that would make their run clean, the one worth naming is the one that still takes everything else.
    /// Suggesting the gentlest would answer "how do I stop seeing findings" instead of "how do I keep the ones I meant to keep".
    ///
    /// `ALL` is ordered by how much each policy takes, weakest first, so this walks it backwards.
    ///
    /// [`Self::None`] is not among the answers, and leaving it out is the whole of what makes this advice.
    /// It keeps every set, so including it would make "which gentler policy would keep this?"
    /// answerable for every comment ever reported — with "switch the removals off".
    /// That is a decision a project can certainly make, and it is not an answer to the question the caller asked, which is which comments they meant to keep.
    pub fn strongest_keeping(kinds: &[CommentKind]) -> Option<Self> {
        Self::ALL
            .into_iter()
            .rev()
            .filter(|policy| !matches!(policy, Self::None))
            .find(|policy| kinds.iter().all(|kind| policy.keeps(*kind)))
    }

    /// The name this policy used to go by, for a deprecation notice.
    pub const fn former_name(self) -> Option<&'static str> {
        match self {
            Self::Conservative => Some("legal"),
            Self::Standard => Some("safe"),
            Self::None | Self::All => None,
        }
    }
}

impl fmt::Display for Policy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Policy {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        lookup(&Self::ALL, &fold_lower(value), Self::as_str, Self::aliases)
            .ok_or_else(|| format!("unknown policy `{value}`"))
    }
}

/// What a removal leaves in place of a comment.
///
/// Language rules take precedence over the requested layout.
/// All layouts preserve significant indentation and line boundaries in Haskell and layout-sensitive proof languages.
/// Makefile comments leave their line endings without padding that could change a variable value.
/// XML, Jinja, and Go template comments can consume multiple lines even under [`Self::Lines`] and [`Self::Columns`].
/// A continued Bazel configuration comment can consume several physical lines under [`Self::Lines`] and [`Self::Compact`].
///
/// A YAML block scalar can absorb a blank or padded line left by a removal.
/// All layouts remove a whole comment line that terminates a scalar body.
/// With `|+` or `>+`, OComment also removes the following blank lines that would become part of the scalar.
/// Blank lines already in the body stay in place.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// Keep the line terminators inside a comment and insert a separator where two tokens would join.
    /// The language rules on [`Layout`] apply to all three variants.
    #[default]
    Lines,
    /// Pad removals to preserve following columns where the language permits spaces.
    /// Ordinary display-width calculations expand tabs to the next multiple of eight.
    Columns,
    /// Drop a line that contains only one removed comment and trim whitespace exposed by the removal.
    /// Preserve the original line ending on a surviving line, including the absence of a final newline.
    /// The language rules on [`Layout`] can retain padding and line endings or remove a complete comment span.
    ///
    /// Being alone on a line is judged from the original bytes, so a line holding two comments and nothing else keeps its terminator: neither comment was alone on it.
    ///
    /// Keep a blank line when removing a comment would join separate documentation runs.
    /// Otherwise, leave at most as many consecutive blank lines as the longer adjacent run.
    /// A comment set off by a blank line above and another below is three lines of file for one comment, and taking only the middle one would leave the two blanks touching — a run one line longer than the file ever had.
    /// So a removal with `before` blanks above it and `after` below takes `min(before, after)` of the ones below, leaving `max(before, after)` behind.
    /// Blank lines above a removal are never touched and no more are taken than followed the comment, so two lines of code that had a blank line between them still do.
    ///
    /// An inline block comment consumes at most as much horizontal whitespace after it as survives before it, up to the next comment.
    /// The indentation before the comment stays intact, and HTML comments keep the whitespace behavior shared by all layouts.
    Compact,
}

impl Layout {
    /// Every CLI-visible layout.
    pub const ALL: [Self; 3] = [Self::Lines, Self::Columns, Self::Compact];

    /// The canonical name, identical to the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lines => "lines",
            Self::Columns => "columns",
            Self::Compact => "compact",
        }
    }

    /// Accepted spellings besides [`Self::as_str`], already case-folded.
    pub const fn aliases(self) -> &'static [&'static str] {
        &[]
    }
}

impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Layout {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        lookup(&Self::ALL, &fold_lower(value), Self::as_str, Self::aliases)
            .ok_or_else(|| format!("unknown layout `{value}`"))
    }
}

/// Everything that decides what a scan finds and what it does with it.
///
/// [`Self::default`] is the [`Policy::Standard`] policy with no overrides.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScanOptions {
    /// Which kinds survive by default.
    pub policy: Policy,
    /// The vendor rules to lex with.
    /// It must be one the language supports.
    pub dialect: Dialect,
    /// Edit even a source the scanner reported invalid.
    /// Without it a file with an unterminated comment or string comes back byte for byte.
    pub force_invalid: bool,
    /// Remove the shebang and encoding preamble as well.
    /// Nothing else protects them.
    pub force_protected: bool,
    /// Kinds kept whatever the policy says.
    /// Tested before everything else.
    pub keep_kinds: Vec<CommentKind>,
    /// Kinds removed unless a keep rule claimed them first.
    pub remove_kinds: Vec<CommentKind>,
    /// Byte-regexes that match complete comment tokens and protect their contiguous same-kind runs.
    pub keep_regex: Vec<String>,
    /// Byte-regexes that remove matching complete comment tokens.
    pub remove_regex: Vec<String>,
    /// What a comment has to be to survive, beyond what its kind decides.
    pub allow: AllowRules,
    /// How a comment that survives is written.
    pub style: StyleRules,
    /// Markers this project's own tools read, and how strongly each is held.
    ///
    /// A directive is a comment addressed to a tool, and the catalogue of them this crate ships knows the tools everybody uses.
    /// It cannot know yours.
    /// A keep pattern preserves comments without changing their kinds.
    /// Style rules can still rewrite their text.
    ///
    /// A pattern here decides the comment's kind.
    /// The weaker tier records it as [`CommentKind::Directive`], which every policy but [`Policy::All`] keeps; the stronger one records it as [`CommentKind::LoadBearing`], which no policy reaches and only [`Self::force_protected`] gives up.
    /// This is the same field a [`DeclarativeProfile`](crate::DeclarativeProfile) carries, applied to every file rather than to one format — the question a profile answers about its own syntax is the question a project answers about its own tooling.
    pub protected: Vec<crate::ProtectedPattern>,
}

/// What a comment has to be, beyond being of a kind the policy keeps.
///
/// The policy decides by kind, and a kind is a coarse thing to decide by: a one-line `// NOTE:` explaining a decision and a forty-line essay above a function are both `line`, and a project that wants the first and not the second cannot say so.
/// These are the other axes, and they cut across the policy rather than under it — a comment that fails one of them is removed whatever kept it, short of the protections no policy reaches.
///
/// Empty or `None` everywhere means "no opinion", which is what every configuration written before these existed meant.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AllowRules {
    /// The tags a surviving comment may open with, without punctuation:
    /// `["NOTE", "SAFETY"]`.
    ///
    /// Matched against the comment's *text* — its delimiters removed, and the common prefix of a block comment's lines removed with them — so the same convention holds in every language.
    /// A `keep_regex` cannot do this:
    /// it is matched against the whole raw token, so `^#\s*NOTE` protects a Python comment and silently fails to protect the identical rule written in Lua, where the token opens `--`.
    ///
    /// Empty means no tag rule at all.
    /// A non-empty list means a comment carrying one of these tags is kept, and says nothing about the ones that do not.
    pub tags: Vec<String>,
    /// How many lines a comment, or a run of comments with nothing between them, may occupy.
    ///
    /// `Some(1)` is the strictest useful value: a comment may be one line and no more.
    /// This is the axis a kind cannot express, and it is usually the real complaint — not that a comment exists, but that it goes on.
    ///
    /// A run is measured rather than a single token because four consecutive `//` lines are four comments to a scanner and one paragraph to a reader, and the reader is right.
    pub max_lines: Option<usize>,
    /// The maximum line count for adjacent documentation comments.
    /// A line without documentation, intervening code, or a retained comment outside the documentation ends the run.
    /// A removable note beside a documentation comment leaves the count unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_doc_lines: Option<std::num::NonZeroUsize>,
    /// Whether a comment may sit after code on the same line.
    ///
    /// `Some(false)` removes them.
    /// It closes the obvious way around a rule about comments above code, which is to put the comment beside it instead.
    pub trailing: Option<bool>,
    /// Tags that are a promise rather than a remark, and how long each has.
    ///
    /// A `TODO` is not the same kind of thing as a `SAFETY`.
    /// One records why the code is the way it is and is true for as long as the code is; the other says somebody will do something, and saying so is not doing it.
    /// A rule that treats them alike either forbids writing a `TODO` at all —
    /// which nobody obeys, and which loses the note along with the nagging —
    /// or permits one forever, which is how a repository ends up with a `TODO` from four years ago that everybody has learned to read past.
    ///
    /// A tag here is allowed exactly as one in [`Self::tags`] is, until the line carrying it reaches this age; after that it is a finding.
    /// The age is measured from the commit that introduced the line, so writing one costs nothing and a deadline starts running only once the promise is part of the repository.
    /// [`Age::ZERO`] therefore means "from the next commit".
    ///
    /// Nothing in this crate produces the resulting verdict: measuring the age means reading a repository, and this crate performs no I/O.
    /// It owns the vocabulary — [`ShapeRule::Expired`] — so that a caller with a clock reports through the same channel every other rule reports through.
    pub expiry: BTreeMap<String, Age>,
}

impl AllowRules {
    /// Every tag a comment may open with, whether or not it comes with a deadline.
    ///
    /// A tag under [`Self::expiry`] does not have to be repeated in [`Self::tags`]: it is allowed for as long as it is allowed, and a configuration that had to list it twice would let the two lists disagree.
    pub fn every_tag(&self) -> Vec<&str> {
        self.tags
            .iter()
            .map(String::as_str)
            .chain(self.expiry.keys().map(String::as_str))
            .collect()
    }

    /// Whether any rule here is set at all.
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
            && self.max_lines.is_none()
            && self.max_doc_lines.is_none()
            && self.trailing.is_none()
            && self.expiry.is_empty()
    }
}

/// How a comment that survives is written.
///
/// The other axis, and deliberately not a field of [`AllowRules`].
/// Those are the conditions of survival, and a comment that fails one of them is *removed*; these are about a comment that is staying, and a comment that fails one of them is *rewritten*.
/// Filing the second under the first would mean one table whose entries have two different consequences, and the first reader to add a rule to it would have to guess which.
///
/// Every rule here is off by default.
/// A formatter that starts reformatting a repository because it was installed is a formatter somebody uninstalls.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StyleRules {
    /// Where the line breaks in a paragraph of comment prose go.
    pub wrap: Wrap,
    /// Whether a comment's text is separated from its marker by a space.
    ///
    /// `Some(true)` rewrites `//text` as `// text`.
    /// It says nothing about a comment that already has one, and nothing about a marker with no text after it at all: a bare `//` is a blank line in a paragraph, not a comment missing its space.
    pub space_after_marker: Option<bool>,
    /// Whether a line of a comment may end in white space.
    ///
    /// `Some(false)` strips it.
    /// It reaches inside the comment only: the space a removal would leave *after* a comment is the layout's business, and this rule does not have an opinion about it.
    pub trailing_whitespace: Option<bool>,
}

impl StyleRules {
    /// Whether any rule here is set at all.
    pub const fn is_empty(&self) -> bool {
        matches!(self.wrap, Wrap::Preserve)
            && self.space_after_marker.is_none()
            && self.trailing_whitespace.is_none()
    }
}

/// Where the line breaks in a paragraph of comment prose go.
///
/// The rule is about a *run* of comments rather than about one of them.
/// Four consecutive `///` lines are four comments to a scanner and one paragraph to a reader, and the reader is right — which is what [`AllowRules::max_lines`] already counts.
/// This is the first rule that has to write one rather than measure it.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Wrap {
    /// Leave every line break where it is.
    /// The default.
    #[default]
    Preserve,
    /// Undo a break that only exists to keep a line short.
    ///
    /// A line that does not end at a break somebody meant — the end of a sentence, the end of a clause — and is followed by more of the same paragraph was broken to fit a column, and a column is not a unit of meaning.
    Unwrap,
    /// Undo those breaks, and put one back after every sentence.
    ///
    /// The unit is the sentence: a diff then reviews one sentence at a time,
    /// and a line break means something.
    /// A break somebody put after a clause is left alone, because the rule that reads the prose and the rule that rewrites it have to agree — a fixer that removed breaks its own checker accepts is a fixer whose output is not its checker's fixed point.
    Sentence,
}

impl Wrap {
    /// Every setting, from the one that changes least.
    pub const ALL: [Self; 3] = [Self::Preserve, Self::Unwrap, Self::Sentence];

    /// The canonical name, identical to the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Preserve => "preserve",
            Self::Unwrap => "unwrap",
            Self::Sentence => "sentence",
        }
    }

    /// Whether this asks for a break after every sentence, as opposed to merely undoing the ones nobody meant.
    pub const fn breaks_sentences(self) -> bool {
        matches!(self, Self::Sentence)
    }

    /// Whether this rewrites anything at all.
    pub const fn rewrites(self) -> bool {
        !matches!(self, Self::Preserve)
    }
}

impl fmt::Display for Wrap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A rule about how a comment is *written*, and the verdict it reached.
///
/// The style axis's counterpart to [`ShapeRule`], and written to the same discipline: the rule is the record, and the disposition and the explanation are both read off this one value so that the two cannot drift apart.
///
/// Every variant reaches the same verdict, which is why there is no `action()` returning anything else: a style rule never removes a comment and never leaves one alone.
/// If it had nothing to change it was never recorded.
///
/// It serialises as a plain string rather than as an internally-tagged object, which is what every other fieldless enum in this crate does.
/// [`ShapeRule`] carries fields and is tagged, and copying its attribute here produced `{"rule": "space-after-marker"}` where the OCaml reference wrote `"space-after-marker"`.
/// The differential is what said so, before any expectation had been recorded.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleRule {
    /// [`StyleRules::wrap`]: the paragraph was broken somewhere nobody meant,
    /// or not broken where the rule asks.
    Wrap,
    /// [`StyleRules::space_after_marker`]: the text was written against the marker.
    SpaceAfterMarker,
    /// [`StyleRules::trailing_whitespace`]: a line of it ended in white space.
    TrailingWhitespace,
}

impl StyleRule {
    /// Every style rule, in the order they are applied.
    ///
    /// Application order is the declaration order, and it matters: two rules that both reach a comment compose, and the recorded rule is the first one that found something to change.
    /// A list written by hand would be a list that stops covering what it was written for, so `every_style_rule_is_applied` checks this against the pass itself.
    pub const ALL: [Self; 3] = [Self::Wrap, Self::SpaceAfterMarker, Self::TrailingWhitespace];

    /// The verdict this rule reaches, which is fixed for every style rule.
    pub const fn action(self) -> Action {
        Action::Rewrite
    }

    /// The canonical name, identical to the serde representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wrap => "wrap",
            Self::SpaceAfterMarker => "space-after-marker",
            Self::TrailingWhitespace => "trailing-whitespace",
        }
    }

    /// The explanation this rule writes for the comment it decided.
    pub const fn explanation(self) -> DispositionExplanation {
        DispositionExplanation::RewrittenByStyle { rule: self }
    }

    /// What the rule found, as the sentence an explanation puts under a finding.
    ///
    /// Written as what is *wrong* rather than as what will happen, because the verdict on the line above already says what will happen and a reader asking for an explanation is asking the other question.
    pub const fn detail(self) -> &'static str {
        match self {
            Self::Wrap => "its lines are broken somewhere other than the end of a sentence",
            Self::SpaceAfterMarker => "its text is written against the comment marker",
            Self::TrailingWhitespace => "a line of it ends in white space",
        }
    }

    /// Whether [`StyleRules`] asks for this rule.
    pub const fn asked_for_by(self, rules: &StyleRules) -> bool {
        match self {
            Self::Wrap => rules.wrap.rewrites(),
            Self::SpaceAfterMarker => matches!(rules.space_after_marker, Some(true)),
            Self::TrailingWhitespace => matches!(rules.trailing_whitespace, Some(false)),
        }
    }
}

impl fmt::Display for StyleRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A deadline measured in days.
///
/// The parser accepts days (`"14d"`), weeks (`"2w"`), or a number of days without a suffix.
/// Use `"0d"` for a deadline that starts at the next commit.
/// Deserialization also accepts an unsigned integer as a day count.
///
/// ```
/// use ocomment_core::Age;
///
/// let limit = Age::from_days(14);
/// assert_eq!("14".parse::<Age>(), Ok(limit));
/// assert_eq!("2w".parse::<Age>(), Ok(limit));
/// assert_eq!(serde_json::from_str::<Age>("14").unwrap(), limit);
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Age {
    days: u32,
}

impl Age {
    /// Due at the next commit: the line is over its deadline the moment it has one.
    pub const ZERO: Self = Self { days: 0 };

    /// This many days.
    pub const fn from_days(days: u32) -> Self {
        Self { days }
    }

    /// How many days this is.
    pub const fn days(self) -> u32 {
        self.days
    }
}

impl fmt::Display for Age {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}d", self.days)
    }
}

impl FromStr for Age {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let trimmed = value.trim();
        let (digits, multiplier) = match trimmed.strip_suffix(['d', 'D']) {
            Some(digits) => (digits, 1),
            None => match trimmed.strip_suffix(['w', 'W']) {
                Some(digits) => (digits, 7),
                None => (trimmed, 1),
            },
        };
        let days: u32 = digits.trim().parse().map_err(|_| {
            format!("cannot read `{value}` as an age; write it as `14d`, `2w`, or a number of days")
        })?;
        days.checked_mul(multiplier)
            .map(Self::from_days)
            .ok_or_else(|| format!("`{value}` is too long an age to measure"))
    }
}

impl Serialize for Age {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Age {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            Text(String),
            Days(u32),
        }
        match Written::deserialize(deserializer)? {
            Written::Text(text) => text.parse().map_err(serde::de::Error::custom),
            Written::Days(days) => Ok(Self::from_days(days)),
        }
    }
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            policy: Policy::Standard,
            dialect: Dialect::Standard,
            force_invalid: false,
            force_protected: false,
            keep_kinds: Vec::new(),
            remove_kinds: Vec::new(),
            keep_regex: Vec::new(),
            remove_regex: Vec::new(),
            allow: AllowRules::default(),
            style: StyleRules::default(),
            protected: Vec::new(),
        }
    }
}

/// A [`ScanOptions`] and what to leave behind in place of each removal.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TransformOptions {
    /// What to find and what to decide about it.
    pub scan: ScanOptions,
    /// What a removal leaves behind.
    pub layout: Layout,
}

impl Default for TransformOptions {
    fn default() -> Self {
        Self {
            scan: ScanOptions::default(),
            layout: Layout::Lines,
        }
    }
}

/// The scan and edits of a transformation, before output bytes are built.
///
/// Planning is the useful half of a transformation for a checker, a report renderer, or a caller that wants to inspect or filter edits.
/// It deliberately carries neither a copy of the transformed source nor a source map.
/// Call [`Self::finish`] only when those materialized results are needed.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct TransformPlan {
    /// The edits selected by the scan, sorted and non-overlapping.
    pub edits: Vec<Edit>,
    /// The scan those edits were decided from.
    pub report: ScanReport,
}

/// The bytes a transformation would write, and the account of how.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct TransformResult {
    /// The transformed source.
    /// Serde renders it as a lossy UTF-8 string.
    #[serde(with = "bytes_serde")]
    pub output: Vec<u8>,
    /// The edits that turned the source into [`Self::output`], sorted and non-overlapping.
    pub edits: Vec<Edit>,
    /// The scan those edits were decided from.
    pub report: ScanReport,
    /// Where every byte of the source ended up.
    pub source_map: SourceMap,
}

pub(crate) mod bytes_serde {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&String::from_utf8_lossy(bytes))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        Ok(String::deserialize(deserializer)?.into_bytes())
    }
}
