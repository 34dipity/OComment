use super::{
    CommentKind, Scanner, byte_order_mark_width, line_end,
    regions::{Unclosed, block, first_word, hash_string, lean_identifier},
    starts,
};

impl Scanner<'_> {
    pub(super) fn scan_proof(&mut self) {
        if let Err(error) = self.proof_tokens() {
            self.report_unclosed(error);
        }
    }

    fn proof_tokens(&mut self) -> Result<(), Unclosed> {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        if starts(bytes, i, b"#!") {
            let end = line_end(bytes, i);
            self.add_comment(i, end, CommentKind::Shebang);
            i = end;
        }
        while i < bytes.len() {
            if bytes[i] == b'r'
                && let Some(end) = hash_string(bytes, i, 1, b'"')
            {
                i = end?;
            } else if starts(bytes, i, "«".as_bytes()) {
                i = lean_identifier(bytes, i)?;
            } else if bytes[i] == b'\'' {
                i = super::haskell::character_end(bytes, i).unwrap_or(i + 1);
            } else if bytes[i] == b'"' {
                i = self.quoted_or_error(i, true, "quoted literal");
            } else if starts(bytes, i, b"/-") {
                let end = block(bytes, i, b"/-", b"-/", true)?;
                let kind = match bytes.get(i + 2) {
                    Some(b'-') if lean_guard_follows(&bytes[end..]) => CommentKind::LoadBearing,
                    Some(b'-' | b'!') => CommentKind::DocBlock,
                    _ => CommentKind::Block,
                };
                self.add_comment(i, end, kind);
                i = end;
            } else if starts(bytes, i, b"--") {
                let end = line_end(bytes, i);
                let kind = if line_instruction(&bytes[i + 2..end]).is_some() {
                    CommentKind::LoadBearing
                } else {
                    CommentKind::Line
                };
                self.add_comment(i, end, kind);
                i = end;
            } else {
                i += 1;
            }
        }
        Ok(())
    }
}

fn lean_guard_follows(mut after: &[u8]) -> bool {
    loop {
        after = after.trim_ascii_start();
        if let Some(tail) = after.strip_prefix(b"#guard_msgs") {
            return tail
                .first()
                .is_none_or(|b| b.is_ascii_whitespace() || *b == b'(')
                || tail.starts_with(b"--")
                || tail.starts_with(b"/-");
        }
        if after.starts_with(b"--") {
            after = &after[line_end(after, 2)..];
        } else if after.starts_with(b"/-") && !matches!(after.get(2), Some(b'-' | b'!')) {
            let Ok(end) = block(after, 0, b"/-", b"-/", true) else {
                return false;
            };
            after = &after[end..];
        } else {
            return false;
        }
    }
}

fn line_instruction(tail: &[u8]) -> Option<&'static str> {
    matches!(
        first_word(tail),
        b"RUN:" | b"CHECK:" | b"CHECK-NEXT:" | b"CHECK-NOT:"
    )
    .then_some("proof test")
}

pub(super) fn protected_name(raw: &[u8]) -> Option<&'static str> {
    if raw.starts_with(b"/--") {
        Some("#guard_msgs")
    } else {
        line_instruction(raw.strip_prefix(b"--")?)
    }
}
