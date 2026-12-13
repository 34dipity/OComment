use super::{
    ByteSpan, Comment, CommentKind, Dialect, Scanner, block_end, byte_order_mark_width,
    consume_newline, find_subslice, line_end, starts,
};
use crate::{haskell_rules, transform::utf8_character};
use std::sync::LazyLock;

#[derive(Clone, Copy)]
enum LineEnding {
    Report,
    Ghc,
}

impl LineEnding {
    fn end(self, bytes: &[u8], start: usize) -> usize {
        let body = &bytes[start..];
        let width = match self {
            Self::Report => memchr::memchr3(b'\r', b'\n', 12, body),
            Self::Ghc => memchr::memchr(b'\n', body)
                .map(|n| if body[..n].ends_with(b"\r") { n - 1 } else { n }),
        };
        width.map_or(bytes.len(), |n| start + n)
    }
}

impl Scanner<'_> {
    pub(super) fn scan_haskell(&mut self) {
        let source = self.source;
        let projection = if self.options.dialect == Dialect::LiterateHaskell {
            match unlit(source) {
                Ok(code) => Some(code),
                Err(start) => {
                    self.error(
                        "lexical-ambiguity",
                        "unmatched literate Haskell code delimiter",
                        ByteSpan::new(start, source.len()),
                    );
                    return;
                }
            }
        } else {
            None
        };
        let view = projection.as_ref();
        let prepared = self.diagnostics.len();
        self.scan_haskell_lines(view, LineEnding::Report);
        if self.diagnostics.len() == prepared
            && (source.contains(&12) || source.windows(2).any(|s| s[0] == b'\r' && s[1] != b'\n'))
        {
            let primary = std::mem::take(&mut self.comments);
            self.scan_haskell_lines(view, LineEnding::Ghc);
            retain_shared(&mut self.comments, &primary);
        }
        if self.diagnostics.len() == prepared {
            self.check_spliced_lines(view.map_or(source, |code| code.bytes.as_slice()));
        }
    }

    fn check_spliced_lines(&mut self, code: &[u8]) {
        let splices: Vec<_> = memchr::memchr_iter(b'\\', code)
            .filter_map(|start| {
                let first = start + 1;
                let end = first
                    + code[first..]
                        .iter()
                        .position(|byte| !splice_padding(byte))?;
                matches!(code.get(end), Some(b'\r' | b'\n'))
                    .then(|| ByteSpan::new(start, consume_newline(code, end)))
            })
            .collect();
        if splices.is_empty() {
            return;
        }
        let mut joined = Vec::with_capacity(code.len());
        let mut cursor = 0;
        for span in &splices {
            joined.extend_from_slice(&code[cursor..span.start]);
            cursor = span.end;
        }
        joined.extend_from_slice(&code[cursor..]);
        let mut logical = Scanner::child(
            &joined,
            self.language,
            self.options.clone(),
            self.patterns.clone(),
            0,
        );
        logical.scan_haskell_lines(None, LineEnding::Ghc);
        let mut gaps = splices.iter().peekable();
        let mut removed = 0;
        let mut candidates = logical.comments.iter().peekable();
        self.comments.retain(|comment| {
            if comment.kind == CommentKind::LoadBearing && !comment.action().removes() {
                return true;
            }
            let start = comment.span.start - self.offset;
            let end = comment.span.end - self.offset;
            while let Some(gap) = gaps.next_if(|gap| gap.end <= start) {
                removed += gap.end - gap.start;
            }
            if gaps.peek().is_some_and(|gap| gap.start < end) {
                return false;
            }
            while candidates
                .next_if(|item| item.span.start < start - removed)
                .is_some()
            {}
            candidates.peek().is_some_and(|other| {
                other.span == ByteSpan::new(start - removed, end - removed)
                    && other.kind == comment.kind
            })
        });
    }

    fn scan_haskell_lines(&mut self, view: Option<&Literate>, ending: LineEnding) {
        let prepared = self.diagnostics.len();
        self.scan_haskell_strings(view, ending, true);
        if find_subslice(self.source, b"\"\"\"").is_some() {
            self.alternative(prepared, |scanner| {
                scanner.scan_haskell_strings(view, ending, false)
            });
        }
    }

    fn alternative(&mut self, prepared: usize, scan: impl FnOnce(&mut Self)) {
        let primary = std::mem::take(&mut self.comments);
        let errors = self.diagnostics.split_off(prepared);
        scan(self);
        if self.diagnostics.len() > prepared {
            self.comments = primary;
            self.diagnostics.truncate(prepared);
            self.diagnostics.extend(errors);
        } else if errors.is_empty() {
            retain_shared(&mut self.comments, &primary);
        }
    }

    fn scan_haskell_strings(
        &mut self,
        view: Option<&Literate>,
        ending: LineEnding,
        multiline: bool,
    ) {
        let prepared = self.diagnostics.len();
        if self.scan_haskell_code(view, ending, Reading::Raw, multiline) {
            for reading in [Reading::Template, Reading::List] {
                self.alternative(prepared, |scanner| {
                    scanner.scan_haskell_code(view, ending, reading, multiline);
                });
            }
        }
    }

    fn scan_haskell_code(
        &mut self,
        projection: Option<&Literate>,
        ending: LineEnding,
        reading: Reading,
        mut multiline: bool,
    ) -> bool {
        let mut template = matches!(reading, Reading::Template);
        let mut quasi = matches!(reading, Reading::List).then_some(false);
        let source = self.source;
        let bytes = projection.map_or(source, |p| p.bytes.as_slice());
        let mut uncertain = false;
        let mut brackets = Vec::new();
        let mut pos = byte_order_mark_width(source);
        let mut header = true;
        let mut pending_argument = false;
        let mut continuation = None;
        if starts(bytes, pos, b"#!") {
            let end = line_end(bytes, pos);
            self.add_comment(pos, end, CommentKind::Shebang);
            pos = end;
        }
        while pos < bytes.len() {
            if bytes[pos].is_ascii_whitespace() {
                pos += 1;
                continue;
            }
            let start = pos;
            if starts(bytes, pos, b"{-") {
                let pragma = starts(bytes, pos, b"{-#");
                let (end, closed) = if pragma {
                    pragma_end(bytes, pos, multiline)
                } else {
                    block_end(bytes, pos, b"{-", b"-}", true)
                };
                if !closed {
                    self.error(
                        "unterminated-comment",
                        "unterminated Haskell block comment",
                        ByteSpan::new(pos, end),
                    );
                    break;
                }
                let raw = &bytes[pos..end];
                if header && pragma {
                    read_extensions(
                        raw,
                        &mut template,
                        &mut quasi,
                        &mut multiline,
                        &mut pending_argument,
                    );
                }
                let kind = if pragma
                    || raw.starts_with(b"{-@")
                    || line_marker(raw).is_some()
                    || (header && script_directive(raw).is_some())
                {
                    CommentKind::LoadBearing
                } else if haddock(&raw[2..]) {
                    CommentKind::DocBlock
                } else {
                    CommentKind::Block
                };
                self.add_comment(start, end, kind);
                if let Some(code) = projection
                    && let Some(comment) = self.comments.last_mut()
                {
                    comment.literate_gaps = code.gaps_in(start, end);
                }
                pos = end;
                continue;
            }
            let run = symbol_end(bytes, pos);
            if haskell_rules::opens_comment(&bytes[pos..run]) {
                let end = ending.end(bytes, run);
                let raw = &bytes[start..end];
                let kind = if header && script_directive(raw).is_some() {
                    CommentKind::LoadBearing
                } else if continuation == Some(start) || haddock(&bytes[run..end]) {
                    CommentKind::DocLine
                } else {
                    CommentKind::Line
                };
                self.add_comment(start, end, kind);
                pos = end;
                if kind == CommentKind::DocLine && end < bytes.len() {
                    pos = consume_newline(bytes, end);
                    while matches!(bytes.get(pos), Some(b' ' | b'\t')) {
                        pos += 1;
                    }
                    continuation = Some(pos);
                }
                continue;
            }
            header = false;
            if run > pos {
                pos = run;
            } else if bytes[pos] == b'"' {
                let Some(end) = string_end(bytes, pos, multiline) else {
                    self.error(
                        "unterminated-string",
                        "unterminated Haskell string",
                        ByteSpan::new(pos, bytes.len()),
                    );
                    break;
                };
                pos = end;
            } else if bytes[pos] == b'\'' {
                pos = character_end(bytes, pos).unwrap_or(pos + 1);
            } else if bytes[pos] == b'['
                && let Some(body) = quasiquote_body(bytes, pos)
            {
                if template && matches!(&bytes[pos + 1..body - 1], b"e" | b"d" | b"p" | b"t") {
                    brackets.push((pos, true));
                    pos = body;
                    continue;
                }
                if quasi == Some(false) {
                    brackets.push((pos, false));
                    pos += 1;
                    continue;
                }
                uncertain = true;
                let Some(length) = find_subslice(&bytes[body..], b"|]") else {
                    if quasi.is_none() && bytes[body..].contains(&b']') {
                        quasi = Some(false);
                        brackets.push((pos, false));
                        pos += 1;
                        continue;
                    }
                    self.error(
                        "lexical-ambiguity",
                        "uncertain Haskell quotation boundary",
                        ByteSpan::new(pos, bytes.len()),
                    );
                    return false;
                };
                pos = body + length + 2;
            } else if bytes[pos] == b'[' && !brackets.is_empty() {
                brackets.push((pos, false));
                pos += 1;
            } else if bytes[pos] == b']'
                && let Some(&(start, quote)) = brackets.last()
            {
                if !quote || (pos > start + 3 && bytes[pos - 1] == b'|') {
                    brackets.pop();
                }
                pos += 1;
            } else {
                pos = identifier_end(bytes, pos).unwrap_or(pos + 1);
            }
        }
        if pos >= bytes.len()
            && let Some(&(start, _)) = brackets.first()
        {
            self.error(
                "lexical-ambiguity",
                "uncertain Haskell quotation boundary",
                ByteSpan::new(start, bytes.len()),
            );
        }
        uncertain
    }
}

fn retain_shared(known: &mut Vec<Comment>, alternative: &[Comment]) {
    let mut other = alternative.iter().peekable();
    known.retain(|comment| {
        while other
            .peek()
            .is_some_and(|item| item.span.start < comment.span.start)
        {
            other.next();
        }
        other.peek() == Some(&comment)
    });
}

fn identifier_end(bytes: &[u8], start: usize) -> Option<usize> {
    static IDENTIFIER: LazyLock<regex::bytes::Regex> = LazyLock::new(|| {
        regex::bytes::Regex::new(r"\A[\p{L}\p{M}\p{N}_']+").expect("valid identifier characters")
    });
    IDENTIFIER
        .find(&bytes[start..])
        .map(|word| start + word.end())
}

fn symbol_end(bytes: &[u8], mut pos: usize) -> usize {
    static UNICODE: LazyLock<regex::bytes::Regex> = LazyLock::new(|| {
        regex::bytes::Regex::new(r"\A[\p{P}\p{S}]").expect("valid Unicode symbol classes")
    });
    while let Some(&byte) = bytes.get(pos) {
        if haskell_rules::ascii_symbol(byte) {
            pos += 1;
        } else if !byte.is_ascii()
            && let Some(symbol) = UNICODE.find(&bytes[pos..])
        {
            pos += symbol.end();
        } else {
            break;
        }
    }
    pos
}

fn haddock(body: &[u8]) -> bool {
    matches!(
        body.trim_ascii_start().first(),
        Some(b'|' | b'^' | b'$' | b'*')
    )
}

fn splice_padding(byte: &u8) -> bool {
    matches!(byte, b' ' | b'\t' | 11 | 12)
}

pub(crate) fn guards_line_splice(source: &[u8], start: usize, end: usize) -> bool {
    let ends_in_backslash =
        |bytes: &[u8]| bytes.iter().rev().find(|byte| !splice_padding(byte)) == Some(&b'\\');
    let raw = &source[start..end];
    let line = raw.starts_with(b"--");
    if !line && !raw.starts_with(b"{-") {
        return false;
    }
    let rest = &source[end..];
    let next = rest
        .iter()
        .position(|byte| !splice_padding(byte))
        .unwrap_or(rest.len());
    let tail = &rest[next..];
    let newline = matches!(tail.first(), Some(b'\r' | b'\n'));
    let first_end = line_end(raw, 0);
    (line && (newline || first_end < raw.len()) && ends_in_backslash(&raw[..first_end]))
        || (ends_in_backslash(&source[..start])
            && (newline
                || tail.is_empty()
                || tail.starts_with(b"--")
                || tail.starts_with(b"{-")
                || first_end < raw.len()))
}

pub(crate) fn line_marker(raw: &[u8]) -> Option<&'static str> {
    raw.split(|&byte| byte == b'\n')
        .skip(1)
        .find_map(|line| match line {
            [b'#', b'0'..=b'9', ..] | [b'#', b' ', b'0'..=b'9', ..] => Some("#"),
            _ if line.starts_with(b"#line") => Some("#line"),
            _ => None,
        })
}

pub(super) fn directive(raw: &[u8]) -> Option<&'static str> {
    if raw.starts_with(b"{-@") {
        return Some("{-@");
    }
    if raw.starts_with(b"{-#") {
        return Some("{-#");
    }
    line_marker(raw).or_else(|| script_directive(raw))
}

fn script_directive(raw: &[u8]) -> Option<&'static str> {
    let block = raw.strip_prefix(b"{-");
    let body = block
        .or_else(|| raw.strip_prefix(b"--"))?
        .trim_ascii_start();
    if block.is_some() && (body.starts_with(b"cabal:") || body.starts_with(b"project:")) {
        return Some(if body.starts_with(b"cabal:") {
            "cabal:"
        } else {
            "project:"
        });
    }
    let args = body.strip_prefix(b"stack")?;
    args.first()
        .is_some_and(u8::is_ascii_whitespace)
        .then_some("stack")
}

enum Reading {
    Raw,
    Template,
    List,
}

fn pragma_word<'a>(input: &mut &'a [u8], comma: bool) -> Option<&'a [u8]> {
    let separator = |b: u8| b.is_ascii_whitespace() || b == 11 || (comma && b == b',');
    let start = input.iter().position(|&b| !separator(b))?;
    let mut end = start;
    while let Some(&byte) = input.get(end) {
        if separator(byte) {
            break;
        }
        end = if byte == b'"' {
            string_end(input, end, false)?
        } else {
            end + 1
        };
    }
    let word = &input[start..end];
    *input = &input[end..];
    Some(word)
}

fn unquote_flag(word: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    use std::borrow::Cow;
    let Some(inner) = word.strip_prefix(b"\"").and_then(|s| s.strip_suffix(b"\"")) else {
        return Cow::Borrowed(word);
    };
    if !inner.contains(&b'\\') {
        return Cow::Borrowed(inner);
    }
    let mut name = Vec::with_capacity(inner.len());
    let mut pos = 0;
    while let Some(&byte) = inner.get(pos) {
        pos += 1;
        if byte != b'\\' {
            name.push(byte);
            continue;
        }
        if inner.get(pos) == Some(&b'&') {
            pos += 1;
            continue;
        }
        if let Some(width) = gap_width(inner, pos) {
            pos += width;
            while let Some(width) = gap_width(inner, pos) {
                pos += width;
            }
            if inner.get(pos) != Some(&b'\\') {
                return Cow::Borrowed(word);
            }
            pos += 1;
            continue;
        }
        let radix = match inner.get(pos) {
            Some(b'o') => {
                pos += 1;
                8
            }
            Some(b'x') => {
                pos += 1;
                16
            }
            _ => 10,
        };
        let start = pos;
        let mut value = 0;
        while let Some(digit) = inner.get(pos).and_then(|b| char::from(*b).to_digit(radix)) {
            value = value * radix + digit;
            if value > 127 {
                return Cow::Borrowed(word);
            }
            pos += 1;
        }
        if pos == start {
            return Cow::Borrowed(word);
        }
        name.push(value as u8);
    }
    Cow::Owned(name)
}

fn ghc_flag_takes_argument(flag: &[u8]) -> bool {
    matches!(
        flag,
        b"-#include"
            | b"-H"
            | b"-ddump-file-prefix"
            | b"-dep-makefile"
            | b"-dep-suffix"
            | b"-dinline-check"
            | b"-drule-check"
            | b"-dumpdir"
            | b"-dylib-install-name"
            | b"-dynhisuf"
            | b"-dynload"
            | b"-dyno"
            | b"-dynohi"
            | b"-dynosuf"
            | b"-exclude-module"
            | b"-fblock-layout-weights"
            | b"-ffrontend-opt"
            | b"-fghci-browser-host"
            | b"-fghci-browser-playwright-browser-type"
            | b"-fghci-browser-playwright-launch-opts"
            | b"-fghci-browser-puppeteer-launch-opts"
            | b"-fplugin"
            | b"-fplugin-library"
            | b"-fplugin-opt"
            | b"-fprof-callers"
            | b"-framework"
            | b"-framework-path"
            | b"-ghci-script"
            | b"-ghcversion-file"
            | b"-haddock-opts"
            | b"-hcsuf"
            | b"-hidir"
            | b"-hiedir"
            | b"-hiesuf"
            | b"-hisuf"
            | b"-hpcdir"
            | b"-instantiated-with"
            | b"-interactive-print"
            | b"-jsem"
            | b"-l"
            | b"-main-is"
            | b"-o"
            | b"-odir"
            | b"-ohi"
            | b"-optCmmP"
            | b"-optF"
            | b"-optJSP"
            | b"-optL"
            | b"-optP"
            | b"-opta"
            | b"-optc"
            | b"-optcxx"
            | b"-opti"
            | b"-optl"
            | b"-optlas"
            | b"-optlc"
            | b"-optlm"
            | b"-optlo"
            | b"-optwindres"
            | b"-osuf"
            | b"-outputdir"
            | b"-pgmCmmP"
            | b"-pgmF"
            | b"-pgmJSP"
            | b"-pgmL"
            | b"-pgmP"
            | b"-pgma"
            | b"-pgmar"
            | b"-pgmc"
            | b"-pgmcxx"
            | b"-pgmi"
            | b"-pgminstall_name_tool"
            | b"-pgml"
            | b"-pgmlas"
            | b"-pgmlc"
            | b"-pgmlm"
            | b"-pgmlo"
            | b"-pgmotool"
            | b"-pgmranlib"
            | b"-pgms"
            | b"-pgmwindres"
            | b"-stubdir"
            | b"-this-component-id"
            | b"-tmpdir"
            | b"-with-rtsopts"
    )
}

fn read_extensions(
    raw: &[u8],
    template: &mut bool,
    quasi: &mut Option<bool>,
    multiline: &mut bool,
    pending_argument: &mut bool,
) {
    let mut input = &raw[3..raw.len() - 3];
    let prefix = match pragma_word(&mut input, false) {
        Some(name) if name.eq_ignore_ascii_case(b"LANGUAGE") => b"".as_slice(),
        Some(name)
            if name.eq_ignore_ascii_case(b"OPTIONS_GHC")
                || name.eq_ignore_ascii_case(b"OPTIONS") =>
        {
            b"-X"
        }
        _ => return,
    };
    let mut comma = prefix.is_empty();
    if let (false, [b'[', list @ .., b']']) = (comma, input.trim_ascii()) {
        input = list;
        comma = true;
    }
    while let Some(word) = pragma_word(&mut input, comma) {
        let word = unquote_flag(word);
        if std::mem::take(pending_argument) {
            continue;
        }
        if !prefix.is_empty() && ghc_flag_takes_argument(&word) {
            *pending_argument = true;
            continue;
        }
        let Some(name) = word.strip_prefix(prefix) else {
            continue;
        };
        match name {
            b"TemplateHaskell" | b"TemplateHaskellQuotes" => *template = true,
            b"NoTemplateHaskellQuotes" => *template = false,
            b"QuasiQuotes" => *quasi = Some(true),
            b"NoQuasiQuotes" => *quasi = Some(false),
            b"MultilineStrings" => *multiline = true,
            b"NoMultilineStrings" => *multiline = false,
            _ => {}
        }
    }
}

fn pragma_end(bytes: &[u8], start: usize, multiline: bool) -> (usize, bool) {
    let mut cursor = start + 3;
    while cursor < bytes.len() {
        if starts(bytes, cursor, b"#-}") {
            return (cursor + 3, true);
        }
        if bytes[cursor] == b'"' {
            cursor = string_end(bytes, cursor, multiline).unwrap_or(bytes.len());
        } else {
            cursor += 1;
        }
    }
    (bytes.len(), false)
}

fn gap_width(bytes: &[u8], pos: usize) -> Option<usize> {
    let byte = *bytes.get(pos)?;
    if byte.is_ascii() {
        return char::from(byte).is_whitespace().then_some(1);
    }
    let (character, width) = utf8_character(bytes, pos, bytes.len())?;
    character.is_whitespace().then_some(width)
}

fn string_end(bytes: &[u8], start: usize, multiline: bool) -> Option<usize> {
    let quotes = if multiline && starts(bytes, start, b"\"\"\"") {
        3
    } else {
        1
    };
    let mut pos = start + quotes;
    while let Some(&byte) = bytes.get(pos) {
        match byte {
            b'"' if starts(bytes, pos, &bytes[start..start + quotes]) => return Some(pos + quotes),
            b'\\' => {
                pos += 1;
                if *bytes.get(pos)? == b'^' && matches!(bytes.get(pos + 1), Some(b'@'..=b'_')) {
                    pos += 1;
                } else if let Some(first) = gap_width(bytes, pos) {
                    pos += first;
                    while let Some(width) = gap_width(bytes, pos) {
                        pos += width;
                    }
                    if bytes.get(pos) != Some(&b'\\') {
                        return None;
                    }
                }
            }
            b'\r' | b'\n' | 12 if quotes == 1 => return None,
            _ => {}
        }
        pos += 1;
    }
    None
}

pub(super) fn character_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut pos = start + 1;
    if *bytes.get(pos)? == b'\\' {
        pos += 1;
        if bytes.get(pos)?.is_ascii_alphanumeric() {
            while bytes.get(pos).is_some_and(u8::is_ascii_alphanumeric) {
                pos += 1;
            }
        } else {
            pos += if bytes[pos] == b'^' { 2 } else { 1 };
        }
    } else {
        pos += utf8_character(bytes, pos, bytes.len()).map_or(1, |(_, width)| width);
    }
    (bytes.get(pos) == Some(&b'\'')).then_some(pos + 1)
}

fn quasiquote_body(bytes: &[u8], start: usize) -> Option<usize> {
    let mut pos = start + 1;
    let byte = *bytes.get(pos)?;
    if !byte.is_ascii_alphabetic() && byte != b'_' && byte.is_ascii() {
        return None;
    }
    while bytes.get(pos).is_some_and(|b| {
        b.is_ascii_alphanumeric() || !b.is_ascii() || matches!(b, b'_' | b'\'' | b'.')
    }) {
        pos += 1;
    }
    (bytes.get(pos) == Some(&b'|')).then_some(pos + 1)
}

struct Literate {
    bytes: Vec<u8>,
    gaps: Vec<ByteSpan>,
}

impl Literate {
    fn gaps_in(&self, start: usize, end: usize) -> Option<Box<[ByteSpan]>> {
        let first = self.gaps.partition_point(|gap| gap.end <= start);
        let mut gaps = self.gaps[first..]
            .iter()
            .take_while(|gap| gap.start < end)
            .peekable();
        gaps.peek()?;
        Some(
            gaps.map(|gap| {
                ByteSpan::new(gap.start.saturating_sub(start), gap.end.min(end) - start)
            })
            .collect(),
        )
    }
}

pub(crate) fn project_literate_spans(source: &[u8], comments: &mut [Comment]) {
    let projection = unlit(source);
    for comment in comments {
        let span = comment.span;
        comment.literate_gaps = match &projection {
            Ok(code) => code.gaps_in(span.start, span.end),
            Err(_) => Some(Box::new([ByteSpan::new(0, span.end - span.start)])),
        };
    }
}

pub(super) fn projected_code(source: &[u8]) -> Option<Vec<u8>> {
    let mut code = unlit(source).ok()?.bytes;
    code[..byte_order_mark_width(source)].fill(b' ');
    for (i, byte) in code.iter_mut().enumerate() {
        if *byte == b'\r' && source.get(i + 1) != Some(&b'\n') {
            *byte = b'\n';
        }
    }
    Some(code)
}

fn unlit(source: &[u8]) -> Result<Literate, usize> {
    let mut bytes = source.to_vec();
    let mut gaps = Vec::new();
    let mut begin = None;
    let mut pos = byte_order_mark_width(source);
    while pos < source.len() {
        let end = LineEnding::Ghc.end(source, pos);
        let line = &source[pos..end];
        let until = if line.starts_with(b"\\begin{code}") {
            if begin.is_some() {
                return Err(pos);
            }
            begin = Some(pos);
            end
        } else if line.starts_with(b"\\end{code}") {
            begin.take().ok_or(pos)?;
            end
        } else if begin.is_some() {
            pos
        } else if line.starts_with(b">") {
            pos + 1
        } else {
            end
        };
        if until > pos {
            bytes[pos..until].fill(b' ');
            gaps.push(ByteSpan::new(pos, until));
        }
        pos = consume_newline(source, end);
    }
    if let Some(start) = begin {
        Err(start)
    } else {
        Ok(Literate { bytes, gaps })
    }
}
