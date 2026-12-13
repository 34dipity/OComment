use super::{ByteSpan, CommentKind, Scanner, block_end, byte_order_mark_width, line_end, starts};

impl Scanner<'_> {
    pub(super) fn scan_proof(&mut self) {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        if starts(bytes, i, b"#!") {
            let end = line_end(bytes, i);
            self.add_comment(i, end, CommentKind::Shebang);
            i = end;
        }
        while i < bytes.len() {
            if bytes[i] == b'"' {
                i = self.quoted_or_error(i, true, "quoted literal");
            } else if starts(bytes, i, b"/-") {
                let (end, closed) = block_end(bytes, i, b"/-", b"-/", true);
                if !closed {
                    self.error(
                        "unterminated-comment",
                        "unterminated block comment",
                        ByteSpan::new(i, end),
                    );
                    break;
                }
                self.add_comment(i, end, CommentKind::Block);
                i = end;
            } else if starts(bytes, i, b"--") {
                let end = line_end(bytes, i);
                self.add_comment(i, end, CommentKind::Line);
                i = end;
            } else {
                i += 1;
            }
        }
    }
}
