use super::{CommentKind, Language, Scanner, byte_order_mark_width, consume_newline, line_end};
use super::{
    HeredocSyntax, Reach, heredoc_body_end, parse_heredoc,
    regions::{Unclosed, first_word},
    starts,
};

pub(super) fn batch_marker(text: &[u8]) -> Option<usize> {
    if !matches!(text.first(), Some(b'r' | b'R' | b'@')) {
        return None;
    }
    let word = first_word(text);
    (word.eq_ignore_ascii_case(b"rem") || word.eq_ignore_ascii_case(b"@rem")).then_some(word.len())
}

fn continued(line: &[u8], escape: u8) -> bool {
    line.iter()
        .rev()
        .take_while(|&&byte| byte == escape)
        .count()
        % 2
        == 1
}

fn logical_end(bytes: &[u8], mut end: usize, escape: u8) -> usize {
    while end < bytes.len() {
        let start = consume_newline(bytes, end);
        end = line_end(bytes, start);
        if !continued(&bytes[start..end], escape) {
            break;
        }
    }
    end
}

impl Scanner<'_> {
    pub(super) fn scan_manifest(&mut self) {
        if self.language == Language::Dotenv {
            if let Err(error) = self.scan_dotenv() {
                self.report_unclosed(error);
            }
            return;
        }
        if self.language == Language::Makefile {
            return self.scan_makefile();
        }
        if self.language == Language::Dockerfile {
            return self.container_lines();
        }
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        while i < bytes.len() {
            let mut end = line_end(bytes, i);
            let line = &bytes[i..end];
            let lang = self.language;
            let start = i + line
                .iter()
                .take_while(|&&b| {
                    b == b' '
                        || (lang != Language::Ninja && b == b'\t')
                        || (lang == Language::Properties && b == 0x0c)
                })
                .count();
            let text = &bytes[start..end];
            let comment = if lang == Language::Batch {
                batch_marker(text).is_some() && !text.iter().any(|b| b"&|<>()^".contains(b))
            } else if lang == Language::Cabal {
                text.starts_with(b"--")
            } else {
                text.starts_with(b"#")
                    || (lang == Language::Ini && text.starts_with(b";"))
                    || (lang == Language::Properties && text.starts_with(b"!"))
            };
            if comment {
                self.add_comment(start, end, CommentKind::Line);
            } else {
                let escape = if lang == Language::Batch {
                    b'^'
                } else if lang == Language::Ninja {
                    b'$'
                } else {
                    b'\\'
                };
                if !matches!(lang, Language::Cabal | Language::Ini) && continued(line, escape) {
                    end = logical_end(bytes, end, escape);
                }
            }
            i = consume_newline(bytes, end);
        }
    }
}

pub(super) fn container_directive(raw: &[u8]) -> Option<(&'static str, &[u8])> {
    let tail = trim_container_start(raw.strip_prefix(b"#")?);
    let eq = tail.iter().position(|&b| b == b'=')?;
    let key = tail[..eq].trim_ascii();
    let value = tail[eq + 1..].trim_ascii();
    if value.is_empty() {
        return None;
    }
    ["syntax=", "escape=", "check="]
        .into_iter()
        .find(|name| key.eq_ignore_ascii_case(&name.as_bytes()[..name.len() - 1]))
        .map(|name| (name, value))
}

pub(super) fn container_line(bytes: &[u8], start: usize) -> (usize, usize) {
    let newline = bytes[start..]
        .iter()
        .position(|&b| b == b'\n')
        .map_or(bytes.len(), |n| start + n);
    let mut end = newline;
    while end > start && bytes[end - 1] == b'\r' {
        end -= 1;
    }
    (end, (newline + 1).min(bytes.len()))
}

pub(super) fn argument_space(bytes: &[u8], index: usize) -> Option<usize> {
    let first = *bytes.get(index)?;
    let (ch, width) = if first.is_ascii() {
        (char::from(first), 1)
    } else {
        crate::transform::utf8_character(bytes, index, bytes.len())?
    };
    ch.is_whitespace().then_some(width)
}

fn trim_container_start(mut line: &[u8]) -> &[u8] {
    while let Some(width) = argument_space(line, 0) {
        line = &line[width..];
    }
    line
}

fn container_bodies(bytes: &[u8], mut pos: usize, line: &[u8]) -> Result<usize, usize> {
    let separator = |b: u8| b.is_ascii_whitespace() || b == 0x0b;
    let mut words = line
        .split(|&b| separator(b))
        .filter(|word| !word.is_empty());
    let mut op = words.next().unwrap_or_default();
    if op.eq_ignore_ascii_case(b"onbuild") {
        op = words.next().unwrap_or_default();
    }
    if ![b"run".as_slice(), b"copy", b"add"]
        .iter()
        .any(|name| op.eq_ignore_ascii_case(name))
    {
        return Ok(pos);
    }
    let mut quote = None;
    let mut fd = true;
    let mut i = 0;
    while let Some(&b) = line.get(i) {
        if Some(b) == quote {
            quote = None;
        } else if b == b'\\' && quote != Some(b'\'') {
            fd = false;
            i += 1;
        } else if quote.is_none() {
            if matches!(b, b'\'' | b'"') {
                quote = Some(b);
            } else if fd && starts(line, i, b"<<") && !starts(line, i, b"<<<") {
                let word = i + if starts(line, i, b"<<-") { 3 } else { 2 };
                if word < line.len()
                    && argument_space(line, word).is_none()
                    && let Some((doc, next)) =
                        parse_heredoc(line, i, &mut Reach::default(), HeredocSyntax::Dockerfile)
                {
                    if !doc.delimiter.contains(&b'<') {
                        pos = heredoc_body_end(bytes, pos, &doc).ok_or(i)?;
                    }
                    fd = false;
                    i = next;
                    continue;
                }
            }
            if let Some(width) = argument_space(line, i) {
                fd = true;
                i += width;
                continue;
            }
            fd = fd && b.is_ascii_digit();
        }
        i += 1;
    }
    Ok(pos)
}

impl Scanner<'_> {
    fn scan_dotenv(&mut self) -> Result<(), Unclosed> {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        while i < bytes.len() {
            let mut end = line_end(bytes, i);
            let line = bytes[i..end].trim_ascii_start();
            let comment = if line.starts_with(b"#") {
                Some(end - line.len())
            } else if let Some(eq) = line.iter().position(|b| matches!(b, b'=' | b':')) {
                let value = line[eq + 1..].trim_ascii_start();
                let start = end - value.len();
                if matches!(value.first(), Some(b'\'' | b'"')) {
                    let after = super::regions::escaped_quote(bytes, start)?;
                    end = line_end(bytes, after);
                    let rest = bytes[after..end].trim_ascii_start();
                    rest.starts_with(b"#").then_some(end - rest.len())
                } else {
                    value
                        .windows(2)
                        .position(|pair| pair == b" #")
                        .map(|at| start + at + 1)
                }
            } else {
                None
            };
            if let Some(from) = comment {
                self.add_comment(from, end, CommentKind::Line);
            }
            i = consume_newline(bytes, end);
        }
        Ok(())
    }

    fn scan_makefile(&mut self) {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        let mut definitions = Vec::new();
        let mut prefix = b'\t';
        while i < bytes.len() {
            let first = line_end(bytes, i);
            let line = &bytes[i..first];
            let end = if continued(line, b'\\') {
                logical_end(bytes, first, b'\\')
            } else {
                first
            };
            if line.first() != Some(&prefix) {
                let text = make_statement(line);
                if defines(text) {
                    definitions.push(i);
                } else if first_word(text) == b"endef" && !definitions.is_empty() {
                    definitions.pop();
                } else if definitions.is_empty() && !set_recipe_prefix(text, &mut prefix) {
                    self.report_unclosed(Unclosed::Region(i));
                    return;
                } else if definitions.is_empty()
                    && let Some(hash) = make_comment(line)
                {
                    let start = i + hash;
                    let kind = if line[..hash].ends_with(b"\\") {
                        CommentKind::LoadBearing
                    } else if starts(bytes, start, b"##") {
                        CommentKind::DocLine
                    } else {
                        CommentKind::Line
                    };
                    self.add_comment(start, end, kind);
                }
            }
            i = consume_newline(bytes, end);
        }
        if let Some(&start) = definitions.first() {
            self.report_unclosed(Unclosed::Region(start));
        }
    }

    fn container_lines(&mut self) {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        let mut header = true;
        let mut escape = b'\\';
        let mut command = Vec::new();
        let mut offsets = Vec::new();
        while i < bytes.len() {
            let begin = i;
            let (end, next) = container_line(bytes, i);
            let line = trim_container_start(&bytes[i..end]);
            i = next;
            if line.starts_with(b"#") {
                let mut kind = CommentKind::Line;
                if header && let Some((name, value)) = container_directive(line) {
                    kind = CommentKind::LoadBearing;
                    if name == "escape="
                        && let [byte @ (b'\\' | b'`')] = value
                    {
                        escape = *byte;
                    }
                }
                header &= kind == CommentKind::LoadBearing
                    || (end - line.len() == byte_order_mark_width(bytes)
                        && line.starts_with(b"#!"));
                self.add_comment(end - line.len(), end, kind);
                continue;
            }
            header = false;
            if line.is_empty() {
                continue;
            }
            let from = if offsets.is_empty() {
                end - line.len()
            } else {
                begin
            };
            offsets.push((command.len(), from));
            let mut part = &bytes[from..end];
            while let Some((b' ' | b'\t', rest)) = part.split_last() {
                part = rest;
            }
            if part.ends_with(&[escape]) && !part.ends_with(&[escape, escape]) {
                command.extend_from_slice(&part[..part.len() - 1]);
                continue;
            }
            command.extend_from_slice(part);
            match container_bodies(bytes, i, &command) {
                Ok(next) => i = next,
                Err(at) => {
                    if let Some(&(joined, original)) = offsets.iter().rev().find(|(n, _)| *n <= at)
                    {
                        self.report_unclosed(Unclosed::Heredoc(original + (at - joined)));
                    }
                    return;
                }
            }
            offsets.clear();
            command.clear();
        }
    }
}

fn make_comment(line: &[u8]) -> Option<usize> {
    let mut i = 0;
    let mut closers = Vec::new();
    let mut rule = false;
    while let Some(&b) = line.get(i) {
        if b == b'\\' {
            i += 2;
            continue;
        }
        if b == b'$'
            && let Some(next) = line.get(i + 1)
        {
            match next {
                b'(' => closers.push(b')'),
                b'{' => closers.push(b'}'),
                _ => {}
            }
            i += 2;
            continue;
        }
        if closers.last() == Some(&b) {
            closers.pop();
        } else if !closers.is_empty() {
            if matches!((b, closers.last()), (b'(', Some(b')')) | (b'{', Some(b'}'))) {
                closers.push(if b == b'(' { b')' } else { b'}' });
            }
        } else if b == b':' {
            rule = line.get(i + 1) != Some(&b'=');
        } else if rule && b == b';' {
            return None;
        } else if b == b'#' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn make_statement(mut line: &[u8]) -> &[u8] {
    line = line.trim_ascii_start();
    while matches!(
        first_word(line),
        b"override" | b"export" | b"private" | b"unexport"
    ) {
        line = line[first_word(line).len()..].trim_ascii_start();
    }
    line
}

fn defines(text: &[u8]) -> bool {
    if first_word(text) != b"define" {
        return false;
    }
    let name = text[6..].trim_ascii_start();
    ![b"=".as_slice(), b":=", b"::=", b":::=", b"?=", b"+=", b"!="]
        .iter()
        .any(|op| name.starts_with(op))
}

fn set_recipe_prefix(text: &[u8], prefix: &mut u8) -> bool {
    if first_word(text) == b"undefine" && first_word(&text[8..]) == b".RECIPEPREFIX" {
        *prefix = b'\t';
    }
    let Some(tail) = text.strip_prefix(b".RECIPEPREFIX") else {
        return true;
    };
    let tail = tail.trim_ascii_start();
    if [b"+=", b"?=", b"!="].iter().any(|op| tail.starts_with(*op)) {
        return false;
    }
    let Some(value) = [b"=".as_slice(), b":=", b"::=", b":::="]
        .iter()
        .find_map(|op| tail.strip_prefix(*op))
    else {
        return true;
    };
    *prefix = match value.trim_ascii_start() {
        [] | [b'#', ..] => b'\t',
        [b'\\', b'#', ..] => b'#',
        [b'$' | b'\\', ..] => return false,
        [byte, ..] => *byte,
    };
    true
}

impl Scanner<'_> {
    pub(super) fn scan_xcconfig(&mut self) -> Result<(), Unclosed> {
        let space = |b: u8| matches!(b, b' ' | b'\t' | 0x0b | 0x0c);
        let source = self.source;
        let mut start = byte_order_mark_width(source);
        let mut continued = false;
        while start < source.len() {
            let end = super::js_line_end(source, start);
            let mut at = start;
            while at < end && space(source[at]) {
                at += 1;
            }
            let text = &source[at..end];
            let directive = text.starts_with(b"#");
            if directive {
                if let Some(offset) = text.iter().position(|&byte| byte == b'"') {
                    let quote = at + offset;
                    let close = source[quote + 1..end]
                        .iter()
                        .position(|&byte| byte == b'"')
                        .ok_or(Unclosed::Literal(quote))?;
                    at = quote + close + 2;
                } else {
                    at = end;
                }
            } else if !continued {
                while at < end && source[at] != b'=' && !starts(source, at, b"//") {
                    if source[at] == b'[' {
                        at += source[at..end]
                            .iter()
                            .position(|&byte| byte == b']')
                            .ok_or(Unclosed::Region(at))?;
                    }
                    at += 1;
                }
            }
            let comment = source[at..end]
                .windows(2)
                .position(|pair| pair == b"//")
                .map_or(end, |n| at + n);
            if comment < end {
                self.add_comment(comment, end, CommentKind::Line);
            }
            let value = &source[at..comment];
            let mut tail = value.iter().rev().copied().filter(|&b| !space(b));
            let last = match tail.next() {
                Some(b';') => tail.next(),
                byte => byte,
            };
            continued = !directive && (continued || value.starts_with(b"=")) && last == Some(b'\\');
            start = end + super::unicode_line_terminator_width(source, end).unwrap_or(1);
        }
        Ok(())
    }

    pub(super) fn scan_bazelrc(&mut self) -> Result<(), Unclosed> {
        let source = self.source;
        let mut i = byte_order_mark_width(source);
        let mut quote = None;
        let mut escaped = false;
        while let Some(&byte) = source.get(i) {
            if starts(source, i, b"\\\n") || starts(source, i, b"\\\r\n") {
                i = consume_newline(source, i + 1);
                continue;
            }
            if byte == b'\n' {
                if let Some(at) = quote {
                    return Err(Unclosed::Literal(at));
                }
                escaped = false;
            } else if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if let Some(at) = quote {
                if byte == source[at] {
                    quote = None;
                }
            } else if matches!(byte, b'"' | b'\'') {
                quote = Some(i);
            } else if byte == b'#' {
                let start = i;
                i = bazel_comment_end(source, i);
                self.add_comment(start, i, CommentKind::Line);
                continue;
            }
            i += 1;
        }
        quote.map_or(Ok(()), |at| Err(Unclosed::Literal(at)))
    }
}

fn bazel_comment_end(source: &[u8], mut i: usize) -> usize {
    while let Some(offset) = source[i..].iter().position(|&b| b == b'\n') {
        let line = i + offset;
        let end = if source[line - 1] == b'\r' {
            line - 1
        } else {
            line
        };
        if source[end - 1] != b'\\' {
            return end;
        }
        i = line + 1;
    }
    source.len()
}
