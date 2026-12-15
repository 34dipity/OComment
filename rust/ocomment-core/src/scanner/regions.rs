use super::{ByteSpan, Scanner, block_end, find_subslice, starts};

#[derive(Clone, Copy)]
pub(super) enum Unclosed {
    Literal(usize),
    Block(usize),
    Heredoc(usize),
    Region(usize),
}

impl Scanner<'_> {
    pub(super) fn report_unclosed(&mut self, error: Unclosed) {
        let (start, code, message) = match error {
            Unclosed::Literal(at) => (at, "unterminated-string", "unterminated quoted literal"),
            Unclosed::Block(at) => (at, "unterminated-comment", "unterminated block comment"),
            Unclosed::Heredoc(at) => (at, "unterminated-heredoc", "unterminated here-document"),
            Unclosed::Region(at) => (at, "lexical-ambiguity", "uncertain source boundary"),
        };
        self.error(code, message, ByteSpan::new(start, self.source.len()));
    }
}

pub(super) type End = Result<usize, Unclosed>;

pub(super) fn block(bytes: &[u8], at: usize, open: &[u8], close: &[u8], nested: bool) -> End {
    let (end, closed) = block_end(bytes, at, open, close, nested);
    closed.then_some(end).ok_or(Unclosed::Block(at))
}

pub(super) fn raw(bytes: &[u8], at: usize, content: usize, close: &[u8]) -> End {
    find_subslice(&bytes[content..], close)
        .map(|n| content + n + close.len())
        .ok_or(Unclosed::Literal(at))
}

pub(super) fn escaped_region(bytes: &[u8], at: usize, close: &[u8]) -> End {
    let mut i = at + close.len();
    while let Some(&b) = bytes.get(i) {
        if starts(bytes, i, close) {
            return Ok(i + close.len());
        }
        i += if b == b'\\' { 2 } else { 1 };
    }
    Err(Unclosed::Literal(at))
}

pub(super) fn escaped_quote(bytes: &[u8], at: usize) -> End {
    escaped_region(bytes, at, &bytes[at..=at])
}

pub(super) fn repeated_quote(bytes: &[u8], at: usize) -> End {
    let delimiter = bytes[at];
    let mut i = at + 1;
    while let Some(&b) = bytes.get(i) {
        i += 1;
        if b == delimiter {
            if bytes.get(i) != Some(&delimiter) {
                return Ok(i);
            }
            i += 1;
        }
    }
    Err(Unclosed::Literal(at))
}

fn lean_id_start(c: char) -> bool {
    c.is_ascii_alphabetic()
        || c == '_'
        || matches!(c as u32,
        0xc0..=0xd6 | 0xd8..=0xf6 | 0xf8..=0x17f
        | 0x391..=0x39f | 0x3a1..=0x3a2 | 0x3a4..=0x3a9
        | 0x3b1..=0x3ba | 0x3bc..=0x3fb | 0x1f00..=0x1ffe
        | 0x2100..=0x214f | 0x1d49c..=0x1d59f)
}

fn lean_id_rest(c: char) -> bool {
    lean_id_start(c)
        || matches!(c, '0'..='9' | '\'' | '!' | '?')
        || matches!(c as u32, 0x2080..=0x2089 | 0x2090..=0x209c | 0x1d62..=0x1d6a | 0x2c7c)
}

pub(super) fn lean_name_or_raw(bytes: &[u8], at: usize) -> Option<End> {
    if bytes[at] == b'r'
        && let Some(end) = hash_string(bytes, at, 1, b'"')
    {
        return Some(end);
    }
    let read = |i| match *bytes.get(i)? {
        b @ 0..=127 => Some((char::from(b), 1)),
        _ => crate::transform::utf8_character(bytes, i, bytes.len()),
    };
    let mut i = at;
    while let Some((first, width)) = read(i) {
        if first == '«' {
            match raw(bytes, i, i + width, "»".as_bytes()) {
                Ok(end) => i = end,
                Err(error) => return Some(Err(error)),
            }
        } else if lean_id_start(first) {
            i += width;
            while let Some((next, n)) = read(i)
                && lean_id_rest(next)
            {
                i += n;
            }
        } else {
            break;
        }
        if bytes.get(i) != Some(&b'.') {
            break;
        }
        i += 1;
    }
    (i > at).then_some(Ok(i))
}

pub(super) fn hash_string(bytes: &[u8], at: usize, prefix: usize, quote: u8) -> Option<End> {
    let start = at + prefix;
    let hashes = bytes
        .get(start..)?
        .iter()
        .take_while(|b| **b == b'#')
        .count();
    if bytes.get(start + hashes) != Some(&quote) {
        return None;
    }
    let mut close = vec![b'#'; hashes + 1];
    close[0] = quote;
    Some(raw(bytes, at, start + hashes + 1, &close))
}

pub(super) fn token_end(bytes: &[u8], at: usize) -> usize {
    at + bytes[at..]
        .iter()
        .take_while(|b| !b.is_ascii_whitespace())
        .count()
}

pub(super) fn first_word(line: &[u8]) -> &[u8] {
    let text = line.trim_ascii_start();
    &text[..token_end(text, 0)]
}

pub(super) fn lean_string(bytes: &[u8], start: usize, depth: usize) -> End {
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    let prefix = bytes[..start].trim_ascii_end();
    if let Some(name) = prefix.strip_suffix(b"!") {
        let builtin = name.split_last().is_some_and(|(suffix, before)| {
            matches!(suffix, b's' | b'f' | b'm')
                && before
                    .last()
                    .is_none_or(|b| b.is_ascii() && !lean_id_rest(char::from(*b)))
        });
        let parsed = lean_interpolated(bytes, start, depth);
        if builtin || parsed.is_ok() {
            return parsed;
        }
        return escaped_quote(bytes, start).or(parsed);
    }
    let argument = prefix.ends_with(b"-/")
        || prefix.last().is_some_and(|b| {
            b.is_ascii_alphanumeric()
                || !b.is_ascii()
                || matches!(b, b'_' | b'?' | b'\'' | b']' | b')' | b'}')
        });
    if depth == 0
        && argument
        && let Ok(end) = lean_interpolated(bytes, start, depth)
    {
        return Ok(end);
    }
    escaped_quote(bytes, start)
}

fn lean_interpolated(bytes: &[u8], start: usize, depth: usize) -> End {
    let mut i = start + 1;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'"' => return Ok(i + 1),
            b'\\' => i += 2,
            b'{' => i = lean_expression(bytes, i, depth)?,
            _ => i += 1,
        }
    }
    Err(Unclosed::Literal(start))
}

fn lean_expression(bytes: &[u8], at: usize, depth: usize) -> End {
    let mut nesting = 1usize;
    let mut i = at + 1;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'{' => {
                nesting += 1;
                i += 1;
            }
            b'}' => {
                nesting -= 1;
                if nesting == 0 {
                    return Ok(i + 1);
                }
                i += 1;
            }
            b'"' => i = lean_string(bytes, i, depth + 1)?,
            b'\'' => i = super::haskell::character_end(bytes, i).unwrap_or(i + 1),
            b'-' if starts(bytes, i, b"--") => i = super::lf_line_end(bytes, i),
            b'/' if starts(bytes, i, b"/-") => i = block(bytes, i, b"/-", b"-/", true)?,
            _ => i = lean_name_or_raw(bytes, i).unwrap_or(Ok(i + 1))?,
        }
    }
    Err(Unclosed::Region(at))
}
