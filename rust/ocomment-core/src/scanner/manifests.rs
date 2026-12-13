use super::{CommentKind, Scanner, byte_order_mark_width, consume_newline, line_end};

impl Scanner<'_> {
    pub(super) fn scan_manifest(&mut self) {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        while i < bytes.len() {
            let end = line_end(bytes, i);
            let line = &bytes[i..end];
            let start = i + line
                .iter()
                .take_while(|b| matches!(b, b' ' | b'\t'))
                .count();
            if bytes[start..end].starts_with(b"--") {
                self.add_comment(start, end, CommentKind::Line);
            }
            i = consume_newline(bytes, end);
        }
    }
}
