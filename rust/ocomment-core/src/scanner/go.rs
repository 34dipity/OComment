use super::{Scanner, block_end, byte_order_mark_width, lf_line_end, starts};
use crate::{ByteSpan, CommentKind};

pub(super) fn cgo_export(raw: &[u8]) -> bool {
    let mut bytes = raw.iter().copied().filter(|byte| *byte != b'\r');
    b"//export ".iter().all(|&byte| bytes.next() == Some(byte))
}

fn name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || !byte.is_ascii()
}

fn word_at(bytes: &[u8], pos: usize) -> &[u8] {
    let mut end = pos;
    while end < bytes.len() && (name_start(bytes[end]) || bytes[end].is_ascii_digit()) {
        end += 1;
    }
    if bytes[pos].is_ascii_digit() && bytes.get(end) == Some(&b'.') {
        end += 1;
    }
    &bytes[pos..end]
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    File,
    Names,
    Imports,
}

enum Import {
    Path,
    Member,
    End,
}

impl Scanner<'_> {
    pub(super) fn scan_go(&mut self) {
        let bytes = self.source;
        let mut pos = if self.offset == 0 {
            byte_order_mark_width(bytes)
        } else {
            0
        };
        let mut depth = 0usize;
        let mut group = Group::File;
        let mut keyword = Group::File;
        let mut boundary = true;
        let mut leading = None;
        let mut import_doc = None;
        let mut line_start = true;
        let mut last_token = None;
        while pos < bytes.len() && !self.stopped {
            match bytes[pos] {
                b' ' | b'\t' | b'\r' => pos += 1,
                b'\n' => {
                    pos += 1;
                    if line_start {
                        leading = None;
                    }
                    if depth == 0 && boundary && leading.is_none() {
                        self.add_safe_checkpoint(pos);
                    }
                    line_start = true;
                    last_token = None;
                }
                b'/' if starts(bytes, pos, b"//") || starts(bytes, pos, b"/*") => {
                    if boundary
                        && depth == usize::from(group != Group::File)
                        && last_token.is_none()
                    {
                        leading.get_or_insert(self.comments.len());
                    }
                    line_start = false;
                    if bytes[pos + 1] == b'/' {
                        let end = lf_line_end(bytes, pos + 2);
                        self.add_comment(pos, end, CommentKind::Line);
                        pos = end;
                    } else {
                        let (end, closed) = block_end(bytes, pos, b"/*", b"*/", false);
                        self.add_comment(pos, end, CommentKind::Block);
                        if boundary
                            && last_token.is_some_and(|token| !matches!(token, b';' | b'('))
                            && bytes[pos..end].contains(&b'\n')
                        {
                            last_token = None;
                        }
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
                    if let Some((span, state)) = import_doc.take() {
                        let c = starts(bytes, pos, b"\"C\"");
                        match state {
                            Import::Path if c => self.protect_cgo(span),
                            Import::Path if byte == b'(' => {
                                import_doc = Some((span, Import::Member))
                            }
                            Import::Member if c && (leading.is_none() || !line_start) => {
                                import_doc = Some((span, Import::End))
                            }
                            Import::End if byte == b';' => import_doc = Some((span, Import::End)),
                            Import::End if byte == b')' => self.protect_cgo(span),
                            Import::Path | Import::Member | Import::End => {}
                        }
                    }
                    let word = word_at(bytes, pos);
                    let grouped = matches!(word, b"type" | b"const" | b"var");
                    if let Some(first) = leading.take()
                        && line_start
                    {
                        match group {
                            Group::File if word == b"import" => {
                                import_doc = Some((first..self.comments.len(), Import::Path));
                            }
                            Group::Imports if starts(bytes, pos, b"\"C\"") => {
                                self.protect_cgo(first..self.comments.len());
                            }
                            Group::Names if name_start(byte) => self.attach_go_docs(first, false),
                            Group::File if grouped || matches!(word, b"func" | b"package") => {
                                self.attach_go_docs(first, word == b"func");
                            }
                            Group::File | Group::Names | Group::Imports => {}
                        }
                    }
                    last_token = Some(byte);
                    line_start = false;
                    if depth == 0 && byte == b'(' {
                        group = keyword;
                    }
                    boundary = (depth == 0 && group != Group::File)
                        || (!word.is_empty()
                            && !grouped
                            && !matches!(
                                word,
                                b"func"
                                    | b"package"
                                    | b"import"
                                    | b"struct"
                                    | b"interface"
                                    | b"map"
                                    | b"chan"
                            ))
                        || matches!(byte, b';' | b')' | b']' | b'}' | b'"' | b'\'' | b'`');
                    keyword = if depth == 0 && grouped {
                        Group::Names
                    } else if depth == 0 && word == b"import" {
                        Group::Imports
                    } else {
                        Group::File
                    };
                    match byte {
                        b'{' | b'(' | b'[' => depth += 1,
                        b'}' | b')' | b']' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    if depth == 0 {
                        group = Group::File;
                    }
                    pos = match byte {
                        b'`' | b'"' | b'\'' => self.special_c_string(pos).unwrap_or(pos + 1),
                        _ => pos + word.len().max(1),
                    };
                }
            }
        }
    }

    fn protect_cgo(&mut self, indices: std::ops::Range<usize>) {
        for index in indices {
            let span = self.comments[index].span;
            self.comments[index] = self.comment_at(
                span.start - self.offset,
                span.end - self.offset,
                CommentKind::LoadBearing,
            );
        }
    }

    fn attach_go_docs(&mut self, first: usize, function: bool) {
        for index in first..self.comments.len() {
            let comment = &self.comments[index];
            let start = comment.span.start - self.offset;
            let end = comment.span.end - self.offset;
            if function && cgo_export(&self.source[start..end]) {
                self.protect_cgo(index..self.comments.len());
                break;
            }
            let kind = match comment.kind {
                CommentKind::Line => CommentKind::DocLine,
                CommentKind::Block => CommentKind::DocBlock,
                CommentKind::DocLine
                | CommentKind::DocBlock
                | CommentKind::Directive
                | CommentKind::License
                | CommentKind::HtmlComment
                | CommentKind::Shebang
                | CommentKind::Encoding
                | CommentKind::OptimizerHint
                | CommentKind::VersionComment
                | CommentKind::LoadBearing => continue,
            };
            self.comments[index] = self.comment_at(start, end, kind);
        }
    }
}
