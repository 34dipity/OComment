use super::{CommentKind, Language, Scanner, byte_order_mark_width, consume_newline, line_end};

fn continued(line: &[u8], escape: u8) -> bool {
    line.iter()
        .rev()
        .take_while(|&&byte| byte == escape)
        .count()
        % 2
        == 1
}

fn logical_end(bytes: &[u8], mut end: usize, escape: u8) -> usize {
    while end < bytes.len() {
        let start = consume_newline(bytes, end);
        end = line_end(bytes, start);
        if !continued(&bytes[start..end], escape) {
            break;
        }
    }
    end
}

impl Scanner<'_> {
    pub(super) fn scan_manifest(&mut self) {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        while i < bytes.len() {
            let mut end = line_end(bytes, i);
            let line = &bytes[i..end];
            let lang = self.language;
            let start = i + line
                .iter()
                .take_while(|&&b| {
                    b == b' '
                        || (lang != Language::Ninja && b == b'\t')
                        || (lang == Language::Properties && b == 0x0c)
                })
                .count();
            let text = &bytes[start..end];
            let comment = if lang == Language::Batch {
                let word = super::regions::first_word(text);
                (word.eq_ignore_ascii_case(b"rem") || word.eq_ignore_ascii_case(b"@rem"))
                    && !text.iter().any(|b| b"&|<>()^".contains(b))
            } else if lang == Language::Cabal {
                text.starts_with(b"--")
            } else {
                text.starts_with(b"#")
                    || (lang == Language::Ini && text.starts_with(b";"))
                    || (lang == Language::Properties && text.starts_with(b"!"))
            };
            if comment {
                self.add_comment(start, end, CommentKind::Line);
            } else {
                let escape = if lang == Language::Batch {
                    b'^'
                } else if lang == Language::Ninja {
                    b'$'
                } else {
                    b'\\'
                };
                if !matches!(lang, Language::Cabal | Language::Ini) && continued(line, escape) {
                    end = logical_end(bytes, end, escape);
                }
            }
            i = consume_newline(bytes, end);
        }
    }
}
