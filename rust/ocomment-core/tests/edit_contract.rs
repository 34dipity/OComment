//! Batch validation, preservation and byte offsets share a public contract.

use ocomment_core::{
    ByteSpan, DocumentChange, Edit, IncrementalDocument, IncrementalError, Language, ScanOptions,
    SourceMap, apply_edits,
};

fn change(start: usize, end: usize, bytes: &[u8]) -> Edit {
    Edit {
        span: ByteSpan::new(start, end),
        replacement: bytes.to_vec(),
    }
}

proptest::proptest! {
    #[test]
    fn arbitrary_edits_keep_the_untouched_bytes_and_both_positions(
        chunks in proptest::collection::vec(
            proptest::prelude::any::<(Vec<u8>, Vec<u8>, Vec<u8>)>(),
            0..32,
        ),
        tail in proptest::prelude::any::<Vec<u8>>(),
    ) {
        let mut input = Vec::new();
        let mut output = Vec::<u8>::new();
        let mut edits = Vec::new();
        let mut positions = Vec::new();
        for (kept, removed, replacement) in chunks {
            positions.push((input.len(), output.len(), kept.len()));
            input.extend(&kept);
            output.extend(&kept);
            let start = input.len();
            input.extend(removed);
            output.extend(&replacement);
            edits.push(Edit { span: ByteSpan::new(start, input.len()), replacement });
        }
        positions.push((input.len(), output.len(), tail.len()));
        input.extend(&tail);
        output.extend(&tail);

        proptest::prop_assert_eq!(apply_edits(&input, &edits), &output[..]);
        let map = SourceMap::from_edits(input.len(), &edits);
        for (original, mapped, len) in positions {
            for offset in 0..len {
                proptest::prop_assert_eq!(map.original_to_output(original + offset), Some(mapped + offset));
                proptest::prop_assert_eq!(map.output_to_original(mapped + offset), Some(original + offset));
            }
        }
        proptest::prop_assert_eq!(map.original_to_output(input.len()), Some(output.len()));
        proptest::prop_assert_eq!(map.output_to_original(output.len()), Some(input.len()));
    }
}

#[test]
fn adjacent_edits_map_exact_bytes_and_both_ends() {
    let input = b"abcdefgh";
    let edits = [
        change(0, 0, b"@"),
        change(0, 2, b""),
        change(2, 4, b"9"),
        change(5, 6, b"-#"),
        change(8, 8, b"!!!"),
    ];
    let output = apply_edits(input, &edits);
    assert_eq!(output, b"@9e-#gh!!!");
    let map = SourceMap::from_edits(input.len(), &edits);
    let segments = map
        .segments
        .iter()
        .map(|s| (s.original, s.output, s.exact))
        .collect::<Vec<_>>();
    let span = ByteSpan::new;
    assert_eq!(
        segments,
        [
            (span(0, 0), span(0, 1), false),
            (span(0, 2), span(1, 1), false),
            (span(2, 4), span(1, 2), false),
            (span(4, 5), span(2, 3), true),
            (span(5, 6), span(3, 5), false),
            (span(6, 8), span(5, 7), true),
            (span(8, 8), span(7, 10), false),
        ]
    );
    for (i, position) in [1, 1, 1, 1, 2, 3, 5, 6, 10].into_iter().enumerate() {
        assert_eq!(map.original_to_output(i), Some(position));
    }
    for (i, position) in [0, 2, 4, 5, 5, 6, 7, 8, 8, 8, 8].into_iter().enumerate() {
        assert_eq!(map.output_to_original(i), Some(position));
    }
    assert_eq!(map.original_to_output(input.len() + 1), None);
    assert_eq!(map.output_to_original(output.len() + 1), None);
}

#[test]
fn exact_tail_and_empty_documents_have_an_end_position() {
    for input in [&b""[..], b"\x00\xff\r\n"] {
        let map = SourceMap::from_edits(input.len(), &[]);
        assert_eq!(map.segments.len(), 1);
        assert!(map.segments[0].exact);
        for i in 0..=input.len() {
            assert_eq!(map.original_to_output(i), Some(i));
            assert_eq!(map.output_to_original(i), Some(i));
        }
    }
    let edits = [change(1, 3, b"ZZZ")];
    let map = SourceMap::from_edits(6, &edits);
    assert_eq!(map.segments.len(), 3);
    assert_eq!(map.segments[2].original, ByteSpan::new(3, 6));
    assert_eq!(map.segments[2].output, ByteSpan::new(4, 7));
    assert_eq!(map.original_to_output(6), Some(7));
    assert_eq!(map.output_to_original(7), Some(6));
}

#[test]
fn invalid_batches_are_rejected_before_an_editor_can_commit_them() {
    let input = b"abc";
    for edits in [
        vec![change(2, 1, b"")],
        vec![change(0, 4, b"x")],
        vec![change(1, 3, b""), change(2, 2, b"!")],
        vec![change(2, 2, b"x"), change(1, 1, b"y")],
    ] {
        assert!(std::panic::catch_unwind(|| apply_edits(input, &edits)).is_err());
        assert!(std::panic::catch_unwind(|| SourceMap::from_edits(input.len(), &edits)).is_err());
        let mut doc =
            IncrementalDocument::new(input.to_vec(), Language::Haskell, ScanOptions::default(), 1);
        let changes: Vec<_> = edits
            .into_iter()
            .map(|edit| DocumentChange {
                span: edit.span,
                replacement: edit.replacement,
            })
            .collect();
        assert_eq!(
            doc.apply_changes(&changes, 2),
            Err(IncrementalError::InvalidSpan)
        );
        assert_eq!(doc.version(), 1);
        assert_eq!(doc.source(), input);
        let valid = DocumentChange {
            span: ByteSpan::new(3, 3),
            replacement: vec![0],
        };
        doc.apply_changes(&[valid], 2).unwrap();
        assert_eq!(doc.source(), b"abc\0");
    }
}
