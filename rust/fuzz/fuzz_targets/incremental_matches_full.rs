#![no_main]

use libfuzzer_sys::fuzz_target;
use ocomment_core::{
    ByteSpan, Dialect, DocumentChange, IncrementalDocument, IncrementalError, Language, Layout,
    ScanOptions, TransformOptions, transform,
};

fuzz_target!(|input: &[u8]| {
    let (source, replacement, left, right) = match input {
        [split, left, right, rest @ ..] => {
            let (source, replacement) = rest.split_at(usize::from(*split) % (rest.len() + 1));
            (source, replacement, usize::from(*left), usize::from(*right))
        }
        _ => (input, &[][..], 0, input.len()),
    };
    let a = left % (source.len() + 1);
    let b = right % (source.len() + 1);
    let span = ByteSpan::new(a.min(b), a.max(b));
    let change = DocumentChange {
        span,
        replacement: replacement.to_vec(),
    };
    let edited = [&source[..span.start], replacement, &source[span.end..]].concat();
    let layout = Layout::ALL[left % Layout::ALL.len()];
    let languages = Language::ALL
        .into_iter()
        .map(|language| (language, Dialect::Standard))
        .chain([(Language::Haskell, Dialect::LiterateHaskell)]);

    for (language, dialect) in languages {
        let options = ScanOptions {
            dialect,
            ..ScanOptions::default()
        };
        let mut document = IncrementalDocument::new(source.to_vec(), language, options.clone(), 0);
        let invalid = DocumentChange {
            span: ByteSpan::new(source.len() + 1, source.len() + 1),
            replacement: Vec::new(),
        };
        assert_eq!(
            document.apply_changes(&[invalid], 1),
            Err(IncrementalError::InvalidSpan),
        );
        assert_eq!(document.source(), source);
        assert_eq!(document.version(), 0);
        document
            .apply_changes(std::slice::from_ref(&change), 1)
            .unwrap();
        assert_eq!(document.source(), edited);
        let fresh = IncrementalDocument::new(edited.clone(), language, options.clone(), 1);
        assert_eq!(
            document.safe_checkpoints(),
            fresh.safe_checkpoints(),
            "{language}/{dialect}"
        );
        assert_eq!(
            document.checkpoints(),
            fresh.checkpoints(),
            "{language}/{dialect}"
        );
        let full = transform(
            &edited,
            language,
            TransformOptions {
                scan: options,
                layout,
            },
        );
        assert_eq!(document.report(), &full.report, "{language}/{dialect}");
        assert_eq!(document.transform(layout), full, "{language}/{dialect}");
    }
});
