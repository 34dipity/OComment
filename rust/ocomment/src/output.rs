use crate::{
    config::PolicyTrace,
    files::{NO_LANGUAGE, STDIN_PATH, SkippedFile},
};
use anyhow::{Context, Result};
use clap::ValueEnum;
#[cfg(test)]
use ocomment_core::TransformResult;
use ocomment_core::{
    Action, ByteSpan, Comment, CommentKind, Diagnostic, Disposition, DispositionExplanation,
    DispositionPatterns, Edit, Language, Policy, ProseOrigin, ProseRun, Protection, ScanOptions,
    ScanReport, Severity, SourceMap, StyleRule, TransformPlan, explain_comment_with,
};
use serde::{Serialize, Serializer, ser::SerializeSeq};
use serde_json::{Value, json};
use similar::{Algorithm, ChangeTag, capture_diff_slices, group_diff_ops};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashSet},
    io::{self, BufWriter, Write},
    path::{Component, Path, PathBuf},
};
use unicode_width::UnicodeWidthChar;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
pub enum OutputFormat {
    /// Every finding on one line, in the `path:line:column:` stream a pipeline greps.
    /// Kept because a pipeline written against it should not have to be rewritten, and because one line per finding is the right shape for counting even when it is the wrong shape for deciding.
    Human,
    /// The findings grouped by the decision each one asks for, with the edit beside it.
    /// The default everywhere, terminal or pipe.
    ///
    /// Not switched on by a terminal, which is what every neighbouring tool does and is wrong here.
    /// An agent reads this through a pipe and a person reads it on a screen, and the two are in the same conversation about the same run: a format that changes shape between them leaves each arguing from something the other cannot see.
    /// Colour still follows the terminal,
    /// because colour is the one thing that carries no meaning of its own.
    #[default]
    Review,
    Json,
    Jsonl,
    Sarif,
    Github,
    /// The report as an instruction, for a reader that is going to act on it.
    Agent,
}

impl OutputFormat {
    #[must_use]
    pub const fn for_a_person(self) -> bool {
        matches!(self, Self::Human | Self::Review)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    Check,
    Scan,
    Diff(Writes),
    Fix(Writes),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Writes {
    Everything,
    RewritesOnly,
}

impl Operation {
    pub(crate) const fn is_tidy_preview(self) -> bool {
        matches!(self, Self::Diff(Writes::RewritesOnly))
    }

    pub(crate) fn reports_span(self, file: &ProcessedFile, span: ByteSpan) -> bool {
        !self.is_tidy_preview()
            || file
                .result
                .edits
                .binary_search_by_key(&(span.start, span.end), |edit| {
                    (edit.span.start, edit.span.end)
                })
                .is_ok()
    }

    #[must_use]
    pub const fn writes(self) -> bool {
        matches!(self, Self::Fix(_))
    }

    #[must_use]
    pub const fn removes(self) -> bool {
        matches!(
            self,
            Self::Fix(Writes::Everything) | Self::Diff(Writes::Everything)
        )
    }

    #[must_use]
    pub const fn half(self) -> Option<Writes> {
        match self {
            Self::Diff(writes) | Self::Fix(writes) => Some(writes),
            Self::Check | Self::Scan => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Presentation {
    pub color: bool,
    pub hyperlinks: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Verbosity(Level);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd, Ord)]
enum Level {
    Quiet,
    #[default]
    Normal,
    Verbose,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Detail {
    Normal,
    Verbose,
}

impl Verbosity {
    pub const fn from_flags(quiet: bool, verbose: bool) -> Self {
        Self(match (quiet, verbose) {
            (true, _) => Level::Quiet,
            (_, true) => Level::Verbose,
            _ => Level::Normal,
        })
    }

    pub fn shows(self, detail: Detail) -> bool {
        match detail {
            Detail::Normal => self.0 >= Level::Normal,
            Detail::Verbose => self.0 >= Level::Verbose,
        }
    }

    pub const fn at_least_normal(self) -> Self {
        match self.0 {
            Level::Quiet => Self(Level::Normal),
            loud @ Level::Normal | loud @ Level::Verbose => Self(loud),
        }
    }
}

#[derive(Clone, Debug)]
pub struct RenderOptions {
    pub settings_file: PathBuf,
    pub command_args: Option<Vec<String>>,
    pub denied_skips: usize,
    pub format: OutputFormat,
    pub operation: Operation,
    pub presentation: Presentation,
    pub verbosity: Verbosity,
    pub preview: bool,
    pub json: JsonOptions,
    pub explain: bool,
    pub dry_run: bool,
    pub force_invalid: bool,
    pub applied: bool,
    pub policy: Policy,
    pub annotation_level: Option<AnnotationLevel>,
}

impl RenderOptions {
    fn settings_hint(&self) -> Option<&str> {
        self.settings_file
            .to_str()
            .filter(|path| !path.chars().any(is_control))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnnotationLevel {
    Error,
    Warning,
    Notice,
}

impl AnnotationLevel {
    pub const ALL: [Self; 3] = [Self::Error, Self::Warning, Self::Notice];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Notice => "notice",
        }
    }

    pub const fn aliases(self) -> &'static [&'static str] {
        &[]
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Summary {
    pub files_scanned: usize,
    pub files_with_findings: usize,
    files_with_edits: usize,
    summary_decisions: usize,
    pub removable_comments: usize,
    pub rewritable_comments: usize,
    pub rewritable_paragraphs: usize,
    pub kept_comments: usize,
    pub files_changed: usize,
    pub comments_removed: usize,
    pub invalid_files: usize,
    pub forced_files: usize,
    pub skipped_by_reason: BTreeMap<String, usize>,
    pub named_skips: usize,
    pub io_errors: usize,
}

impl Summary {
    pub const fn findings(&self) -> usize {
        self.removable_comments + self.rewritten()
    }

    pub const fn rewritten(&self) -> usize {
        self.rewritable_comments + self.rewritable_paragraphs
    }

    pub const fn rewritten_noun(&self) -> &'static str {
        if self.rewritable_paragraphs > 0 {
            "paragraph"
        } else {
            "comment"
        }
    }

    pub fn compute(files: &[ProcessedFile], skipped: &[SkippedFile], operation: Operation) -> Self {
        let mut summary = Self {
            files_scanned: files.len(),
            ..Self::default()
        };
        for file in files {
            let removable = removable_count(file);
            let rewritable = rewritable_count(file);
            summary.removable_comments += removable;
            summary.rewritable_comments += rewritable_comments(file);
            summary.rewritable_paragraphs += rewritable_paragraphs(file);
            summary.kept_comments += file
                .result
                .report
                .comments
                .iter()
                .filter(|comment| !reported(comment))
                .count();
            let decisions = file
                .result
                .report
                .diagnostics
                .iter()
                .filter(|diagnostic| {
                    diagnostic.is_rust_summary() && operation.reports_span(file, diagnostic.span)
                })
                .count();
            summary.summary_decisions += decisions;
            let editable = removable > 0 || rewritable > 0;
            summary.files_with_edits += usize::from(editable);
            summary.files_with_findings += usize::from(editable || decisions > 0);
            if !file.result.report.valid {
                summary.invalid_files += 1;
            }
            if file.result.changed() {
                summary.files_changed += 1;
                if !file.result.report.valid {
                    summary.forced_files += 1;
                }
                if operation.removes() {
                    summary.comments_removed += removed_count(file);
                }
            }
        }
        for item in skipped {
            if item.error {
                summary.io_errors += 1;
            } else if item.explicit {
                summary.named_skips += 1;
            } else {
                *summary
                    .skipped_by_reason
                    .entry(skip_label(&item.reason).to_owned())
                    .or_default() += 1;
            }
        }
        summary
    }

    fn skipped_files(&self) -> usize {
        self.skipped_by_reason.values().sum()
    }
}

fn removable_count(file: &ProcessedFile) -> usize {
    file.result
        .report
        .comments
        .iter()
        .filter(|comment| comment.action().removes())
        .count()
}

fn reported(comment: &Comment) -> bool {
    comment.disposition().action().changes_bytes()
}

fn has_summary_decision(report: &ScanReport, comment: &Comment) -> bool {
    report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.is_rust_summary() && diagnostic.span == comment.span)
}

fn rewritable_comments(file: &ProcessedFile) -> usize {
    file.result
        .report
        .comments
        .iter()
        .filter(|comment| comment.action() == Action::Rewrite)
        .count()
}

fn rewritable_paragraphs(file: &ProcessedFile) -> usize {
    file.result.report.runs.len()
}

fn rewritable_count(file: &ProcessedFile) -> usize {
    rewritable_comments(file) + rewritable_paragraphs(file)
}

fn covered_by_a_run(report: &ScanReport, comment: &Comment) -> bool {
    report
        .runs
        .iter()
        .any(|run| run.span.start <= comment.span.start && comment.span.end <= run.span.end)
}

fn rewritten_count(file: &ProcessedFile) -> usize {
    let report = &file.result.report;
    let comments = report
        .comments
        .iter()
        .filter(|comment| comment.action() == Action::Rewrite && report.established(comment.span))
        .count();
    let paragraphs = report
        .runs
        .iter()
        .filter(|run| report.established(run.span))
        .count();
    comments + paragraphs
}

fn removed_count(file: &ProcessedFile) -> usize {
    let report = &file.result.report;
    report
        .comments
        .iter()
        .filter(|comment| comment.action().removes() && report.established(comment.span))
        .count()
}

pub fn report_unused_overrides(
    unused: &[(usize, &[String])],
    reached: usize,
    verbosity: Verbosity,
) -> Result<()> {
    if unused.is_empty() {
        return Ok(());
    }
    let stderr = io::stderr();
    let mut report = stderr.lock();
    for (index, globs) in unused {
        let written: Vec<String> = globs
            .iter()
            .map(|glob| format!("`{}`", sanitize_message(glob)))
            .collect();
        note(
            &mut report,
            verbosity,
            Detail::Normal,
            &format!(
                "[[overrides]] #{index} ({}) matched none of the {} this run reached, \
                 so everything it sets was left unapplied",
                written.join(", "),
                plural(reached, "file")
            ),
        )?;
    }
    Ok(())
}

pub fn report_unused_settings(
    files: &[ProcessedFile],
    options: &ScanOptions,
    trace: &PolicyTrace,
    verbosity: Verbosity,
) -> Result<()> {
    if options.keep_regex.is_empty()
        && options.remove_regex.is_empty()
        && options.keep_kinds.is_empty()
        && options.remove_kinds.is_empty()
    {
        return Ok(());
    }
    let Ok(patterns) = DispositionPatterns::compile(options) else {
        return Ok(());
    };

    let mut keep_seen = vec![false; options.keep_regex.len()];
    let mut remove_seen = vec![false; options.remove_regex.len()];
    let mut kinds = HashSet::new();
    let mut scanned = 0usize;
    for file in files {
        for comment in &file.result.report.comments {
            scanned += 1;
            let start = comment.span.start.min(file.source.len());
            let end = comment.span.end.clamp(start, file.source.len());
            let raw = &file.source[start..end];
            for index in patterns.keep_matches(raw) {
                if let Some(seen) = keep_seen.get_mut(index) {
                    *seen = true;
                }
            }
            for index in patterns.remove_matches(raw) {
                if let Some(seen) = remove_seen.get_mut(index) {
                    *seen = true;
                }
            }
            kinds.insert(comment.kind);
        }
    }

    let stderr = io::stderr();
    let mut report = stderr.lock();
    let mut unmatched_pattern = false;
    for (key, sources, seen) in [
        ("keep_regex", &options.keep_regex, &keep_seen),
        ("remove_regex", &options.remove_regex, &remove_seen),
    ] {
        for (index, pattern) in sources.iter().enumerate() {
            if seen.get(index).copied().unwrap_or(true) {
                continue;
            }
            unmatched_pattern = true;
            note(
                &mut report,
                verbosity,
                Detail::Normal,
                &format!(
                    "{key} #{index} `{}` matched none of the {} this run scanned; {}",
                    sanitize_message(pattern),
                    comments(scanned, ""),
                    origin_clause(trace, key, index)
                ),
            )?;
        }
    }
    for (key, wanted) in [
        ("keep_kind", &options.keep_kinds),
        ("remove_kind", &options.remove_kinds),
    ] {
        for (index, kind) in wanted.iter().enumerate() {
            if kinds.contains(kind) {
                continue;
            }
            note(
                &mut report,
                verbosity,
                Detail::Normal,
                &format!(
                    "{key} `{kind}` met no comment of that kind among the {} this run scanned; {}",
                    comments(scanned, ""),
                    origin_clause(trace, key, index)
                ),
            )?;
        }
    }
    if unmatched_pattern {
        note(
            &mut report,
            verbosity,
            Detail::Normal,
            "A pattern is matched against the whole comment token, so `^` is the \
             comment's own first byte — the `//`, `#` or `/*` — and not the text after it.",
        )?;
    }
    Ok(())
}

fn origin_clause(trace: &PolicyTrace, key: &str, index: usize) -> String {
    match trace.origin_at(key, index) {
        Some(origin) => format!("it is set in {origin}"),
        None => "it is set in the resolved configuration".to_owned(),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum SkipReason {
    /// Nothing here reads this kind of file: no built-in language claimed it,
    /// and no profile or plugin was routed to it.
    UnknownLanguage,
    /// The file could not be read at all.
    Unreadable,
    /// Past `[files] max_size`.
    TooLarge,
    /// A NUL byte in the first bytes read.
    Binary,
    /// Turned off by `[languages.<name>] enabled = false`.
    LanguageDisabled,
    /// The filename or header marks the file as generated.
    GeneratedFile,
}

impl SkipReason {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::UnknownLanguage => "unknown language",
            Self::Unreadable => "unreadable",
            Self::TooLarge => "too large",
            Self::Binary => "binary",
            Self::LanguageDisabled => "language disabled",
            Self::GeneratedFile => crate::generated::REASON,
        }
    }
}

pub(crate) fn skip_label(reason: &str) -> &str {
    if reason.starts_with("larger than ") {
        "too large"
    } else if reason.starts_with("binary file") {
        "binary"
    } else if reason.starts_with("language disabled") {
        "language disabled"
    } else if reason == NO_LANGUAGE {
        "unknown language"
    } else {
        reason
    }
}

const PROTECTED_PREAMBLE: &str = "required source preamble";

const LOAD_BEARING: &str = "required by the language or its build";

fn kept_for(files: &[ProcessedFile], protection: &str) -> usize {
    files
        .iter()
        .flat_map(|file| &file.result.report.comments)
        .filter(|comment| {
            matches!(comment.disposition(), Disposition::Keep { reason } if reason == protection)
        })
        .count()
}

fn scanned_clause(scanned: usize, skipped: usize) -> String {
    let reached = scanned + skipped;
    if skipped == 0 {
        plural(scanned, "file") + " scanned"
    } else {
        format!("{scanned} of {} scanned", plural(reached, "file"))
    }
}

pub(crate) fn plural(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

fn comments(count: usize, adjective: &str) -> String {
    let space = if adjective.is_empty() { "" } else { " " };
    plural(count, &format!("{adjective}{space}comment"))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReadBy {
    Language,
    Profile(String),
    Plugin(String),
}

impl ReadBy {
    #[must_use]
    pub fn as_json(&self, language: Language) -> Value {
        match *self {
            Self::Language => json!({ "kind": "language", "name": language.as_str() }),
            Self::Profile(ref name) => json!({ "kind": "profile", "name": name }),
            Self::Plugin(ref name) => json!({ "kind": "plugin", "name": name }),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProcessedFile {
    pub path: PathBuf,
    pub source: Vec<u8>,
    pub language: Language,
    pub read_by: ReadBy,
    pub result: ProcessedResult,
}

#[derive(Clone, Debug)]
pub struct ProcessedResult {
    pub report: ScanReport,
    pub edits: Vec<Edit>,
    pub source_map: Option<SourceMap>,
    output: Option<Vec<u8>>,
    changed: bool,
}

impl ProcessedResult {
    pub fn report(report: ScanReport, changed: bool) -> Self {
        Self {
            report,
            edits: Vec::new(),
            source_map: None,
            output: None,
            changed,
        }
    }

    pub fn plan(
        source: &[u8],
        plan: TransformPlan,
        materialize_output: bool,
        materialize_source_map: bool,
    ) -> Self {
        let changed = plan.edits.iter().any(|edit| {
            source.get(edit.span.start..edit.span.end) != Some(edit.replacement.as_slice())
        });
        let output = materialize_output.then(|| plan.output(source));
        let source_map = materialize_source_map.then(|| plan.source_map(source.len()));
        Self {
            report: plan.report,
            edits: plan.edits,
            source_map,
            output,
            changed,
        }
    }

    #[cfg(test)]
    pub fn complete(result: TransformResult) -> Self {
        let changed = !result.edits.is_empty();
        Self {
            report: result.report,
            edits: result.edits,
            source_map: Some(result.source_map),
            output: Some(result.output),
            changed,
        }
    }

    pub const fn changed(&self) -> bool {
        self.changed
    }

    pub fn output(&self) -> &[u8] {
        self.output
            .as_deref()
            .expect("this operation requested transformed source bytes")
    }

    pub fn source_map(&self) -> &SourceMap {
        self.source_map
            .as_ref()
            .expect("this output format requested a source map")
    }
}

#[derive(Serialize)]
struct JsonFile<'a> {
    path: String,
    language: Language,
    read_by: Value,
    changed: bool,
    report: JsonReport<'a>,
    edits: &'a [ocomment_core::Edit],
    #[serde(skip_serializing_if = "Option::is_none")]
    source_map: Option<&'a SourceMap>,
}

#[derive(Serialize)]
struct JsonReport<'a> {
    language: Language,
    comments: Vec<JsonComment<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    runs: Vec<JsonRun<'a>>,
    diagnostics: Vec<JsonDiagnostic<'a>>,
    valid: bool,
}

#[derive(Serialize)]
struct JsonRun<'a> {
    span: ByteSpan,
    #[serde(flatten)]
    position: JsonPosition,
    origin: ProseOrigin,
    rule: StyleRule,
    replacement: std::borrow::Cow<'a, str>,
}

#[derive(Serialize)]
struct JsonPosition {
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
}

impl JsonPosition {
    fn of(lines: &LineIndex, span: ByteSpan) -> Self {
        let (line, column) = lines.line_column(span.start);
        let (end_line, end_column) = lines.line_column(span.end);
        Self {
            line,
            column,
            end_line,
            end_column,
        }
    }
}

#[derive(Serialize)]
struct JsonComment<'a> {
    span: ByteSpan,
    #[serde(flatten)]
    position: JsonPosition,
    kind: CommentKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    established: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    explanation: Option<JsonExplanation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<Cow<'a, str>>,
    disposition: &'a Disposition,
}

#[derive(Serialize)]
struct JsonExplanation {
    rule: String,
    detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    setting: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_step: Option<String>,
}

#[derive(Serialize)]
struct JsonDiagnostic<'a> {
    code: &'a str,
    message: &'a str,
    severity: Severity,
    span: ByteSpan,
    #[serde(flatten)]
    position: JsonPosition,
}

fn json_report<'a>(
    report: &'a ScanReport,
    source: &'a [u8],
    language: Language,
    preview: bool,
    explainer: Option<&Explainer<'_>>,
) -> JsonReport<'a> {
    let lines = LineIndex::new(source);
    let whole = report.established_everything();
    JsonReport {
        language: report.language,
        comments: report
            .comments
            .iter()
            .map(|comment| JsonComment {
                span: comment.span,
                position: JsonPosition::of(&lines, comment.span),
                kind: comment.kind,
                established: (!whole && !report.established(comment.span)).then_some(false),
                explanation: explainer
                    .map(|explainer| json_explanation(explainer, comment, source, language)),
                text: preview.then(|| slice_text(source, comment.span)),
                disposition: comment.disposition(),
            })
            .collect(),
        runs: report
            .runs
            .iter()
            .map(|run| JsonRun {
                span: run.span,
                position: JsonPosition::of(&lines, run.span),
                origin: run.origin,
                rule: run.rule,
                replacement: String::from_utf8_lossy(&run.replacement),
            })
            .collect(),
        diagnostics: report
            .diagnostics
            .iter()
            .map(|diagnostic: &Diagnostic| JsonDiagnostic {
                code: &diagnostic.code,
                message: &diagnostic.message,
                severity: diagnostic.severity,
                span: diagnostic.span,
                position: JsonPosition::of(&lines, diagnostic.span),
            })
            .collect(),
        valid: report.valid,
    }
}

fn json_explanation(
    explainer: &Explainer<'_>,
    comment: &Comment,
    source: &[u8],
    language: Language,
) -> JsonExplanation {
    let start = comment.span.start.min(source.len());
    let end = comment.span.end.clamp(start, source.len());
    let verdict = explain_comment_with(
        &explainer.patterns,
        comment,
        &source[start..end],
        language,
        &explainer.material.options,
    );
    let step = next_step(&verdict);
    JsonExplanation {
        rule: explanation_rule(&verdict),
        detail: verdict.to_string(),
        setting: explainer.material.trace.origin_of(
            &verdict,
            &explainer.material.options,
            comment.kind,
        ),
        next_step: (!step.is_empty()).then(|| step.trim_start_matches("; ").to_owned()),
    }
}

fn explanation_rule(verdict: &DispositionExplanation) -> String {
    match verdict {
        DispositionExplanation::KeptByKind(_) => "kept-by-kind",
        DispositionExplanation::KeptByRegex { .. } => "kept-by-regex",
        DispositionExplanation::ProtectedPreamble => "protected-preamble",
        DispositionExplanation::KeptHtml => "kept-html",
        DispositionExplanation::KeptLoadBearing { .. } => "kept-load-bearing",
        DispositionExplanation::KeptDirective { .. } => "kept-directive",
        DispositionExplanation::KeptDocumentation { .. } => "kept-documentation",
        DispositionExplanation::KeptLicense { .. } => "kept-license",
        DispositionExplanation::KeptByTag { .. } => "kept-by-tag",
        DispositionExplanation::KeptStructural { .. } => "kept-structural",
        DispositionExplanation::RemovedByKind(_) => "removed-by-kind",
        DispositionExplanation::RemovedByRegex { .. } => "removed-by-regex",
        DispositionExplanation::RemovedByPolicy { .. } => "removed-by-policy",
        DispositionExplanation::RemovedByDefault { .. } => "removed-by-default",
        DispositionExplanation::RemovedAsTrailing => "removed-as-trailing",
        DispositionExplanation::RemovedAsExpired { .. } => "removed-as-expired",
        DispositionExplanation::RemovedByLength { .. } => "removed-by-length",
        DispositionExplanation::KeptByPolicy { .. } => "kept-by-policy",
        DispositionExplanation::RewrittenByStyle { rule } => {
            return format!("rewritten-by-{rule}");
        }
    }
    .to_owned()
}

fn slice_text(source: &[u8], span: ByteSpan) -> Cow<'_, str> {
    let start = span.start.min(source.len());
    let end = span.end.clamp(start, source.len());
    String::from_utf8_lossy(&source[start..end])
}

pub fn removable_label(kind: CommentKind) -> String {
    format!("removable {kind} comment")
}

pub fn finding_label(comment: &Comment) -> String {
    match comment.disposition() {
        Disposition::Rewrite { rule, .. } => format!("{} {}", rewrite_label(*rule), comment.kind),
        Disposition::Remove | Disposition::Keep { .. } => removable_label(comment.kind),
    }
}

fn rewrite_label(rule: StyleRule) -> &'static str {
    match rule {
        StyleRule::Wrap => "reflowed",
        StyleRule::SpaceAfterMarker => "respaced",
        StyleRule::TrailingWhitespace => "trimmed",
    }
}

pub fn run_label(run: &ProseRun) -> String {
    let what = match run.origin {
        ProseOrigin::Comments => "comment paragraph",
        ProseOrigin::Document => "paragraph",
    };
    format!("{} {what}", rewrite_label(run.rule))
}

fn run_rule_id(run: &ProseRun) -> String {
    let origin = match run.origin {
        ProseOrigin::Comments => "comments",
        ProseOrigin::Document => "document",
    };
    format!("restyle-{origin}-{}", run.rule)
}

pub fn kept_label(kind: CommentKind, reason: &str) -> String {
    format!("{}: {reason}", kept_prefix(kind))
}

fn kept_prefix(kind: CommentKind) -> String {
    format!("kept {kind} comment")
}

pub fn rewritten_label(kind: CommentKind, reason: &str) -> String {
    format!("{}: {reason}", rewritten_prefix(kind))
}

fn rewritten_prefix(kind: CommentKind) -> String {
    format!("rewritten {kind} comment")
}

#[derive(Clone, Debug)]
pub struct FileExplanation {
    pub options: ScanOptions,
    pub trace: PolicyTrace,
}

pub type Explanations = BTreeMap<PathBuf, FileExplanation>;

struct Explainer<'a> {
    material: &'a FileExplanation,
    patterns: DispositionPatterns,
}

impl<'a> Explainer<'a> {
    fn new(material: &'a FileExplanation) -> Self {
        Self {
            patterns: DispositionPatterns::compile(&material.options)
                .unwrap_or_else(|_| DispositionPatterns::empty()),
            material,
        }
    }
}

fn explanation_line(
    file: &ProcessedFile,
    comment: &Comment,
    explainer: &Explainer<'_>,
    options: &RenderOptions,
) -> String {
    let material = explainer.material;
    let start = comment.span.start.min(file.source.len());
    let end = comment.span.end.clamp(start, file.source.len());
    let verdict = explain_comment_with(
        &explainer.patterns,
        comment,
        &file.source[start..end],
        file.language,
        &material.options,
    );
    let step = next_step(&verdict);
    let tail = match material
        .trace
        .origin_of(&verdict, &material.options, comment.kind)
    {
        Some(origin) => format!(" ({origin}){step}"),
        None => step,
    };
    format!(
        "    {}{}{}",
        color("\x1b[2m", options.presentation.color),
        fold(&format!("{verdict}{tail}")),
        color("\x1b[0m", options.presentation.color)
    )
}

fn write_explanation(
    output: &mut impl Write,
    file: &ProcessedFile,
    comment: &Comment,
    explainer: Option<&Explainer<'_>>,
    options: &RenderOptions,
) -> Result<()> {
    let Some(explainer) = explainer else {
        return Ok(());
    };
    wrote(writeln!(
        output,
        "{}",
        explanation_line(file, comment, explainer, options)
    ))
}

fn next_step(verdict: &DispositionExplanation) -> String {
    match verdict {
        DispositionExplanation::ProtectedPreamble
        | DispositionExplanation::KeptLoadBearing { .. } => {
            "; add --force-protected to remove it".to_owned()
        }
        DispositionExplanation::RemovedByDefault {
            kind: CommentKind::License,
            ..
        } => format!("; use --policy {} to keep it", Policy::Conservative),
        DispositionExplanation::RemovedByDefault {
            kind: kind @ (CommentKind::DocLine | CommentKind::DocBlock),
            ..
        } => format!("; use --keep-kind {kind} to keep it"),
        DispositionExplanation::KeptHtml => format!(
            "; use --remove-kind {} or --policy all to remove it",
            CommentKind::HtmlComment
        ),
        DispositionExplanation::KeptDirective { kind, .. } => {
            format!("; use --remove-kind {kind} or --policy all to remove it")
        }
        DispositionExplanation::RemovedAsTrailing => {
            "; move it onto a line of its own above the code".to_owned()
        }
        DispositionExplanation::RemovedAsExpired { .. } => {
            "; do it, or delete the comment".to_owned()
        }
        DispositionExplanation::RemovedByLength { limit, .. } => {
            format!("; cut the run to {}", plural(*limit, "line"))
        }
        DispositionExplanation::RewrittenByStyle { .. } => {
            "; review the suggested style change".to_owned()
        }
        DispositionExplanation::KeptStructural { .. } => {
            "; the comment under it has to go first".to_owned()
        }
        DispositionExplanation::KeptByKind(_)
        | DispositionExplanation::KeptByRegex { .. }
        | DispositionExplanation::KeptDocumentation { .. }
        | DispositionExplanation::KeptLicense { .. }
        | DispositionExplanation::RemovedByKind(_)
        | DispositionExplanation::RemovedByRegex { .. }
        | DispositionExplanation::RemovedByPolicy { .. }
        | DispositionExplanation::RemovedByDefault { .. }
        | DispositionExplanation::KeptByPolicy { .. }
        | DispositionExplanation::KeptByTag { .. } => String::new(),
    }
}

const PREVIEW_COLUMNS: usize = 72;

fn preview(source: &[u8], span: ByteSpan, max_columns: usize) -> String {
    let start = span.start.min(source.len());
    let end = span.end.clamp(start, source.len());
    truncate(
        fold(&String::from_utf8_lossy(&source[start..end])),
        max_columns,
    )
}

pub(crate) fn sanitize_line(text: &str) -> String {
    truncate(fold(text), PREVIEW_COLUMNS)
}

pub(crate) fn sanitize_message(text: &str) -> String {
    fold(text)
}

pub(crate) fn sanitize_path(text: &str) -> String {
    text.chars()
        .map(|character| {
            if is_control(character) {
                '\u{fffd}'
            } else {
                character
            }
        })
        .collect()
}

pub(crate) fn sanitize_source_line(text: &str) -> String {
    source_excerpt("", text)
}

pub(crate) fn source_excerpt(head: &str, body: &str) -> String {
    let mut line = String::new();
    let column = append_source(&mut line, 0, head);
    let max_chars = PREVIEW_COLUMNS * PREVIEW_CHARS_PER_COLUMN;
    let long_prefix = column > PREVIEW_COLUMNS / 2 || line.chars().count() > max_chars / 2;
    let width = append_source(&mut line, column, body);
    if long_prefix
        && !body.is_empty()
        && (width > PREVIEW_COLUMNS || line.chars().count() > max_chars)
    {
        line.clear();
        line.push_str("… ");
        append_source(&mut line, 2, body);
    }
    truncate(line, PREVIEW_COLUMNS)
}

fn append_source(line: &mut String, mut column: usize, text: &str) -> usize {
    let mut chars = line.chars().count();
    for character in text.chars() {
        if column > PREVIEW_COLUMNS || chars > PREVIEW_COLUMNS * PREVIEW_CHARS_PER_COLUMN {
            break;
        }
        chars += 1;
        if character == '\t' {
            let width = TAB_WIDTH - (column % TAB_WIDTH);
            line.extend(std::iter::repeat_n(' ', width));
            chars += width - 1;
            column += width;
        } else if is_control(character) {
            line.push('\u{fffd}');
            column += 1;
        } else {
            line.push(character);
            column += columns(character);
        }
    }
    column
}

const TAB_WIDTH: usize = 8;

fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    let mut pending_space = false;
    for character in text.chars() {
        if matches!(character, ' ' | '\t' | '\r' | '\n' | '\u{c}') {
            pending_space = !folded.is_empty();
            continue;
        }
        if pending_space {
            folded.push(' ');
            pending_space = false;
        }
        folded.push(if is_control(character) {
            '\u{fffd}'
        } else {
            character
        });
    }
    folded
}

fn is_control(character: char) -> bool {
    matches!(
        character,
        '\u{0}'..='\u{1f}'
            | '\u{7f}'..='\u{9f}'
            | '\u{61c}'
            | '\u{200e}'..='\u{200f}'
            | '\u{2028}'..='\u{2029}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}'
    )
}

fn columns(character: char) -> usize {
    UnicodeWidthChar::width(character).unwrap_or(0)
}

const PREVIEW_CHARS_PER_COLUMN: usize = 4;

fn truncate(text: String, max_columns: usize) -> String {
    let max_chars = max_columns.saturating_mul(PREVIEW_CHARS_PER_COLUMN);
    if text.chars().map(columns).sum::<usize>() <= max_columns && text.chars().count() <= max_chars
    {
        return text;
    }
    let column_budget = max_columns.saturating_sub(1);
    let char_budget = max_chars.saturating_sub(1);
    let mut cut = String::with_capacity(text.len());
    let mut width = 0usize;
    for (taken, character) in text.chars().enumerate() {
        if taken >= char_budget {
            break;
        }
        width += columns(character);
        if width > column_budget {
            break;
        }
        cut.push(character);
    }
    cut.push('\u{2026}');
    cut
}

fn preview_suffix(source: &[u8], span: ByteSpan, options: &RenderOptions) -> String {
    if !options.preview {
        return String::new();
    }
    let text = preview(source, span, PREVIEW_COLUMNS);
    if text.is_empty() {
        return String::new();
    }
    format!(
        ": {}{text}{}",
        color("\x1b[2m", options.presentation.color),
        color("\x1b[0m", options.presentation.color)
    )
}

pub type Stdout = BufWriter<io::StdoutLock<'static>>;

pub fn stdout() -> Stdout {
    BufWriter::new(io::stdout().lock())
}

#[derive(Debug)]
pub struct OutputPipeClosed;

impl std::fmt::Display for OutputPipeClosed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the reader of standard output closed the pipe")
    }
}

impl std::error::Error for OutputPipeClosed {}

pub fn finish(writer: &mut impl Write) -> Result<()> {
    wrote(writer.flush())
}

pub fn wrote(result: io::Result<()>) -> Result<()> {
    result.map_err(output_failure)
}

fn output_failure(error: io::Error) -> anyhow::Error {
    if error.kind() == io::ErrorKind::BrokenPipe {
        return anyhow::Error::new(OutputPipeClosed);
    }
    anyhow::Error::new(error).context("cannot write standard output")
}

pub fn note(
    writer: &mut impl Write,
    verbosity: Verbosity,
    detail: Detail,
    line: &str,
) -> Result<()> {
    if !verbosity.shows(detail) {
        return Ok(());
    }
    match writeln!(writer, "{line}") {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            Err(anyhow::Error::new(error).context("cannot write standard error"))
        }
        _ => Ok(()),
    }
}

fn write_error(error: serde_json::Error) -> anyhow::Error {
    output_failure(io::Error::from(error))
}

pub fn render(
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
) -> Result<()> {
    render_explained(files, skipped, options, &Explanations::new())
}

pub fn render_explained(
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
    explanations: &Explanations,
) -> Result<()> {
    let mut output = stdout();
    match options.format {
        OutputFormat::Human => render_human(&mut output, files, skipped, options, explanations),
        OutputFormat::Review => render_review(&mut output, files, skipped, options, explanations),
        OutputFormat::Json => render_json(&mut output, files, skipped, options, explanations),
        OutputFormat::Jsonl => {
            render_jsonl(&mut output, files, skipped, options.json, explanations)
        }
        OutputFormat::Sarif => render_sarif(&mut output, files, skipped, options.operation),
        OutputFormat::Github => render_github(&mut output, files, skipped, options),
        OutputFormat::Agent => render_agent(&mut output, files, skipped, options, explanations),
    }?;
    finish(&mut output)
}

fn busiest(groups: &[crate::advice::Group]) -> Option<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0usize;
    for group in groups {
        for item in &group.items {
            *counts
                .entry(sanitize_path(&item.path.to_string_lossy()))
                .or_default() += item.comments;
            total += item.comments;
        }
    }
    let (path, count) = counts
        .into_iter()
        .max_by(|left, right| left.1.cmp(&right.1).then(right.0.cmp(&left.0)))?;
    (count * 20 >= total).then_some((path, count))
}

fn found_at<'a>(
    files: &'a [ProcessedFile],
    item: &crate::advice::Item,
) -> Option<(&'a ProcessedFile, &'a Comment)> {
    let file = files.iter().find(|file| file.path == item.path)?;
    let comment = file
        .result
        .report
        .comments
        .iter()
        .find(|comment| comment.span.start == item.start)?;
    Some((file, comment))
}

const FINDINGS_SHOWN_IN_FULL: usize = 20;

const FINDINGS_PER_SUMMARISED_GROUP: usize = 2;

const FILES_PER_SUMMARISED_GROUP: usize = 5;

fn concentration_of(group: &crate::advice::Group) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for item in &group.items {
        *counts
            .entry(sanitize_path(&item.path.to_string_lossy()))
            .or_default() += item.comments;
    }
    let mut rows: Vec<(String, usize)> = counts.into_iter().collect();
    rows.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    rows
}

pub(crate) fn written_span(map: &SourceMap, span: ByteSpan) -> ByteSpan {
    let offset = |at| {
        map.original_to_output(at)
            .expect("reported spans lie within the input")
    };
    ByteSpan::new(offset(span.start), offset(span.end))
}

fn render_fixed_spans(
    output: &mut impl Write,
    items: &[(&ProcessedFile, ByteSpan)],
    options: &RenderOptions,
) -> Result<()> {
    let paint = options.presentation.color;
    let blue = color("\x1b[38;5;75m", paint);
    let dim = color("\x1b[2m", paint);
    let reset = color("\x1b[0m", paint);
    for group in items.chunk_by(|a, b| std::ptr::eq(a.0, b.0)) {
        let file = group[0].0;
        let source = file.result.output();
        let map = SourceMap::from_edits(file.source.len(), &file.result.edits);
        let index = LineIndex::new(source);
        let path = display_path(&file.path, options.presentation.hyperlinks);
        for (_, original) in group {
            let span = written_span(&map, *original);
            let (line, _) = index.line_column(span.start);
            wrote(writeln!(
                output,
                "    {blue}{path}:{line}{reset}  {dim}{}{reset}",
                preview(source, span, PREVIEW_COLUMNS)
            ))?;
        }
    }
    Ok(())
}

fn render_fixed(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
) -> Result<()> {
    let paint = options.presentation.color;
    let (dim, bold, reset) = (
        color("\x1b[2m", paint),
        color("\x1b[1m", paint),
        color("\x1b[0m", paint),
    );
    let (green, yellow) = (
        color("\x1b[38;5;114m", paint),
        color("\x1b[38;5;179m", paint),
    );
    let summary = Summary::compute(files, skipped, options.operation);
    let changed = files.iter().filter(|file| file.result.changed()).count();
    let (headline, preposition) = if options.operation.removes() {
        (
            format!(
                "{} removed",
                comments(files.iter().map(removed_count).sum(), "")
            ),
            "from",
        )
    } else {
        (
            format!(
                "{} rewritten",
                plural(
                    files.iter().map(rewritten_count).sum(),
                    summary.rewritten_noun()
                )
            ),
            "in",
        )
    };
    let summaries: Vec<_> = files
        .iter()
        .flat_map(|file| {
            file.result
                .report
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.is_rust_summary())
                .map(move |diagnostic| (file, diagnostic.span))
        })
        .collect();
    let status = if !summaries.is_empty() {
        format!("{yellow}REVIEW{reset}")
    } else if options.denied_skips > 0 {
        format!("{yellow}INCOMPLETE{reset}")
    } else {
        format!("{green}OK{reset}")
    };
    wrote(writeln!(output))?;
    wrote(writeln!(
        output,
        "  {status}  {bold}{headline}{reset}{dim} {preposition} {} · {}{reset}",
        plural(changed, "file"),
        scanned_clause(files.len(), skipped.len()),
    ))?;
    if !summaries.is_empty() {
        wrote(writeln!(output))?;
        let instruction = crate::advice::Decision::RustSummary.instruction(options.operation);
        wrote(writeln!(
            output,
            "  {bold}{yellow}DECIDE{reset}  {instruction}"
        ))?;
        render_fixed_spans(output, &summaries, options)?;
    }
    if !options.operation.removes() {
        let left: Vec<(&ProcessedFile, ByteSpan)> = files
            .iter()
            .flat_map(|file| {
                file.result
                    .report
                    .comments
                    .iter()
                    .filter(|comment| comment.action().removes())
                    .map(move |comment| (file, comment.span))
            })
            .collect();
        if !left.is_empty() {
            wrote(writeln!(output))?;
            wrote(writeln!(
                output,
                "  {bold}{yellow}DECIDE{reset}  {}{dim}, left for you{reset}",
                comments(left.len(), "")
            ))?;
            render_fixed_spans(output, &left, options)?;
        }
    }
    let kept: Vec<(&ProcessedFile, ByteSpan)> = files
        .iter()
        .flat_map(|file| {
            let report = &file.result.report;
            report
                .comments
                .iter()
                .filter(|comment| {
                    !reported(comment)
                        && !covered_by_a_run(report, comment)
                        && !has_summary_decision(report, comment)
                })
                .map(move |comment| (file, comment.span))
        })
        .collect();
    if !kept.is_empty() {
        wrote(writeln!(output))?;
        wrote(writeln!(
            output,
            "  {bold}{green}KEPT{reset}    {}{dim}, still in the files{reset}",
            comments(kept.len(), "")
        ))?;
        render_fixed_spans(output, &kept, options)?;
    }
    wrote(writeln!(output))?;
    write_commentary(output, files, skipped, options)
}

fn render_review(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
    explanations: &Explanations,
) -> Result<()> {
    if matches!(options.operation, Operation::Diff(_)) {
        return render_human(output, files, skipped, options, explanations);
    }
    if options.operation.writes() && options.applied {
        return render_fixed(output, files, skipped, options);
    }
    let paint = options.presentation.color;
    let (dim, bold, reset) = (
        color("\x1b[2m", paint),
        color("\x1b[1m", paint),
        color("\x1b[0m", paint),
    );
    let (red, green, yellow, blue, cyan) = (
        color("\x1b[38;5;203m", paint),
        color("\x1b[38;5;114m", paint),
        color("\x1b[38;5;179m", paint),
        color("\x1b[38;5;75m", paint),
        color("\x1b[38;5;80m", paint),
    );
    let groups = crate::advice::plan(files, options);
    let removable: usize = groups
        .iter()
        .filter(|group| group.decision.removes())
        .map(crate::advice::Group::comments)
        .sum();
    let summaries = groups
        .iter()
        .find(|group| matches!(group.decision, crate::advice::Decision::RustSummary))
        .map_or(0, crate::advice::Group::comments);
    let kept: usize = files
        .iter()
        .map(|file| {
            file.result
                .report
                .comments
                .iter()
                .filter(|comment| {
                    !reported(comment) && !has_summary_decision(&file.result.report, comment)
                })
                .count()
        })
        .sum();
    let touched = groups
        .iter()
        .flat_map(|group| &group.items)
        .map(|item| item.path.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .len();

    let restyled: usize = files.iter().map(rewritable_count).sum();
    let restyled_noun = if files.iter().any(|file| rewritable_paragraphs(file) > 0) {
        "paragraph"
    } else {
        "comment"
    };
    let mark = if removable > 0 {
        format!("{red}NO{reset}")
    } else if summaries > 0 {
        format!("{yellow}REVIEW{reset}")
    } else if restyled > 0 {
        format!("{blue}TIDY{reset}")
    } else if options.denied_skips > 0 {
        format!("{yellow}INCOMPLETE{reset}")
    } else {
        format!("{green}OK{reset}")
    };
    wrote(writeln!(output))?;
    wrote(writeln!(
        output,
        "  {mark}  {bold}{}{reset}{dim} in {} · {} · policy {}{reset}",
        if summaries == 0 {
            headline_count(removable, restyled, restyled_noun)
        } else {
            plural(removable + summaries + restyled, "finding")
        },
        plural(
            touched.max(
                files
                    .iter()
                    .filter(|file| rewritable_count(file) > 0)
                    .count()
            ),
            "file"
        ),
        scanned_clause(files.len(), skipped.len()),
        options.policy,
    ))?;

    let findings: usize = groups.iter().map(|group| group.items.len()).sum();
    let summarise = findings > FINDINGS_SHOWN_IN_FULL;
    for group in &groups {
        let instruction = group.decision.instruction(options.operation);
        let restyle = matches!(group.decision, crate::advice::Decision::Restyle { .. });
        let count = if restyle {
            plural(group.comments(), restyled_noun)
        } else {
            comments(group.comments(), "")
        };
        let marker = if restyle {
            format!("{blue}TIDY{reset}  ")
        } else {
            format!("{yellow}DECIDE{reset}")
        };
        wrote(writeln!(output))?;
        wrote(writeln!(
            output,
            "  {bold}{marker}{reset}  {bold}{instruction}{reset}{dim}{}{count}{reset}",
            " ".repeat(
                58usize
                    .saturating_sub(instruction.chars().count() + count.chars().count())
                    .max(2)
            )
        ))?;
        if summarise {
            let rows = concentration_of(group);
            for (path, count) in rows.iter().take(FILES_PER_SUMMARISED_GROUP) {
                wrote(writeln!(
                    output,
                    "    {blue}{path}{reset}{dim}{}{count}{reset}",
                    " ".repeat(
                        60usize
                            .saturating_sub(path.chars().count() + count.to_string().len())
                            .max(2)
                    )
                ))?;
            }
            if rows.len() > FILES_PER_SUMMARISED_GROUP {
                wrote(writeln!(
                    output,
                    "    {dim}… and {} more{reset}",
                    plural(rows.len() - FILES_PER_SUMMARISED_GROUP, "file")
                ))?;
            }
        }
        let shown = if summarise {
            FINDINGS_PER_SUMMARISED_GROUP
        } else {
            group.items.len()
        };
        for item in group.items.iter().take(shown) {
            let span = if item.first_line == item.last_line {
                item.first_line.to_string()
            } else {
                format!("{}-{}", item.first_line, item.last_line)
            };
            wrote(writeln!(
                output,
                "    {blue}{}:{span}{reset}",
                display_path(&item.path, options.presentation.hyperlinks)
            ))?;
            for line in &item.old {
                wrote(writeln!(
                    output,
                    "      {red}-{reset} {dim}{}{reset}",
                    line.trim_end()
                ))?;
            }
            for line in &item.new {
                wrote(writeln!(
                    output,
                    "      {green}+{reset} {}",
                    line.trim_end()
                ))?;
            }
            if let Some(subject) = &item.subject {
                wrote(writeln!(
                    output,
                    "        {dim}{}{reset}",
                    subject.trim_end()
                ))?;
            }
            if let Some((file, comment)) = found_at(files, item) {
                let explainer = explanations.get(&file.path).map(Explainer::new);
                if let Some(explainer) = explainer.as_ref() {
                    wrote(writeln!(
                        output,
                        "        {dim}{}{reset}",
                        explanation_line(file, comment, explainer, options).trim_start()
                    ))?;
                }
            }
        }
        if let Some(route) = group.keep_route() {
            let mut rows = route.lines();
            if let Some(first) = rows.next() {
                wrote(writeln!(
                    output,
                    "    {dim}or keep them{reset}  {cyan}{first}{reset}"
                ))?;
            }
            for row in rows {
                wrote(writeln!(output, "                  {cyan}{row}{reset}"))?;
            }
        }
    }

    if kept > 0 {
        wrote(writeln!(output))?;
        if options.explain {
            wrote(writeln!(
                output,
                "  {bold}{green}ALLOWED{reset} {dim}{} this run did not report{reset}",
                comments(kept, "")
            ))?;
            for file in files {
                let explainer = explanations.get(&file.path).map(Explainer::new);
                let index = LineIndex::new(&file.source);
                for comment in file.result.report.comments.iter().filter(|comment| {
                    !reported(comment) && !has_summary_decision(&file.result.report, comment)
                }) {
                    let (line, _) = index.line_column(comment.span.start);
                    wrote(writeln!(
                        output,
                        "    {blue}{}:{line}{reset}  {dim}{}{reset}",
                        display_path(&file.path, options.presentation.hyperlinks),
                        preview(&file.source, comment.span, PREVIEW_COLUMNS)
                    ))?;
                    if let Some(explainer) = explainer.as_ref() {
                        wrote(writeln!(
                            output,
                            "      {dim}{}{reset}",
                            explanation_line(file, comment, explainer, options).trim_start()
                        ))?;
                    }
                }
            }
        } else {
            wrote(writeln!(
                output,
                "  {bold}{green}ALLOWED{reset} {dim}{} this run did not report; \
                 `--explain` names the rule that kept each{reset}",
                comments(kept, "")
            ))?;
        }
    }
    if removable > 0 && !options.operation.removes() {
        wrote(writeln!(output))?;
        wrote(writeln!(output, "  {dim}{}{reset}", "─".repeat(70)))?;
        if summarise && let Some((path, count)) = busiest(&groups) {
            wrote(writeln!(
                output,
                "   {bold}Start with {path}{reset}{dim}   {} to review{reset}",
                comments(count, "")
            ))?;
        }
        let count = plural(removable, "removal candidate");
        wrote(writeln!(
            output,
            "   {bold}Review {count}{reset}{dim} before applying changes.{reset}"
        ))?;
    }
    wrote(writeln!(output))?;
    write_commentary(output, files, skipped, options)
}

pub(crate) fn human_diagnostic(
    path: &Path,
    diagnostic: &Diagnostic,
    (line, column): (usize, usize),
    presentation: &Presentation,
) -> String {
    format!(
        "{}:{line}:{column}: {}{}[{}]{}: {}",
        display_path(path, presentation.hyperlinks),
        color("\x1b[31m", presentation.color),
        diagnostic.severity,
        sanitize_message(&diagnostic.code),
        color("\x1b[0m", presentation.color),
        sanitize_message(&diagnostic.message)
    )
}

fn render_human(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
    explanations: &Explanations,
) -> Result<()> {
    let operation = options.operation;
    let presentation = options.presentation;
    for file in files {
        if matches!(operation, Operation::Diff(_)) && file.result.changed() {
            wrote(output.write_all(&unified_diff(
                &file.path,
                &file.source,
                file.result.output(),
            )))?;
            if !operation.is_tidy_preview() || file.result.report.diagnostics.is_empty() {
                continue;
            }
        }
        let reports_comments = match operation {
            Operation::Scan => !file.result.report.comments.is_empty(),
            Operation::Fix(_) | Operation::Diff(Writes::RewritesOnly) => false,
            Operation::Check | Operation::Diff(_) if options.explain => {
                !file.result.report.comments.is_empty()
            }
            Operation::Check | Operation::Diff(_) => {
                file.result.report.comments.iter().any(reported)
                    || !file.result.report.runs.is_empty()
            }
        };
        let diagnostics = &file.result.report.diagnostics;
        let applied = (options.applied && file.result.changed() && !diagnostics.is_empty())
            .then(|| SourceMap::from_edits(file.source.len(), &file.result.edits));
        let lines = (!diagnostics.is_empty() || reports_comments).then(|| {
            LineIndex::new(if applied.is_some() {
                file.result.output()
            } else {
                &file.source
            })
        });
        for diagnostic in diagnostics {
            let at = applied
                .as_ref()
                .and_then(|map| map.original_to_output(diagnostic.span.start))
                .unwrap_or(diagnostic.span.start);
            let (line, column) = lines
                .as_ref()
                .expect("a diagnostic requested a line index")
                .line_column(at);
            let message = human_diagnostic(&file.path, diagnostic, (line, column), &presentation);
            if operation.is_tidy_preview() {
                writeln!(io::stderr().lock(), "{message}")?;
            } else {
                wrote(writeln!(output, "{message}"))?;
            }
        }
        let explainer = options
            .explain
            .then(|| explanations.get(&file.path))
            .flatten()
            .map(Explainer::new);
        let explainer = explainer.as_ref();
        if operation == Operation::Scan {
            for comment in &file.result.report.comments {
                let (line, column) = lines
                    .as_ref()
                    .expect("a scan listing requested a line index")
                    .line_column(comment.span.start);
                wrote(writeln!(
                    output,
                    "{}:{line}:{column}: {} {} {}..{}{}",
                    display_path(&file.path, presentation.hyperlinks),
                    comment.kind,
                    comment.disposition(),
                    comment.span.start,
                    comment.span.end,
                    preview_suffix(&file.source, comment.span, options)
                ))?;
                write_explanation(output, file, comment, explainer, options)?;
            }
        } else if operation.writes() {
            if options.applied && file.result.changed() {
                let done = if operation.removes() {
                    format!("removed {}", comments(removed_count(file), ""))
                } else {
                    format!("rewrote {}", comments(rewritten_count(file), ""))
                };
                wrote(writeln!(
                    output,
                    "fixed {}: {done}",
                    display_path(&file.path, presentation.hyperlinks),
                ))?;
            }
        } else if reports_comments {
            for comment in &file.result.report.comments {
                let action = comment.disposition().action();
                if !options.explain && !reported(comment) {
                    continue;
                }
                let (line, column) = lines
                    .as_ref()
                    .expect("a finding requested a line index")
                    .line_column(comment.span.start);
                let (escape, label) = match action {
                    Action::Remove => ("\x1b[33m", removable_label(comment.kind)),
                    Action::Rewrite => ("\x1b[34m", rewritten_prefix(comment.kind)),
                    Action::Keep => ("\x1b[32m", kept_prefix(comment.kind)),
                };
                wrote(writeln!(
                    output,
                    "{}:{line}:{column}: {}{label}{}{}",
                    display_path(&file.path, presentation.hyperlinks),
                    color(escape, presentation.color),
                    color("\x1b[0m", presentation.color),
                    preview_suffix(&file.source, comment.span, options)
                ))?;
                write_explanation(output, file, comment, explainer, options)?;
            }
            for run in &file.result.report.runs {
                let (line, column) = lines
                    .as_ref()
                    .expect("a finding requested a line index")
                    .line_column(run.span.start);
                let what = match run.origin {
                    ProseOrigin::Comments => "rewritten comment paragraph",
                    ProseOrigin::Document => "rewritten paragraph",
                };
                wrote(writeln!(
                    output,
                    "{}:{line}:{column}: {}{what}{}{}",
                    display_path(&file.path, presentation.hyperlinks),
                    color("[34m", presentation.color),
                    color("[0m", presentation.color),
                    preview_suffix(&file.source, run.span, options)
                ))?;
                if options.explain {
                    wrote(writeln!(output, "    rewritten: {}", run.rule.detail()))?;
                }
            }
        }
    }
    write_commentary(output, files, skipped, options)
}

fn write_commentary(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
) -> Result<()> {
    let operation = options.operation;
    let presentation = options.presentation;
    let verbose = options.verbosity.shows(Detail::Verbose);
    let skips = skip_lines(skipped, presentation, options.verbosity);
    if !matches!(operation, Operation::Diff(_)) {
        for line in &skips {
            wrote(writeln!(output, "{line}"))?;
        }
    }
    finish(output)?;
    let stderr = io::stderr();
    let mut report = stderr.lock();
    if operation.is_tidy_preview() || (matches!(operation, Operation::Diff(_)) && options.dry_run) {
        let visibility = options.verbosity.at_least_normal();
        for line in &skips {
            note(&mut report, visibility, Detail::Normal, line)?;
        }
    }
    let summary = Summary::compute(files, skipped, operation);
    let folded = !verbose && skipped.iter().any(|item| !item.error && !item.explicit);
    if !operation.is_tidy_preview()
        && let Some(line) = kind_breakdown(files, options)
    {
        note(&mut report, options.verbosity, Detail::Verbose, &line)?;
    }
    note(
        &mut report,
        options.verbosity,
        Detail::Normal,
        &summary_report(&summary, options, folded),
    )?;
    if !operation.is_tidy_preview() {
        for line in concentration(files, options) {
            note(&mut report, options.verbosity, Detail::Normal, &line)?;
        }
    }
    if !operation.is_tidy_preview() && options.policy == Policy::All {
        for (protection, adjective) in [
            (PROTECTED_PREAMBLE, "protected preamble"),
            (LOAD_BEARING, "load-bearing"),
        ] {
            let protected = kept_for(files, protection);
            if protected > 0 {
                let pronoun = if protected == 1 { "it" } else { "them" };
                note(
                    &mut report,
                    options.verbosity,
                    Detail::Normal,
                    &format!(
                        "{} kept; add --force-protected to remove {pronoun}.",
                        comments(protected, adjective)
                    ),
                )?;
            }
        }
    }
    if summary.invalid_files > 0 && !options.force_invalid {
        let (verb, pronoun) = if summary.invalid_files == 1 {
            ("has", "it")
        } else {
            ("have", "them")
        };
        note(
            &mut report,
            options.verbosity,
            Detail::Normal,
            &format!(
                "{} {verb} invalid syntax; nothing was written for {pronoun} \
                 (use --force-invalid to apply known-safe edits).",
                plural(summary.invalid_files, "file")
            ),
        )?;
    }
    Ok(())
}

pub(crate) fn skip_is_visible(item: &SkippedFile, verbosity: Verbosity) -> bool {
    item.error
        || (verbosity.shows(Detail::Normal) && (item.explicit || verbosity.shows(Detail::Verbose)))
}

pub(crate) fn skip_lines(
    skipped: &[SkippedFile],
    presentation: Presentation,
    verbosity: Verbosity,
) -> Vec<String> {
    skipped
        .iter()
        .filter(|item| skip_is_visible(item, verbosity))
        .map(|item| {
            format!(
                "{}: {}: {}",
                display_path(&item.path, presentation.hyperlinks),
                if item.error { "error" } else { "skipped" },
                sanitize_message(&item.reason)
            )
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct InteractiveOutcome {
    pub removed: usize,
    pub reviewed: usize,
    pub offered: usize,
    pub changed: usize,
    pub scanned: usize,
}

pub(crate) fn interactive_summary(outcome: InteractiveOutcome) -> String {
    if outcome.offered == 0 {
        return format!("Nothing to fix in {}.", plural(outcome.scanned, "file"));
    }
    let unreviewed = outcome.offered.saturating_sub(outcome.reviewed);
    let tail = if unreviewed == 0 {
        String::new()
    } else {
        format!(" ({} not reviewed)", comments(unreviewed, ""))
    };
    format!(
        "Removed {} of {} in {}{tail} ({} scanned).",
        outcome.removed,
        comments(outcome.reviewed, ""),
        plural(outcome.changed, "file"),
        plural(outcome.scanned, "file")
    )
}

const TOP_FILES: usize = 5;

const CONCENTRATION_THRESHOLD: usize = 10;

fn concentration(files: &[ProcessedFile], options: &RenderOptions) -> Vec<String> {
    let mut per_file: Vec<(&Path, usize)> = Vec::new();
    let mut kinds = [0usize; CommentKind::ALL.len()];
    let mut total = 0usize;
    for file in files {
        let mut count = 0usize;
        for comment in &file.result.report.comments {
            if comment.action().removes() {
                count += 1;
                let slot = CommentKind::ALL
                    .iter()
                    .position(|kind| *kind == comment.kind)
                    .expect("CommentKind::ALL lists every kind");
                kinds[slot] += 1;
            }
        }
        if count > 0 {
            per_file.push((file.path.as_path(), count));
            total += count;
        }
    }
    if total < CONCENTRATION_THRESHOLD {
        return Vec::new();
    }

    let mut lines = Vec::new();
    per_file.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(right.0)));
    let named = per_file.len().min(TOP_FILES);
    lines.push(format!(
        "where they are: {}{}",
        per_file
            .iter()
            .take(named)
            .map(|(path, count)| format!("{} {count}", sanitize_path(&path.to_string_lossy())))
            .collect::<Vec<_>>()
            .join(", "),
        if per_file.len() > named {
            format!(", and {} more files", per_file.len() - named)
        } else {
            String::new()
        }
    ));

    let present: Vec<CommentKind> = CommentKind::ALL
        .into_iter()
        .enumerate()
        .filter(|(slot, _)| kinds[*slot] > 0)
        .map(|(_, kind)| kind)
        .collect();
    if !options.operation.removes()
        && let Some(advice) = advice_for(&present, options.policy)
    {
        lines.push(advice);
    }
    lines
}

fn advice_for(present: &[CommentKind], current: Policy) -> Option<String> {
    if let Some(policy) = Policy::strongest_keeping(present)
        && policy != current
    {
        return Some(format!(
            "every one of these is a kind `--policy {policy}` keeps"
        ));
    }
    None
}

pub(crate) fn review_summaries(count: usize) -> String {
    let decisions = match count {
        1 => "1 Rust summary".to_owned(),
        n => format!("{n} Rust summaries"),
    };
    format!("Review {decisions} before wrapping.")
}

fn summary_report(summary: &Summary, options: &RenderOptions, folded: bool) -> String {
    let skips = skip_clause(summary, folded);
    let nothing = nothing_to(options);
    let mut report = if summary.files_scanned > 0 {
        format!("{}{skips}", summary_line(summary, options))
    } else if !skips.is_empty() {
        format!("Nothing to {nothing}:{skips}")
    } else if summary.named_skips > 0 {
        format!("Nothing to {nothing}.")
    } else {
        summary_line(summary, options)
    };
    if summary.summary_decisions > 0 {
        report.push(' ');
        report.push_str(&review_summaries(summary.summary_decisions));
    }
    if summary.io_errors > 0 {
        report.push_str(&format!(" {}.", plural(summary.io_errors, "I/O error")));
    }
    report
}

fn nothing_to(options: &RenderOptions) -> &'static str {
    match options.operation {
        Operation::Check => "check",
        Operation::Fix(Writes::Everything) => "fix",
        Operation::Fix(Writes::RewritesOnly) => "tidy",
        Operation::Diff(Writes::Everything) if options.dry_run => "fix",
        Operation::Diff(Writes::RewritesOnly) => "tidy",
        Operation::Diff(_) => "diff",
        Operation::Scan => "scan",
    }
}

fn headline_count(removable: usize, restyled: usize, noun: &str) -> String {
    if removable == 0 || noun == "comment" {
        return plural(removable + restyled, noun);
    }
    format!(
        "{} and {}",
        comments(removable, "removable"),
        plural(restyled, noun)
    )
}

fn summary_line(summary: &Summary, options: &RenderOptions) -> String {
    let scanned = plural(summary.files_scanned, "file");
    let files = plural(summary.files_with_edits, "file");
    let found = || {
        if summary.rewritten() == 0 {
            return format!(
                "Found {} in {files} ({scanned} scanned).",
                comments(summary.removable_comments, "removable"),
            );
        }
        if summary.removable_comments == 0 {
            return format!(
                "Found {} to rewrite in {files} ({scanned} scanned).",
                plural(summary.rewritten(), summary.rewritten_noun()),
            );
        }
        format!(
            "Found {} and {} to rewrite in {files} ({scanned} scanned).",
            comments(summary.removable_comments, "removable"),
            summary.rewritten(),
        )
    };
    match options.operation {
        Operation::Diff(Writes::RewritesOnly) => {
            if summary.files_changed == 0 {
                return format!("Nothing to tidy in {scanned}.");
            }
            format!(
                "Would rewrite comments in {}.",
                plural(summary.files_changed, "file")
            )
        }
        Operation::Diff(Writes::Everything) if options.dry_run => {
            if summary.findings() == 0 {
                return format!("Nothing to fix in {scanned}.");
            }
            if summary.rewritten() == 0 {
                return format!(
                    "Would remove {} in {files}. Rerun without --dry-run to apply.",
                    comments(summary.removable_comments, ""),
                );
            }
            format!(
                "Would change {} in {files}. Rerun without --dry-run to apply.",
                comments(summary.findings(), ""),
            )
        }
        Operation::Check | Operation::Diff(_) => {
            if summary.findings() == 0 {
                return format!("No removable comments in {scanned}.");
            }
            let next = if matches!(options.operation, Operation::Diff(_)) {
                "apply the patch"
            } else if summary.removable_comments == 0 {
                "apply the rewrites"
            } else if summary.rewritten() > 0 {
                "apply the removals and rewrites"
            } else if summary.findings() == 1 {
                "remove it"
            } else {
                "remove them"
            };
            let guidance = match options.command_args.as_deref() {
                Some([]) => format!("Run `ocomment fix` to {next}."),
                Some(_) => format!("Use `fix` with the same targets and settings to {next}."),
                None => "Review the selected input before editing.".to_owned(),
            };
            format!("{} {guidance}", found())
        }
        Operation::Fix(writes) => {
            if options.applied && summary.files_changed > 0 {
                let head = match writes {
                    Writes::Everything => format!(
                        "Removed {} in {} ({scanned} scanned)",
                        comments(summary.comments_removed, ""),
                        plural(summary.files_changed, "file")
                    ),
                    Writes::RewritesOnly => format!(
                        "Rewrote {} in {} ({scanned} scanned)",
                        plural(summary.rewritten(), summary.rewritten_noun()),
                        plural(summary.files_changed, "file")
                    ),
                };
                if summary.forced_files > 0 {
                    return format!(
                        "{head}; {} written from a scan that failed, edited only outside what the failure covers and re-scanned by nothing.",
                        plural(summary.forced_files, "file")
                    );
                }
                if writes == Writes::RewritesOnly && summary.removable_comments > 0 {
                    return format!(
                        "{head}. {} left to review. Repeat `check` with the same targets and settings to see them.",
                        comments(summary.removable_comments, "removable")
                    );
                }
                if summary.summary_decisions > 0 {
                    return format!("{head}.");
                }
                format!("{head}; each re-scanned clean and idempotent before writing.")
            } else if summary.findings() == 0 {
                format!("Nothing to {} in {scanned}.", nothing_to(options))
            } else {
                found()
            }
        }
        Operation::Scan if summary.rewritten() == 0 => format!(
            "Scanned {scanned}: {} ({} removable, {} kept).",
            comments(summary.removable_comments + summary.kept_comments, ""),
            summary.removable_comments,
            summary.kept_comments
        ),
        Operation::Scan => format!(
            "Scanned {scanned}: {} ({} removable, {} to rewrite, {} kept).",
            comments(summary.findings() + summary.kept_comments, ""),
            summary.removable_comments,
            summary.rewritten(),
            summary.kept_comments
        ),
    }
}

fn skip_clause(summary: &Summary, folded: bool) -> String {
    let total = summary.skipped_files();
    if total == 0 {
        return String::new();
    }
    let reasons: Vec<_> = summary
        .skipped_by_reason
        .iter()
        .map(|(label, count)| format!("{label}: {count}"))
        .collect();
    let hint = if folded { "; use -v to list" } else { "" };
    format!(
        " {} skipped ({}{hint}).",
        plural(total, "file"),
        reasons.join(", ")
    )
}

fn kind_breakdown(files: &[ProcessedFile], options: &RenderOptions) -> Option<String> {
    let verb = if options.operation.removes() && options.applied {
        "removed"
    } else {
        "removable"
    };
    let mut removable = [0usize; CommentKind::ALL.len()];
    let mut kept = [0usize; CommentKind::ALL.len()];
    for file in files {
        for comment in &file.result.report.comments {
            let slot = CommentKind::ALL
                .iter()
                .position(|kind| *kind == comment.kind)
                .expect("CommentKind::ALL lists every kind");
            if comment.action().removes() {
                removable[slot] += 1;
            } else {
                kept[slot] += 1;
            }
        }
    }
    let mut parts = Vec::new();
    for (slot, kind) in CommentKind::ALL.into_iter().enumerate() {
        if removable[slot] > 0 {
            parts.push(format!("{kind} {} {verb}", removable[slot]));
        }
        if kept[slot] > 0 {
            parts.push(format!("{kind} {} kept", kept[slot]));
        }
    }
    (!parts.is_empty()).then(|| format!("kinds: {}", parts.join(", ")))
}

pub(crate) fn color(code: &'static str, enabled: bool) -> &'static str {
    if enabled { code } else { "" }
}

fn display_path(path: &Path, hyperlinks: bool) -> String {
    let display = sanitize_path(&path.display().to_string());
    if !hyperlinks {
        return display;
    }
    let absolute = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    #[cfg(unix)]
    let target = {
        use std::os::unix::ffi::OsStrExt;
        percent_encode(absolute.as_os_str().as_bytes())
    };
    #[cfg(not(unix))]
    let target = percent_encode(absolute.to_string_lossy().as_bytes());
    format!("\x1b]8;;file://{target}\x1b\\{display}\x1b]8;;\x1b\\")
}

const PATH_ESCAPES: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~')
    .remove(b'/');

fn percent_encode(path: impl AsRef<[u8]>) -> String {
    percent_encoding::percent_encode(path.as_ref(), PATH_ESCAPES).to_string()
}

fn push_percent_encoded(output: &mut String, byte: u8) {
    output.push_str(percent_encoding::percent_encode_byte(byte));
}

fn render_json(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
    explanations: &Explanations,
) -> Result<()> {
    #[derive(Serialize)]
    struct Document<'a> {
        version: u8,
        files: JsonFiles<'a>,
        skipped: JsonSkipped<'a>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        decisions: Vec<JsonDecision>,
    }
    serde_json::to_writer_pretty(
        &mut *output,
        &Document {
            version: 1,
            files: JsonFiles(files, options.json, explanations),
            skipped: JsonSkipped(skipped),
            decisions: json_decisions(files, options),
        },
    )
    .map_err(write_error)?;
    wrote(writeln!(output))?;
    Ok(())
}

#[derive(Serialize)]
struct JsonDecision {
    decision: &'static str,
    instruction: String,
    comments: usize,
    findings: Vec<JsonFinding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep_instead: Option<JsonKeep>,
}

#[derive(Serialize)]
struct JsonFinding {
    path: String,
    span: ByteSpan,
    line: usize,
    column: usize,
    end_line: usize,
    old: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    new: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
}

#[derive(Serialize)]
struct JsonKeep {
    file: String,
    add: String,
}

fn json_decisions(files: &[ProcessedFile], options: &RenderOptions) -> Vec<JsonDecision> {
    crate::advice::plan(files, options)
        .into_iter()
        .map(|group| JsonDecision {
            decision: group.decision.name(),
            instruction: group.decision.instruction(options.operation),
            comments: group.comments(),
            keep_instead: group.keep_route().and_then(|add| {
                Some(JsonKeep {
                    file: options.settings_hint()?.to_owned(),
                    add,
                })
            }),
            findings: group
                .items
                .into_iter()
                .map(|item| JsonFinding {
                    path: sanitize_path(&item.path.to_string_lossy()),
                    span: ByteSpan::new(item.start, item.end),
                    line: item.first_line,
                    column: item.column,
                    end_line: item.last_line,
                    old: item.old,
                    new: item.new,
                    subject: item.subject,
                })
                .collect(),
        })
        .collect()
}

struct JsonFiles<'a>(&'a [ProcessedFile], JsonOptions, &'a Explanations);

impl Serialize for JsonFiles<'_> {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut sequence = serializer.serialize_seq(Some(self.0.len()))?;
        for file in self.0 {
            sequence.serialize_element(&json_file(file, &self.1, self.2))?;
        }
        sequence.end()
    }
}

struct JsonSkipped<'a>(&'a [SkippedFile]);

impl Serialize for JsonSkipped<'_> {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        #[derive(Serialize)]
        struct Entry<'a> {
            path: std::borrow::Cow<'a, str>,
            reason: &'a str,
            error: bool,
        }
        let mut sequence = serializer.serialize_seq(Some(self.0.len()))?;
        for item in self.0 {
            sequence.serialize_element(&Entry {
                path: item.path.to_string_lossy(),
                reason: &item.reason,
                error: item.error,
            })?;
        }
        sequence.end()
    }
}

fn render_jsonl(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    json: JsonOptions,
    explanations: &Explanations,
) -> Result<()> {
    for file in files {
        serde_json::to_writer(&mut *output, &json_file(file, &json, explanations))
            .map_err(write_error)?;
        wrote(writeln!(output))?;
    }
    for item in skipped {
        serde_json::to_writer(
            &mut *output,
            &json!({"type": "skip", "path": item.path.to_string_lossy(), "reason": item.reason, "error": item.error}),
        )
        .map_err(write_error)?;
        wrote(writeln!(output))?;
    }
    Ok(())
}

fn json_file<'a>(
    file: &'a ProcessedFile,
    options: &JsonOptions,
    explanations: &'a Explanations,
) -> JsonFile<'a> {
    let explainer = options
        .explain
        .then(|| explanations.get(&file.path))
        .flatten()
        .map(Explainer::new);
    JsonFile {
        path: file.path.to_string_lossy().into_owned(),
        language: file.language,
        read_by: file.read_by.as_json(file.language),
        changed: file.result.changed(),
        report: json_report(
            &file.result.report,
            &file.source,
            file.language,
            options.preview,
            explainer.as_ref(),
        ),
        edits: &file.result.edits,
        source_map: options.source_map.then(|| file.result.source_map()),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct JsonOptions {
    pub preview: bool,
    pub explain: bool,
    pub source_map: bool,
}

const TOOL_INFORMATION_URI: &str = "https://github.com/34dipity/OComment";

const KIND_HELP_URI: &str = "https://github.com/34dipity/OComment#why-was-this-comment-kept";

const SRCROOT: &str = "%SRCROOT%";

const DIAGNOSTIC_DESCRIPTION: &str =
    "A problem OComment met while scanning the file; the message on the result says what it was.";

fn report_path_bytes(path: &Path) -> Vec<u8> {
    #[cfg(unix)]
    let bytes = {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    };
    #[cfg(not(unix))]
    let bytes = path.to_string_lossy().replace('\\', "/").into_bytes();

    let segments: Vec<&[u8]> = bytes
        .split(|byte| *byte == b'/')
        .filter(|segment| *segment != b".")
        .collect();
    if segments.is_empty() {
        return bytes;
    }
    let mut normalized = Vec::with_capacity(bytes.len());
    for (index, segment) in segments.into_iter().enumerate() {
        if index > 0 {
            normalized.push(b'/');
        }
        normalized.extend_from_slice(segment);
    }
    normalized
}

fn report_path(path: &Path) -> String {
    lossless_text(&report_path_bytes(path))
}

fn lossless_text(mut bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    while !bytes.is_empty() {
        match std::str::from_utf8(bytes) {
            Ok(valid) => {
                text.push_str(valid);
                break;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                text.push_str(
                    std::str::from_utf8(&bytes[..valid])
                        .expect("the UTF-8 error identifies a valid prefix"),
                );
                let invalid = error.error_len().unwrap_or(bytes.len() - valid);
                for byte in &bytes[valid..valid + invalid] {
                    push_percent_encoded(&mut text, *byte);
                }
                bytes = &bytes[valid + invalid..];
            }
        }
    }
    text
}

fn sarif_uri(path: &Path) -> String {
    if path == Path::new(STDIN_PATH) {
        return STDIN_PATH.to_owned();
    }
    const SARIF_ESCAPES: &percent_encoding::AsciiSet = &PATH_ESCAPES.remove(b':');
    percent_encoding::percent_encode(&report_path_bytes(path), SARIF_ESCAPES).to_string()
}

fn github_path(path: &Path) -> String {
    let bytes = report_path_bytes(path);
    let mut escaped = String::with_capacity(bytes.len());
    let mut remaining = bytes.as_slice();
    while !remaining.is_empty() {
        match std::str::from_utf8(remaining) {
            Ok(valid) => {
                escaped.push_str(&github_escape(valid));
                break;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                escaped.push_str(&github_escape(
                    std::str::from_utf8(&remaining[..valid])
                        .expect("the UTF-8 error identifies a valid prefix"),
                ));
                let invalid = error.error_len().unwrap_or(remaining.len() - valid);
                for byte in &remaining[valid..valid + invalid] {
                    push_percent_encoded(&mut escaped, *byte);
                }
                remaining = &remaining[valid + invalid..];
            }
        }
    }
    escaped
}

fn artifact_location(path: &Path) -> Value {
    let repository_path = report_path(path);
    let uri = sarif_uri(path);
    if under_source_root(path) {
        let uri = if reads_as_a_drive_letter(&repository_path) {
            format!("./{uri}")
        } else {
            uri
        };
        json!({"uri": uri, "uriBaseId": SRCROOT})
    } else {
        json!({"uri": uri})
    }
}

fn reads_as_a_drive_letter(uri: &str) -> bool {
    let mut head = uri.split('/').next().unwrap_or_default().chars();
    matches!(
        (head.next(), head.next(), head.next()),
        (Some(letter), Some(':'), None) if letter.is_ascii_alphabetic()
    )
}

fn under_source_root(path: &Path) -> bool {
    path != Path::new(STDIN_PATH)
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
        && path
            .components()
            .any(|component| matches!(component, Component::Normal(_)))
}

struct SarifRules {
    entries: Vec<Value>,
    indices: BTreeMap<String, usize>,
}

impl SarifRules {
    fn new() -> Self {
        let mut rules = Self {
            entries: Vec::new(),
            indices: BTreeMap::new(),
        };
        for kind in CommentKind::ALL {
            rules.describe(
                &format!("removable-{kind}"),
                "note",
                &format!("Removable {kind} comment"),
                &format!(
                    "A {kind} comment OComment can remove without changing what the file does."
                ),
                KIND_HELP_URI,
            );
        }
        for rule in StyleRule::ALL {
            for (origin, what) in [
                (ProseOrigin::Comments, "comment paragraph"),
                (ProseOrigin::Document, "paragraph"),
            ] {
                let run = ProseRun {
                    span: ocomment_core::ByteSpan::new(0, 0),
                    origin,
                    rule,
                    replacement: Vec::new(),
                };
                rules.describe(
                    &run_rule_id(&run),
                    "note",
                    &format!("{} {what}", sentence_case(rewrite_label(rule))),
                    &format!(
                        "A {what} OComment would write differently: {}.",
                        rule.detail()
                    ),
                    KIND_HELP_URI,
                );
            }
        }
        rules
    }

    fn describe(&mut self, id: &str, level: &str, short: &str, full: &str, help: &str) -> usize {
        if let Some(&index) = self.indices.get(id) {
            return index;
        }
        let index = self.entries.len();
        self.entries.push(json!({
            "id": id,
            "shortDescription": {"text": short},
            "fullDescription": {"text": full},
            "helpUri": help,
            "defaultConfiguration": {"level": level},
        }));
        self.indices.insert(id.to_owned(), index);
        index
    }

    fn kind(&self, kind: CommentKind) -> usize {
        let id = format!("removable-{kind}");
        *self
            .indices
            .get(&id)
            .expect("every comment kind is described")
    }

    fn index(&self, id: &str) -> usize {
        *self
            .indices
            .get(id)
            .expect("every emitted SARIF result has a prepared rule")
    }
}

fn sentence_case(code: &str) -> String {
    let spelled = code.replace('-', " ");
    let mut characters = spelled.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => spelled,
    }
}

fn sarif_level(severity: ocomment_core::Severity) -> &'static str {
    match severity {
        ocomment_core::Severity::Error => "error",
        ocomment_core::Severity::Warning => "warning",
        ocomment_core::Severity::Info | ocomment_core::Severity::Hint => "note",
    }
}

struct SarifResults<'a> {
    operation: Operation,
    files: &'a [ProcessedFile],
    skipped: &'a [SkippedFile],
    rules: &'a SarifRules,
}

impl Serialize for SarifResults<'_> {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut results = serializer.serialize_seq(None)?;
        for file in self.files {
            if file.result.report.diagnostics.is_empty()
                && !file.result.report.comments.iter().any(reported)
                && file.result.report.runs.is_empty()
            {
                continue;
            }
            let location = artifact_location(&file.path);
            let lines = LineIndex::new(&file.source);
            for comment in file.result.report.comments.iter().filter(|c| reported(c)) {
                if !self.operation.reports_span(file, comment.span) {
                    continue;
                }
                let (line, column) = lines.line_column(comment.span.start);
                let (end_line, end_column) = lines.line_column(comment.span.end);
                let (fix_span, replacement) = fix_for_span(file, comment.span);
                let (fix_line, fix_column) = lines.line_column(fix_span.start);
                let (fix_end_line, fix_end_column) = lines.line_column(fix_span.end);
                let kind = comment.kind.as_str();
                results.serialize_element(&json!({
                    "ruleId": format!("removable-{kind}"),
                    "ruleIndex": self.rules.kind(comment.kind),
                    "level": "note",
                    "message": {"text": finding_label(comment)},
                    "locations": [{"physicalLocation": {
                        "artifactLocation": location.clone(),
                        "region": {"startLine": line, "startColumn": column,
                            "endLine": end_line, "endColumn": end_column}
                    }}],
                    "fixes": [{
                        "description": {"text": if comment.action().removes() {
                            "Remove comment with OComment"
                        } else {
                            "Rewrite comment with OComment"
                        }},
                        "artifactChanges": [{
                            "artifactLocation": location.clone(),
                            "replacements": [{"deletedRegion": {
                                "startLine": fix_line, "startColumn": fix_column,
                                "endLine": fix_end_line, "endColumn": fix_end_column
                            }, "insertedContent": {"text": replacement}}]
                        }]
                    }]
                }))?;
            }
            for run in &file.result.report.runs {
                if !self.operation.reports_span(file, run.span) {
                    continue;
                }
                let (line, column) = lines.line_column(run.span.start);
                let (end_line, end_column) = lines.line_column(run.span.end);
                let id = run_rule_id(run);
                results.serialize_element(&json!({
                    "ruleId": id,
                    "ruleIndex": self.rules.index(&id),
                    "level": "note",
                    "message": {"text": run_label(run)},
                    "locations": [{"physicalLocation": {
                        "artifactLocation": location.clone(),
                        "region": {"startLine": line, "startColumn": column,
                            "endLine": end_line, "endColumn": end_column}
                    }}],
                    "fixes": [{
                        "description": {"text": "Rewrite paragraph with OComment"},
                        "artifactChanges": [{
                            "artifactLocation": location.clone(),
                            "replacements": [{"deletedRegion": {
                                "startLine": line, "startColumn": column,
                                "endLine": end_line, "endColumn": end_column
                            }, "insertedContent": {
                                "text": String::from_utf8_lossy(&run.replacement)
                            }}]
                        }]
                    }]
                }))?;
            }
            for diagnostic in &file.result.report.diagnostics {
                let (line, column) = lines.line_column(diagnostic.span.start);
                let (end_line, end_column) = lines.line_column(diagnostic.span.end);
                let level = sarif_level(diagnostic.severity);
                results.serialize_element(&json!({
                    "ruleId": diagnostic.code,
                    "ruleIndex": self.rules.index(&diagnostic.code),
                    "level": level,
                    "message": {"text": diagnostic.message},
                    "locations": [{"physicalLocation": {
                        "artifactLocation": location.clone(),
                        "region": {"startLine": line, "startColumn": column,
                            "endLine": end_line, "endColumn": end_column}
                    }}]
                }))?;
            }
        }
        for item in self.skipped {
            let (id, level) = if item.error {
                ("io-error", "error")
            } else {
                ("skipped-file", "note")
            };
            results.serialize_element(&json!({
                "ruleId": id,
                "ruleIndex": self.rules.index(id),
                "level": level,
                "message": {"text": item.reason},
                "locations": [{"physicalLocation": {
                    "artifactLocation": artifact_location(&item.path)
                }}]
            }))?;
        }
        results.end()
    }
}

fn render_sarif(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    operation: Operation,
) -> Result<()> {
    let mut rules = SarifRules::new();
    for file in files {
        for diagnostic in &file.result.report.diagnostics {
            rules.describe(
                &diagnostic.code,
                sarif_level(diagnostic.severity),
                &sentence_case(&diagnostic.code),
                DIAGNOSTIC_DESCRIPTION,
                TOOL_INFORMATION_URI,
            );
        }
    }
    for item in skipped {
        let (id, level, short, full) = if item.error {
            (
                "io-error",
                "error",
                "File could not be read",
                "A file OComment could not read or write; the message on the result carries the operating-system error.",
            )
        } else {
            (
                "skipped-file",
                "note",
                "Skipped file",
                "A file OComment did not scan; the message on the result says why it was left alone.",
            )
        };
        rules.describe(id, level, short, full, TOOL_INFORMATION_URI);
    }

    #[derive(Serialize)]
    struct Document<'a> {
        version: &'static str,
        #[serde(rename = "$schema")]
        schema: &'static str,
        runs: &'a [Run<'a>],
    }
    #[derive(Serialize)]
    struct Run<'a> {
        tool: Tool<'a>,
        results: SarifResults<'a>,
    }
    #[derive(Serialize)]
    struct Tool<'a> {
        driver: Driver<'a>,
    }
    #[derive(Serialize)]
    struct Driver<'a> {
        name: &'static str,
        version: &'static str,
        #[serde(rename = "informationUri")]
        information_uri: &'static str,
        rules: &'a [Value],
    }

    let runs = [Run {
        tool: Tool {
            driver: Driver {
                name: "ocomment",
                version: env!("CARGO_PKG_VERSION"),
                information_uri: TOOL_INFORMATION_URI,
                rules: &rules.entries,
            },
        },
        results: SarifResults {
            operation,
            files,
            skipped,
            rules: &rules,
        },
    }];
    serde_json::to_writer_pretty(
        &mut *output,
        &Document {
            version: "2.1.0",
            schema: "https://json.schemastore.org/sarif-2.1.0.json",
            runs: &runs,
        },
    )
    .map_err(write_error)?;
    wrote(writeln!(output))?;
    Ok(())
}

fn fix_for_span(file: &ProcessedFile, span: ByteSpan) -> (ByteSpan, String) {
    file.result
        .edits
        .iter()
        .find(|edit| edit.span.start <= span.start && edit.span.end >= span.end)
        .map_or_else(
            || (span, String::new()),
            |edit| {
                (
                    edit.span,
                    String::from_utf8_lossy(&edit.replacement).into_owned(),
                )
            },
        )
}

fn annotation_level(options: &RenderOptions) -> &'static str {
    if let Some(level) = options.annotation_level {
        return level.as_str();
    }
    match options.operation {
        Operation::Check | Operation::Diff(_) => "error",
        Operation::Scan | Operation::Fix(_) => "notice",
    }
}

fn render_github(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
) -> Result<()> {
    let verbosity = options.verbosity;
    let level = annotation_level(options);
    for file in files {
        if file.result.report.diagnostics.is_empty()
            && !file.result.report.comments.iter().any(reported)
            && file.result.report.runs.is_empty()
        {
            continue;
        }
        let lines = LineIndex::new(&file.source);
        for comment in file.result.report.comments.iter().filter(|c| reported(c)) {
            if !options.operation.reports_span(file, comment.span) {
                continue;
            }
            let (line, column) = lines.line_column(comment.span.start);
            wrote(writeln!(
                output,
                "::{level} file={},line={line},col={column}::{}",
                github_path(&file.path),
                finding_label(comment)
            ))?;
        }
        for run in &file.result.report.runs {
            if !options.operation.reports_span(file, run.span) {
                continue;
            }
            let (line, column) = lines.line_column(run.span.start);
            wrote(writeln!(
                output,
                "::{level} file={},line={line},col={column}::{}",
                github_path(&file.path),
                run_label(run)
            ))?;
        }
        for diagnostic in &file.result.report.diagnostics {
            let (line, column) = lines.line_column(diagnostic.span.start);
            wrote(writeln!(
                output,
                "::{} file={},line={line},col={column},title={}::{}",
                match diagnostic.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                    Severity::Info | Severity::Hint => "notice",
                },
                github_path(&file.path),
                github_escape(&diagnostic.code),
                github_escape(&diagnostic.message)
            ))?;
        }
    }
    let visibility = verbosity.at_least_normal();
    for item in skipped
        .iter()
        .filter(|item| skip_is_visible(item, visibility))
    {
        wrote(writeln!(
            output,
            "::{} file={},title={}::{}",
            if item.error { "error" } else { "notice" },
            github_path(&item.path),
            if item.error {
                "OComment I/O error"
            } else {
                "OComment skipped file"
            },
            github_escape(&item.reason)
        ))?;
    }
    Ok(())
}

pub fn unified_diff(path: &Path, original: &[u8], transformed: &[u8]) -> Vec<u8> {
    let old = byte_lines(original);
    let new = byte_lines(transformed);
    let mut output = Vec::new();
    output.extend_from_slice(b"--- ");
    output.extend_from_slice(&git_patch_path(b"a/", path));
    output.extend_from_slice(b"\n+++ ");
    output.extend_from_slice(&git_patch_path(b"b/", path));
    output.push(b'\n');
    let ops = capture_diff_slices(Algorithm::Myers, &old, &new);
    for group in group_diff_ops(ops, 3) {
        let old_start = group.first().map_or(0, |op| op.old_range().start) + 1;
        let new_start = group.first().map_or(0, |op| op.new_range().start) + 1;
        let old_len: usize = group.iter().map(|op| op.old_range().len()).sum();
        let new_len: usize = group.iter().map(|op| op.new_range().len()).sum();
        output.extend_from_slice(
            format!("@@ -{old_start},{old_len} +{new_start},{new_len} @@\n").as_bytes(),
        );
        for op in group {
            for change in op.iter_changes(&old, &new) {
                let prefix = match change.tag() {
                    ChangeTag::Delete => b'-',
                    ChangeTag::Insert => b'+',
                    ChangeTag::Equal => b' ',
                };
                output.push(prefix);
                output.extend_from_slice(change.value());
                if !change.value().ends_with(b"\n") {
                    output.extend_from_slice(b"\n\\ No newline at end of file\n");
                }
            }
        }
    }
    output
}

fn byte_lines(bytes: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            lines.push(&bytes[start..=index]);
            start = index + 1;
        }
    }
    if start < bytes.len() {
        lines.push(&bytes[start..]);
    }
    lines
}

fn git_patch_path(prefix: &[u8], path: &Path) -> Vec<u8> {
    #[cfg(unix)]
    let bytes = {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    };
    #[cfg(not(unix))]
    let bytes = path.to_string_lossy().replace('\\', "/").into_bytes();

    let mut full = Vec::with_capacity(prefix.len() + bytes.len());
    full.extend_from_slice(prefix);
    full.extend_from_slice(&bytes);
    let quoted = full
        .iter()
        .any(|byte| *byte < b' ' || *byte >= 0x7f || matches!(*byte, b'"' | b'\\'));
    if !quoted {
        return full;
    }
    let mut output = Vec::with_capacity(full.len() + 2);
    output.push(b'"');
    for byte in full {
        match byte {
            b'\n' => output.extend_from_slice(br"\n"),
            b'\r' => output.extend_from_slice(br"\r"),
            b'\t' => output.extend_from_slice(br"\t"),
            0x08 => output.extend_from_slice(br"\b"),
            0x0c => output.extend_from_slice(br"\f"),
            b'"' => output.extend_from_slice(br#"\""#),
            b'\\' => output.extend_from_slice(br"\\"),
            b' '..=b'~' => output.push(byte),
            _ => output.extend_from_slice(format!("\\{byte:03o}").as_bytes()),
        }
    }
    output.push(b'"');
    output
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LineIndex {
    breaks: Vec<usize>,
    source_len: usize,
}

impl LineIndex {
    pub(crate) fn new(source: &[u8]) -> Self {
        let mut breaks = Vec::new();
        let mut index = 0usize;
        while index < source.len() {
            if source[index] == b'\r' {
                let after_first = index + 1;
                let crlf = source.get(index + 1) == Some(&b'\n');
                breaks.push((after_first << 1) | usize::from(crlf));
                index = after_first + usize::from(crlf);
            } else if source[index] == b'\n' {
                index += 1;
                breaks.push(index << 1);
            } else {
                index += 1;
            }
        }
        Self {
            breaks,
            source_len: source.len(),
        }
    }

    pub(crate) fn line_ranges(&self) -> impl Iterator<Item = std::ops::Range<usize>> {
        let mut start = 0;
        self.breaks
            .iter()
            .map(|&encoded| {
                let after_first = encoded >> 1;
                (after_first - 1, after_first + (encoded & 1))
            })
            .chain(std::iter::once((self.source_len, self.source_len)))
            .map(move |(end, next)| {
                let range = start..end;
                start = next;
                range
            })
    }

    pub(crate) fn line_column(&self, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.source_len);
        let line_breaks = self
            .breaks
            .partition_point(|line_break| (*line_break >> 1) <= offset);
        let start = line_breaks.checked_sub(1).map_or(0, |index| {
            let encoded = self.breaks[index];
            ((encoded >> 1) + (encoded & 1)).min(offset)
        });
        (line_breaks + 1, offset - start + 1)
    }
}

fn github_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '%' => escaped.push_str("%25"),
            '\r' => escaped.push_str("%0D"),
            '\n' => escaped.push_str("%0A"),
            ':' => escaped.push_str("%3A"),
            ',' => escaped.push_str("%2C"),
            character if is_control(character) => {
                for byte in character.to_string().bytes() {
                    push_percent_encoded(&mut escaped, byte);
                }
            }
            character => escaped.push(character),
        }
    }
    escaped
}

pub fn changed(files: &[ProcessedFile]) -> bool {
    files.iter().any(|file| file.result.changed())
}

#[must_use]
pub fn exit_code(operation: Operation, files: &[ProcessedFile], rewrote_the_index: bool) -> u8 {
    if matches!(operation, Operation::Check | Operation::Fix(_))
        && files.iter().any(|file| {
            file.result
                .report
                .diagnostics
                .iter()
                .any(Diagnostic::is_rust_summary)
        })
    {
        return 1;
    }
    let left_to_decide = files.iter().any(|file| removable_count(file) > 0);
    match operation {
        Operation::Check | Operation::Diff(_) if changed(files) => 1,
        Operation::Fix(Writes::RewritesOnly) if left_to_decide => 1,
        Operation::Fix(_) if rewrote_the_index => 1,
        Operation::Check | Operation::Scan | Operation::Diff(_) | Operation::Fix(_) => 0,
    }
}
pub fn invalid(files: &[ProcessedFile]) -> bool {
    files.iter().any(|file| !file.result.report.valid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refusable_reason_is_one_a_skip_is_reported_under() {
        let reported = [
            (SkipReason::UnknownLanguage, crate::files::NO_LANGUAGE),
            (SkipReason::TooLarge, "larger than 1048576 bytes"),
            (SkipReason::Binary, "binary file (NUL byte)"),
            (SkipReason::GeneratedFile, crate::generated::REASON),
            (
                SkipReason::LanguageDisabled,
                "language disabled by configuration",
            ),
        ];
        for (reason, raw) in reported {
            assert_eq!(
                skip_label(raw),
                reason.label(),
                "`{reason:?}` names no skip the report produces"
            );
        }
        let covered: Vec<SkipReason> = reported.iter().map(|(reason, _)| *reason).collect();
        for reason in SkipReason::value_variants() {
            assert!(
                covered.contains(reason) || *reason == SkipReason::Unreadable,
                "`{reason:?}` was added to the flag and to nothing else"
            );
        }
    }

    fn linear_line_column(source: &[u8], offset: usize) -> (usize, usize) {
        let offset = offset.min(source.len());
        let mut line = 1usize;
        let mut start = 0usize;
        let mut index = 0usize;
        while index < offset {
            if source[index] == b'\r' {
                index += if source.get(index + 1) == Some(&b'\n') && index + 1 < offset {
                    2
                } else {
                    1
                };
                line += 1;
                start = index;
            } else if source[index] == b'\n' {
                index += 1;
                line += 1;
                start = index;
            } else {
                index += 1;
            }
        }
        (line, offset - start + 1)
    }

    #[test]
    fn line_index_matches_the_previous_walk_at_every_offset() {
        let alphabet = *b"x\r\n";
        for length in 0..=7usize {
            let variants = 3usize.pow(length as u32);
            for mut variant in 0..variants {
                let mut source = Vec::with_capacity(length);
                for _ in 0..length {
                    source.push(alphabet[variant % alphabet.len()]);
                    variant /= alphabet.len();
                }
                let lines = LineIndex::new(&source);
                for offset in 0..=source.len() + 2 {
                    assert_eq!(
                        lines.line_column(offset),
                        linear_line_column(&source, offset),
                        "source={source:?}, offset={offset}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_hyperlink_target_encodes_every_byte_a_url_may_not_carry() {
        assert_eq!(
            percent_encode("/tmp/plain-file_name.rs~"),
            "/tmp/plain-file_name.rs~"
        );
        assert_eq!(percent_encode("/tmp/a b#c%d.rs"), "/tmp/a%20b%23c%25d.rs");
        assert_eq!(
            percent_encode("/tmp/evil\u{1b}[2Jname.rs"),
            "/tmp/evil%1B%5B2Jname.rs"
        );
        assert_eq!(percent_encode("/tmp/\u{e9}.rs"), "/tmp/%C3%A9.rs");
    }

    #[test]
    fn path_escaping_preserves_only_unreserved_bytes_and_path_separators() {
        for byte in u8::MIN..=u8::MAX {
            let escaped = if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            };
            assert_eq!(percent_encode([byte]), escaped);
            #[cfg(unix)]
            {
                use std::os::unix::ffi::OsStrExt;
                let bytes = [b'a', byte, b'z'];
                let path = Path::new(std::ffi::OsStr::from_bytes(&bytes));
                let middle = if byte == b':' { ":" } else { &escaped };
                assert_eq!(sarif_uri(path), format!("a{middle}z"));
            }
        }
        assert_eq!(sarif_uri(Path::new(STDIN_PATH)), STDIN_PATH);
        assert_eq!(sarif_uri(Path::new("C:/a b#c")), "C:/a%20b%23c");
    }

    #[test]
    fn a_sanitized_path_keeps_its_spacing_and_loses_its_controls() {
        assert_eq!(sanitize_path(" lead.rs "), " lead.rs ");
        assert_eq!(sanitize_path("ta\tb.rs"), "ta\u{fffd}b.rs");
        assert_eq!(sanitize_path("two  spaces.rs"), "two  spaces.rs");
        assert_eq!(sanitize_path("a\nb\u{1b}c.rs"), "a\u{fffd}b\u{fffd}c.rs");
    }

    #[test]
    fn report_path_spells_a_path_the_way_a_repository_does() {
        assert_eq!(report_path(Path::new("./a.rs")), "a.rs");
        assert_eq!(report_path(Path::new("sub/./doc.rs")), "sub/doc.rs");
        assert_eq!(report_path(Path::new("./sub/./doc.rs")), "sub/doc.rs");
        #[cfg(windows)]
        {
            assert_eq!(report_path(Path::new(r"sub\doc.rs")), "sub/doc.rs");
            assert_eq!(report_path(Path::new(r".\sub\.\doc.rs")), "sub/doc.rs");
        }
        #[cfg(unix)]
        {
            assert_eq!(report_path(Path::new(r"sub\doc.rs")), r"sub\doc.rs");
            assert_eq!(sarif_uri(Path::new(r"sub\doc.rs")), "sub%5Cdoc.rs");
        }
        assert_eq!(report_path(Path::new("../sibling/a.rs")), "../sibling/a.rs");
        assert_eq!(report_path(Path::new("/tmp/a.rs")), "/tmp/a.rs");
        assert_eq!(report_path(Path::new(STDIN_PATH)), STDIN_PATH);
        assert_eq!(report_path(Path::new(".")), ".");
    }

    #[cfg(unix)]
    #[test]
    fn machine_path_encoders_preserve_raw_unix_bytes_without_sharing_syntax() {
        use std::{ffi::OsString, os::unix::ffi::OsStringExt};

        let path = PathBuf::from(OsString::from_vec(b"odd \xff,\n\x1b.rs".to_vec()));
        assert_eq!(sarif_uri(&path), "odd%20%FF%2C%0A%1B.rs");
        assert_eq!(github_path(&path), "odd %FF%2C%0A%1B.rs");
        assert!(!sarif_uri(&path).contains('\u{fffd}'));
        assert!(!github_path(&path).contains('\u{fffd}'));

        let raw_invalid = PathBuf::from(OsString::from_vec(b"odd \xff.rs".to_vec()));
        let literal_percent = Path::new("odd %FF.rs");
        assert_eq!(github_path(&raw_invalid), "odd %FF.rs");
        assert_eq!(github_path(literal_percent), "odd %25FF.rs");
        assert_ne!(github_path(literal_percent), github_path(&raw_invalid));
    }

    #[test]
    fn only_a_path_inside_the_tree_is_reported_against_the_source_root() {
        for inside in ["a.rs", "sub/doc.rs", "./sub/doc.rs"] {
            assert_eq!(
                artifact_location(Path::new(inside))["uriBaseId"],
                json!(SRCROOT),
                "`{inside}` is not reported against the source root"
            );
        }
        for outside in ["../sibling/a.rs", "/tmp/a.rs", STDIN_PATH] {
            let location = artifact_location(Path::new(outside));
            assert_eq!(
                location.get("uriBaseId"),
                None,
                "`{outside}` claims to be under the source root"
            );
        }
    }

    #[test]
    fn a_first_segment_that_reads_as_a_drive_letter_is_disambiguated() {
        #[cfg(unix)]
        {
            let location = artifact_location(Path::new("c:/a.rs"));
            assert_eq!(location["uri"], json!("./c:/a.rs"));
            assert_eq!(location["uriBaseId"], json!(SRCROOT));
            assert_eq!(artifact_location(Path::new("c:"))["uri"], json!("./c:"));
        }
        #[cfg(windows)]
        {
            let location = artifact_location(Path::new("c:/a.rs"));
            assert_eq!(location["uri"], json!(sarif_uri(Path::new("c:/a.rs"))));
            assert!(location.get("uriBaseId").is_none());
        }
        for plain in ["a.rs", "sub/doc.rs", "cc:/a.rs", "sub/c:/a.rs"] {
            assert_eq!(
                artifact_location(Path::new(plain))["uri"],
                json!(sarif_uri(Path::new(plain))),
                "`{plain}` was disambiguated and had no need of it"
            );
        }
        assert_eq!(
            artifact_location(Path::new("/tmp/c:/a.rs"))["uri"],
            json!("/tmp/c:/a.rs"),
            "a path under no base was rewritten"
        );
    }

    #[test]
    fn a_drive_letter_is_a_directory_name_on_one_system_and_a_root_on_the_other() {
        assert_eq!(under_source_root(Path::new("c:/a.rs")), cfg!(unix));
        for both in ["a.rs", "sub/doc.rs", "cc:/a.rs"] {
            assert!(
                under_source_root(Path::new(both)),
                "`{both}` is a relative path on every system"
            );
        }
        for neither in ["/tmp/a.rs", "../a.rs"] {
            assert!(
                !under_source_root(Path::new(neither)),
                "`{neither}` is not under the checkout on any system"
            );
        }
    }

    fn prepared_rule_ids() -> Vec<String> {
        let mut ids: Vec<String> = CommentKind::ALL
            .iter()
            .map(|kind| format!("removable-{kind}"))
            .collect();
        for rule in StyleRule::ALL {
            for origin in [ProseOrigin::Comments, ProseOrigin::Document] {
                ids.push(run_rule_id(&ProseRun {
                    span: ByteSpan::new(0, 0),
                    origin,
                    rule,
                    replacement: Vec::new(),
                }));
            }
        }
        ids
    }

    #[test]
    fn a_rule_is_described_once_and_keeps_its_index() {
        let prepared = prepared_rule_ids();
        let mut rules = SarifRules::new();
        assert_eq!(rules.entries.len(), prepared.len());
        assert_eq!(rules.kind(CommentKind::Line), 0);
        let first = rules.describe("io-error", "error", "short", "full", TOOL_INFORMATION_URI);
        assert_eq!(first, prepared.len());
        let again = rules.describe("io-error", "note", "other", "other", TOOL_INFORMATION_URI);
        assert_eq!(first, again, "a second sighting described the rule twice");
        assert_eq!(
            rules.entries[first]["defaultConfiguration"]["level"],
            "error"
        );
        assert_eq!(rules.entries.len(), prepared.len() + 1);
    }

    #[test]
    fn every_rule_a_result_can_name_is_described() {
        let rules = SarifRules::new();
        let prepared = prepared_rule_ids();
        for id in &prepared {
            assert!(
                rules.indices.contains_key(id),
                "`{id}` can be emitted and is not in the rule table"
            );
        }
        for id in rules.indices.keys() {
            assert!(
                prepared.contains(id),
                "`{id}` is described and nothing can emit it"
            );
        }
    }

    #[test]
    fn a_diagnostic_code_reads_back_as_a_title() {
        assert_eq!(
            sentence_case("unterminated-comment"),
            "Unterminated comment"
        );
        assert_eq!(sentence_case("nesting-limit"), "Nesting limit");
        assert_eq!(sentence_case(""), "");
    }

    fn preview_of(source: &[u8], max_columns: usize) -> String {
        preview(source, ByteSpan::new(0, source.len()), max_columns)
    }

    #[test]
    fn preview_collapses_every_run_of_whitespace_and_trims() {
        assert_eq!(
            preview_of(b"  /*\r\n\tkeep\t this  tidy \x0c*/  ", 72),
            "/* keep this tidy */"
        );
    }

    #[test]
    fn preview_truncates_on_display_width_without_splitting_a_wide_character() {
        let source = "ab漢字漢字漢字ab".as_bytes();
        assert_eq!(preview_of(source, 20), "ab漢字漢字漢字ab");
        let cut = preview_of(source, 10);
        assert_eq!(cut, "ab漢字漢…");
        assert!(cut.ends_with('…'), "truncation is unmarked: {cut}");
        let width: usize = cut
            .chars()
            .map(|ch| unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0))
            .sum();
        assert!(width <= 10, "`{cut}` is {width} columns wide");
    }

    #[test]
    fn preview_replaces_control_characters_with_the_replacement_character() {
        let source = b"// \x1b[31m\x07 \xc2\x9b\x7f bell";
        let rendered = preview_of(source, 72);
        assert_eq!(rendered, "// \u{fffd}[31m\u{fffd} \u{fffd}\u{fffd} bell");
        assert!(
            !rendered.contains('\x1b'),
            "an escape sequence survived: {rendered:?}"
        );
    }

    #[test]
    fn preview_replaces_invalid_utf8_bytes() {
        assert_eq!(
            preview_of(b"// \xff\xfe end", 72),
            "// \u{fffd}\u{fffd} end"
        );
    }

    #[test]
    fn preview_replaces_bidirectional_and_separator_controls() {
        let source = "// \u{202e}reverse\u{202c} \u{200e}\u{200f} \u{2066}iso\u{2069} \
                      \u{2028}\u{2029} \u{61c}\u{feff} end";
        assert_eq!(
            preview_of(source.as_bytes(), 72),
            "// \u{fffd}reverse\u{fffd} \u{fffd}\u{fffd} \u{fffd}iso\u{fffd} \
             \u{fffd}\u{fffd} \u{fffd}\u{fffd} end"
        );
        for character in [
            '\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}',
            '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}', '\u{2028}', '\u{2029}',
            '\u{feff}',
        ] {
            assert!(
                is_control(character),
                "U+{:04X} still reaches the terminal",
                character as u32
            );
        }
    }

    #[test]
    fn preview_caps_the_character_count_of_a_zero_width_run() {
        let source = format!("a{}", "\u{301}".repeat(1000));
        let rendered = preview_of(source.as_bytes(), 8);
        assert!(
            rendered.chars().count() <= 8 * 4,
            "preview is {} characters wide",
            rendered.chars().count()
        );
        assert!(rendered.ends_with('\u{2026}'), "truncation is unmarked");
    }

    #[test]
    fn source_excerpts_bound_the_intermediate_text_as_well_as_the_result() {
        let budget = PREVIEW_COLUMNS * PREVIEW_CHARS_PER_COLUMN;
        for unit in ["x", "字", "\t", "\u{301}"] {
            let raw = unit.repeat(budget * 32);
            let mut buffer = String::new();
            append_source(&mut buffer, 0, &raw);
            assert!(
                buffer.chars().count() <= budget + TAB_WIDTH,
                "{}",
                buffer.len()
            );
            assert_eq!(source_excerpt("", &raw), truncate(buffer, PREVIEW_COLUMNS));
            assert_eq!(source_excerpt(&raw, "// read"), "… // read");
        }
    }

    #[test]
    fn a_long_prefix_yields_to_the_comment_only_when_the_line_overflows() {
        let tail = "// TODO: review";
        let prefix = " ".repeat(PREVIEW_COLUMNS - tail.len());
        assert_eq!(source_excerpt(&prefix, tail), format!("{prefix}{tail}"));
        let zero_width = "\u{301}".repeat(PREVIEW_COLUMNS * PREVIEW_CHARS_PER_COLUMN - 2);
        for head in [" ".repeat(69), "字".repeat(35), "\t".repeat(9), zero_width] {
            let preview = source_excerpt(&head, tail);
            assert_eq!(preview, "… // TODO: review");
            let raw = format!("{tail} \u{1b} \u{202e} {}", "語".repeat(90));
            let shown = source_excerpt(&head, &raw);
            assert!(shown.starts_with("… // TODO: review � � "));
            assert!(shown.ends_with('…'));
            assert!(shown.chars().map(columns).sum::<usize>() <= PREVIEW_COLUMNS);
            assert!(shown.chars().count() <= PREVIEW_COLUMNS * PREVIEW_CHARS_PER_COLUMN);
        }
    }

    #[test]
    fn a_source_line_keeps_its_shape_and_loses_its_control_characters() {
        assert_eq!(
            sanitize_source_line("    let x = 1; // note"),
            "    let x = 1; // note",
            "the indentation of a shown line was collapsed"
        );
        assert_eq!(
            sanitize_source_line("\tif (x) {"),
            "        if (x) {",
            "a tab did not reach its eight-column stop"
        );
        assert_eq!(
            sanitize_source_line("a\u{1b}[2Jb\u{202e}c"),
            "a\u{fffd}[2Jb\u{fffd}c",
            "an escape sequence reached the terminal verbatim"
        );
        let capped = sanitize_source_line(&"v".repeat(PREVIEW_COLUMNS * 3));
        let width: usize = capped
            .chars()
            .map(|ch| unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0))
            .sum();
        assert!(
            width <= PREVIEW_COLUMNS,
            "a shown line ran to {width} columns and pushed the question off the screen"
        );
    }

    #[test]
    fn the_interactive_summary_pluralizes_both_of_its_nouns() {
        assert_eq!(
            interactive_summary(InteractiveOutcome {
                removed: 1,
                reviewed: 1,
                offered: 1,
                changed: 1,
                scanned: 1,
            }),
            "Removed 1 of 1 comment in 1 file (1 file scanned)."
        );
        assert_eq!(
            interactive_summary(InteractiveOutcome {
                removed: 2,
                reviewed: 5,
                offered: 5,
                changed: 3,
                scanned: 4,
            }),
            "Removed 2 of 5 comments in 3 files (4 files scanned)."
        );
    }

    #[test]
    fn an_interactive_run_with_nothing_to_offer_borrows_the_fix_wording() {
        assert_eq!(
            interactive_summary(InteractiveOutcome {
                scanned: 3,
                ..InteractiveOutcome::default()
            }),
            "Nothing to fix in 3 files."
        );
        assert_eq!(
            interactive_summary(InteractiveOutcome {
                scanned: 1,
                ..InteractiveOutcome::default()
            }),
            "Nothing to fix in 1 file."
        );
    }

    #[test]
    fn a_stopped_interactive_run_counts_the_questions_it_asked() {
        assert_eq!(
            interactive_summary(InteractiveOutcome {
                removed: 1,
                reviewed: 2,
                offered: 9,
                changed: 1,
                scanned: 4,
            }),
            "Removed 1 of 2 comments in 1 file (7 comments not reviewed) (4 files scanned)."
        );
        assert_eq!(
            interactive_summary(InteractiveOutcome {
                removed: 0,
                reviewed: 1,
                offered: 2,
                changed: 0,
                scanned: 1,
            }),
            "Removed 0 of 1 comment in 0 files (1 comment not reviewed) (1 file scanned)."
        );
    }

    #[test]
    fn sanitize_line_replaces_controls_and_caps_the_width() {
        assert_eq!(
            sanitize_line("\u{1b}[2J\u{1b}[1;31mv1.0\tPWNED\u{1b}[0m"),
            "\u{fffd}[2J\u{fffd}[1;31mv1.0 PWNED\u{fffd}[0m"
        );
        let capped = sanitize_line(&"v".repeat(PREVIEW_COLUMNS * 3));
        let width: usize = capped
            .chars()
            .map(|ch| unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0))
            .sum();
        assert!(
            width <= PREVIEW_COLUMNS,
            "`{capped}` is {width} columns wide"
        );
        assert!(capped.ends_with('\u{2026}'), "truncation is unmarked");
    }

    #[test]
    fn preview_reads_only_the_span() {
        let source = b"let x = 1; // TODO remove\n";
        assert_eq!(preview(source, ByteSpan::new(11, 25), 72), "// TODO remove");
    }
}

fn accepted_here(files: &[ProcessedFile], explanations: &Explanations) -> Option<String> {
    let mut rules: Option<&ScanOptions> = None;
    for file in files {
        if removable_count(file) == 0 {
            continue;
        }
        let options = &explanations.get(&file.path)?.options;
        match rules {
            Some(first) if first.allow != options.allow || first.policy != options.policy => {
                return None;
            }
            Some(_) => {}
            None => rules = Some(options),
        }
    }
    let options = rules?;
    let mut sentence = format!(
        "rule: policy `{}` removes {} comments",
        options.policy,
        join_with_and(&removed_kinds(options.policy))
    );
    let mut allowances = Vec::new();
    if !options.allow.tags.is_empty() {
        allowances.push(format!(
            "a comment tagged {}",
            join_with_or(&options.allow.tags)
        ));
    }
    if let Some(limit) = options.allow.max_lines {
        allowances.push(format!(
            "at most {} of adjacent comments",
            plural(limit, "line")
        ));
    }
    if let Some(limit) = options.allow.max_doc_lines {
        allowances.push(format!(
            "at most {} of documentation",
            plural(limit.get(), "line")
        ));
    }
    if options.allow.trailing == Some(false) {
        allowances.push("never beside code".to_owned());
    }
    for (tag, limit) in &options.allow.expiry {
        allowances.push(if *limit == ocomment_core::Age::ZERO {
            format!("a comment tagged {tag} until it is committed")
        } else {
            format!("a comment tagged {tag} for {limit} after the commit that adds it")
        });
    }
    if !allowances.is_empty() {
        sentence.push_str(&format!(". Allowed: {}", allowances.join(", ")));
    }
    sentence.push('.');
    Some(sentence)
}

fn removed_kinds(policy: Policy) -> Vec<String> {
    CommentKind::ALL
        .into_iter()
        .filter(|kind| kind.protection() == Protection::None && !policy.keeps(*kind))
        .map(|kind| kind.as_str().to_owned())
        .collect()
}

fn join_with_and(items: &[String]) -> String {
    join_with(items, "and")
}

fn join_with_or(items: &[String]) -> String {
    join_with(items, "or")
}

fn join_with(items: &[String], conjunction: &str) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} {conjunction} {second}"),
        [rest @ .., last] => format!("{}, {conjunction} {last}", rest.join(", ")),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Subject {
    OnDisk,
    Proposed,
}

pub fn agent_report(
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
    explanations: &Explanations,
    subject: Subject,
) -> Option<String> {
    let mut report = Vec::new();
    write_agent(&mut report, files, skipped, options, explanations, subject).ok()?;
    (!report.is_empty()).then(|| String::from_utf8_lossy(&report).into_owned())
}

fn render_agent(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
    explanations: &Explanations,
) -> Result<()> {
    write_agent(
        output,
        files,
        skipped,
        options,
        explanations,
        Subject::OnDisk,
    )
}

fn write_agent(
    output: &mut impl Write,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    options: &RenderOptions,
    explanations: &Explanations,
    subject: Subject,
) -> Result<()> {
    let groups = crate::advice::plan(files, options);
    let findings: usize = groups.iter().map(crate::advice::Group::comments).sum();
    let removable: usize = groups
        .iter()
        .filter(|group| group.decision.removes())
        .map(crate::advice::Group::comments)
        .sum();
    let to_tidy: usize = groups
        .iter()
        .filter(|group| matches!(group.decision, crate::advice::Decision::Restyle { .. }))
        .map(crate::advice::Group::comments)
        .sum();
    let broken: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let index = LineIndex::new(&file.source);
            let display = sanitize_path(&file.path.to_string_lossy());
            file.result
                .report
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity.is_failure())
                .map(move |diagnostic| {
                    let (line, _) = index.line_column(diagnostic.span.start);
                    format!(
                        "BROKEN {display} {line} {} [{}]",
                        sanitize_message(&diagnostic.message),
                        sanitize_message(&diagnostic.code)
                    )
                })
        })
        .collect();
    let unreadable: Vec<&SkippedFile> = skipped.iter().filter(|item| item.error).collect();
    if options.denied_skips > 0 {
        let summary = match skipped {
            [item] => format!(
                "{} ({})",
                sanitize_path(&item.path.to_string_lossy()),
                sanitize_message(&item.reason)
            ),
            _ => plural(options.denied_skips, "file"),
        };
        wrote(writeln!(
            output,
            "# INCOMPLETE: --deny-skipped rejected {summary}."
        ))?;
    }
    if findings == 0 && broken.is_empty() && unreadable.is_empty() {
        return Ok(());
    }

    let touched: std::collections::BTreeSet<&Path> = groups
        .iter()
        .flat_map(|group| &group.items)
        .map(|item| item.path.as_path())
        .collect();
    let unread = if skipped.is_empty() {
        String::new()
    } else {
        format!(
            ", {} reached and not read (`ocomment coverage` says which)",
            plural(skipped.len(), "file")
        )
    };
    let tidy_clause = if to_tidy == 0 {
        String::new()
    } else {
        format!(" and {} this tool can write for you", comments(to_tidy, ""))
    };
    wrote(writeln!(
        output,
        "# ocomment: {} to answer for{tidy_clause} in {} of {} scanned{unread}, policy {}.",
        comments(findings - to_tidy, ""),
        touched.len(),
        plural(files.len(), "file"),
        options.policy
    ))?;
    let schema = if options.operation.is_tidy_preview() {
        TIDY_PREVIEW_SCHEMA.as_slice()
    } else {
        AGENT_SCHEMA.as_slice()
    };
    for line in schema {
        wrote(writeln!(output, "# {line}"))?;
    }

    for group in &groups {
        let marker = if matches!(group.decision, crate::advice::Decision::Restyle { .. }) {
            "TIDY"
        } else {
            "DECIDE"
        };
        wrote(writeln!(output))?;
        wrote(writeln!(
            output,
            "{marker} {} | {}",
            group.decision.instruction(options.operation),
            comments(group.comments(), "")
        ))?;
        for item in &group.items {
            wrote(writeln!(output, "FINDING {}", item.where_it_is()))?;
            for line in &item.old {
                wrote(writeln!(output, "- {}", line.trim_end()))?;
            }
            for line in &item.new {
                wrote(writeln!(output, "+ {}", line.trim_end()))?;
            }
            if let Some(code) = &item.subject {
                wrote(writeln!(output, "= {}", code.trim_end()))?;
            }
        }
        if let Some(route) = group.keep_route()
            && let Some(file) = options.settings_hint()
        {
            wrote(writeln!(output, "KEEP {file}"))?;
            for row in route.lines() {
                wrote(writeln!(output, "| {row}"))?;
            }
        }
    }

    if !broken.is_empty() || !unreadable.is_empty() {
        wrote(writeln!(output))?;
        for line in &broken {
            wrote(writeln!(output, "{line}"))?;
        }
        for item in &unreadable {
            wrote(writeln!(
                output,
                "UNREADABLE {}",
                sanitize_path(&item.path.to_string_lossy())
            ))?;
        }
    }

    wrote(writeln!(output))?;
    if let Some(rule) = accepted_here(files, explanations) {
        wrote(writeln!(output, "# {}", fold(&rule)))?;
    }
    let on_disk = subject == Subject::OnDisk
        && touched
            .iter()
            .all(|path| path.to_string_lossy() != crate::files::STDIN_PATH);
    if !on_disk && removable > 0 {
        wrote(writeln!(
            output,
            "# these bytes are not on disk yet: write it without them."
        ))?;
    }
    if on_disk
        && !options.operation.removes()
        && !options.operation.is_tidy_preview()
        && let Some(arguments) = &options.command_args
    {
        wrote(writeln!(
            output,
            "RECHECK {}",
            argv(&["ocomment", "check"], arguments)?
        ))?;
        if to_tidy > 0 {
            wrote(writeln!(
                output,
                "TIDY-ALL {} writes {} and removes nothing",
                argv(&["ocomment", "fix", "--tidy"], arguments)?,
                comments(to_tidy, "")
            ))?;
        }
        if removable > 0 {
            wrote(writeln!(
                output,
                "REMOVE-ALL {} removes {}, including any above that were worth keeping",
                argv(&["ocomment", "fix"], arguments)?,
                comments(removable, "")
            ))?;
        }
    }
    Ok(())
}

const TIDY_PREVIEW_SCHEMA: [&str; 4] = [
    "TIDY groups style edits by rule. FINDING names the path and line range.",
    "The `-` and `+` lines show excerpts that can omit text or expand tabs.",
    "KEEP names the file where the setting below would disable the rewrite.",
    "BROKEN marks a parse error. UNREADABLE marks a file the scan could not read.",
];

const AGENT_SCHEMA: [&str; 9] = [
    "Every line starts with a marker. DECIDE opens one question, asked of each",
    "FINDING under it, and only you can answer it. TIDY opens one this tool has",
    "already answered and is offering to write; TIDY-ALL applies every one of",
    "them and removes nothing. A FINDING names a path and the first and last line",
    "of one comment, which may span several, and the column when the comment does",
    "not open its line. `-` is what is there now, `+` what would replace it, `=`",
    "the code the comment is about. KEEP names a file and `|` the setting that",
    "would stop the question being asked. BROKEN is a file that did not parse.",
    "The argv lines are commands, ready to run.",
];

fn argv(words: &[&str], arguments: &[String]) -> serde_json::Result<String> {
    let command: Vec<_> = words
        .iter()
        .copied()
        .chain(arguments.iter().map(String::as_str))
        .collect();
    let json = serde_json::to_string(&command)?;
    if !json.chars().any(is_control) {
        return Ok(json);
    }
    let mut line = String::with_capacity(json.len());
    for character in json.chars() {
        if is_control(character) {
            for unit in character.encode_utf16(&mut [0; 2]) {
                line.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            line.push(character);
        }
    }
    Ok(line)
}

pub fn write_summary(
    path: &Path,
    files: &[ProcessedFile],
    skipped: &[SkippedFile],
    operation: Operation,
    denied_skips: Option<usize>,
) -> Result<()> {
    let summary = Summary::compute(files, skipped, operation);
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut per_file: Vec<(String, usize)> = Vec::new();
    for file in files {
        let mut removable = 0usize;
        for comment in &file.result.report.comments {
            if comment.action().removes() {
                removable += 1;
                *kinds.entry(comment.kind.as_str()).or_default() += 1;
            }
        }
        if removable > 0 {
            per_file.push((report_path(&file.path), removable));
        }
    }
    per_file.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    per_file.truncate(TOP_FILES);
    let mut document = json!({
        "version": 1,
        "operation": match operation {
            Operation::Check => "check",
            Operation::Scan => "scan",
            Operation::Diff(_) => "diff",
            Operation::Fix(Writes::Everything) => "fix",
            Operation::Fix(Writes::RewritesOnly) => "tidy",
        },
        "files_scanned": summary.files_scanned,
        "files_with_findings": summary.files_with_findings,
        "removable_comments": summary.removable_comments,
        "kept_comments": summary.kept_comments,
        "files_changed": summary.files_changed,
        "comments_removed": summary.comments_removed,
        "invalid_files": summary.invalid_files,
        "skipped_files": summary.skipped_by_reason.values().sum::<usize>() + summary.named_skips,
        "skipped_by_reason": summary.skipped_by_reason,
        "io_errors": summary.io_errors,
        "removable_by_kind": kinds,
        "top_files": per_file
            .into_iter()
            .map(|(path, removable)| json!({ "path": path, "removable": removable }))
            .collect::<Vec<_>>(),
    });
    if let Some(count) = denied_skips {
        document["denied_skips"] = json!(count);
    }
    let rendered =
        serde_json::to_string_pretty(&document).map_err(|error| output_failure(error.into()))?;
    std::fs::write(path, format!("{rendered}\n"))
        .with_context(|| format!("cannot write the run summary to {}", path.display()))
}
