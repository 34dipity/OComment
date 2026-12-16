//! Randomised properties the engine holds for every input.

use ocomment_core::{
    ByteSpan, CommentKind, DocumentChange, IncrementalDocument, Language, Layout, Policy,
    ScanOptions, TransformOptions, lexical_pool, scan, transform,
};
use proptest::{prelude::*, sample::select};

fn weight(length: usize) -> u32 {
    u32::try_from(length).expect("the pool is far smaller than a weight")
}

fn lexical_byte() -> impl Strategy<Value = u8> {
    prop_oneof![
        4 => any::<u8>(),
        1 => Just(b'\n'),
        weight(lexical_pool::BYTES.len()) => select(lexical_pool::BYTES),
    ]
}

fn lexical_fragment() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        8 => lexical_byte().prop_map(|byte| vec![byte]),
        weight(lexical_pool::TOKENS.len()) => select(lexical_pool::TOKENS).prop_map(<[u8]>::to_vec),
    ]
}

fn lexical_source(fragments: std::ops::Range<usize>) -> impl Strategy<Value = Vec<u8>> {
    prop::collection::vec(lexical_fragment(), fragments).prop_map(|fragments| fragments.concat())
}

fn newlines(bytes: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .copied()
        .filter(|byte| matches!(byte, b'\r' | b'\n'))
        .collect()
}

#[test]
fn a_mixed_case_directive_survives_between_two_removals() {
    let source = b"x/**/y//noqA\nz/**/w";
    let result = transform(source, Language::Rust, TransformOptions::default());
    assert_eq!(result.report.comments.len(), 3);
    assert_eq!(result.report.comments[1].kind, CommentKind::Directive);
    assert_eq!(result.edits.len(), 2);
    assert_eq!(result.edits[0].span, result.report.comments[0].span);
    assert_eq!(result.edits[1].span, result.report.comments[2].span);
    assert_eq!(result.output, b"x y//noqA\nz w");
}

proptest! {
    #![proptest_config(ProptestConfig::default())]

    #[test]
    fn lines_layout_keeps_the_exact_newline_sequence(body in "[A-Za-z0-9 \\t\\r\\n]{0,200}") {
        let source = format!("left/*{body}*/right").into_bytes();
        let result = transform(&source, Language::C, TransformOptions::default());
        prop_assert!(result.report.valid);
        prop_assert_eq!(result.report.comments.len(), 1);
        prop_assert_eq!(newlines(&source), newlines(&result.output));
    }

    #[test]
    fn edits_are_sorted_non_overlapping_and_only_cover_comments(
        first in "[A-Za-z0-9 ]{0,40}", second in "[A-Za-z0-9 ]{0,40}", third in "[A-Za-z0-9 ]{0,40}")
    {
        let source = format!("x/*{first}*/y//{second}\nz/*{third}*/w").into_bytes();
        for policy in [Policy::Conservative, Policy::All] {
            let options = TransformOptions {
                scan: ScanOptions {
                    policy,
                    force_protected: policy == Policy::All,
                    ..ScanOptions::default()
                },
                ..TransformOptions::default()
            };
            let result = transform(&source, Language::Rust, options);
            prop_assert!(result.report.valid);
            prop_assert_eq!(result.report.comments.len(), 3);
            let expected = result.report.comments.iter()
                .filter(|comment| policy == Policy::All || matches!(comment.kind, CommentKind::Line | CommentKind::Block))
                .map(|comment| comment.span);
            prop_assert!(result.edits.iter().map(|edit| edit.span).eq(expected));
            prop_assert!(result.edits.windows(2).all(|pair| pair[0].span.end <= pair[1].span.start));
            let mut cursor = 0;
            let mut output_cursor = 0;
            for edit in &result.edits {
                let unchanged = edit.span.start - cursor;
                prop_assert_eq!(&source[cursor..edit.span.start], &result.output[output_cursor..output_cursor + unchanged]);
                cursor = edit.span.end;
                output_cursor += unchanged + edit.replacement.len();
            }
            prop_assert_eq!(&source[cursor..], &result.output[output_cursor..]);
        }
    }

    #[test]
    fn string_contents_never_become_c_comments(content in "[A-Za-z0-9 /\\*#]{0,100}") {
        let escaped = content.replace('"', "\\\"");
        let source = format!("const char *s = \"{escaped}\";").into_bytes();
        let report = scan(&source, Language::C, ScanOptions::default());
        prop_assert!(report.comments.is_empty());
        if content.contains("//") || content.contains("/*") {
            let bare = format!("int x = 1; {content}\n").into_bytes();
            let outside = scan(&bare, Language::C, ScanOptions::default());
            prop_assert!(
                !outside.comments.is_empty() || !outside.valid,
                "the same bytes outside a string were not a comment either: {content}"
            );
        }
    }

    #[test]
    fn one_incremental_edit_always_matches_full_scan(
        prefix in "[a-z ;]{0,40}", old in "[a-z ]{0,30}", replacement in "[a-z ]{0,30}", suffix in "[a-z ;]{0,40}")
    {
        let source = format!("{prefix}/*{old}*/{suffix}").into_bytes();
        let start = prefix.len() + 2;
        let end = start + old.len();
        let mut document = IncrementalDocument::new(source, Language::Rust, ScanOptions::default(), 1);
        document.apply_changes(&[DocumentChange {
            span: ByteSpan::new(start, end), replacement: replacement.as_bytes().to_vec(),
        }], 2).unwrap();
        prop_assert_eq!(document.report(), &scan(document.source(), Language::Rust, ScanOptions::default()));
    }

    #[test]
    fn one_incremental_edit_matches_a_full_scan_with_the_style_rules_on(
        head in "[a-z ]{0,20}", old in "[a-z. ]{0,30}", replacement in "[a-z. ]{0,30}", tail in "[a-z ]{0,20}")
    {
        let options = style_only(every_style_rule()).scan;
        let source = format!("fn a() {{}}\n//{head}\n//{old}\nfn b() {{}}\n//{tail}\n").into_bytes();
        let start = 12 + 2 + head.len() + 1 + 2;
        let end = start + old.len();
        let mut document = IncrementalDocument::new(source, Language::Rust, options.clone(), 1);
        document.apply_changes(&[DocumentChange {
            span: ByteSpan::new(start, end), replacement: replacement.as_bytes().to_vec(),
        }], 2).unwrap();
        prop_assert_eq!(document.report(), &scan(document.source(), Language::Rust, options));
    }

    #[test]
    fn arbitrary_incremental_edits_match_full_scans_for_every_builtin(
        source in lexical_source(0..48),
        replacement in lexical_source(0..8),
        first in any::<usize>(),
        second in any::<usize>(),
    ) {
        let modulus = source.len() + 1;
        let left = first % modulus;
        let right = second % modulus;
        let span = ByteSpan::new(left.min(right), left.max(right));
        for (language, dialect) in lexical_pool::language_dialects() {
            let options = ScanOptions { dialect, ..ScanOptions::default() };
            let original = scan(&source, language, options.clone());
            prop_assert!(
                original.comments.iter().all(|comment|
                    comment.span.start <= comment.span.end && comment.span.end <= source.len()),
                "comment span outside source for {}/{}: {:?}",
                language,
                dialect,
                original.comments,
            );
            prop_assert!(
                original.diagnostics.iter().all(|diagnostic|
                    diagnostic.span.start <= diagnostic.span.end && diagnostic.span.end <= source.len()),
                "diagnostic span outside source for {}/{}: {:?}",
                language,
                dialect,
                original.diagnostics,
            );
            let transformed = transform(
                &source,
                language,
                TransformOptions { scan: options.clone(), ..TransformOptions::default() },
            );
            prop_assert!(transformed.edits.iter().all(|edit|
                edit.span.start <= edit.span.end && edit.span.end <= source.len()));
            let mut document = IncrementalDocument::new(
                source.clone(),
                language,
                options.clone(),
                1,
            );
            document.apply_changes(&[DocumentChange {
                span,
                replacement: replacement.clone(),
            }], 2).unwrap();
            let full = scan(document.source(), language, options);
            prop_assert!(full.comments.iter().all(|comment|
                comment.span.start <= comment.span.end && comment.span.end <= document.source().len()));
            prop_assert!(full.diagnostics.iter().all(|diagnostic|
                diagnostic.span.start <= diagnostic.span.end && diagnostic.span.end <= document.source().len()));
            prop_assert_eq!(
                document.report(),
                &full,
                "incremental mismatch for {}/{} at {:?}",
                language,
                dialect,
                span,
            );
        }
    }

    #[test]
    fn columns_layout_never_removes_line_boundaries(body in "[A-Za-z0-9 \\t\\r\\n]{0,100}") {
        let source = format!("/*{body}*/").into_bytes();
        let result = transform(&source, Language::Css, TransformOptions { layout: Layout::Columns, ..Default::default() });
        prop_assert_eq!(newlines(&source), newlines(&result.output));
    }
}

#[test]
fn recorded_counterexamples_still_match_a_full_scan_for_every_builtin() {
    let cases: [(&[u8], ByteSpan, &[u8]); 2] = [
        (
            &[
                0, 0, 0, 0, 0, 42, 0, 0, 0, 0, 39, 128, 10, 34, 39, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            ByteSpan::new(13, 15),
            &[],
        ),
        (
            &[
                0, 0, 35, 0, 39, 128, 34, 39, 10, 39, 0, 35, 35, 0, 0, 35, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0,
            ],
            ByteSpan::new(5, 8),
            &[128],
        ),
    ];
    for (source, span, replacement) in cases {
        for (language, dialect) in lexical_pool::language_dialects() {
            let options = ScanOptions {
                dialect,
                ..ScanOptions::default()
            };
            let mut document =
                IncrementalDocument::new(source.to_vec(), language, options.clone(), 1);
            document
                .apply_changes(
                    &[DocumentChange {
                        span,
                        replacement: replacement.to_vec(),
                    }],
                    2,
                )
                .unwrap();
            assert_eq!(
                document.report(),
                &scan(document.source(), language, options),
                "incremental mismatch for {language}/{dialect} at {span:?}",
            );
        }
    }
}

fn style_only(rules: ocomment_core::StyleRules) -> TransformOptions {
    TransformOptions {
        scan: ScanOptions {
            policy: ocomment_core::Policy::None,
            style: rules,
            ..ScanOptions::default()
        },
        layout: Layout::Lines,
    }
}

fn every_style_rule() -> ocomment_core::StyleRules {
    ocomment_core::StyleRules {
        wrap: ocomment_core::Wrap::Sentence,
        space_after_marker: Some(true),
        trailing_whitespace: Some(false),
    }
}

fn without_spacing(bytes: &[u8]) -> Vec<u8> {
    bytes
        .split(|&byte| byte == b'\n')
        .flat_map(|line| {
            let end = line
                .iter()
                .rposition(|&byte| !matches!(byte, b' ' | b'\t'..=b'\r'))
                .map_or(0, |offset| offset + 1);
            line[..end].iter().copied()
        })
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect()
}

proptest! {
    #[test]
    fn restyling_a_restyled_source_changes_nothing(source in lexical_source(0..48)) {
        for language in [Language::Rust, Language::Python, Language::Html, Language::Ocaml] {
            let options = style_only(every_style_rule());
            let once = transform(&source, language, options.clone());
            if !once.report.valid {
                continue;
            }
            let twice = transform(&once.output, language, options);
            prop_assert_eq!(
                &twice.output, &once.output,
                "{} rewrote its own output: {:?}", language, String::from_utf8_lossy(&once.output)
            );
        }
    }

    #[test]
    fn a_restyled_source_holds_no_findings(source in lexical_source(0..48)) {
        for language in [Language::Rust, Language::Python, Language::Html, Language::Ocaml] {
            let options = style_only(every_style_rule());
            let result = transform(&source, language, options.clone());
            if !result.report.valid {
                continue;
            }
            let after = scan(&result.output, language, options.scan.clone());
            if !after.valid {
                continue;
            }
            for comment in &after.comments {
                prop_assert!(
                    !comment.action().changes_bytes(),
                    "{language} left a finding in its own output: {:?} in {:?}",
                    comment,
                    String::from_utf8_lossy(&result.output)
                );
            }
        }
    }

    #[test]
    fn a_comment_rewrite_leaves_one_comment_of_the_same_kind(source in lexical_source(0..48)) {
        for language in [Language::Rust, Language::Python, Language::Html, Language::Ocaml] {
            let options = style_only(ocomment_core::StyleRules {
                wrap: ocomment_core::Wrap::Preserve,
                ..every_style_rule()
            });
            let result = transform(&source, language, options.clone());
            if !result.report.valid {
                continue;
            }
            let after = scan(&result.output, language, options.scan.clone());
            prop_assert!(
                after.valid,
                "{language} wrote a source that no longer lexes: {:?}",
                String::from_utf8_lossy(&result.output)
            );
            prop_assert_eq!(
                after.comments.len(), result.report.comments.len(),
                "{} changed how many comments there are: {:?}",
                language, String::from_utf8_lossy(&result.output)
            );
            for (before, now) in result.report.comments.iter().zip(&after.comments) {
                prop_assert_eq!(
                    before.kind, now.kind,
                    "{} changed a comment's kind: {:?}",
                    language, String::from_utf8_lossy(&result.output)
                );
            }
        }
    }

    #[test]
    fn a_reflowed_source_is_still_the_same_comments(source in lexical_source(0..48)) {
        for language in [Language::Rust, Language::Python, Language::Html, Language::Ocaml] {
            let options = style_only(every_style_rule());
            let result = transform(&source, language, options.clone());
            if !result.report.valid {
                continue;
            }
            let after = scan(&result.output, language, options.scan.clone());
            prop_assert!(
                after.valid,
                "{} wrote a source that no longer lexes: {:?}",
                language, String::from_utf8_lossy(&result.output)
            );
            let before: Vec<_> =
                result.report.comments.iter().map(|comment| comment.kind).collect();
            for comment in &after.comments {
                prop_assert!(
                    before.contains(&comment.kind),
                    "{} invented a {} comment: {:?}",
                    language, comment.kind, String::from_utf8_lossy(&result.output)
                );
            }
        }
    }

    #[test]
    fn a_rewrite_moves_only_white_space(source in lexical_source(0..48)) {
        for language in [Language::Rust, Language::Python, Language::Html, Language::Ocaml] {
            let options = style_only(every_style_rule());
            let result = transform(&source, language, options);
            if !result.report.valid {
                continue;
            }
            for comment in &result.report.comments {
                let Some(replacement) = comment.disposition().replacement() else {
                    continue;
                };
                let raw = &source[comment.span.start..comment.span.end];
                prop_assert_eq!(
                    without_spacing(raw), without_spacing(replacement),
                    "{} changed the words of {:?}", language, String::from_utf8_lossy(raw)
                );
            }
        }
    }
}

#[test]
fn a_vertical_tab_in_the_body_is_content_and_at_the_margin_is_spacing() {
    let raw = b"# a\x0bb \x0b\t\r\n#\x0b";
    let result = transform(raw, Language::Python, style_only(every_style_rule()));
    assert!(result.report.valid);
    assert_eq!(result.output, b"# a\x0bb\r\n#");
    assert_eq!(without_spacing(raw), b"#a\x0bb#");
    assert_eq!(without_spacing(raw), without_spacing(&result.output));
}
