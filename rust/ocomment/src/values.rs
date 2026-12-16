use crate::output::AnnotationLevel;
use clap::{ValueEnum, builder::PossibleValue};
use ocomment_core::{CommentKind, Dialect, Language, Layout, Policy};
use std::ops::Deref;

fn possible_value(
    name: &'static str,
    aliases: &'static [&'static str],
    help: &'static str,
) -> PossibleValue {
    let mut value = PossibleValue::new(name).help(help);
    let extra: &[&str] = match name {
        "yaml" => &[
            "github-actions",
            "github-actions-workflow",
            "gitlab-ci",
            "azure-pipelines",
            "circle-ci",
            "travis-ci",
            "bitbucket-pipelines",
        ],
        "haskell" => &["liquid-haskell"],
        "lean" => &["lean-4"],
        "idris" => &["idris-2"],
        "sml" => &["standard-ml"],
        "whyml" => &["why-ml"],
        "tla" => &["tla-plus"],
        "smtlib" => &["smt-lib", "smt-lib2"],
        "acl2" => &["common-lisp"],
        "systemverilog" => &["system-verilog"],
        "properties" => &["java-properties"],
        "makefile" => &["gnu-make"],
        "hcl" => &["open-tofu", "terraform-vars"],
        "powershell" => &["power-shell"],
        "gotemplate" => &["go-template"],
        _ => &[],
    };
    let spellings = aliases.iter().chain(extra);
    for alias in spellings.clone() {
        value = value.alias(*alias);
    }
    for spelling in std::iter::once(&name).chain(spellings) {
        if spelling.contains('-') {
            value = value.alias(spelling.replace('-', "_"));
        }
    }
    value
}

macro_rules! value_enum_wrapper {
    ($name:ident, $inner:ty, $help:expr) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub struct $name(pub $inner);

        impl From<$name> for $inner {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl From<$inner> for $name {
            fn from(value: $inner) -> Self {
                Self(value)
            }
        }

        impl Deref for $name {
            type Target = $inner;
            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl ValueEnum for $name {
            fn value_variants<'a>() -> &'a [Self] {
                static VARIANTS: [$name; <$inner>::ALL.len()] = {
                    let mut variants = [$name(<$inner>::ALL[0]); <$inner>::ALL.len()];
                    let mut index = 0;
                    while index < variants.len() {
                        variants[index] = $name(<$inner>::ALL[index]);
                        index += 1;
                    }
                    variants
                };
                &VARIANTS
            }

            fn to_possible_value(&self) -> Option<PossibleValue> {
                let help: fn($inner) -> &'static str = $help;
                Some(possible_value(
                    self.0.as_str(),
                    self.0.aliases(),
                    help(self.0),
                ))
            }
        }
    };
}

value_enum_wrapper!(PolicyArg, Policy, |value| match value {
    Policy::None =>
        "Remove nothing. Every comment is kept, which is the mode for a repository that \
         wants the style rules and not the removals",
    Policy::Conservative =>
        "Remove ordinary comments; keep documentation, licence notices, \
         directives, shebangs and encoding lines (was `legal`)",
    Policy::Standard =>
        "Like conservative, and remove documentation, licence and copyright \
         comments too (was `safe`)",
    Policy::All =>
        "Remove every comment except shebangs, encoding lines and the \
         directives the language itself reads",
});

value_enum_wrapper!(AnnotationLevelArg, AnnotationLevel, |value| match value {
    AnnotationLevel::Error => "Annotate as an error, which fails a job that checks annotations",
    AnnotationLevel::Warning => "Annotate as a warning",
    AnnotationLevel::Notice => "Annotate as a notice, which GitHub folds away beside an error",
});

value_enum_wrapper!(LayoutArg, Layout, |value| match value {
    Layout::Lines => "Keep the line structure and separate tokens that would otherwise join",
    Layout::Columns => "Pad each removed comment so the following columns do not shift",
    Layout::Compact =>
        "Drop lines that held only a removed comment, the whitespace it left behind, and any \
         blank line or space the removal would otherwise have added to a run",
});

value_enum_wrapper!(LanguageArg, Language, |value| match value {
    Language::Rust => "Rust source files",
    Language::Ocaml => "OCaml implementation and interface files",
    Language::C => "C source and header files",
    Language::Cpp => "C++ source and header files",
    Language::Go => "Go source files",
    Language::Java => "Java source files, including Unicode escape translation",
    Language::JavaScript => "JavaScript modules and scripts, including JSX",
    Language::TypeScript => "TypeScript modules and scripts, including TSX",
    Language::Python => "Python source and stub files",
    Language::Shell => "POSIX sh, Bash, and zsh scripts",
    Language::Html => "HTML documents, including nested script and style elements",
    Language::Css => "CSS stylesheets",
    Language::Jsonc => "JSON with comments, including JSON5",
    Language::Sql => "SQL for every supported database dialect",
    Language::Kotlin => "Kotlin source and script files",
    Language::Toml => "TOML documents, including the lock files written in it",
    Language::Lua => "Lua chunks and LuaRocks rockspecs",
    Language::Yaml => "YAML documents, including the tool configurations written in it",
    Language::Php => "PHP scripts and templates; the inline HTML around the tags is content",
    Language::Ruby => "Ruby scripts, gem manifests, and the project files named after their tool",
    Language::Zig => "Zig source files and Zig Object Notation data",
    Language::R => "R scripts and the `.Rprofile` an R session sources at start-up",
    Language::Dart => "Dart source files, whose block comments nest",
    Language::Swift =>
        "Swift source files, whose block comments nest and whose `#/../#` is a regex",
    Language::CSharp => "C# source and script files, whose `#` lines are preprocessor directives",
    Language::Scala =>
        "Scala source and script files, whose block comments nest and whose XML literals are opaque",
    Language::Vue => "Vue single-file components, whose templates are HTML with `{{ ... }}` code",
    Language::Svelte => "Svelte components, whose templates are HTML with `{ ... }` code",
    Language::Markdown =>
        "Markdown documents, whose fenced code blocks are scanned as their named languages",
    Language::Perl => "Perl scripts and modules, whose quote words and regexes hide a `#`",
    Language::Haskell => "Haskell source, boot modules and signatures with protected GHC pragmas",
    Language::Lean => "Lean proofs, programs, and Lake build definitions",
    Language::Rocq => "Rocq and Coq vernacular files",
    Language::Agda => "Agda modules, pragmas, and literate proofs",
    Language::Idris => "Idris modules, packages, and Bird-style literate sources",
    Language::Isabelle => "Isabelle theories with nested cartouches",
    Language::Sml => "Standard ML and HOL4 sources",
    Language::Fstar => "F* modules and interfaces",
    Language::Whyml => "Why3 theories and WhyML programs",
    Language::Dafny => "Dafny programs and specifications",
    Language::Boogie => "Boogie verification programs",
    Language::Viper => "Viper verification programs",
    Language::Tla => "TLA+ specifications with embedded PlusCal algorithms",
    Language::Quint => "Quint specifications",
    Language::Alloy => "Alloy models",
    Language::Smtlib => "SMT-LIB scripts and SyGuS problems",
    Language::Pvs => "PVS theories and embedded proof scripts",
    Language::Acl2 => "ACL2 books and Common Lisp sources",
    Language::Metamath => "Metamath databases with delimited comments",
    Language::Mizar => "Mizar articles",
    Language::Twelf => "Twelf signatures and logic programs",
    Language::Tptp => "TPTP problems and axioms",
    Language::Nusmv => "NuSMV and nuXmv models",
    Language::Promela => "Promela models for SPIN",
    Language::Ada => "Ada programs, SPARK contracts, and GPR projects",
    Language::Systemverilog => "SystemVerilog and Verilog hardware descriptions",
    Language::Cryptol => "Cryptol specifications",
    Language::Saw => "SAWScript verification scripts",
    Language::Dedukti => "Dedukti signatures and rewrite rules",
    Language::Lambdapi => "Lambdapi modules and proof scripts",
    Language::Abella => "Abella proofs and theorem declarations",
    Language::Beluga => "Beluga and Harpoon proofs",
    Language::Easycrypt => "EasyCrypt theories",
    Language::Proverif => "ProVerif source and library files",
    Language::Tamarin => "Tamarin theory files",
    Language::Prism => "PRISM probabilistic models and properties",
    Language::Bmethod => "B machines, refinements, and implementations",
    Language::Vhdl => "VHDL with embedded property specifications",
    Language::Dimacs => "DIMACS and quantified constraint files",
    Language::Cabal => "Cabal packages and project files",
    Language::Ninja => "Ninja build descriptions",
    Language::Properties => "Java and Gradle properties",
    Language::Ini => "INI configuration and section files",
    Language::Batch => "Windows batch scripts",
    Language::Dockerfile => "Dockerfiles and Containerfiles with parser directives",
    Language::Makefile => "Makefiles with continued lines and recipe bodies",
    Language::Cmake => "CMake lists, scripts, and bracket arguments",
    Language::Meson => "Meson builds and option declarations",
    Language::Gn => "GN build descriptions",
    Language::Starlark => "Bazel, Buck, and Tilt build definitions",
    Language::Just => "Just recipes and expressions",
    Language::Gitconfig => "Git configuration and submodule files",
    Language::Dune => "Dune build files and project definitions",
    Language::Opam => "opam packages with triple-quoted fields and nested comments",
    Language::Dotenv => "Environment files with quoted values",
    Language::Earthly => "Earthly build recipes",
    Language::Fish => "fish shell scripts",
    Language::Nushell => "Nushell pipelines and scripts",
    Language::Protobuf => "Protocol Buffers definitions",
    Language::Rego => "Rego policies and metadata",
    Language::Hcl => "Terraform, OpenTofu, Terragrunt, and HCL configuration",
    Language::Nix => "Nix expressions and derivations",
    Language::Dhall => "Dhall configuration expressions",
    Language::Jsonnet => "Jsonnet templates and libraries",
    Language::Cue => "CUE configuration and constraints",
    Language::Bicep => "Bicep deployments and parameters",
    Language::Groovy => "Groovy scripts, Jenkins pipelines, and Gradle builds",
    Language::Powershell => "PowerShell scripts, modules, and data files",
    Language::Puppet => "Puppet manifests with regular expressions and heredocs",
    Language::Xml => "XML files including Maven, Ant, MSBuild, and NuGet projects",
    Language::Jinja => "Jinja templates with raw blocks",
    Language::Gotemplate => "Go templates and Helm helper definitions",
    Language::Bazelrc => "Bazel options and configuration files",
    Language::Xcconfig => "Xcode build configuration files",
    Language::Unknown => "An undetected language",
});

value_enum_wrapper!(DialectArg, Dialect, |value| match value {
    Dialect::Standard => "The default lexical rules of the language",
    Dialect::Jsx => "JavaScript with JSX elements",
    Dialect::Tsx => "TypeScript with JSX elements",
    Dialect::ObjectiveC => "Objective-C extensions to C",
    Dialect::ObjectiveCpp => "Objective-C++ extensions to C++",
    Dialect::GnuC => "GNU extensions to C",
    Dialect::GnuCpp => "GNU extensions to C++",
    Dialect::Cuda => "CUDA extensions to C++",
    Dialect::PosixSh => "The POSIX shell command language",
    Dialect::Bash53 => "Bash 5.3",
    Dialect::Zsh => "The Z shell",
    Dialect::PostgreSql => "PostgreSQL, with dollar-quoted bodies",
    Dialect::MySql => "MySQL, including its executable versioned comments",
    Dialect::Sqlite => "SQLite",
    Dialect::TSql => "Microsoft Transact-SQL",
    Dialect::Oracle => "Oracle SQL and PL/SQL",
    Dialect::Scss => "SCSS",
    Dialect::Sass => "The indentation-based Sass syntax",
    Dialect::LiterateHaskell => "Haskell code in Bird tracks or LaTeX code blocks",
    Dialect::CryptolMarkdown => "Cryptol code in Markdown blocks",
    Dialect::CryptolRst => "Cryptol code in reStructuredText directives",
    Dialect::CryptolTex => "Cryptol code in TeX environments",
    Dialect::AgdaForester => "Agda code in Forester documents",
    Dialect::AgdaRst => "Agda code in reStructuredText literal blocks",
    Dialect::IdrisTex => "Idris code in TeX environments",
    Dialect::IdrisPackage => "Idris package descriptions (.ipkg)",
    Dialect::IdrisOrg => "Idris code in Org source and comment blocks",
    Dialect::AgdaOrg => "Agda code in Org source blocks",
    Dialect::IdrisTypst => "Idris code in Typst blocks",
    Dialect::AgdaTypst => "Agda code in Typst fences",
    Dialect::IdrisMarkdown => "Idris code in Markdown or Djot",
    Dialect::AgdaMarkdown => "Agda code in Markdown fences",
    Dialect::LiterateAgda => "Agda code in TeX environments",
    Dialect::LiterateIdris => "Idris code in visible and hidden Bird tracks",
});

value_enum_wrapper!(CommentKindArg, CommentKind, |value| match value {
    CommentKind::Line => "An ordinary comment running to the end of the line",
    CommentKind::Block => "An ordinary delimited comment",
    CommentKind::DocLine => "A documentation comment running to the end of the line",
    CommentKind::DocBlock => "A delimited documentation comment",
    CommentKind::Directive => "A tool or language directive such as a pragma or lint control",
    CommentKind::License => "A licence or copyright notice",
    CommentKind::HtmlComment => "A DOM-observable HTML comment",
    CommentKind::Shebang => "The interpreter line starting an executable script",
    CommentKind::Encoding => "A source encoding declaration",
    CommentKind::OptimizerHint => "A compiler or database optimizer hint",
    CommentKind::VersionComment => "A MySQL versioned comment that the server executes",
    CommentKind::LoadBearing =>
        "A directive the language or its build reads as part of the program, such as `//go:build`",
});

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip<T>(canonical: &'static str, aliases: &'static [&'static str])
    where
        T: ValueEnum + Copy + PartialEq + std::fmt::Debug,
    {
        let expected = T::from_str(canonical, false)
            .unwrap_or_else(|_| panic!("clap rejects the canonical name `{canonical}`"));
        for spelling in std::iter::once(&canonical).chain(aliases) {
            for candidate in [
                (*spelling).to_owned(),
                spelling.to_ascii_uppercase(),
                spelling.replace('-', "_"),
            ] {
                let parsed = T::from_str(&candidate, true)
                    .unwrap_or_else(|_| panic!("clap rejects `{candidate}`"));
                assert_eq!(
                    parsed, expected,
                    "`{candidate}` resolved to the wrong value"
                );
            }
        }
    }

    #[test]
    fn separated_language_names_match_the_engine() {
        for spelling in [
            "github-actions",
            "github-actions-workflow",
            "gitlab-ci",
            "azure-pipelines",
            "circle-ci",
            "travis-ci",
            "bitbucket-pipelines",
            "lean-4",
            "idris-2",
            "standard-ml",
            "why-ml",
            "tla-plus",
            "smt-lib",
            "smt-lib2",
            "common-lisp",
            "system-verilog",
            "java-properties",
            "gnu-make",
            "open-tofu",
            "terraform-vars",
            "power-shell",
            "go-template",
            "liquid-haskell",
        ] {
            let expected = spelling.parse::<Language>().unwrap();
            for form in [spelling.to_owned(), spelling.replace('-', "_")] {
                assert_eq!(
                    LanguageArg::from_str(&form, true),
                    Ok(LanguageArg(expected)),
                    "{form}"
                );
            }
        }
    }

    #[test]
    fn every_core_spelling_reaches_clap() {
        for value in Policy::ALL {
            round_trip::<PolicyArg>(value.as_str(), value.aliases());
        }
        for value in Layout::ALL {
            round_trip::<LayoutArg>(value.as_str(), value.aliases());
        }
        for value in Language::ALL {
            round_trip::<LanguageArg>(value.as_str(), value.aliases());
        }
        for value in Dialect::ALL {
            round_trip::<DialectArg>(value.as_str(), value.aliases());
        }
        for value in CommentKind::ALL {
            round_trip::<CommentKindArg>(value.as_str(), value.aliases());
        }
    }

    #[test]
    fn every_value_carries_help_and_the_core_variant_order() {
        assert_eq!(
            LanguageArg::value_variants()
                .iter()
                .map(|value| value.0)
                .collect::<Vec<_>>(),
            Language::ALL.to_vec()
        );
        for value in DialectArg::value_variants() {
            let possible = value
                .to_possible_value()
                .expect("dialects are never hidden");
            assert_eq!(possible.get_name(), value.0.as_str());
            assert!(
                possible.get_help().is_some(),
                "`{}` has no help text",
                value.0
            );
        }
    }

    #[test]
    fn punctuated_aliases_survive() {
        assert_eq!(
            LanguageArg::from_str("c++", false),
            Ok(LanguageArg(Language::Cpp))
        );
        assert_eq!(
            DialectArg::from_str("objective-c++", false),
            Ok(DialectArg(Dialect::ObjectiveCpp))
        );
        assert_eq!(
            DialectArg::from_str("bash-5.3", false),
            Ok(DialectArg(Dialect::Bash53))
        );
    }
}
