use crate::types::Wrap;

#[must_use]
pub(crate) fn reflow(lines: &[&str], wrap: Wrap) -> Option<Vec<String>> {
    if !wrap.rewrites() {
        return None;
    }
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut held: Vec<&str> = Vec::new();
    let mut under = Marker::none();
    let mut fenced = false;
    for (index, line) in lines.iter().enumerate() {
        let opener = fence_marker(line);
        if fenced || opener.is_some() {
            flush(&mut out, &mut held, &under, wrap);
            under = Marker::none();
            out.push((*line).to_owned());
            if opener.is_some() {
                fenced = !fenced;
            }
            continue;
        }
        if let Some(marker) = opens_an_item(line) {
            flush(&mut out, &mut held, &under, wrap);
            under = marker;
            held.push(line.get(under.first.len()..).unwrap_or_default());
        } else if under.is_item() && continues_an_item(line, &under) {
            held.push(line.trim_start());
        } else if reads_as_prose(line) {
            if under.is_item() {
                flush(&mut out, &mut held, &under, wrap);
                under = Marker::none();
            }
            held.push(line);
        } else {
            flush(&mut out, &mut held, &under, wrap);
            under = Marker::none();
            out.push((*line).to_owned());
            continue;
        }
        let carries_on = lines.get(index + 1).is_some_and(|next| {
            fence_marker(next).is_none()
                && opens_an_item(next).is_none()
                && (if under.is_item() {
                    continues_an_item(next, &under)
                } else {
                    reads_as_prose(next)
                })
        });
        if ends_at_a_break(line) || !carries_on {
            flush(&mut out, &mut held, &under, wrap);
            under = if carries_on && under.is_item() {
                Marker {
                    first: under.rest.clone(),
                    rest: under.rest,
                }
            } else {
                Marker::none()
            };
        }
    }
    flush(&mut out, &mut held, &under, wrap);
    (out.len() != lines.len() || out.iter().zip(lines).any(|(now, before)| now != before))
        .then_some(out)
}

struct Marker {
    first: String,
    rest: String,
}

impl Marker {
    fn none() -> Self {
        Self {
            first: String::new(),
            rest: String::new(),
        }
    }

    fn is_item(&self) -> bool {
        !self.first.is_empty()
    }
}

fn opens_an_item(line: &str) -> Option<Marker> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || !opens_a_list_item(trimmed) {
        return None;
    }
    let indent = &line[..line.len() - trimmed.len()];
    let at = trimmed.find(' ')?;
    let width = trimmed.len() - trimmed[at..].trim_start().len();
    let marker = &trimmed[..width];
    Some(Marker {
        first: format!("{indent}{marker}"),
        rest: format!("{indent}{}", " ".repeat(marker.chars().count())),
    })
}

fn continues_an_item(line: &str, under: &Marker) -> bool {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || !reads_as_prose(trimmed) {
        return false;
    }
    let indent = line.len() - trimmed.len();
    indent >= 1 && indent <= under.rest.chars().count() + 1
}

fn flush(out: &mut Vec<String>, held: &mut Vec<&str>, under: &Marker, wrap: Wrap) {
    if held.is_empty() {
        return;
    }
    let joined = join(held);
    held.clear();
    let pieces = if wrap.breaks_sentences() {
        sentences(&joined)
    } else {
        vec![joined]
    };
    for (index, piece) in pieces.into_iter().enumerate() {
        let prefix = if index == 0 {
            &under.first
        } else {
            &under.rest
        };
        out.push(format!("{prefix}{piece}"));
    }
}

fn join(held: &[&str]) -> String {
    let mut out = String::new();
    for piece in held {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        if !out.is_empty() && needs_a_space(out.chars().next_back(), piece.chars().next()) {
            out.push(' ');
        }
        out.push_str(piece);
    }
    out
}

fn needs_a_space(before: Option<char>, after: Option<char>) -> bool {
    match (before, after) {
        (Some(before), Some(after)) => {
            !(written_without_spaces(before) && written_without_spaces(after))
        }
        _ => false,
    }
}

const fn written_without_spaces(character: char) -> bool {
    matches!(
        character as u32,
        0x3000..=0x303f
            | 0x3040..=0x30ff
            | 0x3400..=0x4dbf
            | 0x4e00..=0x9fff
            | 0xac00..=0xd7af
            | 0xf900..=0xfaff
            | 0xff00..=0xffef
    )
}

pub(crate) fn fence_marker(line: &str) -> Option<char> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() >= 4 {
        return None;
    }
    let marker = trimmed.chars().next()?;
    if marker != '`' && marker != '~' {
        return None;
    }
    (trimmed.chars().take_while(|c| *c == marker).count() >= 3).then_some(marker)
}

fn reads_as_prose(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return false;
    }
    if line.len() - trimmed.len() >= 2 {
        return false;
    }
    let first = trimmed.as_bytes()[0];
    if first == b'#' {
        return false;
    }
    if matches!(first, b'>' | b'|') || is_rule(trimmed) {
        return false;
    }
    if opens_a_list_item(trimmed) {
        return false;
    }
    if matches!(first, b'@' | b'\\' | b':') || opens_a_named_section(trimmed) {
        return false;
    }
    if opens_a_link_reference(trimmed) {
        return false;
    }
    if is_aligned(trimmed) {
        return false;
    }
    !reads_as_code(trimmed)
}

fn opens_a_link_reference(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix('[') else {
        return false;
    };
    let Some((_, destination)) = rest.split_once("]:") else {
        return false;
    };
    let destination = destination.trim();
    !destination.is_empty() && !destination.contains(char::is_whitespace)
}

fn is_rule(trimmed: &str) -> bool {
    let bytes = trimmed.as_bytes();
    let marker = bytes[0];
    let drawn_throughout = matches!(marker, b'-' | b'=' | b'_' | b'*')
        && trimmed.len() >= 3
        && bytes
            .iter()
            .all(|byte| *byte == marker || *byte == b' ' || *byte == b'\t');
    drawn_throughout || ends_in_a_drawn_run(bytes)
}

fn ends_in_a_drawn_run(bytes: &[u8]) -> bool {
    let Some(last) = bytes.last().copied() else {
        return false;
    };
    matches!(last, b'-' | b'=' | b'_' | b'*' | b'~' | b'#')
        && bytes.iter().rev().take_while(|byte| **byte == last).count() >= 4
}

fn opens_a_list_item(trimmed: &str) -> bool {
    let bytes = trimmed.as_bytes();
    if matches!(bytes[0], b'-' | b'*' | b'+') && matches!(bytes.get(1), None | Some(b' ')) {
        return true;
    }
    let digits = bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    digits > 0
        && matches!(bytes.get(digits), Some(b'.' | b')'))
        && matches!(bytes.get(digits + 1), None | Some(b' '))
}

fn opens_a_named_section(trimmed: &str) -> bool {
    let Some(head) = trimmed.split(':').next() else {
        return false;
    };
    head.len() < trimmed.len()
        && !head.is_empty()
        && head.len() <= 12
        && head.chars().next().is_some_and(char::is_uppercase)
        && head.chars().all(char::is_alphabetic)
        && trimmed[head.len() + 1..].trim().is_empty()
}

fn is_aligned(trimmed: &str) -> bool {
    trimmed.split("  ").filter(|part| !part.is_empty()).count() > 2
}

fn reads_as_code(trimmed: &str) -> bool {
    trimmed.ends_with('{') || trimmed.ends_with('}')
}

fn ends_at_a_break(line: &str) -> bool {
    let trimmed = line.trim_end();
    let mut chars = trimmed.chars().rev();
    for character in chars.by_ref() {
        if !is_closer(character) {
            return is_sentence_ender(character) || is_clause_ender(character);
        }
    }
    false
}

const fn is_closer(character: char) -> bool {
    matches!(
        character,
        '"' | '\'' | ')' | ']' | '}' | '»' | '”' | '’' | '」' | '』' | '）' | '】'
    )
}

const fn is_sentence_ender(character: char) -> bool {
    matches!(
        character,
        '.' | '!' | '?' | '。' | '．' | '！' | '？' | '…' | '‥'
    )
}

const fn is_clause_ender(character: char) -> bool {
    matches!(
        character,
        ',' | ';' | ':' | '、' | '，' | '；' | '：' | '—' | '–'
    )
}

fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0;
    let characters: Vec<(usize, char)> = text.char_indices().collect();
    let mut index = 0;
    while index < characters.len() {
        let (offset, character) = characters[index];
        if in_code_span(text, offset) {
            index += 1;
            continue;
        }
        if !is_sentence_ender(character) || !ends_a_word(text, offset) {
            index += 1;
            continue;
        }
        let mut end = index + 1;
        while end < characters.len() && is_closer(characters[end].1) {
            end += 1;
        }
        let after = characters.get(end).map(|(_, c)| *c);
        let breaks = match character {
            '.' | '!' | '?' => {
                after.is_some_and(char::is_whitespace) && !abbreviation_before(text, offset)
            }
            _ => after.is_some(),
        };
        if !breaks {
            index = end;
            continue;
        }
        let cut = characters.get(end).map_or(text.len(), |(at, _)| *at);
        let piece = text[start..cut].trim();
        if !piece.is_empty() {
            out.push(piece.to_owned());
        }
        start = cut;
        index = end;
    }
    let rest = text[start..].trim();
    if !rest.is_empty() {
        out.push(rest.to_owned());
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn ends_a_word(text: &str, offset: usize) -> bool {
    text[..offset].chars().next_back().is_some_and(|before| {
        before.is_alphanumeric()
            || is_closer(before)
            || is_sentence_ender(before)
            || written_without_spaces(before)
            || before == '`'
    })
}

const ABBREVIATIONS: [&str; 18] = [
    "e.g", "i.e", "etc", "cf", "vs", "al", "mr", "mrs", "ms", "dr", "prof", "fig", "no", "vol",
    "ch", "pp", "st", "approx",
];

fn abbreviation_before(text: &str, offset: usize) -> bool {
    let head = &text[..offset];
    let word = head
        .rsplit(|c: char| c.is_whitespace())
        .next()
        .unwrap_or_default();
    let word = word.trim_start_matches(|c: char| !c.is_alphanumeric());
    let folded = word.to_ascii_lowercase();
    word.chars().count() == 1 || ABBREVIATIONS.contains(&folded.as_str())
}

fn in_code_span(text: &str, offset: usize) -> bool {
    !text[..offset].matches('`').count().is_multiple_of(2)
}
