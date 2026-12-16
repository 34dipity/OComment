//! What [`Layout::Compact`] leaves behind, line by line.

use ocomment_core::{
    ByteSpan, CommentKind, Disposition, Language, Layout, Policy, ScanOptions, TransformOptions,
    apply_edits, transform, transform_spans,
};
use proptest::prelude::*;

fn transformed(source: &[u8], language: Language, policy: Policy, layout: Layout) -> Vec<u8> {
    let result = transform(
        source,
        language,
        TransformOptions {
            scan: ScanOptions {
                policy,
                ..ScanOptions::default()
            },
            layout,
        },
    );
    let mut cursor = 0;
    for edit in &result.edits {
        assert!(
            edit.span.start <= edit.span.end,
            "inverted edit {:?}",
            edit.span
        );
        assert!(
            edit.span.start >= cursor,
            "edit {:?} overlaps its predecessor, which ended at {cursor}",
            edit.span
        );
        assert!(
            edit.span.end <= source.len(),
            "edit {:?} reaches past the {}-byte source",
            edit.span,
            source.len()
        );
        cursor = edit.span.end;
    }
    assert_eq!(
        apply_edits(source, &result.edits),
        result.output,
        "the edits do not reproduce the output"
    );
    assert_eq!(
        result
            .report
            .comments
            .iter()
            .filter(|comment| comment.action().removes())
            .count(),
        result.edits.len(),
        "one edit per removed comment"
    );
    assert_eq!(
        result.source_map.original_to_output(source.len()),
        Some(result.output.len()),
        "the end of the source does not map to the end of the output"
    );
    assert_eq!(
        result.source_map.output_to_original(result.output.len()),
        Some(source.len()),
        "the end of the output does not map back to the end of the source"
    );
    assert_eq!(
        result.source_map.original_to_output(0),
        Some(0),
        "the start of the source does not map to the start of the output"
    );
    result.output
}

fn compact(source: &str) -> String {
    String::from_utf8(transformed(
        source.as_bytes(),
        Language::Rust,
        Policy::Standard,
        Layout::Compact,
    ))
    .expect("compact never splits a character")
}

fn lines(source: &str) -> String {
    String::from_utf8(transformed(
        source.as_bytes(),
        Language::Rust,
        Policy::Standard,
        Layout::Lines,
    ))
    .expect("lines never splits a character")
}

#[test]
fn a_comment_alone_on_its_line_takes_the_line_with_it() {
    let source = "fn main() {}\n// one\n// two\nlet x = 1;\n";
    assert_eq!(compact(source), "fn main() {}\nlet x = 1;\n");
    assert_eq!(lines(source), "fn main() {}\n\n\nlet x = 1;\n");
}

#[test]
fn indentation_of_a_removed_line_goes_with_it() {
    let source = "fn main() {\n    // note\n    let x = 1;\n}\n";
    assert_eq!(compact(source), "fn main() {\n    let x = 1;\n}\n");
    assert_eq!(lines(source), "fn main() {\n    \n    let x = 1;\n}\n");
}

#[test]
fn a_removal_does_not_lengthen_the_blank_run_it_stood_in() {
    let source = "use std::io;\n\n// what this is for\n// and what it is not\n\npub struct P;\n";
    assert_eq!(compact(source), "use std::io;\n\npub struct P;\n");
    assert_eq!(lines(source), "use std::io;\n\n\n\n\npub struct P;\n");
}

#[test]
fn the_longer_of_the_two_blank_runs_survives() {
    assert_eq!(compact("a\n\n\n// note\n\nb\n"), "a\n\n\nb\n");
    assert_eq!(compact("a\n\n// note\n\n\nb\n"), "a\n\n\nb\n");
}

#[test]
fn a_one_sided_blank_run_is_left_alone() {
    assert_eq!(compact("a\n// note\n\nb\n"), "a\n\nb\n");
    assert_eq!(compact("a\n\n// note\nb\n"), "a\n\nb\n");
    assert_eq!(compact("a\n// note\nb\n"), "a\nb\n");
}

#[test]
fn repeated_rewrites_leave_disjoint_compact_removals() {
    let options = TransformOptions {
        scan: ScanOptions {
            policy: Policy::Conservative,
            style: ocomment_core::StyleRules {
                space_after_marker: Some(true),
                ..Default::default()
            },
            ..ScanOptions::default()
        },
        layout: Layout::Compact,
    };
    let expected = b"/// Alpha.\n\n/// Beta.\n\nfn f() {}\n";
    for source in [
        b"///Alpha.\n\n// remove\n\n///Beta.\n\n// remove\n\nfn f() {}\n".as_slice(),
        b"/// Alpha.\n\n// remove\n\n/// Beta.\n\n// remove\n\nfn f() {}\n",
    ] {
        let result = transform(source, Language::Rust, options.clone());
        assert!(result.report.valid);
        assert_eq!(result.output, expected);
        assert!(
            result
                .edits
                .windows(2)
                .all(|pair| pair[0].span.end <= pair[1].span.start)
        );
        assert_eq!(apply_edits(source, &result.edits), result.output);
        let again = transform(&result.output, Language::Rust, options.clone());
        assert!(again.report.valid);
        assert!(again.edits.is_empty());
    }
}

#[test]
fn comments_separated_by_blanks_collapse_as_one_block() {
    assert_eq!(compact("a\n\n// one\n\n// two\n\nb\n"), "a\n\nb\n");
    assert_eq!(compact("a\n\n// one\n// two\n\nb\n"), "a\n\nb\n");
}

#[test]
fn a_comment_sharing_a_line_with_code_takes_no_blank_lines() {
    assert_eq!(
        compact("a\n\nlet x = 1; // note\n\nb\n"),
        "a\n\nlet x = 1;\n\nb\n"
    );
}

#[test]
fn crlf_lines_keep_their_endings() {
    let source = "let x = 1;\r\n// note\r\nlet y = 2;\r\n";
    assert_eq!(compact(source), "let x = 1;\r\nlet y = 2;\r\n");
    let shared = "let x = 1; /* one\r\ntwo */ let y = 2;\r\n";
    assert_eq!(compact(shared), "let x = 1;\r\n let y = 2;\r\n");
    assert_eq!(lines(shared), "let x = 1; \r\n let y = 2;\r\n");
}

#[test]
fn the_first_line_of_a_file_goes_like_any_other() {
    let source = "// header\nfn main() {}\n";
    assert_eq!(compact(source), "fn main() {}\n");
    assert_eq!(lines(source), "\nfn main() {}\n");
    assert_eq!(compact("// only\n"), "");
    assert_eq!(compact("// only"), "");
}

#[test]
fn a_surviving_line_keeps_the_ending_it_had_or_its_absence() {
    assert_eq!(compact("let x = 1; // note"), "let x = 1;");
    assert_eq!(lines("let x = 1; // note"), "let x = 1; ");
    assert_eq!(compact("let x = 1;\n// note"), "let x = 1;\n");
    assert_eq!(compact("let x = 1;\n// one\n// two"), "let x = 1;\n");
    assert_eq!(compact("let x = 1; /* one\ntwo */"), "let x = 1;\n");
    assert_eq!(lines("let x = 1; /* one\ntwo */"), "let x = 1; \n");
}

#[test]
fn whitespace_left_before_an_end_of_line_comment_is_trimmed() {
    assert_eq!(compact("let x = 1; \t // note\n"), "let x = 1;\n");
    assert_eq!(lines("let x = 1; \t // note\n"), "let x = 1; \t \n");
    assert_eq!(compact("let x = 1; /* note */  \n"), "let x = 1;\n");
    assert_eq!(compact("let x = 1; /* note */  "), "let x = 1;");
}

#[test]
fn a_block_comment_that_shares_a_line_with_code_keeps_that_line() {
    let before = "let a = 1; /* one\ntwo\nthree */\nlet b = 2;\n";
    assert_eq!(compact(before), "let a = 1;\nlet b = 2;\n");
    assert_eq!(lines(before), "let a = 1; \n\n\nlet b = 2;\n");
    let after = "let a = 1;\n/* one\ntwo\nthree */ let b = 2;\n";
    assert_eq!(compact(after), "let a = 1;\n let b = 2;\n");
    let both = "let a = 1; /* one\ntwo\nthree */ let b = 2;\n";
    assert_eq!(compact(both), "let a = 1;\n let b = 2;\n");
    assert_eq!(lines(both), "let a = 1; \n\n let b = 2;\n");
}

#[test]
fn a_block_comment_alone_on_its_lines_takes_all_of_them() {
    let source = "let a = 1;\n/* one\ntwo\nthree */\nlet b = 2;\n";
    assert_eq!(compact(source), "let a = 1;\nlet b = 2;\n");
    assert_eq!(lines(source), "let a = 1;\n\n\n\nlet b = 2;\n");
}

#[test]
fn inline_removal_keeps_indentation_and_the_longer_whitespace_run() {
    for (source, expected) in [
        ("let x = a /* note */ + b;\n", "let x = a + b;\n"),
        ("let x = a /* note */   + b;\n", "let x = a   + b;\n"),
        ("let x = a   /* note */ + b;\n", "let x = a   + b;\n"),
        ("    /* note */ code;\n", "    code;\n"),
        ("\t/* note */ code;\r\n", "\tcode;\r\n"),
    ] {
        assert_eq!(compact(source), expected, "source: {source:?}");
    }
}

#[test]
fn inline_removal_keeps_html_whitespace_under_every_layout() {
    for layout in Layout::ALL {
        assert_eq!(
            transformed(b"a <!-- note --> b", Language::Html, Policy::All, layout,),
            b"a  b",
            "layout: {layout:?}",
        );
    }
}

#[test]
fn a_comment_between_two_tokens_is_left_exactly_as_lines_leaves_it() {
    for source in [
        "let x = a/* widen */+ b;\n",
        "let x = a/* widen */ + b;\n",
        "let x = a/* one */b/* two */c;\n",
    ] {
        assert_eq!(
            compact(source),
            lines(source),
            "compact and lines disagree about {source:?}"
        );
    }
}

#[test]
fn lines_and_columns_are_not_touched_by_the_compact_rules() {
    let source = "fn main() {\n    // note\n    let x = a /* widen */ + b; // trailing\n}\n";
    assert_eq!(
        String::from_utf8(transformed(
            source.as_bytes(),
            Language::Rust,
            Policy::Standard,
            Layout::Lines,
        ))
        .unwrap(),
        "fn main() {\n    \n    let x = a  + b; \n}\n"
    );
    assert_eq!(
        String::from_utf8(transformed(
            source.as_bytes(),
            Language::Rust,
            Policy::Standard,
            Layout::Columns,
        ))
        .unwrap(),
        "fn main() {\n           \n    let x = a             + b;            \n}\n"
    );
    assert_eq!(compact(source), "fn main() {\n    let x = a + b;\n}\n");
}

#[test]
fn an_html_comment_still_closes_up_completely() {
    let whole_line = "<p>a</p>\n<!-- note -->\n<p>b</p>\n";
    assert_eq!(
        String::from_utf8(transformed(
            whole_line.as_bytes(),
            Language::Html,
            Policy::All,
            Layout::Compact,
        ))
        .unwrap(),
        "<p>a</p>\n<p>b</p>\n"
    );
    let inline = "a<!-- one\ntwo -->b";
    assert_eq!(
        String::from_utf8(transformed(
            inline.as_bytes(),
            Language::Html,
            Policy::All,
            Layout::Compact,
        ))
        .unwrap(),
        "ab"
    );
    let trailing = "<p>a</p> <!-- one\ntwo -->\n<p>b</p>\n";
    assert_eq!(
        String::from_utf8(transformed(
            trailing.as_bytes(),
            Language::Html,
            Policy::All,
            Layout::Compact,
        ))
        .unwrap(),
        "<p>a</p>\n<p>b</p>\n"
    );
}

#[test]
fn a_unicode_line_terminator_ends_a_line_like_any_other() {
    let source = "let a = 1;\u{2028}// note\u{2028}let b = 2;\n";
    assert_eq!(
        String::from_utf8(transformed(
            source.as_bytes(),
            Language::JavaScript,
            Policy::Standard,
            Layout::Compact,
        ))
        .unwrap(),
        "let a = 1;\u{2028}let b = 2;\n"
    );
    assert_eq!(
        String::from_utf8(transformed(
            source.as_bytes(),
            Language::JavaScript,
            Policy::Standard,
            Layout::Lines,
        ))
        .unwrap(),
        "let a = 1;\u{2028} \u{2028}let b = 2;\n"
    );
}

#[test]
fn a_kept_comment_holds_its_line_open() {
    let source = "// rustfmt::skip\n// note\nfn main() {}\n";
    assert_eq!(compact(source), "// rustfmt::skip\nfn main() {}\n");
    let shared = "let x = 1; // rustfmt::skip\n/* note */\nlet y = 2;\n";
    assert_eq!(compact(shared), "let x = 1; // rustfmt::skip\nlet y = 2;\n");
}

#[test]
fn external_spans_with_blanks_between_them_stay_non_overlapping() {
    let source = b"x\na  \nb";
    let result = transform_spans(
        source,
        Language::Unknown,
        &[
            (ByteSpan::new(2, 3), CommentKind::Line),
            (ByteSpan::new(4, 5), CommentKind::Line),
        ],
        TransformOptions {
            layout: Layout::Compact,
            ..TransformOptions::default()
        },
    )
    .expect("the spans are sorted, non-empty and inside the source");
    let mut cursor = 0;
    for edit in &result.edits {
        assert!(
            edit.span.start >= cursor,
            "edit {:?} overlaps its predecessor, which ended at {cursor}",
            edit.span
        );
        cursor = edit.span.end;
    }
    assert_eq!(apply_edits(source, &result.edits), result.output);
    assert_eq!(result.output, b"x\n\nb");
}

fn only_span(source: &[u8], needle: &[u8]) -> ByteSpan {
    let mut found = source
        .windows(needle.len())
        .enumerate()
        .filter(|(_, window)| *window == needle)
        .map(|(start, _)| start);
    let start = found
        .next()
        .unwrap_or_else(|| panic!("`{}` is not in the source", String::from_utf8_lossy(needle)));
    assert_eq!(
        found.next(),
        None,
        "`{}` occurs more than once",
        String::from_utf8_lossy(needle)
    );
    ByteSpan::new(start, start + needle.len())
}

#[test]
fn external_spans_keep_the_comment_a_yaml_block_scalar_leans_on() {
    let source =
        b"a: 1 # trailing note\nk: |\n  body\n# ends the block\n  # yamllint disable\nz: 1\n";
    let trailing = only_span(source, b"# trailing note");
    let ends_block = only_span(source, b"# ends the block");
    let directive = only_span(source, b"# yamllint disable");
    let expected: [(Layout, &[u8]); 3] = [
        (
            Layout::Lines,
            b"a: 1 \nk: |\n  body\n# ends the block\n  # yamllint disable\nz: 1\n",
        ),
        (
            Layout::Columns,
            b"a: 1                \nk: |\n  body\n# ends the block\n  # yamllint disable\nz: 1\n",
        ),
        (
            Layout::Compact,
            b"a: 1\nk: |\n  body\n# ends the block\n  # yamllint disable\nz: 1\n",
        ),
    ];
    for (layout, output) in expected {
        let result = transform_spans(
            source,
            Language::Yaml,
            &[
                (trailing, CommentKind::Line),
                (ends_block, CommentKind::Line),
                (directive, CommentKind::Directive),
            ],
            TransformOptions {
                layout,
                ..TransformOptions::default()
            },
        )
        .expect("the spans are sorted, non-empty and inside the source");
        assert_eq!(
            result.report.comments[1].disposition(),
            &Disposition::Keep {
                reason: "structural in a YAML block scalar trail".into()
            },
            "{layout:?} let the hand-off remove the comment the block scalar ends at"
        );
        assert!(
            result.edits.iter().all(|edit| edit.span != ends_block),
            "{layout:?} emitted an edit for it anyway: {:?}",
            result.edits
        );
        assert_eq!(
            result.edits.len(),
            1,
            "{layout:?} edits: {:?}",
            result.edits
        );
        assert_eq!(result.edits[0].span.end, trailing.end, "{layout:?}");
        assert_eq!(result.output, output, "{layout:?}");
        assert_eq!(
            apply_edits(source, &result.edits),
            result.output,
            "{layout:?}"
        );
    }
}

proptest! {
    #[test]
    fn inline_removal_preserves_the_longer_run_without_joining_tokens(
        before in 0usize..8, after in 0usize..8)
    {
        let source = format!("left{}/* note */{}right\n", " ".repeat(before), " ".repeat(after));
        let expected = format!("left{}right\n", " ".repeat(before.max(after).max(1)));
        prop_assert_eq!(compact(&source), expected);
    }

    #[test]
    fn compact_equals_lines_when_no_comment_ends_its_line(
        left in "[a-z]{1,8}", body in "[a-z ]{0,20}", right in "[a-z]{1,8}", tail in "[a-z]{1,8}")
    {
        let source = format!("{left}/*{body}*/{right}\n{tail}\n");
        prop_assert_eq!(compact(&source), lines(&source));
    }

    #[test]
    fn compact_drops_the_line_that_lines_leaves_blank(
        indent in " {0,6}", body in "[a-z ]{0,20}", head in "[a-z]{1,8}", tail in "[a-z]{1,8}")
    {
        let source = format!("{head}\n{indent}// note {body}\n{tail}\n");
        let compacted = compact(&source);
        prop_assert_eq!(&compacted, &format!("{head}\n{tail}\n"));
        prop_assert_eq!(lines(&source), format!("{head}\n{indent}\n{tail}\n"));
        prop_assert!(compacted.len() < lines(&source).len());
    }
}
