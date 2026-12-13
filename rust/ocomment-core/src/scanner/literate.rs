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

pub(crate) fn applies(language: Language, dialect: Dialect) -> bool {
    matches!(
        (language, dialect),
        (Language::Haskell, Dialect::LiterateHaskell)
            | (Language::Idris, Dialect::LiterateIdris)
            | (
                Language::Agda,
                Dialect::LiterateAgda | Dialect::AgdaMarkdown
            )
    )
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

fn agda_tex_opens(line: &[u8]) -> bool {
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            b'%' => return false,
            b'\\' if line[i..].starts_with(b"\\begin{code}") => return true,
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
    false
}

fn opening(line: &[u8]) -> Option<(&'static [u8], bool)> {
    let width = line.iter().take_while(|&&b| b == b'`').count();
    if width < 3 {
        return None;
    }
    let tag = super::regions::first_word(&line[width..]);
    Some((b"```", tag.is_empty() || tag == b"agda"))
}

pub(super) fn unlit(source: &[u8], dialect: Dialect) -> Result<Literate, usize> {
    let mut bytes = source.to_vec();
    let mut gaps = Vec::new();
    let mut begin = None;
    let mut fence: Option<(&[u8], bool, usize)> = None;
    let mut pos = byte_order_mark_width(source);
    while pos < source.len() {
        let end = if dialect == Dialect::LiterateHaskell {
            super::haskell::ghc_line_end(source, pos)
        } else {
            line_end(source, pos)
        };
        let line = &source[pos..end];
        let until = if dialect == Dialect::AgdaMarkdown {
            let text = line.trim_ascii();
            if let Some((close, code, _)) = fence {
                if text.starts_with(close) && text[close.len()..].iter().all(|b| *b == b'`') {
                    fence = None;
                    end
                } else if code {
                    pos
                } else {
                    end
                }
            } else {
                fence = opening(text).map(|(close, code)| (close, code, pos));
                end
            }
        } else if dialect == Dialect::LiterateAgda {
            if begin.is_some() {
                let first = line
                    .iter()
                    .take_while(|b| matches!(b, b' ' | b'\t'))
                    .count();
                if line[first..].starts_with(b"\\end{code}") {
                    begin = None;
                    end
                } else {
                    pos
                }
            } else {
                if agda_tex_opens(line) {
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
        } else if line.starts_with(b">") {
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
    if let Some(start) = begin.or_else(|| fence.map(|(_, _, start)| start)) {
        Err(start)
    } else {
        Ok(Literate { bytes, gaps })
    }
}
