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

fn idris_separator(suffix: &[u8]) -> Option<usize> {
    const NO_BREAK_SPACE: &[u8] = "\u{00a0}".as_bytes();
    match suffix {
        [b' ' | b'\t' | b'\x0b' | b'\x0c', ..] => Some(1),
        _ if suffix.starts_with(NO_BREAK_SPACE) => Some(NO_BREAK_SPACE.len()),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum FenceEnd {
    AgdaOrg,
    AgdaBackticks,
    Idris(&'static [u8]),
}

impl FenceEnd {
    fn matches(self, line: &[u8]) -> bool {
        match self {
            Self::AgdaOrg => trim_agda_markup(line)
                .get(..b"#+end_src".len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"#+end_src")),
            Self::AgdaBackticks => trim_agda_markup(line) == b"```",
            Self::Idris(close) => memchr::memmem::find(line, close).is_some(),
        }
    }
}

fn agda_markup_space(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == 0x0b
}

fn trim_agda_markup(line: &[u8]) -> &[u8] {
    let content = |byte: &u8| !agda_markup_space(*byte);
    match (
        line.iter().position(content),
        line.iter().rposition(content),
    ) {
        (Some(first), Some(last)) => &line[first..=last],
        _ => &[],
    }
}

fn opening(line: &[u8], dialect: Dialect) -> Option<(FenceEnd, bool)> {
    if dialect == Dialect::AgdaOrg {
        const MARKER: &[u8] = b"#+begin_src agda2";
        let opens = line.windows(MARKER.len()).enumerate().any(|(at, token)| {
            token.eq_ignore_ascii_case(MARKER)
                && line
                    .get(at + MARKER.len())
                    .is_none_or(|byte| agda_markup_space(*byte))
        });
        return opens.then_some((FenceEnd::AgdaOrg, true));
    }
    if matches!(dialect, Dialect::AgdaMarkdown | Dialect::AgdaTypst) {
        let line = trim_agda_markup(line);
        let code = line.ends_with(b"```") || line.ends_with(b"```agda");
        let foreign = line
            .strip_prefix(b"```")
            .is_some_and(|tag| tag.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'-'));
        return (code || foreign).then_some((FenceEnd::AgdaBackticks, code));
    }
    const IDRIS_FENCES: &[(Dialect, &[u8], &[u8])] = &[
        (Dialect::IdrisMarkdown, b"```idris", b"```"),
        (Dialect::IdrisMarkdown, b"~~~idris", b"~~~"),
        (Dialect::IdrisMarkdown, b"<!-- idris", b"-->"),
        (Dialect::IdrisTypst, b"```idris", b"```"),
        (Dialect::IdrisTypst, b"/* idris", b"*/"),
        (Dialect::IdrisTex, b"\\begin{code}", b"\\end{code}"),
        (Dialect::IdrisTex, b"\\begin{hidden}", b"\\end{hidden}"),
        (Dialect::IdrisOrg, b"#+BEGIN_SRC idris", b"#+END_SRC"),
        (Dialect::IdrisOrg, b"#+begin_src idris", b"#+end_src"),
        (
            Dialect::IdrisOrg,
            b"#+BEGIN_COMMENT idris",
            b"#+END_COMMENT",
        ),
        (
            Dialect::IdrisOrg,
            b"#+begin_comment idris",
            b"#+end_comment",
        ),
    ];
    IDRIS_FENCES.iter().find_map(|&(host, start, close)| {
        (dialect == host && line.starts_with(start)).then_some((FenceEnd::Idris(close), true))
    })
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
    let mut fence: Option<(FenceEnd, bool, usize)> = None;
    let mut last_closers = std::collections::BTreeMap::new();
    let agda = host_language(dialect) == Some(Language::Agda);
    let mut pos = byte_order_mark_width(source);
    while pos < source.len() {
        let end = if agda {
            super::agda_line_end(source, pos)
        } else if dialect == Dialect::LiterateHaskell {
            super::lf_line_end(source, pos)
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
            let text = trim_agda_markup(&line[indent..]);
            if std::str::from_utf8(text).is_ok_and(|s| s.trim().is_empty()) {
                pos
            } else if indent > 0 && rst_prefix.is_some_and(|prefix| line.starts_with(prefix)) {
                if rst_prefix == Some(b"") {
                    rst_prefix = Some(&line[..indent]);
                }
                pos
            } else {
                let directive = text
                    .strip_prefix(b"..")
                    .is_some_and(|tail| tail.first().is_none_or(|byte| agda_markup_space(*byte)));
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
                if close.matches(line) {
                    fence = None;
                    end
                } else if code {
                    pos
                } else {
                    end
                }
            } else if dialect == Dialect::IdrisOrg
                && let Some(space) = line.strip_prefix(b"#+IDRIS:").and_then(idris_separator)
            {
                pos + b"#+IDRIS:".len() + space
            } else {
                let header = if host_language(dialect) == Some(Language::Idris) {
                    line
                } else {
                    text
                };
                fence = opening(header, dialect)
                    .filter(|&(close, _)| match close {
                        FenceEnd::AgdaOrg | FenceEnd::AgdaBackticks => true,
                        FenceEnd::Idris(marker) => last_closers
                            .entry(marker)
                            .or_insert_with(|| memchr::memmem::rfind(source, marker))
                            .is_some_and(|last| last > end),
                    })
                    .map(|(close, code)| (close, code, pos));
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
            match line {
                [b'>' | b'<', suffix @ ..] => {
                    idris_separator(suffix).map_or(end, |space| pos + 1 + space)
                }
                _ => end,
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
        if host_language(dialect) == Some(Language::Idris)
            && source.get(end) == Some(&b'\r')
            && source.get(end + 1) != Some(&b'\n')
        {
            bytes[end] = b'\n';
        }
        pos = if agda && let Some(width) = super::non_ascii_line_break_width(source, end) {
            end + width
        } else {
            consume_newline(source, end)
        };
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
