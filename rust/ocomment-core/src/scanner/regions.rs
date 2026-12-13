use super::{ByteSpan, Scanner, block_end, find_subslice};

#[derive(Clone, Copy)]
pub(super) enum Unclosed {
    Literal(usize),
    Block(usize),
}

impl Scanner<'_> {
    pub(super) fn report_unclosed(&mut self, error: Unclosed) {
        let (start, code, message) = match error {
            Unclosed::Literal(at) => (at, "unterminated-string", "unterminated quoted literal"),
            Unclosed::Block(at) => (at, "unterminated-comment", "unterminated block comment"),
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
