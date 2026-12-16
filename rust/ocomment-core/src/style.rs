use crate::scanner::marker_bounds_with;
use crate::types::{StyleRule, StyleRules};

/// The delimiters a comment in this file opens and closes with.
///
/// Carried rather than guessed at.
/// A file read under a declarative profile opens its comments with the tokens the profile declares, and the built-in list knows `--` but not Haddock's `-- |`: a rule about the text written against the marker would have judged the space that belongs to the marker.
#[derive(Clone, Copy, Debug)]
pub struct Markers<'a> {
    /// Every token that may open a comment here, in any order.
    pub openers: &'a [&'a [u8]],
    /// Every token that may close one.
    pub closers: &'a [&'a [u8]],
}

impl Markers<'static> {
    /// What the built-in languages use.
    pub const BUILTIN: Self = Self {
        openers: crate::scanner::BUILTIN_OPENERS,
        closers: crate::scanner::BUILTIN_CLOSERS,
    };
}

/// Rewrite one comment's bytes under `rules`.
///
/// `raw` is the comment's complete bytes, delimiters included, exactly as [`Comment::span`](crate::Comment::span) delimits them.
/// The answer is `None` when the rules find nothing to change — which is the ordinary case, and the case a scan must be cheap in.
///
/// # Examples
///
/// ```
/// use ocomment_core::{Markers, StyleRule, StyleRules, restyle};
///
/// let rules = StyleRules {
///     space_after_marker: Some(true),
///     ..StyleRules::default()
/// };
/// let (rule, bytes) = restyle(b"//note", &rules, Markers::BUILTIN).unwrap();
/// assert_eq!(rule, StyleRule::SpaceAfterMarker);
/// assert_eq!(bytes, b"// note");
///
/// assert!(restyle(b"////////", &rules, Markers::BUILTIN).is_none());
/// ```
#[must_use]
pub fn restyle(
    raw: &[u8],
    rules: &StyleRules,
    markers: Markers<'_>,
) -> Option<(StyleRule, Vec<u8>)> {
    if rules.is_empty() || std::str::from_utf8(raw).is_err() {
        return None;
    }
    let mut bytes = raw.to_vec();
    let mut first = None;
    for rule in StyleRule::ALL {
        if !rule.asked_for_by(rules) {
            continue;
        }
        let next = match rule {
            StyleRule::Wrap => None,
            StyleRule::SpaceAfterMarker => space_after_marker(&bytes, markers),
            StyleRule::TrailingWhitespace => trailing_whitespace(&bytes),
        };
        if let Some(next) = next {
            bytes = next;
            first.get_or_insert(rule);
        }
    }
    first.map(|rule| (rule, bytes))
}

#[must_use]
pub(crate) fn reflow_run(
    source: &[u8],
    comments: &[crate::Comment],
    rules: &StyleRules,
    markers: Markers<'_>,
    tags: &[&str],
) -> Option<Vec<u8>> {
    if !rules.wrap.rewrites() {
        return None;
    }
    if let [only] = comments {
        let raw = source.get(only.span.start..only.span.end)?;
        if is_block(only.kind, raw, markers) {
            let replacement = reflow_block(raw, rules, markers)?;
            return reflow_block(&replacement, rules, markers)
                .is_none()
                .then_some(replacement);
        }
    }
    let (opener, indent, mut bodies) = take_apart(source, comments, markers)?;
    let opener = opener.as_slice();
    let tag = shared_tag(&bodies, tags)?;
    for body in &mut bodies {
        *body = body.get(tag.len()..)?;
    }
    let reflowed = crate::reflow::reflow(&bodies, rules.wrap)?;
    let marker = RunMarker::new(indent, opener);
    let terminator = run_terminator(source, comments);
    let mut bytes = Vec::with_capacity(source.len());
    for (index, body) in reflowed.iter().enumerate() {
        if index > 0 {
            bytes.extend_from_slice(terminator);
        }
        bytes.extend_from_slice(marker.line(index));
        if !body.is_empty() || !tag.is_empty() {
            bytes.push(b' ');
        }
        bytes.extend_from_slice(tag.as_bytes());
        bytes.extend_from_slice(body.as_bytes());
    }
    let span = crate::ByteSpan::new(comments.first()?.span.start, comments.last()?.span.end);
    (bytes != source.get(span.start..span.end)?).then_some(bytes)
}

pub(crate) fn is_block(kind: crate::CommentKind, raw: &[u8], markers: Markers<'_>) -> bool {
    use crate::CommentKind::{Block, DocBlock, HtmlComment};
    matches!(kind, Block | DocBlock | HtmlComment)
        || raw.contains(&b'\n')
        || markers.closers.iter().any(|closer| raw.ends_with(closer))
}

fn reflow_block(raw: &[u8], rules: &StyleRules, markers: Markers<'_>) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(raw).ok()?;
    if !text.contains('\n') || text.lines().any(|line| line.contains('\r')) {
        return None;
    }
    let opener = markers
        .openers
        .iter()
        .filter(|marker| raw.starts_with(marker))
        .max_by_key(|marker| marker.len())?;
    let closer = markers
        .closers
        .iter()
        .filter(|marker| raw.ends_with(marker))
        .max_by_key(|marker| marker.len())?;
    if raw.get(opener.len()) == opener.last() {
        return None;
    }
    let opener = std::str::from_utf8(opener).ok()?;
    let closer = std::str::from_utf8(closer).ok()?;
    let inner = text.get(opener.len()..text.len() - closer.len())?;
    let mut rows: Vec<&str> = inner.split('\n').collect();
    for row in &mut rows {
        *row = row.strip_suffix('\r').unwrap_or(row);
    }
    let (first, interior) = rows.split_first()?;
    if interior.is_empty() {
        return None;
    }
    let star = match opener {
        "/*!" => '*',
        _ => opener.chars().next_back()?,
    };
    let closer_alone = interior
        .last()?
        .trim()
        .trim_start_matches(star)
        .trim()
        .is_empty();
    let carrying = if closer_alone {
        interior.get(..interior.len() - 1)?
    } else {
        interior
    };
    let prefix = continuation_prefix(carrying, star)?;
    let mut bodies = Vec::with_capacity(rows.len());
    bodies.push(first.strip_prefix(' ').unwrap_or(first).trim_end());
    for row in carrying {
        let body = row.strip_prefix(prefix).unwrap_or(row.trim_start());
        let body = body.strip_prefix(' ').unwrap_or(body).trim_end();
        bodies.push(body);
    }
    let reflowed = crate::reflow::reflow(&bodies, rules.wrap)?;
    let terminator = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(text.len() + 16);
    for (index, body) in reflowed.iter().enumerate() {
        if index == 0 {
            out.push_str(opener);
            if !body.is_empty() {
                out.push(' ');
            }
        } else {
            out.push_str(terminator);
            if body.is_empty() {
                out.push_str(prefix.trim_end());
            } else {
                out.push_str(prefix);
                if !prefix.ends_with(' ') {
                    out.push(' ');
                }
            }
        }
        out.push_str(body);
    }
    if closer_alone {
        out.push_str(terminator);
        let indent = prefix
            .find(|character| character != ' ' && character != '\t')
            .map_or(prefix, |at| &prefix[..at]);
        out.push_str(indent);
        out.push_str(closer);
    } else {
        out.push(' ');
        out.push_str(closer);
    }
    (out.as_bytes() != raw).then(|| out.into_bytes())
}

fn continuation_prefix<'a>(interior: &[&'a str], star: char) -> Option<&'a str> {
    let carrying: Vec<&'a str> = interior
        .iter()
        .copied()
        .filter(|row| !row.trim().is_empty())
        .collect();
    let mut shared = *carrying.first()?;
    for row in carrying.iter().skip(1) {
        let common = shared
            .char_indices()
            .zip(row.chars())
            .take_while(|((_, left), right)| left == right)
            .last()
            .map_or(0, |((at, left), _)| at + left.len_utf8());
        shared = shared.get(..common)?;
    }
    let cut = shared
        .char_indices()
        .find(|(_, character)| *character != ' ' && *character != '\t' && *character != star)
        .map_or(shared.len(), |(at, _)| at);
    shared.get(..cut)
}

fn shared_tag<'a>(bodies: &[&'a str], tags: &[&str]) -> Option<&'a str> {
    let opening = |body: &'a str| -> Option<&'a str> {
        tags.iter()
            .copied()
            .chain(label(body))
            .filter_map(|tag| {
                let rest = body.get(..tag.len())?;
                (rest.eq_ignore_ascii_case(tag)).then(|| {
                    let rest = body.get(tag.len()..)?;
                    let rest = rest.strip_prefix('(').map_or(rest, |inner| {
                        inner.find(')').map_or(rest, |at| &inner[at + 1..])
                    });
                    let rest = rest.strip_prefix([':', '-', '.']).unwrap_or(rest);
                    let punctuation = body.len() - rest.len();
                    let spaces = rest.len() - rest.trim_start_matches(' ').len();
                    body.get(..punctuation + spaces)
                })
            })
            .flatten()
            .max_by_key(|found| found.len())
    };
    let Some(tag) = opening(bodies.first()?) else {
        return bodies
            .iter()
            .all(|body| opening(body).is_none())
            .then_some("");
    };
    bodies
        .iter()
        .all(|body| opening(body) == Some(tag))
        .then_some(tag)
}

fn label(body: &str) -> Option<&str> {
    let end = body.find(':')?;
    let word = body.get(..end)?;
    let next = body.as_bytes().get(end + 1);
    (word.len() >= 2
        && word.len() <= 16
        && word
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        && matches!(next, None | Some(b' ')))
    .then_some(word)
}

struct RunMarker {
    first: Vec<u8>,
    rest: Vec<u8>,
}

impl RunMarker {
    fn new(indent: &[u8], opener: &[u8]) -> Self {
        let mut rest = indent.to_vec();
        rest.extend_from_slice(opener);
        Self {
            first: opener.to_vec(),
            rest,
        }
    }

    fn line(&self, index: usize) -> &[u8] {
        if index == 0 { &self.first } else { &self.rest }
    }
}

fn take_apart<'a>(
    source: &'a [u8],
    comments: &[crate::Comment],
    markers: Markers<'_>,
) -> Option<(Vec<u8>, &'a [u8], Vec<&'a str>)> {
    let mut opener: Option<&[u8]> = None;
    let mut indentation: Option<&[u8]> = None;
    let mut lines = Vec::with_capacity(comments.len());
    for comment in comments {
        let raw = source.get(comment.span.start..comment.span.end)?;
        if raw.contains(&b'\n') || markers.closers.iter().any(|closer| raw.ends_with(closer)) {
            return None;
        }
        let text = std::str::from_utf8(raw).ok()?;
        let found = markers
            .openers
            .iter()
            .filter(|marker| raw.starts_with(marker))
            .max_by_key(|marker| marker.len())?;
        if raw.get(found.len()) == found.last() {
            return None;
        }
        if *opener.get_or_insert(found) != *found {
            return None;
        }
        let start = line_start(source, comment.span.start);
        let indent = source.get(start..comment.span.start)?;
        if !indent.iter().all(u8::is_ascii_whitespace) {
            return None;
        }
        if *indentation.get_or_insert(indent) != indent {
            return None;
        }
        let rest = text.get(found.len()..)?;
        lines.push(
            rest.strip_prefix(' ')
                .or_else(|| rest.strip_prefix('\t'))
                .unwrap_or(rest)
                .trim_end(),
        );
    }
    Some((opener?.to_vec(), indentation?, lines))
}

fn line_start(source: &[u8], offset: usize) -> usize {
    source[..offset.min(source.len())]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |at| at + 1)
}

fn run_terminator<'a>(source: &'a [u8], comments: &[crate::Comment]) -> &'a [u8] {
    let after = comments.first().map_or(0, |comment| comment.span.end);
    let carriage = source
        .get(after..)
        .and_then(|rest| rest.iter().position(|byte| *byte == b'\n'))
        .is_some_and(|at| at > 0 && source[after + at - 1] == b'\r');
    if carriage { b"\r\n" } else { b"\n" }
}

fn space_after_marker(raw: &[u8], markers: Markers<'_>) -> Option<Vec<u8>> {
    let (start, end) = marker_bounds_with(raw, markers.openers, markers.closers);
    if start == 0 || start >= end {
        return None;
    }
    let first = raw.get(start)?;
    if first.is_ascii_whitespace() || first.is_ascii_punctuation() {
        return None;
    }
    let mut bytes = Vec::with_capacity(raw.len() + 1);
    bytes.extend_from_slice(&raw[..start]);
    bytes.push(b' ');
    bytes.extend_from_slice(&raw[start..]);
    Some(bytes)
}

fn trailing_whitespace(raw: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(raw.len());
    let mut changed = false;
    let mut line = 0;
    for index in 0..=raw.len() {
        let terminator = index == raw.len() || raw[index] == b'\n';
        if !terminator {
            continue;
        }
        let mut stop = index;
        if stop > line && raw[stop - 1] == b'\r' {
            stop -= 1;
        }
        let carriage = stop != index;
        let kept = trim_end(&raw[line..stop]);
        changed |= kept.len() != stop - line;
        bytes.extend_from_slice(kept);
        if carriage {
            bytes.push(b'\r');
        }
        if index < raw.len() {
            bytes.push(b'\n');
        }
        line = index + 1;
    }
    changed.then_some(bytes)
}

fn trim_end(line: &[u8]) -> &[u8] {
    let mut end = line.len();
    while end > 0 && matches!(line[end - 1], b' ' | b'\t' | 0x0b | 0x0c) {
        end -= 1;
    }
    &line[..end]
}

const fn is_a_document(language: crate::Language) -> bool {
    match language {
        crate::Language::Markdown => true,
        crate::Language::Rust
        | crate::Language::Ocaml
        | crate::Language::C
        | crate::Language::Cpp
        | crate::Language::Go
        | crate::Language::Java
        | crate::Language::JavaScript
        | crate::Language::TypeScript
        | crate::Language::Python
        | crate::Language::Shell
        | crate::Language::Html
        | crate::Language::Css
        | crate::Language::Jsonc
        | crate::Language::Sql
        | crate::Language::Kotlin
        | crate::Language::Toml
        | crate::Language::Lua
        | crate::Language::Yaml
        | crate::Language::Php
        | crate::Language::Ruby
        | crate::Language::Zig
        | crate::Language::R
        | crate::Language::Dart
        | crate::Language::Swift
        | crate::Language::CSharp
        | crate::Language::Scala
        | crate::Language::Vue
        | crate::Language::Svelte
        | crate::Language::Perl
        | crate::Language::Haskell
        | proof_languages!()
        | automation_languages!()
        | crate::Language::Unknown => false,
    }
}

#[must_use]
pub(crate) fn document_runs(
    source: &[u8],
    language: crate::Language,
    comments: &[crate::Comment],
    rules: &StyleRules,
) -> Vec<crate::ProseRun> {
    if !is_a_document(language) || !rules.wrap.rewrites() {
        return Vec::new();
    }
    let Ok(text) = std::str::from_utf8(source) else {
        return Vec::new();
    };
    let terminator = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut runs = Vec::new();
    let mut block: Vec<(usize, &str)> = Vec::new();
    let mut fenced = false;
    let mut front_matter = false;
    let mut offset = 0;
    for (number, raw) in text.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let start = offset;
        offset += raw.len() + 1;
        if number == 0 && line.trim_end() == "---" {
            front_matter = true;
            continue;
        }
        if front_matter {
            front_matter = !matches!(line.trim_end(), "---" | "...");
            continue;
        }
        let fence = crate::reflow::fence_marker(line).is_some();
        let inside_a_comment = comments
            .iter()
            .any(|comment| comment.span.start < start + line.len() && start < comment.span.end);
        if fence || fenced || inside_a_comment || line.trim().is_empty() {
            flush_block(&mut runs, &mut block, terminator, rules);
            if fence {
                fenced = !fenced;
            }
            continue;
        }
        block.push((start, line));
    }
    flush_block(&mut runs, &mut block, terminator, rules);
    runs
}

fn flush_block(
    runs: &mut Vec<crate::ProseRun>,
    block: &mut Vec<(usize, &str)>,
    terminator: &str,
    rules: &StyleRules,
) {
    let held = std::mem::take(block);
    let Some((first, _)) = held.first().copied() else {
        return;
    };
    let lines: Vec<&str> = held.iter().map(|(_, line)| *line).collect();
    let Some(reflowed) = crate::reflow::reflow(&lines, rules.wrap) else {
        return;
    };
    let (last, text) = held.last().copied().expect("the block is not empty");
    runs.push(crate::ProseRun {
        span: crate::ByteSpan::new(first, last + text.len()),
        origin: crate::ProseOrigin::Document,
        rule: crate::StyleRule::Wrap,
        replacement: reflowed.join(terminator).into_bytes(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(space: bool, trailing: bool) -> StyleRules {
        StyleRules {
            wrap: crate::Wrap::Preserve,
            space_after_marker: space.then_some(true),
            trailing_whitespace: trailing.then_some(false),
        }
    }

    #[test]
    fn a_rule_nobody_asked_for_changes_nothing() {
        assert!(restyle(b"//note   ", &StyleRules::default(), Markers::BUILTIN).is_none());
    }

    #[test]
    fn the_recorded_rule_is_the_first_one_that_found_something() {
        let (rule, bytes) = restyle(b"//note   ", &rules(true, true), Markers::BUILTIN).unwrap();
        assert_eq!(rule, StyleRule::SpaceAfterMarker);
        assert_eq!(bytes, b"// note");

        let (rule, bytes) = restyle(b"// note   ", &rules(true, true), Markers::BUILTIN).unwrap();
        assert_eq!(rule, StyleRule::TrailingWhitespace);
        assert_eq!(bytes, b"// note");
    }

    #[test]
    fn a_ruler_is_not_a_comment_missing_its_space() {
        for ruler in [
            b"////////".as_slice(),
            b"#######",
            b"//--------",
            b"/*!",
            b"(**",
        ] {
            assert!(
                restyle(ruler, &rules(true, false), Markers::BUILTIN).is_none(),
                "{ruler:?}"
            );
        }
    }

    #[test]
    fn a_marker_with_nothing_after_it_is_left_alone() {
        assert!(restyle(b"//", &rules(true, false), Markers::BUILTIN).is_none());
        assert!(restyle(b"#", &rules(true, false), Markers::BUILTIN).is_none());
    }

    #[test]
    fn every_marker_the_stripper_knows_is_reached() {
        for (raw, want) in [
            (b"///note".as_slice(), b"/// note".as_slice()),
            (b"//!note", b"//! note"),
            (b"#note", b"# note"),
            (b"--note", b"-- note"),
            (b";note", b"; note"),
            (b"%note", b"% note"),
            (b"/**note*/", b"/** note*/"),
            (b"<!--note-->", b"<!-- note-->"),
        ] {
            let (_, bytes) = restyle(raw, &rules(true, false), Markers::BUILTIN).unwrap();
            assert_eq!(bytes, want, "{raw:?}");
        }
    }

    #[test]
    fn every_line_of_a_block_loses_its_trailing_space() {
        let (_, bytes) = restyle(
            b"/* one  \n * two\t\n */",
            &rules(false, true),
            Markers::BUILTIN,
        )
        .unwrap();
        assert_eq!(bytes, b"/* one\n * two\n */");
    }

    #[test]
    fn a_crlf_comment_keeps_its_endings() {
        let (_, bytes) = restyle(
            b"/* one  \r\n * two  \r\n */",
            &rules(false, true),
            Markers::BUILTIN,
        )
        .unwrap();
        assert_eq!(bytes, b"/* one\r\n * two\r\n */");
    }

    #[test]
    fn bytes_that_are_not_utf8_are_never_rewritten() {
        assert!(restyle(b"//\xff\xfe   ", &rules(true, true), Markers::BUILTIN).is_none());
    }

    #[test]
    fn restyling_twice_is_restyling_once() {
        let rules = rules(true, true);
        for raw in [
            b"//note   ".as_slice(),
            b"/* one  \n * two  \n */",
            b"//! doc\t",
            b"#x",
        ] {
            let (_, once) = restyle(raw, &rules, Markers::BUILTIN).unwrap();
            assert!(
                restyle(&once, &rules, Markers::BUILTIN).is_none(),
                "{raw:?}"
            );
        }
    }
}
