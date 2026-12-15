//! Stable-name contract for the public enums.

use ocomment_core::{
    CommentKind, Dialect, Disposition, Language, Layout, Policy, ScanOptions, Severity, scan,
};
use std::{
    collections::{BTreeSet, HashSet},
    str::FromStr,
};

fn serde_name<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .expect("enum serializes")
        .as_str()
        .expect("enum serializes as a string")
        .to_owned()
}

macro_rules! check_stable_names {
    ($type:ident) => {{
        let mut seen = BTreeSet::new();
        for value in $type::ALL {
            assert_eq!(
                serde_name(&value),
                value.as_str(),
                "{}::{value:?} serde name differs from as_str",
                stringify!($type)
            );
            assert_eq!(
                $type::from_str(value.as_str()),
                Ok(value),
                "{}::{value:?} canonical name does not round-trip",
                stringify!($type)
            );
            assert_eq!(
                value.to_string(),
                value.as_str(),
                "{}::{value:?} Display differs from as_str",
                stringify!($type)
            );
            assert!(
                seen.insert(value.as_str()),
                "{}::{value:?} name `{}` is claimed twice",
                stringify!($type),
                value.as_str()
            );
            for alias in value.aliases() {
                assert_eq!(
                    $type::from_str(alias),
                    Ok(value),
                    "{}::{value:?} alias `{alias}` does not parse",
                    stringify!($type)
                );
                assert!(
                    seen.insert(alias),
                    "{}::{value:?} alias `{alias}` is claimed twice",
                    stringify!($type)
                );
            }
        }
        seen
    }};
}

#[test]
fn language_names_are_stable() {
    let seen = check_stable_names!(Language);
    assert_eq!(Language::ALL.len(), 104);
    assert!(
        !seen.contains("unknown"),
        "Unknown must stay out of the parseable set"
    );
    assert_eq!(serde_name(&Language::Unknown), "unknown");
    assert_eq!(Language::Unknown.as_str(), "unknown");
    assert_eq!(Language::Unknown.to_string(), "unknown");
    assert!(!Language::ALL.contains(&Language::Unknown));
}

#[test]
fn dialect_names_are_stable() {
    check_stable_names!(Dialect);
    assert_eq!(Dialect::ALL.len(), 34);
}

#[test]
fn comment_kind_names_are_stable() {
    check_stable_names!(CommentKind);
    assert_eq!(CommentKind::ALL.len(), 12);
}

#[test]
fn policy_names_are_stable() {
    check_stable_names!(Policy);
    assert_eq!(Policy::ALL.len(), 4);
}

#[test]
fn layout_names_are_stable() {
    check_stable_names!(Layout);
    assert_eq!(Layout::ALL.len(), 3);
}

#[test]
fn severity_names_are_stable() {
    check_stable_names!(Severity);
    assert_eq!(Severity::ALL.len(), 4);
}

#[test]
fn language_aliases_are_pinned() {
    let cases = [
        ("rust", Language::Rust),
        ("rs", Language::Rust),
        ("ocaml", Language::Ocaml),
        ("ml", Language::Ocaml),
        ("c", Language::C),
        ("cpp", Language::Cpp),
        ("c++", Language::Cpp),
        ("cxx", Language::Cpp),
        ("go", Language::Go),
        ("golang", Language::Go),
        ("java", Language::Java),
        ("javascript", Language::JavaScript),
        ("js", Language::JavaScript),
        ("jsx", Language::JavaScript),
        ("ecmascript", Language::JavaScript),
        ("typescript", Language::TypeScript),
        ("ts", Language::TypeScript),
        ("tsx", Language::TypeScript),
        ("python", Language::Python),
        ("py", Language::Python),
        ("shell", Language::Shell),
        ("sh", Language::Shell),
        ("bash", Language::Shell),
        ("zsh", Language::Shell),
        ("html", Language::Html),
        ("htm", Language::Html),
        ("css", Language::Css),
        ("jsonc", Language::Jsonc),
        ("json5", Language::Jsonc),
        ("sql", Language::Sql),
        ("kotlin", Language::Kotlin),
        ("kt", Language::Kotlin),
        ("kts", Language::Kotlin),
        ("toml", Language::Toml),
        ("lua", Language::Lua),
        ("yaml", Language::Yaml),
        ("yml", Language::Yaml),
        ("php", Language::Php),
        ("ruby", Language::Ruby),
        ("rb", Language::Ruby),
        ("zig", Language::Zig),
        ("r", Language::R),
        ("rscript", Language::R),
        ("dart", Language::Dart),
        ("swift", Language::Swift),
        ("csharp", Language::CSharp),
        ("cs", Language::CSharp),
        ("c#", Language::CSharp),
        ("scala", Language::Scala),
        ("vue", Language::Vue),
        ("svelte", Language::Svelte),
        ("markdown", Language::Markdown),
        ("perl", Language::Perl),
        ("haskell", Language::Haskell),
        ("lean", Language::Lean),
        ("lean4", Language::Lean),
        ("rocq", Language::Rocq),
        ("coq", Language::Rocq),
        ("agda", Language::Agda),
        ("idris", Language::Idris),
        ("idris2", Language::Idris),
        ("isabelle", Language::Isabelle),
        ("isar", Language::Isabelle),
        ("sml", Language::Sml),
        ("standardml", Language::Sml),
        ("hol4", Language::Sml),
        ("fstar", Language::Fstar),
        ("f*", Language::Fstar),
        ("whyml", Language::Whyml),
        ("why3", Language::Whyml),
        ("dafny", Language::Dafny),
        ("boogie", Language::Boogie),
        ("viper", Language::Viper),
        ("silver", Language::Viper),
        ("tla", Language::Tla),
        ("tlaplus", Language::Tla),
        ("tla+", Language::Tla),
        ("pluscal", Language::Tla),
        ("quint", Language::Quint),
        ("alloy", Language::Alloy),
        ("smtlib", Language::Smtlib),
        ("smt2", Language::Smtlib),
        ("smtlib2", Language::Smtlib),
        ("smt", Language::Smtlib),
        ("sygus", Language::Smtlib),
        ("z3", Language::Smtlib),
        ("pvs", Language::Pvs),
        ("acl2", Language::Acl2),
        ("lisp", Language::Acl2),
        ("commonlisp", Language::Acl2),
        ("metamath", Language::Metamath),
        ("mizar", Language::Mizar),
        ("twelf", Language::Twelf),
        ("lf", Language::Twelf),
        ("tptp", Language::Tptp),
        ("nusmv", Language::Nusmv),
        ("smv", Language::Nusmv),
        ("nuxmv", Language::Nusmv),
        ("promela", Language::Promela),
        ("spin", Language::Promela),
        ("ada", Language::Ada),
        ("spark", Language::Ada),
        ("systemverilog", Language::Systemverilog),
        ("verilog", Language::Systemverilog),
        ("cryptol", Language::Cryptol),
        ("saw", Language::Saw),
        ("sawscript", Language::Saw),
        ("dedukti", Language::Dedukti),
        ("lambdapi", Language::Lambdapi),
        ("abella", Language::Abella),
        ("beluga", Language::Beluga),
        ("harpoon", Language::Beluga),
        ("easycrypt", Language::Easycrypt),
        ("proverif", Language::Proverif),
        ("tamarin", Language::Tamarin),
        ("spthy", Language::Tamarin),
        ("prism", Language::Prism),
        ("bmethod", Language::Bmethod),
        ("prob", Language::Bmethod),
        ("vhdl", Language::Vhdl),
        ("vhdl2008", Language::Vhdl),
        ("dimacs", Language::Dimacs),
        ("cnf", Language::Dimacs),
        ("qdimacs", Language::Dimacs),
        ("cabal", Language::Cabal),
        ("ninja", Language::Ninja),
        ("properties", Language::Properties),
        ("javaproperties", Language::Properties),
        ("ini", Language::Ini),
        ("batch", Language::Batch),
        ("bat", Language::Batch),
        ("cmd", Language::Batch),
        ("dockerfile", Language::Dockerfile),
        ("docker", Language::Dockerfile),
        ("containerfile", Language::Dockerfile),
        ("makefile", Language::Makefile),
        ("make", Language::Makefile),
        ("gnumake", Language::Makefile),
        ("cmake", Language::Cmake),
        ("meson", Language::Meson),
        ("gn", Language::Gn),
        ("starlark", Language::Starlark),
        ("bazel", Language::Starlark),
        ("buck", Language::Starlark),
        ("tilt", Language::Starlark),
        ("just", Language::Just),
        ("justfile", Language::Just),
        ("gitconfig", Language::Gitconfig),
        ("gitmodules", Language::Gitconfig),
        ("opam", Language::Opam),
        ("dune", Language::Dune),
        ("duneproject", Language::Dune),
        ("duneworkspace", Language::Dune),
        ("dotenv", Language::Dotenv),
        ("env", Language::Dotenv),
        ("earthly", Language::Earthly),
        ("earthfile", Language::Earthly),
        ("fish", Language::Fish),
        ("nushell", Language::Nushell),
        ("nu", Language::Nushell),
        ("protobuf", Language::Protobuf),
        ("proto", Language::Protobuf),
        ("proto3", Language::Protobuf),
        ("rego", Language::Rego),
        ("opa", Language::Rego),
        ("hcl", Language::Hcl),
        ("terraform", Language::Hcl),
        ("tf", Language::Hcl),
        ("opentofu", Language::Hcl),
        ("terragrunt", Language::Hcl),
        ("tfvars", Language::Hcl),
        ("terraformvars", Language::Hcl),
        ("nix", Language::Nix),
        ("dhall", Language::Dhall),
        ("jsonnet", Language::Jsonnet),
        ("cue", Language::Cue),
        ("bicep", Language::Bicep),
        ("groovy", Language::Groovy),
        ("jenkinsfile", Language::Groovy),
        ("jenkins", Language::Groovy),
        ("gradle", Language::Groovy),
        ("powershell", Language::Powershell),
        ("pwsh", Language::Powershell),
        ("ps1", Language::Powershell),
        ("puppet", Language::Puppet),
        ("xml", Language::Xml),
        ("maven", Language::Xml),
        ("msbuild", Language::Xml),
        ("ant", Language::Xml),
        ("jinja", Language::Jinja),
        ("jinja2", Language::Jinja),
        ("gotemplate", Language::Gotemplate),
        ("gotmpl", Language::Gotemplate),
        ("helm", Language::Gotemplate),
        ("bazelrc", Language::Bazelrc),
        ("xcconfig", Language::Xcconfig),
        ("githubactionsworkflow", Language::Yaml),
        ("githubactions", Language::Yaml),
        ("gitlabci", Language::Yaml),
        ("azurepipelines", Language::Yaml),
        ("ansible", Language::Yaml),
        ("circleci", Language::Yaml),
        ("buildkite", Language::Yaml),
        ("travisci", Language::Yaml),
        ("bitbucketpipelines", Language::Yaml),
        ("verus", Language::Rust),
        ("kani", Language::Rust),
        ("creusot", Language::Rust),
        ("liquidhaskell", Language::Haskell),
        ("jml", Language::Java),
        ("acsl", Language::C),
    ];
    for (text, expected) in cases {
        assert_eq!(Language::from_str(text), Ok(expected), "`{text}`");
    }
    let pinned: HashSet<(&str, Language)> = cases.into_iter().collect();
    let mut missing = Vec::new();
    for language in Language::ALL {
        for spelling in std::iter::once(language.as_str()).chain(language.aliases().iter().copied())
        {
            if !pinned.contains(&(spelling, language)) {
                missing.push(format!("(\"{spelling}\", Language::{language:?})"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "these spellings are accepted by `Language::from_str` but pinned by no row \
         of this table: {missing:?}"
    );
}

#[test]
fn language_parsing_ignores_case_dashes_and_underscores() {
    for text in ["RUST", "Rust", "-r-u-s-t-", "r_u_s_t"] {
        assert_eq!(Language::from_str(text), Ok(Language::Rust), "`{text}`");
    }
    assert_eq!(
        Language::from_str("Java_Script"),
        Ok(Language::JavaScript),
        "underscores are stripped"
    );
    assert_eq!(Language::from_str("C++"), Ok(Language::Cpp));
}

#[test]
fn dialect_aliases_are_pinned() {
    let cases = [
        ("standard", Dialect::Standard),
        ("jsx", Dialect::Jsx),
        ("tsx", Dialect::Tsx),
        ("objective-c", Dialect::ObjectiveC),
        ("objc", Dialect::ObjectiveC),
        ("objective-cpp", Dialect::ObjectiveCpp),
        ("objective-c++", Dialect::ObjectiveCpp),
        ("objcpp", Dialect::ObjectiveCpp),
        ("gnu-c", Dialect::GnuC),
        ("gnuc", Dialect::GnuC),
        ("gnu-cpp", Dialect::GnuCpp),
        ("gnu-c++", Dialect::GnuCpp),
        ("gnucpp", Dialect::GnuCpp),
        ("cuda", Dialect::Cuda),
        ("posix-sh", Dialect::PosixSh),
        ("posix", Dialect::PosixSh),
        ("sh", Dialect::PosixSh),
        ("bash53", Dialect::Bash53),
        ("bash-5.3", Dialect::Bash53),
        ("bash", Dialect::Bash53),
        ("zsh", Dialect::Zsh),
        ("postgresql", Dialect::PostgreSql),
        ("postgres", Dialect::PostgreSql),
        ("pgsql", Dialect::PostgreSql),
        ("mysql", Dialect::MySql),
        ("sqlite", Dialect::Sqlite),
        ("t-sql", Dialect::TSql),
        ("tsql", Dialect::TSql),
        ("oracle", Dialect::Oracle),
        ("scss", Dialect::Scss),
        ("sass", Dialect::Sass),
        ("literate-haskell", Dialect::LiterateHaskell),
        ("literate-idris", Dialect::LiterateIdris),
        ("literate-agda", Dialect::LiterateAgda),
        ("agda-markdown", Dialect::AgdaMarkdown),
        ("idris-markdown", Dialect::IdrisMarkdown),
        ("agda-typst", Dialect::AgdaTypst),
        ("idris-typst", Dialect::IdrisTypst),
        ("agda-org", Dialect::AgdaOrg),
        ("idris-org", Dialect::IdrisOrg),
        ("idris-tex", Dialect::IdrisTex),
        ("idris-package", Dialect::IdrisPackage),
        ("agda-rst", Dialect::AgdaRst),
        ("agda-forester", Dialect::AgdaForester),
        ("cryptol-tex", Dialect::CryptolTex),
        ("cryptol-rst", Dialect::CryptolRst),
        ("cryptol-markdown", Dialect::CryptolMarkdown),
    ];
    for (text, expected) in cases {
        assert_eq!(Dialect::from_str(text), Ok(expected), "`{text}`");
    }
}

#[test]
fn dialect_parsing_folds_case_and_underscores() {
    assert_eq!(Dialect::from_str("Objective_C"), Ok(Dialect::ObjectiveC));
    assert_eq!(Dialect::from_str("GNU-CPP"), Ok(Dialect::GnuCpp));
    assert_eq!(Dialect::from_str("bash_5.3"), Ok(Dialect::Bash53));
    assert_eq!(Dialect::from_str("T_SQL"), Ok(Dialect::TSql));
}

#[test]
fn comment_kind_aliases_are_pinned() {
    let cases = [
        ("line", CommentKind::Line),
        ("block", CommentKind::Block),
        ("doc-line", CommentKind::DocLine),
        ("doc", CommentKind::DocLine),
        ("doc-block", CommentKind::DocBlock),
        ("directive", CommentKind::Directive),
        ("pragma", CommentKind::Directive),
        ("license", CommentKind::License),
        ("legal", CommentKind::License),
        ("html", CommentKind::HtmlComment),
        ("html-comment", CommentKind::HtmlComment),
        ("shebang", CommentKind::Shebang),
        ("encoding", CommentKind::Encoding),
        ("optimizer-hint", CommentKind::OptimizerHint),
        ("version-comment", CommentKind::VersionComment),
        ("load-bearing", CommentKind::LoadBearing),
        ("load_bearing", CommentKind::LoadBearing),
    ];
    for (text, expected) in cases {
        assert_eq!(CommentKind::from_str(text), Ok(expected), "`{text}`");
    }
}

#[test]
fn comment_kind_parsing_folds_case_and_underscores() {
    assert_eq!(
        CommentKind::from_str("DOC_BLOCK"),
        Ok(CommentKind::DocBlock)
    );
    assert_eq!(
        CommentKind::from_str("Optimizer_Hint"),
        Ok(CommentKind::OptimizerHint)
    );
    assert_eq!(
        CommentKind::from_str("HTML_COMMENT"),
        Ok(CommentKind::HtmlComment)
    );
}

#[test]
fn policy_and_layout_aliases_are_pinned() {
    assert_eq!(Policy::from_str("safe"), Ok(Policy::Standard));
    assert_eq!(Policy::from_str("legal"), Ok(Policy::Conservative));
    assert_eq!(Policy::from_str("all"), Ok(Policy::All));
    assert_eq!(Policy::from_str("SAFE"), Ok(Policy::Standard));
    assert_eq!(Layout::from_str("lines"), Ok(Layout::Lines));
    assert_eq!(Layout::from_str("columns"), Ok(Layout::Columns));
    assert_eq!(Layout::from_str("compact"), Ok(Layout::Compact));
    assert_eq!(Layout::from_str("Compact"), Ok(Layout::Compact));
    assert_eq!(Policy::Conservative.aliases(), ["legal"]);
    assert_eq!(Policy::Standard.aliases(), ["safe"]);
    assert!(Policy::All.aliases().is_empty());
    assert_eq!(Policy::Conservative.former_name(), Some("legal"));
    assert_eq!(Policy::Standard.former_name(), Some("safe"));
    assert_eq!(Policy::All.former_name(), None);
    assert!(Policy::None.aliases().is_empty());
    assert_eq!(Policy::None.former_name(), None);
    assert_eq!(
        Policy::ALL.map(Policy::as_str),
        ["none", "conservative", "standard", "all"]
    );
    assert_eq!(Policy::default(), Policy::Conservative);
    assert!(Layout::ALL.iter().all(|value| value.aliases().is_empty()));
}

#[test]
fn rejection_messages_are_unchanged() {
    assert_eq!(
        Language::from_str("unknown"),
        Err("unsupported language `unknown`".to_owned())
    );
    assert_eq!(
        Language::from_str("Klingon"),
        Err("unsupported language `Klingon`".to_owned())
    );
    assert_eq!(
        Dialect::from_str("mariadb"),
        Err("unknown dialect `mariadb`".to_owned())
    );
    assert_eq!(
        CommentKind::from_str("footnote"),
        Err("unknown comment kind `footnote`".to_owned())
    );
    assert_eq!(
        Policy::from_str("paranoid"),
        Err("unknown policy `paranoid`".to_owned())
    );
    assert_eq!(
        Layout::from_str("grid"),
        Err("unknown layout `grid`".to_owned())
    );
}

#[test]
fn disposition_display_is_human_readable() {
    assert_eq!(Disposition::Remove.to_string(), "remove");
    assert_eq!(
        Disposition::Keep {
            reason: "conservative policy".to_owned()
        }
        .to_string(),
        "keep (conservative policy)"
    );
}

#[test]
fn disposition_serde_shape_is_frozen() {
    assert_eq!(
        serde_json::to_value(Disposition::Remove).unwrap(),
        serde_json::json!({"action": "remove"})
    );
    assert_eq!(
        serde_json::to_value(Disposition::Keep {
            reason: "conservative policy".to_owned()
        })
        .unwrap(),
        serde_json::json!({"action": "keep", "reason": "conservative policy"})
    );
}

const KEEP_REASONS: [&str; 7] = [
    "kept by keep_kind",
    "kept by keep_regex",
    "required source preamble",
    "HTML comments are DOM-observable",
    "tool or language directive",
    "conservative policy",
    "structural in a YAML block scalar trail",
];

struct ReasonFixture {
    source: &'static [u8],
    language: Language,
    options: ScanOptions,
    comments: usize,
    index: usize,
    reason: &'static str,
}

#[test]
fn keep_reasons_are_observable_through_scan() {
    let cases = [
        ReasonFixture {
            source: b"// keep me\n",
            language: Language::Rust,
            options: ScanOptions {
                keep_kinds: vec![CommentKind::Line],
                ..Default::default()
            },
            comments: 1,
            index: 0,
            reason: "kept by keep_kind",
        },
        ReasonFixture {
            source: b"// keep me\n",
            language: Language::Rust,
            options: ScanOptions {
                keep_regex: vec!["keep me".into()],
                ..Default::default()
            },
            comments: 1,
            index: 0,
            reason: "kept by keep_regex",
        },
        ReasonFixture {
            source: b"#!/bin/sh\n",
            language: Language::Shell,
            options: ScanOptions::default(),
            comments: 1,
            index: 0,
            reason: "required source preamble",
        },
        ReasonFixture {
            source: b"<!-- note -->\n",
            language: Language::Html,
            options: ScanOptions::default(),
            comments: 1,
            index: 0,
            reason: "HTML comments are DOM-observable",
        },
        ReasonFixture {
            source: b"// rustfmt::skip\n",
            language: Language::Rust,
            options: ScanOptions::default(),
            comments: 1,
            index: 0,
            reason: "tool or language directive",
        },
        ReasonFixture {
            source: b"// Copyright 2026 Example\n",
            language: Language::Rust,
            options: ScanOptions {
                policy: Policy::Conservative,
                ..Default::default()
            },
            comments: 1,
            index: 0,
            reason: "conservative policy",
        },
        ReasonFixture {
            source: b"k: |\n  a\n# ends the block\n  # yamllint disable\nz: 1\n",
            language: Language::Yaml,
            options: ScanOptions::default(),
            comments: 2,
            index: 0,
            reason: "structural in a YAML block scalar trail",
        },
    ];
    let mut observed = BTreeSet::new();
    for case in cases {
        observed.insert(case.reason);
        let report = scan(case.source, case.language, case.options);
        assert_eq!(
            report.comments.len(),
            case.comments,
            "`{}` fixture found {:?}",
            case.reason,
            report.comments
        );
        assert_eq!(
            report.comments[case.index].disposition(),
            &Disposition::Keep {
                reason: case.reason.to_owned()
            },
            "`{}` fixture",
            case.reason
        );
        assert_eq!(
            report.comments[case.index].disposition().to_string(),
            format!("keep ({})", case.reason)
        );
    }
    assert_eq!(
        observed,
        BTreeSet::from(KEEP_REASONS),
        "the fixtures no longer exercise every frozen keep reason"
    );
}

#[test]
fn the_policy_table_is_what_a_scan_does() {
    for policy in Policy::ALL {
        for kind in CommentKind::ALL {
            let options = ScanOptions {
                policy,
                force_protected: true,
                ..Default::default()
            };
            let (source, language) = match kind {
                CommentKind::Line => ("let x = 1; // plain\n", Language::Rust),
                CommentKind::Block => ("let x = 1; /* block */\n", Language::Rust),
                CommentKind::DocLine => ("/// doc\nfn f() {}\n", Language::Rust),
                CommentKind::DocBlock => ("/** doc */\nfn f() {}\n", Language::Rust),
                CommentKind::Directive => ("// rustfmt::skip\n", Language::Rust),
                CommentKind::License => ("// SPDX-License-Identifier: MIT\n", Language::Rust),
                CommentKind::HtmlComment => ("<!-- note -->\n", Language::Html),
                CommentKind::Shebang => ("#!/bin/sh\n", Language::Shell),
                CommentKind::Encoding => ("# -*- coding: utf-8 -*-\n", Language::Python),
                CommentKind::OptimizerHint => {
                    ("select /*+ index(t) */ 1 from dual;\n", Language::Sql)
                }
                CommentKind::VersionComment => ("/*!40101 SET NAMES utf8 */\n", Language::Sql),
                CommentKind::LoadBearing => ("//go:build linux\n", Language::Go),
            };
            let report = scan(source.as_bytes(), language, options);
            let Some(comment) = report.comments.iter().find(|comment| comment.kind == kind) else {
                panic!("no `{kind}` in the fixture for it: {source:?}");
            };
            assert_eq!(
                !comment.action().removes(),
                policy.keeps(kind),
                "policy {policy} and kind {kind}: the table and the scan disagree"
            );
        }
    }
}

#[test]
fn every_kind_states_its_protection() {
    use ocomment_core::Protection;
    assert_eq!(Protection::None.reason(), None);
    assert_eq!(
        Protection::Preamble.reason(),
        Some("required source preamble")
    );
    assert_eq!(
        Protection::LoadBearing.reason(),
        Some("required by the language or its build")
    );
    for (kind, expected) in [
        (CommentKind::Line, Protection::None),
        (CommentKind::Block, Protection::None),
        (CommentKind::DocLine, Protection::None),
        (CommentKind::DocBlock, Protection::None),
        (CommentKind::Directive, Protection::None),
        (CommentKind::License, Protection::None),
        (CommentKind::HtmlComment, Protection::None),
        (CommentKind::Shebang, Protection::Preamble),
        (CommentKind::Encoding, Protection::Preamble),
        (CommentKind::OptimizerHint, Protection::LoadBearing),
        (CommentKind::VersionComment, Protection::LoadBearing),
        (CommentKind::LoadBearing, Protection::LoadBearing),
    ] {
        assert_eq!(kind.protection(), expected, "{kind}");
    }
}

#[test]
fn the_policy_that_keeps_a_set_while_taking_the_most_is_found() {
    assert_eq!(
        Policy::strongest_keeping(&[CommentKind::DocLine, CommentKind::License]),
        Some(Policy::Conservative),
        "only `conservative` keeps documentation, so it is the only answer"
    );
    assert_eq!(
        Policy::strongest_keeping(&[CommentKind::Directive]),
        Some(Policy::Standard)
    );
    assert_eq!(
        Policy::strongest_keeping(&[CommentKind::Line]),
        None,
        "no policy keeps an ordinary comment, and saying one does would be advice that fails"
    );
    for kind in CommentKind::ALL {
        assert_ne!(
            Policy::strongest_keeping(&[kind]),
            Some(Policy::None),
            "{kind}: `none` is not advice"
        );
    }
}
