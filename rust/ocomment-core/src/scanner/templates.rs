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

impl Scanner<'_> {
    pub(super) fn scan_jinja(&mut self) -> Result<(), Unclosed> {
        let result = self.jinja_tokens();
        self.protect_jinja_line_starts();
        result
    }

    fn jinja_tokens(&mut self) -> Result<(), Unclosed> {
        let source = self.source;
        let mut i = byte_order_mark_width(source);
        let mut previous = 0;
        while i < source.len() {
            let start = i;
            if starts(source, i, b"{#") {
                i = block(source, i, b"{#", b"#}", false)?;
                let kind = if line_controls(source, previous, start, i) {
                    CommentKind::LoadBearing
                } else {
                    CommentKind::Block
                };
                self.add_comment(start, i, kind);
            } else if starts(source, i, b"{%") {
                i = expression(source, i, b"%}")?;
                if jinja_word(&source[start + 2..i - 2]) == b"raw" {
                    i = endraw(source, start, i)?;
                }
            } else if starts(source, i, b"{{") {
                i = expression(source, i, b"}}")?;
            } else {
                i += 1;
                continue;
            }
            previous = i;
        }
        Ok(())
    }

    fn protect_jinja_line_starts(&mut self) {
        let source = self.source;
        let mut boundary = JinjaBoundary::Text;
        let mut matched = false;
        for index in (0..self.comments.len()).rev() {
            let span = self.comments[index].span;
            let start = span.start - self.offset;
            let end = span.end - self.offset;
            let following = self
                .comments
                .get(index + 1)
                .map(|c| (c.span.start - self.offset, c.kind));
            boundary = boundary.before(source, end, following.map(|(pos, _)| pos));
            let line_start = start == 0 || matches!(source[start - 1], b'\r' | b'\n');
            if line_start && boundary.needs_comment(start) {
                self.comments[index] = self.comment_at(start, end, CommentKind::LoadBearing);
            }
            let comment = &self.comments[index];
            matched = self.patterns.keep_active
                && (self.patterns.keep.is_match(&source[start..end])
                    || (matched
                        && following.is_some_and(|(pos, kind)| {
                            kind == comment.kind && crate::keep_blocks::adjacent(&source[end..pos])
                        })));
            if matched || !comment.action().removes() {
                boundary = JinjaBoundary::Block;
            }
        }
    }
}

#[derive(Clone, Copy)]
enum JinjaBoundary {
    Text,
    Block,
    End,
}

impl JinjaBoundary {
    fn before(self, source: &[u8], end: usize, following: Option<usize>) -> Self {
        let next = skip_jinja_space(source, end);
        if source[end..next].iter().any(|b| matches!(b, b'\r' | b'\n')) {
            return Self::Text;
        }
        if following == Some(next) {
            return match self {
                Self::End if next != end => Self::Text,
                Self::End | Self::Block | Self::Text => self,
            };
        }
        if end == source.len() {
            Self::End
        } else if matches!(source.get(next..next + 2), Some(b"{%" | b"{#")) {
            Self::Block
        } else {
            Self::Text
        }
    }

    fn needs_comment(self, start: usize) -> bool {
        match self {
            Self::Text => false,
            Self::Block => true,
            Self::End => start > 0,
        }
    }
}

fn jinja_space(ch: char) -> bool {
    ch.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&ch)
}

fn jinja_trim(source: &[u8], start: usize, end: usize) -> bool {
    matches!(source[start + 2], b'-' | b'+')
        || matches!(source[end - 3], b'-' | b'+')
        || matches!(source.get(end), Some(b'\n' | b'\r'))
}

fn skip_jinja_space(source: &[u8], mut next: usize) -> usize {
    while let Some(&b) = source.get(next) {
        let (ch, width) = if b.is_ascii() {
            (char::from(b), 1)
        } else if let Some(item) = crate::transform::utf8_character(source, next, source.len()) {
            item
        } else {
            break;
        };
        if !jinja_space(ch) {
            break;
        }
        next += width;
    }
    next
}

fn jinja_left_trim(source: &[u8], next: usize) -> bool {
    matches!(source.get(next..next + 3), Some(b"{{-" | b"{%-" | b"{#-"))
}

fn line_controls(source: &[u8], previous: usize, start: usize, end: usize) -> bool {
    if jinja_trim(source, start, end) {
        return true;
    }
    if jinja_left_trim(source, skip_jinja_space(source, end)) {
        return true;
    }
    let prefix = &source[previous..start];
    if matches!(
        source.get(previous.saturating_sub(3)..previous),
        Some(b"-}}" | b"-%}" | b"-#}")
    ) && std::str::from_utf8(prefix).is_ok_and(|text| text.chars().all(jinja_space))
    {
        return true;
    }
    let indent = match prefix.iter().rposition(|b| matches!(b, b'\n' | b'\r')) {
        Some(pos) => &prefix[pos + 1..],
        None if previous == 0 => prefix,
        None => return false,
    };
    !indent.is_empty() && std::str::from_utf8(indent).is_ok_and(|s| s.chars().all(jinja_space))
}

fn jinja_word(mut word: &[u8]) -> &[u8] {
    let control = |b: &u8| b.is_ascii_whitespace() || matches!(b, b'-' | b'+');
    while word.first().is_some_and(control) {
        word = &word[1..];
    }
    while word.last().is_some_and(control) {
        word = &word[..word.len() - 1];
    }
    word
}

fn endraw(source: &[u8], start: usize, mut i: usize) -> End {
    let mut opening = None;
    while i < source.len() {
        if starts(source, i, b"{%") {
            i += 2;
            opening = Some(i);
        } else if starts(source, i, b"%}") {
            if opening
                .take()
                .is_some_and(|at| jinja_word(&source[at..i]) == b"endraw")
            {
                return Ok(i + 2);
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Region(start))
}

fn expression(source: &[u8], start: usize, close: &[u8]) -> End {
    let mut i = start + 2;
    let mut braces = 0usize;
    while let Some(&b) = source.get(i) {
        if braces == 0 && starts(source, i, close) {
            return Ok(i + 2);
        }
        match b {
            b'\'' | b'"' => i = super::regions::escaped_quote(source, i)?,
            b'`' => i = raw(source, i, i + 1, b"`")?,
            b'{' => {
                braces += 1;
                i += 1;
            }
            b'}' => {
                braces = braces.saturating_sub(1);
                i += 1;
            }
            _ => i += 1,
        }
    }
    Err(Unclosed::Region(start))
}

fn separates_actions(source: &[u8], start: usize, end: usize) -> bool {
    let mut first = start;
    while first > 0 && go_space(source.get(first - 1)) {
        first -= 1;
    }
    if first >= 4 && &source[first - 3..first] == b"-}}" && go_space(source.get(first - 4)) {
        return true;
    }
    let mut next = end;
    while go_space(source.get(next)) {
        next += 1;
    }
    starts(source, next, b"{{-") && go_space(source.get(next + 3))
}

fn go_space(byte: Option<&u8>) -> bool {
    matches!(byte, Some(b' ' | b'\r' | b'\n' | b'\t'))
}

impl Scanner<'_> {
    pub(super) fn scan_gotemplate(&mut self) -> Result<(), Unclosed> {
        let source = self.source;
        let mut i = byte_order_mark_width(source);
        while i < source.len() {
            if !starts(source, i, b"{{") {
                i += 1;
                continue;
            }
            let start = i;
            let left = starts(source, i + 2, b"-") && go_space(source.get(i + 3));
            let body = if left { i + 4 } else { i + 2 };
            if !starts(source, body, b"/*") {
                i = expression(source, start, b"}}")?;
                continue;
            }
            let end = block(source, body, b"/*", b"*/", false)?;
            let right = go_space(source.get(end)) && starts(source, end + 1, b"-");
            let close = if right { end + 2 } else { end };
            if !starts(source, close, b"}}") {
                return Err(Unclosed::Region(start));
            }
            i = close + 2;
            let kind = if left || right || separates_actions(source, start, i) {
                CommentKind::LoadBearing
            } else {
                CommentKind::Block
            };
            self.add_comment(start, i, kind);
        }
        Ok(())
    }
}
