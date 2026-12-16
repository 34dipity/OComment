use super::{Scanner, block_end, byte_order_mark_width, consume_newline, line_end, starts};
use crate::{ByteSpan, CommentKind};

fn declaration(bytes: &[u8], pos: usize) -> bool {
    [b"func".as_slice(), b"type", b"var", b"const", b"package"]
        .iter()
        .any(|word| {
            starts(bytes, pos, word)
                && matches!(
                    bytes.get(pos + word.len()),
                    Some(b' ' | b'\t' | b'(' | b'\r' | b'\n' | b'/')
                )
        })
}

impl Scanner<'_> {
    pub(super) fn scan_go(&mut self) {
        let bytes = self.source;
        let mut pos = byte_order_mark_width(bytes);
        let mut depth = 0usize;
        let mut leading = None;
        let mut line_start = true;
        let mut after_code = false;
        while pos < bytes.len() && !self.stopped {
            match bytes[pos] {
                b' ' | b'\t' => pos += 1,
                b'\r' | b'\n' => {
                    pos = consume_newline(bytes, pos);
                    if line_start {
                        leading = None;
                    }
                    if depth == 0 && leading.is_none() {
                        self.add_safe_checkpoint(pos);
                    }
                    line_start = true;
                    after_code = false;
                }
                b'/' if starts(bytes, pos, b"//") || starts(bytes, pos, b"/*") => {
                    if depth == 0 && !after_code {
                        leading.get_or_insert(self.comments.len());
                    }
                    line_start = false;
                    if bytes[pos + 1] == b'/' {
                        let end = line_end(bytes, pos + 2);
                        self.add_comment(pos, end, CommentKind::Line);
                        pos = end;
                    } else {
                        let (end, closed) = block_end(bytes, pos, b"/*", b"*/", false);
                        self.add_comment(pos, end, CommentKind::Block);
                        if !closed {
                            self.error(
                                "unterminated-comment",
                                "unterminated block comment",
                                ByteSpan::new(pos, end),
                            );
                        }
                        pos = end;
                    }
                }
                byte => {
                    if let Some(first) = leading.take()
                        && line_start
                        && declaration(bytes, pos)
                    {
                        self.attach_go_docs(first);
                    }
                    after_code = true;
                    line_start = false;
                    match byte {
                        b'{' | b'(' | b'[' => depth += 1,
                        b'}' | b')' | b']' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    pos = match byte {
                        b'`' | b'"' | b'\'' => self.special_c_string(pos).unwrap_or(pos + 1),
                        _ => pos + 1,
                    };
                }
            }
        }
    }

    fn attach_go_docs(&mut self, first: usize) {
        for index in first..self.comments.len() {
            let comment = &self.comments[index];
            let kind = match comment.kind {
                CommentKind::Line => CommentKind::DocLine,
                CommentKind::Block => CommentKind::DocBlock,
                _ => continue,
            };
            let start = comment.span.start - self.offset;
            let end = comment.span.end - self.offset;
            self.comments[index] = self.comment_at(start, end, kind);
        }
    }
}
