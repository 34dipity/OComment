use crate::{
    ByteSpan, Comment, Language, Layout, PreparedScanner, ScanOptions, ScanReport,
    TransformOptions, TransformResult,
    scanner::{
        RestartRules, preamble_is_settled, scan_until_checkpoint_prepared,
        scan_with_checkpoints_prepared,
    },
    transform::transform_report,
};
use thiserror::Error;

/// The units a client counts a position's `character` in.
///
/// This is the LSP `positionEncoding` capability.
/// The engine's own coordinates are always byte offsets; an encoding only says how to read the numbers a client sends.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PositionEncoding {
    /// UTF-8 code units, which are the bytes themselves.
    Utf8,
    /// UTF-16 code units, the LSP default and this one too.
    #[default]
    Utf16,
    /// Unicode scalar values, one per character.
    Utf32,
}

/// One edit a client made to a document.
///
/// The spans of a batch address the document as it stands *before* the batch, so a client never has to compensate for its own earlier changes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentChange {
    /// The bytes to replace, empty to insert at that offset.
    pub span: ByteSpan,
    /// The bytes to put there, empty to delete.
    pub replacement: Vec<u8>,
}

/// A document that rescans only what an edit disturbed.
///
/// This is the path an editor takes, where a full scan on every keystroke would be wasted work.
/// The document keeps the previous revision's report and its restart points, and an edit is answered by scanning from the last safe point before it up to the first point where the new scan converges with the old one; everything outside that window is reused, with the spans past the edit shifted by its length delta.
///
/// The result is byte-for-byte the report [`scan`](crate::scan) would have produced for the same bytes — a restart point is only used while the bytes around it still permit one, and a scan that fails to converge simply runs to the end.
/// [`Self::last_rescan_span`] says how much of the document the last edit actually cost.
///
/// # Examples
///
/// ```
/// use ocomment_core::{
///     ByteSpan, DocumentChange, IncrementalDocument, IncrementalError, Language, ScanOptions,
/// };
///
/// let mut document = IncrementalDocument::new(
///     b"let x = 1; // note\nlet y = 2;\n".to_vec(),
///     Language::Rust,
///     ScanOptions::default(),
///     1,
/// );
/// assert_eq!(document.report().comments.len(), 1);
///
/// let end = document.source().len() - 1;
/// let report = document
///     .apply_changes(
///         &[DocumentChange {
///             span: ByteSpan::new(end, end),
///             replacement: b" // more".to_vec(),
///         }],
///         2,
///     )
///     .unwrap();
/// assert_eq!(report.comments.len(), 2);
///
/// assert_eq!(
///     document.apply_changes(&[], 2),
///     Err(IncrementalError::StaleVersion {
///         received: 2,
///         current: 2,
///     }),
/// );
/// assert_eq!(document.version(), 2);
/// assert_eq!(document.report().comments.len(), 2);
/// ```
#[derive(Clone, Debug)]
pub struct IncrementalDocument {
    source: Vec<u8>,
    language: Language,
    options: ScanOptions,
    prepared: PreparedScanner,
    scanned: Vec<Comment>,
    report: ScanReport,
    checkpoints: Vec<usize>,
    safe_checkpoints: Vec<usize>,
    version: i64,
    last_rescan: ByteSpan,
}

/// Why an edit or a position was refused.
///
/// Every one of these is raised before the document is touched, so a refused call leaves the previous revision intact.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum IncrementalError {
    /// The batch's version does not advance on the current one, so it describes a revision that has already been overtaken.
    #[error("stale document version {received}; current version is {current}")]
    StaleVersion {
        /// The version the batch claimed.
        received: i64,
        /// The version the document is already at.
        current: i64,
    },
    /// A change is inverted, starts before its predecessor ends, or reaches past the end of the document.
    #[error("change span lies outside the document")]
    InvalidSpan,
    /// The line does not exist, or `character` does not land on a boundary of the encoding it was counted in.
    #[error("position does not lie on a valid encoding boundary")]
    InvalidPosition,
}

impl IncrementalDocument {
    /// Scan `source` once and hold on to what it takes to rescan cheaply.
    ///
    /// `version` is the client's revision number for these bytes; every later [`Self::apply_changes`] has to advance on it.
    pub fn new(source: Vec<u8>, language: Language, options: ScanOptions, version: i64) -> Self {
        let prepared = PreparedScanner::lossy(options.clone());
        let (mut report, safe_checkpoints) =
            scan_with_checkpoints_prepared(&source, language, &prepared, 0);
        let scanned = report.comments.clone();
        crate::scanner::apply_allow_rules(
            &source,
            &mut report.comments,
            &options,
            &prepared.patterns,
        );
        report.runs = crate::scanner::apply_style_rules(
            &source,
            language,
            &mut report.comments,
            &options,
            &mut report.diagnostics,
        );
        let checkpoints = line_checkpoints(&source);
        let last_rescan = ByteSpan::new(0, source.len());
        Self {
            source,
            language,
            options,
            prepared,
            scanned,
            report,
            checkpoints,
            safe_checkpoints,
            version,
            last_rescan,
        }
    }

    /// The current bytes of the document.
    pub fn source(&self) -> &[u8] {
        &self.source
    }
    /// The scan of the current bytes.
    pub fn report(&self) -> &ScanReport {
        &self.report
    }
    /// The language the document is scanned as, fixed when it was created.
    pub const fn language(&self) -> Language {
        self.language
    }
    /// The options the document is scanned under, fixed when it was created.
    pub fn scan_options(&self) -> &ScanOptions {
        &self.options
    }
    /// The bytes a removal would write, from the report already in hand.
    ///
    /// No comment is scanned again: this is the current report run through the same layout and source-map engine [`transform`](crate::transform) uses.
    /// A YAML document does get one extra lexical pass in there, because where a block scalar body ends decides which comment lines a removal has to take whole and no report carries that; it is linear, like the edit walk beside it, and every other language skips it on the language check.
    pub fn transform(&self, layout: Layout) -> TransformResult {
        transform_report(
            &self.source,
            self.report.clone(),
            TransformOptions {
                scan: self.options.clone(),
                layout,
            },
        )
    }
    /// The revision number of the current bytes.
    pub const fn version(&self) -> i64 {
        self.version
    }
    /// The stretch of the current bytes the last edit had to rescan.
    ///
    /// A fresh document reports the whole source.
    /// An edit that reused both ends reports only the window between them, which is what makes the saving measurable rather than assumed.
    pub const fn last_rescan_span(&self) -> ByteSpan {
        self.last_rescan
    }
    /// The byte offset each line starts at, `0` first.
    ///
    /// A CRLF pair counts as one terminator, so `checkpoints()[n]` is where line `n` begins for [`Self::byte_offset`].
    pub fn checkpoints(&self) -> &[usize] {
        &self.checkpoints
    }
    /// The offsets a rescan may restart from and still reproduce a full scan.
    ///
    /// Far fewer than [`Self::checkpoints`]: a line start only qualifies while the scanner is in a clean top-level state there and the bytes around it keep it that way.
    pub fn safe_checkpoints(&self) -> &[usize] {
        &self.safe_checkpoints
    }

    /// Apply a sorted, non-overlapping batch whose spans refer to the current document snapshot.
    /// Validation is transactional: an invalid batch does not alter the source, report, checkpoints, or version.
    ///
    /// An empty batch is accepted and only advances the version, which is what a client that saved without typing sends.
    ///
    /// # Errors
    ///
    /// [`IncrementalError::StaleVersion`] when `version` does not advance on the current one, and [`IncrementalError::InvalidSpan`] when a change is inverted, starts before its predecessor ends, or reaches past the end of the document.
    /// Both are raised before anything is written.
    ///
    /// # Examples
    ///
    /// See [`IncrementalDocument`] for a worked edit.
    pub fn apply_changes(
        &mut self,
        changes: &[DocumentChange],
        version: i64,
    ) -> Result<&ScanReport, IncrementalError> {
        if version <= self.version {
            return Err(IncrementalError::StaleVersion {
                received: version,
                current: self.version,
            });
        }
        let Some(first) = changes.first() else {
            self.version = version;
            self.last_rescan = ByteSpan::new(self.source.len(), self.source.len());
            return Ok(&self.report);
        };
        let earliest = first.span.start;
        let (next, old_tail_start, new_tail_start) =
            crate::edits::apply_batch(&self.source, changes, |change| {
                (change.span, &change.replacement)
            })
            .map_err(|_| IncrementalError::InvalidSpan)?;
        let can_reuse = self
            .report
            .diagnostics
            .iter()
            .all(crate::Diagnostic::is_rust_summary);
        let safe_start = if !can_reuse {
            0
        } else {
            let rules = RestartRules::of(&next, self.language);
            let usable = self
                .safe_checkpoints
                .partition_point(|point| *point <= earliest);
            self.safe_checkpoints[..usable]
                .iter()
                .copied()
                .rev()
                .find(|point| rules.permit_restart_at(&next, *point))
                .unwrap_or(0)
        };
        let old_convergence = if can_reuse {
            self.safe_checkpoints.iter().copied().find(|point| {
                *point >= old_tail_start.max(safe_start)
                    && preamble_is_settled(&self.source, *point)
                    && preamble_is_settled(&next, new_tail_start + point - old_tail_start)
            })
        } else {
            None
        };
        let mut reused_tail = None;
        let mut partial = None;
        if let Some(old_convergence) = old_convergence {
            let new_convergence = new_tail_start + old_convergence - old_tail_start;
            let (report, checkpoints, converged) = scan_until_checkpoint_prepared(
                &next[safe_start..],
                self.language,
                &self.prepared,
                safe_start,
                new_convergence,
            );
            if converged {
                reused_tail = Some((old_convergence, new_convergence));
                partial = Some((report, checkpoints, new_convergence));
            } else {
                partial = Some((report, checkpoints, next.len()));
            }
        }
        let (mut suffix, suffix_checkpoints, rescan_end) = partial.unwrap_or_else(|| {
            let (report, checkpoints) = scan_with_checkpoints_prepared(
                &next[safe_start..],
                self.language,
                &self.prepared,
                safe_start,
            );
            (report, checkpoints, next.len())
        });
        let mut comments: Vec<_> = self
            .scanned
            .iter()
            .take_while(|comment| comment.span.end <= safe_start)
            .cloned()
            .collect();
        comments.append(&mut suffix.comments);
        if let Some((old_convergence, new_convergence)) = reused_tail {
            comments.extend(
                self.scanned
                    .iter()
                    .filter(|comment| comment.span.start >= old_convergence)
                    .cloned()
                    .map(|mut comment| {
                        comment.span =
                            shift_tail_span(comment.span, old_convergence, new_convergence);
                        comment
                    }),
            );
        }
        let scanned = comments.clone();
        crate::scanner::apply_allow_rules(
            &next,
            &mut comments,
            &self.options,
            &self.prepared.patterns,
        );
        let runs = crate::scanner::apply_style_rules(
            &next,
            self.language,
            &mut comments,
            &self.options,
            &mut suffix.diagnostics,
        );
        let report = ScanReport {
            comments,
            runs,
            ..suffix
        };
        let mut safe_checkpoints: Vec<_> = self
            .safe_checkpoints
            .iter()
            .copied()
            .take_while(|point| *point < safe_start)
            .collect();
        safe_checkpoints.extend(suffix_checkpoints);
        if let Some((old_convergence, new_convergence)) = reused_tail {
            let rules = RestartRules::of(&next, self.language);
            safe_checkpoints.extend(
                self.safe_checkpoints
                    .iter()
                    .copied()
                    .filter(|point| *point > old_convergence)
                    .map(|point| new_convergence + point - old_convergence)
                    .filter(|point| rules.permit_restart_at(&next, *point)),
            );
        }
        debug_assert!(safe_checkpoints.is_sorted_by(|a, b| a < b));
        let checkpoints = line_checkpoints(&next);
        self.last_rescan = ByteSpan::new(safe_start, rescan_end);
        self.source = next;
        self.scanned = scanned;
        self.report = report;
        self.checkpoints = checkpoints;
        self.safe_checkpoints = safe_checkpoints;
        self.version = version;
        Ok(&self.report)
    }

    /// The byte offset of a line-and-character position.
    ///
    /// `line` is zero-based, and `character` is a zero-based offset into that line counted in the units `encoding` names.
    /// The end of a line is a valid position; the terminator itself is not part of the line.
    ///
    /// # Errors
    ///
    /// [`IncrementalError::InvalidPosition`] when the line does not exist,
    /// when `character` reaches past the end of the line, or when it lands inside a character instead of on a boundary.
    /// A line whose bytes are not valid UTF-8 has no UTF-16 or UTF-32 positions at all.
    pub fn byte_offset(
        &self,
        line: u32,
        character: u32,
        encoding: PositionEncoding,
    ) -> Result<usize, IncrementalError> {
        let start = *self
            .checkpoints
            .get(line as usize)
            .ok_or(IncrementalError::InvalidPosition)?;
        let raw_end = self
            .checkpoints
            .get(line as usize + 1)
            .copied()
            .unwrap_or(self.source.len());
        let end = if raw_end > start && self.source.get(raw_end - 1) == Some(&b'\n') {
            if raw_end > start + 1 && self.source.get(raw_end - 2) == Some(&b'\r') {
                raw_end - 2
            } else {
                raw_end - 1
            }
        } else if raw_end > start && self.source.get(raw_end - 1) == Some(&b'\r') {
            raw_end - 1
        } else {
            raw_end
        };
        let line_bytes = &self.source[start..end];
        match encoding {
            PositionEncoding::Utf8 => {
                let offset = start + character as usize;
                if offset <= end && std::str::from_utf8(&self.source[start..offset]).is_ok() {
                    Ok(offset)
                } else {
                    Err(IncrementalError::InvalidPosition)
                }
            }
            PositionEncoding::Utf16 | PositionEncoding::Utf32 => {
                let text = std::str::from_utf8(line_bytes)
                    .map_err(|_| IncrementalError::InvalidPosition)?;
                let mut units = 0u32;
                for (relative, ch) in text.char_indices() {
                    if units == character {
                        return Ok(start + relative);
                    }
                    units += if encoding == PositionEncoding::Utf16 {
                        ch.len_utf16() as u32
                    } else {
                        1
                    };
                    if units > character {
                        return Err(IncrementalError::InvalidPosition);
                    }
                }
                if units == character {
                    Ok(end)
                } else {
                    Err(IncrementalError::InvalidPosition)
                }
            }
        }
    }
}

fn shift_tail_span(span: ByteSpan, old_base: usize, new_base: usize) -> ByteSpan {
    ByteSpan::new(
        new_base + span.start - old_base,
        new_base + span.end - old_base,
    )
}

fn line_checkpoints(source: &[u8]) -> Vec<usize> {
    let mut lines = vec![0];
    let mut index = 0;
    while index < source.len() {
        if source[index] == b'\r' && source.get(index + 1) == Some(&b'\n') {
            index += 2;
            lines.push(index);
        } else if matches!(source[index], b'\r' | b'\n') {
            index += 1;
            lines.push(index);
        } else {
            index += 1;
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Disposition,
        scanner::{scan_checkpoint_watermarks, scan_with_checkpoints},
    };
    use proptest::{prelude::*, sample::select};

    fn weight(length: usize) -> u32 {
        u32::try_from(length).expect("the pool is far smaller than a weight")
    }

    fn lexical_byte() -> impl Strategy<Value = u8> {
        prop_oneof![
            4 => any::<u8>(),
            1 => Just(b'\n'),
            weight(crate::lexical_pool::BYTES.len()) => select(crate::lexical_pool::BYTES),
        ]
    }

    fn lexical_fragment() -> impl Strategy<Value = Vec<u8>> {
        prop_oneof![
            8 => lexical_byte().prop_map(|byte| vec![byte]),
            weight(crate::lexical_pool::TOKENS.len()) => select(crate::lexical_pool::TOKENS)
                .prop_map(<[u8]>::to_vec),
        ]
    }

    fn lexical_source(fragments: std::ops::Range<usize>) -> impl Strategy<Value = Vec<u8>> {
        prop::collection::vec(lexical_fragment(), fragments)
            .prop_map(|fragments| fragments.concat())
    }

    fn edit_endpoint() -> impl Strategy<Value = usize> {
        prop_oneof![
            1 => Just(0usize),
            1 => Just(usize::MAX),
            2 => any::<usize>(),
        ]
    }

    fn endpoint(source: &[u8], drawn: usize) -> usize {
        if drawn == usize::MAX {
            source.len()
        } else {
            drawn % (source.len() + 1)
        }
    }

    #[test]
    fn an_edit_endpoint_reaches_both_document_boundaries() {
        let source = b"// comment\n";
        assert_eq!(endpoint(source, 0), 0);
        assert_eq!(endpoint(source, usize::MAX), source.len());
        assert_eq!(endpoint(source, source.len()), source.len());
        assert_eq!(endpoint(b"", usize::MAX), 0);
        assert!(endpoint(source, 12345) <= source.len());
    }

    #[test]
    fn an_unmatched_markdown_code_span_withdraws_later_line_checkpoints() {
        let mut document = IncrementalDocument::new(
            b"text ```open\nnext".to_vec(),
            Language::Markdown,
            ScanOptions::default(),
            1,
        );
        assert_eq!(document.safe_checkpoints(), [0]);
        let end = document.source().len();
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(end, end),
                    replacement: b"```".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            document.source(),
            Language::Markdown,
            ScanOptions::default(),
            0,
        );
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    proptest! {
        #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

        #[test]
        fn safe_checkpoints_restart_every_builtin_scan_exactly(
            source in lexical_source(0..48),
        ) {
            for (language, dialect) in crate::lexical_pool::language_dialects() {
                let options = ScanOptions { dialect, ..ScanOptions::default() };
                for (point, consulted) in
                    scan_checkpoint_watermarks(&source, language, options.clone())
                {
                    prop_assert!(
                        consulted <= point,
                        "{}/{} offers a checkpoint at {} that a decision before it read through {}",
                        language, dialect, point, consulted,
                    );
                }
                let (full, checkpoints) =
                    scan_with_checkpoints(&source, language, options.clone(), 0);
                for point in checkpoints.iter().copied() {
                    let (suffix, suffix_checkpoints) = scan_with_checkpoints(
                        &source[point..],
                        language,
                        options.clone(),
                        point,
                    );
                    let comments: Vec<_> = full
                        .comments
                        .iter()
                        .filter(|comment| comment.span.start >= point)
                        .cloned()
                        .collect();
                    let diagnostics: Vec<_> = full
                        .diagnostics
                        .iter()
                        .filter(|diagnostic| diagnostic.span.start >= point)
                        .cloned()
                        .collect();
                    let tail: Vec<_> = checkpoints
                        .iter()
                        .copied()
                        .filter(|candidate| *candidate >= point)
                        .collect();
                    prop_assert_eq!(
                        &suffix.comments, &comments,
                        "{}/{} comments diverge restarting at {}", language, dialect, point,
                    );
                    prop_assert_eq!(
                        &suffix.diagnostics, &diagnostics,
                        "{}/{} diagnostics diverge restarting at {}", language, dialect, point,
                    );
                    prop_assert_eq!(
                        &suffix_checkpoints, &tail,
                        "{}/{} checkpoints diverge restarting at {}", language, dialect, point,
                    );
                }
            }
        }

        #[test]
        fn arbitrary_edits_leave_every_builtin_document_equal_to_a_full_scan(
            source in lexical_source(0..48),
            replacement in lexical_source(0..8),
            first in edit_endpoint(),
            second in edit_endpoint(),
        ) {
            let left = endpoint(&source, first);
            let right = endpoint(&source, second);
            let span = ByteSpan::new(left.min(right), left.max(right));
            for (language, dialect) in crate::lexical_pool::language_dialects() {
                let options = ScanOptions { dialect, ..ScanOptions::default() };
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
                let (full, checkpoints) = scan_with_checkpoints(
                    document.source(),
                    language,
                    options.clone(),
                    0,
                );
                prop_assert_eq!(
                    &document.report().comments, &full.comments,
                    "{}/{} comments diverge after editing {:?}", language, dialect, span,
                );
                prop_assert_eq!(
                    &document.report().diagnostics, &full.diagnostics,
                    "{}/{} diagnostics diverge after editing {:?}", language, dialect, span,
                );
                prop_assert_eq!(
                    document.report().valid, full.valid,
                    "{}/{} validity diverges after editing {:?}", language, dialect, span,
                );
                prop_assert_eq!(
                    document.report(), &full,
                    "{}/{} report diverges after editing {:?}", language, dialect, span,
                );
                prop_assert_eq!(
                    document.safe_checkpoints(), &checkpoints[..],
                    "{}/{} checkpoints diverge after editing {:?}", language, dialect, span,
                );
            }
        }
    }

    #[test]
    fn sass_silent_comments_depend_on_the_following_indentation() {
        let options = ScanOptions {
            dialect: crate::Dialect::Sass,
            ..ScanOptions::default()
        };
        for (source, at, insertion) in [
            (&b"//note   \nlet x = 1;\n"[..], 10, &b"\n-- "[..]),
            (b"// note\n.a\n", 8, b"  "),
            (b"// note\n", 8, b"  color: red"),
            (b"  // note\r\n  .a\r\n", 13, b"\t"),
            (b"// note\n  color: red\n", 21, b"  width: 1px"),
            (b"// note\n\n", 9, b"  .a"),
        ] {
            let mut document =
                IncrementalDocument::new(source.to_vec(), Language::Css, options.clone(), 1);
            document
                .apply_changes(
                    &[DocumentChange {
                        span: ByteSpan::new(at, at),
                        replacement: insertion.to_vec(),
                    }],
                    2,
                )
                .unwrap();
            let fresh = IncrementalDocument::new(
                document.source().to_vec(),
                Language::Css,
                options.clone(),
                2,
            );
            assert_eq!(document.safe_checkpoints(), fresh.safe_checkpoints());
            assert_eq!(document.report(), fresh.report());
        }
    }

    #[test]
    fn a_rescan_never_demotes_a_second_line_python_encoding_declaration() {
        let source = b"value = 1\n# coding: latin-1\ntail = 2\n".to_vec();
        let mut document =
            IncrementalDocument::new(source, Language::Python, ScanOptions::default(), 1);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(26, 27),
                    replacement: b"2".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            document.source(),
            Language::Python,
            ScanOptions::default(),
            0,
        );
        assert_eq!(document.report().comments, expected.comments);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn a_rescan_never_demotes_a_second_line_ruby_encoding_declaration() {
        let source = b"value = 1\n# coding: latin-1\ntail = 2\n".to_vec();
        let mut document =
            IncrementalDocument::new(source, Language::Ruby, ScanOptions::default(), 1);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(26, 27),
                    replacement: b"2".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(document.source(), Language::Ruby, ScanOptions::default(), 0);
        assert_eq!(
            document.report().comments[0].kind,
            crate::CommentKind::Encoding,
            "{:?}",
            document.report().comments,
        );
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn an_edit_that_closes_a_tag_withdraws_the_checkpoints_inside_it() {
        check_closed_tag(b"<E { >\n", b"}>");
        check_closed_tag(b"<div a=\"<b>\"\nline2\n", b">");
    }

    fn check_closed_tag(source: &[u8], suffix: &[u8]) {
        let end = source.len();
        let mut document =
            IncrementalDocument::new(source.to_vec(), Language::Vue, ScanOptions::default(), 1);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(end, end),
                    replacement: suffix.to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(document.source(), Language::Vue, ScanOptions::default(), 0);
        assert_eq!(document.report().comments, expected.comments);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn perl_restarts_in_statement_blocks_but_not_in_nested_hash_subscripts() {
        let prefix = b"package Example {\nsub read_key {\nmy %h;\n";
        let hash = b"my $v = $h{do {\n  'key'\n}\n} // 7; # keep\n";
        let suffix = b"return $v; # old\n}\n}\n";
        let mut doc = IncrementalDocument::new(
            [prefix.as_slice(), hash, suffix].concat(),
            Language::Perl,
            ScanOptions::default(),
            1,
        );
        let after = prefix.len() + hash.len();
        assert!(doc.safe_checkpoints().contains(&prefix.len()));
        assert!(
            !doc.safe_checkpoints()
                .iter()
                .any(|&pos| prefix.len() < pos && pos < after)
        );
        let at = memchr::memmem::find(doc.source(), b"old").unwrap();
        doc.apply_changes(
            &[DocumentChange {
                span: ByteSpan::new(at, at + 3),
                replacement: b"updated".to_vec(),
            }],
            2,
        )
        .unwrap();
        assert_eq!(doc.last_rescan_span().start, after);
        assert_eq!(
            doc.last_rescan_span().end,
            after + b"return $v; # updated\n".len()
        );
        let (expected, checkpoints) =
            scan_with_checkpoints(doc.source(), Language::Perl, ScanOptions::default(), 0);
        assert!(expected.valid);
        assert_eq!(doc.report(), &expected);
        assert_eq!(doc.safe_checkpoints(), checkpoints);
    }

    #[test]
    fn a_perl_hash_key_keeps_its_opening_brace_across_edits() {
        let mut doc = IncrementalDocument::new(
            b"my %h;\nmy $v = $h{\n  'key'\n} // 7; # drop\n".to_vec(),
            Language::Perl,
            ScanOptions::default(),
            1,
        );
        let key = memchr::memmem::find(doc.source(), b"key").unwrap();
        assert!(
            !doc.safe_checkpoints()
                .iter()
                .any(|&at| at > b"my %h;\n".len() && at <= key)
        );
        doc.apply_changes(
            &[DocumentChange {
                span: ByteSpan::new(key, key + b"key".len()),
                replacement: b"other".to_vec(),
            }],
            2,
        )
        .unwrap();
        let (expected, checkpoints) =
            scan_with_checkpoints(doc.source(), Language::Perl, ScanOptions::default(), 0);
        assert!(expected.valid);
        assert_eq!(doc.report(), &expected);
        assert_eq!(doc.safe_checkpoints(), checkpoints);
    }

    #[test]
    fn a_ruby_line_start_inside_an_opaque_construct_is_no_restart_point() {
        let heredoc = IncrementalDocument::new(
            b"a = <<~EOS\n  # opaque\n  EOS\nb = 2\n".to_vec(),
            Language::Ruby,
            ScanOptions::default(),
            1,
        );
        assert_eq!(heredoc.safe_checkpoints(), [0, 28, 34]);

        let document = IncrementalDocument::new(
            b"=begin\n# opaque\n=end\nb = 2\n".to_vec(),
            Language::Ruby,
            ScanOptions::default(),
            1,
        );
        assert_eq!(document.safe_checkpoints(), [0, 21, 27]);

        let data = IncrementalDocument::new(
            b"a = 1\n__END__\nnot source\n".to_vec(),
            Language::Ruby,
            ScanOptions::default(),
            1,
        );
        assert_eq!(data.safe_checkpoints(), [0, 6]);
    }

    #[test]
    fn an_edit_that_creates_an_encoding_declaration_invalidates_the_reused_checkpoint() {
        let source = b"value = 1\n# note\ntail\n".to_vec();
        let mut document =
            IncrementalDocument::new(source, Language::Python, ScanOptions::default(), 1);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(10, 16),
                    replacement: b"# coding: latin-1".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            document.source(),
            Language::Python,
            ScanOptions::default(),
            0,
        );
        assert_eq!(
            document.report().comments[0].kind,
            crate::CommentKind::Encoding
        );
        assert!(!document.report().comments[0].action().removes());
        assert_eq!(document.report().comments, expected.comments);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn go_rechecks_attachment_on_both_sides_of_the_comment() {
        use crate::CommentKind::{DocLine, Line};

        let prefix = b"package p\n\n";
        let note = b"// F returns.\n";
        let start = prefix.len();
        let end = start + note.len();
        let options = ScanOptions::default();
        let mut document = IncrementalDocument::new(
            [prefix.as_slice(), note, b"func F() {}\n"].concat(),
            Language::Go,
            options.clone(),
            1,
        );
        assert_eq!(document.report().comments[0].kind, DocLine);
        for (version, span, replacement, kind) in [
            (2, ByteSpan::new(end, end), b"\n".as_slice(), Line),
            (3, ByteSpan::new(end, end + 1), b"", DocLine),
            (4, ByteSpan::new(start, start), b"\xef\xbb\xbf", Line),
            (5, ByteSpan::new(start, start + 3), b"", DocLine),
        ] {
            document
                .apply_changes(
                    &[DocumentChange {
                        span,
                        replacement: replacement.to_vec(),
                    }],
                    version,
                )
                .unwrap();
            let (full, checkpoints) =
                scan_with_checkpoints(document.source(), Language::Go, options.clone(), 0);
            assert_eq!(full.comments[0].kind, kind);
            assert_eq!(document.report(), &full, "version {version}");
            assert_eq!(document.safe_checkpoints(), checkpoints);
        }
    }

    #[test]
    fn edits_to_a_preamble_line_never_reuse_a_checkpoint_the_edit_invalidates() {
        for language in Language::ALL {
            for replacement in [
                &b"# coding: latin-1"[..],
                b"# -*- coding: utf-8 -*-",
                b"#!/bin/sh",
                b"//go:build linux",
                b"/*#__PURE__*/",
            ] {
                let mut document = IncrementalDocument::new(
                    b"value = 1\n# note\ntail\n".to_vec(),
                    language,
                    ScanOptions::default(),
                    1,
                );
                document
                    .apply_changes(
                        &[DocumentChange {
                            span: ByteSpan::new(10, 16),
                            replacement: replacement.to_vec(),
                        }],
                        2,
                    )
                    .unwrap();
                let (expected, expected_checkpoints) =
                    scan_with_checkpoints(document.source(), language, ScanOptions::default(), 0);
                let token = String::from_utf8_lossy(replacement).into_owned();
                assert_eq!(
                    document.report(),
                    &expected,
                    "{language} report diverges after inserting {token}",
                );
                assert_eq!(
                    document.safe_checkpoints(),
                    expected_checkpoints,
                    "{language} checkpoints diverge after inserting {token}",
                );
            }
        }
    }

    #[test]
    fn an_edit_that_pushes_a_shebang_off_offset_zero_stops_reusing_its_kind() {
        let mut document = IncrementalDocument::new(
            b"#!/bin/sh\nvalue\n".to_vec(),
            Language::Shell,
            ScanOptions::default(),
            1,
        );
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(0, 0),
                    replacement: b"\n".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            document.source(),
            Language::Shell,
            ScanOptions::default(),
            0,
        );
        assert_eq!(document.report().comments, expected.comments);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn an_edit_that_pulls_a_hashbang_line_to_offset_zero_stops_reusing_its_kind() {
        let mut document = IncrementalDocument::new(
            b"x\n#!/bin/sh\ntail\n".to_vec(),
            Language::Shell,
            ScanOptions::default(),
            1,
        );
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(0, 2),
                    replacement: Vec::new(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            document.source(),
            Language::Shell,
            ScanOptions::default(),
            0,
        );
        assert_eq!(document.report().comments, expected.comments);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn an_edit_that_introduces_a_c_line_splice_invalidates_every_checkpoint() {
        let mut document = IncrementalDocument::new(
            b"int a;\nx\n/ hidden\nint c;\n".to_vec(),
            Language::C,
            ScanOptions::default(),
            1,
        );
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(7, 8),
                    replacement: b"/\\".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(document.source(), Language::C, ScanOptions::default(), 0);
        assert_eq!(document.report().comments, expected.comments);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn a_yaml_block_scalar_ends_the_checkpoints_of_the_document_it_opens() {
        let plain = IncrementalDocument::new(
            b"a: 1\nb: 2 # note\n".to_vec(),
            Language::Yaml,
            ScanOptions::default(),
            1,
        );
        assert_eq!(plain.safe_checkpoints(), [0, 5, 17]);

        let mut document = IncrementalDocument::new(
            b"key: |\n  body # content\n".to_vec(),
            Language::Yaml,
            ScanOptions::default(),
            1,
        );
        assert_eq!(document.safe_checkpoints(), [0]);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(24, 24),
                    replacement: b"  more # content\n".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(document.source(), Language::Yaml, ScanOptions::default(), 0);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
        assert!(
            document.report().comments.is_empty(),
            "the body swallowed both lines: {:?}",
            document.report().comments
        );
    }

    #[test]
    fn a_yaml_structural_trail_keep_survives_an_incremental_rescan() {
        let source = b"a: 1
k: |
  x
# ends the block
  # yamllint disable
z: 1
";
        let mut document =
            IncrementalDocument::new(source.to_vec(), Language::Yaml, ScanOptions::default(), 1);
        assert_eq!(
            document.report().comments[0].disposition(),
            &Disposition::Keep {
                reason: "structural in a YAML block scalar trail".to_owned()
            },
        );
        let deepen = source
            .windows(4)
            .position(|window| window == b"\n  x")
            .expect("the body line");
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(deepen + 1, deepen + 1),
                    replacement: b"  ".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(document.source(), Language::Yaml, ScanOptions::default(), 0);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
        assert!(
            document.report().comments[0].action().removes(),
            "the directive is outside the deeper body: {:?}",
            document.report().comments,
        );
    }

    #[test]
    fn a_php_line_start_is_a_restart_point_only_in_inline_html() {
        let html = IncrementalDocument::new(
            b"<p>a</p>\n<p>b</p>\n".to_vec(),
            Language::Php,
            ScanOptions::default(),
            1,
        );
        assert_eq!(html.safe_checkpoints(), [0, 9, 18]);

        let code = IncrementalDocument::new(
            b"<?php\n$a = 1;\n$b = 2;\n".to_vec(),
            Language::Php,
            ScanOptions::default(),
            1,
        );
        assert_eq!(code.safe_checkpoints(), [0]);

        let mut template = IncrementalDocument::new(
            b"<?php $a = 1; ?>\n<p>x</p>\n".to_vec(),
            Language::Php,
            ScanOptions::default(),
            1,
        );
        assert_eq!(template.safe_checkpoints(), [0, 17, 26]);
        template
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(26, 26),
                    replacement: b"<?php # note\n".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(template.source(), Language::Php, ScanOptions::default(), 0);
        assert_eq!(template.report(), &expected);
        assert_eq!(template.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn an_edit_that_completes_a_crlf_pair_invalidates_the_checkpoint_it_splits() {
        let mut document = IncrementalDocument::new(
            b"let x = 1;\r\rlet y = 2;\r".to_vec(),
            Language::Rust,
            ScanOptions::default(),
            1,
        );
        assert_eq!(document.safe_checkpoints()[..3], [0, 11, 12]);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(11, 11),
                    replacement: b"\n".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(document.source(), Language::Rust, ScanOptions::default(), 0);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn moving_the_third_line_into_the_preamble_delays_convergence() {
        let input = b"first\nsecond\nthird\nfourth\nfifth\n";
        let mut document =
            IncrementalDocument::new(input.to_vec(), Language::Rust, ScanOptions::default(), 1);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(0, b"first\n".len()),
                    replacement: Vec::new(),
                }],
                2,
            )
            .unwrap();
        let after_preamble = b"second\nthird\n".len();
        assert_eq!(
            document.last_rescan_span(),
            ByteSpan::new(0, after_preamble)
        );
        assert_eq!(document.safe_checkpoints(), document.checkpoints());
    }

    #[test]
    fn rust_summary_warnings_keep_lexical_checkpoints() {
        let options = ScanOptions {
            policy: crate::Policy::Conservative,
            style: crate::StyleRules {
                wrap: crate::Wrap::Sentence,
                ..Default::default()
            },
            ..ScanOptions::default()
        };
        let prefix = format!(
            "/// Short summary. {}\npub fn example() {{}}\n\n",
            "x".repeat(186)
        );
        let local = "fn current() {}\n";
        let source = format!("{prefix}{local}fn later() {{}}\n");
        let mut document =
            IncrementalDocument::new(source.into_bytes(), Language::Rust, options.clone(), 1);
        assert_eq!(document.report().diagnostics.len(), 1);
        assert!(document.report().diagnostics[0].is_rust_summary());
        let change = DocumentChange {
            span: ByteSpan::new(prefix.len() + 3, prefix.len() + 4),
            replacement: b"C".to_vec(),
        };
        document.apply_changes(&[change], 2).unwrap();
        assert_eq!(
            document.report(),
            &crate::scan(document.source(), Language::Rust, options)
        );
        assert_eq!(
            document.last_rescan_span(),
            ByteSpan::new(prefix.len(), prefix.len() + local.len())
        );
    }

    #[test]
    fn a_repaired_diagnostic_does_not_survive_an_edit_or_a_retry() {
        let broken = b"line\nline\n/* unclosed\n";
        let mut document =
            IncrementalDocument::new(broken.to_vec(), Language::Rust, ScanOptions::default(), 4);
        assert!(!document.report().valid);
        let change = DocumentChange {
            span: ByteSpan::new(broken.len(), broken.len()),
            replacement: b"*/\n".to_vec(),
        };
        let previous = document.report().clone();
        let points = document.safe_checkpoints().to_vec();
        for revision in [3, 4] {
            assert_eq!(
                document.apply_changes(std::slice::from_ref(&change), revision),
                Err(IncrementalError::StaleVersion {
                    current: 4,
                    received: revision
                })
            );
            assert_eq!(document.report(), &previous);
            assert_eq!(document.safe_checkpoints(), points);
            assert_eq!(document.source(), broken);
        }
        document.apply_changes(&[change], 5).unwrap();
        assert!(document.report().diagnostics.is_empty());
        assert_eq!(
            document.last_rescan_span(),
            ByteSpan::new(0, document.source().len())
        );
        assert_eq!(
            document.report(),
            &crate::scan(document.source(), Language::Rust, ScanOptions::default())
        );
    }

    #[test]
    fn incremental_edits_recompute_prose_runs_across_comment_boundaries() {
        let options = ScanOptions {
            policy: crate::Policy::None,
            style: crate::StyleRules {
                wrap: crate::Wrap::Sentence,
                ..Default::default()
            },
            ..ScanOptions::default()
        };
        let start = b"fn x() {}\nfn y() {}\n/// A sentence";
        let mut document = IncrementalDocument::new(
            [start.as_slice(), b".\n/// across two lines.\nfn f() {}\n"].concat(),
            Language::Rust,
            options.clone(),
            1,
        );
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(start.len(), start.len() + 1),
                    replacement: b" split".to_vec(),
                }],
                2,
            )
            .unwrap();
        let full = crate::scan(document.source(), Language::Rust, options.clone());
        assert_eq!(full.runs.len(), 1);
        assert_eq!(document.report(), &full);
        assert_eq!(
            document.transform(Layout::Lines),
            crate::transform(
                document.source(),
                Language::Rust,
                TransformOptions {
                    scan: options,
                    layout: Layout::Lines
                }
            )
        );
    }

    #[test]
    fn edits_below_a_dune_script_header_keep_ocaml_syntax() {
        let prefix = b"(* -*- tuareg -*- *)\nlet x = 0\nlet y = ";
        let mut document = IncrementalDocument::new(
            [prefix.as_slice(), b"1; 2 (* trim *)\n"].concat(),
            Language::Dune,
            ScanOptions::default(),
            1,
        );
        assert_eq!(document.report().comments.len(), 2);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(prefix.len(), prefix.len() + 1),
                    replacement: b"3".to_vec(),
                }],
                2,
            )
            .unwrap();
        assert_eq!(
            document.report(),
            &crate::scan(document.source(), Language::Dune, ScanOptions::default())
        );
    }

    #[test]
    fn incremental_matches_full_scan() {
        let mut document = IncrementalDocument::new(
            b"let x = 1; // old\n".to_vec(),
            Language::Rust,
            ScanOptions::default(),
            1,
        );
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(14, 17),
                    replacement: b"new".to_vec(),
                }],
                2,
            )
            .unwrap();
        assert_eq!(
            document.report(),
            &crate::scan(document.source(), Language::Rust, ScanOptions::default())
        );
        assert_eq!(
            document.transform(Layout::Lines),
            crate::transform(
                document.source(),
                Language::Rust,
                TransformOptions::default()
            )
        );
    }

    #[test]
    fn rescans_from_a_lexically_safe_line_checkpoint() {
        let source =
            b"let text = r#\"first\nsecond\"#;\nlet value = 1; // old\nlet tail = 2; // tail\n"
                .to_vec();
        let mut document =
            IncrementalDocument::new(source, Language::Rust, ScanOptions::default(), 1);
        let comment = document.report().comments[0].span;
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(comment.start + 3, comment.end),
                    replacement: b"newer".to_vec(),
                }],
                2,
            )
            .unwrap();
        assert!(document.last_rescan_span().start > 0);
        assert!(document.last_rescan_span().start > b"let text = r#\"first\n".len());
        assert!(document.last_rescan_span().end < document.source().len());
        assert_eq!(
            document.report(),
            &crate::scan(document.source(), Language::Rust, ScanOptions::default())
        );
    }

    #[test]
    fn suffix_scan_does_not_reclassify_a_late_python_encoding_comment() {
        let source = b"value = 1\nother = 2\n# coding: latin-1\n".to_vec();
        let mut document =
            IncrementalDocument::new(source, Language::Python, ScanOptions::default(), 1);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(18, 19),
                    replacement: b"3".to_vec(),
                }],
                2,
            )
            .unwrap();
        assert!(document.last_rescan_span().start > 0);
        assert_eq!(document.report().comments[0].kind, crate::CommentKind::Line);
        assert_eq!(
            document.report(),
            &crate::scan(document.source(), Language::Python, ScanOptions::default())
        );
    }

    #[test]
    fn lexical_divergence_falls_back_to_the_document_end() {
        let source = b"let first = 1;\nlet second = 2;\nlet tail = 3;\n".to_vec();
        let mut document =
            IncrementalDocument::new(source, Language::Rust, ScanOptions::default(), 1);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(28, 29),
                    replacement: b"r#\"open".to_vec(),
                }],
                2,
            )
            .unwrap();
        assert_eq!(document.last_rescan_span().end, document.source().len());
        assert_eq!(
            document.report(),
            &crate::scan(document.source(), Language::Rust, ScanOptions::default())
        );
    }

    #[test]
    fn a_truncated_rescan_window_still_reports_an_unterminated_char_literal() {
        let source = vec![
            0, 0, 35, 0, 39, 128, 34, 39, 10, 39, 0, 35, 35, 0, 0, 35, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        let mut document =
            IncrementalDocument::new(source, Language::Rust, ScanOptions::default(), 1);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(5, 8),
                    replacement: vec![128],
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(document.source(), Language::Rust, ScanOptions::default(), 0);
        assert_eq!(document.report().comments, expected.comments);
        assert_eq!(document.report().diagnostics, expected.diagnostics);
        assert_eq!(document.report().valid, expected.valid);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn a_rust_character_literal_never_decides_across_a_line_terminator() {
        let mut document = IncrementalDocument::new(
            b"let a = '\nx;\n".to_vec(),
            Language::Rust,
            ScanOptions::default(),
            1,
        );
        assert_eq!(document.safe_checkpoints(), [0, 10, 13]);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(10, 11),
                    replacement: b"'".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(document.source(), Language::Rust, ScanOptions::default(), 0);
        assert_eq!(document.report().diagnostics, expected.diagnostics);
        assert_eq!(document.report().valid, expected.valid);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);

        let mut escaped = IncrementalDocument::new(
            b"let a = '\\\nx;\n".to_vec(),
            Language::Rust,
            ScanOptions::default(),
            1,
        );
        assert_eq!(escaped.safe_checkpoints(), [0, 11, 14]);
        escaped
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(11, 12),
                    replacement: b"'".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(escaped.source(), Language::Rust, ScanOptions::default(), 0);
        assert_eq!(escaped.report(), &expected);
        assert_eq!(escaped.safe_checkpoints(), expected_checkpoints);
        assert_eq!(escaped.safe_checkpoints(), [0, 11, 14]);
    }

    #[test]
    fn an_ocaml_character_literal_never_decides_across_a_line_terminator() {
        let mut document = IncrementalDocument::new(
            b"let c = '\nz\n".to_vec(),
            Language::Ocaml,
            ScanOptions::default(),
            1,
        );
        assert_eq!(document.safe_checkpoints(), [0, 10, 12]);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(10, 11),
                    replacement: b"'".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            document.source(),
            Language::Ocaml,
            ScanOptions::default(),
            0,
        );
        assert_eq!(document.report().diagnostics, expected.diagnostics);
        assert_eq!(document.report().valid, expected.valid);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);

        let mut escaped = IncrementalDocument::new(
            b"let c = '\\\nz;\n".to_vec(),
            Language::Ocaml,
            ScanOptions::default(),
            1,
        );
        assert_eq!(escaped.safe_checkpoints(), [0, 11, 14]);
        escaped
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(12, 13),
                    replacement: b"'".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(escaped.source(), Language::Ocaml, ScanOptions::default(), 0);
        assert_eq!(escaped.report(), &expected);
        assert_eq!(escaped.safe_checkpoints(), expected_checkpoints);
        assert_eq!(escaped.safe_checkpoints(), [0, 11, 14]);
    }

    #[test]
    fn a_quoted_shell_heredoc_delimiter_withdraws_the_checkpoints_it_read_past() {
        let closed = b"cat <<\"EO\nF\"\nx\nEO\nF\n# c\n".to_vec();
        let mut document =
            IncrementalDocument::new(closed.clone(), Language::Shell, ScanOptions::default(), 1);
        assert_eq!(document.safe_checkpoints(), [0]);
        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(11, 12),
                    replacement: Vec::new(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            document.source(),
            Language::Shell,
            ScanOptions::default(),
            0,
        );
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);

        let mut reopened = IncrementalDocument::new(
            document.source().to_vec(),
            Language::Shell,
            ScanOptions::default(),
            1,
        );
        reopened
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(11, 11),
                    replacement: b"\"".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            reopened.source(),
            Language::Shell,
            ScanOptions::default(),
            0,
        );
        assert_eq!(reopened.source(), &closed[..]);
        assert_eq!(reopened.report(), &expected);
        assert_eq!(reopened.safe_checkpoints(), expected_checkpoints);
        let mut giving_up = IncrementalDocument::new(
            b"cat <<#\"\nx\n# c\n".to_vec(),
            Language::Shell,
            ScanOptions::default(),
            1,
        );
        assert!(giving_up.report().valid);
        assert_eq!(giving_up.report().comments.len(), 2);
        assert_eq!(giving_up.safe_checkpoints(), [0]);
        giving_up
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(14, 14),
                    replacement: b"\"".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            giving_up.source(),
            Language::Shell,
            ScanOptions::default(),
            0,
        );
        assert!(!expected.valid);
        assert!(expected.comments.is_empty());
        assert_eq!(giving_up.report(), &expected);
        assert_eq!(giving_up.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn an_ocaml_quoted_string_tag_search_is_bounded_by_its_tag_class() {
        let stray = b"let x = {aa\n(* c *)\ny\n".to_vec();
        let mut document =
            IncrementalDocument::new(stray.clone(), Language::Ocaml, ScanOptions::default(), 1);
        assert!(document.report().valid);
        assert_eq!(document.report().comments.len(), 1);
        assert_eq!(document.safe_checkpoints(), [0, 12, 20, 22]);

        document
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(21, 21),
                    replacement: b" (* d *)".to_vec(),
                }],
                2,
            )
            .unwrap();
        assert!(document.last_rescan_span().start >= 12);
        let (expected, expected_checkpoints) = scan_with_checkpoints(
            document.source(),
            Language::Ocaml,
            ScanOptions::default(),
            0,
        );
        assert_eq!(document.report().comments.len(), 2);
        assert_eq!(document.report(), &expected);
        assert_eq!(document.safe_checkpoints(), expected_checkpoints);

        let mut opened =
            IncrementalDocument::new(stray, Language::Ocaml, ScanOptions::default(), 1);
        opened
            .apply_changes(
                &[DocumentChange {
                    span: ByteSpan::new(11, 11),
                    replacement: b"|".to_vec(),
                }],
                2,
            )
            .unwrap();
        let (expected, expected_checkpoints) =
            scan_with_checkpoints(opened.source(), Language::Ocaml, ScanOptions::default(), 0);
        assert!(!expected.valid);
        assert!(expected.comments.is_empty());
        assert_eq!(opened.report(), &expected);
        assert_eq!(opened.safe_checkpoints(), expected_checkpoints);
    }

    #[test]
    fn invalid_change_batches_leave_the_document_untouched() {
        let source = b"abcdef".to_vec();
        let mut document =
            IncrementalDocument::new(source.clone(), Language::Rust, ScanOptions::default(), 1);
        assert_eq!(
            document.apply_changes(
                &[
                    DocumentChange {
                        span: ByteSpan::new(1, 3),
                        replacement: b"x".to_vec(),
                    },
                    DocumentChange {
                        span: ByteSpan::new(2, 4),
                        replacement: b"y".to_vec(),
                    },
                ],
                2,
            ),
            Err(IncrementalError::InvalidSpan)
        );
        assert_eq!(document.source(), source);
        assert_eq!(document.version(), 1);
    }

    #[test]
    fn utf16_positions_handle_astral_characters() {
        let document = IncrementalDocument::new(
            "😀x".as_bytes().to_vec(),
            Language::Rust,
            ScanOptions::default(),
            1,
        );
        assert_eq!(
            document.byte_offset(0, 2, PositionEncoding::Utf16).unwrap(),
            4
        );
        assert!(document.byte_offset(0, 1, PositionEncoding::Utf16).is_err());
    }

    #[test]
    fn positions_exclude_crlf_and_lone_cr_line_endings() {
        let document = IncrementalDocument::new(
            b"ab\r\ncd\ref".to_vec(),
            Language::Rust,
            ScanOptions::default(),
            1,
        );
        assert_eq!(document.byte_offset(0, 2, PositionEncoding::Utf8), Ok(2));
        assert!(document.byte_offset(0, 3, PositionEncoding::Utf8).is_err());
        assert_eq!(document.byte_offset(1, 2, PositionEncoding::Utf16), Ok(6));
        assert_eq!(document.byte_offset(2, 2, PositionEncoding::Utf32), Ok(9));
    }
}
