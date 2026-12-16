//! Per-language and per-dialect lexing, one test per lexical hazard.

use ocomment_core::{
    ByteSpan, CommentKind, Dialect, Disposition, Language, Layout, Policy, ScanOptions,
    TransformOptions, detect_language, scan, transform,
};
use std::path::Path;

fn options(dialect: Dialect) -> ScanOptions {
    ScanOptions {
        dialect,
        ..Default::default()
    }
}

fn removable(report: &ocomment_core::ScanReport) -> usize {
    report
        .comments
        .iter()
        .filter(|comment| comment.action().removes())
        .count()
}

#[test]
fn rust_nested_comments_raw_strings_and_directives() {
    let source = br##"r#"// not a comment"# /* outer /* inner */ end */
// rustfmt::skip
/// documentation
"##;
    let report = scan(source, Language::Rust, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 3);
    assert_eq!(report.comments[0].kind, CommentKind::Block);
    assert_eq!(report.comments[1].kind, CommentKind::Directive);
    assert_eq!(report.comments[2].kind, CommentKind::DocLine);
    assert_eq!(removable(&report), 2);
}

#[test]
fn rust_raw_c_strings_hide_comment_delimiters() {
    let source = b"cr#\"inner \" // opaque\"#; // remove\n";
    let report = scan(source, Language::Rust, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        source.len() - b"// remove\n".len()
    );
}

#[test]
fn rust_string_literals_may_span_lines() {
    let source = b"const HELP: &str = \"first\n// opaque\nlast\"; // remove\n";
    let report = scan(source, Language::Rust, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        source.len() - b"// remove\n".len()
    );
}

#[test]
fn rust_string_literals_must_still_terminate() {
    let source = b"const HELP: &str = \"first\n// opaque\n";
    let report = scan(source, Language::Rust, ScanOptions::default());
    assert!(!report.valid);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unterminated-string")
    );
    assert!(report.comments.is_empty());
}

#[test]
fn ocaml_nested_comments_and_quoted_strings() {
    let source = br#"{tag| (* string *) |tag} (* outer "*)" (* inner *) *)"#;
    let report = scan(source, Language::Ocaml, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(report.comments[0].span.start, 25);
}

#[test]
fn ocaml_quoted_strings_are_opaque_inside_comments_and_must_terminate() {
    let source = br"(* outer {tag| *) opaque |tag} end *)";
    let report = scan(source, Language::Ocaml, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, source.len()));

    let invalid = scan(
        br"{tag| unterminated (* opaque *)",
        Language::Ocaml,
        ScanOptions::default(),
    );
    assert!(!invalid.valid);
    assert!(invalid.comments.is_empty());
}

#[test]
fn ocaml_quoted_string_identifiers_have_no_artificial_length_limit() {
    let identifier = "a".repeat(80);
    let source = format!("{{{identifier}|(* opaque *)|{identifier}}} (* remove *)");
    let report = scan(source.as_bytes(), Language::Ocaml, ScanOptions::default());

    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        &source.as_bytes()[report.comments[0].span.start..report.comments[0].span.end],
        b"(* remove *)"
    );
}

#[test]
fn c_line_splicing_is_applied_before_comment_lexing() {
    let source = b"int x; /\\\n/ comment\\\ncontinued\nint y;";
    let report = scan(source, Language::C, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        &source[report.comments[0].span.start..report.comments[0].span.end],
        b"/\\\n/ comment\\\ncontinued"
    );
    let trailing = b"// trailing\\\n";
    let result = transform(trailing, Language::C, TransformOptions::default());
    assert_eq!(result.output, b"\n");
}

#[test]
fn cpp_raw_strings_hide_delimiters_and_invalid_raw_strings_stop_fix() {
    let valid = br###"R"tag(/* not */ // no)tag" // yes"###;
    assert_eq!(
        scan(valid, Language::Cpp, ScanOptions::default())
            .comments
            .len(),
        1
    );
    let invalid = br#"R"tag(unterminated /* still string */"#;
    let result = transform(invalid, Language::Cpp, TransformOptions::default());
    assert!(!result.report.valid);
    assert!(result.edits.is_empty());
}

#[test]
fn go_rechecks_the_preamble_when_the_import_path_changes() {
    use ocomment_core::{DocumentChange, IncrementalDocument};

    for prefix in [
        "package p\n// int f();\nimport\n/* bridge */\n\"",
        "package p\n// int f();\nimport (\n\"",
        "package p\nimport (\n// int f();\n\"",
    ] {
        let suffix = if prefix.contains("import (") {
            "\"\n)\n"
        } else {
            "\"\n"
        };
        let new = |path: &str, version| {
            IncrementalDocument::new(
                format!("{prefix}{path}{suffix}").into_bytes(),
                Language::Go,
                ScanOptions::default(),
                version,
            )
        };
        let mut document = new("fmt", 1);
        for (version, old, path, kind) in [
            (2, "fmt", "C", CommentKind::LoadBearing),
            (3, "C", "fmt", CommentKind::Line),
        ] {
            document
                .apply_changes(
                    &[DocumentChange {
                        span: ByteSpan::new(prefix.len(), prefix.len() + old.len()),
                        replacement: path.as_bytes().to_vec(),
                    }],
                    version,
                )
                .unwrap();
            let full = new(path, version);
            assert_eq!(full.report().comments[0].kind, kind);
            assert_eq!(document.report(), full.report(), "{prefix} at {version}");
            assert_eq!(document.safe_checkpoints(), full.safe_checkpoints());
        }
    }
}

#[test]
fn go_rechecks_export_markers_when_the_function_loses_its_comment_group() {
    use ocomment_core::{DocumentChange, IncrementalDocument};

    let prefix = "package p\nimport \"C\"\n//export F\n// Details.\n";
    let full = |gap: &str, version| {
        IncrementalDocument::new(
            format!("{prefix}{gap}func F() {{}}\n").into_bytes(),
            Language::Go,
            ScanOptions::default(),
            version,
        )
    };
    let mut document = full("\n", 1);
    for (version, old, gap, kind) in [
        (2, "\n", "", CommentKind::LoadBearing),
        (3, "", "\n", CommentKind::Line),
    ] {
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(prefix.len(), prefix.len() + old.len()),
                    replacement: gap.as_bytes().to_vec(),
                }],
                version,
            )
            .unwrap();
        let expected = full(gap, version);
        assert_eq!(expected.report().comments.len(), 2);
        for comment in &expected.report().comments {
            assert_eq!(comment.kind, kind);
        }
        assert_eq!(document.report(), expected.report());
        assert_eq!(document.safe_checkpoints(), expected.safe_checkpoints());
    }
}

#[test]
fn go_build_and_compiler_directives_are_protected() {
    let source = b"//go:build linux\n// +build linux\n//line generated.go:1\n// ordinary\n";
    let report = scan(source, Language::Go, ScanOptions::default());
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| comment.kind)
            .collect::<Vec<_>>(),
        vec![
            CommentKind::LoadBearing,
            CommentKind::LoadBearing,
            CommentKind::Directive,
            CommentKind::Line,
        ]
    );
    assert_eq!(removable(&report), 1);
    let stripped = scan(
        source,
        Language::Go,
        ScanOptions {
            policy: Policy::All,
            ..ScanOptions::default()
        },
    );
    assert_eq!(
        stripped
            .comments
            .iter()
            .filter(|comment| !comment.action().removes())
            .count(),
        2,
        "--policy all took a build constraint: {:?}",
        stripped.comments
    );
}

#[test]
fn a_spaced_line_is_prose_rather_than_the_go_line_directive() {
    let source = b"//line generated.go:1\n// line the user put it on, which is a sentence\n";
    let report = scan(source, Language::Go, ScanOptions::default());
    assert_eq!(
        report
            .comments
            .iter()
            .filter(|comment| comment.kind == CommentKind::Directive)
            .count(),
        1
    );
    assert_eq!(removable(&report), 1);
}

#[test]
fn a_spaced_go_colon_is_prose_rather_than_a_compiler_directive() {
    let source = b"//go:build linux\n// go:generate is what this line is about\n";
    let report = scan(source, Language::Go, ScanOptions::default());
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| comment.kind)
            .collect::<Vec<_>>(),
        vec![CommentKind::LoadBearing, CommentKind::Line]
    );
    assert_eq!(removable(&report), 1);
}

#[test]
fn java_unicode_escapes_obey_backslash_eligibility() {
    let escaped_comment = br"int x; \u002f\u002f comment\u000aint y;";
    let report = scan(escaped_comment, Language::Java, ScanOptions::default());
    assert_eq!(report.comments.len(), 1);
    let ineligible = br#"String s = "\\u002f\\u002f not";"#;
    let report = scan(ineligible, Language::Java, ScanOptions::default());
    assert!(report.comments.is_empty());

    let surrogates = scan(
        br#"String s = "\uD83D\uDE00 // opaque"; // remove"#,
        Language::Java,
        ScanOptions::default(),
    );
    assert!(surrogates.valid);
    assert_eq!(surrogates.comments.len(), 1);

    let invalid = transform(
        br"int x = 1; \u00G0 // known",
        Language::Java,
        TransformOptions::default(),
    );
    assert!(!invalid.report.valid);
    assert_eq!(invalid.report.comments.len(), 1);
    assert!(invalid.edits.is_empty());
}

#[test]
fn java_reads_only_its_own_two_documentation_markers() {
    let source = b"/// javadoc\n//! plain\n/** javadoc */\n/*! plain */\nclass A {}\n";
    let report = scan(source, Language::Java, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| comment.kind)
            .collect::<Vec<_>>(),
        vec![
            CommentKind::DocLine,
            CommentKind::Line,
            CommentKind::DocBlock,
            CommentKind::Block,
        ]
    );
    let doxygen = scan(source, Language::Cpp, ScanOptions::default());
    assert_eq!(
        doxygen
            .comments
            .iter()
            .map(|comment| comment.kind)
            .collect::<Vec<_>>(),
        vec![
            CommentKind::DocLine,
            CommentKind::DocLine,
            CommentKind::DocBlock,
            CommentKind::DocBlock,
        ]
    );
}

#[test]
fn java_text_block_ignores_an_escaped_closing_delimiter() {
    let source = b"String s = \"\"\"\n\\\"\"\" // opaque\nend\n\"\"\"; // remove\n";
    let report = scan(source, Language::Java, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        source.len() - b"// remove\n".len()
    );
}

#[test]
fn an_unterminated_python_string_is_reported_from_its_prefix() {
    let spans = |source: &[u8]| {
        scan(source, Language::Python, ScanOptions::default())
            .diagnostics
            .into_iter()
            .map(|item| (item.code, item.span))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        spans(br#"r""#),
        vec![("unterminated-string".to_owned(), ByteSpan::new(0, 2))]
    );
    assert_eq!(
        spans(br#"rb""#),
        vec![("unterminated-string".to_owned(), ByteSpan::new(0, 3))]
    );
    assert_eq!(
        spans(b"x = r\"abc\n"),
        vec![("unterminated-string".to_owned(), ByteSpan::new(4, 9))]
    );
    assert_eq!(
        spans(br#"r""""#),
        vec![("unterminated-string".to_owned(), ByteSpan::new(0, 4))]
    );
    assert_eq!(
        spans(br#"rf"{"#),
        vec![
            (
                "unterminated-fstring-expression".to_owned(),
                ByteSpan::new(4, 4)
            ),
            ("unterminated-string".to_owned(), ByteSpan::new(0, 4)),
        ]
    );
    assert_eq!(
        spans(br#"""#),
        vec![("unterminated-string".to_owned(), ByteSpan::new(0, 1))]
    );
}

#[test]
fn javascript_regex_templates_hashbang_and_jsx_have_distinct_goals() {
    let javascript = br#"#!/usr/bin/env node
const r = /\/\/* not a comment/;
const t = `literal // no ${1 /* yes */}`;
// yes
"#;
    let report = scan(javascript, Language::JavaScript, ScanOptions::default());
    assert_eq!(report.comments.len(), 3);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert_eq!(removable(&report), 2);

    let jsx = br#"const view = <div url="http://example.test">text // not {1 /* yes */}<span /></div>; // yes"#;
    let report = scan(jsx, Language::JavaScript, options(Dialect::Jsx));
    assert!(report.valid);
    assert_eq!(report.comments.len(), 2);

    let after_control_parenthesis =
        br"if (ready) /https?:\/\/example\.test/.test(value); // remove";
    let report = scan(
        after_control_parenthesis,
        Language::JavaScript,
        ScanOptions::default(),
    );
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);

    let object_division_and_block_regex =
        b"const ratio = {} / 2; // remove\nif (ready) {} /[/*]/.test(value); // remove\n";
    let report = scan(
        object_division_and_block_regex,
        Language::JavaScript,
        ScanOptions::default(),
    );
    assert!(report.valid);
    assert_eq!(report.comments.len(), 2);

    let html_like = b"const x = 1; <!-- remove\n  --> remove\nconst text = '<!-- opaque';\n";
    let report = scan(html_like, Language::JavaScript, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 2);

    let unicode_lines = "// remove\u{2028}const value = 1; /* first\u{2029}second */\n";
    let result = transform(
        unicode_lines.as_bytes(),
        Language::JavaScript,
        TransformOptions::default(),
    );
    assert!(result.report.valid);
    assert_eq!(result.report.comments.len(), 2);
    assert_eq!(
        result.output,
        "\u{2028}const value = 1; \u{2029}\n".as_bytes()
    );

    let invalid_unicode_string = scan(
        "const text = 'first\u{2028}second'; // known\n".as_bytes(),
        Language::JavaScript,
        ScanOptions::default(),
    );
    assert!(!invalid_unicode_string.valid);
    assert!(
        invalid_unicode_string
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unterminated-string")
    );
}

#[test]
fn typescript_triple_slash_is_protected() {
    let source = br#"/// <reference path="types.d.ts" />
const value: string = "// text"; // ordinary
"#;
    let report = scan(source, Language::TypeScript, ScanOptions::default());
    assert_eq!(report.comments.len(), 2);
    assert_eq!(report.comments[0].kind, CommentKind::LoadBearing);
    assert_eq!(removable(&report), 1);

    let directives = scan(
        b"const x = /*#__PURE__*/ factory();\n// @ts-expect-error\ncall();\n// ordinary\n",
        Language::TypeScript,
        ScanOptions::default(),
    );
    assert_eq!(
        directives
            .comments
            .iter()
            .filter(|comment| comment.kind == CommentKind::LoadBearing)
            .count(),
        1
    );
    assert_eq!(
        directives
            .comments
            .iter()
            .filter(|comment| comment.kind == CommentKind::Directive)
            .count(),
        1
    );
    assert_eq!(removable(&directives), 1);
}

#[test]
fn python_strings_fstring_expressions_and_preambles() {
    let source = br#"#!/usr/bin/env python3
# coding: utf-8
text = r'''# not a comment'''
value = f'''literal # no {(
  1 # expression comment
)}'''
# ordinary
"#;
    let report = scan(source, Language::Python, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 4);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert_eq!(report.comments[1].kind, CommentKind::Encoding);
    assert_eq!(removable(&report), 2);

    let third_line = b"x = 1\ny = 2\n# coding: latin-1\n";
    let report = scan(third_line, Language::Python, ScanOptions::default());
    assert_eq!(report.comments[0].kind, CommentKind::Line);

    let inline = scan(
        b"value = 1  # coding: utf-8\n",
        Language::Python,
        ScanOptions::default(),
    );
    assert_eq!(inline.comments[0].kind, CommentKind::Line);

    let template = scan(
        b"value = t'''literal # opaque {(\n  1 # expression comment\n)}'''\n# remove\n",
        Language::Python,
        ScanOptions::default(),
    );
    assert!(template.valid);
    assert_eq!(template.comments.len(), 2);
}

#[test]
fn shell_heredocs_and_here_strings_are_not_comments() {
    let source = b"cat <<'EOF'\n# heredoc data\nEOF\ncat <<< '# here string'\n# ordinary\n";
    let report = scan(source, Language::Shell, options(Dialect::Bash53));
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    let invalid = scan(
        b"echo 'unterminated",
        Language::Shell,
        ScanOptions::default(),
    );
    assert!(!invalid.valid);

    let quoted_words = b"cat <<E\"OF\"\n# opaque\nEOF\ncat <<\\DONE\n# opaque\nDONE\nvalue=$'it\\'s # opaque'\n# remove\n";
    let report = scan(quoted_words, Language::Shell, options(Dialect::Bash53));
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
}

#[test]
fn dockerfile_parser_and_linter_directives_are_protected() {
    let source = b"# syntax=docker/dockerfile:1\n# explanatory\n# hadolint ignore=DL3018\n# hadolint\tignore=DL3019\n# hadolintish note\nRUN apk add --no-cache musl-dev\n# shellcheck disable=SC2086\n# shellcheck\tdisable=SC2087\n# shellcheckish note\n";
    let report = scan(source, Language::Shell, ScanOptions::default());
    assert!(report.valid);
    let kinds: Vec<_> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        vec![
            CommentKind::LoadBearing,
            CommentKind::Line,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Line,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Line,
        ]
    );
    assert_eq!(removable(&report), 3);
}

#[test]
fn mise_task_headers_are_load_bearing_in_every_language() {
    let all = ScanOptions {
        policy: Policy::All,
        ..ScanOptions::default()
    };
    let cases: [(Language, &[u8]); 5] = [
        (
            Language::Shell,
            b"#MISE description=\"audit\"\n#USAGE flag \"--fix\"\n# [MISE] dir=\"{{cwd}}\"\n#\t[USAGE] arg \"<repo>\"\n#MISE\n",
        ),
        (Language::Python, b"#MISE depends=[\"build\"]\n# USAGE arg \"<file>\"\n"),
        (Language::Ruby, b"#MISE description=\"audit\"\n#USAGE flag \"--fix\"\n"),
        (Language::JavaScript, b"//MISE description=\"audit\"\n// [USAGE] flag \"--fix\"\n"),
        (Language::TypeScript, b"//USAGE flag \"--fix\"\n//[MISE] alias=\"a\"\n"),
    ];
    for (language, source) in cases {
        let report = scan(source, language, all.clone());
        assert!(report.valid, "{language:?}");
        for comment in &report.comments {
            assert_eq!(
                comment.kind,
                CommentKind::LoadBearing,
                "{language:?}: {comment:?}"
            );
            assert!(!comment.action().removes(), "{language:?}: {comment:?}");
        }
        assert!(!report.comments.is_empty(), "{language:?}");
    }

    let prose = b"# mise installs the runtime\n# Usage: audit [--fix]\n#MISEish note\n##MISE doubled\n# usage flag\n";
    let report = scan(prose, Language::Shell, all.clone());
    assert_eq!(report.comments.len(), 5);
    assert_eq!(removable(&report), 5);

    let javascript = b"/// MISE doc\n/* MISE block */\nrun();\n";
    let report = scan(javascript, Language::JavaScript, all);
    assert_eq!(removable(&report), 2);
}

#[test]
fn a_sentence_wrap_leaves_a_mise_task_header_alone() {
    let source = b"#!/usr/bin/env bash\n#MISE description=\"Audit signing posture across local git repos under $HOME\"\n#USAGE flag \"--fix-stale-hooks\" help=\"Remove legacy hooks\"\n#\n# Walks $HOME and audits each repository.\necho audit\n";
    let options = ScanOptions {
        policy: Policy::None,
        style: ocomment_core::StyleRules {
            wrap: ocomment_core::Wrap::Sentence,
            ..Default::default()
        },
        ..ScanOptions::default()
    };
    let report = scan(source, Language::Shell, options);
    assert!(report.valid);
    assert!(report.runs.is_empty(), "{:?}", report.runs);
    assert!(
        report
            .comments
            .iter()
            .all(|comment| !matches!(comment.disposition(), Disposition::Rewrite { .. })),
        "{:?}",
        report.comments
    );
}

#[test]
fn shell_command_substitutions_are_scanned_inside_quotes() {
    let source = b"value=\"$(printf ok # nested\n)\"\nold=`printf ok # legacy\n`\ntext=\"# opaque\"\n# remove\n";
    let report = scan(source, Language::Shell, options(Dialect::Bash53));
    assert!(report.valid);
    assert_eq!(report.comments.len(), 3);

    let invalid = scan(
        b"value=$(echo ok # comment\n",
        Language::Shell,
        ScanOptions::default(),
    );
    assert!(!invalid.valid);
    assert!(
        invalid
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unterminated-command-substitution")
    );

    let word_boundaries = b"value=word\\\n#suffix\njoined=$(printf x)#suffix\nprintf ok \\\n# remove\n$(printf x);# remove\n";
    let report = scan(word_boundaries, Language::Shell, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 2);

    let case_command = b"value=$(case x in\n  a) # remove\n    printf '%s' '# opaque' ;;\n  *) printf ok ;;\nesac\n)#suffix\n# remove\n";
    let report = scan(case_command, Language::Shell, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 2);
}

#[test]
fn html_comments_are_explicit_only_and_embedded_languages_recurse() {
    let source =
        b"<!-- observable\ncomment --><style>a{/* css */}</style><script>let x=1;// js\n</script>";
    let safe = transform(source, Language::Html, TransformOptions::default());
    assert!(safe.output.starts_with(b"<!-- observable\ncomment -->"));
    assert_eq!(safe.report.comments.len(), 3);
    let all = transform(
        source,
        Language::Html,
        TransformOptions {
            scan: ScanOptions {
                policy: Policy::All,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!all.output.windows(4).any(|window| window == b"<!--"));

    let columns_after_html = transform(
        b"ab<!-- drop\nline --><script>let x=1;/*\t*/y</script>",
        Language::Html,
        TransformOptions {
            scan: ScanOptions {
                policy: Policy::All,
                ..Default::default()
            },
            layout: Layout::Columns,
        },
    );
    assert_eq!(
        columns_after_html.output,
        b"ab<script>let x=1;        y</script>"
    );

    let boundary = scan(
        b"text 1 < 2<script>const s = \"</scripture>\"; // remove\n</script>",
        Language::Html,
        ScanOptions::default(),
    );
    assert!(boundary.valid);
    assert_eq!(boundary.comments.len(), 1);

    let template = br#"<script type="text/x-template"><a href=//host/p>x</a></script>"#;
    assert!(
        scan(template, Language::Html, ScanOptions::default())
            .comments
            .is_empty(),
        "a data block the browser does not execute was read as JavaScript"
    );
    for kind in [
        r#" type="module""#,
        r#" type="text/javascript""#,
        r#" TYPE="TEXT/JAVASCRIPT""#,
        r#" type="text/javascript; charset=utf-8""#,
        r#" type="" "#,
        "",
    ] {
        let source = format!("<script{kind}>const x = 1; // gone</script>");
        assert_eq!(
            scan(source.as_bytes(), Language::Html, ScanOptions::default())
                .comments
                .len(),
            1,
            "a `<script>` that names itself JavaScript was skipped: {kind:?}"
        );
    }

    for (kind, found) in [
        (r#" type="text/css""#, 1),
        (r#" TYPE="TEXT/CSS""#, 1),
        (r#" type="text/css; charset=utf-8""#, 1),
        ("", 1),
        (r#" type="text/plain""#, 0),
        (r#" type="text/template""#, 0),
    ] {
        let source = format!("<style{kind}>/* gone */</style>");
        assert_eq!(
            scan(source.as_bytes(), Language::Html, ScanOptions::default())
                .comments
                .len(),
            found,
            "a `<style>` element was read against what its type says: {kind:?}"
        );
    }

    let invalid_source = b"<script>const x = 1; // known\n";
    let invalid = transform(invalid_source, Language::Html, TransformOptions::default());
    assert!(!invalid.report.valid);
    assert_eq!(invalid.report.comments.len(), 1);
    assert!(invalid.edits.is_empty());
    let forced = transform(
        invalid_source,
        Language::Html,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(forced.edits.is_empty());
    assert_eq!(forced.report.comments.len(), 1);
    assert!(forced.report.comments[0].action().removes());
}

#[test]
fn css_and_jsonc_strings_are_opaque() {
    let css = br#"a { content: "/* no */"; /* yes */ }"#;
    assert_eq!(
        scan(css, Language::Css, ScanOptions::default())
            .comments
            .len(),
        1
    );
    let jsonc = br#"{"url":"https://example.test",/* yes */"x":"// no"}// line"#;
    assert_eq!(
        scan(jsonc, Language::Jsonc, ScanOptions::default())
            .comments
            .len(),
        2
    );
}

#[test]
fn sql_dialects_handle_special_quotes_and_protected_hints() {
    let postgres = br#"select $tag$-- no /* no */$tag$; /* outer /* nested */ end */ -- yes"#;
    let report = scan(postgres, Language::Sql, options(Dialect::PostgreSql));
    assert!(report.valid);
    assert_eq!(report.comments.len(), 2);

    let oracle = br#"select q'[-- no /* no */]' from dual; /*+ index(t) */ -- yes"#;
    let report = scan(oracle, Language::Sql, options(Dialect::Oracle));
    assert_eq!(report.comments.len(), 2);
    assert_eq!(report.comments[0].kind, CommentKind::OptimizerHint);
    assert!(matches!(
        report.comments[0].disposition(),
        &Disposition::Keep { .. }
    ));

    let mysql = b"/*!40101 SET NAMES utf8 */ # ordinary\n";
    let report = scan(mysql, Language::Sql, options(Dialect::MySql));
    assert_eq!(report.comments[0].kind, CommentKind::VersionComment);

    let mysql_boundary = scan(
        b"select 1--2; -- remove\n",
        Language::Sql,
        options(Dialect::MySql),
    );
    assert_eq!(mysql_boundary.comments.len(), 1);

    let tsql_nested = scan(
        b"/* outer /* inner */ end */ select 1;",
        Language::Sql,
        options(Dialect::TSql),
    );
    assert!(tsql_nested.valid);
    assert_eq!(tsql_nested.comments.len(), 1);

    let standard = scan(
        b"select '\\'; -- remove\n",
        Language::Sql,
        ScanOptions::default(),
    );
    assert!(standard.valid);
    assert_eq!(standard.comments.len(), 1);

    let postgres_escape = scan(
        b"select E'it\\'s -- opaque'; -- remove\n",
        Language::Sql,
        options(Dialect::PostgreSql),
    );
    assert!(postgres_escape.valid);
    assert_eq!(postgres_escape.comments.len(), 1);

    let invalid_dollar_tag = scan(
        b"select $1$; -- remove\n",
        Language::Sql,
        options(Dialect::PostgreSql),
    );
    assert!(invalid_dollar_tag.valid);
    assert_eq!(invalid_dollar_tag.comments.len(), 1);

    let tag = "a".repeat(65);
    let long_dollar = format!("select ${tag}$-- opaque${tag}$; -- remove\n");
    let long_dollar = scan(
        long_dollar.as_bytes(),
        Language::Sql,
        options(Dialect::PostgreSql),
    );
    assert!(long_dollar.valid);
    assert_eq!(long_dollar.comments.len(), 1);

    let mysql_double = scan(
        b"select \"it\\\"s -- opaque\"; -- remove\n",
        Language::Sql,
        options(Dialect::MySql),
    );
    assert!(mysql_double.valid);
    assert_eq!(mysql_double.comments.len(), 1);

    let non_sql_hint = scan(
        b"int x; /*+ ordinary C comment */",
        Language::C,
        ScanOptions::default(),
    );
    assert_eq!(non_sql_hint.comments[0].kind, CommentKind::Block);
    assert_eq!(removable(&non_sql_hint), 1);
}

#[test]
fn kotlin_nested_comments_and_triple_strings() {
    let source = br#"val text = """/* no */ // no"""
/* outer /* nested */ end */
// yes
"#;
    let report = scan(source, Language::Kotlin, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 2);

    let templates = b"val regular = \"opaque // ${1 /* expression */}\"\nval raw = \"\"\"opaque ${run { // expression\n1 }} /* opaque */\"\"\"\n// remove\n";
    let report = scan(templates, Language::Kotlin, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 3);
}

#[test]
fn toml_comments_are_line_comments_wherever_they_open() {
    let source = b"# leading\nkey = \"value\" # trailing\n[table] # after a header\n";
    let report = scan(source, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 3);
    assert!(
        report
            .comments
            .iter()
            .all(|comment| comment.kind == CommentKind::Line),
        "TOML has only the line form: {:?}",
        report.comments
    );
    assert_eq!(removable(&report), 3);
}

#[test]
fn toml_string_and_quoted_key_forms_hide_comment_openers() {
    let source = br##"basic = "a # b"
literal = 'c # d'
"quoted # key" = 1
'literal # key' = 2
inline = { x = "# no", y = 'no #' } # yes
"##;
    let report = scan(source, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        source.len() - b"# yes\n".len()
    );
}

#[test]
fn toml_multi_line_strings_hide_comment_openers() {
    let source = br##"basic = """
# opaque
"""
literal = '''
# opaque
'''
after = 1 # yes
"##;
    let report = scan(source, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        source.len() - b"# yes\n".len()
    );
}

#[test]
fn a_toml_multi_line_string_ends_at_the_last_three_of_up_to_five_quotes() {
    let source =
        b"a = \"\"\"x\"\"\"\" # four\nb = \"\"\"y\"\"\"\"\" # five\nc = \"\"\"z\"\"\" # three\n";
    let report = scan(source, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 3);
    let literal = b"a = '''x'''' # four\nb = '''y''''' # five\nc = '''z''' # three\n";
    let report = scan(literal, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 3);
}

#[test]
fn toml_escapes_are_read_in_basic_strings_and_not_in_literal_ones() {
    let basic = b"a = \"\"\"line \\\n  # opaque \\\"\"\" closed \"\"\"\nb = 1 # yes\n";
    let report = scan(basic, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        basic.len() - b"# yes\n".len()
    );

    let literal = b"a = '''keep \\''' # yes\nb = 1\n";
    let report = scan(literal, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(report.comments[0].span.start, b"a = '''keep \\''' ".len());
}

#[test]
fn every_unterminated_toml_string_stops_a_fix_until_it_is_forced() {
    for source in [
        b"a = \"unclosed\nb = 1\n".as_slice(),
        b"a = 'unclosed\nb = 1\n".as_slice(),
        b"a = \"\"\"unclosed\nb = 1\n".as_slice(),
        b"a = '''unclosed\nb = 1\n".as_slice(),
    ] {
        let result = transform(source, Language::Toml, TransformOptions::default());
        assert!(
            !result.report.valid,
            "{:?} was accepted",
            String::from_utf8_lossy(source)
        );
        assert!(
            result
                .report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unterminated-string"),
            "{:?} reported {:?}",
            String::from_utf8_lossy(source),
            result.report.diagnostics
        );
        assert!(
            result.edits.is_empty(),
            "{:?} was edited anyway",
            String::from_utf8_lossy(source)
        );
    }
    let forced = transform(
        b"# note\na = \"\"\"unclosed\n",
        Language::Toml,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"\na = \"\"\"unclosed\n");
}

#[test]
fn toml_schema_and_formatter_directives_are_protected() {
    let source = b"#:schema https://example.test/pyproject.json\n# taplo: array_auto_expand = false\n# ordinary\n";
    let report = scan(source, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .filter(|comment| comment.kind == CommentKind::Directive)
            .count(),
        2
    );
    assert_eq!(removable(&report), 1);
}

#[test]
fn a_toml_hash_bang_is_a_preamble_only_on_the_first_line() {
    let source = b"#!/usr/bin/env taplo\n#! second line\n#! third line\n";
    let report = scan(source, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 3);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert_eq!(report.comments[1].kind, CommentKind::Line);
    assert_eq!(report.comments[2].kind, CommentKind::Line);
    assert_eq!(removable(&report), 2);
}

#[test]
fn toml_multi_line_constructs_survive_crlf_line_endings() {
    let source =
        b"a = \"\"\"\r\n# opaque\r\n\"\"\"\r\nb = '''\r\n# opaque\r\n'''\r\nc = 1 # yes\r\n";
    let report = scan(source, Language::Toml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(report.comments[0].span.end, source.len() - b"\r\n".len());
    let unterminated = scan(
        b"a = \"\"\"unclosed\r\n",
        Language::Toml,
        ScanOptions::default(),
    );
    assert!(!unterminated.valid);
}

#[test]
fn toml_is_detected_from_its_extension_and_from_the_lock_files_written_in_it() {
    let found = detect_language(Some(Path::new("pyproject.toml")), b"")
        .expect("`.toml` is detected as nothing");
    assert_eq!(
        (found.language, found.dialect, found.reason),
        (Language::Toml, Dialect::Standard, "extension")
    );
    for name in [
        "Cargo.lock",
        "Pipfile",
        "poetry.lock",
        "uv.lock",
        "pdm.lock",
    ] {
        let found =
            detect_language(Some(Path::new(name)), b"").unwrap_or_else(|| panic!("`{name}`"));
        assert_eq!(
            (found.language, found.reason),
            (Language::Toml, "reserved-filename"),
            "`{name}`"
        );
    }
    assert!(detect_language(Some(Path::new("Pipfile.lock")), b"").is_none());
}

#[test]
fn toml_layouts_leave_a_line_columns_or_nothing() {
    let source = b"# alone\nkey = 1 # trailing\n";
    let lines = transform(source, Language::Toml, TransformOptions::default());
    assert_eq!(lines.output, b"\nkey = 1 \n");
    let columns = transform(
        source,
        Language::Toml,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nkey = 1 {}\n", " ".repeat(7), " ".repeat(10));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::Toml,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"key = 1\n");
}

#[test]
fn lua_comment_forms_carry_their_own_kinds() {
    let source = b"-- line\n--- documentation\n---- divider\n--[[ long ]]\n--[==[ level two ]==]\nlocal x = 1 -- trailing\n";
    let report = scan(source, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let kinds: Vec<CommentKind> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        [
            CommentKind::Line,
            CommentKind::DocLine,
            CommentKind::Line,
            CommentKind::Block,
            CommentKind::Block,
            CommentKind::Line,
        ],
        "{:?}",
        report.comments
    );
    assert_eq!(removable(&report), 6);
}

#[test]
fn lua_string_forms_hide_comment_openers() {
    let source = br#"a = "-- not a comment"
b = '--[[ not a comment ]]'
c = [[ -- opaque ]]
d = [==[ -- opaque ]] ]==]
e = 1 -- yes
"#;
    let report = scan(source, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        source.len() - b"-- yes\n".len()
    );
}

#[test]
fn a_lua_long_bracket_closes_only_at_its_own_level() {
    let source = b"--[==[ ]] ]=] ]===] still inside ]==]\nx = 1 -- yes\n";
    let report = scan(source, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2);
    assert_eq!(report.comments[0].kind, CommentKind::Block);
    assert_eq!(
        report.comments[0].span.end,
        b"--[==[ ]] ]=] ]===] still inside ]==]".len()
    );
    let string = b"s = [=[ ]] inside ]=] -- yes\n";
    let report = scan(string, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        string.len() - b"-- yes\n".len()
    );
}

#[test]
fn a_lua_long_bracket_needs_the_second_bracket_to_open_at_all() {
    let source = b"a[b[1]] = 2 -- yes\n--[= still a line comment\nc = 3\n";
    let report = scan(source, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2);
    assert_eq!(report.comments[0].span.start, b"a[b[1]] = 2 ".len());
    assert_eq!(
        report.comments[1].span.end,
        source.len() - b"\nc = 3\n".len()
    );
    assert!(
        report
            .comments
            .iter()
            .all(|comment| comment.kind == CommentKind::Line)
    );
}

#[test]
fn a_lua_short_string_carries_whitespace_skips_and_line_continuations() {
    let source = b"a = \"x \\z\n   y\"\nb = \"c \\\nd\"\ne = 1 -- yes\n";
    let report = scan(source, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        source.len() - b"-- yes\n".len()
    );
}

#[test]
fn every_unterminated_lua_construct_stops_a_fix_until_it_is_forced() {
    for (source, code) in [
        (b"a = \"unclosed\nb = 1\n".as_slice(), "unterminated-string"),
        (b"a = 'unclosed\nb = 1\n".as_slice(), "unterminated-string"),
        (
            b"a = \"unclosed at the end".as_slice(),
            "unterminated-string",
        ),
        (b"a = [[unclosed\nb = 1\n".as_slice(), "unterminated-string"),
        (
            b"a = [==[unclosed ]] ]=]\n".as_slice(),
            "unterminated-string",
        ),
        (b"--[[ unclosed\nb = 1\n".as_slice(), "unterminated-comment"),
        (
            b"--[==[ unclosed ]] ]=]\n".as_slice(),
            "unterminated-comment",
        ),
    ] {
        let result = transform(source, Language::Lua, TransformOptions::default());
        assert!(
            !result.report.valid,
            "{:?} was accepted",
            String::from_utf8_lossy(source)
        );
        assert!(
            result
                .report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == code),
            "{:?} reported {:?}",
            String::from_utf8_lossy(source),
            result.report.diagnostics
        );
        assert!(
            result.edits.is_empty(),
            "{:?} was edited anyway",
            String::from_utf8_lossy(source)
        );
    }
    let forced = transform(
        b"-- note\na = [[unclosed\n",
        Language::Lua,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"\na = [[unclosed\n");
}

#[test]
fn lua_annotation_and_linter_directives_are_protected() {
    let source = b"---@diagnostic disable-next-line: undefined-global\n\
---@param count number\n\
-- luacheck: ignore 212\n\
-- selene: allow(unused_variable)\n\
-- stylua: ignore\n\
-- luacov: disable\n\
-- ordinary\n";
    let report = scan(source, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let kinds: Vec<CommentKind> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        [
            CommentKind::Directive,
            CommentKind::DocLine,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Line,
        ],
        "{:?}",
        report.comments
    );
    assert_eq!(removable(&report), 2);
}

#[test]
fn a_lua_hash_line_is_a_preamble_only_at_the_first_byte() {
    let shebang = b"#!/usr/bin/env lua\nx = 1 -- yes\n";
    let report = scan(shebang, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert_eq!(removable(&report), 1);

    let bare = b"# the loader skips this\nx = 1 -- yes\n";
    let report = scan(bare, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2);
    assert_eq!(report.comments[0].kind, CommentKind::Line);
    assert_eq!(removable(&report), 2);

    for source in [
        b"x = 1\n#!/usr/bin/env lua\n".as_slice(),
        b"x = 1\ny = 2\n# not a comment\n".as_slice(),
    ] {
        let report = scan(source, Language::Lua, ScanOptions::default());
        assert!(
            report.comments.is_empty(),
            "{:?} found {:?}",
            String::from_utf8_lossy(source),
            report.comments
        );
    }
}

#[test]
fn lua_multi_line_constructs_survive_crlf_line_endings() {
    let source = b"--[[ long\r\ncomment ]]\r\ns = [==[\r\n-- opaque\r\n]==]\r\nc = \"x \\\r\ny\"\r\nd = \"p \\z\r\n  q\"\r\ne = 1 -- yes\r\n";
    let report = scan(source, Language::Lua, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2);
    assert_eq!(report.comments[0].kind, CommentKind::Block);
    assert_eq!(report.comments[1].span.end, source.len() - b"\r\n".len());
    let unterminated = scan(
        b"a = \"x\r\nb = 1\r\n",
        Language::Lua,
        ScanOptions::default(),
    );
    assert!(!unterminated.valid);
}

#[test]
fn lua_is_detected_from_its_extensions_and_from_a_shebang() {
    for name in ["init.lua", "luarocks-3.11-1.rockspec"] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.dialect, found.reason),
            (Language::Lua, Dialect::Standard, "extension"),
            "`{name}`"
        );
    }
    for line in [
        "#!/usr/bin/env lua\n",
        "#!/usr/bin/lua5.4\n",
        "#!/usr/bin/luajit\n",
    ] {
        let found = detect_language(None, line.as_bytes())
            .unwrap_or_else(|| panic!("`{line}` is detected as nothing"));
        assert_eq!(
            (found.language, found.reason),
            (Language::Lua, "shebang"),
            "`{line}`"
        );
    }
    assert!(detect_language(Some(Path::new("rockspec")), b"").is_none());
}

#[test]
fn lua_layouts_leave_a_line_columns_or_nothing() {
    let source = b"-- alone\nx = 1 -- trailing\n";
    let lines = transform(source, Language::Lua, TransformOptions::default());
    assert_eq!(lines.output, b"\nx = 1 \n");
    let columns = transform(
        source,
        Language::Lua,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nx = 1 {}\n", " ".repeat(8), " ".repeat(11));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::Lua,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"x = 1\n");
}

fn offset_of(source: &[u8], needle: &[u8]) -> usize {
    source
        .windows(needle.len())
        .position(|window| window == needle)
        .unwrap_or_else(|| panic!("{:?} is not in the source", String::from_utf8_lossy(needle)))
}

#[test]
fn a_yaml_comment_opens_only_where_white_space_separates_it() {
    let source = b"# whole line\nurl: http://example.test/page#fragment\nplain: a#b # trailing\nkey: value\t# behind a tab\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let starts: Vec<usize> = report
        .comments
        .iter()
        .map(|comment| comment.span.start)
        .collect();
    assert_eq!(
        starts,
        [
            0,
            offset_of(source, b"# trailing"),
            offset_of(source, b"# behind a tab"),
        ],
        "{:?}",
        report.comments
    );
    assert!(
        report
            .comments
            .iter()
            .all(|comment| comment.kind == CommentKind::Line)
    );
    assert_eq!(removable(&report), 3);
    assert_eq!(report.comments[0].span.end, b"# whole line".len());
}

#[test]
fn yaml_quoted_scalars_hide_comment_openers() {
    let source = b"a: \"x # not a comment\"\nb: 'it''s # not one either'\nc: \"first # line\n  second # line\"\nd: it's fine # yes\ne: [x,\"y # no\"] # also yes\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let starts: Vec<usize> = report
        .comments
        .iter()
        .map(|comment| comment.span.start)
        .collect();
    assert_eq!(
        starts,
        [
            offset_of(source, b"# yes"),
            offset_of(source, b"# also yes")
        ],
        "{:?}",
        report.comments
    );
    assert_eq!(removable(&report), 2);
}

#[test]
fn a_yaml_block_scalar_body_is_opaque_to_every_hash_in_it() {
    let source = b"literal: |\n  # not a comment\n  text\nfolded: >-\n  # not one either\nkeep: |+ # header comment\n  body # inside\nlist:\n  - |\n    # inside the entry\n  - plain # after the list\nindented: |2\n   # still inside\ndone: 1 # at the end\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let starts: Vec<usize> = report
        .comments
        .iter()
        .map(|comment| comment.span.start)
        .collect();
    assert_eq!(
        starts,
        [
            offset_of(source, b"# header comment"),
            offset_of(source, b"# after the list"),
            offset_of(source, b"# at the end"),
        ],
        "{:?}",
        report.comments
    );
    assert!(
        report
            .comments
            .iter()
            .all(|comment| comment.kind == CommentKind::Line)
    );
    assert_eq!(removable(&report), 3);
}

#[test]
fn a_yaml_block_scalar_body_ends_at_an_outdent_or_a_document_marker() {
    let source = b"root: |\n  body # hidden\n\n  behind a blank line # hidden too\nnext: 1 # yes\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(source, b"# yes"));

    for marker in [b"---".as_slice(), b"..."] {
        let mut document = b"|\n  a # hidden\n".to_vec();
        document.extend_from_slice(marker);
        document.extend_from_slice(b"\n# a real comment\n");
        let report = scan(&document, Language::Yaml, ScanOptions::default());
        assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
        assert_eq!(
            report.comments.len(),
            1,
            "{:?} left {:?}",
            String::from_utf8_lossy(marker),
            report.comments
        );
        assert_eq!(
            report.comments[0].span.start,
            offset_of(&document, b"# a real comment")
        );
    }
}

#[test]
fn a_yaml_block_scalar_body_hangs_off_its_owner_not_the_header_column() {
    for source in [
        b"- |\n  # a\n  b\n".as_slice(),
        b"key: !!str |\n  # a\n",
        b"key: &x |\n  # a\n",
        b"key: &x !!str |\n  # a\n",
        b"? |\n  # a\n: v\n",
        b"- - |\n    # a\n",
        b"k: |2\n   # body\n",
        b"|\n # body\n",
        b"key:\n    |\n  # a\n",
        b"key: !!str\n  |\n  # a\n",
        b"!!str |\n # a\n",
    ] {
        let result = transform(source, Language::Yaml, TransformOptions::default());
        assert!(
            result.report.valid,
            "{:?} reported {:?}",
            String::from_utf8_lossy(source),
            result.report.diagnostics
        );
        assert!(
            result.report.comments.is_empty(),
            "{:?} found {:?}",
            String::from_utf8_lossy(source),
            result.report.comments
        );
        assert_eq!(
            result.output,
            source,
            "{:?} was rewritten to {:?}",
            String::from_utf8_lossy(source),
            String::from_utf8_lossy(&result.output)
        );
    }
}

#[test]
fn a_yaml_block_scalar_body_ends_at_the_owner_indentation() {
    let source = b"k:\n  - |\n    # a\n   # still body\n  # end\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(source, b"# end"));
}

#[test]
fn a_comment_trailing_a_yaml_block_scalar_takes_its_line_with_it() {
    let source = b"k: |+\n  body\n\n# after\nnext: 1 # yes\n";
    let expected: [(Layout, &[u8]); 3] = [
        (Layout::Lines, b"k: |+\n  body\n\nnext: 1 \n"),
        (Layout::Columns, b"k: |+\n  body\n\nnext: 1      \n"),
        (Layout::Compact, b"k: |+\n  body\n\nnext: 1\n"),
    ];
    for (layout, output) in expected {
        let result = transform(
            source,
            Language::Yaml,
            TransformOptions {
                layout,
                ..Default::default()
            },
        );
        assert_eq!(
            result.report.comments.len(),
            2,
            "{layout} found {:?}",
            result.report.comments
        );
        assert_eq!(
            result.output,
            output,
            "{layout} wrote {:?}",
            String::from_utf8_lossy(&result.output)
        );
    }
    for header in [b"|".as_slice(), b"|-", b">", b">-", b"|+", b">+"] {
        for layout in Layout::ALL {
            let mut document = b"k: ".to_vec();
            document.extend_from_slice(header);
            document.extend_from_slice(b"\n  body\n\n# after\nnext: 1\n");
            let result = transform(
                &document,
                Language::Yaml,
                TransformOptions {
                    layout,
                    ..Default::default()
                },
            );
            let mut want = b"k: ".to_vec();
            want.extend_from_slice(header);
            want.extend_from_slice(b"\n  body\n\nnext: 1\n");
            assert_eq!(
                result.output,
                want,
                "{:?} under {layout} wrote {:?}",
                String::from_utf8_lossy(header),
                String::from_utf8_lossy(&result.output)
            );
        }
    }
}

#[test]
fn a_keep_chomped_removal_takes_the_empty_lines_the_comment_was_sheltering() {
    let expected: [(&[u8], &[u8]); 6] = [
        (b"k: |+\n  a\n# c\n\nz: 1\n", b"k: |+\n  a\nz: 1\n"),
        (b"k: |+\n  a\n# c\n\n\nz: 1\n", b"k: |+\n  a\nz: 1\n"),
        (b"k: |+\n  a\n\n# c\n\nz: 1\n", b"k: |+\n  a\n\nz: 1\n"),
        (b"k: |+\n  a\n\n# c\nz: 1\n", b"k: |+\n  a\n\nz: 1\n"),
        (
            b"k: |+\n  a\n# c\n\n# yamllint disable\n\nz: 1\n",
            b"k: |+\n  a\n# yamllint disable\n\nz: 1\n",
        ),
        (b"k: |\n  a\n# c\n\nz: 1\n", b"k: |\n  a\n\nz: 1\n"),
    ];
    for (source, want) in expected {
        for layout in Layout::ALL {
            let result = transform(
                source,
                Language::Yaml,
                TransformOptions {
                    layout,
                    ..Default::default()
                },
            );
            assert_eq!(
                result.output,
                want,
                "{:?} under {layout} wrote {:?}",
                String::from_utf8_lossy(source),
                String::from_utf8_lossy(&result.output)
            );
        }
    }
}

#[test]
fn a_pipe_inside_a_plain_yaml_scalar_opens_no_keep_chomped_trail() {
    let source = b"k: a |+\n# c\n\nz: 1\n";
    let result = transform(source, Language::Yaml, TransformOptions::default());
    assert_eq!(
        result.report.comments.len(),
        1,
        "{:?}",
        result.report.comments
    );
    assert_eq!(
        result.output,
        b"k: a |+\n\n\nz: 1\n",
        "wrote {:?}",
        String::from_utf8_lossy(&result.output)
    );
}

const STRUCTURAL: &str = "structural in a YAML block scalar trail";

fn yaml_layouts_write(source: &[u8], want: &[u8], options: ScanOptions) {
    for layout in Layout::ALL {
        let result = transform(
            source,
            Language::Yaml,
            TransformOptions {
                layout,
                scan: options.clone(),
            },
        );
        assert_eq!(
            result.output,
            want,
            "{:?} under {layout} wrote {:?}",
            String::from_utf8_lossy(source),
            String::from_utf8_lossy(&result.output)
        );
    }
}

#[test]
fn a_yaml_trail_comment_a_block_scalar_leans_on_is_kept() {
    let source = b"k: |\n  a\n# shallow\n  # yamllint disable\nz: 1\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert_eq!(report.comments.len(), 2, "found {:?}", report.comments);
    assert_eq!(
        report.comments[0].disposition(),
        &Disposition::Keep {
            reason: STRUCTURAL.to_owned()
        },
        "the shallow comment is what ends the body"
    );
    assert_eq!(
        report.comments[1].disposition(),
        &Disposition::Keep {
            reason: "tool or language directive".to_owned()
        }
    );
    yaml_layouts_write(source, source, ScanOptions::default());
}

#[test]
fn a_structural_yaml_trail_comment_is_kept_under_every_chomping_indicator() {
    for header in [
        b"|".as_slice(),
        b"|-",
        b"|+",
        b">",
        b">-",
        b">+",
        b"|1",
        b"|1+",
    ] {
        for trail in [
            b"# shallow\n  # yamllint disable\n".as_slice(),
            b"# shallow\n\n  # yamllint disable\n",
            b"# shallow\n  # ordinary\n  # yamllint disable\n",
        ] {
            let mut source = b"k: ".to_vec();
            source.extend_from_slice(header);
            source.extend_from_slice(b"\n  a\n");
            source.extend_from_slice(trail);
            source.extend_from_slice(b"z: 1\n");
            let report = scan(&source, Language::Yaml, ScanOptions::default());
            assert_eq!(
                report.comments[0].disposition(),
                &Disposition::Keep {
                    reason: STRUCTURAL.to_owned()
                },
                "{:?}",
                String::from_utf8_lossy(&source)
            );
        }
    }
}

#[test]
fn a_yaml_trail_comment_shallower_than_the_body_content_is_still_removable() {
    let expected: [(&[u8], &[u8]); 3] = [
        (
            b"k: |\n    a\n# shallow\n  # yamllint disable\nz: 1\n",
            b"k: |\n    a\n  # yamllint disable\nz: 1\n",
        ),
        (
            b"- |\n   a\n# shallow\n  # yamllint disable\n",
            b"- |\n   a\n  # yamllint disable\n",
        ),
        (
            b"k: |2\n    a\n# shallow\n # yamllint disable\nz: 1\n",
            b"k: |2\n    a\n # yamllint disable\nz: 1\n",
        ),
    ];
    for (source, want) in expected {
        let report = scan(source, Language::Yaml, ScanOptions::default());
        assert!(
            report.comments[0].action().removes(),
            "{:?} kept a comment no value leans on: {:?}",
            String::from_utf8_lossy(source),
            report.comments[0].disposition()
        );
        yaml_layouts_write(source, want, ScanOptions::default());
    }
}

#[test]
fn a_yaml_trail_whose_deeper_comment_is_removable_keeps_neither() {
    yaml_layouts_write(
        b"k: |\n  a\n# shallow\n  # deep\nz: 1\n",
        b"k: |\n  a\nz: 1\n",
        ScanOptions::default(),
    );
    yaml_layouts_write(
        b"k: |\n  a\n# shallow\n  # yamllint disable\nz: 1\n",
        b"k: |\n  a\nz: 1\n",
        ScanOptions {
            policy: Policy::All,
            ..Default::default()
        },
    );
}

#[test]
fn a_structural_yaml_trail_keep_outlives_policy_all() {
    let options = ScanOptions {
        policy: Policy::All,
        keep_regex: vec!["KEEPME".to_owned()],
        ..Default::default()
    };
    let source = b"k: |\n  a\n# shallow\n\n  # KEEPME\nz: 1\n";
    let report = scan(source, Language::Yaml, options.clone());
    assert_eq!(
        report.comments[0].disposition(),
        &Disposition::Keep {
            reason: STRUCTURAL.to_owned()
        }
    );
    yaml_layouts_write(source, source, options);
}

#[test]
fn a_structural_yaml_trail_keep_follows_a_nested_owner() {
    let source = b"outer:\n  inner: |\n    x\n  # shallow\n    # yamllint disable\nz: 1\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert_eq!(
        report.comments[0].disposition(),
        &Disposition::Keep {
            reason: STRUCTURAL.to_owned()
        }
    );
    yaml_layouts_write(source, source, ScanOptions::default());
    yaml_layouts_write(
        b"outer:\n  inner: |\n    x\n  # shallow\n   # yamllint disable\nz: 1\n",
        b"outer:\n  inner: |\n    x\n   # yamllint disable\nz: 1\n",
        ScanOptions::default(),
    );
}

#[test]
fn a_structural_yaml_trail_keep_survives_crlf_line_endings() {
    let source = b"k: |\r\n  a\r\n# shallow\r\n  # yamllint disable\r\nz: 1\r\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert_eq!(
        report.comments[0].disposition(),
        &Disposition::Keep {
            reason: STRUCTURAL.to_owned()
        }
    );
    yaml_layouts_write(source, source, ScanOptions::default());
}

#[test]
fn a_kept_yaml_trail_comment_shallower_than_the_content_shields_the_rest() {
    yaml_layouts_write(
        b"k: |\n  a\n# shallow\n# yamllint disable\n  # deeper\nz: 1\n",
        b"k: |\n  a\n# yamllint disable\nz: 1\n",
        ScanOptions::default(),
    );
}

#[test]
fn every_unterminated_yaml_construct_stops_a_fix_until_it_is_forced() {
    for source in [
        b"a: \"unclosed # not a comment\n".as_slice(),
        b"a: 'unclosed # not a comment\n".as_slice(),
        b"a: \"first line\n  second line\n".as_slice(),
    ] {
        let result = transform(source, Language::Yaml, TransformOptions::default());
        assert!(
            !result.report.valid,
            "{:?} was accepted",
            String::from_utf8_lossy(source)
        );
        assert!(
            result
                .report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unterminated-string"),
            "{:?} reported {:?}",
            String::from_utf8_lossy(source),
            result.report.diagnostics
        );
        assert!(
            result.edits.is_empty(),
            "{:?} was edited anyway",
            String::from_utf8_lossy(source)
        );
        assert!(
            result.report.comments.is_empty(),
            "{:?} found {:?}",
            String::from_utf8_lossy(source),
            result.report.comments
        );
    }
    let forced = transform(
        b"# note\na: \"unclosed\n",
        Language::Yaml,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"\na: \"unclosed\n");
}

#[test]
fn yaml_tool_directives_are_protected() {
    let source = b"# yaml-language-server: $schema=https://example.test/schema.json\n\
# yamllint disable-line rule:line-length\n\
# renovate: datasource=docker depName=alpine\n\
# checkov:skip=CKV_AWS_20:public by design\n\
# trivy:ignore:AVD-AWS-0089\n\
# nosec\n\
# kics-scan ignore-line\n\
# @schema type: string\n\
# prettier-ignore\n\
# noqa\n\
# ordinary\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let kinds: Vec<CommentKind> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        [
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Line,
        ],
        "{:?}",
        report.comments
    );
    assert_eq!(removable(&report), 1);
    let prose =
        b"# yamllintish note\n# noseclike note\n# kics-scanning note\n# a note about @schema\n";
    let report = scan(prose, Language::Yaml, ScanOptions::default());
    assert_eq!(removable(&report), 4, "{:?}", report.comments);
}

#[test]
fn a_yaml_hash_bang_line_is_a_preamble_only_at_the_first_byte() {
    let source = b"#!/usr/bin/env ansible-playbook\nkey: 1 # yes\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert_eq!(removable(&report), 1);

    let later = b"key: 1\n#!/usr/bin/env ansible-playbook\n";
    let report = scan(later, Language::Yaml, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Line);
    assert_eq!(removable(&report), 1);
}

#[test]
fn yaml_multi_line_constructs_survive_crlf_line_endings() {
    let source = b"a: \"first # no\r\n  second # no\"\r\nb: 'x # no\r\n  y'\r\nblock: |\r\n  # no\r\n  body\r\nc: 1 # yes\r\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(source, b"# yes"));
    assert_eq!(report.comments[0].span.end, source.len() - b"\r\n".len());
}

#[test]
fn a_yaml_tab_separates_a_comment_but_never_indents_a_line() {
    let source = b"block: |\n  \t# still the body\n  text\nafter: 1\t# yes\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(source, b"# yes"));
}

#[test]
fn yaml_directive_lines_and_flow_collections_keep_the_one_comment_rule() {
    let source = b"%YAML 1.2\n%TAG !e! tag:example.test,2000:app/\n---\nflow: [a, \"b # no\", 'c # no'] # yes\nmap: {x: 1} # also yes\n";
    let report = scan(source, Language::Yaml, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let starts: Vec<usize> = report
        .comments
        .iter()
        .map(|comment| comment.span.start)
        .collect();
    assert_eq!(
        starts,
        [
            offset_of(source, b"# yes"),
            offset_of(source, b"# also yes")
        ],
        "{:?}",
        report.comments
    );
}

#[test]
fn yaml_is_detected_from_its_extensions_and_reserved_names() {
    for name in ["ci.yml", "docker-compose.yaml", ".pre-commit-config.yaml"] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.dialect, found.reason),
            (Language::Yaml, Dialect::Standard, "extension"),
            "`{name}`"
        );
    }
    for name in [".clang-format", ".clang-tidy", ".yamllint"] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.dialect, found.reason),
            (Language::Yaml, Dialect::Standard, "reserved-filename"),
            "`{name}`"
        );
    }
    assert!(detect_language(Some(Path::new("clang-format")), b"").is_none());
}

#[test]
fn yaml_layouts_leave_a_line_columns_or_nothing() {
    let source = b"# alone\nkey: 1 # trailing\n";
    let lines = transform(source, Language::Yaml, TransformOptions::default());
    assert_eq!(lines.output, b"\nkey: 1 \n");
    let columns = transform(
        source,
        Language::Yaml,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nkey: 1 {}\n", " ".repeat(7), " ".repeat(10));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::Yaml,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"key: 1\n");
}

#[test]
fn conservative_policy_and_force_protected_are_ordered() {
    let source = b"#!/usr/bin/env node\n// SPDX-License-Identifier: MIT\n// ordinary\n";
    let legal = scan(
        source,
        Language::JavaScript,
        ScanOptions {
            policy: Policy::Conservative,
            ..Default::default()
        },
    );
    assert_eq!(removable(&legal), 1);
    let all = scan(
        source,
        Language::JavaScript,
        ScanOptions {
            policy: Policy::All,
            ..Default::default()
        },
    );
    assert_eq!(removable(&all), 2);
    let forced = scan(
        source,
        Language::JavaScript,
        ScanOptions {
            policy: Policy::All,
            force_protected: true,
            ..Default::default()
        },
    );
    assert_eq!(removable(&forced), 3);
}

#[test]
fn byte_preservation_and_layouts() {
    let source = b"\xef\xbb\xbfa\xff/*\xe4\xb8\xad*/b\r\n";
    let lines = transform(source, Language::C, TransformOptions::default());
    assert_eq!(lines.output, b"\xef\xbb\xbfa\xff b\r\n");
    let columns = transform(
        source,
        Language::C,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    assert!(columns.output.starts_with(b"\xef\xbb\xbfa\xff"));
    assert!(columns.output.ends_with(b"b\r\n"));

    let mixed_utf8 = transform(
        b"x/*\xe4\xb8\xad\xff*/y",
        Language::C,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    assert_eq!(mixed_utf8.output, b"x       y");
}

#[test]
fn an_unterminated_literal_is_named_after_its_construct() {
    let cases: &[(Language, &[u8], &str)] = &[
        (
            Language::Rust,
            b"let s = \"unclosed // not a comment\n",
            "unterminated string",
        ),
        (
            Language::Rust,
            "let c = '\u{e4}\\';\n".as_bytes(),
            "unterminated character literal",
        ),
        (
            Language::Go,
            b"s := \"unclosed // not a comment\n",
            "unterminated string or rune literal",
        ),
        (
            Language::Go,
            b"r := 'x // not a comment\n",
            "unterminated string or rune literal",
        ),
        (
            Language::Css,
            b"a::before { content: \"unclosed\n",
            "unterminated CSS string",
        ),
        (
            Language::Css,
            b"a::before { content: 'unclosed\n",
            "unterminated CSS string",
        ),
        (
            Language::Jsonc,
            b"{ \"key: 1 }\n",
            "unterminated JSON string",
        ),
        (
            Language::Jsonc,
            b"{ 'key: 1 }\n",
            "unterminated JSON string",
        ),
        (
            Language::Kotlin,
            b"val c = 'x // not a comment\n",
            "unterminated Kotlin character literal",
        ),
        (
            Language::C,
            b"const char *s = \"unclosed\n",
            "unterminated string or character literal",
        ),
        (
            Language::Rust,
            b"let s = r\"unclosed\n",
            "unterminated Rust raw string",
        ),
        (
            Language::Yaml,
            b"key: \"unclosed # not a comment\n",
            "unterminated YAML double-quoted scalar",
        ),
        (
            Language::Yaml,
            b"key: 'unclosed # not a comment\n",
            "unterminated YAML single-quoted scalar",
        ),
    ];
    for (language, source, message) in cases {
        let report = scan(source, *language, ScanOptions::default());
        assert!(!report.valid, "{language:?} {source:?} should not be valid");
        assert_eq!(
            report
                .diagnostics
                .iter()
                .map(|diagnostic| diagnostic.message.as_str())
                .collect::<Vec<_>>(),
            vec![*message],
            "{language:?} {source:?}",
        );
        assert_eq!(report.diagnostics[0].code, "unterminated-string");
    }
}

#[test]
fn jsonc_reads_a_single_quoted_json5_string() {
    let source = b"{ 'note': '// not a comment', \"other\": 1 } // remove\n";
    let report = scan(source, Language::Jsonc, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        source.len() - b"// remove\n".len()
    );
}

#[test]
fn a_rust_lifetime_opens_no_character_literal() {
    let source = b"let r: &'a str = s; // remove\n";
    let report = scan(source, Language::Rust, ScanOptions::default());
    assert!(report.valid);
    assert!(report.diagnostics.is_empty());
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span,
        ByteSpan::new(source.len() - b"// remove\n".len(), source.len() - 1)
    );
}

#[test]
fn a_unicode_rust_lifetime_or_loop_label_opens_no_character_literal() {
    for source in [
        "fn f<'\u{e4}>() {} // remove\n".as_bytes(),
        "'\u{e4}: loop { break '\u{e4} } // remove\n".as_bytes(),
    ] {
        let report = scan(source, Language::Rust, ScanOptions::default());
        assert!(report.valid, "{source:?}: {:?}", report.diagnostics);
        assert!(
            report.diagnostics.is_empty(),
            "{source:?}: {:?}",
            report.diagnostics
        );
        assert_eq!(report.comments.len(), 1, "{source:?}");
        assert_eq!(
            report.comments[0].span,
            ByteSpan::new(source.len() - b"// remove\n".len(), source.len() - 1),
            "{source:?}"
        );
        assert!(report.comments[0].action().removes(), "{source:?}");
    }
}

#[test]
fn a_character_literal_never_reaches_across_a_line_terminator() {
    let crossing: &[(Language, &[u8])] = &[
        (Language::Rust, "let a = '\n'; // remove\n".as_bytes()),
        (Language::Rust, "let a = '\\\n'; // remove\n".as_bytes()),
        (Language::Ocaml, "let c = '\n' (* remove *)\n".as_bytes()),
        (Language::Ocaml, "let c = '\\\n' (* remove *)\n".as_bytes()),
    ];
    for (language, source) in crossing {
        let report = scan(source, *language, ScanOptions::default());
        assert!(
            report.valid,
            "{language:?} {source:?}: {:?}",
            report.diagnostics
        );
        assert_eq!(report.comments.len(), 1, "{language:?} {source:?}");
        assert!(
            report.comments[0].action().removes(),
            "{language:?} {source:?}"
        );
    }

    let closed: &[(Language, &[u8])] = &[
        (Language::Rust, "let a = 'x'; // remove\n".as_bytes()),
        (Language::Rust, "let a = '\\n'; // remove\n".as_bytes()),
        (Language::Rust, "let a = '\u{e4}'; // remove\n".as_bytes()),
        (Language::Rust, "let a = '/'; // remove\n".as_bytes()),
        (Language::Ocaml, "let c = 'x' (* remove *)\n".as_bytes()),
        (Language::Ocaml, "let c = '\\n' (* remove *)\n".as_bytes()),
    ];
    for (language, source) in closed {
        let report = scan(source, *language, ScanOptions::default());
        assert!(
            report.valid,
            "{language:?} {source:?}: {:?}",
            report.diagnostics
        );
        assert_eq!(report.comments.len(), 1, "{language:?} {source:?}");
    }

    let unterminated = "let a = '\u{e4}\\'; // not a comment\n".as_bytes();
    let report = scan(unterminated, Language::Rust, ScanOptions::default());
    assert!(!report.valid, "{:?}", report.diagnostics);
    assert_eq!(report.diagnostics.len(), 1, "{:?}", report.diagnostics);
    assert_eq!(
        report.diagnostics[0].span,
        ByteSpan::new(8, unterminated.len() - 1)
    );

    let across = "let a = '\u{e4}\n'; // remove\n".as_bytes();
    let report = scan(across, Language::Rust, ScanOptions::default());
    assert!(report.valid, "{:?}", report.diagnostics);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(15, 24));
    assert!(report.comments[0].action().removes());

    for quiet in [
        "let a = '\u{e4}aaaaaa'; // remove\n".as_bytes(),
        "let a = 'x\n'; // remove\n".as_bytes(),
    ] {
        let report = scan(quiet, Language::Rust, ScanOptions::default());
        assert!(report.valid, "{quiet:?}: {:?}", report.diagnostics);
        assert_eq!(report.comments.len(), 1, "{quiet:?}");
    }
}

#[test]
fn an_unterminated_rust_raw_string_is_an_error_to_the_end_of_the_file() {
    for source in [
        b"let s = r\"unclosed\n".as_slice(),
        b"let s = r#\"unclosed // not a comment\n".as_slice(),
    ] {
        let report = scan(source, Language::Rust, ScanOptions::default());
        assert!(!report.valid, "{source:?}");
        assert!(report.comments.is_empty(), "{source:?}");
        assert_eq!(report.diagnostics.len(), 1, "{source:?}");
        assert_eq!(
            report.diagnostics[0].span,
            ByteSpan::new(b"let s = ".len(), source.len()),
            "{source:?}",
        );
    }
}

#[test]
fn a_byte_order_mark_does_not_hide_the_first_line() {
    let python = b"\xef\xbb\xbf#!/usr/bin/env python3\nx = 1\n";
    let report = scan(python, Language::Python, ScanOptions::default());
    assert_eq!(report.comments.len(), 1);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert!(!report.comments[0].action().removes());
    assert_eq!(
        transform(python, Language::Python, TransformOptions::default()).output,
        python
    );

    let lua = b"\xef\xbb\xbf#!/usr/bin/lua\nx = 1\n";
    let report = scan(lua, Language::Lua, ScanOptions::default());
    assert_eq!(report.comments.len(), 1);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert_eq!(report.comments[0].span, ByteSpan::new(3, lua.len() - 7));
    assert_eq!(
        transform(lua, Language::Lua, TransformOptions::default()).output,
        lua
    );

    let lua_comment = b"\xef\xbb\xbf# not a shebang\nx = 1\n";
    let report = scan(lua_comment, Language::Lua, ScanOptions::default());
    assert_eq!(report.comments.len(), 1);
    assert_eq!(report.comments[0].kind, CommentKind::Line);
    assert!(report.comments[0].action().removes());

    let shell = b"\xef\xbb\xbf#!/bin/sh\necho 1\n";
    let report = scan(shell, Language::Shell, ScanOptions::default());
    assert!(report.comments.is_empty());

    let dart = b"\xef\xbb\xbf#!/usr/bin/env dart\nvoid main() {}\n";
    let report = scan(dart, Language::Dart, ScanOptions::default());
    assert!(report.comments.is_empty(), "{:?}", report.comments);
    assert_eq!(
        transform(dart, Language::Dart, TransformOptions::default()).output,
        dart
    );

    let javascript = b"\xef\xbb\xbf#!/usr/bin/env node\nlet x = 1;\n";
    let report = scan(javascript, Language::JavaScript, ScanOptions::default());
    assert!(report.comments.is_empty(), "{:?}", report.comments);
    assert_eq!(
        transform(
            javascript,
            Language::JavaScript,
            TransformOptions::default()
        )
        .output,
        javascript
    );

    for (language, source) in [
        (
            Language::Dart,
            b"#!/usr/bin/env dart\nvoid main() {}\n".as_slice(),
        ),
        (
            Language::JavaScript,
            b"#!/usr/bin/env node\nlet x = 1;\n".as_slice(),
        ),
    ] {
        let report = scan(source, language, ScanOptions::default());
        assert_eq!(report.comments.len(), 1, "{language:?}");
        assert_eq!(
            report.comments[0].kind,
            CommentKind::Shebang,
            "{language:?}"
        );
        assert!(!report.comments[0].action().removes(), "{language:?}");
    }
}

#[test]
fn a_keyword_directive_survives_a_missing_argument() {
    let kept: &[(Language, &[u8])] = &[
        (Language::Toml, b"#:schema\nkey = 1\n"),
        (Language::Shell, b"# shellcheck\ncat x\n"),
        (Language::Shell, b"# hadolint\nRUN true\n"),
    ];
    for (language, source) in kept {
        let report = scan(source, *language, ScanOptions::default());
        assert_eq!(report.comments.len(), 1, "{source:?}");
        assert_eq!(
            report.comments[0].kind,
            CommentKind::Directive,
            "{source:?}"
        );
        assert!(!report.comments[0].action().removes(), "{source:?}");
    }
    let removed: &[(Language, &[u8])] = &[
        (Language::Toml, b"#:schemata are plural\nkey = 1\n"),
        (Language::Shell, b"# shellcheckish note\ncat x\n"),
    ];
    for (language, source) in removed {
        let report = scan(source, *language, ScanOptions::default());
        assert_eq!(report.comments.len(), 1, "{source:?}");
        assert!(report.comments[0].action().removes(), "{source:?}");
    }
}

#[test]
fn javascript_reads_a_vertical_tab_as_whitespace() {
    for (language, dialect) in [
        (Language::JavaScript, Dialect::Jsx),
        (Language::TypeScript, Dialect::Tsx),
    ] {
        let source = b"let ok = a\x0b<b; // remove\n";
        let report = scan(source, language, options(dialect));
        assert!(report.valid, "{language:?}");
        assert!(report.diagnostics.is_empty(), "{language:?}");
        assert_eq!(report.comments.len(), 1, "{language:?}");
        assert_eq!(
            report.comments[0].span.start,
            source.len() - b"// remove\n".len(),
            "{language:?}",
        );
    }
    let source = b"\x0b--> remove\nlet x = 1;\n";
    let report = scan(source, Language::JavaScript, ScanOptions::default());
    assert_eq!(report.comments.len(), 1);
    assert_eq!(report.comments[0].span, ByteSpan::new(1, 11));
}

#[test]
fn a_shell_heredoc_delimiter_ends_at_a_redirection() {
    let source = b"cat <<EOF>out\ndata\nEOF\n# remove\n";
    let report = scan(source, Language::Shell, ScanOptions::default());
    assert!(report.valid);
    assert!(report.diagnostics.is_empty());
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        source.len() - b"# remove\n".len()
    );
}

#[test]
fn a_cpp_raw_string_needs_its_delimiter_and_its_boundary() {
    let vertical_tab = b"R\"a\x0bb(x\ny)a\x0bb\" // remove\n";
    let report = scan(vertical_tab, Language::Cpp, ScanOptions::default());
    assert!(!report.valid);
    assert!(report.comments.is_empty());
    assert_eq!(report.diagnostics.len(), 2);

    let identifier = b"aR\"(x)\" // remove\n";
    let report = scan(identifier, Language::Cpp, ScanOptions::default());
    assert!(report.valid);
    assert_eq!(report.comments.len(), 1);
    assert_eq!(
        report.comments[0].span.start,
        identifier.len() - b"// remove\n".len()
    );
}

#[test]
fn php_opens_code_only_at_a_real_opening_tag() {
    let source = b"<?xml version=\"1.0\" ?>\n<p># not a comment</p>\n<?php echo 1; // remove\n?>\n<?= $x // also remove\n?>\n<p>/* still html */</p>\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let starts: Vec<usize> = report
        .comments
        .iter()
        .map(|comment| comment.span.start)
        .collect();
    assert_eq!(
        starts,
        [
            offset_of(source, b"// remove"),
            offset_of(source, b"// also remove"),
        ],
        "{:?}",
        report.comments
    );
    assert_eq!(removable(&report), 2);
}

#[test]
fn a_php_close_tag_ends_a_line_comment_and_swallows_one_newline() {
    let source = b"<?php // note ?>tail\n<?php # hash ?>\n<p>x</p>\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span,
        ByteSpan::new(6, offset_of(source, b"?>tail"))
    );
    assert_eq!(
        report.comments[1].span,
        ByteSpan::new(
            offset_of(source, b"# hash"),
            offset_of(source, b"?>\n<p>x</p>")
        )
    );
    let stripped = transform(source, Language::Php, TransformOptions::default());
    assert_eq!(stripped.output, b"<?php ?>tail\n<?php ?>\n<p>x</p>\n");
}

#[test]
fn a_php_attribute_is_not_a_comment() {
    let source = b"<?php\n#[Attribute(\"# not a comment\")]\nclass A {}\n# remove\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(source, b"# remove")
    );
}

#[test]
fn php_comment_forms_carry_their_kinds() {
    let source =
        b"<?php\n/** doc */\n/**/\n/**not doc*/\n/*! not doxygen */\n/* block */\n// line\n/// line too\n# hash\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let kinds: Vec<CommentKind> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        [
            CommentKind::DocBlock,
            CommentKind::Block,
            CommentKind::Block,
            CommentKind::Block,
            CommentKind::Block,
            CommentKind::Line,
            CommentKind::Line,
            CommentKind::Line,
        ],
        "{:?}",
        report.comments
    );
    assert_eq!(removable(&report), 8);
}

#[test]
fn php_strings_and_heredocs_hide_comment_openers() {
    let source = b"<?php\n$a = 'it\\'s // not a comment';\n$b = \"x # not one {$y /* nor this */} z\";\n$c = `ls // no`;\n$d = <<<EOT\n// not a comment\nEOT;\n$e = <<<'NOW'\n# not one either\nNOW;\n// remove\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(source, b"// remove")
    );
}

#[test]
fn a_php_interpolation_ends_where_its_own_braces_balance() {
    let source =
        b"<?php\n$a = \"x{$b['}']}y\"; // remove\n$c = \"x{$d /* } */}y\"; // remove too\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let starts: Vec<usize> = report
        .comments
        .iter()
        .map(|comment| comment.span.start)
        .collect();
    assert_eq!(
        starts,
        [
            offset_of(source, b"// remove"),
            offset_of(source, b"// remove too"),
        ],
        "{:?}",
        report.comments
    );
}

#[test]
fn a_php_heredoc_ends_only_at_its_own_label() {
    let source = b"<?php\n$a = <<<EOT\n  body\n  EOT;\n$b = <<<\"HTML\"\n<div><!-- x --></div>\nHTML;\n$c = f(<<<'X'\ntext\nX);\n$d = <<<EOT\nEOTX is not the end\nEOT\n// remove\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(source, b"// remove")
    );
}

#[test]
fn a_php_close_tag_inside_a_literal_leaves_no_code() {
    let source = b"<?php $s = \"?> not html\"; $t = '?>'; /* ?> */ echo <<<EOT\n?> still the body\nEOT;\n// remove\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let starts: Vec<usize> = report
        .comments
        .iter()
        .map(|comment| comment.span.start)
        .collect();
    assert_eq!(
        starts,
        [
            offset_of(source, b"/* ?> */"),
            offset_of(source, b"// remove")
        ],
        "{:?}",
        report.comments
    );
}

#[test]
fn a_php_hash_bang_line_is_a_preamble_only_at_the_first_byte() {
    let source = b"#!/usr/bin/env php\n<?php // remove\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert!(!report.comments[0].action().removes());
    assert_eq!(removable(&report), 1);
    assert_eq!(
        transform(source, Language::Php, TransformOptions::default()).output,
        b"#!/usr/bin/env php\n<?php \n"
    );

    let later = b"<p>x</p>\n#!/usr/bin/env php\n<?php // remove\n";
    let report = scan(later, Language::Php, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Line);
}

#[test]
fn php_multi_line_constructs_survive_crlf_line_endings() {
    let source =
        b"<?php // note\r\n/* multi\r\nline */\r\n$s = <<<EOT\r\n// body\r\nEOT;\r\n?>\r\n<p>x</p>\r\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.end,
        offset_of(source, b"\r\n/* multi")
    );
    assert_eq!(
        report.comments[1].span,
        ByteSpan::new(
            offset_of(source, b"/* multi"),
            offset_of(source, b"\r\n$s = ")
        )
    );
}

#[test]
fn every_unterminated_php_construct_stops_a_fix_until_it_is_forced() {
    let cases: &[(&[u8], &str, &str)] = &[
        (
            b"<?php /* unclosed // not a comment\n",
            "unterminated-comment",
            "unterminated PHP block comment",
        ),
        (
            b"<?php $s = 'unclosed // not a comment\n",
            "unterminated-string",
            "unterminated PHP single-quoted string",
        ),
        (
            b"<?php $s = \"unclosed // not a comment\n",
            "unterminated-string",
            "unterminated PHP double-quoted string",
        ),
        (
            b"<?php $s = `unclosed // not a comment\n",
            "unterminated-string",
            "unterminated PHP backtick string",
        ),
        (
            b"<?php $s = <<<EOT\n// not a comment\n",
            "unterminated-string",
            "unterminated PHP heredoc",
        ),
        (
            b"<?php $s = <<<'NOW'\n# not a comment\n",
            "unterminated-string",
            "unterminated PHP nowdoc",
        ),
    ];
    for (source, code, message) in cases {
        let result = transform(source, Language::Php, TransformOptions::default());
        assert!(!result.report.valid, "{source:?} was accepted");
        assert_eq!(
            result
                .report
                .diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.message.as_str()))
                .collect::<Vec<_>>(),
            vec![(*code, *message)],
            "{source:?}",
        );
        assert!(result.edits.is_empty(), "{source:?} was edited anyway");
    }
    let forced = transform(
        b"<?php // note\n$s = 'unclosed\n",
        Language::Php,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"<?php \n$s = 'unclosed\n");
}

#[test]
fn php_tool_directives_are_protected() {
    let source = b"<?php\n// phpcs:ignore Squiz.Commenting.FunctionComment\n# phpcs:disable\n// @phpstan-ignore-next-line\n/** @psalm-suppress InvalidReturnType */\n// @codeCoverageIgnoreStart\n// noinspection PhpUnusedLocalVariableInspection\n// ordinary\n";
    let report = scan(source, Language::Php, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let kinds: Vec<CommentKind> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        [
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Line,
        ],
        "{:?}",
        report.comments
    );
    assert_eq!(removable(&report), 1);
    let prose = b"<?php\n// phpcsish note\n// @psalm-suppressish note\n";
    let report = scan(prose, Language::Php, ScanOptions::default());
    assert_eq!(removable(&report), 2, "{:?}", report.comments);
}

#[test]
fn php_is_detected_from_its_extensions_and_its_shebang() {
    for name in ["index.php", "page.phtml", "case.phpt"] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.dialect, found.reason),
            (Language::Php, Dialect::Standard, "extension"),
            "`{name}`"
        );
    }
    let piped = detect_language(None, b"#!/usr/bin/env php\n<?php\n")
        .expect("a `#!` line naming php is detected");
    assert_eq!(
        (piped.language, piped.reason),
        (Language::Php, "shebang"),
        "{piped:?}"
    );
}

#[test]
fn php_layouts_leave_a_line_columns_or_nothing() {
    let source = b"<?php\n// alone\n$x = 1; // trailing\n";
    let lines = transform(source, Language::Php, TransformOptions::default());
    assert_eq!(lines.output, b"<?php\n\n$x = 1; \n");
    let columns = transform(
        source,
        Language::Php,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("<?php\n{}\n$x = 1; {}\n", " ".repeat(8), " ".repeat(11));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::Php,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"<?php\n$x = 1;\n");
}

#[test]
fn ruby_comment_forms_carry_their_kinds() {
    let source =
        b"# line\n=begin\ndocument\n=end\nx = 1 # trailing\n__END__\n# data, not a comment\n";
    let report = scan(source, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let kinds: Vec<CommentKind> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        [CommentKind::Line, CommentKind::Block, CommentKind::Line],
        "{:?}",
        report.comments
    );
    assert_eq!(
        report.comments[1].span,
        ByteSpan::new(
            offset_of(source, b"=begin"),
            offset_of(source, b"\nx = 1 # trailing")
        )
    );
    assert_eq!(removable(&report), 3);
    let stripped = transform(source, Language::Ruby, TransformOptions::default());
    assert_eq!(
        stripped.output,
        b"\n\n\n\nx = 1 \n__END__\n# data, not a comment\n"
    );
}

#[test]
fn a_ruby_embedded_document_and_data_marker_need_their_own_line() {
    let indented = b"x = 1\n  =begin\n# note\n";
    let report = scan(indented, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(indented, b"# note")
    );

    let word = b"=beginner = 1 # note\n";
    let report = scan(word, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(word, b"# note"));

    let inline = b"__END__ x\n# note\n";
    let report = scan(inline, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(inline, b"# note"));

    let marker = b"x = 1\n__END__\n# data\n";
    let report = scan(marker, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert!(report.comments.is_empty(), "{:?}", report.comments);
}

#[test]
fn ruby_literals_hide_comment_openers() {
    let cases: &[&[u8]] = &[
        b"x = 'a # opaque'  # remove\n",
        b"x = \"a # opaque\"  # remove\n",
        b"x = `echo # opaque`  # remove\n",
        b"x = :\"a # opaque\"  # remove\n",
        b"x = :'a # opaque'  # remove\n",
        b"x = ?#  # remove\n",
        b"x = %q(a # opaque)  # remove\n",
        b"x = %Q[a # opaque]  # remove\n",
        b"x = %(a # opaque)  # remove\n",
        b"x = %w[a # opaque]  # remove\n",
        b"x = %W{a # opaque}  # remove\n",
        b"x = %i(a # opaque)  # remove\n",
        b"x = %I(a # opaque)  # remove\n",
        b"x = %s(a # opaque)  # remove\n",
        b"x = %x(echo # opaque)  # remove\n",
        b"x = %r{a # opaque}  # remove\n",
        b"x = /a # opaque/  # remove\n",
        b"x = <<~EOS\n  a # opaque\nEOS\n# remove\n",
    ];
    for source in cases {
        let report = scan(source, Language::Ruby, ScanOptions::default());
        assert!(report.valid, "{source:?}: {:?}", report.diagnostics);
        assert_eq!(
            report.comments.len(),
            1,
            "{source:?}: {:?}",
            report.comments
        );
        assert_eq!(
            report.comments[0].span.start,
            offset_of(source, b"# remove"),
            "{source:?}"
        );
        assert_eq!(removable(&report), 1, "{source:?}");
    }
}

#[test]
fn a_ruby_interpolation_holds_real_comments() {
    let source = b"x = \"a#{ 1 + # inner\n  2 }b\" # trailing\n";
    let report = scan(source, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(source, b"# inner"));
    assert_eq!(
        report.comments[1].span.start,
        offset_of(source, b"# trailing")
    );
    assert_eq!(removable(&report), 2);

    let nested = b"x = \"a#{ \"b#{ c # deep\n }d\" }e\" # trailing\n";
    let report = scan(nested, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(nested, b"# deep"));
    assert_eq!(
        report.comments[1].span.start,
        offset_of(nested, b"# trailing")
    );
}

#[test]
fn a_ruby_question_mark_opens_a_character_literal_only_in_value_position() {
    let method = b"puts x.empty?# note\n";
    let report = scan(method, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(method, b"# note"));

    let ternary = b"y = a ? b : c # note\n";
    let report = scan(ternary, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(ternary, b"# note"));

    let literals = b"a = ?a\nb = ?\\n\nc = ?\\u{1F600}\nd = ?'\n# note\n";
    let report = scan(literals, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(literals, b"# note")
    );

    let word = b"a = b ?cd : e # note\n";
    let report = scan(word, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(word, b"# note"));
}

#[test]
fn a_ruby_global_variable_swallows_the_punctuation_that_names_it() {
    let punctuation = b"a = $\"\nb = $'\nc = $/\nd = $\\\ne = $;\n# note\n";
    let report = scan(punctuation, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(punctuation, b"# note")
    );

    let hash = b"a = $# note\n";
    let report = scan(hash, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(hash, b"# note"));
}

#[test]
fn a_ruby_percent_opens_a_literal_only_where_a_value_is_expected() {
    let nested = b"a = %w[x [y] # opaque]\n# note\n";
    let report = scan(nested, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(nested, b"# note"));

    let interpolating = b"a = %r{x#{ y # inner\n }z}\n# note\n";
    let report = scan(interpolating, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(interpolating, b"# inner")
    );

    for modulo in [
        b"a = b % c # note\n".as_slice(),
        b"a = b%c # note\n".as_slice(),
        b"a = b %= c # note\n".as_slice(),
    ] {
        let report = scan(modulo, Language::Ruby, ScanOptions::default());
        assert!(report.valid, "{modulo:?}: {:?}", report.diagnostics);
        assert_eq!(
            report.comments.len(),
            1,
            "{modulo:?}: {:?}",
            report.comments
        );
        assert_eq!(
            report.comments[0].span.start,
            offset_of(modulo, b"# note"),
            "{modulo:?}"
        );
    }
}

#[test]
fn a_ruby_percent_space_literal_opens_only_where_a_value_is_expected() {
    let literal = b"a = % x#opaque # note\n";
    let report = scan(literal, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(literal, b"# note"));

    let operator = b"a = b % c # note\n";
    let report = scan(operator, Language::Ruby, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(operator, b"# note")
    );
}

#[test]
fn a_ruby_alias_opens_a_symbol_literal_on_percent_s() {
    for opaque in [
        b"alias%s(baz # x) %s(bar)\n".as_slice(),
        b"alias %s(baz # x)\n".as_slice(),
        b"undef%s(baz # x)\n".as_slice(),
        b"undef %s(baz # x)\n".as_slice(),
        b"alias%s(a)%s(b # x)\n".as_slice(),
    ] {
        let report = scan(opaque, Language::Ruby, ScanOptions::default());
        assert!(report.valid, "{opaque:?}: {:?}", report.diagnostics);
        assert!(
            report.comments.is_empty(),
            "{opaque:?}: {:?}",
            report.comments
        );
    }

    for operator in [
        b"def%s(baz # x)\n".as_slice(),
        b"alias%w[baz # x]\n".as_slice(),
        b"alias%q(baz # x)\n".as_slice(),
        b"alias/baz # x/\n".as_slice(),
        b"undef%w[baz # x]\n".as_slice(),
    ] {
        let report = scan(operator, Language::Ruby, ScanOptions::default());
        assert!(report.valid, "{operator:?}: {:?}", report.diagnostics);
        assert_eq!(
            report.comments.len(),
            1,
            "{operator:?}: {:?}",
            report.comments
        );
        assert_eq!(
            report.comments[0].span.start,
            offset_of(operator, b"# x"),
            "{operator:?}"
        );
    }

    let operand = b"a = b %s(c) # x\n";
    let report = scan(operand, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(operand, b"# x"));
}

#[test]
fn a_ruby_slash_opens_a_regular_expression_only_where_a_value_is_expected() {
    let value = b"a = /x # opaque/\n# note\n";
    let report = scan(value, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(value, b"# note"));

    let command = b"puts /x # opaque/\n# note\n";
    let report = scan(command, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(command, b"# note"));

    let class = b"a = /[/] # opaque/i\n# note\n";
    let report = scan(class, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(class, b"# note"));

    for division in [
        b"a = b / c # note\n".as_slice(),
        b"a = b/c # note\n".as_slice(),
        b"a = b /= c # note\n".as_slice(),
    ] {
        let report = scan(division, Language::Ruby, ScanOptions::default());
        assert!(report.valid, "{division:?}: {:?}", report.diagnostics);
        assert_eq!(
            report.comments.len(),
            1,
            "{division:?}: {:?}",
            report.comments
        );
        assert_eq!(
            report.comments[0].span.start,
            offset_of(division, b"# note"),
            "{division:?}"
        );
    }
}

#[test]
fn ruby_heredocs_are_opaque_up_to_their_own_terminator() {
    let plain = b"a = <<EOS\n  EOS # opaque\nEOS\n# note\n";
    let report = scan(plain, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(plain, b"# note"));

    let squiggly = b"a = <<~EOS\n  body # opaque\n  EOS\n# note\n";
    let report = scan(squiggly, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(squiggly, b"# note")
    );

    let quoted = b"a = <<~'EOS'\n  #{ x } # opaque\n  EOS\n# note\n";
    let report = scan(quoted, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(quoted, b"# note"));

    let interpolating = b"a = <<~EOS\n  #{ x # inner\n  } # opaque\n  EOS\n# note\n";
    let report = scan(interpolating, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(interpolating, b"# inner")
    );
    assert_eq!(
        report.comments[1].span.start,
        offset_of(interpolating, b"# note")
    );

    let two = b"a(<<~A, <<~B)\n  one # opaque\n  A\n  two # opaque\n  B\n# note\n";
    let report = scan(two, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(two, b"# note"));
}

#[test]
fn a_ruby_heredoc_opened_inside_an_interpolation_takes_the_lines_under_the_line() {
    let single = b"puts \"#{ <<EOS }\"\n# not a comment\nEOS\n# note\n";
    let report = scan(single, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(single, b"# note"));
    let stripped = transform(single, Language::Ruby, TransformOptions::default());
    assert_eq!(
        stripped.output,
        b"puts \"#{ <<EOS }\"\n# not a comment\nEOS\n\n"
    );

    let two = b"puts \"#{ [<<A, <<B] }\"\n# a body\nA\n# b body\nB\n# note\n";
    let report = scan(two, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(two, b"# note"));

    let straddling = b"x(<<A, \"#{<<B}\")\n# a body\nA\n# b body\nB\n# note\n";
    let report = scan(straddling, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(straddling, b"# note")
    );

    let nested = b"puts \"#{ \"#{<<A}\" }\"\n# a body\nA\n# note\n";
    let report = scan(nested, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(nested, b"# note"));

    let squiggly = b"puts \"#{ <<~'A' }\"\n  # not a comment\n  A\n# note\n";
    let report = scan(squiggly, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(squiggly, b"# note")
    );

    let quoted = b"puts \"#{ <<-\"B\" }\"\n  # not a comment\n  B\n# note\n";
    let report = scan(quoted, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(quoted, b"# note"));

    let crlf = b"puts \"#{ <<EOS }\"\r\n# not a comment\r\nEOS\r\n# note\r\n";
    let report = scan(crlf, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(crlf, b"# note"));
}

#[test]
fn a_ruby_heredoc_opened_in_a_body_line_interpolation_is_read_before_that_body_resumes() {
    let source = b"puts <<A\nx #{<<B}\nA\nB\n# a body\nA\n# note\n";
    let report = scan(source, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(source, b"# note"));
    let stripped = transform(source, Language::Ruby, TransformOptions::default());
    assert_eq!(
        stripped.output,
        b"puts <<A\nx #{<<B}\nA\nB\n# a body\nA\n\n"
    );
}

#[test]
fn a_ruby_line_break_inside_an_interpolation_drains_the_whole_queue() {
    let source = b"x(<<A, \"#{<<B\n})\n# ??? body\nA\n# b body\nB\nputs 2 # inner\n";
    let report = scan(source, Language::Ruby, ScanOptions::default());
    assert!(!report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(source, b"# inner"));
    let codes: Vec<&str> = report
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    assert_eq!(
        codes,
        ["unterminated-interpolation", "unterminated-string"],
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn a_ruby_shift_operator_is_told_from_a_heredoc_by_where_it_stands() {
    let shift = b"a = b\na << c # note\nd = [1] << 2 # note\n";
    let report = scan(shift, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(removable(&report), 2);

    let tight = b"a <<c\n# opaque\nc\n# note\n";
    let report = scan(tight, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(tight, b"# note"));
}

#[test]
fn a_ruby_heredoc_terminator_may_be_spelled_with_digits() {
    let command = b"puts <<2\n# not a comment\n2\n# note\n";
    let report = scan(command, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(command, b"# note"));

    let line_start = b"<<2\n# not a comment\n2\n# note\n";
    let report = scan(line_start, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(line_start, b"# note")
    );

    let assigned = b"x = <<0\n# not a comment\n0\n# note\n";
    let report = scan(assigned, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(assigned, b"# note")
    );

    let dashed = b"puts <<-2\n# not a comment\n   2\n# note\n";
    let report = scan(dashed, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span.start, offset_of(dashed, b"# note"));

    let squiggly = b"puts <<~2\n  # not a comment\n  2\n# note\n";
    let report = scan(squiggly, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(squiggly, b"# note")
    );

    let digit_led = b"puts <<9x\n# not a comment\n9x\n# note\n";
    let report = scan(digit_led, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(digit_led, b"# note")
    );

    for shift in [
        b"a = [1]\na[0] <<2 # note\n".as_slice(),
        b"p 1 <<2 # note\n".as_slice(),
        b"@x <<2 # note\n".as_slice(),
        b"f() <<2 # note\n".as_slice(),
    ] {
        let report = scan(shift, Language::Ruby, ScanOptions::default());
        assert!(
            report.valid,
            "{shift:?} diagnostics: {:?}",
            report.diagnostics
        );
        assert_eq!(report.comments.len(), 1, "{shift:?} {:?}", report.comments);
        assert_eq!(
            report.comments[0].span.start,
            offset_of(shift, b"# note"),
            "{shift:?}",
        );
        assert_eq!(removable(&report), 1, "{shift:?}");
    }
}

#[test]
fn a_ruby_heredoc_opened_on_an_unterminated_last_line_is_reported() {
    let source = b"# note\nx = <<EOS";
    let result = transform(source, Language::Ruby, TransformOptions::default());
    assert!(
        !result.report.valid,
        "diagnostics: {:?}",
        result.report.diagnostics
    );
    assert_eq!(
        result
            .report
            .diagnostics
            .iter()
            .map(|diagnostic| (
                diagnostic.code.as_str(),
                diagnostic.span.start,
                diagnostic.span.end
            ))
            .collect::<Vec<_>>(),
        vec![(
            "unterminated-heredoc",
            offset_of(source, b"<<EOS"),
            source.len()
        )],
    );
    assert!(result.edits.is_empty(), "an unterminated file was edited");

    let two = b"a(<<A, <<B)";
    let report = scan(two, Language::Ruby, ScanOptions::default());
    assert!(!report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.span.start))
            .collect::<Vec<_>>(),
        vec![("unterminated-heredoc", offset_of(two, b"<<A"))],
    );
}

#[test]
fn every_unterminated_ruby_construct_stops_a_fix_until_it_is_forced() {
    let cases: &[(&[u8], &str, &str)] = &[
        (
            b"=begin\n# not a comment\n",
            "unterminated-comment",
            "unterminated Ruby embedded document",
        ),
        (
            b"x = 'unclosed # not a comment\n",
            "unterminated-string",
            "unterminated Ruby single-quoted string",
        ),
        (
            b"x = \"unclosed # not a comment\n",
            "unterminated-string",
            "unterminated Ruby double-quoted string",
        ),
        (
            b"x = `unclosed # not a comment\n",
            "unterminated-string",
            "unterminated Ruby backtick string",
        ),
        (
            b"x = /unclosed # not a comment\n",
            "unterminated-string",
            "unterminated Ruby regular expression",
        ),
        (
            b"x = %w[unclosed # not a comment\n",
            "unterminated-string",
            "unterminated Ruby percent literal",
        ),
        (
            b"x = <<~EOS\n# not a comment\n",
            "unterminated-heredoc",
            "unterminated Ruby here document",
        ),
        (
            b"x = <<~EOS",
            "unterminated-heredoc",
            "unterminated Ruby here document",
        ),
    ];
    for (source, code, message) in cases {
        let result = transform(source, Language::Ruby, TransformOptions::default());
        assert!(!result.report.valid, "{source:?} was accepted");
        assert_eq!(
            result
                .report
                .diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.message.as_str()))
                .collect::<Vec<_>>(),
            vec![(*code, *message)],
            "{source:?}",
        );
        assert!(result.edits.is_empty(), "{source:?} was edited anyway");
    }
    let interpolation = transform(
        b"x = \"a#{ 1\n",
        Language::Ruby,
        TransformOptions::default(),
    );
    assert!(!interpolation.report.valid);
    assert_eq!(
        interpolation
            .report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code.as_str())
            .collect::<Vec<_>>(),
        ["unterminated-interpolation", "unterminated-string"],
    );
    assert!(interpolation.edits.is_empty());

    let forced = transform(
        b"# note\nx = 'unclosed\n",
        Language::Ruby,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"\nx = 'unclosed\n");
}

#[test]
fn ruby_tool_directives_are_protected() {
    let source = b"# frozen_string_literal: true\n# warn_indent: true\n# shareable_constant_value: literal\n# typed: strict\n# rubocop:disable Style/Documentation\n# standard:disable Style/StringLiterals\n# ordinary\n";
    let report = scan(source, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let kinds: Vec<CommentKind> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        [
            CommentKind::LoadBearing,
            CommentKind::LoadBearing,
            CommentKind::LoadBearing,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Line,
        ],
        "{:?}",
        report.comments
    );
    assert_eq!(removable(&report), 1);
    let prose = b"x = 1\n# a note about rubocop:disable Style/Documentation\n# frozen_string_literalish note\n";
    let report = scan(prose, Language::Ruby, ScanOptions::default());
    assert_eq!(removable(&report), 2, "{:?}", report.comments);
}

#[test]
fn ruby_preamble_lines_are_kept_by_where_they_sit() {
    let source = b"#!/usr/bin/env ruby\n# encoding: utf-8\nx = 1\n# coding: utf-8\n";
    let report = scan(source, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let kinds: Vec<CommentKind> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        [
            CommentKind::Shebang,
            CommentKind::Encoding,
            CommentKind::Line
        ],
        "{:?}",
        report.comments
    );
    assert_eq!(removable(&report), 1);

    let later = b"x = 1\n#!/usr/bin/env ruby\n";
    let report = scan(later, Language::Ruby, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Line);

    let marked = b"\xef\xbb\xbf#!/usr/bin/env ruby\n# -*- coding: utf-8 -*-\n";
    let report = scan(marked, Language::Ruby, ScanOptions::default());
    let kinds: Vec<CommentKind> = report.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(
        kinds,
        [CommentKind::Shebang, CommentKind::Encoding],
        "{:?}",
        report.comments
    );
}

#[test]
fn ruby_multi_line_constructs_survive_crlf_line_endings() {
    let source = b"=begin\r\ndoc\r\n=end\r\nx = <<~EOS\r\n  body # opaque\r\n  EOS\r\n# note\r\n";
    let report = scan(source, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    let stripped = transform(source, Language::Ruby, TransformOptions::default());
    assert_eq!(
        stripped.output,
        b"\r\n\r\n\r\nx = <<~EOS\r\n  body # opaque\r\n  EOS\r\n\r\n"
    );

    let interpolated = b"x = \"a#{ 1 + # inner\r\n  2 }b\"\r\n";
    let report = scan(interpolated, Language::Ruby, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span,
        ByteSpan::new(
            offset_of(interpolated, b"# inner"),
            offset_of(interpolated, b"\r\n  2 }")
        )
    );
}

#[test]
fn ruby_is_detected_from_its_extensions_reserved_names_and_shebang() {
    for name in [
        "app.rb",
        "app.rbw",
        "tasks.rake",
        "gem.gemspec",
        "config.ru",
        "lib.podspec",
        "show.jbuilder",
        "tasks.thor",
        "app.rbi",
    ] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.dialect, found.reason),
            (Language::Ruby, Dialect::Standard, "extension"),
            "`{name}`"
        );
    }
    for name in [
        "Gemfile",
        "Rakefile",
        "Guardfile",
        "Capfile",
        "Vagrantfile",
        "Brewfile",
        "Podfile",
        "Fastfile",
        "Appfile",
        "Berksfile",
        "Thorfile",
        "Dangerfile",
        ".irbrc",
        ".pryrc",
    ] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.reason),
            (Language::Ruby, "reserved-filename"),
            "`{name}`"
        );
    }
    for interpreter in ["ruby", "jruby", "truffleruby"] {
        let line = format!("#!/usr/bin/env {interpreter}\n");
        let piped = detect_language(None, line.as_bytes())
            .unwrap_or_else(|| panic!("`{line:?}` is detected as nothing"));
        assert_eq!(
            (piped.language, piped.reason),
            (Language::Ruby, "shebang"),
            "`{interpreter}`"
        );
    }
}

#[test]
fn ruby_layouts_leave_a_line_columns_or_nothing() {
    let source = b"# alone\nx = 1 # trailing\n";
    let lines = transform(source, Language::Ruby, TransformOptions::default());
    assert_eq!(lines.output, b"\nx = 1 \n");
    let columns = transform(
        source,
        Language::Ruby,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nx = 1 {}\n", " ".repeat(7), " ".repeat(10));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::Ruby,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"x = 1\n");
}

#[test]
fn zig_comment_forms_carry_their_kinds() {
    let source = b"//! module\nconst x = 1; // line\n/// doc\n//// divider\nconst y = 2;\n";
    let report = scan(source, Language::Zig, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (0, 10, CommentKind::DocLine),
            (24, 31, CommentKind::Line),
            (32, 39, CommentKind::DocLine),
            (40, 52, CommentKind::Line),
        ],
    );
    assert_eq!(removable(&report), 4);
    let bang = scan(b"//!! module\n", Language::Zig, ScanOptions::default());
    assert_eq!(bang.comments[0].kind, CommentKind::DocLine);
}

#[test]
fn zig_has_no_block_comment() {
    let source = b"const a = 1 /* not a comment */ + 2;\n// remove\n";
    let report = scan(source, Language::Zig, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(source, b"// remove")
    );
    let result = transform(source, Language::Zig, TransformOptions::default());
    assert_eq!(result.output, b"const a = 1 /* not a comment */ + 2;\n\n");
}

#[test]
fn zig_literals_hide_comment_openers() {
    let source = b"const s = \"a // b\";\nconst c = '\\'';\nconst @\"id // x\" = 1;\nconst m =\n    \\\\ // not a comment\n;\n// remove\n";
    let report = scan(source, Language::Zig, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(source, b"// remove")
    );
    let placeholder = b"const s = \"{s} // opaque {d}\";\n// remove\n";
    let report = scan(placeholder, Language::Zig, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
}

#[test]
fn zig_multiline_string_literals_are_one_line_at_a_time() {
    let source = b"const a =\n    \\\\x // one\n    \\\\y \"z'\n;\nconst b = \\\\inline // two\n;\n// remove\n";
    let report = scan(source, Language::Zig, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(source, b"// remove")
    );
    let resumed = b"const a =\n    \\\\body // opaque\n;\n// remove\n";
    let report = scan(resumed, Language::Zig, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(resumed, b"// remove")
    );
    let single = b"const a = \\ // remove\n";
    let report = scan(single, Language::Zig, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(single, b"// remove")
    );
}

#[test]
fn every_unterminated_zig_construct_stops_a_fix_until_it_is_forced() {
    let cases: &[(&[u8], &str)] = &[
        (
            b"const s = \"unterminated // x\nconst t = 1;\n",
            "unterminated Zig string",
        ),
        (
            b"const c = 'a;\nconst t = 1;\n",
            "unterminated Zig character literal",
        ),
        (b"const s = \"unterminated", "unterminated Zig string"),
        (b"const c = 'a", "unterminated Zig character literal"),
        (
            b"const s = \"a\\\nconst t = 1;\n",
            "unterminated Zig string",
        ),
    ];
    for (source, message) in cases {
        let result = transform(source, Language::Zig, TransformOptions::default());
        assert!(!result.report.valid, "{source:?} was accepted");
        assert_eq!(
            result
                .report
                .diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.message.as_str()))
                .collect::<Vec<_>>(),
            vec![("unterminated-string", *message)],
            "{source:?}",
        );
        assert!(result.edits.is_empty(), "{source:?} was edited anyway");
    }

    let forced = transform(
        b"// note\nconst s = \"unclosed\n",
        Language::Zig,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"\nconst s = \"unclosed\n");
}

#[test]
fn zig_fmt_directives_are_protected() {
    let source = b"// zig fmt: off\n// zig fmt: on\n//zig fmt: off\n// ordinary\n";
    let report = scan(source, Language::Zig, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 4, "{:?}", report.comments);
    for comment in &report.comments[..3] {
        assert_eq!(comment.kind, CommentKind::Directive, "{comment:?}");
        assert!(!comment.action().removes(), "{comment:?}");
    }
    assert_eq!(report.comments[3].kind, CommentKind::Line);
    assert_eq!(removable(&report), 1);

    for near_miss in [
        b"/// zig fmt: off\n".as_slice(),
        b"//// zig fmt: off\n".as_slice(),
        b"// zig fmt: off please\n".as_slice(),
        b"//! zig fmt: off\n".as_slice(),
    ] {
        let report = scan(near_miss, Language::Zig, ScanOptions::default());
        assert_eq!(report.comments.len(), 1, "{near_miss:?}");
        assert_ne!(
            report.comments[0].kind,
            CommentKind::Directive,
            "{near_miss:?} was read as a directive"
        );
        assert_eq!(removable(&report), 1, "{near_miss:?}");
    }
}

#[test]
fn a_zig_file_has_no_shebang_line() {
    let source = b"#!/usr/bin/env zig\n// remove\n";
    let report = scan(source, Language::Zig, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Line);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(source, b"// remove")
    );
    assert!(
        detect_language(None, b"#!/usr/bin/env zig\n").is_none(),
        "a `#!` line naming zig detected a language"
    );
}

#[test]
fn zig_multi_line_constructs_survive_crlf_line_endings() {
    let source = b"//! module\r\nconst a =\r\n    \\\\body // opaque\r\n;\r\n/// doc\r\nconst b = 1; // remove\r\n";
    let result = transform(source, Language::Zig, TransformOptions::default());
    assert!(
        result.report.valid,
        "diagnostics: {:?}",
        result.report.diagnostics
    );
    assert_eq!(
        result.report.comments.len(),
        3,
        "{:?}",
        result.report.comments
    );
    assert_eq!(
        result.output,
        b"\r\nconst a =\r\n    \\\\body // opaque\r\n;\r\n\r\nconst b = 1; \r\n"
    );

    let unterminated = scan(
        b"const s = \"unclosed\r\nconst t = 1;\r\n",
        Language::Zig,
        ScanOptions::default(),
    );
    assert!(!unterminated.valid);
    assert_eq!(unterminated.diagnostics.len(), 1);
    assert_eq!(unterminated.diagnostics[0].code, "unterminated-string");
}

#[test]
fn zig_is_detected_from_its_extensions() {
    for name in ["main.zig", "build.zig", "build.zig.zon", "deps.zon"] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.dialect, found.reason),
            (Language::Zig, Dialect::Standard, "extension"),
            "`{name}`"
        );
    }
}

#[test]
fn zig_layouts_leave_a_line_columns_or_nothing() {
    let source = b"// alone\nconst x = 1; // trailing\n";
    let lines = transform(source, Language::Zig, TransformOptions::default());
    assert_eq!(lines.output, b"\nconst x = 1; \n");
    let columns = transform(
        source,
        Language::Zig,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nconst x = 1; {}\n", " ".repeat(8), " ".repeat(11));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::Zig,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"const x = 1;\n");
}

#[test]
fn r_comment_forms_carry_their_kinds() {
    let source = b"#' doc\nx <- 1 # line\n#'' still doc\n## ordinary\n";
    let report = scan(source, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (0, 6, CommentKind::DocLine),
            (14, 20, CommentKind::Line),
            (21, 34, CommentKind::DocLine),
            (35, 46, CommentKind::Line),
        ],
    );
    assert_eq!(removable(&report), 4);
}

#[test]
fn r_literals_hide_comment_openers() {
    let source = b"s <- \"a # b\"\nt <- 'c # d'\nn <- `e # f`\no <- 1 %g # h% 2\nr <- r\"(i # j)\"\nx <- 1 # remove\n";
    let report = scan(source, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span,
        ByteSpan::new(79, 87),
        "{:?}",
        report.comments
    );
    let braces = scan(
        b"s <- \"{x} # opaque {y}\"\n# remove\n",
        Language::R,
        ScanOptions::default(),
    );
    assert!(braces.valid, "diagnostics: {:?}", braces.diagnostics);
    assert_eq!(braces.comments.len(), 1, "{:?}", braces.comments);
}

#[test]
fn r_special_operators_are_opaque_to_the_end_of_their_line() {
    let source = b"x <- 1 %a # b% 2 # remove\ny <- 3 %in% c(1, 2) # also\n";
    let report = scan(source, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(17, 25), (46, 52)],
    );
    let escaped = scan(
        b"x <- 1 %a\\% 2 # remove\n",
        Language::R,
        ScanOptions::default(),
    );
    assert!(escaped.valid, "diagnostics: {:?}", escaped.diagnostics);
    assert_eq!(escaped.comments.len(), 1, "{:?}", escaped.comments);
    assert_eq!(
        escaped.comments[0].span.start,
        offset_of(b"x <- 1 %a\\% 2 # remove\n", b"# remove")
    );
}

#[test]
fn r_raw_strings_take_every_delimiter_and_dash_count() {
    let forms = b"a <- r\"(paren # x)\"\nb <- R\"[brack # x]\"\nc <- r\"{brace # x}\"\nd <- R'(single # x)'\ne <- 1 # remove\n";
    let report = scan(forms, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(88, 96));

    let dashes = b"a <- r\"--(dashes ) # x)--\"\nb <- r\"---[deep ]-- # x]---\"\nc <- 1 # remove\n";
    let report = scan(dashes, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(63, 71));

    let backslash = b"x <- r\"(a\\)\" # remove\n";
    let report = scan(backslash, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(13, 21));
}

#[test]
fn an_r_raw_string_prefix_needs_a_token_boundary() {
    let raw = b"z <- r\"(a \" b)\" # remove\n";
    let report = scan(raw, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(16, 24));

    let named = b"z <- xr\"(a \" b)\" # x\n";
    let report = scan(named, Language::R, ScanOptions::default());
    assert!(!report.valid, "{:?}", report.comments);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unterminated-string"),
        "{:?}",
        report.diagnostics
    );
    let dollar = b"l <- list(r = 1)\nl$r\"(a # b)\"\nx <- 1 # remove\n";
    let report = scan(dollar, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
}

#[test]
fn r_strings_and_backquoted_names_may_span_lines() {
    let source =
        b"s <- \"one\n# not a comment\ntwo\"\nn <- `three\n# nor this\nfour`\nx <- 1 # remove\n";
    let report = scan(source, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(67, 75));

    let raw = b"r\"(multi\nline # x)\"\ny <- 1 # remove\n";
    let report = scan(raw, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(27, 35));
}

#[test]
fn every_unterminated_r_construct_stops_a_fix_until_it_is_forced() {
    let cases: &[(&[u8], &str, &str)] = &[
        (
            b"x <- \"never closed # x\ny <- 1\n",
            "unterminated-string",
            "unterminated R string",
        ),
        (
            b"x <- r\"--(never closed # x)-\"\ny <- 1\n",
            "unterminated-string",
            "unterminated R raw string",
        ),
        (
            b"`odd # name <- 1\ny <- 2\n",
            "unterminated-identifier",
            "unterminated R backquoted name",
        ),
        (
            b"x <- 1 % 2\ny <- 3\n",
            "unterminated-operator",
            "unterminated R special operator",
        ),
    ];
    for (source, code, message) in cases {
        let result = transform(source, Language::R, TransformOptions::default());
        assert!(!result.report.valid, "{source:?} was accepted");
        assert_eq!(
            result
                .report
                .diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.message.as_str()))
                .collect::<Vec<_>>(),
            vec![(*code, *message)],
            "{source:?}",
        );
        assert!(result.edits.is_empty(), "{source:?} was edited anyway");
    }

    let forced = transform(
        b"# note\nx <- \"unclosed\n",
        Language::R,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"\nx <- \"unclosed\n");
}

#[test]
fn r_tool_directives_are_protected() {
    let source = b"# nolint\n# nolint start\n# nolint end\n# styler: off\n# styler: on\n# nocov\n# nocov start\n# nocov end\n# ordinary\n";
    let report = scan(source, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 9, "{:?}", report.comments);
    for comment in &report.comments[..8] {
        assert_eq!(comment.kind, CommentKind::Directive, "{comment:?}");
        assert!(!comment.action().removes(), "{comment:?}");
    }
    assert_eq!(report.comments[8].kind, CommentKind::Line);
    assert_eq!(removable(&report), 1);

    for near_miss in [
        b"# nocovish note\n".as_slice(),
        b"# a note about styler: off\n".as_slice(),
        b"# a note about nolint\n".as_slice(),
    ] {
        let report = scan(near_miss, Language::R, ScanOptions::default());
        assert_eq!(report.comments.len(), 1, "{near_miss:?}");
        assert_ne!(
            report.comments[0].kind,
            CommentKind::Directive,
            "{near_miss:?} was read as a directive"
        );
        assert_eq!(removable(&report), 1, "{near_miss:?}");
    }
}

#[test]
fn an_r_shebang_is_a_preamble_only_on_the_first_line() {
    let first = b"#!/usr/bin/env Rscript\n# ordinary\nx <- 1\n";
    let report = scan(first, Language::R, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert!(!report.comments[0].action().removes());
    assert_eq!(report.comments[1].kind, CommentKind::Line);
    assert_eq!(removable(&report), 1);

    let later = b"x <- 1\n#!/usr/bin/env Rscript\n";
    let report = scan(later, Language::R, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Line);
    assert_eq!(removable(&report), 1);
}

#[test]
fn r_multi_line_constructs_survive_crlf_line_endings() {
    let source = b"x <- \"a\r\nb\" # one\r\ny <- r\"(c\r\nd)\" # two\r\nz <- 3 # three\r\n";
    let result = transform(source, Language::R, TransformOptions::default());
    assert!(
        result.report.valid,
        "diagnostics: {:?}",
        result.report.diagnostics
    );
    assert_eq!(
        result
            .report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(12, 17), (34, 39), (48, 55)],
    );
    assert_eq!(
        result.output,
        b"x <- \"a\r\nb\" \r\ny <- r\"(c\r\nd)\" \r\nz <- 3 \r\n"
    );

    let never = scan(
        b"x <- \"unclosed\r\ny <- 1\r\n",
        Language::R,
        ScanOptions::default(),
    );
    assert!(!never.valid);
    assert_eq!(never.diagnostics[0].code, "unterminated-string");
    assert_eq!(never.diagnostics[0].span, ByteSpan::new(5, 24));

    let operator = scan(
        b"x <- 1 % 2\r\ny <- 3\r\n",
        Language::R,
        ScanOptions::default(),
    );
    assert!(!operator.valid);
    assert_eq!(operator.diagnostics[0].code, "unterminated-operator");
}

#[test]
fn r_is_detected_from_its_extension_reserved_name_and_shebang() {
    for name in ["analysis.R", "analysis.r", "src/model.R"] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.dialect, found.reason),
            (Language::R, Dialect::Standard, "extension"),
            "`{name}`"
        );
    }
    let profile = detect_language(Some(Path::new(".Rprofile")), b"").expect("`.Rprofile`");
    assert_eq!(
        (profile.language, profile.reason),
        (Language::R, "reserved-filename")
    );
    let rmd = detect_language(Some(Path::new("report.Rmd")), b"").expect("`.Rmd`");
    assert_eq!(
        (rmd.language, rmd.reason),
        (Language::Markdown, "extension"),
        "`.Rmd` is R Markdown, scanned as Markdown"
    );
    for name in [".Renviron", "Rprofile.site"] {
        assert!(
            detect_language(Some(Path::new(name)), b"").is_none(),
            "`{name}` was detected as a language"
        );
    }
    for line in [
        b"#!/usr/bin/env Rscript\n".as_slice(),
        b"#!/usr/local/bin/Rscript\n".as_slice(),
        b"#!/usr/bin/env r\n".as_slice(),
        b"#!/usr/bin/env -S r --vanilla\n".as_slice(),
    ] {
        let found = detect_language(None, line).unwrap_or_else(|| {
            panic!("{:?} is detected as nothing", String::from_utf8_lossy(line))
        });
        assert_eq!(
            (found.language, found.reason),
            (Language::R, "shebang"),
            "{:?}",
            String::from_utf8_lossy(line)
        );
    }
    assert!(
        detect_language(None, b"#!/usr/bin/awk -f\n").is_none(),
        "awk was read as R"
    );
    let perl = detect_language(None, b"#!/usr/bin/perl -w\n").expect("perl shebang");
    assert_eq!((perl.language, perl.reason), (Language::Perl, "shebang"));
}

#[test]
fn r_layouts_leave_a_line_columns_or_nothing() {
    let source = b"# alone\nx <- 1 # trailing\n";
    let lines = transform(source, Language::R, TransformOptions::default());
    assert_eq!(lines.output, b"\nx <- 1 \n");
    let columns = transform(
        source,
        Language::R,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nx <- 1 {}\n", " ".repeat(7), " ".repeat(10));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::R,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"x <- 1\n");
}

#[test]
fn dart_comment_forms_carry_their_kinds() {
    let source = b"/// doc line\n//// four slashes\n//! not dart\n/** doc block */\n/*! bang block */\n// line\nvar a = 1;\n";
    let report = scan(source, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (0, 12, CommentKind::DocLine),
            (13, 30, CommentKind::DocLine),
            (31, 43, CommentKind::Line),
            (44, 60, CommentKind::DocBlock),
            (61, 78, CommentKind::Block),
            (79, 86, CommentKind::Line),
        ]
    );
    assert_eq!(removable(&report), 6);
}

#[test]
fn dart_block_comments_nest() {
    let source = b"/* outer /* inner */ still outer */\nvar a = 1; // remove\n";
    let report = scan(source, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, 35));
    assert_eq!(report.comments[0].kind, CommentKind::Block);
    assert_eq!(report.comments[1].span, ByteSpan::new(47, 56));
}

#[test]
fn dart_string_literals_hide_comment_openers() {
    let source = b"var a = '// not';\nvar b = \"/* not */\";\nvar c = '''\n// not\n''';\nvar d = \"\"\"/* x */\"\"\";\nvar e = r'raw \\ // not';\nvar f = r\"\"\"raw3 // not\"\"\";\n// remove\n";
    let report = scan(source, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span,
        ByteSpan::new(offset_of(source, b"// remove"), source.len() - 1)
    );
    assert_eq!(removable(&report), 1);
}

#[test]
fn dart_raw_strings_take_no_escapes_and_no_interpolation() {
    let escaped = b"var a = r'a\\'; // remove\n";
    let report = scan(escaped, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(escaped, b"// remove")
    );

    let interpolated = b"var a = r'v: ${not} $x // not';\n// remove\n";
    let report = scan(interpolated, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(interpolated, b"// remove")
    );
}

#[test]
fn dart_raw_string_prefix_only_where_a_token_begins() {
    let source = b"var a = 1r'x\\';\nvar b = xr'x\\'; // still string';\n// remove\n";
    let report = scan(source, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(50, 59));

    for (source, raw) in [
        (b"var a = _r'x\\'; // hidden';\n".as_slice(), false),
        (b"var a = $r'x\\'; // hidden';\n".as_slice(), false),
        (b"var a = b.r'x\\'; // remove\n".as_slice(), true),
        (b"var a = 0x1r'x\\'; // remove\n".as_slice(), true),
    ] {
        let report = scan(source, Language::Dart, ScanOptions::default());
        assert!(report.valid, "{source:?}: {:?}", report.diagnostics);
        assert_eq!(report.comments.len(), usize::from(raw), "{source:?}");
    }
}

#[test]
fn dart_comments_inside_interpolation_are_comments() {
    let block = b"var a = 'v: ${1 /* c */ + 2}';\n// remove\n";
    let report = scan(block, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(16, 23));
    assert_eq!(report.comments[0].kind, CommentKind::Block);

    let line = b"var a = 'v: ${3 // c\n + 4}';\n// remove\n";
    let report = scan(line, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(16, 20));
    assert_eq!(report.comments[0].kind, CommentKind::Line);

    let identifier = b"var a = 'v: $x and $y // still string';\n// remove\n";
    let report = scan(identifier, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(identifier, b"// remove")
    );
}

#[test]
fn dart_unterminated_constructs_are_reported() {
    for (source, code, message) in [
        (
            b"var a = 1;\n/* outer /* inner */\n".as_slice(),
            "unterminated-comment",
            "unterminated Dart block comment",
        ),
        (
            b"var a = 'open\nvar b = 2;\n".as_slice(),
            "unterminated-string",
            "unterminated Dart string",
        ),
        (
            b"var a = '''open\nmore\n".as_slice(),
            "unterminated-string",
            "unterminated Dart multiline string",
        ),
        (
            b"var a = r'open\nvar b = 2;\n".as_slice(),
            "unterminated-string",
            "unterminated Dart raw string",
        ),
    ] {
        let result = transform(source, Language::Dart, TransformOptions::default());
        assert!(!result.report.valid, "{source:?} was called valid");
        assert_eq!(
            result
                .report
                .diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.message.as_str()))
                .collect::<Vec<_>>(),
            vec![(code, message)],
            "{source:?}",
        );
        assert!(result.edits.is_empty(), "{source:?} was edited anyway");
    }

    let open_interpolation = transform(
        b"var a = 'x ${1 + 2;\n",
        Language::Dart,
        TransformOptions::default(),
    );
    assert!(!open_interpolation.report.valid);
    assert_eq!(
        open_interpolation
            .report
            .diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.message.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (
                "unterminated-template-expression",
                "unterminated Dart string interpolation"
            ),
            ("unterminated-string", "unterminated Dart string"),
        ]
    );
    assert!(open_interpolation.edits.is_empty());

    let forced = transform(
        b"// note\nvar a = 'open\n",
        Language::Dart,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"\nvar a = 'open\n");
}

#[test]
fn dart_tool_and_language_directives_are_protected() {
    let source = b"// @dart = 2.12\n// dart format off\n// ignore_for_file: unused_import\nvar a = 1; // ignore: unused_local_variable\n// coverage:ignore-line\n// ordinary\n";
    let report = scan(source, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 6, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::LoadBearing);
    for comment in &report.comments[1..5] {
        assert_eq!(comment.kind, CommentKind::Directive, "{comment:?}");
    }
    for comment in &report.comments[..5] {
        assert!(!comment.action().removes(), "{comment:?}");
    }
    assert_eq!(report.comments[5].kind, CommentKind::Line);
    assert_eq!(removable(&report), 1);

    for near_miss in [
        b"// @dartish note\n".as_slice(),
        b"// @dart = two.twelve\n".as_slice(),
        b"/// @dart = 2.12\n".as_slice(),
        b"//   dart format off\n".as_slice(),
        b"/// dart format off\n".as_slice(),
        b"// dart format offish note\n".as_slice(),
        b"// a note about ignore: unused_import\n".as_slice(),
    ] {
        let report = scan(near_miss, Language::Dart, ScanOptions::default());
        assert_eq!(report.comments.len(), 1, "{near_miss:?}");
        assert!(
            !matches!(
                report.comments[0].kind,
                CommentKind::Directive | CommentKind::LoadBearing
            ),
            "{near_miss:?} was read as a directive"
        );
        assert_eq!(removable(&report), 1, "{near_miss:?}");
    }
}

#[test]
fn dart_script_tag_is_a_shebang_only_at_the_first_byte() {
    let source = b"#!/usr/bin/env dart\nvoid main() {} // remove\n";
    let report = scan(source, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, 19));
    assert!(!report.comments[0].action().removes());
    assert_eq!(removable(&report), 1);

    let later = b"var a = 1;\n#!/usr/bin/env dart\n// remove\n";
    let report = scan(later, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(later, b"// remove")
    );

    let symbols = b"var a = #foo;\nvar b = #+;\n// remove\n";
    let report = scan(symbols, Language::Dart, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        report.comments[0].span.start,
        offset_of(symbols, b"// remove")
    );
}

#[test]
fn dart_multi_line_constructs_survive_crlf_line_endings() {
    let source = b"/* block\r\nstill */\r\nvar a = '''x\r\ny''';\r\n// remove\r\n";
    let result = transform(source, Language::Dart, TransformOptions::default());
    assert!(
        result.report.valid,
        "diagnostics: {:?}",
        result.report.diagnostics
    );
    assert_eq!(
        result
            .report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(0, 18), (41, 50)]
    );
    assert_eq!(result.output, b"\r\n\r\nvar a = '''x\r\ny''';\r\n\r\n");

    let unterminated = scan(
        b"var a = 'open\r\nvar b = 2;\r\n",
        Language::Dart,
        ScanOptions::default(),
    );
    assert!(!unterminated.valid);
    assert_eq!(unterminated.diagnostics.len(), 1);
    assert_eq!(unterminated.diagnostics[0].code, "unterminated-string");
}

#[test]
fn dart_is_detected_from_its_extension_and_shebang() {
    for name in ["main.dart", "lib/src/App.Dart"] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.dialect, found.reason),
            (Language::Dart, Dialect::Standard, "extension"),
            "`{name}`"
        );
    }
    for line in [
        b"#!/usr/bin/env dart\n".as_slice(),
        b"#!/usr/lib/dart-sdk/bin/dart --enable-asserts\n".as_slice(),
    ] {
        let found = detect_language(None, line).unwrap_or_else(|| {
            panic!("{:?} is detected as nothing", String::from_utf8_lossy(line))
        });
        assert_eq!(
            (found.language, found.reason),
            (Language::Dart, "shebang"),
            "{:?}",
            String::from_utf8_lossy(line)
        );
    }
}

#[test]
fn dart_layouts_leave_a_line_columns_or_nothing() {
    let source = b"// alone\nvar x = 1; // trailing\n";
    let lines = transform(source, Language::Dart, TransformOptions::default());
    assert_eq!(lines.output, b"\nvar x = 1; \n");
    let columns = transform(
        source,
        Language::Dart,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nvar x = 1; {}\n", " ".repeat(8), " ".repeat(11));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::Dart,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"var x = 1;\n");
}

#[test]
fn swift_comment_forms_carry_their_kinds() {
    let source = b"/// doc line\n//// four slashes\n//! not swift\n/** doc block */\n/*! bang block */\n/**/\n/***/\n// line\nlet a = 1\n";
    let report = scan(source, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (0, 12, CommentKind::DocLine),
            (13, 30, CommentKind::DocLine),
            (31, 44, CommentKind::Line),
            (45, 61, CommentKind::DocBlock),
            (62, 79, CommentKind::Block),
            (80, 84, CommentKind::Block),
            (85, 90, CommentKind::DocBlock),
            (91, 98, CommentKind::Line),
        ]
    );
    assert_eq!(removable(&report), 8);
}

#[test]
fn swift_block_comments_nest() {
    let source = b"/* outer /* inner */ still outer */\nlet a = 1 // remove\n";
    let report = scan(source, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, 35));
    assert_eq!(report.comments[0].kind, CommentKind::Block);
    assert_eq!(report.comments[1].span, ByteSpan::new(46, 55));
}

#[test]
fn swift_string_literals_hide_comment_openers() {
    let source = b"let a = \"// not\"\nlet b = \"/* not */\"\nlet c = #\"// not\"#\nlet d = ##\"a \"# // not\"##\nlet e = \"\"\"\n// not\n\"\"\"\nlet f = #\"\"\"\n// not \\(1)\n\"\"\"#\nlet g = #\"\"\"#\n// remove\n";
    let report = scan(source, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(149, 158));
    assert_eq!(removable(&report), 1);
}

#[test]
fn a_swift_string_delimiter_takes_the_pounds_its_own_run_earned() {
    let plain = b"let a = \"x\"#/y // z/#\nlet b = 1 // remove\n";
    let report = scan(plain, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(32, 41));

    let raw = b"let a = #\"x\"##/y/#\nlet b = 1 // remove\n";
    let report = scan(raw, Language::Swift, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(29, 38));
}

#[test]
fn swift_interpolation_is_code_and_carries_comments() {
    let single = b"let a = \"v: \\( 1 /* c */ + 2 )\"  // remove\n";
    let report = scan(single, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(17, 24), (33, 42)]
    );

    let multiline = b"let a = \"\"\"\nv: \\( 1 // gone\n + 2 )\n\"\"\"\n// remove\n";
    let report = scan(multiline, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(20, 27), (39, 48)]
    );

    let raw = b"let a = #\"v: \\#( 1 /* c */ ) and \\(1)\"#  // remove\n";
    let report = scan(raw, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(19, 26), (41, 50)]
    );
}

#[test]
fn swift_regex_literals_hide_comment_openers() {
    let source = b"let a = /a\\//;print(1) // remove\nlet b = #/https://x/#  // remove\nlet c = ##/a/#b/##\nlet d = #/\n  x y\n/#\n";
    let report = scan(source, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(23, 32), (56, 65)]
    );
    assert_eq!(
        transform(source, Language::Swift, TransformOptions::default()).output,
        b"let a = /a\\//;print(1) \nlet b = #/https://x/#  \nlet c = ##/a/#b/##\nlet d = #/\n  x y\n/#\n"
    );
}

#[test]
fn swift_division_is_not_a_regex_literal() {
    let source =
        b"func f(_ r: Any) {}\nlet a = 1 / 2 // remove\nlet b = a/a/a // remove\nlet c = f(/y/) // remove\n";
    let report = scan(source, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(34, 43), (58, 67), (83, 92)]
    );

    let comment_wins = b"let a = 1 / 2 // remove\nlet b = a/a/a // remove\nlet c = f(/y/) // remove\nlet d = /a//b/\n";
    let report = scan(comment_wins, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .last()
            .expect("the last line carries a comment")
            .span,
        ByteSpan::new(83, 87)
    );
}

#[test]
fn every_unterminated_swift_construct_stops_a_fix_until_it_is_forced() {
    for (source, code) in [
        (
            b"/* open /* inner */\nlet a = 1\n".as_slice(),
            "unterminated-comment",
        ),
        (
            b"let a = \"open\nlet b = 2 // remove\n".as_slice(),
            "unterminated-string",
        ),
        (
            b"let a = \"\"\"\nopen\nlet b = 2\n".as_slice(),
            "unterminated-string",
        ),
        (
            b"let a = #\"open\nlet b = 2 // remove\n".as_slice(),
            "unterminated-string",
        ),
        (
            b"let a = #/\nopen\nlet b = 2 // remove\n".as_slice(),
            "unterminated-regex",
        ),
        (
            b"let a = #/abc\nlet b = 1 // remove\n".as_slice(),
            "unterminated-regex",
        ),
        (
            b"let a = #/x\\\nyz/#\nlet b = 1 // remove\n".as_slice(),
            "unterminated-regex",
        ),
        (b"let a = \"v: \\( 1\n".as_slice(), "unterminated-string"),
    ] {
        let result = transform(source, Language::Swift, TransformOptions::default());
        assert!(
            !result.report.valid,
            "{:?} was accepted",
            String::from_utf8_lossy(source)
        );
        assert!(
            result
                .report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == code),
            "{:?} reported {:?}",
            String::from_utf8_lossy(source),
            result.report.diagnostics
        );
        assert!(
            result.edits.is_empty(),
            "{:?} was edited anyway",
            String::from_utf8_lossy(source)
        );
    }
    let recovered = scan(
        b"let a = #/\nopen\nlet b = 2 // remove\n",
        Language::Swift,
        ScanOptions::default(),
    );
    assert_eq!(recovered.comments.len(), 1, "{:?}", recovered.comments);
    assert_eq!(recovered.comments[0].span, ByteSpan::new(26, 35));
    assert_eq!(recovered.diagnostics[0].span, ByteSpan::new(8, 10));

    let one_line = scan(
        b"let a = #/abc\nlet b = 1 // remove\n",
        Language::Swift,
        ScanOptions::default(),
    );
    assert_eq!(one_line.comments.len(), 1, "{:?}", one_line.comments);
    assert_eq!(one_line.comments[0].span, ByteSpan::new(24, 33));
    assert_eq!(one_line.diagnostics[0].span, ByteSpan::new(8, 13));

    let forced = transform(
        b"let a = #\"open\nlet b = 2 // remove\n",
        Language::Swift,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"let a = #\"open\nlet b = 2 \n");
}

#[test]
fn swift_directives_are_kept_and_a_near_miss_is_not() {
    let source = b"// swift-tools-version:5.9\n// swiftlint:disable all\n// swiftformat:disable redundantSelf\n// swift-format-ignore\n// swift-format-ignore-file\n// MARK: - Section\n// ordinary\n";
    let report = scan(source, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| comment.kind)
            .collect::<Vec<_>>(),
        vec![
            CommentKind::LoadBearing,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Directive,
            CommentKind::Line,
            CommentKind::Line,
        ]
    );
    assert_eq!(removable(&report), 2);

    let near_miss = scan(
        b"// swift-format-ignoreish note\n// swiftlintish note\n",
        Language::Swift,
        ScanOptions::default(),
    );
    assert_eq!(removable(&near_miss), 2, "{:?}", near_miss.comments);

    let vertical_tab = scan(
        b"// swift-format-ignore\x0b#error ",
        Language::Swift,
        ScanOptions::default(),
    );
    assert_eq!(vertical_tab.comments[0].kind, CommentKind::Directive);
}

#[test]
fn swift_shebang_is_a_preamble_only_on_the_first_line() {
    let first = scan(
        b"#!/usr/bin/env swift\n// remove\nlet a = 1\n",
        Language::Swift,
        ScanOptions::default(),
    );
    assert!(first.valid, "diagnostics: {:?}", first.diagnostics);
    assert_eq!(first.comments.len(), 2, "{:?}", first.comments);
    assert_eq!(first.comments[0].kind, CommentKind::Shebang);
    assert!(matches!(
        first.comments[0].disposition(),
        &Disposition::Keep { .. }
    ));
    assert_eq!(removable(&first), 1);

    let second = scan(
        b"let a = 1\n#!/usr/bin/env swift\n",
        Language::Swift,
        ScanOptions::default(),
    );
    assert!(second.comments.is_empty(), "{:?}", second.comments);
}

#[test]
fn swift_multi_line_constructs_survive_crlf_line_endings() {
    let source = b"/* block\r\nstill */\r\nlet a = \"\"\"\r\nx\r\n\"\"\"\r\nlet b = #/\r\n  x\r\n/#\r\n// remove\r\n";
    let result = transform(source, Language::Swift, TransformOptions::default());
    assert!(
        result.report.valid,
        "diagnostics: {:?}",
        result.report.diagnostics
    );
    assert_eq!(
        result
            .report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(0, 18), (62, 71)]
    );
    assert_eq!(
        result.output,
        b"\r\n\r\nlet a = \"\"\"\r\nx\r\n\"\"\"\r\nlet b = #/\r\n  x\r\n/#\r\n\r\n"
    );

    let unterminated = scan(
        b"let a = \"open\r\nlet b = 2\r\n",
        Language::Swift,
        ScanOptions::default(),
    );
    assert!(!unterminated.valid);
    assert_eq!(unterminated.diagnostics.len(), 1);
    assert_eq!(unterminated.diagnostics[0].code, "unterminated-string");
}

#[test]
fn swift_is_detected_from_its_extension_and_shebang() {
    for name in ["App.swift", "Package.swift", "Sources/Main.SWIFT"] {
        let found = detect_language(Some(Path::new(name)), b"")
            .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
        assert_eq!(
            (found.language, found.dialect, found.reason),
            (Language::Swift, Dialect::Standard, "extension"),
            "`{name}`"
        );
    }
    for line in [
        b"#!/usr/bin/env swift\n".as_slice(),
        b"#!/usr/share/swift/usr/bin/swift\n".as_slice(),
    ] {
        let found = detect_language(None, line).unwrap_or_else(|| {
            panic!("{:?} is detected as nothing", String::from_utf8_lossy(line))
        });
        assert_eq!(
            (found.language, found.reason),
            (Language::Swift, "shebang"),
            "{:?}",
            String::from_utf8_lossy(line)
        );
    }
}

#[test]
fn swift_layouts_leave_a_line_columns_or_nothing() {
    let source = b"// alone\nlet x = 1 // trailing\n";
    let lines = transform(source, Language::Swift, TransformOptions::default());
    assert_eq!(lines.output, b"\nlet x = 1 \n");
    let columns = transform(
        source,
        Language::Swift,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nlet x = 1 {}\n", " ".repeat(8), " ".repeat(11));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::Swift,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"let x = 1\n");
}

#[test]
fn csharp_comment_forms_carry_their_kinds() {
    let source = b"/// doc\n//// four\n//! not csharp\n/** doc */\n/*! bang */\n/**/\n/***/\n/*** three */\n// line\nclass C { }\n";
    let report = scan(source, Language::CSharp, ScanOptions::default());
    assert!(report.valid, "{:?}", report.diagnostics);
    let found: Vec<(usize, usize, CommentKind)> = report
        .comments
        .iter()
        .map(|comment| (comment.span.start, comment.span.end, comment.kind))
        .collect();
    assert_eq!(
        found,
        vec![
            (0, 7, CommentKind::DocLine),
            (8, 17, CommentKind::Line),
            (18, 32, CommentKind::Line),
            (33, 43, CommentKind::DocBlock),
            (44, 55, CommentKind::Block),
            (56, 60, CommentKind::Block),
            (61, 66, CommentKind::Block),
            (67, 80, CommentKind::Block),
            (81, 88, CommentKind::Line),
        ]
    );
    assert_eq!(removable(&report), 9);
}

#[test]
fn csharp_block_comments_do_not_nest() {
    let source = b"/* outer /* inner */ still outer */\nint a = 1; // remove\n";
    let report = scan(source, Language::CSharp, ScanOptions::default());
    assert!(report.valid, "{:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, 20));
    assert_eq!(report.comments[1].span, ByteSpan::new(47, 56));
}

#[test]
fn csharp_string_literals_hide_comment_openers() {
    let source = b"var a = \"x // no\";\nvar b = \"esc \\\" // no\";\nvar c = '/'; var d = '\\''; var e = '\"';\nvar f = \"bytes // no\"u8; // remove\n";
    let report = scan(source, Language::CSharp, ScanOptions::default());
    assert!(report.valid, "{:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(108, 117));
}

#[test]
fn csharp_verbatim_strings_span_lines_and_double_their_quote() {
    let source =
        b"var s = @\"quote \"\" inside // no\nsecond */ no\"; // remove\nvar t = @class;\n";
    let report = scan(source, Language::CSharp, ScanOptions::default());
    assert!(report.valid, "{:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(47, 56));
}

#[test]
fn csharp_interpolation_is_code_and_carries_comments() {
    let source = b"var a = $\"v={x /* hole */} // no\";\nvar b = $\"{{literal}} // no {y} tail\";\nvar c = $@\"raw {z // line\n} // no\";\nvar d = $\"{w:D4 // format}\"; // remove\n";
    let report = scan(source, Language::CSharp, ScanOptions::default());
    assert!(report.valid, "{:?}", report.diagnostics);
    let found: Vec<ByteSpan> = report.comments.iter().map(|comment| comment.span).collect();
    assert_eq!(
        found,
        vec![
            ByteSpan::new(15, 25),
            ByteSpan::new(92, 99),
            ByteSpan::new(139, 148),
        ]
    );
}

#[test]
fn csharp_raw_strings_are_opaque_until_their_delimiter_returns() {
    let source = b"var a = \"\"\"\"three \"\"\" inside // no\"\"\"\";\nvar b = \"\"\"\n  body // no\n  \"\"\";\nvar c = $$\"\"\"{not a hole} {{x /* hole */}} // no\"\"\"; // remove\n";
    let report = scan(source, Language::CSharp, ScanOptions::default());
    assert!(report.valid, "{:?}", report.diagnostics);
    let found: Vec<ByteSpan> = report.comments.iter().map(|comment| comment.span).collect();
    assert_eq!(
        found,
        vec![ByteSpan::new(102, 112), ByteSpan::new(125, 134)]
    );
}

#[test]
fn csharp_preprocessor_lines_carry_at_most_a_line_comment() {
    let source = b"#if DEBUG // kept\nint a = 1;\n#endif // tail\n#region Name // not a comment\n#endregion // a comment\n#pragma warning disable 1591 // pragma tail\n#error boom // no\n#line 1 \"a//b.cs\" // line tail\nint b = 2; // remove\n";
    let report = scan(source, Language::CSharp, ScanOptions::default());
    assert!(report.valid, "{:?}", report.diagnostics);
    let found: Vec<ByteSpan> = report.comments.iter().map(|comment| comment.span).collect();
    assert_eq!(
        found,
        vec![
            ByteSpan::new(10, 17),
            ByteSpan::new(36, 43),
            ByteSpan::new(85, 97),
            ByteSpan::new(127, 141),
            ByteSpan::new(178, 190),
            ByteSpan::new(202, 211),
        ]
    );
    let slashes = scan(
        b"#if A /// three\n#endif\n",
        Language::CSharp,
        ScanOptions::default(),
    );
    assert_eq!(slashes.comments.len(), 1, "{:?}", slashes.comments);
    assert_eq!(slashes.comments[0].kind, CommentKind::Line);
}

#[test]
fn every_unterminated_csharp_construct_stops_a_fix_until_it_is_forced() {
    for (source, code) in [
        (b"/* open\nint a = 1;\n".as_slice(), "unterminated-comment"),
        (
            b"var a = \"open\nvar b = 2; // remove\n".as_slice(),
            "unterminated-string",
        ),
        (
            b"var a = 'x\nvar b = 2; // remove\n".as_slice(),
            "unterminated-string",
        ),
        (
            b"var a = @\"open\nvar b = 2; // remove\n".as_slice(),
            "unterminated-string",
        ),
        (
            b"var a = \"\"\"open\nvar b = 2; // remove\n".as_slice(),
            "unterminated-string",
        ),
        (
            b"var a = \"\"\"\nopen\nvar b = 2;\n".as_slice(),
            "unterminated-string",
        ),
        (
            b"var a = $\"{ 1\nvar b = 2;\n".as_slice(),
            "unterminated-interpolation",
        ),
    ] {
        let result = transform(source, Language::CSharp, TransformOptions::default());
        assert!(
            !result.report.valid,
            "{:?} was accepted",
            String::from_utf8_lossy(source)
        );
        assert!(
            result
                .report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == code),
            "{:?} reported {:?}",
            String::from_utf8_lossy(source),
            result.report.diagnostics
        );
        assert!(
            result.edits.is_empty(),
            "{:?} was edited anyway",
            String::from_utf8_lossy(source)
        );
    }
    let forced = transform(
        b"var a = \"open\nvar b = 2; // remove\n",
        Language::CSharp,
        TransformOptions {
            scan: ScanOptions {
                force_invalid: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(!forced.report.valid);
    assert_eq!(forced.output, b"var a = \"open\nvar b = 2; \n");
}

#[test]
fn csharp_directives_are_kept_and_a_near_miss_is_not() {
    let source = b"// <auto-generated/>\n// ReSharper disable once UnusedMember.Local\n// ReSharper restore All\n// csharpier-ignore\n// csharpier-ignore-start\n// csharpier-ignore-end\n// ordinary\n";
    let report = scan(source, Language::CSharp, ScanOptions::default());
    assert!(report.valid, "{:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 7, "{:?}", report.comments);
    for comment in &report.comments[..6] {
        assert_eq!(
            comment.kind,
            CommentKind::Directive,
            "{:?} was not a directive",
            comment
        );
    }
    assert_eq!(report.comments[6].kind, CommentKind::Line);
    assert_eq!(removable(&report), 1);

    let near = scan(
        b"// a note about auto-generated code\n// a note about ReSharper disable once\n// csharpier-ignoreish note\n//  csharpier-ignore\n",
        Language::CSharp,
        ScanOptions::default(),
    );
    assert_eq!(removable(&near), 4, "{:?}", near.comments);
}

#[test]
fn csharp_shebang_is_a_preamble_only_on_the_first_line() {
    let first = scan(
        b"#!/usr/bin/env dotnet-script\nvar a = 1; // remove\n",
        Language::CSharp,
        ScanOptions::default(),
    );
    assert_eq!(first.comments.len(), 2, "{:?}", first.comments);
    assert_eq!(first.comments[0].kind, CommentKind::Shebang);
    assert!(!first.comments[0].action().removes());
    assert_eq!(removable(&first), 1);

    let later = scan(
        b"var a = 1;\n#!/usr/bin/env dotnet-script\n",
        Language::CSharp,
        ScanOptions::default(),
    );
    assert!(later.comments.is_empty(), "{:?}", later.comments);
}

#[test]
fn csharp_multi_line_constructs_survive_crlf_line_endings() {
    for line in [
        b"/* open\r\nclose */ // remove\r\n".as_slice(),
        b"var a = @\"one\r\ntwo\"; // remove\r\n",
        b"var a = \"\"\"\r\n  body\r\n  \"\"\"; // remove\r\n",
        b"var a = $\"{ x // hole\r\n}\"; // remove\r\n",
        b"#if A // kept\r\n#endif // remove\r\n",
    ] {
        let result = transform(line, Language::CSharp, TransformOptions::default());
        assert!(
            result.report.valid,
            "{:?} was rejected: {:?}",
            String::from_utf8_lossy(line),
            result.report.diagnostics
        );
        assert!(
            result.output.ends_with(b" \r\n"),
            "{:?} became {:?}",
            String::from_utf8_lossy(line),
            String::from_utf8_lossy(&result.output)
        );
        assert_eq!(
            result.output.iter().filter(|byte| **byte == b'\r').count(),
            line.iter().filter(|byte| **byte == b'\r').count(),
            "{:?} lost a carriage return",
            String::from_utf8_lossy(line)
        );
    }
}

#[test]
fn a_csharp_byte_order_mark_leaves_a_directive_line_a_directive_line() {
    let marked = scan(
        b"\xef\xbb\xbf#pragma warning disable 1591 // a comment\nvar a = 1; // remove\n",
        Language::CSharp,
        ScanOptions::default(),
    );
    assert!(marked.valid, "{:?}", marked.diagnostics);
    let found: Vec<ByteSpan> = marked.comments.iter().map(|comment| comment.span).collect();
    assert_eq!(found, vec![ByteSpan::new(32, 44), ByteSpan::new(56, 65)]);

    let inner = scan(
        b"var a = 1;\n\xef\xbb\xbf#pragma warning disable 1591 // no\n",
        Language::CSharp,
        ScanOptions::default(),
    );
    assert!(inner.comments.is_empty(), "{:?}", inner.comments);
}

#[test]
fn csharp_is_detected_from_its_extensions_and_shebang() {
    for name in ["Program.cs", "build.csx", "Sources/Main.CS"] {
        let found = detect_language(Some(Path::new(name)), b"").expect("detected");
        assert_eq!(found.language, Language::CSharp, "{name}");
        assert_eq!(found.dialect, Dialect::Standard, "{name}");
        assert_eq!(found.reason, "extension", "{name}");
    }
    let shebang = detect_language(None, b"#!/usr/bin/env dotnet-script\n").expect("detected");
    assert_eq!(shebang.language, Language::CSharp);
    assert_eq!(shebang.reason, "shebang");
}

#[test]
fn csharp_layouts_leave_a_line_columns_or_nothing() {
    let source = b"// alone\nvar x = 1; // trailing\n";
    let lines = transform(source, Language::CSharp, TransformOptions::default());
    assert_eq!(lines.output, b"\nvar x = 1; \n");
    let columns = transform(
        source,
        Language::CSharp,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nvar x = 1; {}\n", " ".repeat(8), " ".repeat(11));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::CSharp,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"var x = 1;\n");
}

#[test]
fn scala_comment_forms_carry_their_kinds() {
    let source = b"/// doc line\n//// four\n//! bang\n/** doc */\n/**/\n/***/\n/*! block */\n/* plain */\n// line\nlet a = 1\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (0, 12, CommentKind::Line),
            (13, 22, CommentKind::Line),
            (23, 31, CommentKind::Line),
            (32, 42, CommentKind::DocBlock),
            (43, 47, CommentKind::DocBlock),
            (48, 53, CommentKind::DocBlock),
            (54, 66, CommentKind::Block),
            (67, 78, CommentKind::Block),
            (79, 86, CommentKind::Line),
        ]
    );
}

#[test]
fn scala_block_comments_nest() {
    let source = b"/* outer /* inner */ still outer */\nlet a = 1 // remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, 35));
    assert_eq!(report.comments[0].kind, CommentKind::Block);
    assert_eq!(report.comments[1].span, ByteSpan::new(46, 55));
}

#[test]
fn scala_string_literals_hide_comment_openers() {
    let source = b"val a = \"// not\"\nval b = \"/* not */\"\nval c = s\"// not\"\nval d = raw\"// not\"\nval e = xml\"// not\"\nval f = \"\"\"\n// not\n\"\"\"\nval g = s\"\"\"\n// not\n\"\"\"\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(142, 151));
    assert_eq!(removable(&report), 1);
}

#[test]
fn scala_triple_quotes_close_on_the_first_three_of_a_run() {
    let source = b"val a = \"\"\"a\"\"\"\"\nval b = \"\"\"\"\"\"\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(32, 41));
}

#[test]
fn scala_interpolation_is_code_and_carries_comments() {
    let source = b"val a = s\"${1 /* c */ + 2}\"  // remove\nval b = s\"\"\"${1 // c\n+ 2}\"\"\"\nval c = s\"${s\"a\"} ${1 /* d */}\"\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(14, 21), (29, 38), (55, 59), (90, 97), (100, 109)]
    );
}

#[test]
fn scala_plain_strings_do_not_interpolate() {
    let source =
        b"val a = \"price ${x // not} $y\"\nval b = \"\"\"triple ${x // not}\"\"\"\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(64, 73));
}

#[test]
fn scala_dollar_is_an_escape_inside_an_interpolated_string() {
    let source = b"val a = s\"x$\"y\"\nval b = s\"$$lit\"\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(33, 42));
}

#[test]
fn scala_keywords_and_numbers_do_not_interpolate() {
    let source = b"def f = return\"ok ${1 // not}\"\nval g = 1\"x // not\"\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(51, 60));
}

#[test]
fn scala_backquoted_identifiers_hide_comment_openers() {
    let source = b"val `a//b` = 1\nval c = `x /* y */`\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(35, 44));
}

#[test]
fn scala_xml_literals_hide_their_text_comment_openers() {
    let source = b"val a = <a>// text</a>\nval b = <a href=\"x//y\">t</a>\nval c = <a><!-- note --></a>\nval d = <a>{x /* code */} {y // line\n+ 1}</a>\nval e = <a><![CDATA[<b>//x]]></a>\nval f = <a/><br/>\nval g = <a><b>// deep</b></a>\nval h = <a x={1 /* attr */}>t</a>\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (63, 76, CommentKind::HtmlComment),
            (95, 105, CommentKind::Block),
            (110, 117, CommentKind::Line),
            (225, 235, CommentKind::Block),
            (243, 252, CommentKind::Line),
        ]
    );
}

#[test]
fn scala_xml_literals_begin_where_the_lexer_says() {
    let source = b"val a = x<a> // c\nval b = x <a>// text</a>\nval c = a ><b>y</b>\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(13, 17), (63, 72)]
    );
}

#[test]
fn scala_xml_inside_an_interpolation_is_opaque() {
    let source = b"val a = s\"${<b>// text</b>}\"\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(29, 38));
}

#[test]
fn every_unterminated_scala_construct_stops_a_fix_until_it_is_forced() {
    for source in [
        b"val a = \"unterminated\n// remove\n".as_slice(),
        b"val b = \"\"\"\n// remove\n",
        b"val c = /* unterminated\n// remove\n",
        b"val d = `unterminated\n// remove\n",
        b"val e = s\"${x\n// remove\n",
    ] {
        let report = scan(source, Language::Scala, ScanOptions::default());
        assert!(!report.valid, "{:?}", report.diagnostics);
    }
}

#[test]
fn scala_directives_are_kept_and_a_near_miss_is_not() {
    let source =
        b"//> using scala \"3.3.0\"\n//> using\n//> usingless\n// using scala\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (0, 23, CommentKind::LoadBearing),
            (24, 33, CommentKind::LoadBearing),
            (34, 47, CommentKind::Line),
            (48, 62, CommentKind::Line),
            (63, 72, CommentKind::Line),
        ]
    );
    assert_eq!(removable(&report), 3);
}

#[test]
fn scala_shebang_is_a_preamble_only_on_the_first_line() {
    let first = b"#!/usr/bin/env scala\n// remove\n";
    let report = scan(first, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, 20));
    assert_eq!(report.comments[1].span, ByteSpan::new(21, 30));

    let cli = b"#!/usr/bin/env scala-cli\n// remove\n";
    let report = scan(cli, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments[0].kind, CommentKind::Shebang);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, 24));

    let later = b"// not shebang\n#!/usr/bin/env scala\n// remove\n";
    let report = scan(later, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].kind, CommentKind::Line);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, 14));
}

#[test]
fn scala_multi_line_constructs_survive_crlf_line_endings() {
    let source = b"/* outer\r\n/* inner */\r\nstill outer */\r\nval a = \"\"\"\r\ntriple // not\r\n\"\"\"\r\nval b = <a>// text</a>\r\n// remove\r\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 2, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(0, 37));
    assert_eq!(report.comments[0].kind, CommentKind::Block);
    assert_eq!(report.comments[1].span, ByteSpan::new(96, 105));
    assert_eq!(report.comments[1].kind, CommentKind::Line);
}

#[test]
fn scala_characters_and_symbols_do_not_hide_anything() {
    let source = b"val a = '/'\nval b = 'c'\nval c = 'sym\n// remove\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(37, 46));
}

#[test]
fn scala_is_detected_from_its_extensions_and_shebang() {
    for (path, extension) in [
        (Some(Path::new("build.scala")), Language::Scala),
        (Some(Path::new("script.sc")), Language::Scala),
    ] {
        let found = detect_language(path, b"let a = 1\n").expect("detected by extension");
        assert_eq!(found.language, extension);
        assert_eq!(found.reason, "extension");
    }
    for line in [
        b"#!/usr/bin/env scala\n".as_slice(),
        b"#!/usr/bin/env -S scala-cli shebang\n",
        b"#!/usr/bin/env scala-cli\n",
    ] {
        let found = detect_language(None, line).expect("detected by shebang");
        assert_eq!(found.language, Language::Scala);
        assert_eq!(found.reason, "shebang");
    }
}

#[test]
fn scala_layouts_leave_a_line_columns_or_nothing() {
    let source = b"// alone\nval x = 1 // trailing\n";
    let lines = transform(source, Language::Scala, TransformOptions::default());
    assert_eq!(lines.output, b"\nval x = 1 \n");
    let columns = transform(
        source,
        Language::Scala,
        TransformOptions {
            layout: Layout::Columns,
            ..Default::default()
        },
    );
    let padded = format!("{}\nval x = 1 {}\n", " ".repeat(8), " ".repeat(11));
    assert_eq!(columns.output, padded.as_bytes());
    let compact = transform(
        source,
        Language::Scala,
        TransformOptions {
            layout: Layout::Compact,
            ..Default::default()
        },
    );
    assert_eq!(compact.output, b"val x = 1\n");
}

#[test]
fn scss_line_comments_only_in_the_dialect() {
    let source = b"// line\n.a { color: red; /* block */ }\n";
    let plain = scan(source, Language::Css, options(Dialect::Standard));
    assert_eq!(
        plain
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![(25, 36, CommentKind::Block)]
    );
    let scss = scan(source, Language::Css, options(Dialect::Scss));
    assert_eq!(
        scss.comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![(0, 7, CommentKind::Line), (25, 36, CommentKind::Block),]
    );
}

#[test]
fn scss_interpolation_is_code_and_carries_comments() {
    let source = b"$x: 1;\n.a { width: #{$x /* c */} }\n.b { height: #{$y // c\n} }\n";
    let report = scan(source, Language::Css, options(Dialect::Scss));
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect::<Vec<_>>(),
        vec![(24, 31), (53, 57)]
    );
}

#[test]
fn scss_strings_and_urls_hide_comment_openers() {
    let source = b".a::before { content: \"// no\" }\n.b { background: url(//cdn/x.png) no-repeat }\n.c { content: 'x /* no */' }\n// yes\n";
    let report = scan(source, Language::Css, options(Dialect::Scss));
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(107, 113));
}

#[test]
fn scss_is_detected_from_its_extensions() {
    let scss =
        detect_language(Some(Path::new("site.scss")), b"$x: 1\n").expect("detected by extension");
    assert_eq!(
        (scss.language, scss.dialect),
        (Language::Css, Dialect::Scss)
    );
    assert_eq!(scss.reason, "extension");

    let sass =
        detect_language(Some(Path::new("site.sass")), b"$x: 1\n").expect("detected by extension");
    assert_eq!(
        (sass.language, sass.dialect),
        (Language::Css, Dialect::Sass)
    );
    assert_eq!(sass.reason, "extension");
}

#[test]
fn vue_edits_after_an_unclosed_verbatim_element_match_a_full_scan() {
    use ocomment_core::{DocumentChange, IncrementalDocument};

    let source = b"<template><div v-pre><!-- note --></template>\n<script>const value = \"\"; /* tail */</script>";
    let mut document =
        IncrementalDocument::new(source.to_vec(), Language::Vue, ScanOptions::default(), 1);
    let at = source.windows(2).position(|w| w == b"\"\"").unwrap() + 1;
    let closing = b"</div>";
    document
        .apply_changes(
            &[DocumentChange {
                span: ByteSpan::new(at, at),
                replacement: closing.to_vec(),
            }],
            2,
        )
        .unwrap();
    let expected = scan(document.source(), Language::Vue, ScanOptions::default());
    assert_eq!(document.report(), &expected);
    document
        .apply_changes(
            &[DocumentChange {
                span: ByteSpan::new(at, at + closing.len()),
                replacement: Vec::new(),
            }],
            3,
        )
        .unwrap();
    assert_eq!(
        document.report(),
        &scan(source, Language::Vue, ScanOptions::default())
    );
}

#[test]
fn vue_edits_can_hide_the_template_end_inside_a_comment() {
    use ocomment_core::{DocumentChange, IncrementalDocument};

    let source = b"<template><!--a--></template><!--b-->";
    let mut document =
        IncrementalDocument::new(source.to_vec(), Language::Vue, ScanOptions::default(), 1);
    assert_eq!(document.report().comments.len(), 2);
    document
        .apply_changes(
            &[DocumentChange {
                span: ByteSpan::new(15, 18),
                replacement: Vec::new(),
            }],
            2,
        )
        .unwrap();
    let expected = scan(document.source(), Language::Vue, ScanOptions::default());
    assert!(!expected.valid);
    assert!(expected.comments.is_empty());
    assert_eq!(document.report(), &expected);
}

#[test]
fn vue_template_comments_and_mustaches_are_handled() {
    let source = b"<template>\n<!-- note -->\n<div>{{ x /* c */ }} // text</div>\n</template>\n";
    let report = scan(source, Language::Vue, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (11, 24, CommentKind::HtmlComment),
            (35, 42, CommentKind::Block),
        ]
    );
}

#[test]
fn vue_script_and_style_blocks_are_embedded() {
    let source = b"<script setup lang=\"ts\">\n// ts\n</script>\n<style>\n/* css */\n// not css\n</style>\n<style lang=\"scss\">\n// scss\n</style>\n";
    let report = scan(source, Language::Vue, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (25, 30, CommentKind::Line),
            (49, 58, CommentKind::Block),
            (99, 106, CommentKind::Line),
        ]
    );
}

#[test]
fn vue_unknown_embedded_languages_are_opaque() {
    let source = b"<script lang=\"coffee\">\n# not a comment\n</script>\n<style lang=\"less\">\n// not a comment\n</style>\n<template lang=\"pug\">\n// not a comment\n</template>\n";
    let report = scan(source, Language::Vue, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert!(report.comments.is_empty(), "{:?}", report.comments);
}

#[test]
fn vue_v_pre_elements_are_opaque() {
    let source = b"<div v-pre>{{ x // not }}</div>\n<template>\n<!-- note -->\n</template>\n";
    let report = scan(source, Language::Vue, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(43, 56));
    assert_eq!(report.comments[0].kind, CommentKind::HtmlComment);
}

#[test]
fn vue_is_detected_from_its_extension() {
    let found = detect_language(Some(Path::new("App.vue")), b"<template></template>\n")
        .expect("detected by extension");
    assert_eq!(found.language, Language::Vue);
    assert_eq!(found.reason, "extension");
}

#[test]
fn svelte_expressions_and_comments_in_the_template() {
    let source = b"<p>{x /* c */}</p>\n<!-- note -->\n<p>{y // d\n}</p>\n";
    let report = scan(source, Language::Svelte, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (6, 13, CommentKind::Block),
            (19, 32, CommentKind::HtmlComment),
            (39, 43, CommentKind::Line),
        ]
    );
}

#[test]
fn svelte_script_and_style_blocks_are_embedded() {
    let source =
        b"<script lang=\"ts\">\n// ts\n</script>\n<style lang=\"scss\">\n// scss\n</style>\n";
    let report = scan(source, Language::Svelte, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![(19, 24, CommentKind::Line), (55, 62, CommentKind::Line),]
    );
}

#[test]
fn svelte_is_detected_from_its_extension() {
    let found = detect_language(Some(Path::new("App.svelte")), b"<p>x</p>\n")
        .expect("detected by extension");
    assert_eq!(found.language, Language::Svelte);
    assert_eq!(found.reason, "extension");
}

#[test]
fn vue_layouts_leave_a_line_columns_or_nothing() {
    let source = b"<template>\n<!-- alone -->\n</template>\n";
    let options = TransformOptions {
        scan: ScanOptions {
            policy: Policy::All,
            ..Default::default()
        },
        ..Default::default()
    };
    let lines = transform(source, Language::Vue, options);
    assert_eq!(lines.output, b"<template>\n\n</template>\n");
    let compact = transform(
        source,
        Language::Vue,
        TransformOptions {
            layout: Layout::Compact,
            scan: ScanOptions {
                policy: Policy::All,
                ..Default::default()
            },
        },
    );
    assert_eq!(compact.output, b"<template>\n</template>\n");
}

#[test]
fn markdown_html_comments_are_comments() {
    let source = b"text\n<!-- note -->\nmore\n<!--\nsecond\n-->\n";
    let report = scan(source, Language::Markdown, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![
            (5, 18, CommentKind::HtmlComment),
            (24, 39, CommentKind::HtmlComment),
        ]
    );
}

#[test]
fn markdown_fenced_code_blocks_are_scanned_per_language() {
    let source = b"```rust\n// c\n```\n~~~ruby\n# c\n~~~\ntext\n";
    let report = scan(source, Language::Markdown, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end, comment.kind))
            .collect::<Vec<_>>(),
        vec![(8, 12, CommentKind::Line), (25, 28, CommentKind::Line)]
    );
}

#[test]
fn markdown_reports_with_a_haskell_flag_keep_the_binding_column() {
    let source =
        b"```haskell\nf = let {- pad -} x = 1\n                  y = 2\n    in x + y\n```\n";
    let report = scan(source, Language::Markdown, ScanOptions::default());
    let mut wire = serde_json::to_value(&report).unwrap();
    let comment = wire["comments"][0].as_object_mut().unwrap();
    comment.remove("embedded_layout");
    comment.insert("embedded_haskell".into(), true.into());
    let restored: ocomment_core::ScanReport = serde_json::from_value(wire).unwrap();
    for layout in Layout::ALL {
        let plan = ocomment_core::plan_report(source, restored.clone(), layout, false);
        assert_eq!(
            plan.finish(source).output,
            b"```haskell\nf = let           x = 1\n                  y = 2\n    in x + y\n```\n"
        );
    }
    assert_eq!(restored, report);
}

#[test]
fn markdown_reports_the_layout_language_of_each_fenced_comment() {
    let input = b"```haskell\nx = 1 -- drop\n```\n```rust\n// ordinary\n```\n";
    let report = scan(input, Language::Markdown, ScanOptions::default());
    assert_eq!(report.comments.len(), 2);
    let json = serde_json::to_value(&report.comments).unwrap();
    assert_eq!(json[0]["embedded_layout"], "haskell");
    assert_eq!(json[0]["embedded_haskell"], true);
    assert!(json[1].get("embedded_layout").is_none());
    assert!(json[1].get("embedded_haskell").is_none());
    assert_eq!(
        serde_json::from_value::<Vec<ocomment_core::Comment>>(json).unwrap(),
        report.comments
    );
}

#[test]
fn markdown_reports_reject_conflicting_layouts() {
    let report = scan(
        b"```haskell\nx = 1 -- pad\n```\n",
        Language::Markdown,
        ScanOptions::default(),
    );
    for (name, flag) in [("lean", true), ("haskell", false)] {
        let mut fields = serde_json::to_value(&report).unwrap();
        fields["comments"][0]["embedded_layout"] = name.into();
        fields["comments"][0]["embedded_haskell"] = flag.into();
        assert!(serde_json::from_value::<ocomment_core::ScanReport>(fields).is_err());
    }
}

#[test]
fn markdown_unknown_fences_are_opaque() {
    let source = b"```nope\n// not\n```\n```\n/* not */\n```\n";
    let report = scan(source, Language::Markdown, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert!(report.comments.is_empty(), "{:?}", report.comments);
}

#[test]
fn markdown_inline_and_indented_code_are_opaque() {
    let source = b"`// not`\n    /* not */\n    more\n\ntext // real\n";
    let report = scan(source, Language::Markdown, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert!(report.comments.is_empty(), "{:?}", report.comments);
}

#[test]
fn markdown_fences_close_only_at_their_own_marker() {
    let source = b"```rust\n// c\n````\n";
    let report = scan(source, Language::Markdown, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(8, 12));

    let source = b"```rust\n```\n// not\n";
    let report = scan(source, Language::Markdown, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert!(report.comments.is_empty(), "{:?}", report.comments);
}

#[test]
fn markdown_an_indented_fence_is_read_without_its_indentation() {
    let source = b"1. Step:\n\n   ```sh\n   cat <<'EOF'\n   # heredoc text\n   EOF\n   echo done # remove\n   ```\n";
    let report = scan(source, Language::Markdown, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &source[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(comments, vec![b"# remove".as_slice()]);
}

#[test]
fn markdown_a_comment_in_an_indented_fence_is_removed_where_it_stands() {
    let source = b"- item\n\n  ```sh\n  cat <<'EOF'\n  # text\n  EOF\n  # own line\n  echo done # trailing\n  ```\n";
    let result = transform(source, Language::Markdown, TransformOptions::default());
    assert!(result.report.valid, "{:?}", result.report.diagnostics);
    let comments = result
        .report
        .comments
        .iter()
        .map(|comment| &source[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![b"# own line".as_slice(), b"# trailing".as_slice()]
    );
    assert_eq!(
        result.output,
        b"- item\n\n  ```sh\n  cat <<'EOF'\n  # text\n  EOF\n  \n  echo done \n  ```\n"
    );
}

#[test]
fn markdown_a_block_comment_across_indented_fence_lines_is_removed_whole() {
    let body: &[u8] = b"   /* one\n      two */\n   int x; /* three\n      four */ int y;\n";
    let source = [b"1. Build:\n\n   ```c\n".as_slice(), body, b"   ```\n"].concat();
    let result = transform(&source, Language::Markdown, TransformOptions::default());
    assert!(result.report.valid, "{:?}", result.report.diagnostics);
    let comments = result
        .report
        .comments
        .iter()
        .map(|comment| &source[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![
            b"/* one\n      two */".as_slice(),
            b"/* three\n      four */".as_slice(),
        ]
    );
    assert_eq!(
        result.output,
        b"1. Build:\n\n   ```c\n   \n\n   int x; \n int y;\n   ```\n"
    );
    let alone = transform(body, Language::C, TransformOptions::default());
    assert_eq!(
        result.output,
        [
            b"1. Build:\n\n   ```c\n".as_slice(),
            &alone.output,
            b"   ```\n"
        ]
        .concat()
    );
}

#[test]
fn markdown_is_detected_from_its_extensions() {
    for path in [
        Path::new("README.md"),
        Path::new("index.markdown"),
        Path::new("report.Rmd"),
    ] {
        let found = detect_language(Some(path), b"text\n").expect("detected by extension");
        assert_eq!(found.language, Language::Markdown);
        assert_eq!(found.reason, "extension");
    }
}

#[test]
fn perl_comments_and_pod_blocks() {
    let source = b"=head1 NAME\n# not a comment\n=cut\nmy $x = 1; # comment\n";
    let report = scan(source, Language::Perl, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(44, 53));
}

#[test]
fn perl_strings_and_quote_words_hide_comment_openers() {
    let source = b"my $a = '# not';\nmy $b = \"# not\";\nmy $c = `# not`;\nmy $d = q{# not};\nmy $e = qq{# not};\nmy $f = qw(a # b);\nmy $g = qx{# not};\nmy $h = m{# not};\nmy $i = s{# not}{x};\nmy $j = tr{a#}{b#};\n# remove\n";
    let report = scan(source, Language::Perl, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(185, 193));
}

#[test]
fn perl_heredocs_are_opaque() {
    let source = b"my $a = <<'EOF';\n# not a comment\nEOF\nmy $b = <<\"EOF\";\n# not a comment\nEOF\nmy $c = <<EOF;\n# not a comment\nEOF\nmy $d = <<~EOF;\n\t# not a comment\n\tEOF\n# remove\n";
    let report = scan(source, Language::Perl, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(147, 155));
}

#[test]
fn perl_regexes_hide_hashes_and_division_comments_are_comments() {
    let source = b"my $x = 'a#b';\nif ($x =~ /a#b/) { print \"yes\\n\" }\nmy $r = m/a#b/;\nmy $q = qr/a#b/;\nmy $y = $x / 2; # division\n";
    let report = scan(source, Language::Perl, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(report.comments[0].span, ByteSpan::new(99, 109));
}

#[test]
fn perl_an_ambiguous_slash_after_a_closing_delimiter() {
    let source = b"sub f { 1 }\nf() /a#b/;\nmy $x = (2) / 2; # division\n";
    let report = scan(source, Language::Perl, ScanOptions::default());
    assert!(!report.valid);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "lexical-ambiguity")
    );
}

#[test]
fn perl_is_detected_from_its_extensions_and_shebang() {
    for path in [
        Path::new("script.pl"),
        Path::new("Module.pm"),
        Path::new("test.t"),
    ] {
        let found = detect_language(Some(path), b"my $x = 1;\n").expect("detected by extension");
        assert_eq!(found.language, Language::Perl);
        assert_eq!(found.reason, "extension");
    }
    let shebang = detect_language(None, b"#!/usr/bin/env perl\n").expect("detected by shebang");
    assert_eq!(shebang.language, Language::Perl);
    assert_eq!(shebang.reason, "shebang");
}

#[test]
fn swift_regex_escapes_are_opaque_and_failed_probes_resume_once() {
    let source = b"let b = #/x\\#(call(/* pattern bytes */ 1))https://x/# // tail\n";
    let report = scan(source, Language::Swift, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &source[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(comments, vec![b"// tail".as_slice()]);

    let failed = b"let a = /x\\(/* once */)\n// after\n";
    let report = scan(failed, Language::Swift, ScanOptions::default());
    let comments = report
        .comments
        .iter()
        .map(|comment| &failed[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![b"/* once */".as_slice(), b"// after".as_slice()]
    );
}

#[test]
fn perl_compound_opaque_constructs_preserve_hash_bytes() {
    let source = br###"my @items = (1);
print $#items, $^X, $!, $1; # variables
my $quoted = "escaped \" # opaque"; # quote
my $tick = `printf \`# opaque\``; # tick
$quoted =~ s/foo#one/bar#two/g; # substitution
$quoted =~ tr/a#b/c#d/; # transliteration
$quoted =~ y/a#b/c#d/; # y transliteration
print <<  "ONE", <<~'TWO';
# first body
ONE
  # second body
  TWO
=pod
# pod body
=cutlery
# still pod
=cut
format STDOUT =
@<<<<<<<<<<<<
# picture body
.
# after format
__DATA__
# data body
"###;
    let report = scan(source, Language::Perl, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &source[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![
            b"# variables".as_slice(),
            b"# quote".as_slice(),
            b"# tick".as_slice(),
            b"# substitution".as_slice(),
            b"# transliteration".as_slice(),
            b"# y transliteration".as_slice(),
            b"# after format".as_slice(),
        ]
    );

    let false_queue = b"print <<'REAL', \"<<FAKE\"; # <<ALSO\n# body\nREAL\n# after\n";
    let report = scan(false_queue, Language::Perl, ScanOptions::default());
    let comments = report
        .comments
        .iter()
        .map(|comment| &false_queue[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![b"# <<ALSO".as_slice(), b"# after".as_slice()]
    );

    let failed_heredoc_probe = b"<<<E # once";
    let report = scan(failed_heredoc_probe, Language::Perl, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        &failed_heredoc_probe[report.comments[0].span.start..report.comments[0].span.end],
        b"# once"
    );

    let false_format = b"// swift-format-ignore=head1</div>//!#nullable enable";
    let report = scan(false_format, Language::Perl, ScanOptions::default());
    assert_eq!(
        report
            .comments
            .iter()
            .map(|comment| &false_format[comment.span.start..comment.span.end])
            .collect::<Vec<_>>(),
        vec![b"#nullable enable".as_slice()]
    );

    let ambiguous = scan(
        b"// dart format offq}//!:title=",
        Language::Perl,
        ScanOptions::default(),
    );
    assert!(
        ambiguous
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "lexical-ambiguity")
    );
}

#[test]
fn perl_regex_spans_are_clamped_to_the_source() {
    let source = b") /[";
    let report = scan(source, Language::Perl, ScanOptions::default());
    assert!(!report.valid);
    assert!(
        report
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.span.end <= source.len()),
        "diagnostics: {:?}",
        report.diagnostics
    );
}

#[test]
fn sass_and_scss_strings_urls_and_silent_comment_bodies_are_lexed_by_dialect() {
    let scss = b".a { x: \"#{1 /* string */}\"; y: url( \"#{2 /* url */}\" ); z: url(foo\\)bar//opaque); // outer\n }";
    let report = scan(scss, Language::Css, options(Dialect::Scss));
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &scss[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![
            b"/* string */".as_slice(),
            b"/* url */".as_slice(),
            b"// outer".as_slice(),
        ]
    );

    let sass = b".a\n  // parent\n    color: red\n      width: 1px\n  color: blue\n// root\n  nested: yes\n.b\n  color: green\n";
    let report = scan(sass, Language::Css, options(Dialect::Sass));
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &sass[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![
            b"// parent\n    color: red\n      width: 1px".as_slice(),
            b"// root\n  nested: yes".as_slice(),
        ]
    );

    let found = detect_language(Some(Path::new("theme.sass")), sass).expect("sass detected");
    assert_eq!(found.language, Language::Css);
    assert_eq!(found.dialect, Dialect::Sass);

    let nested = scan(b"#{#{", Language::Css, options(Dialect::Sass));
    assert!(!nested.valid);
    assert_eq!(nested.diagnostics.len(), 1, "{:?}", nested.diagnostics);
}

#[test]
fn sfc_attributes_are_exact_and_only_expression_values_are_code() {
    let vue = b"<template data-lang=\"pug\"><div data-v-pre v-if=\"ok /* directive */\" title=\"/* opaque */\">{{ 1 /* mustache */ }}</div><div v-pre><div></div><!-- opaque --></div><!-- outer --></template>";
    let report = scan(vue, Language::Vue, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &vue[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![
            b"/* directive */".as_slice(),
            b"/* mustache */".as_slice(),
            b"<!-- outer -->".as_slice(),
        ]
    );

    let svelte = b"<button title=\"/* opaque */\" data-pattern={/}>/.test(x) /* regex attribute */} on:click={() => { /* attribute */ }}>x</button>{ 1 /* body */ }";
    let report = scan(svelte, Language::Svelte, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &svelte[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![
            b"/* regex attribute */".as_slice(),
            b"/* attribute */".as_slice(),
            b"/* body */".as_slice(),
        ]
    );

    let failed_tag_probe = b"<?php #{//go:build";
    let report = scan(failed_tag_probe, Language::Svelte, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        &failed_tag_probe[report.comments[0].span.start..report.comments[0].span.end],
        b"//go:build"
    );

    let closed_expression_in_failed_tag = b"<div x={1 /* once */}";
    let report = scan(
        closed_expression_in_failed_tag,
        Language::Svelte,
        ScanOptions::default(),
    );
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        &closed_expression_in_failed_tag
            [report.comments[0].span.start..report.comments[0].span.end],
        b"/* once */"
    );

    let sass_style =
        b"<style lang=\"sass\">\n// parent\n  color: red\n</style><p>{/* svelte */}</p>";
    let report = scan(sass_style, Language::Svelte, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &sass_style[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![
            b"// parent\n  color: red".as_slice(),
            b"/* svelte */".as_slice(),
        ]
    );
}

#[test]
fn kotlin_quote_runs_and_multi_dollar_interpolation_follow_the_string_grammar() {
    let source = b"val a = \"\"\"opaque\"\"\"\"// after run\nval b = $$\"\"\"${ /* opaque */ 1 } $${ run { /* code */ } }\"\"\" // tail\n";
    let report = scan(source, Language::Kotlin, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &source[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![
            b"// after run".as_slice(),
            b"/* code */".as_slice(),
            b"// tail".as_slice(),
        ]
    );
}

#[test]
fn scala_character_literals_are_opaque_but_symbol_literals_are_not_strings() {
    let source = b"val slash = '/'// after char\nval quote = '\\''// after escape\nval double = '\"'// after double quote\nval symbol = 'name // after symbol\n";
    let report = scan(source, Language::Scala, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &source[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(
        comments,
        vec![
            b"// after char".as_slice(),
            b"// after escape".as_slice(),
            b"// after double quote".as_slice(),
            b"// after symbol".as_slice(),
        ]
    );
}

#[test]
fn markdown_indentation_line_endings_and_fence_headers_match_commonmark() {
    let source = b"before\r    <!-- opaque cr -->\r\n    <!-- opaque crlf -->\nnext\n```rust `bad\n// not a Rust fence\n```\n```{r, echo=FALSE}\n# r comment\n```\n";
    let report = scan(source, Language::Markdown, ScanOptions::default());
    assert!(report.valid, "diagnostics: {:?}", report.diagnostics);
    let comments = report
        .comments
        .iter()
        .map(|comment| &source[comment.span.start..comment.span.end])
        .collect::<Vec<_>>();
    assert_eq!(comments, vec![b"# r comment".as_slice()]);

    let unmatched = b"```rust `bad\n<!-- real HTML comment -->\n";
    let report = scan(unmatched, Language::Markdown, ScanOptions::default());
    assert_eq!(report.comments.len(), 1, "{:?}", report.comments);
    assert_eq!(
        &unmatched[report.comments[0].span.start..report.comments[0].span.end],
        b"<!-- real HTML comment -->"
    );
}

#[test]
fn haskell_string_readings_preserve_policy_errors() {
    for source in [
        b"{-# LANGUAGE NoMultilineStrings #-}\nvalue = const \"\"\"\" -- note\n".as_slice(),
        b"value = const \"\"\"\" -- note\n",
        b"value = \"\"\"a\" -- data \"\"\" -- note\n",
    ] {
        let mut options = TransformOptions::default();
        options.scan.keep_regex.push("[".into());
        let result = transform(source, Language::Haskell, options);
        assert!(!result.report.valid);
        assert_eq!(result.report.diagnostics.len(), 1);
        assert_eq!(result.report.diagnostics[0].code, "invalid-policy-regex");
        assert!(result.edits.is_empty());
        assert_eq!(result.output, source);
    }
}
