use super::regions::{End, Unclosed, block, raw};
use super::{CommentKind, Scanner, byte_order_mark_width, starts};

impl Scanner<'_> {
    pub(super) fn scan_xml(&mut self) -> Result<(), Unclosed> {
        let source = self.source;
        let mut i = byte_order_mark_width(source);
        let mut brackets = 0usize;
        while i < source.len() {
            let start = i;
            if source[i] == b'<' {
                let before = brackets;
                brackets = 0;
                if starts(source, i, b"<!--") {
                    i = block(source, i, b"<!--", b"-->", false)?;
                    if source[start + 4..i - 2]
                        .windows(2)
                        .any(|pair| pair == b"--")
                    {
                        return Err(Unclosed::Region(start));
                    }
                    let separates = (before >= 2 && starts(source, i, b">"))
                        || (before >= 1 && starts(source, i, b"]>"));
                    let kind = if separates || xml_conditional(&source[start..i]) {
                        CommentKind::LoadBearing
                    } else {
                        brackets = before;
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
                brackets = if source[i] == b']' { brackets + 1 } else { 0 };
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

pub(super) fn xml_conditional(raw: &[u8]) -> bool {
    let body = raw.strip_prefix(b"<!--").unwrap_or(raw).trim_ascii_start();
    body.starts_with(b"#") || body.starts_with(b"[if") || body.starts_with(b"<![endif")
}
