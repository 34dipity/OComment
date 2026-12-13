use super::{
    CommentKind, Scanner, byte_order_mark_width, line_end,
    regions::{Unclosed, block, hash_string, lean_identifier},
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
            } else if bytes[i] == b'"' {
                i = self.quoted_or_error(i, true, "quoted literal");
            } else if starts(bytes, i, b"/-") {
                let end = block(bytes, i, b"/-", b"-/", true)?;
                let kind = match bytes.get(i + 2) {
                    Some(b'-' | b'!') => CommentKind::DocBlock,
                    _ => CommentKind::Block,
                };
                self.add_comment(i, end, kind);
                i = end;
            } else if starts(bytes, i, b"--") {
                let end = line_end(bytes, i);
                self.add_comment(i, end, CommentKind::Line);
                i = end;
            } else {
                i += 1;
            }
        }
        Ok(())
    }
}
