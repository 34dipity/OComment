use super::regions::{End, Unclosed, block, raw};
use super::{CommentKind, Scanner, byte_order_mark_width, starts};

impl Scanner<'_> {
    pub(super) fn scan_xml(&mut self) -> Result<(), Unclosed> {
        let source = self.source;
        let mut i = byte_order_mark_width(source);
        while i < source.len() {
            let start = i;
            if source[i] == b'<' {
                if starts(source, i, b"<!--") {
                    i = block(source, i, b"<!--", b"-->", false)?;
                    let body = &source[start + 4..i - 3].trim_ascii_start();
                    let kind = if body.starts_with(b"#")
                        || body.starts_with(b"[if")
                        || body.starts_with(b"<![endif")
                    {
                        CommentKind::LoadBearing
                    } else {
                        CommentKind::Block
                    };
                    self.add_comment(start, i, kind);
                } else if starts(source, i, b"<![CDATA[") {
                    i = raw(source, i, i + 9, b"]]>")?;
                } else if starts(source, i, b"<?") {
                    i = raw(source, i, i + 2, b"?>")?;
                } else {
                    i = xml_tag(source, i)?;
                }
            } else {
                i += 1;
            }
        }
        Ok(())
    }
}

fn xml_tag(source: &[u8], start: usize) -> End {
    let mut i = start + 1;
    let mut brackets = 0usize;
    while let Some(&b) = source.get(i) {
        match b {
            b'"' | b'\'' => i = raw(source, i, i + 1, &source[i..=i])?,
            b'>' if brackets == 0 => return Ok(i + 1),
            b'<' if starts(source, i, b"<!--") => i = block(source, i, b"<!--", b"-->", false)?,
            b'[' => {
                brackets += 1;
                i += 1;
            }
            b']' => {
                brackets = brackets.saturating_sub(1);
                i += 1;
            }
            _ => i += 1,
        }
    }
    Err(Unclosed::Region(start))
}
