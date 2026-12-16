use crate::{
    Action, ByteSpan, Comment, CommentKind, Edit, ExternalSpanError, Language, Layout,
    PreparedScanner, ScanReport, SourceMap, TransformOptions, TransformPlan, TransformResult,
    apply_edits,
    scanner::{
        disposition, keep_yaml_structural_trails, lines_a_removal_must_swallow, scan,
        unicode_line_terminator_width,
    },
};
use std::borrow::Cow;
use unicode_width::UnicodeWidthChar;

/// Scan `source` and produce the bytes a removal would write.
///
/// This is [`scan`] followed by the edits its report calls for.
/// Nothing is written anywhere: the caller gets the new bytes, the edits that made them,
/// the report they were decided from, and a [`SourceMap`](crate::SourceMap) between the two.
///
/// A source the scanner reported invalid — an unterminated comment or string —
/// is returned byte for byte with no edits at all, unless [`ScanOptions::force_invalid`](crate::ScanOptions::force_invalid) is set.
///
/// # Examples
///
/// ```
/// use ocomment_core::{Language, TransformOptions, transform};
///
/// let result = transform(
///     b"let x = 1; // note\n",
///     Language::Rust,
///     TransformOptions::default(),
/// );
/// assert_eq!(result.output, b"let x = 1; \n");
/// assert_eq!(result.report.comments.len(), 1);
/// assert_eq!(result.edits.len(), 1);
///
/// let broken = transform(b"x /* no end", Language::C, TransformOptions::default());
/// assert!(!broken.report.valid);
/// assert_eq!(broken.output, b"x /* no end");
/// ```
pub fn transform(source: &[u8], language: Language, options: TransformOptions) -> TransformResult {
    transform_plan(source, language, options).finish(source)
}

/// Scan `source` and compute its edits without building output bytes or a source map.
///
/// This is the lazy counterpart of [`transform`].
/// It is useful for checkers and report writers that only need the report or edit list.
pub fn transform_plan(
    source: &[u8],
    language: Language,
    options: TransformOptions,
) -> TransformPlan {
    let force_invalid = options.scan.force_invalid;
    let report = scan(source, language, options.scan);
    plan_report(source, report, options.layout, force_invalid)
}

impl PreparedScanner {
    /// Scan and plan edits with this scanner's already-compiled policy.
    pub fn transform_plan(
        &self,
        source: &[u8],
        language: Language,
        layout: Layout,
    ) -> TransformPlan {
        let report = self.scan(source, language);
        plan_report(source, report, layout, self.options().force_invalid)
    }

    /// Produce a complete transformation with this scanner's compiled policy.
    pub fn transform(&self, source: &[u8], language: Language, layout: Layout) -> TransformResult {
        self.transform_plan(source, language, layout).finish(source)
    }

    /// Validate externally supplied spans and plan their edits with this scanner's already-compiled policy.
    pub fn transform_spans_plan(
        &self,
        source: &[u8],
        language: Language,
        spans: &[(ByteSpan, CommentKind)],
        layout: Layout,
    ) -> Result<TransformPlan, ExternalSpanError> {
        let report = self.scan_spans(source, language, spans)?;
        Ok(plan_report(
            source,
            report,
            layout,
            self.options().force_invalid,
        ))
    }

    /// Validate and classify externally supplied spans without planning edits.
    pub fn scan_spans(
        &self,
        source: &[u8],
        language: Language,
        spans: &[(ByteSpan, CommentKind)],
    ) -> Result<ScanReport, ExternalSpanError> {
        external_report(source, language, spans, self, None)
    }

    /// Check plugin spans against the detected language and set the report language to [`Language::Unknown`].
    /// Spans that match native comments retain their layout rules.
    /// Protected syntax also covers partial overlaps.
    /// Only matching spans can cross a gap in literate code.
    pub fn scan_plugin_spans(
        &self,
        source: &[u8],
        language: Language,
        spans: &[(ByteSpan, CommentKind)],
    ) -> Result<ScanReport, ExternalSpanError> {
        let native = (language != Language::Unknown && !spans.is_empty())
            .then(|| self.scan(source, language));
        let mut report = external_report(source, language, spans, self, native.as_ref())?;
        report
            .comments
            .retain(|comment| comment.literate_gaps.is_none() || comment.embedded_layout.is_some());
        report.language = Language::Unknown;
        Ok(report)
    }
}

/// Transform a scanner's already-classified comment spans using the same policy, layout, edit validation, and source-map engine as built-in scans.
///
/// This is the safe hand-off point for declarative or WASM scanners.
/// Spans must be non-empty, sorted, non-overlapping, and contained in `source`.
/// The OCaml script marker at the start of a Dune file becomes [`CommentKind::LoadBearing`].
/// Haskell comments that affect line splicing or contain GHC line markers become [`CommentKind::LoadBearing`].
///
/// The report that comes back carries no diagnostics and is always valid: the external scanner, not this crate, judged whether the source lexed.
///
/// # Errors
///
/// Returns [`ExternalSpanError`] naming the first span that reaches past the end of `source`, covers no bytes, or starts before its predecessor ends,
/// or reporting a `keep_regex`/`remove_regex` entry that would not compile.
/// Nothing is transformed when validation fails.
///
/// # Examples
///
/// ```
/// use ocomment_core::{
///     ByteSpan, CommentKind, ExternalSpanError, Language, TransformOptions, transform_spans,
/// };
///
/// let source = b"a/* ordinary */b/* directive */";
/// let result = transform_spans(
///     source,
///     Language::Unknown,
///     &[
///         (ByteSpan::new(1, 15), CommentKind::Block),
///         (ByteSpan::new(16, source.len()), CommentKind::Directive),
///     ],
///     TransformOptions::default(),
/// )
/// .unwrap();
/// assert_eq!(result.output, b"a b/* directive */");
///
/// let bad = transform_spans(
///     source,
///     Language::Unknown,
///     &[(ByteSpan::new(2, source.len() + 1), CommentKind::Block)],
///     TransformOptions::default(),
/// );
/// assert!(matches!(bad, Err(ExternalSpanError::OutOfBounds { .. })));
/// ```
pub fn transform_spans(
    source: &[u8],
    language: Language,
    spans: &[(ByteSpan, CommentKind)],
    options: TransformOptions,
) -> Result<TransformResult, ExternalSpanError> {
    let prepared = PreparedScanner::new(options.scan)
        .map_err(|error| ExternalSpanError::InvalidPattern(error.to_string()))?;
    Ok(prepared
        .transform_spans_plan(source, language, spans, options.layout)?
        .finish(source))
}

fn external_report(
    source: &[u8],
    language: Language,
    spans: &[(ByteSpan, CommentKind)],
    prepared: &PreparedScanner,
    native: Option<&ScanReport>,
) -> Result<ScanReport, ExternalSpanError> {
    let mut candidates = native.map_or(&[][..], |report| report.comments.as_slice());
    let mut cursor = 0;
    let mut comments = Vec::with_capacity(spans.len());
    for (index, (span, kind)) in spans.iter().copied().enumerate() {
        if span.start > span.end || span.end > source.len() {
            return Err(ExternalSpanError::OutOfBounds {
                index,
                source_len: source.len(),
            });
        }
        if span.is_empty() {
            return Err(ExternalSpanError::Empty { index });
        }
        if index > 0 && span.start < cursor {
            return Err(ExternalSpanError::OrderOrOverlap { index });
        }
        cursor = span.end;
        let raw = &source[span.start..span.end];
        let mut kind = if crate::scanner::dune_script_marker(language, span.start, raw)
            || (language == Language::Haskell
                && (crate::scanner::haskell::guards_line_splice(source, span.start, span.end)
                    || (raw.starts_with(b"{-")
                        && crate::scanner::haskell::line_marker(raw).is_some())))
        {
            CommentKind::LoadBearing
        } else {
            kind
        };
        while candidates
            .first()
            .is_some_and(|item| item.span.end <= span.start)
        {
            candidates = &candidates[1..];
        }
        let mut layout = None;
        for item in candidates
            .iter()
            .take_while(|item| item.span.start < span.end)
        {
            if item.span == span {
                layout = item
                    .embedded_layout
                    .or_else(|| language.preserves_layout().then_some(language));
            }
            if item.kind.protection() != crate::Protection::None
                && kind.protection() == crate::Protection::None
            {
                kind = item.kind;
            }
        }
        let mut comment = Comment::new(
            span,
            kind,
            disposition(kind, prepared.options(), raw, &prepared.patterns),
        );
        comment.embedded_layout = layout;
        comments.push(comment);
    }
    if crate::scanner::literate::applies(language, prepared.options().dialect) {
        crate::scanner::literate::project_literate_spans(
            source,
            &mut comments,
            prepared.options().dialect,
        );
    }
    keep_yaml_structural_trails(source, language, &mut comments);
    Ok(ScanReport {
        language,
        comments,
        runs: Vec::new(),
        diagnostics: Vec::new(),
        valid: true,
    })
}

pub(crate) fn transform_report(
    source: &[u8],
    report: crate::ScanReport,
    options: TransformOptions,
) -> TransformResult {
    plan_report(source, report, options.layout, options.scan.force_invalid).finish(source)
}

/// Plan the edits a report calls for, without scanning again.
///
/// [`transform_plan`] is this with the scan in front of it.
/// They are separate because a report is not always the one a scan produced untouched: a caller may hold a rule the scanner cannot decide — one that needs a clock, a repository, anything outside the bytes — and a plan built from a fresh scan would quietly ignore it.
pub fn plan_report(
    source: &[u8],
    report: crate::ScanReport,
    layout: Layout,
    force_invalid: bool,
) -> TransformPlan {
    plan_edits(source, report, force_invalid, Edits::All(layout))
}

/// Plan the edits the style rules called for, and none of the removals.
///
/// The other axis' verdicts are still in the returned report, so a caller that wants to show them has them; what is missing is any edit that would act on one.
/// Applying this plan cannot take a comment away.
///
/// This is the half of the work a machine can finish on its own.
/// A reflow is decided from the bytes and verified against the checker that asked for it, while a removal is a judgement about whether a sentence is worth keeping — which is why the two travel together in a report and separately in a plan.
pub fn plan_rewrites(
    source: &[u8],
    report: crate::ScanReport,
    force_invalid: bool,
) -> TransformPlan {
    plan_edits(source, report, force_invalid, Edits::Rewrites)
}

#[derive(Clone, Copy)]
enum Edits {
    All(Layout),
    Rewrites,
}

fn plan_edits(
    source: &[u8],
    report: crate::ScanReport,
    force_invalid: bool,
    plan: Edits,
) -> TransformPlan {
    let edits = if report.valid || force_invalid {
        let considered: Cow<'_, [Comment]> = if report.established_everything() {
            Cow::Borrowed(report.comments.as_slice())
        } else {
            Cow::Owned(
                report
                    .comments
                    .iter()
                    .filter(|comment| report.established(comment.span))
                    .cloned()
                    .collect(),
            )
        };
        let mut edits = match plan {
            Edits::All(layout) if report.language.preserves_layout() => {
                layout_edits(source, report.language, &considered, layout)
            }
            Edits::All(layout)
                if matches!(report.language, Language::Markdown | Language::Unknown)
                    && considered.iter().any(|c| c.embedded_layout.is_some()) =>
            {
                let (code, other): (Vec<_>, Vec<_>) = considered
                    .iter()
                    .cloned()
                    .partition(|c| c.embedded_layout.is_some());
                let mut edits = layout_edits(source, report.language, &code, layout);
                edits.extend(ordinary_edits(source, report.language, &other, layout));
                edits
            }
            Edits::All(layout) => ordinary_edits(source, report.language, &considered, layout),
            Edits::Rewrites => considered.iter().filter_map(rewrite_edit).collect(),
        };
        edits.extend(
            report
                .runs
                .iter()
                .filter(|run| report.established(run.span))
                .map(|run| Edit {
                    span: run.span,
                    replacement: run.replacement.clone(),
                }),
        );
        edits.sort_by_key(|edit| edit.span.start);
        edits
    } else {
        Vec::new()
    };
    TransformPlan { edits, report }
}

impl TransformPlan {
    /// Apply this plan and build its source map.
    ///
    /// # Panics
    ///
    /// Panics when `source` is not the source the plan was made for and an edit consequently lies outside it, just like [`apply_edits`].
    pub fn finish(self, source: &[u8]) -> TransformResult {
        let output = apply_edits(source, &self.edits);
        let source_map = SourceMap::from_edits(source.len(), &self.edits);
        TransformResult {
            output,
            edits: self.edits,
            report: self.report,
            source_map,
        }
    }

    /// Build only the transformed bytes, leaving the plan available.
    pub fn output(&self, source: &[u8]) -> Vec<u8> {
        apply_edits(source, &self.edits)
    }

    /// Build only the source map, leaving the plan available.
    pub fn source_map(&self, source_len: usize) -> SourceMap {
        SourceMap::from_edits(source_len, &self.edits)
    }
}

fn rewrite_edit(comment: &Comment) -> Option<Edit> {
    Some(Edit {
        span: comment.span,
        replacement: comment.disposition().replacement()?.to_vec(),
    })
}

fn ordinary_edits(
    source: &[u8],
    language: Language,
    comments: &[Comment],
    layout: Layout,
) -> Vec<Edit> {
    let swallow = lines_a_removal_must_swallow(source, language, comments);
    match layout {
        Layout::Lines => line_edits(source, comments, &swallow),
        Layout::Columns => column_edits(source, comments, &swallow),
        Layout::Compact => compact_edits(source, comments, &swallow),
    }
}

fn layout_edits(
    source: &[u8],
    language: Language,
    comments: &[Comment],
    layout: Layout,
) -> Vec<Edit> {
    let mut edits = Vec::new();
    for comment in comments {
        match comment.action() {
            Action::Keep => continue,
            Action::Rewrite => {
                edits.extend(rewrite_edit(comment));
                continue;
            }
            Action::Remove => {}
        }
        let span = comment.span;
        let raw = &source[span.start..span.end];
        let selected = comment.embedded_layout.unwrap_or(language);
        if matches!(
            selected,
            Language::Xml | Language::Jinja | Language::Gotemplate
        ) {
            edits.push(Edit {
                span,
                replacement: Vec::new(),
            });
            continue;
        }
        if selected == Language::Bazelrc && layout != Layout::Columns {
            let replacement = if source[..span.start].ends_with(b"\\") {
                vec![b' ']
            } else {
                Vec::new()
            };
            edits.push(Edit { span, replacement });
            continue;
        }
        if selected == Language::Makefile {
            edits.push(Edit {
                span,
                replacement: raw
                    .iter()
                    .copied()
                    .filter(|b| matches!(b, b'\r' | b'\n'))
                    .collect(),
            });
            continue;
        }
        let lf_only = selected == Language::Lean
            || (selected == Language::Idris && (raw.starts_with(b"--") || raw.starts_with(b"|||")));
        let pad = layout == Layout::Columns
            || [b"{-", b"/-", b"(*", b"/*", b"<#"]
                .iter()
                .any(|opener| raw.starts_with(*opener));
        let mut push_segment = |start, end| {
            push_layout_edit(
                source,
                selected,
                ByteSpan::new(start, end),
                pad,
                lf_only,
                &mut edits,
            );
        };
        let mut from = span.start;
        for gap in comment.literate_gaps.as_deref().unwrap_or_default() {
            push_segment(from, span.start + gap.start);
            from = span.start + gap.end;
        }
        push_segment(from, span.end);
    }
    edits
}

fn push_layout_edit(
    source: &[u8],
    language: Language,
    span: ByteSpan,
    pad: bool,
    lf_only: bool,
    edits: &mut Vec<Edit>,
) {
    let ByteSpan { start, end } = span;
    if start >= end {
        return;
    }
    let mut replacement = Vec::new();
    if pad {
        let mut pos = start;
        while pos < end {
            if language == Language::Agda
                && let Some(width) = crate::scanner::non_ascii_line_break_width(&source[..end], pos)
            {
                replacement.extend_from_slice(&source[pos..pos + width]);
                pos += width;
                continue;
            }
            replacement.push(match source[pos] {
                b'\t' if matches!(language, Language::Lean | Language::Agda) => b' ',
                12 if lf_only => b' ',
                b'\r' if lf_only && source.get(pos + 1) != Some(&b'\n') => b' ',
                byte @ (b'\r' | b'\n' | b'\t' | 12) => byte,
                _ => b' ',
            });
            pos += utf8_character(source, pos, end).map_or(1, |(_, width)| width);
        }
    } else if !lf_only {
        replacement.extend(
            source[start..end]
                .iter()
                .copied()
                .filter(|b| matches!(b, b'\r' | b'\n' | 12)),
        );
    }
    edits.push(Edit { span, replacement });
}

fn line_edits(source: &[u8], comments: &[Comment], swallow: &[Option<ByteSpan>]) -> Vec<Edit> {
    let mut edits = Vec::new();
    let mut floor = 0usize;
    for (index, comment) in comments.iter().enumerate() {
        match comment.disposition().action() {
            Action::Keep => continue,
            Action::Rewrite => {
                edits.extend(rewrite_edit(comment));
                continue;
            }
            Action::Remove => {}
        }
        let edit = match swallow.get(index).copied().flatten() {
            Some(line) => Edit {
                span: ByteSpan::new(line.start.max(floor), line.end),
                replacement: Vec::new(),
            },
            None => Edit {
                span: comment.span,
                replacement: if comment.kind == CommentKind::HtmlComment {
                    Vec::new()
                } else {
                    line_replacement(source, comment.span)
                },
            },
        };
        floor = edit.span.end;
        edits.push(edit);
    }
    edits
}

fn line_replacement(source: &[u8], span: ByteSpan) -> Vec<u8> {
    let mut output = newline_sequence(&source[span.start..span.end]);
    if output.is_empty() && has_non_whitespace_neighbors(source, span) {
        output.push(b' ');
    }
    output
}

fn column_edits(source: &[u8], comments: &[Comment], swallow: &[Option<ByteSpan>]) -> Vec<Edit> {
    let mut edits = Vec::new();
    let mut cursor = 0usize;
    let mut column = 0usize;
    for (index, comment) in comments.iter().enumerate() {
        match comment.disposition().action() {
            Action::Keep => continue,
            Action::Rewrite => {
                edits.extend(rewrite_edit(comment));
                continue;
            }
            Action::Remove => {}
        }
        if let Some(line) = swallow.get(index).copied().flatten() {
            let span = ByteSpan::new(line.start.max(cursor), line.end);
            cursor = span.end;
            column = 0;
            edits.push(Edit {
                span,
                replacement: Vec::new(),
            });
            continue;
        }
        column = advance_display_column(source, cursor, comment.span.start, column);
        let (replacement, next) = if comment.kind == CommentKind::HtmlComment {
            (Vec::new(), column)
        } else {
            column_replacement(source, comment.span, column)
        };
        cursor = comment.span.end;
        column = next;
        edits.push(Edit {
            span: comment.span,
            replacement,
        });
    }
    edits
}

fn compact_edits(source: &[u8], comments: &[Comment], swallow: &[Option<ByteSpan>]) -> Vec<Edit> {
    let mut edits = Vec::new();
    let mut collapsible = Vec::new();
    let mut scan = 0usize;
    let mut line_start = 0usize;
    let mut floor = 0usize;
    for (index, comment) in comments.iter().enumerate() {
        match comment.disposition().action() {
            Action::Keep => continue,
            Action::Rewrite => {
                if let Some(edit) = rewrite_edit(comment) {
                    floor = edit.span.end;
                    edits.push(edit);
                    collapsible.push(false);
                }
                continue;
            }
            Action::Remove => {}
        }
        if let Some(line) = swallow.get(index).copied().flatten() {
            let span = ByteSpan::new(line.start.max(floor), line.end.max(floor));
            floor = span.end;
            scan = span.end;
            line_start = span.end;
            edits.push(Edit {
                span,
                replacement: Vec::new(),
            });
            collapsible.push(false);
            continue;
        }
        while scan < comment.span.start {
            match unicode_line_terminator_width(source, scan) {
                Some(width) if scan + width <= comment.span.start => {
                    scan += width;
                    line_start = scan;
                }
                _ => scan += 1,
            }
        }
        let ceiling = comments
            .get(index + 1)
            .map_or(source.len(), |next| next.span.start)
            .max(comment.span.end);
        let edit = compact_edit(source, comment, line_start, floor, ceiling);
        floor = edit.span.end;
        edits.push(edit);
        collapsible.push(true);
    }
    debug_assert_eq!(edits.len(), collapsible.len());
    collapse_created_blank_runs(source, &mut edits, &collapsible);
    preserve_documentation_gaps(source, comments, &mut edits);
    edits
}

fn preserve_documentation_gaps(source: &[u8], comments: &[Comment], edits: &mut [Edit]) {
    if edits.is_empty() || !comments.iter().any(crate::scanner::is_documentation) {
        return;
    }
    let mut previous = None;
    for (first, last) in crate::scanner::runs_by_documentation(source, comments, true) {
        let mut retained = comments[first..last].iter().filter(|comment| {
            crate::scanner::is_documentation(comment) && !comment.action().removes()
        });
        let Some(head) = retained.next() else {
            continue;
        };
        let tail = retained.next_back().unwrap_or(head);
        let Some(start) = previous.replace(tail.span.end) else {
            continue;
        };
        let end = head.span.start;
        let first = edits.partition_point(|edit| edit.span.start < start);
        let last = edits.partition_point(|edit| edit.span.start < end);
        if first < last {
            preserve_gap(source, start, end, &mut edits[first..last]);
        }
    }
}

fn preserve_gap(source: &[u8], start: usize, end: usize, edits: &mut [Edit]) {
    let gap = &source[start..end];
    if gap.iter().filter(|&&b| b == b'\n').nth(1).is_none() {
        return;
    }
    let mut breaks = 0;
    let mut whitespace = |bytes: &[u8]| {
        bytes.iter().all(|byte| {
            breaks += usize::from(*byte == b'\n');
            breaks < 2 && byte.is_ascii_whitespace()
        })
    };
    let mut cursor = start;
    for edit in edits.iter() {
        if !whitespace(&source[cursor..edit.span.start]) || !whitespace(&edit.replacement) {
            return;
        }
        cursor = edit.span.end;
    }
    if !whitespace(&source[cursor..end]) {
        return;
    }
    for edit in edits {
        let raw = &source[edit.span.start..edit.span.end];
        let kept = edit.replacement.iter().filter(|&&b| b == b'\n').count();
        for pos in memchr::memchr_iter(b'\n', raw).skip(kept) {
            let cr = usize::from(pos > 0 && raw[pos - 1] == b'\r');
            edit.replacement.extend_from_slice(&raw[pos - cr..=pos]);
            breaks += 1;
            if breaks == 2 {
                return;
            }
        }
    }
}

fn collapse_created_blank_runs(source: &[u8], edits: &mut [Edit], collapsible: &[bool]) {
    if edits.is_empty() {
        return;
    }
    let starts = line_starts(source);
    let line_of = |offset: usize| starts.partition_point(|start| *start <= offset) - 1;
    let at_line_start = |offset: usize| starts.binary_search(&offset).is_ok();

    let mut index = 0;
    while index < edits.len() {
        if !collapsible.get(index).copied().unwrap_or(false)
            || !edits[index].replacement.is_empty()
            || !at_line_start(edits[index].span.start)
        {
            index += 1;
            continue;
        }
        let mut last = index;
        while last + 1 < edits.len()
            && collapsible.get(last + 1).copied().unwrap_or(false)
            && edits[last + 1].replacement.is_empty()
            && edits[last].span.end == edits[last + 1].span.start
        {
            last += 1;
        }
        let run_end = edits[last].span.end;
        if at_line_start(run_end) {
            let mut before = 0usize;
            let mut line = line_of(edits[index].span.start);
            while line > 0 && line_is_blank(source, &starts, line - 1) {
                before += 1;
                line -= 1;
            }
            let mut after = 0usize;
            let mut line = line_of(run_end);
            while line_is_blank(source, &starts, line) {
                after += 1;
                line += 1;
            }
            let mut end = run_end;
            for _ in 0..before.min(after) {
                match starts.get(line_of(end) + 1) {
                    Some(next) => end = *next,
                    None => break,
                }
            }
            let ceiling = edits
                .get(last + 1)
                .map_or(source.len(), |next| next.span.start);
            edits[last].span.end = end.min(ceiling).max(run_end);
        }
        index = last + 1;
    }
}

fn line_starts(source: &[u8]) -> Vec<usize> {
    let mut starts = vec![0usize];
    let mut index = 0;
    while index < source.len() {
        match unicode_line_terminator_width(source, index) {
            Some(width) => {
                index += width;
                starts.push(index);
            }
            None => index += 1,
        }
    }
    starts
}

fn line_is_blank(source: &[u8], starts: &[usize], line: usize) -> bool {
    let Some(&start) = starts.get(line) else {
        return false;
    };
    let end = starts.get(line + 1).copied().unwrap_or(source.len());
    if start >= end {
        return false;
    }
    let mut index = start;
    while index < end {
        match unicode_line_terminator_width(source, index) {
            Some(width) => index += width,
            None if source[index].is_ascii_whitespace() => index += 1,
            None => return false,
        }
    }
    true
}

fn compact_edit(
    source: &[u8],
    comment: &Comment,
    line_start: usize,
    floor: usize,
    ceiling: usize,
) -> Edit {
    let span = comment.span;
    let html = comment.kind == CommentKind::HtmlComment;
    let interior = first_line_terminator(source, span);
    let tail = line_tail(source, span.end);
    let head_code = source[line_start..span.start]
        .iter()
        .any(|byte| !byte.is_ascii_whitespace());
    let ends_the_line = tail.is_some() || (interior.is_some() && !html);
    let start = if ends_the_line {
        blank_start(source, span.start, floor.max(line_start))
    } else {
        span.start
    };
    let eats_the_terminator = if html {
        !head_code
    } else {
        interior.is_some() || !head_code
    };
    let end = match tail {
        Some((blanks, terminator)) => blanks + if eats_the_terminator { terminator } else { 0 },
        None => span.end,
    };
    let end = if ends_the_line || html {
        end
    } else {
        let before = span.start - blank_start(source, span.start, floor.max(line_start));
        let mut after = span.end;
        while after < ceiling
            && source
                .get(after)
                .is_some_and(|byte| byte.is_ascii_whitespace())
            && unicode_line_terminator_width(source, after).is_none()
        {
            after += 1;
        }
        end + before.min(after - span.end)
    };
    let replacement = if html {
        Vec::new()
    } else if !ends_the_line {
        line_replacement(source, span)
    } else if let Some(terminator) = interior.filter(|_| head_code) {
        terminator.to_vec()
    } else {
        Vec::new()
    };
    Edit {
        span: ByteSpan::new(start, end.min(ceiling)),
        replacement,
    }
}

fn first_line_terminator(source: &[u8], span: ByteSpan) -> Option<&[u8]> {
    let mut index = span.start;
    while index < span.end {
        match unicode_line_terminator_width(source, index) {
            Some(width) if index + width <= span.end => return Some(&source[index..index + width]),
            _ => index += 1,
        }
    }
    None
}

fn line_tail(source: &[u8], from: usize) -> Option<(usize, usize)> {
    let mut index = from;
    loop {
        if let Some(width) = unicode_line_terminator_width(source, index) {
            return Some((index, width));
        }
        match source.get(index) {
            None => return Some((index, 0)),
            Some(byte) if byte.is_ascii_whitespace() => index += 1,
            Some(_) => return None,
        }
    }
}

fn blank_start(source: &[u8], at: usize, floor: usize) -> usize {
    let mut index = at;
    while index > floor
        && source[index - 1].is_ascii_whitespace()
        && unicode_line_terminator_width(source, index - 1).is_none()
    {
        index -= 1;
    }
    index
}

fn newline_sequence(bytes: &[u8]) -> Vec<u8> {
    let mut output = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if let Some(width) = unicode_line_terminator_width(bytes, index) {
            output.extend_from_slice(&bytes[index..index + width]);
            index += width;
        } else {
            index += 1;
        }
    }
    output
}

fn has_non_whitespace_neighbors(source: &[u8], span: ByteSpan) -> bool {
    source
        .get(span.start.wrapping_sub(1))
        .is_some_and(|byte| !byte.is_ascii_whitespace())
        && source
            .get(span.end)
            .is_some_and(|byte| !byte.is_ascii_whitespace())
}

fn column_replacement(source: &[u8], span: ByteSpan, mut column: usize) -> (Vec<u8>, usize) {
    let mut output = Vec::with_capacity(span.len());
    let mut index = span.start;
    while index < span.end {
        if let Some(width) = unicode_line_terminator_width(source, index)
            && index + width <= span.end
        {
            output.extend_from_slice(&source[index..index + width]);
            index += width;
            column = 0;
            continue;
        }
        match source[index] {
            b'\t' => {
                let width = 8 - (column % 8);
                output.extend(std::iter::repeat_n(b' ', width));
                column += width;
                index += 1;
            }
            byte if byte.is_ascii() => {
                output.push(b' ');
                column += 1;
                index += 1;
            }
            _ => {
                if let Some((character, length)) = utf8_character(source, index, span.end) {
                    let width = character.width().unwrap_or(0);
                    output.extend(std::iter::repeat_n(b' ', width));
                    column += width;
                    index += length;
                } else {
                    output.push(b' ');
                    column += 1;
                    index += 1;
                }
            }
        }
    }
    (output, column)
}

fn advance_display_column(source: &[u8], mut index: usize, end: usize, mut column: usize) -> usize {
    while index < end {
        if let Some(width) = unicode_line_terminator_width(source, index)
            && index + width <= end
        {
            index += width;
            column = 0;
            continue;
        }
        if source[index] == b'\t' {
            column += 8 - (column % 8);
            index += 1;
        } else if source[index].is_ascii() {
            column += 1;
            index += 1;
        } else if let Some((character, length)) = utf8_character(source, index, end) {
            column += character.width().unwrap_or(0);
            index += length;
        } else {
            column += 1;
            index += 1;
        }
    }
    column
}

pub(crate) fn utf8_character(source: &[u8], index: usize, end: usize) -> Option<(char, usize)> {
    let length = match *source.get(index)? {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    let bytes = source.get(index..index.checked_add(length)?)?;
    if index + length > end {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    Some((text.chars().next()?, length))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Policy, ScanOptions};
    use proptest::prelude::*;

    #[test]
    fn preserves_crlf_and_separates_tokens() {
        let result = transform(b"a/* x\r\ny */b", Language::C, TransformOptions::default());
        assert_eq!(result.output, b"a\r\nb");
        let joined = transform(b"a/*x*/b", Language::C, TransformOptions::default());
        assert_eq!(joined.output, b"a b");
    }

    #[test]
    fn invalid_input_is_not_edited_without_force() {
        let result = transform(b"x /* no end", Language::C, TransformOptions::default());
        assert!(!result.report.valid);
        assert!(result.edits.is_empty());
        assert_eq!(result.output, b"x /* no end");
    }

    #[test]
    fn external_spans_use_the_normal_policy_and_validate_boundaries() {
        let source = b"a/* ordinary */b/* directive */";
        let result = transform_spans(
            source,
            Language::Unknown,
            &[
                (ByteSpan::new(1, 15), CommentKind::Block),
                (ByteSpan::new(16, source.len()), CommentKind::Directive),
            ],
            TransformOptions::default(),
        )
        .unwrap();
        assert_eq!(result.output, b"a b/* directive */");
        assert!(matches!(
            transform_spans(
                source,
                Language::Unknown,
                &[(ByteSpan::new(2, source.len() + 1), CommentKind::Block)],
                TransformOptions::default(),
            ),
            Err(ExternalSpanError::OutOfBounds { .. })
        ));
    }

    #[test]
    fn source_map_prefers_the_following_segment_at_edit_boundaries() {
        let source = b"ab/* remove */cd";
        let result = transform(source, Language::C, TransformOptions::default());
        let edit = &result.edits[0];
        assert_eq!(result.source_map.original_to_output(0), Some(0));
        assert_eq!(
            result.source_map.original_to_output(edit.span.start),
            Some(edit.span.start)
        );
        assert_eq!(
            result.source_map.original_to_output(edit.span.end),
            Some(edit.span.start + edit.replacement.len())
        );
        assert_eq!(
            result.source_map.original_to_output(source.len()),
            Some(result.output.len())
        );
        assert_eq!(
            result.source_map.output_to_original(result.output.len()),
            Some(source.len())
        );
    }

    #[test]
    fn html_is_byte_identical_in_standard_mode() {
        let input = b"a<!-- visible\ncomment -->b";
        assert_eq!(
            transform(input, Language::Html, TransformOptions::default()).output,
            input
        );
        let options = TransformOptions {
            scan: ScanOptions {
                policy: Policy::All,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(transform(input, Language::Html, options).output, b"ab");
    }

    proptest! {
        #[test]
        fn transform_is_idempotent(left in "[a-z ]{0,30}", body in "[a-z ]{0,30}", right in "[a-z ]{0,30}") {
            let input = format!("{left}/*{body}*/{right}").into_bytes();
            let first = transform(&input, Language::C, TransformOptions::default()).output;
            let second = transform(&first, Language::C, TransformOptions::default()).output;
            prop_assert_eq!(first, second);
        }
    }
}
