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

pub(super) fn lean_identifier(bytes: &[u8], at: usize) -> End {
    raw(bytes, at, at + '«'.len_utf8(), "»".as_bytes())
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
    let interpolate = start > 0 && bytes[start - 1] == b'!';
    let mut i = start + 1;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'"' => return Ok(i + 1),
            b'\\' => i += 2,
            b'{' if interpolate && starts(bytes, i, b"{{") => i += 2,
            b'{' if interpolate => i = lean_expression(bytes, i, depth)?,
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
            b'r' => i = hash_string(bytes, i, 1, b'"').unwrap_or(Ok(i + 1))?,
            b'-' if starts(bytes, i, b"--") => i = super::line_end(bytes, i),
            b'/' if starts(bytes, i, b"/-") => i = block(bytes, i, b"/-", b"-/", true)?,
            _ if starts(bytes, i, "«".as_bytes()) => i = lean_identifier(bytes, i)?,
            _ => i += 1,
        }
    }
    Err(Unclosed::Region(at))
}
