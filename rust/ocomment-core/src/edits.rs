//! Byte edits and their source maps.

/// A half-open byte range `[start, end)`.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[cfg_attr(not(kani), derive(serde::Serialize, serde::Deserialize))]
pub struct ByteSpan {
    /// The first byte of the range.
    pub start: usize,
    /// One byte past the last byte of the range.
    pub end: usize,
}

impl ByteSpan {
    /// The span running from `start` up to, but not including, `end`.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
    /// The number of bytes covered, or `0` when `end` precedes `start`.
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }
    /// Whether the span covers no bytes at all.
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }
    /// Whether `offset` falls inside the span.
    /// The `end` offset does not.
    pub const fn contains(self, offset: usize) -> bool {
        self.start <= offset && offset < self.end
    }
    /// Whether the two spans overlap: each starts before the other ends.
    /// For two non-empty spans that is exactly sharing at least one byte.
    pub const fn intersects(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }
}

/// One replacement of a byte range.
///
/// The edits of a [`TransformResult`](crate::TransformResult) are sorted and non-overlapping, so [`apply_edits`](crate::apply_edits) can walk them once.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(not(kani), derive(serde::Serialize, serde::Deserialize))]
pub struct Edit {
    /// The bytes to replace.
    pub span: ByteSpan,
    /// The bytes to put there, empty to delete.
    /// Serde renders these as a lossy UTF-8 string.
    #[cfg_attr(not(kani), serde(with = "crate::types::bytes_serde"))]
    pub replacement: Vec<u8>,
}

/// One unchanged or replaced source-map section.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(not(kani), derive(serde::Serialize, serde::Deserialize))]
pub struct SourceMapSegment {
    /// The bytes in the original source.
    pub original: ByteSpan,
    /// The bytes they became in the output.
    pub output: ByteSpan,
    /// True when the section is unchanged, so an offset maps through it byte for byte; false for a replaced section, where every original offset maps to the start of the replacement.
    pub exact: bool,
}

/// Where each byte of the original source ended up in the output.
///
/// This is what lets an editor keep a cursor, a diagnostic, or a breakpoint pointing at the right place after a removal.
///
/// # Examples
///
/// ```
/// use ocomment_core::{Language, TransformOptions, transform};
///
/// let source = b"let x = 1; // note\nlet y = 2;\n";
/// let result = transform(source, Language::Rust, TransformOptions::default());
/// let map = &result.source_map;
///
/// // The `let y` on the second line survived, at a lower offset.
/// let original = source.windows(5).position(|w| w == b"let y").unwrap();
/// let moved = map.original_to_output(original).unwrap();
/// assert_eq!(&result.output[moved..moved + 5], b"let y");
/// assert_eq!(map.output_to_original(moved), Some(original));
/// ```
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(not(kani), derive(serde::Serialize, serde::Deserialize))]
pub struct SourceMap {
    /// The sections, in order, covering the whole of both sides.
    pub segments: Vec<SourceMapSegment>,
}

impl SourceMap {
    /// Build a byte source map for sorted, non-overlapping edits.
    ///
    /// # Panics
    ///
    /// Panics if an edit has `start > end`, starts before its predecessor ends, or reaches past `source_len` — the same contract [`apply_edits`](crate::apply_edits) enforces, so a map is never built for edits that could not be applied.
    pub fn from_edits(source_len: usize, edits: &[Edit]) -> Self {
        let mut original = 0;
        let mut output = 0;
        let mut segments = Vec::with_capacity(edits.len() * 2 + 1);
        for edit in edits {
            validate_span(edit.span, original, source_len)
                .unwrap_or_else(|message| panic!("{message}"));
            if original < edit.span.start {
                let length = edit.span.start - original;
                segments.push(SourceMapSegment {
                    original: ByteSpan::new(original, edit.span.start),
                    output: ByteSpan::new(output, output + length),
                    exact: true,
                });
                output += length;
            }
            segments.push(SourceMapSegment {
                original: edit.span,
                output: ByteSpan::new(output, output + edit.replacement.len()),
                exact: false,
            });
            output += edit.replacement.len();
            original = edit.span.end;
        }
        if original < source_len || segments.is_empty() {
            segments.push(SourceMapSegment {
                original: ByteSpan::new(original, source_len),
                output: ByteSpan::new(output, output + source_len - original),
                exact: true,
            });
        }
        Self { segments }
    }

    /// Where an original offset landed in the output.
    ///
    /// An offset inside a replaced section maps to the start of that replacement, and the end of the source maps to the end of the output.
    /// `None` when `offset` is past the end of the original.
    pub fn original_to_output(&self, offset: usize) -> Option<usize> {
        for segment in &self.segments {
            if segment.original.contains(offset) {
                return if segment.exact {
                    Some(segment.output.start + offset - segment.original.start)
                } else {
                    Some(segment.output.start)
                };
            }
        }
        self.segments
            .last()
            .and_then(|segment| (offset == segment.original.end).then_some(segment.output.end))
    }

    /// Where an output offset came from in the original.
    ///
    /// The mirror of [`Self::original_to_output`], with the same rule for replaced sections and the same `None` past the end.
    pub fn output_to_original(&self, offset: usize) -> Option<usize> {
        for segment in &self.segments {
            if segment.output.contains(offset) {
                return if segment.exact {
                    Some(segment.original.start + offset - segment.output.start)
                } else {
                    Some(segment.original.start)
                };
            }
        }
        self.segments
            .last()
            .and_then(|segment| (offset == segment.output.end).then_some(segment.original.end))
    }
}

/// Apply sorted, non-overlapping half-open edits.
///
/// The bytes outside the edited spans are copied through untouched, which is what makes a transformation byte-preserving: a BOM, CRLF line endings, a missing final newline, and bytes that are not UTF-8 at all all survive.
///
/// # Panics
///
/// Panics if an edit has `start > end`, starts before its predecessor ends, or reaches past the end of `source`.
/// The edits of a [`TransformResult`](crate::TransformResult) always satisfy that contract; edits assembled by hand have to be sorted first.
///
/// # Examples
///
/// ```
/// use ocomment_core::{ByteSpan, Edit, Language, TransformOptions, apply_edits, transform};
///
/// let edits = [Edit {
///     span: ByteSpan::new(3, 8),
///     replacement: b"there".to_vec(),
/// }];
/// assert_eq!(apply_edits(b"hi world", &edits), b"hi there");
///
/// // Re-applying a transformation's own edits reproduces its output.
/// let source = b"let x = 1; // note\n";
/// let result = transform(source, Language::Rust, TransformOptions::default());
/// assert_eq!(apply_edits(source, &result.edits), result.output);
/// ```
pub fn apply_edits(source: &[u8], edits: &[Edit]) -> Vec<u8> {
    let (output, _, _) = apply_batch(source, edits, |edit| (edit.span, &edit.replacement))
        .unwrap_or_else(|message| panic!("{message}"));
    output
}

/// Return the edited bytes and the offsets where the unchanged tail begins on each side.
pub(crate) fn apply_batch<T>(
    source: &[u8],
    edits: &[T],
    parts: impl Fn(&T) -> (ByteSpan, &[u8]),
) -> Result<(Vec<u8>, usize, usize), &'static str> {
    let mut cursor = 0;
    let mut length = source.len();
    for edit in edits {
        let (span, bytes) = parts(edit);
        validate_span(span, cursor, source.len())?;
        length = length
            .saturating_sub(span.len())
            .saturating_add(bytes.len());
        cursor = span.end;
    }

    let mut output = Vec::with_capacity(length);
    cursor = 0;
    for edit in edits {
        let (span, bytes) = parts(edit);
        output.extend_from_slice(&source[cursor..span.start]);
        output.extend_from_slice(bytes);
        cursor = span.end;
    }
    let new_tail = output.len();
    output.extend_from_slice(&source[cursor..]);
    Ok((output, cursor, new_tail))
}

pub(crate) const fn validate_span(
    span: ByteSpan,
    cursor: usize,
    source_len: usize,
) -> Result<(), &'static str> {
    if span.start > span.end {
        Err("edit has an inverted span")
    } else if span.start < cursor {
        Err("edits overlap or are not sorted")
    } else if span.end > source_len {
        Err("edit is outside the source")
    } else {
        Ok(())
    }
}
