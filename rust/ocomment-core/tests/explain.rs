//! The explanation API mirrors `disposition()` branch for branch.

use ocomment_core::{
    Action, Age, AllowRules, CommentKind, DispositionExplanation, DispositionPatterns, Language,
    Policy, ProtectedPattern, ProtectionTier, ScanOptions, StyleRule, StyleRules, Wrap,
    explain_comment, explain_comment_with, explain_disposition, explain_disposition_with, scan,
};
use std::collections::{BTreeMap, BTreeSet};

fn fixtures() -> Vec<(Language, &'static [u8])> {
    vec![
        (
            Language::Rust,
            b"// plain\n/* block */\n/// doc line\n/** doc block */\n// Copyright 2024 Example\n// rustfmt::skip\nlet n = 1; // ordinary, and beside code\n"
                .as_slice(),
        ),
        (
            Language::JavaScript,
            b"// eslint-disable-next-line\n/* ordinary */\n".as_slice(),
        ),
        (Language::Html, b"<!-- observable -->\n".as_slice()),
        (
            Language::Go,
            b"//go:build linux\n// +build linux\n\npackage main\n// ordinary\n".as_slice(),
        ),
        (Language::Shell, b"#!/bin/sh\n# ordinary\n".as_slice()),
        (
            Language::Python,
            b"# -*- coding: utf-8 -*-\n# ordinary\n".as_slice(),
        ),
        (
            Language::Sql,
            b"/*+ INDEX(t idx) */\n/*!40000 ALTER TABLE t */\n-- ordinary\n".as_slice(),
        ),
        (
            Language::Yaml,
            b"k: |\n  a\n# ends the block\n  # yamllint disable\nz: 1\n".as_slice(),
        ),
    ]
}

fn every_option_is_classified(options: ScanOptions) {
    let ScanOptions {
        policy: _,
        force_protected: _,
        keep_kinds: _,
        remove_kinds: _,
        keep_regex: _,
        remove_regex: _,
        allow: _,
        style: _,
        protected: _,
        dialect: _,
        force_invalid: _,
    } = options;
}

fn every_style_rule_is_classified(rules: StyleRules) {
    let StyleRules {
        wrap: _,
        space_after_marker: _,
        trailing_whitespace: _,
    } = rules;
}

fn every_allow_rule_is_classified(rules: AllowRules) {
    let AllowRules {
        tags: _,
        max_lines: _,
        max_doc_lines: _,
        trailing: _,
        expiry: _,
    } = rules;
}

fn option_variants() -> Vec<ScanOptions> {
    let mut variants = Vec::new();
    for policy in Policy::ALL {
        for force_protected in [false, true] {
            let base = ScanOptions {
                policy,
                force_protected,
                ..Default::default()
            };
            variants.push(base.clone());
            variants.push(ScanOptions {
                keep_kinds: vec![CommentKind::Line, CommentKind::HtmlComment],
                ..base.clone()
            });
            variants.push(ScanOptions {
                remove_kinds: vec![
                    CommentKind::License,
                    CommentKind::Directive,
                    CommentKind::Shebang,
                    CommentKind::Encoding,
                ],
                ..base.clone()
            });
            variants.push(ScanOptions {
                keep_regex: vec!["never".into(), "(?i)ordinary".into()],
                ..base.clone()
            });
            variants.push(ScanOptions {
                remove_regex: vec!["(?i)copyright".into(), "(?i)doc".into()],
                ..base.clone()
            });
            variants.push(ScanOptions {
                keep_regex: vec!["(?i)coding".into()],
                remove_regex: vec!["(?i)coding".into()],
                ..base.clone()
            });
            for allow in allow_variants() {
                variants.push(ScanOptions {
                    allow,
                    ..base.clone()
                });
            }
            for style in style_variants() {
                variants.push(ScanOptions {
                    style,
                    ..base.clone()
                });
            }
            variants.push(ScanOptions {
                protected: vec![
                    ProtectedPattern {
                        contains: "ordinary".into(),
                        reason: "read by our linter".into(),
                        tier: ProtectionTier::Tool,
                    },
                    ProtectedPattern {
                        contains: "Copyright".into(),
                        reason: "read by our build".into(),
                        tier: ProtectionTier::LoadBearing,
                    },
                ],
                ..base
            });
        }
    }
    for options in &variants {
        every_option_is_classified(options.clone());
        every_allow_rule_is_classified(options.allow.clone());
        every_style_rule_is_classified(options.style.clone());
    }
    variants
}

fn style_variants() -> Vec<StyleRules> {
    vec![
        StyleRules {
            space_after_marker: Some(true),
            ..Default::default()
        },
        StyleRules {
            trailing_whitespace: Some(false),
            ..Default::default()
        },
        StyleRules {
            wrap: Wrap::Sentence,
            ..Default::default()
        },
        StyleRules {
            wrap: Wrap::Sentence,
            space_after_marker: Some(true),
            trailing_whitespace: Some(false),
        },
        StyleRules {
            wrap: Wrap::Preserve,
            space_after_marker: Some(true),
            trailing_whitespace: Some(false),
        },
    ]
}

fn allow_variants() -> Vec<AllowRules> {
    vec![
        AllowRules {
            tags: vec!["ordinary".into(), "plain".into()],
            ..Default::default()
        },
        AllowRules {
            max_doc_lines: std::num::NonZeroUsize::new(1),
            ..Default::default()
        },
        AllowRules {
            max_lines: Some(1),
            ..Default::default()
        },
        AllowRules {
            trailing: Some(false),
            ..Default::default()
        },
        AllowRules {
            tags: vec!["ordinary".into(), "copyright".into()],
            max_lines: Some(2),
            trailing: Some(false),
            ..Default::default()
        },
        AllowRules {
            expiry: BTreeMap::from([("plain".to_owned(), Age::from_days(14))]),
            ..Default::default()
        },
    ]
}

fn explain(
    kind: CommentKind,
    raw: &str,
    language: Language,
    options: &ScanOptions,
) -> DispositionExplanation {
    explain_disposition(kind, raw.as_bytes(), language, options)
}

#[test]
fn the_precompiled_explanation_equals_the_convenience_wrapper() {
    for options in option_variants() {
        let patterns = DispositionPatterns::compile(&options).expect("the fixtures compile");
        for (language, source) in fixtures() {
            let report = scan(source, language, options.clone());
            for comment in &report.comments {
                let raw = &source[comment.span.start..comment.span.end];
                assert_eq!(
                    explain_disposition_with(&patterns, comment.kind, raw, language, &options),
                    explain_disposition(comment.kind, raw, language, &options),
                    "{language} {} `{}` under {options:?}",
                    comment.kind,
                    String::from_utf8_lossy(raw),
                );
                assert_eq!(
                    explain_comment_with(&patterns, comment, raw, language, &options),
                    explain_comment(comment, raw, language, &options),
                    "{language} {} `{}` under {options:?}",
                    comment.kind,
                    String::from_utf8_lossy(raw),
                );
            }
        }
    }
}

#[test]
fn an_unparseable_pattern_list_falls_back_the_same_way() {
    let options = ScanOptions {
        keep_regex: vec!["(".into()],
        ..ScanOptions::default()
    };
    assert!(DispositionPatterns::compile(&options).is_err());
    let raw = b"// ordinary".as_slice();
    assert_eq!(
        explain_disposition_with(
            &DispositionPatterns::empty(),
            CommentKind::Line,
            raw,
            Language::Rust,
            &options,
        ),
        explain_disposition(CommentKind::Line, raw, Language::Rust, &options),
    );
}

#[test]
fn every_kind_is_covered_by_a_fixture() {
    let mut seen = BTreeSet::new();
    for (language, source) in fixtures() {
        let report = scan(source, language, ScanOptions::default());
        assert!(report.valid, "{language} fixture must lex cleanly");
        for comment in &report.comments {
            seen.insert(comment.kind.as_str());
        }
    }
    let expected: BTreeSet<_> = CommentKind::ALL.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(seen, expected, "fixtures must exercise every comment kind");
}

#[test]
fn explanations_agree_with_the_scanner_over_the_whole_branch_table() {
    for options in option_variants() {
        for (language, source) in fixtures() {
            let report = scan(source, language, options.clone());
            for comment in &report.comments {
                let raw = &source[comment.span.start..comment.span.end];
                let explanation = explain_comment(comment, raw, language, &options);
                assert_eq!(
                    explanation.action(),
                    comment.disposition().action(),
                    "{language} {} `{}` under {options:?}: {explanation} contradicts {}",
                    comment.kind,
                    String::from_utf8_lossy(raw),
                    comment.disposition(),
                );
            }
        }
    }
}

#[test]
fn the_two_entry_points_agree_away_from_the_one_rule() {
    let mut from_the_file = BTreeSet::new();
    for options in option_variants() {
        for (language, source) in fixtures() {
            let report = scan(source, language, options.clone());
            for comment in &report.comments {
                let raw = &source[comment.span.start..comment.span.end];
                let scanned = explain_comment(comment, raw, language, &options);
                let bytes_alone = explain_disposition(comment.kind, raw, language, &options);
                match scanned {
                    DispositionExplanation::KeptStructural { language: named } => {
                        from_the_file.insert("structural");
                        assert_eq!(named, language);
                        assert_eq!(language, Language::Yaml);
                        assert!(
                            bytes_alone.action().removes(),
                            "the bytes alone would have removed it: {bytes_alone}"
                        );
                    }
                    DispositionExplanation::KeptByTag { .. } => {
                        from_the_file.insert("tag");
                        assert!(!comment.action().removes());
                    }
                    DispositionExplanation::RemovedAsTrailing => {
                        from_the_file.insert("trailing");
                        assert!(comment.action().removes());
                    }
                    DispositionExplanation::RemovedByLength { lines, limit } => {
                        from_the_file.insert("length");
                        assert!(comment.action().removes());
                        assert!(lines > limit, "{lines} lines is not over {limit}");
                    }
                    DispositionExplanation::RemovedAsExpired { .. } => {
                        panic!("a scan reached a verdict that needs a repository to reach")
                    }
                    other @ (DispositionExplanation::RewrittenByStyle { .. }
                    | DispositionExplanation::KeptByPolicy { .. }
                    | DispositionExplanation::KeptByKind(_)
                    | DispositionExplanation::KeptByRegex { .. }
                    | DispositionExplanation::ProtectedPreamble
                    | DispositionExplanation::KeptHtml
                    | DispositionExplanation::KeptLoadBearing { .. }
                    | DispositionExplanation::KeptDirective { .. }
                    | DispositionExplanation::KeptDocumentation { .. }
                    | DispositionExplanation::KeptLicense { .. }
                    | DispositionExplanation::RemovedByKind(_)
                    | DispositionExplanation::RemovedByRegex { .. }
                    | DispositionExplanation::RemovedByPolicy { .. }
                    | DispositionExplanation::RemovedByDefault { .. }) => assert_eq!(
                        other,
                        bytes_alone,
                        "{language} {} `{}` under {options:?}",
                        comment.kind,
                        String::from_utf8_lossy(raw),
                    ),
                }
            }
        }
    }
    assert_eq!(
        from_the_file,
        BTreeSet::from(["length", "structural", "tag", "trailing"]),
        "the fixtures no longer reach every rule the file decides"
    );
}

#[test]
fn a_structural_keep_names_the_block_scalar_under_it() {
    let source = b"k: |\n  a\n# ends the block\n\n  # KEEPME\nz: 1\n";
    let options = ScanOptions {
        policy: Policy::All,
        keep_regex: vec!["KEEPME".into()],
        ..Default::default()
    };
    let report = scan(source, Language::Yaml, options.clone());
    let comment = &report.comments[0];
    let explanation = explain_comment(
        comment,
        &source[comment.span.start..comment.span.end],
        Language::Yaml,
        &options,
    );
    assert_eq!(
        explanation,
        DispositionExplanation::KeptStructural {
            language: Language::Yaml
        }
    );
    assert_eq!(explanation.action(), Action::Keep);
    let sentence = explanation.to_string();
    assert!(sentence.starts_with("kept:"), "{sentence}");
    assert!(sentence.contains("block scalar"), "{sentence}");
    assert!(sentence.contains("yaml"), "{sentence}");
}

#[test]
fn an_invalid_regex_explains_the_same_way_the_scanner_scans() {
    let options = ScanOptions {
        keep_regex: vec!["(unclosed".into()],
        ..Default::default()
    };
    let source = b"// plain\n";
    let report = scan(source, Language::Rust, options.clone());
    assert!(!report.valid, "an invalid pattern is a scan error");
    let explanation = explain(CommentKind::Line, "// plain", Language::Rust, &options);
    assert_eq!(
        explanation,
        DispositionExplanation::RemovedByDefault {
            policy: Policy::Standard,
            kind: CommentKind::Line,
        }
    );
    assert_eq!(
        explanation.action().removes(),
        report.comments[0].action().removes(),
    );
}

#[test]
fn a_kept_kind_names_the_kind() {
    let options = ScanOptions {
        keep_kinds: vec![CommentKind::Block],
        ..Default::default()
    };
    let explanation = explain(
        CommentKind::Block,
        "/* keep me */",
        Language::Rust,
        &options,
    );
    assert_eq!(
        explanation,
        DispositionExplanation::KeptByKind(CommentKind::Block)
    );
    assert_eq!(explanation.action(), Action::Keep);
    let sentence = explanation.to_string();
    assert!(sentence.starts_with("kept:"), "{sentence}");
    assert!(sentence.contains("block"), "{sentence}");
}

#[test]
fn a_kept_regex_names_the_first_matching_pattern() {
    let options = ScanOptions {
        keep_regex: vec!["never".into(), "(?i)generated".into(), "gener".into()],
        ..Default::default()
    };
    let explanation = explain(
        CommentKind::Line,
        "// GENERATED by a tool",
        Language::Rust,
        &options,
    );
    assert_eq!(
        explanation,
        DispositionExplanation::KeptByRegex {
            index: 1,
            pattern: "(?i)generated".into(),
        }
    );
    let sentence = explanation.to_string();
    assert!(sentence.contains("(?i)generated"), "{sentence}");
    assert!(sentence.contains("keep_regex"), "{sentence}");
}

#[test]
fn a_removed_regex_names_the_first_matching_pattern() {
    let options = ScanOptions {
        remove_regex: vec!["nope".into(), "(?i)todo".into()],
        ..Default::default()
    };
    let explanation = explain(
        CommentKind::License,
        "// TODO: copyright 2024",
        Language::Rust,
        &options,
    );
    assert_eq!(
        explanation,
        DispositionExplanation::RemovedByRegex {
            index: 1,
            pattern: "(?i)todo".into(),
        }
    );
    assert_eq!(explanation.action(), Action::Remove);
    let sentence = explanation.to_string();
    assert!(sentence.starts_with("removed:"), "{sentence}");
    assert!(sentence.contains("(?i)todo"), "{sentence}");
    assert!(sentence.contains("remove_regex"), "{sentence}");
}

#[test]
fn a_removed_kind_names_the_kind() {
    let options = ScanOptions {
        remove_kinds: vec![CommentKind::DocLine],
        ..Default::default()
    };
    let explanation = explain(CommentKind::DocLine, "/// docs", Language::Rust, &options);
    assert_eq!(
        explanation,
        DispositionExplanation::RemovedByKind(CommentKind::DocLine)
    );
    assert!(explanation.to_string().contains("doc-line"));
}

#[test]
fn the_preamble_is_protected_until_it_is_forced() {
    let default = ScanOptions::default();
    assert_eq!(
        explain(CommentKind::Shebang, "#!/bin/sh", Language::Shell, &default),
        DispositionExplanation::ProtectedPreamble
    );
    assert_eq!(
        explain(
            CommentKind::Encoding,
            "# -*- coding: utf-8 -*-",
            Language::Python,
            &default
        ),
        DispositionExplanation::ProtectedPreamble
    );
    let forced = ScanOptions {
        force_protected: true,
        ..Default::default()
    };
    assert_eq!(
        explain(CommentKind::Shebang, "#!/bin/sh", Language::Shell, &forced),
        DispositionExplanation::RemovedByDefault {
            policy: Policy::Standard,
            kind: CommentKind::Shebang,
        }
    );
    let forced_all = ScanOptions {
        force_protected: true,
        policy: Policy::All,
        ..Default::default()
    };
    assert_eq!(
        explain(
            CommentKind::Shebang,
            "#!/bin/sh",
            Language::Shell,
            &forced_all
        ),
        DispositionExplanation::RemovedByPolicy {
            policy: Policy::All,
            kind: CommentKind::Shebang,
        }
    );
}

#[test]
fn a_keep_override_outranks_every_later_branch() {
    let options = ScanOptions {
        policy: Policy::All,
        force_protected: true,
        keep_kinds: vec![CommentKind::Shebang],
        remove_kinds: vec![CommentKind::Shebang],
        remove_regex: vec!["bin".into()],
        ..Default::default()
    };
    assert_eq!(
        explain(CommentKind::Shebang, "#!/bin/sh", Language::Shell, &options),
        DispositionExplanation::KeptByKind(CommentKind::Shebang)
    );
    let by_regex = ScanOptions {
        policy: Policy::All,
        keep_regex: vec!["(?i)license".into()],
        remove_kinds: vec![CommentKind::License],
        ..Default::default()
    };
    assert_eq!(
        explain(
            CommentKind::License,
            "// SPDX-License-Identifier: MIT",
            Language::Rust,
            &by_regex
        ),
        DispositionExplanation::KeptByRegex {
            index: 0,
            pattern: "(?i)license".into(),
        }
    );
}

#[test]
fn a_remove_override_outranks_the_policy_protections() {
    let options = ScanOptions {
        policy: Policy::Conservative,
        remove_kinds: vec![CommentKind::License, CommentKind::HtmlComment],
        ..Default::default()
    };
    assert_eq!(
        explain(
            CommentKind::License,
            "// Copyright 2024 Example",
            Language::Rust,
            &options
        ),
        DispositionExplanation::RemovedByKind(CommentKind::License)
    );
    assert_eq!(
        explain(
            CommentKind::HtmlComment,
            "<!-- observable -->",
            Language::Html,
            &options
        ),
        DispositionExplanation::RemovedByKind(CommentKind::HtmlComment)
    );
}

#[test]
fn policy_all_removes_what_the_other_policies_protect() {
    let options = ScanOptions {
        policy: Policy::All,
        ..Default::default()
    };
    for (kind, raw, language) in [
        (
            CommentKind::HtmlComment,
            "<!-- observable -->",
            Language::Html,
        ),
        (
            CommentKind::Directive,
            "// eslint-disable-next-line",
            Language::JavaScript,
        ),
        (
            CommentKind::License,
            "// Copyright 2024 Example",
            Language::Rust,
        ),
    ] {
        let explanation = explain(kind, raw, language, &options);
        assert_eq!(
            explanation,
            DispositionExplanation::RemovedByPolicy {
                policy: Policy::All,
                kind,
            },
            "{kind} under policy all"
        );
        assert!(explanation.to_string().contains("all"));
    }
}

#[test]
fn html_comments_are_kept_by_both_conservative_policies() {
    for policy in [Policy::Standard, Policy::Conservative] {
        let options = ScanOptions {
            policy,
            ..Default::default()
        };
        let explanation = explain(
            CommentKind::HtmlComment,
            "<!-- observable -->",
            Language::Html,
            &options,
        );
        assert_eq!(explanation, DispositionExplanation::KeptHtml);
        assert_eq!(explanation.action(), Action::Keep);
        assert!(explanation.to_string().contains("HTML"));
    }
}

#[test]
fn comments_that_keep_a_cgo_export_attached_are_not_import_preambles() {
    let source = b"package p\nimport \"C\"\n//export F\n// Keep the attachment.\nfunc F() {}\n";
    let options = ScanOptions::default();
    let report = scan(source, Language::Go, options.clone());
    assert_eq!(report.comments.len(), 2);
    for (comment, name) in report.comments.iter().zip(["cgo export", "cgo attachment"]) {
        let raw = &source[comment.span.start..comment.span.end];
        assert_eq!(
            explain_comment(comment, raw, Language::Go, &options),
            DispositionExplanation::KeptLoadBearing { name: Some(name) }
        );
    }
}

#[test]
fn proof_protection_names_the_reason_in_context() {
    let options = ScanOptions {
        policy: Policy::All,
        ..Default::default()
    };
    for (lang, source, name) in [
        (
            Language::Go,
            "package p\n// int f(void);\nimport \"C\"\n",
            "cgo attachment",
        ),
        (
            Language::Go,
            "package p\nimport \"C\"\n//export F\nfunc F() {}\n",
            "cgo export",
        ),
        (
            Language::Lean,
            "/-- info: 2 -/\n#guard_msgs in\n#eval 2\n",
            "#guard_msgs",
        ),
        (Language::Lean, "-- RUN: lean %s", "proof test"),
        (Language::Agda, "{-# OPTIONS --safe #-}", "{-#"),
        (Language::Tla, "(* --algorithm Example *)", "PlusCal"),
        (Language::Tla, "\\* BEGIN TRANSLATION", "TLA+ translation"),
        (Language::Smtlib, "; EXPECT: sat", "SMT-LIB test"),
        (Language::Ada, "--# global in A;", "SPARK"),
        (Language::Ada, "--% node.kind_name", "Libadalang test"),
        (
            Language::Systemverilog,
            "// synopsys full_case",
            "synthesis",
        ),
        (
            Language::Systemverilog,
            "/*verilator lint_on WIDTH*/",
            "synthesis",
        ),
        (Language::Abella, "%:case-1: body", "Abella clause"),
        (Language::Bmethod, "/*@label x */", "ProB pragma"),
        (Language::Vhdl, "-- pragma translate on", "synthesis"),
        (Language::Vhdl, "-- psl assert always\n--   ready;", "PSL"),
        (Language::Vhdl, "-- vunit: run_all_in_same_sim", "VUnit"),
        (Language::Dimacs, "c ind 3 4 0", "independent support"),
        (Language::Dimacs, "c p show 2 0", "model counting"),
        (Language::Dimacs, "c t pmc", "model counting"),
        (
            Language::Dockerfile,
            "# syntax=docker/dockerfile:1",
            "syntax=",
        ),
        (Language::Dockerfile, "# ESCAPE = \\", "escape="),
        (Language::Dockerfile, "# check=skip=all", "check="),
        (
            Language::Starlark,
            "# gazelle:prefix example.test/repo",
            "gazelle:",
        ),
        (
            Language::Rego,
            "# METADATA\n# title: Hello\npackage test",
            "Rego metadata",
        ),
        (
            Language::Powershell,
            "# text\nWrite-Output 1\n# SIG # Begin signature block\n# ZGF0YQ==\n# SIG # End signature block\n",
            "PowerShell signature",
        ),
        (
            Language::Fish,
            "echo ok \\\n# continued\n| string trim\n",
            "fish line continuation",
        ),
        (
            Language::Makefile,
            "X := value\\\\# path\n",
            "Makefile backslash pair",
        ),
        (Language::Xml, "<!--[if IE]-->", "XML conditional"),
        (
            Language::Xml,
            "<x>]]<!-- keep -->></x>\n",
            "XML text boundary",
        ),
        (Language::Jinja, "{#- trim -#}", "Jinja whitespace control"),
        (
            Language::Gotemplate,
            "{{- /* trim */ -}}",
            "Go template whitespace control",
        ),
    ] {
        let input = source.as_bytes();
        let report = scan(input, lang, options.clone());
        let count = if matches!(name, "PSL" | "Rego metadata" | "PowerShell signature") {
            2
        } else {
            1
        };
        assert_eq!(report.comments.len(), count, "{source}");
        for comment in &report.comments {
            let raw = &input[comment.span.start..comment.span.end];
            assert_eq!(
                explain_comment(comment, raw, lang, &options),
                DispositionExplanation::KeptLoadBearing { name: Some(name) },
                "{source}"
            );
        }
    }
}

#[test]
fn a_kept_directive_names_the_matched_directive() {
    for (raw, language, name) in [
        (
            "// eslint-disable-next-line",
            Language::JavaScript,
            Some("eslint"),
        ),
        ("//go:generate stringer", Language::Go, Some("go:")),
        ("// rustfmt::skip", Language::Rust, Some("rustfmt::")),
        (
            "/// <reference path=\"./x.d.ts\" />",
            Language::TypeScript,
            Some("///"),
        ),
    ] {
        let explanation = explain(
            CommentKind::Directive,
            raw,
            language,
            &ScanOptions::default(),
        );
        assert_eq!(
            explanation,
            DispositionExplanation::KeptDirective {
                kind: CommentKind::Directive,
                name,
            },
            "{raw}"
        );
        let sentence = explanation.to_string();
        assert!(sentence.contains("directive"), "{sentence}");
        assert!(sentence.contains(name.expect("named")), "{sentence}");
    }
}

#[test]
fn the_sql_comments_the_server_reads_are_out_of_reach_of_every_policy() {
    for (kind, raw) in [
        (CommentKind::OptimizerHint, "/*+ INDEX(t idx) */"),
        (CommentKind::VersionComment, "/*!40000 ALTER TABLE t */"),
    ] {
        for policy in Policy::ALL {
            let options = ScanOptions {
                policy,
                ..Default::default()
            };
            let explanation = explain(kind, raw, Language::Sql, &options);
            assert_eq!(
                explanation,
                DispositionExplanation::KeptLoadBearing { name: None },
                "{raw} under policy {policy}"
            );
            assert_eq!(explanation.action(), Action::Keep, "{raw} under {policy}");
            let sentence = explanation.to_string();
            assert!(sentence.contains("language or its build"), "{sentence}");
        }
    }
    for (kind, raw) in [
        (CommentKind::OptimizerHint, "/*+ INDEX(t idx) */"),
        (CommentKind::VersionComment, "/*!40000 ALTER TABLE t */"),
    ] {
        let forced = ScanOptions {
            policy: Policy::All,
            force_protected: true,
            ..Default::default()
        };
        let explanation = explain(kind, raw, Language::Sql, &forced);
        assert_eq!(
            explanation,
            DispositionExplanation::RemovedByPolicy {
                policy: Policy::All,
                kind,
            },
            "{raw} with --force-protected"
        );
    }
}

#[test]
fn a_license_is_kept_only_by_the_conservative_policy_and_names_its_marker() {
    let legal = ScanOptions {
        policy: Policy::Conservative,
        ..Default::default()
    };
    for (raw, marker) in [
        ("// Copyright 2024 Example", Some("copyright")),
        (
            "// SPDX-License-Identifier: MIT",
            Some("spdx-license-identifier"),
        ),
        ("/* All Rights Reserved */", Some("all rights reserved")),
    ] {
        let explanation = explain(CommentKind::License, raw, Language::Rust, &legal);
        assert_eq!(
            explanation,
            DispositionExplanation::KeptLicense { marker },
            "{raw}"
        );
        let sentence = explanation.to_string();
        assert!(sentence.contains(marker.expect("named")), "{sentence}");
    }
    let safe = ScanOptions::default();
    let explanation = explain(
        CommentKind::License,
        "// Copyright 2024 Example",
        Language::Rust,
        &safe,
    );
    assert_eq!(
        explanation,
        DispositionExplanation::RemovedByDefault {
            policy: Policy::Standard,
            kind: CommentKind::License,
        }
    );
    assert!(explanation.to_string().contains("standard"));
}

#[test]
fn ordinary_comments_fall_through_to_the_policy_default() {
    for policy in [Policy::Standard, Policy::Conservative] {
        let options = ScanOptions {
            policy,
            ..Default::default()
        };
        for (kind, raw) in [
            (CommentKind::Line, "// plain"),
            (CommentKind::Block, "/* block */"),
        ] {
            let explanation = explain(kind, raw, Language::Rust, &options);
            assert_eq!(
                explanation,
                DispositionExplanation::RemovedByDefault { policy, kind },
                "{kind} under policy {policy}"
            );
            assert_eq!(explanation.action(), Action::Remove);
        }
    }
}

#[test]
fn documentation_is_kept_by_the_conservative_policy_and_taken_by_the_standard_one() {
    for (kind, raw) in [
        (CommentKind::DocLine, "/// doc line"),
        (CommentKind::DocBlock, "/** doc block */"),
    ] {
        let conservative = explain(
            kind,
            raw,
            Language::Rust,
            &ScanOptions {
                policy: Policy::Conservative,
                ..Default::default()
            },
        );
        assert_eq!(
            conservative,
            DispositionExplanation::KeptDocumentation { kind },
            "{kind} under the default policy"
        );
        assert_eq!(conservative.action(), Action::Keep);
        assert!(
            conservative.to_string().contains("documentation"),
            "{conservative}"
        );

        let standard = explain(
            kind,
            raw,
            Language::Rust,
            &ScanOptions {
                policy: Policy::Standard,
                ..Default::default()
            },
        );
        assert_eq!(
            standard,
            DispositionExplanation::RemovedByDefault {
                policy: Policy::Standard,
                kind,
            },
            "{kind} under policy standard"
        );
    }
}

#[test]
fn the_action_helper_is_the_inverse_of_a_removal() {
    assert!(Action::Remove.removes());
    assert!(!Action::Keep.removes());
    assert_eq!(Action::Keep.as_str(), "keep");
    assert_eq!(Action::Remove.as_str(), "remove");
    assert_eq!(Action::Keep.to_string(), "keep");
    assert_eq!(Action::Remove.to_string(), "remove");
}

#[test]
fn explaining_a_report_leaves_the_report_alone() {
    let options = ScanOptions {
        policy: Policy::Conservative,
        keep_regex: vec!["(?i)ordinary".into()],
        ..Default::default()
    };
    for (language, source) in fixtures() {
        let before = scan(source, language, options.clone());
        for comment in &before.comments {
            let raw = &source[comment.span.start..comment.span.end];
            let _ = explain_disposition(comment.kind, raw, language, &options).to_string();
        }
        let after = scan(source, language, options.clone());
        assert_eq!(before, after, "{language} scan output must be untouched");
    }
}

#[test]
fn a_deadline_is_not_this_crates_to_reach() {
    let options = ScanOptions {
        policy: Policy::Conservative,
        allow: AllowRules {
            expiry: BTreeMap::from([("TODO".to_owned(), Age::from_days(14))]),
            ..Default::default()
        },
        ..Default::default()
    };
    let source = b"// TODO: a promise\nfn a() {}\n";
    let report = scan(source, Language::Rust, options.clone());
    let comment = &report.comments[0];
    assert!(!comment.action().removes(), "the scan took it back");
    let explanation = explain_comment(
        comment,
        &source[comment.span.start..comment.span.end],
        Language::Rust,
        &options,
    );
    assert_eq!(
        explanation,
        DispositionExplanation::KeptByTag {
            tag: "TODO".to_owned()
        }
    );
}

#[test]
fn an_age_reads_the_units_a_commit_date_can_answer() {
    assert_eq!("14d".parse::<Age>(), Ok(Age::from_days(14)));
    assert_eq!("2w".parse::<Age>(), Ok(Age::from_days(14)));
    assert_eq!("0d".parse::<Age>(), Ok(Age::ZERO));
    assert_eq!("30".parse::<Age>(), Ok(Age::from_days(30)));
    assert_eq!(Age::from_days(14).to_string(), "14d");
    assert!("12h".parse::<Age>().is_err());
    assert!("1m".parse::<Age>().is_err());
    assert!("soon".parse::<Age>().is_err());
}

fn shown_by(verdict: &DispositionExplanation) -> Vec<String> {
    match verdict {
        DispositionExplanation::KeptByKind(kind) => vec![kind.to_string()],
        DispositionExplanation::RemovedByKind(kind) => vec![kind.to_string()],
        DispositionExplanation::KeptByRegex { index, pattern } => {
            vec![index.to_string(), pattern.clone()]
        }
        DispositionExplanation::RemovedByRegex { index, pattern } => {
            vec![index.to_string(), pattern.clone()]
        }
        DispositionExplanation::ProtectedPreamble
        | DispositionExplanation::KeptHtml
        | DispositionExplanation::RemovedAsTrailing => Vec::new(),
        DispositionExplanation::KeptLoadBearing { name } => {
            name.map(str::to_owned).into_iter().collect()
        }
        DispositionExplanation::KeptLicense { marker } => {
            marker.map(str::to_owned).into_iter().collect()
        }
        DispositionExplanation::KeptDirective { kind: _, name } => {
            name.map(str::to_owned).into_iter().collect()
        }
        DispositionExplanation::KeptDocumentation { kind } => vec![kind.to_string()],
        DispositionExplanation::RemovedByPolicy { policy, kind: _ } => {
            vec![policy.to_string()]
        }
        DispositionExplanation::RemovedByDefault { policy, kind: _ } => {
            vec![policy.to_string()]
        }
        DispositionExplanation::KeptByPolicy { policy, kind: _ } => {
            vec![policy.to_string()]
        }
        DispositionExplanation::KeptByTag { tag } => vec![tag.clone()],
        DispositionExplanation::RemovedAsExpired { tag, age, limit } => {
            vec![tag.clone(), age.to_string(), limit.to_string()]
        }
        DispositionExplanation::RemovedByLength { lines, limit } => {
            vec![lines.to_string(), limit.to_string()]
        }
        DispositionExplanation::KeptStructural { language } => vec![language.to_string()],
        DispositionExplanation::RewrittenByStyle { rule } => {
            vec![rule.detail().to_owned()]
        }
    }
}

fn every_verdict() -> Vec<DispositionExplanation> {
    vec![
        DispositionExplanation::KeptByKind(CommentKind::Block),
        DispositionExplanation::RemovedByKind(CommentKind::Line),
        DispositionExplanation::KeptByRegex {
            index: 3,
            pattern: "^keep-me".to_owned(),
        },
        DispositionExplanation::RemovedByRegex {
            index: 4,
            pattern: "^drop-me".to_owned(),
        },
        DispositionExplanation::ProtectedPreamble,
        DispositionExplanation::KeptHtml,
        DispositionExplanation::RemovedAsTrailing,
        DispositionExplanation::KeptLoadBearing { name: Some("go:") },
        DispositionExplanation::KeptLoadBearing { name: None },
        DispositionExplanation::KeptLicense {
            marker: Some("SPDX-License-Identifier"),
        },
        DispositionExplanation::KeptLicense { marker: None },
        DispositionExplanation::KeptDirective {
            kind: CommentKind::Line,
            name: Some("rubocop:"),
        },
        DispositionExplanation::KeptDocumentation {
            kind: CommentKind::DocBlock,
        },
        DispositionExplanation::RemovedByPolicy {
            policy: Policy::All,
            kind: CommentKind::License,
        },
        DispositionExplanation::RemovedByDefault {
            policy: Policy::Conservative,
            kind: CommentKind::Line,
        },
        DispositionExplanation::KeptByTag {
            tag: "SAFETY".to_owned(),
        },
        DispositionExplanation::RemovedAsExpired {
            tag: "TODO".to_owned(),
            age: Age::from_days(40),
            limit: Age::from_days(30),
        },
        DispositionExplanation::RemovedByLength { lines: 9, limit: 8 },
        DispositionExplanation::KeptStructural {
            language: Language::Yaml,
        },
        DispositionExplanation::KeptByPolicy {
            policy: Policy::None,
            kind: CommentKind::Line,
        },
        DispositionExplanation::RewrittenByStyle {
            rule: StyleRule::SpaceAfterMarker,
        },
        DispositionExplanation::RewrittenByStyle {
            rule: StyleRule::TrailingWhitespace,
        },
    ]
}

#[test]
fn every_field_a_verdict_carries_reaches_the_reader() {
    for verdict in every_verdict() {
        let sentence = verdict.to_string();
        for expected in shown_by(&verdict) {
            assert!(
                sentence.contains(&expected),
                "`{verdict:?}` carries {expected:?} and its sentence does not say it: {sentence}"
            );
        }
    }
}

#[test]
fn a_policy_removal_does_not_say_the_same_thing_about_every_kind() {
    for build in [
        (|kind| DispositionExplanation::RemovedByDefault {
            policy: Policy::Standard,
            kind,
        }) as fn(CommentKind) -> DispositionExplanation,
        |kind| DispositionExplanation::RemovedByPolicy {
            policy: Policy::All,
            kind,
        },
    ] {
        let sentences: BTreeSet<String> = CommentKind::ALL
            .into_iter()
            .map(|kind| build(kind).to_string())
            .collect();
        assert!(
            sentences.len() > 1,
            "a policy removal says the same thing about every kind: {sentences:?}"
        );
        assert_ne!(
            build(CommentKind::License).to_string(),
            build(CommentKind::Line).to_string(),
            "a licence removed by policy is reported the way an ordinary comment is"
        );
    }
}

fn check_spacing(language: Language, source: &[u8], expected: Action) {
    let options = ScanOptions {
        policy: Policy::None,
        style: StyleRules {
            space_after_marker: Some(true),
            trailing_whitespace: Some(false),
            ..Default::default()
        },
        ..Default::default()
    };
    let patterns = DispositionPatterns::compile(&options).unwrap();
    let report = scan(source, language, options.clone());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    let comment = &report.comments[0];
    let raw = &source[comment.span.start..comment.span.end];
    assert_eq!(comment.action(), expected);
    assert_eq!(
        explain_comment(comment, raw, language, &options).action(),
        expected
    );
    assert_eq!(
        explain_comment_with(&patterns, comment, raw, language, &options).action(),
        expected
    );
    if language != Language::Markdown {
        assert_eq!(
            explain_disposition(comment.kind, raw, language, &options).action(),
            expected
        );
    }
}

#[test]
fn haskell_explanations_respect_block_layout() {
    check_spacing(Language::Haskell, b"{-notes-}\n", Action::Keep);
}

#[test]
fn haskell_explanations_respect_markdown_fences() {
    check_spacing(
        Language::Markdown,
        b"~~~haskell\n--notes  \n~~~\n",
        Action::Keep,
    );
}

#[test]
fn haskell_explanations_keep_ordinary_line_rewrites() {
    check_spacing(Language::Haskell, b"--notes  \n", Action::Rewrite);
}

#[test]
fn lean_spacing_explanations_match_layout_and_fence_decisions() {
    check_spacing(Language::Lean, b"/-notes-/\n", Action::Keep);
    check_spacing(Language::Markdown, b"~~~lean\n--notes\n~~~\n", Action::Keep);
    check_spacing(Language::Lean, b"--notes\n", Action::Rewrite);
}

#[test]
fn haskell_explanations_name_nested_line_markers() {
    for (raw, name) in [
        ("{-\n#line 32 \"A.hs\"\n-}", "#line"),
        ("{-\n# 9 \"B.hs\"\n-}", "#"),
        ("{-\n#123\n-}", "#"),
    ] {
        assert_eq!(
            explain(
                CommentKind::LoadBearing,
                raw,
                Language::Haskell,
                &ScanOptions::default(),
            ),
            DispositionExplanation::KeptLoadBearing { name: Some(name) }
        );
    }
}
