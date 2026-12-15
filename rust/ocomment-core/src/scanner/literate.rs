use super::{
    ByteSpan, Comment, Dialect, Language, byte_order_mark_width, consume_newline, line_end,
};

pub(super) struct Literate {
    pub(super) bytes: Vec<u8>,
    gaps: Vec<ByteSpan>,
}

impl Literate {
    pub(super) fn gaps_in(&self, start: usize, end: usize) -> Option<Box<[ByteSpan]>> {
        let first = self.gaps.partition_point(|gap| gap.end <= start);
        let mut gaps = self.gaps[first..]
            .iter()
            .take_while(|gap| gap.start < end)
            .peekable();
        gaps.peek()?;
        Some(
            gaps.map(|gap| {
                ByteSpan::new(gap.start.saturating_sub(start), gap.end.min(end) - start)
            })
            .collect(),
        )
    }
}

fn host_language(dialect: Dialect) -> Option<Language> {
    match dialect {
        Dialect::LiterateHaskell => Some(Language::Haskell),
        Dialect::CryptolTex | Dialect::CryptolRst | Dialect::CryptolMarkdown => {
            Some(Language::Cryptol)
        }
        Dialect::LiterateIdris
        | Dialect::IdrisMarkdown
        | Dialect::IdrisTypst
        | Dialect::IdrisOrg
        | Dialect::IdrisTex => Some(Language::Idris),
        Dialect::LiterateAgda
        | Dialect::AgdaMarkdown
        | Dialect::AgdaTypst
        | Dialect::AgdaOrg
        | Dialect::AgdaRst
        | Dialect::AgdaForester => Some(Language::Agda),
        Dialect::Standard
        | Dialect::Jsx
        | Dialect::Tsx
        | Dialect::ObjectiveC
        | Dialect::ObjectiveCpp
        | Dialect::GnuC
        | Dialect::GnuCpp
        | Dialect::Cuda
        | Dialect::PosixSh
        | Dialect::Bash53
        | Dialect::Zsh
        | Dialect::PostgreSql
        | Dialect::MySql
        | Dialect::Sqlite
        | Dialect::TSql
        | Dialect::Oracle
        | Dialect::Scss
        | Dialect::Sass
        | Dialect::IdrisPackage => None,
    }
}

pub(crate) fn applies(language: Language, dialect: Dialect) -> bool {
    host_language(dialect) == Some(language)
}

pub(super) fn projected_code(source: &[u8], dialect: Dialect) -> Option<Vec<u8>> {
    host_language(dialect)?;
    let mut code = unlit(source, dialect).ok()?.bytes;
    code[..byte_order_mark_width(source)].fill(b' ');
    for (i, byte) in code.iter_mut().enumerate() {
        if *byte == b'\r' && source.get(i + 1) != Some(&b'\n') {
            *byte = b'\n';
        }
    }
    Some(code)
}

pub(crate) fn project_literate_spans(source: &[u8], comments: &mut [Comment], dialect: Dialect) {
    let projection = unlit(source, dialect);
    for comment in comments {
        let span = comment.span;
        comment.literate_gaps = match &projection {
            Ok(code) => code.gaps_in(span.start, span.end),
            Err(_) => Some(Box::new([ByteSpan::new(0, span.end - span.start)])),
        };
    }
}

fn agda_opens(line: &[u8], marker: &[u8]) -> bool {
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            b'%' => return false,
            b'\\' if line[i..].starts_with(marker) => return true,
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
    false
}

fn opening(line: &[u8], dialect: Dialect) -> Option<(&'static [u8], bool)> {
    if dialect == Dialect::IdrisTex {
        return match line {
            b"\\begin{code}" => Some((b"\\end{code}", true)),
            b"\\begin{hidden}" => Some((b"\\end{hidden}", true)),
            _ => None,
        };
    }
    if dialect == Dialect::IdrisOrg {
        let command = super::regions::first_word(line);
        let close: &[u8] = if command.eq_ignore_ascii_case(b"#+begin_src") {
            b"#+end_src"
        } else if command.eq_ignore_ascii_case(b"#+begin_comment") {
            b"#+end_comment"
        } else {
            return None;
        };
        let label = line[command.len()..].trim_ascii();
        return Some((
            close,
            label.eq_ignore_ascii_case(b"idris") || label.eq_ignore_ascii_case(b"idris2"),
        ));
    }
    if dialect == Dialect::AgdaOrg {
        let directive = super::regions::first_word(line);
        if !directive.eq_ignore_ascii_case(b"#+begin_src") {
            return None;
        }
        let label = super::regions::first_word(&line[directive.len()..]);
        return Some((b"#+end_src", label.eq_ignore_ascii_case(b"agda2")));
    }
    if dialect == Dialect::IdrisMarkdown && line == b"<!-- idris" {
        return Some((b"-->", true));
    }
    if dialect == Dialect::IdrisTypst && line == b"/* idris" {
        return Some((b"*/", true));
    }
    let mark = *line.first()?;
    let close: &[u8] = match mark {
        b'`' => b"```",
        b'~' if dialect == Dialect::IdrisMarkdown => b"~~~",
        _ => return None,
    };
    let width = line.iter().take_while(|&&b| b == mark).count();
    if width < 3 {
        return None;
    }
    let tag = &line[width..];
    let code = if matches!(dialect, Dialect::IdrisMarkdown | Dialect::IdrisTypst) {
        matches!(super::regions::first_word(tag), b"idris" | b"idris2")
    } else {
        tag.is_empty() || tag == b"agda"
    };
    Some((close, code))
}

#[derive(Default)]
enum CryptolRst {
    #[default]
    Text,
    Options,
    Code,
}

impl CryptolRst {
    fn includes(&mut self, line: &[u8]) -> bool {
        let Ok(text) = std::str::from_utf8(line) else {
            *self = Self::Text;
            return false;
        };
        match self {
            Self::Options => {
                if text.trim().is_empty() {
                    *self = Self::Code;
                }
                false
            }
            Self::Code if text.is_empty() || text.starts_with(char::is_whitespace) => true,
            Self::Text | Self::Code => {
                let mut words = text.split_whitespace();
                *self = if words.next() == Some("..")
                    && matches!(words.next(), Some("sourcecode::" | "code-block::"))
                    && words.next() == Some("cryptol")
                    && words.next().is_none()
                {
                    Self::Options
                } else {
                    Self::Text
                };
                false
            }
        }
    }
}

enum CryptolMarkdown {
    Text,
    AfterBlank,
    Indented,
    Fenced {
        width: usize,
        code: bool,
        start: usize,
    },
}

impl CryptolMarkdown {
    fn includes(&mut self, line: &[u8], pos: usize) -> bool {
        let spaces = line.iter().take_while(|&&b| b == b' ').count();
        let rest = &line[spaces..];
        let ticks = rest.iter().take_while(|&&b| b == b'`').count();
        let info = &rest[ticks..];
        let indented = spaces >= 4 || line.starts_with(b"\t");
        match *self {
            Self::Fenced { width, code, .. } => {
                if ticks >= width && info.iter().all(|&b| b == b' ') {
                    *self = Self::Text;
                    return false;
                }
                code
            }
            Self::Indented if indented => true,
            Self::Text | Self::AfterBlank | Self::Indented
                if ticks >= 3 && !info.contains(&b'`') =>
            {
                let code =
                    std::str::from_utf8(info).is_ok_and(|s| matches!(s.trim(), "" | "cryptol"));
                *self = Self::Fenced {
                    width: ticks,
                    code,
                    start: pos,
                };
                false
            }
            Self::AfterBlank if indented => {
                *self = Self::Indented;
                true
            }
            Self::Text | Self::AfterBlank | Self::Indented => {
                *self = if std::str::from_utf8(line).is_ok_and(|s| s.trim().is_empty()) {
                    Self::AfterBlank
                } else {
                    Self::Text
                };
                false
            }
        }
    }
}

pub(super) fn unlit(source: &[u8], dialect: Dialect) -> Result<Literate, usize> {
    let mut bytes = source.to_vec();
    let mut gaps = Vec::new();
    let mut begin = None;
    let mut markdown = CryptolMarkdown::AfterBlank;
    let mut cryptol_rst = CryptolRst::default();
    let mut rst_prefix: Option<&[u8]> = None;
    let mut fence: Option<(&[u8], bool, usize)> = None;
    let mut pos = byte_order_mark_width(source);
    while pos < source.len() {
        let end = if dialect == Dialect::LiterateHaskell {
            super::haskell::ghc_line_end(source, pos)
        } else {
            line_end(source, pos)
        };
        let line = &source[pos..end];
        let until = if dialect == Dialect::CryptolMarkdown {
            if markdown.includes(line, pos) {
                pos
            } else {
                end
            }
        } else if dialect == Dialect::CryptolRst {
            if cryptol_rst.includes(line) { pos } else { end }
        } else if dialect == Dialect::AgdaRst {
            let indent = line
                .iter()
                .take_while(|b| matches!(b, b' ' | b'\t'))
                .count();
            let text = line[indent..].trim_ascii_end();
            if text.is_empty() {
                pos
            } else if indent > 0 && rst_prefix.is_some_and(|prefix| line.starts_with(prefix)) {
                if rst_prefix == Some(b"") {
                    rst_prefix = Some(&line[..indent]);
                }
                pos
            } else {
                let directive = super::regions::first_word(text) == b"..";
                rst_prefix = (!directive && text.ends_with(b"::")).then_some(&[][..]);
                end
            }
        } else if matches!(
            dialect,
            Dialect::AgdaMarkdown
                | Dialect::IdrisMarkdown
                | Dialect::AgdaTypst
                | Dialect::IdrisTypst
                | Dialect::AgdaOrg
                | Dialect::IdrisOrg
                | Dialect::IdrisTex
        ) {
            let text = line.trim_ascii();
            if let Some((close, code, _)) = fence {
                if text == close
                    || (dialect == Dialect::IdrisOrg && text.eq_ignore_ascii_case(close))
                    || (dialect == Dialect::AgdaOrg
                        && text
                            .get(..close.len())
                            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(close)))
                    || (matches!(close, b"```" | b"~~~")
                        && text.len() >= close.len()
                        && text.iter().all(|&b| b == close[0]))
                {
                    fence = None;
                    end
                } else if code {
                    pos
                } else {
                    end
                }
            } else {
                let indented = line.len() != line.trim_ascii_start().len();
                if !indented
                    || matches!(
                        dialect,
                        Dialect::AgdaMarkdown | Dialect::AgdaTypst | Dialect::AgdaOrg
                    )
                {
                    fence = opening(text, dialect).map(|(close, code)| (close, code, pos));
                }
                end
            }
        } else if matches!(dialect, Dialect::LiterateAgda | Dialect::AgdaForester) {
            let (open, close): (&[u8], &[u8]) = if dialect == Dialect::AgdaForester {
                (b"\\agda{", b"}")
            } else {
                (b"\\begin{code}", b"\\end{code}")
            };
            if begin.is_some() {
                let first = line
                    .iter()
                    .take_while(|b| matches!(b, b' ' | b'\t'))
                    .count();
                if line[first..].starts_with(close) {
                    begin = None;
                    end
                } else {
                    pos
                }
            } else {
                if agda_opens(line, open) {
                    begin = Some(pos);
                }
                end
            }
        } else if dialect == Dialect::LiterateIdris {
            if matches!(line.first(), Some(b'>' | b'<')) {
                pos + 1
            } else {
                end
            }
        } else if line.starts_with(b"\\begin{code}") {
            if begin.is_some() {
                return Err(pos);
            }
            begin = Some(pos);
            end
        } else if line.starts_with(b"\\end{code}") {
            begin.take().ok_or(pos)?;
            end
        } else if begin.is_some() {
            pos
        } else if dialect == Dialect::LiterateHaskell && line.starts_with(b">") {
            pos + 1
        } else {
            end
        };
        if until > pos {
            bytes[pos..until].fill(b' ');
            gaps.push(ByteSpan::new(pos, until));
        }
        pos = consume_newline(source, end);
    }
    if let CryptolMarkdown::Fenced { start, .. } = markdown {
        return Err(start);
    }
    if let Some(start) = begin.or_else(|| fence.map(|(_, _, start)| start)) {
        Err(start)
    } else {
        Ok(Literate { bytes, gaps })
    }
}
