use super::{
    CommentKind, Scanner, byte_order_mark_width, consume_newline, line_end,
    regions::{End, Unclosed, repeated_quote},
    starts,
};

impl Scanner<'_> {
    pub(super) fn scan_powershell(&mut self) -> Result<(), Unclosed> {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        if starts(bytes, i, b"#!") {
            let end = line_end(bytes, i);
            self.add_comment(i, end, CommentKind::Shebang);
            i = end;
        }
        while let Some(&b) = bytes.get(i) {
            let first = i;
            if b == b'#' && boundary(bytes, i) {
                i = line_end(bytes, i);
                self.add_comment(first, i, CommentKind::Line);
            } else {
                i = literal(bytes, i)?;
            }
        }
        Ok(())
    }
}

fn boundary(bytes: &[u8], i: usize) -> bool {
    i == byte_order_mark_width(bytes)
        || i > 0 && (bytes[i - 1].is_ascii_whitespace() || b";|(){}[],'\"".contains(&bytes[i - 1]))
}

fn literal(bytes: &[u8], i: usize) -> End {
    match bytes[i] {
        b'`' => Ok(i + 2),
        b'\'' => repeated_quote(bytes, i),
        b'"' => expandable(bytes, i),
        b'@' if matches!(bytes.get(i + 1), Some(b'\'' | b'"')) && boundary(bytes, i) => {
            let end = line_end(bytes, i + 2);
            if !bytes[i + 2..end].trim_ascii().is_empty() {
                return Err(Unclosed::Heredoc(i));
            }
            powershell_body(bytes, i, end)
        }
        _ => Ok(i + 1),
    }
}

fn expandable(bytes: &[u8], start: usize) -> End {
    let mut i = start + 1;
    while let Some(&c) = bytes.get(i) {
        match c {
            b'`' => i += 2,
            b'"' if bytes.get(i + 1) == Some(&b'"') => i += 2,
            b'"' => return Ok(i + 1),
            _ => i += 1,
        }
    }
    Err(Unclosed::Literal(start))
}

fn powershell_body(bytes: &[u8], start: usize, end: usize) -> End {
    let mut i = consume_newline(bytes, end);
    while i < bytes.len() {
        if bytes[i] == bytes[start + 1] && bytes.get(i + 1) == Some(&b'@') {
            return Ok(i + 2);
        }
        i = consume_newline(bytes, line_end(bytes, i));
    }
    Err(Unclosed::Heredoc(start))
}
