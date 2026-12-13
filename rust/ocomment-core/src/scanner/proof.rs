use super::{CommentKind, Scanner, byte_order_mark_width, line_end, starts};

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
