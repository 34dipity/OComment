use crate::output::{
    Operation, OutputFormat, ProcessedFile, RenderOptions, Writes, source_excerpt, written_span,
};
use ocomment_core::{
    Age, ByteSpan, Comment, CommentKind, Disposition, Language, Policy, ShapeRule, SourceMap,
    StyleRule,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Decision {
    RustSummary,
    Promise,
    BesideCode,
    CommentedOutCode,
    ExplainsTheItemBelow,
    AtTheTopOfTheFile,
    AmongStatements,
    Expired { age: Age, limit: Age },
    TooLong { limit: usize },
    DocumentationTooLong { limit: usize },
    StricterThanTheKind { kind: CommentKind, keeps: Policy },
    Restyle { rule: StyleRule },
}

impl Decision {
    pub(crate) const fn removes(&self) -> bool {
        match self {
            Self::RustSummary | Self::Restyle { .. } => false,
            Self::Promise
            | Self::BesideCode
            | Self::CommentedOutCode
            | Self::ExplainsTheItemBelow
            | Self::AtTheTopOfTheFile
            | Self::AmongStatements
            | Self::Expired { .. }
            | Self::TooLong { .. }
            | Self::DocumentationTooLong { .. }
            | Self::StricterThanTheKind { .. } => true,
        }
    }

    #[must_use]
    pub fn instruction(&self, operation: Operation) -> String {
        match self {
            Self::RustSummary => "choose where the Rust summary ends".to_owned(),
            Self::Promise => "do what it promises, or delete it".to_owned(),
            Self::BesideCode => "move it above the code, or drop it".to_owned(),
            Self::CommentedOutCode => "delete it — the history has the code".to_owned(),
            Self::ExplainsTheItemBelow => "make it a documentation comment".to_owned(),
            Self::AtTheTopOfTheFile => "make it the file's documentation comment".to_owned(),
            Self::AmongStatements => "let the code say it, or tag it".to_owned(),
            Self::Expired { age, limit } => {
                format!("do it or drop it ({age} old, {limit} allowed)")
            }
            Self::DocumentationTooLong { limit } => format!(
                "shorten the documentation to {}",
                crate::output::plural(*limit, "line")
            ),
            Self::TooLong { limit } => format!(
                "shorten to {}, or move the rest into documentation",
                crate::output::plural(*limit, "line")
            ),
            Self::StricterThanTheKind { kind, keeps } => {
                format!("keep `{kind}` comments with `{keeps}`, or mean to remove them")
            }
            Self::Restyle { .. } if operation.is_tidy_preview() => {
                "use excerpts only for review and get the full patch with `--format human` for the same selection".to_owned()
            }
            Self::Restyle { .. } => {
                "apply the style changes to the selected comments".to_owned()
            }
        }
    }

    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::RustSummary => "rust-summary",
            Self::Promise => "promise",
            Self::BesideCode => "beside-code",
            Self::CommentedOutCode => "commented-out-code",
            Self::ExplainsTheItemBelow => "explains-the-item-below",
            Self::AtTheTopOfTheFile => "top-of-the-file",
            Self::AmongStatements => "among-statements",
            Self::Expired { .. } => "expired",
            Self::TooLong { .. } | Self::DocumentationTooLong { .. } => "too-long",
            Self::StricterThanTheKind { .. } => "stricter-than-the-kind",
            Self::Restyle { rule } => rule.as_str(),
        }
    }

    #[must_use]
    pub fn keep_route(&self, tags: &BTreeSet<String>, longest: usize) -> Option<String> {
        let named = |names: &BTreeSet<String>| {
            let list: Vec<String> = names.iter().map(|tag| format!("\"{tag}\"")).collect();
            format!("[policy.allow]\ntags = [{}]", list.join(", "))
        };
        match self {
            Self::Promise => Some(named(tags)),
            Self::BesideCode => Some("[policy.allow]\ntrailing = true".to_owned()),
            Self::AmongStatements | Self::AtTheTopOfTheFile | Self::ExplainsTheItemBelow => {
                Some("[policy.allow]\ntags = [\"NOTE\"]".to_owned())
            }
            Self::Expired { .. } => Some(format!(
                "[policy.allow.expiry]\n{} = \"...\"  # longer than the oldest above",
                tags.iter().next().map_or("TODO", String::as_str)
            )),
            Self::DocumentationTooLong { .. } => {
                Some(format!("[policy.allow]\nmax_doc_lines = {longest}"))
            }
            Self::TooLong { limit } => Some(format!(
                "[policy.allow]\nmax_lines = {longest}  # {limit} now, {longest} is the longest above"
            )),
            Self::StricterThanTheKind { keeps, .. } => {
                Some(format!("[policy]\nmode = \"{keeps}\""))
            }
            Self::Restyle { rule } => Some(match rule {
                StyleRule::Wrap => "[style]\nwrap = \"preserve\"".to_owned(),
                StyleRule::SpaceAfterMarker => "[style]\nspace_after_marker = false".to_owned(),
                StyleRule::TrailingWhitespace => "[style]\ntrailing_whitespace = true".to_owned(),
            }),
            Self::CommentedOutCode | Self::RustSummary => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub start: usize,
    pub end: usize,
    pub column: usize,
    pub beside: bool,
    pub first_line: usize,
    pub last_line: usize,
    pub comments: usize,
    counted_lines: Option<usize>,
    pub old: Vec<String>,
    pub new: Vec<String>,
    pub subject: Option<String>,
    pub tag: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub decision: Decision,
    pub items: Vec<Item>,
}

impl Group {
    #[must_use]
    pub fn comments(&self) -> usize {
        self.items.iter().map(|item| item.comments).sum()
    }

    #[must_use]
    pub fn keep_route(&self) -> Option<String> {
        let tags: BTreeSet<String> = self
            .items
            .iter()
            .filter_map(|item| item.tag.clone())
            .collect();
        let longest = self
            .items
            .iter()
            .filter_map(|item| item.counted_lines)
            .max()
            .unwrap_or(1);
        self.decision.keep_route(&tags, longest)
    }
}

const PROMISES: [&str; 5] = ["TODO", "FIXME", "HACK", "XXX", "BUG"];

const DOC_PREFIX: [(Language, &str); 8] = [
    (Language::Rust, "///"),
    (Language::C, "///"),
    (Language::Cpp, "///"),
    (Language::CSharp, "///"),
    (Language::Swift, "///"),
    (Language::Dart, "///"),
    (Language::Zig, "///"),
    (Language::Lua, "---"),
];

#[must_use]
pub fn plan(files: &[ProcessedFile], options: &RenderOptions) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let written = if options.applied && options.format == OutputFormat::Agent {
        options.operation.half()
    } else {
        None
    };
    for file in files {
        for (decision, item) in file_items(file, options.policy, written) {
            if !options
                .operation
                .reports_span(file, ByteSpan::new(item.start, item.end))
            {
                continue;
            }
            match groups.iter_mut().find(|group| group.decision == decision) {
                Some(group) => group.items.push(item),
                None => groups.push(Group {
                    decision,
                    items: vec![item],
                }),
            }
        }
    }
    groups.sort_by_key(|group| std::cmp::Reverse(group.comments()));
    groups
}

fn file_items(
    file: &ProcessedFile,
    policy: Policy,
    written: Option<Writes>,
) -> Vec<(Decision, Item)> {
    let map = written.map(|_| SourceMap::from_edits(file.source.len(), &file.result.edits));
    let source = if written.is_some() {
        file.result.output()
    } else {
        &file.source
    };
    let index = crate::output::LineIndex::new(source);
    let lines: Vec<_> = index.line_ranges().map(|range| &source[range]).collect();
    let mut runs: Vec<Run> = Vec::new();
    for comment in &file.result.report.comments {
        if written == Some(Writes::Everything) || !comment.action().removes() {
            runs.push(Run::BREAK);
            continue;
        }
        let span = map
            .as_ref()
            .map_or(comment.span, |m| written_span(m, comment.span));
        let Some(placed) = place(&lines, &index, comment, span) else {
            runs.push(Run::BREAK);
            continue;
        };
        match runs.last_mut() {
            Some(open)
                if open.comments > 0
                    && open.column == placed.column
                    && open.last + 1 == placed.first
                    && open.tag.is_none()
                    && placed.tag.is_none()
                    && open.placement == Placement::Standalone
                    && placed.placement == Placement::Standalone
                    && open.shape == placed.shape
                    && open.kind == placed.kind =>
            {
                open.last = placed.last;
                open.end = placed.end;
                open.comments += 1;
            }
            _ => runs.push(Run {
                start: placed.start,
                end: placed.end,
                first: placed.first,
                last: placed.last,
                column: placed.column,
                comments: 1,
                tag: placed.tag,
                shape: placed.shape,
                placement: placed.placement,
                kind: placed.kind,
            }),
        }
    }
    let mut items: Vec<(Decision, Item)> = runs
        .into_iter()
        .filter(|run| run.comments > 0)
        .filter_map(|run| item_of(file, &lines, run, policy))
        .collect();
    items.extend(style_decisions(file, &lines, &index, map.as_ref()));
    items
}

fn style_decisions(
    file: &ProcessedFile,
    lines: &[&[u8]],
    index: &crate::output::LineIndex,
    map: Option<&SourceMap>,
) -> Vec<(Decision, Item)> {
    let report = &file.result.report;
    let mut items: Vec<(usize, (Decision, Item))> = Vec::new();
    for diagnostic in &report.diagnostics {
        if diagnostic.is_rust_summary()
            && let Some(item) = style_item(
                file,
                lines,
                index,
                map.map_or(diagnostic.span, |m| written_span(m, diagnostic.span)),
                Decision::RustSummary,
                None,
            )
        {
            items.push((diagnostic.span.start, item));
        }
    }
    if map.is_some() {
        return items.into_iter().map(|(_, item)| item).collect();
    }
    for run in &report.runs {
        if let Some(item) = style_item(
            file,
            lines,
            index,
            run.span,
            Decision::Restyle { rule: run.rule },
            Some(&run.replacement),
        ) {
            items.push((run.span.start, item));
        }
    }
    for comment in &report.comments {
        let Disposition::Rewrite { rule, replacement } = comment.disposition() else {
            continue;
        };
        if report
            .runs
            .iter()
            .any(|run| run.span.start <= comment.span.start && comment.span.end <= run.span.end)
        {
            continue;
        }
        if let Some(item) = style_item(
            file,
            lines,
            index,
            comment.span,
            Decision::Restyle { rule: *rule },
            Some(replacement),
        ) {
            items.push((comment.span.start, item));
        }
    }
    items.sort_by_key(|(at, _)| *at);
    items.into_iter().map(|(_, item)| item).collect()
}

fn style_item(
    file: &ProcessedFile,
    lines: &[&[u8]],
    index: &crate::output::LineIndex,
    span: ocomment_core::ByteSpan,
    decision: Decision,
    replacement: Option<&[u8]>,
) -> Option<(Decision, Item)> {
    let (first, column) = index.line_column(span.start);
    let (last_line, last_column) = index.line_column(span.end);
    let last = if last_column == 1 {
        last_line.saturating_sub(1)
    } else {
        last_line
    };
    if first == 0 || last < first || last > lines.len() {
        return None;
    }
    let old = excerpts(lines.get(first - 1..last)?, column);
    let head = String::from_utf8_lossy(lines[first - 1].get(..column - 1)?);
    let new = replacement.map_or_else(Vec::new, |bytes| {
        let text = String::from_utf8_lossy(bytes);
        text.lines()
            .enumerate()
            .map(|(index, line)| {
                if index == 0 {
                    source_excerpt(&head, line)
                } else {
                    indented_excerpt(line)
                }
            })
            .collect()
    });
    Some((
        decision,
        Item {
            path: file.path.clone(),
            start: span.start,
            end: span.end,
            column,
            beside: !head.trim().is_empty(),
            first_line: first,
            last_line: last,
            comments: 1,
            counted_lines: None,
            old,
            new,
            subject: None,
            tag: None,
        },
    ))
}

#[derive(Eq, PartialEq)]
enum Placement {
    Standalone,
    AfterText,
    BeforeText,
}

struct Run {
    start: usize,
    end: usize,
    first: usize,
    last: usize,
    column: usize,
    comments: usize,
    tag: Option<String>,
    shape: Option<ShapeRule>,
    placement: Placement,
    kind: CommentKind,
}

impl Run {
    const BREAK: Self = Self {
        start: 0,
        end: 0,
        first: 0,
        last: 0,
        column: 0,
        comments: 0,
        tag: None,
        shape: None,
        placement: Placement::Standalone,
        kind: CommentKind::Line,
    };
}

fn indented_excerpt(line: &str) -> String {
    let rest = line.trim_start_matches([' ', '\t']);
    source_excerpt(&line[..line.len() - rest.len()], rest)
}

fn excerpts(lines: &[&[u8]], column: usize) -> Vec<String> {
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let offset = if index == 0 {
                column - 1
            } else {
                line.iter().take_while(|b| b.is_ascii_whitespace()).count()
            };
            let (head, body) = line.split_at(offset);
            source_excerpt(
                &String::from_utf8_lossy(head),
                &String::from_utf8_lossy(body),
            )
        })
        .collect()
}

fn item_of(
    file: &ProcessedFile,
    lines: &[&[u8]],
    run: Run,
    policy: Policy,
) -> Option<(Decision, Item)> {
    let source = lines.get(run.first - 1..run.last)?;
    let old = excerpts(source, run.column);
    let below = lines
        .get(run.last..)?
        .iter()
        .map(|line| String::from_utf8_lossy(line))
        .find(|line| !line.trim().is_empty());
    let body = body_of(lines[run.first - 1], run.column, run.end - run.start);
    let decision = if let Some(shape) = &run.shape {
        match shape {
            ShapeRule::Expired { age, limit, .. } => Decision::Expired {
                age: *age,
                limit: *limit,
            },
            ShapeRule::TooLong { limit, .. }
                if matches!(run.kind, CommentKind::DocLine | CommentKind::DocBlock) =>
            {
                Decision::DocumentationTooLong { limit: *limit }
            }
            ShapeRule::TooLong { limit, .. } => Decision::TooLong { limit: *limit },
            ShapeRule::Trailing => Decision::BesideCode,
            ShapeRule::Tagged { .. } => Decision::AmongStatements,
        }
    } else if let Some(keeps) = gentler_policy(run.kind, policy) {
        Decision::StricterThanTheKind {
            kind: run.kind,
            keeps,
        }
    } else if run.tag.is_some() {
        Decision::Promise
    } else if run.placement == Placement::AfterText {
        Decision::BesideCode
    } else if run.placement == Placement::BeforeText {
        Decision::AmongStatements
    } else if reads_as_code(&body) {
        Decision::CommentedOutCode
    } else if below.as_deref().is_some_and(opens_an_item) {
        Decision::ExplainsTheItemBelow
    } else if lines
        .get(..run.first - 1)?
        .iter()
        .all(|line| String::from_utf8_lossy(line).trim().is_empty())
    {
        Decision::AtTheTopOfTheFile
    } else {
        Decision::AmongStatements
    };
    let new = match (&decision, run.kind, doc_prefix(file.language)) {
        (Decision::ExplainsTheItemBelow, CommentKind::Line, Some(prefix)) => {
            promote(source, prefix)
        }
        _ => Vec::new(),
    };
    let subject = matches!(decision, Decision::ExplainsTheItemBelow)
        .then(|| below.as_deref().map(indented_excerpt))
        .flatten();
    Some((
        decision,
        Item {
            path: file.path.clone(),
            start: run.start,
            end: run.end,
            column: run.column,
            beside: run.placement != Placement::Standalone,
            first_line: run.first,
            last_line: run.last,
            comments: run.comments,
            counted_lines: if let Some(ShapeRule::TooLong { lines, .. }) = run.shape {
                Some(lines)
            } else {
                None
            },
            old,
            new,
            subject,
            tag: run.tag,
        },
    ))
}

struct Placed {
    start: usize,
    end: usize,
    first: usize,
    last: usize,
    column: usize,
    tag: Option<String>,
    shape: Option<ShapeRule>,
    placement: Placement,
    kind: CommentKind,
}

fn place(
    lines: &[&[u8]],
    index: &crate::output::LineIndex,
    comment: &Comment,
    span: ByteSpan,
) -> Option<Placed> {
    let (first, column) = index.line_column(span.start);
    let (last_line, last_column) = index.line_column(span.end);
    let last = if last_column == 1 {
        last_line.saturating_sub(1)
    } else {
        last_line
    };
    if first == 0 || last < first || last > lines.len() {
        return None;
    }
    let line = lines[first - 1];
    let tag = promise_tag(&body_of(line, column, span.len()));
    let placement = if !String::from_utf8_lossy(line.get(..column - 1)?)
        .trim()
        .is_empty()
    {
        Placement::AfterText
    } else if last_column > 1
        && !String::from_utf8_lossy(lines[last - 1].get(last_column - 1..)?)
            .trim()
            .is_empty()
    {
        Placement::BeforeText
    } else {
        Placement::Standalone
    };
    Some(Placed {
        start: span.start,
        end: span.end,
        first,
        last,
        column,
        tag,
        shape: comment.shape().cloned(),
        placement,
        kind: comment.kind,
    })
}

fn gentler_policy(kind: CommentKind, policy: Policy) -> Option<Policy> {
    let keeps = Policy::strongest_keeping(&[kind])?;
    (keeps != policy && !policy.keeps(kind)).then_some(keeps)
}

fn body_of(line: &[u8], column: usize, length: usize) -> String {
    let tail = line.get(column - 1..).unwrap_or_default();
    String::from_utf8_lossy(&tail[..tail.len().min(length)])
        .trim_start_matches(['/', '*', '#', '-', '<', '!', ';', '%', '\'', ' '])
        .trim()
        .to_owned()
}

fn promise_tag(body: &str) -> Option<String> {
    let word: String = body
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect::<String>()
        .to_ascii_uppercase();
    let rest = body.get(word.len()..).unwrap_or("");
    let bounded =
        rest.is_empty() || rest.starts_with([':', '(', '-', ' ', '!']) || rest.starts_with('\t');
    (bounded && PROMISES.contains(&word.as_str())).then_some(word)
}

fn reads_as_code(body: &str) -> bool {
    let trimmed = body.trim_end();
    trimmed.ends_with([';', '{', '}'])
        && !trimmed.ends_with(['.', '!', '?'])
        && trimmed.contains(|character: char| "=()".contains(character))
}

fn opens_an_item(line: &str) -> bool {
    const OPENERS: [&str; 16] = [
        "fn ",
        "struct ",
        "enum ",
        "trait ",
        "impl ",
        "type ",
        "const ",
        "mod ",
        "class ",
        "def ",
        "func ",
        "interface ",
        "public ",
        "private ",
        "protected ",
        "let ",
    ];
    let trimmed = line.trim_start();
    let without = [
        "pub ",
        "pub(crate) ",
        "export ",
        "async ",
        "static ",
        "unsafe ",
        "extern ",
        "default ",
        "final ",
        "abstract ",
    ]
    .iter()
    .fold(trimmed, |rest, prefix| {
        rest.strip_prefix(prefix).unwrap_or(rest).trim_start()
    });
    OPENERS.iter().any(|opener| without.starts_with(opener))
}

#[must_use]
pub fn doc_prefix(language: Language) -> Option<&'static str> {
    DOC_PREFIX
        .iter()
        .find(|(candidate, _)| *candidate == language)
        .map(|(_, prefix)| *prefix)
}

fn promote(lines: &[&[u8]], prefix: &str) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            let line = String::from_utf8_lossy(line);
            let rest = line.trim_start();
            let indent = &line[..line.len() - rest.len()];
            let body =
                rest.trim_start_matches(|c: char| !c.is_whitespace() && !c.is_alphanumeric());
            if body.len() == rest.len() {
                source_excerpt(indent, rest)
            } else {
                source_excerpt(indent, &format!("{prefix}{body}"))
            }
        })
        .collect()
}

impl Item {
    #[must_use]
    pub fn where_it_is(&self) -> String {
        let path = crate::output::sanitize_path(&self.path.to_string_lossy());
        let lines = if self.first_line == self.last_line {
            format!("{path}:{}", self.first_line)
        } else {
            format!("{path}:{}-{}", self.first_line, self.last_line)
        };
        if self.beside {
            format!("{lines}:{}", self.column)
        } else {
            lines
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_promise_ends_at_a_boundary() {
        assert_eq!(promise_tag("TODO: do it"), Some("TODO".to_owned()));
        assert_eq!(promise_tag("TODO(sam): do it"), Some("TODO".to_owned()));
        assert_eq!(promise_tag("todo"), Some("TODO".to_owned()));
        assert_eq!(promise_tag("TODOs are tracked elsewhere"), None);
        assert_eq!(promise_tag("the retry budget"), None);
    }

    #[test]
    fn code_is_told_from_prose_by_how_it_ends() {
        assert!(reads_as_code("self.width = width;"));
        assert!(reads_as_code("if (a) {"));
        assert!(!reads_as_code("the width, in cells"));
        assert!(!reads_as_code("we set self.width = width."));
    }

    #[test]
    fn an_item_is_told_from_a_statement() {
        assert!(opens_an_item("pub struct Budget {"));
        assert!(opens_an_item("    def render(self, text):"));
        assert!(opens_an_item("export class Panel {"));
        assert!(!opens_an_item("    self.width = width"));
        assert!(!opens_an_item("return false;"));
    }

    #[test]
    fn a_rewrite_keeps_the_indent_and_replaces_the_opener() {
        let lines = [b"    // a note".as_slice(), b"// another"];
        assert_eq!(
            promote(&lines, "///"),
            vec!["    /// a note".to_owned(), "/// another".to_owned()]
        );
    }
}
