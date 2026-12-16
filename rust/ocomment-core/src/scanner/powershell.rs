use super::{
    CommentKind, Scanner, byte_order_mark_width, consume_newline, line_end,
    regions::{End, Unclosed, block, first_word},
    starts,
};

impl Scanner<'_> {
    pub(super) fn scan_powershell(&mut self) -> Result<(), Unclosed> {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        if starts(bytes, i, b"#!") {
            let end = line_end(bytes, i);
            self.add_comment(i, end, CommentKind::Shebang);
            i = end;
        }
        let signed = signed_script(&bytes[byte_order_mark_width(bytes)..]);
        let mut help = None;
        while let Some(&b) = bytes.get(i) {
            let first = i;
            if b == b'#' && boundary(bytes, i) {
                i = line_end(bytes, i);
                let kind = if bytes[first..i].trim_ascii() == b"# SIG # Begin signature block" {
                    i = powershell_signature(bytes, first, i)?;
                    CommentKind::LoadBearing
                } else if first_word(&bytes[first..i]).eq_ignore_ascii_case(b"#requires") {
                    CommentKind::LoadBearing
                } else if help == Some(first) || help_keyword(first_word(&bytes[first + 1..i])) {
                    let mut next = consume_newline(bytes, i);
                    while matches!(bytes.get(next), Some(b' ' | b'\t')) {
                        next += 1;
                    }
                    help = Some(next);
                    CommentKind::DocLine
                } else {
                    CommentKind::Line
                };
                self.add_comment(
                    first,
                    i,
                    if signed {
                        CommentKind::LoadBearing
                    } else {
                        kind
                    },
                );
            } else if starts(bytes, i, b"<#") && boundary(bytes, i) {
                i = block(bytes, i, b"<#", b"#>", false)?;
                let doc = bytes[first + 2..i - 2]
                    .split(|&c| matches!(c, b'\r' | b'\n'))
                    .any(|line| help_keyword(first_word(line)));
                self.add_comment(
                    first,
                    i,
                    if signed {
                        CommentKind::LoadBearing
                    } else if doc {
                        CommentKind::DocBlock
                    } else {
                        CommentKind::Block
                    },
                );
            } else {
                i = literal(bytes, i, 0)?;
            }
        }
        Ok(())
    }
}

fn quotation(bytes: &[u8], i: usize) -> Option<(u8, usize)> {
    match bytes.get(i..)? {
        [q @ (b'\'' | b'"'), ..] => Some((*q, i + 1)),
        [0xe2, 0x80, 0x98..=0x9b, ..] => Some((b'\'', i + 3)),
        [0xe2, 0x80, 0x9c..=0x9e, ..] => Some((b'"', i + 3)),
        _ => None,
    }
}

fn boundary(bytes: &[u8], i: usize) -> bool {
    if i == 0 || i == byte_order_mark_width(bytes) || matches!(bytes[i - 1], b'\r' | b'\n') {
        return true;
    }
    let mark = if i >= 3 && quotation(bytes, i - 3).is_some_and(|(_, end)| end == i) {
        i - 3
    } else if bytes[i - 1].is_ascii_whitespace() || b";|(){}[],'\"".contains(&bytes[i - 1]) {
        i - 1
    } else {
        return false;
    };
    bytes[..mark]
        .iter()
        .rev()
        .take_while(|&&b| b == b'`')
        .count()
        .is_multiple_of(2)
}

fn braced_variable(bytes: &[u8], start: usize) -> End {
    let mut i = start + 2;
    while let Some(&c) = bytes.get(i) {
        match c {
            b'`' => i += 2,
            b'}' => return Ok(i + 1),
            _ => i += 1,
        }
    }
    Err(Unclosed::Region(start))
}

fn verbatim_argument(bytes: &[u8], mut i: usize) -> usize {
    let mut quoted = false;
    while let Some(&c) = bytes.get(i) {
        if matches!(c, b'\n' | b'\r') || (!quoted && (c == b'|' || starts(bytes, i, b"&&"))) {
            break;
        }
        if let Some((b'"', next)) = quotation(bytes, i) {
            quoted = !quoted;
            i = next;
        } else {
            i += 1;
        }
    }
    i
}

fn attached_suffix(bytes: &[u8], end: usize) -> usize {
    if starts(bytes, end, b"<#") {
        end + 2
    } else if starts(bytes, end, b"#") {
        end + 1
    } else {
        end
    }
}

fn literal(bytes: &[u8], i: usize, depth: usize) -> End {
    if let Some((quote, next)) = quotation(bytes, i) {
        let end = quoted(bytes, i, next, quote, depth)?;
        return Ok(if boundary(bytes, i) {
            end
        } else {
            attached_suffix(bytes, end)
        });
    }
    match bytes[i] {
        b'`' => Ok(i + 2),
        b'-' if starts(bytes, i, b"--%")
            && boundary(bytes, i)
            && bytes
                .get(i + 3)
                .is_none_or(|c| c.is_ascii_whitespace() || b";|&".contains(c)) =>
        {
            Ok(verbatim_argument(bytes, i + 3))
        }
        b'$' if starts(bytes, i, b"$(") && !boundary(bytes, i) => {
            Ok(attached_suffix(bytes, expression(bytes, i + 1, depth)?))
        }
        b'$' if starts(bytes, i, b"${") => Ok(attached_suffix(bytes, braced_variable(bytes, i)?)),
        b'[' | b']' => Ok(attached_suffix(bytes, i + 1)),
        b'@' if boundary(bytes, i) || (i > 0 && bytes[i - 1] == b'=') => {
            let Some((quote, mut end)) = quotation(bytes, i + 1) else {
                return Ok(i + 1);
            };
            while matches!(bytes.get(end), Some(b' ' | b'\t' | 12)) {
                end += 1;
            }
            if !matches!(bytes.get(end), Some(b'\r' | b'\n') | None) {
                if !boundary(bytes, i) {
                    return Ok(i + 1);
                }
                return Err(Unclosed::Heredoc(i));
            }
            powershell_body(bytes, i, end, quote, depth)
        }
        _ => Ok(i + 1),
    }
}

fn quoted(bytes: &[u8], start: usize, mut i: usize, quote: u8, depth: usize) -> End {
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    while let Some(&c) = bytes.get(i) {
        if let Some((mark, end)) = quotation(bytes, i)
            && mark == quote
        {
            if let Some((next, after)) = quotation(bytes, end)
                && next == quote
            {
                i = after;
            } else {
                return Ok(end);
            }
        } else if quote == b'"' && c == b'`' {
            i += 2;
        } else if quote == b'"' && starts(bytes, i, b"${") {
            i = braced_variable(bytes, i)?;
        } else if quote == b'"' && starts(bytes, i, b"$(") {
            i = expression(bytes, i + 1, depth)?;
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Literal(start))
}

fn powershell_body(bytes: &[u8], start: usize, end: usize, quote: u8, depth: usize) -> End {
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    let mut i = consume_newline(bytes, end);
    while i < bytes.len() {
        if matches!(bytes[i - 1], b'\r' | b'\n')
            && let Some((closing, after)) = quotation(bytes, i)
            && closing == quote
            && bytes.get(after) == Some(&b'@')
        {
            return Ok(after + 1);
        }
        if quote == b'\'' {
            i = consume_newline(bytes, line_end(bytes, i));
        } else if bytes[i] == b'`' {
            i += 2;
        } else if starts(bytes, i, b"${") {
            i = braced_variable(bytes, i)?;
        } else if starts(bytes, i, b"$(") {
            i = expression(bytes, i + 1, depth)?;
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Heredoc(start))
}

fn help_keyword(word: &[u8]) -> bool {
    [
        b".SYNOPSIS".as_slice(),
        b".DESCRIPTION",
        b".PARAMETER",
        b".EXAMPLE",
        b".NOTES",
        b".LINK",
        b".INPUTS",
        b".OUTPUTS",
        b".COMPONENT",
        b".ROLE",
        b".FUNCTIONALITY",
        b".FORWARDHELPTARGETNAME",
        b".FORWARDHELPCATEGORY",
        b".REMOTEHELPRUNSPACE",
        b".EXTERNALHELP",
    ]
    .iter()
    .any(|key| word.eq_ignore_ascii_case(key))
}

fn powershell_signature(bytes: &[u8], first: usize, mut end: usize) -> End {
    while end < bytes.len() {
        let start = consume_newline(bytes, end);
        end = line_end(bytes, start);
        let line = bytes[start..end].trim_ascii();
        if line == b"# SIG # End signature block" {
            return Ok(end);
        }
        if !line.starts_with(b"#") {
            break;
        }
    }
    Err(Unclosed::Region(first))
}

fn expression(bytes: &[u8], start: usize, depth: usize) -> End {
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    let mut i = start + 1;
    let mut balance = 1usize;
    while let Some(&b) = bytes.get(i) {
        if b == b'(' {
            balance += 1;
            i += 1;
        } else if b == b')' {
            balance -= 1;
            if balance == 0 {
                return Ok(i + 1);
            }
            i += 1;
        } else if b == b'#' && boundary(bytes, i) {
            i = line_end(bytes, i);
        } else if starts(bytes, i, b"<#") && boundary(bytes, i) {
            i = block(bytes, i, b"<#", b"#>", false)?;
        } else {
            i = literal(bytes, i, depth + 1)?;
        }
    }
    Err(Unclosed::Region(start))
}

fn signed_script(bytes: &[u8]) -> bool {
    let mut lines = bytes
        .trim_ascii_end()
        .rsplit(|b| matches!(b, b'\r' | b'\n'))
        .map(<[u8]>::trim_ascii)
        .filter(|line| !line.is_empty());
    lines.next() == Some(b"# SIG # End signature block".as_slice())
        && lines
            .take_while(|line| line.starts_with(b"#"))
            .any(|line| line == b"# SIG # Begin signature block")
}
