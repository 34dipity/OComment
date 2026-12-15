use super::{
    CommentKind, Dialect, Language, Scanner, byte_order_mark_width, line_end, literate,
    regions::{
        End, Unclosed, block, escaped_quote, first_word, lean_name_or_raw, lean_string,
        repeated_quote,
    },
    starts,
};

impl Scanner<'_> {
    pub(super) fn scan_proof(&mut self) {
        if let Err(error) = self.proof_tokens() {
            self.report_unclosed(error);
        }
    }

    fn idris_package(&mut self) -> Result<(), Unclosed> {
        let bytes = self.source;
        let mut i = byte_order_mark_width(bytes);
        while i < bytes.len() {
            let start = i;
            if starts(bytes, start, b"--") {
                i = super::lf_line_end(bytes, start);
                self.add_comment(start, i, CommentKind::Line);
            } else if starts(bytes, start, b"{-") {
                i = nested_comment(bytes, start, Language::Idris)?;
                self.add_comment(start, i, CommentKind::Block);
            } else if bytes[start] == b'"' {
                i = escaped_quote(bytes, start)?;
            } else {
                i = package_word_end(bytes, start);
            }
        }
        Ok(())
    }

    fn proof_tokens(&mut self) -> Result<(), Unclosed> {
        let lang = self.language;
        let dialect = self.options.dialect;
        if lang == Language::Idris && dialect == Dialect::IdrisPackage {
            return self.idris_package();
        }
        let projection = if literate::applies(lang, dialect) {
            Some(literate::unlit(self.source, dialect).map_err(Unclosed::Region)?)
        } else {
            None
        };
        let bytes = projection
            .as_ref()
            .map_or(self.source, |p| p.bytes.as_slice());
        let comment_end = if matches!(lang, Language::Lean | Language::Idris) {
            super::lf_line_end
        } else if lang == Language::Agda {
            super::agda_line_end
        } else {
            line_end
        };
        let mut psl = Psl::default();
        let mut i = byte_order_mark_width(bytes);
        if starts(bytes, i, b"#!") {
            let end = line_end(bytes, i);
            self.add_comment(i, end, CommentKind::Shebang);
            i = end;
        }
        while i < bytes.len() {
            let start = i;
            let rest = &bytes[i..];
            if lang == Language::Dimacs {
                if bytes[i].is_ascii_whitespace() {
                    i += 1;
                    continue;
                }
                i = line_end(bytes, start);
                if rest[0] == b'c' {
                    let kind = if protected_name(lang, &bytes[start..i]).is_some() {
                        CommentKind::LoadBearing
                    } else {
                        CommentKind::Line
                    };
                    self.add_comment(start, i, kind);
                }
                continue;
            }
            if lang == Language::Metamath {
                if bytes[i].is_ascii_whitespace() {
                    i += 1;
                } else {
                    i = super::regions::token_end(bytes, start);
                    if &bytes[start..i] == b"$(" {
                        i = metamath_comment(bytes, start, i)?;
                        self.add_comment(start, i, block_kind(lang, &bytes[start..i], &bytes[i..]));
                    }
                }
                continue;
            }
            if let Some(end) = opaque(bytes, i, lang) {
                i = end?;
                continue;
            }
            if line_body(lang, rest).is_some() {
                i = comment_end(bytes, i);
                let raw = &bytes[start..i];
                let kind = if (lang == Language::Idris && raw.starts_with(b"|||"))
                    || (matches!(lang, Language::Fstar | Language::Dafny | Language::Quint)
                        && raw.starts_with(b"///"))
                {
                    CommentKind::DocLine
                } else if (lang == Language::Vhdl && psl.includes(bytes, start, i))
                    || protected_name(lang, raw).is_some()
                {
                    CommentKind::LoadBearing
                } else {
                    CommentKind::Line
                };
                self.add_comment(start, i, kind);
                continue;
            }
            i = if (matches!(lang, Language::Rocq | Language::Whyml) && rest.starts_with(b"(*"))
                || (lang == Language::Idris && rest.starts_with(b"{-"))
            {
                nested_comment(bytes, start, lang)?
            } else if lang == Language::Beluga && rest.starts_with(b"%{{") {
                block(bytes, start, b"%{{", b"}}%", true)?
            } else if let Some((left, right, nested)) = delimiters(lang)
                && rest.starts_with(left)
            {
                block(bytes, start, left, right, nested)?
            } else {
                i = if lang == Language::Agda {
                    agda_name_end(bytes, i)
                } else if lang == Language::Idris {
                    idris_symbol_end(bytes, i)
                } else {
                    i + 1
                };
                continue;
            };
            let kind = block_kind(lang, &bytes[start..i], &bytes[i..]);
            self.add_comment(start, i, kind);
            if let Some(view) = &projection
                && let Some(comment) = self.comments.last_mut()
            {
                comment.literate_gaps = view.gaps_in(start, i);
            }
        }
        Ok(())
    }
}

fn delimiters(lang: Language) -> Option<(&'static [u8], &'static [u8], bool)> {
    use Language::*;
    if lang == Lean {
        Some((b"/-", b"-/", true))
    } else if matches!(lang, Agda | Idris) {
        Some((b"{-", b"-}", true))
    } else if matches!(
        lang,
        Rocq | Isabelle | Sml | Fstar | Whyml | Tla | Easycrypt | Proverif
    ) {
        Some((b"(*", b"*)", true))
    } else if matches!(
        lang,
        Dafny | Boogie | Cryptol | Saw | Lambdapi | Abella | Tamarin
    ) {
        Some((b"/*", b"*/", true))
    } else if matches!(
        lang,
        Viper | Quint | Alloy | Tptp | Promela | Systemverilog | Bmethod | Vhdl
    ) {
        Some((b"/*", b"*/", false))
    } else if lang == Acl2 {
        Some((b"#|", b"|#", true))
    } else if lang == Dedukti {
        Some((b"(;", b";)", true))
    } else if matches!(lang, Twelf | Beluga) {
        Some((b"%{", b"}%", true))
    } else {
        None
    }
}

fn agda_name_end(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    while let Some(&byte) = bytes.get(i) {
        let (ch, width) = crate::transform::utf8_character(bytes, i, bytes.len()).unwrap_or((
            if byte.is_ascii() {
                char::from(byte)
            } else {
                char::REPLACEMENT_CHARACTER
            },
            1,
        ));
        if ch.is_whitespace() || ".;{}()@\"".contains(ch) {
            return if i == start { i + width } else { i };
        }
        i += width;
    }
    i
}

fn lean_guard_follows(mut after: &[u8]) -> bool {
    loop {
        after = after.trim_ascii_start();
        if let Some(tail) = after.strip_prefix(b"#guard_msgs") {
            return tail
                .first()
                .is_none_or(|b| b.is_ascii_whitespace() || *b == b'(')
                || tail.starts_with(b"--")
                || tail.starts_with(b"/-");
        }
        if after.starts_with(b"--") {
            after = &after[super::lf_line_end(after, 2)..];
        } else if after.starts_with(b"/-") && !matches!(after.get(2), Some(b'-' | b'!')) {
            let Ok(end) = block(after, 0, b"/-", b"-/", true) else {
                return false;
            };
            after = &after[end..];
        } else {
            return false;
        }
    }
}

fn line_body(lang: Language, raw: &[u8]) -> Option<&[u8]> {
    use Language::*;
    match (lang, raw.first()?) {
        (Lean | Agda | Idris | Alloy | Nusmv | Ada | Vhdl, b'-') => raw.strip_prefix(b"--"),
        (Tla, b'\\') => raw.strip_prefix(b"\\*"),
        (Pvs | Tptp | Abella, b'%') | (Smtlib | Acl2, b';') => Some(&raw[1..]),
        (Dimacs, b'c') => Some(&raw[1..]),
        (Mizar, b':') => raw.strip_prefix(b"::"),
        (Beluga, b'%') if !raw.starts_with(b"%{") => Some(&raw[1..]),
        (Twelf, b'%')
            if raw
                .get(1)
                .is_none_or(|b| b.is_ascii_whitespace() || matches!(*b, b'%' | 0x0b)) =>
        {
            Some(&raw[1..])
        }
        (Idris, b'|') => raw.strip_prefix(b"|||"),
        (
            Fstar | Dafny | Boogie | Viper | Quint | Alloy | Promela | Systemverilog | Cryptol
            | Saw | Lambdapi | Tamarin | Prism | Bmethod,
            b'/',
        ) => raw.strip_prefix(b"//"),
        _ => None,
    }
}

#[derive(Default)]
struct Psl {
    continuation: Option<usize>,
    braces: usize,
}

impl Psl {
    fn includes(&mut self, bytes: &[u8], start: usize, end: usize) -> bool {
        let body = &bytes[start + 2..end];
        if self.continuation != Some(start) {
            if !first_word(body).eq_ignore_ascii_case(b"psl") {
                return false;
            }
            self.braces = 0;
        }
        let mut string = false;
        let mut complete = false;
        for &b in body {
            match b {
                b'"' => string = !string,
                _ if string => {}
                b'{' => self.braces += 1,
                b'}' => self.braces = self.braces.saturating_sub(1),
                b';' if self.braces == 0 => complete = true,
                _ if !b.is_ascii_whitespace() => complete = false,
                _ => {}
            }
        }
        self.continuation = if complete || end == bytes.len() {
            None
        } else {
            let pos = super::consume_newline(bytes, end);
            Some(
                pos + bytes[pos..]
                    .iter()
                    .take_while(|b| matches!(b, b' ' | b'\t'))
                    .count(),
            )
        };
        true
    }
}

fn vunit(text: &[u8]) -> bool {
    let name = |value: &[u8]| {
        value
            .first()
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    };
    text.iter().enumerate().any(|(i, &b)| {
        if !matches!(b, b'v' | b'V') {
            return false;
        }
        let rest = &text[i..];
        if rest
            .get(..6)
            .is_some_and(|m| m.eq_ignore_ascii_case(b"vunit:"))
        {
            let attr = rest[6..].trim_ascii_start();
            name(attr.strip_prefix(b".").unwrap_or(attr))
        } else {
            rest.get(..12)
                .is_some_and(|m| m.eq_ignore_ascii_case(b"vunit_pragma"))
                && rest.get(12).is_some_and(u8::is_ascii_whitespace)
                && name(rest[12..].trim_ascii_start())
        }
    })
}

fn synthesis(body: &[u8]) -> bool {
    let word = first_word(body);
    [
        b"synthesis".as_slice(),
        b"synopsys",
        b"pragma",
        b"verilator",
        b"translate_on",
        b"translate_off",
    ]
    .iter()
    .any(|marker| word.eq_ignore_ascii_case(marker))
}

fn abella_name(raw: &[u8]) -> Option<usize> {
    fn initial(c: u8) -> bool {
        c.is_ascii_alphabetic() || b"=`'?$".contains(&c)
    }

    if !initial(*raw.first()?) {
        return None;
    }
    Some(
        raw.iter()
            .take_while(|&&c| initial(c) || c.is_ascii_digit() || b"_-/*@+#!~".contains(&c))
            .count(),
    )
}

fn dimacs_instruction(body: &[u8]) -> Option<&'static str> {
    let mut words = body
        .split(u8::is_ascii_whitespace)
        .filter(|word| !word.is_empty());
    match words.next()? {
        b"ind" => Some("independent support"),
        b"p" if matches!(words.next(), Some(b"show" | b"optshow" | b"weight")) => {
            Some("model counting")
        }
        b"t" if matches!(
            words.next(),
            Some(b"mc" | b"wmc" | b"pmc" | b"pwmc" | b"wpmc")
        ) =>
        {
            Some("model counting")
        }
        b"MUST"
            if words.next() == Some(b"MULTIPLY".as_slice())
                && words.next() == Some(b"BY".as_slice()) =>
        {
            Some("model counting")
        }
        _ => None,
    }
}

fn line_instruction(lang: Language, tail: &[u8]) -> Option<&'static str> {
    let body = tail.trim_ascii_start();
    if lang == Language::Dimacs {
        return dimacs_instruction(body);
    }
    if matches!(lang, Language::Systemverilog | Language::Vhdl) && vunit(body) {
        return Some("VUnit");
    }
    if lang == Language::Abella
        && tail
            .strip_prefix(b":")
            .and_then(abella_name)
            .is_some_and(|n| tail.get(n + 1) == Some(&b':'))
    {
        return Some("Abella clause");
    }
    if matches!(lang, Language::Systemverilog | Language::Vhdl) && synthesis(body) {
        return Some("synthesis");
    }
    if lang == Language::Smtlib
        && let Some(delimiter) = body.iter().position(|&b| b == b':')
        && matches!(
            &body[..delimiter],
            b"EXPECT"
                | b"EXPECT-ERROR"
                | b"SCRUBBER"
                | b"ERROR-SCRUBBER"
                | b"EXIT"
                | b"REQUIRES"
                | b"DISABLE-TESTER"
                | b"COMMAND-LINE"
        )
    {
        return Some("SMT-LIB test");
    }
    if lang == Language::Tptp && tail.starts_with(b"$") {
        return Some("TPTP command");
    }
    if lang == Language::Ada && tail.starts_with(b"%") {
        return Some("Libadalang test");
    }
    if lang == Language::Ada && tail.starts_with(b"#") {
        return Some("SPARK");
    }
    if lang == Language::Pvs && tail.starts_with(b"|-") {
        return Some("PVS proof");
    }
    if lang == Language::Tla && body.starts_with(b"@") {
        return Some("TLA+ annotation");
    }
    if lang == Language::Tla
        && (body.starts_with(b"BEGIN TRANSLATION") || body.starts_with(b"END TRANSLATION"))
    {
        return Some("TLA+ translation");
    }
    matches!(
        first_word(body),
        b"RUN:" | b"CHECK:" | b"CHECK-NEXT:" | b"CHECK-NOT:"
    )
    .then_some("proof test")
}

fn rocq_words(body: &[u8]) -> impl Iterator<Item = &[u8]> {
    body.split(|b| matches!(b, b' ' | b'\t'))
        .filter(|part| !part.is_empty())
}

fn rocq_printing(raw: &[u8]) -> bool {
    let Some(body) = raw.strip_prefix(b"(**").and_then(|s| s.strip_suffix(b"*)")) else {
        return false;
    };
    if !matches!(body.first(), Some(b' ' | b'\t')) {
        return false;
    }
    let mut words = rocq_words(body);
    match words.next() {
        Some(b"printing") => words.next().is_some() && words.next().is_some(),
        Some(b"remove") => {
            words.next() == Some(b"printing".as_slice())
                && words.next().is_some()
                && words.next().is_none()
        }
        _ => false,
    }
}

fn rocq_visibility(raw: &[u8]) -> bool {
    let Some(body) = raw.strip_prefix(b"(*").and_then(|s| s.strip_suffix(b"*)")) else {
        return false;
    };
    let mut parts = body.splitn(2, |b| *b == b':');
    let mut words = rocq_words(parts.next().unwrap_or_default());
    match (words.next(), words.next(), words.next()) {
        (Some(b"begin"), Some(b"details"), None) => true,
        (Some(b"begin" | b"end"), Some(b"hide" | b"show" | b"details"), None) => {
            parts.next().is_none()
        }
        _ => false,
    }
}

fn block_instruction(lang: Language, raw: &[u8]) -> Option<&'static str> {
    use Language::*;
    if lang == Lean && raw.starts_with(b"/--") {
        Some("#guard_msgs")
    } else if lang == Agda && raw.starts_with(b"{-#") {
        Some("{-#")
    } else if lang == Tla
        && [b"--algorithm".as_slice(), b"--fair"]
            .iter()
            .any(|word| super::find_subslice(raw, word).is_some())
    {
        Some("PlusCal")
    } else if lang == Tla && raw.get(2..)?.trim_ascii_start().starts_with(b"@") {
        Some("TLA+ annotation")
    } else if lang == Metamath && matches!(first_word(raw.get(2..)?), b"$t" | b"$j") {
        Some("Metamath command")
    } else if lang == Bmethod && raw.starts_with(b"/*@") {
        Some("ProB pragma")
    } else if lang == Tptp && raw.starts_with(b"/*$") {
        Some("TPTP command")
    } else if matches!(lang, Systemverilog | Vhdl)
        && synthesis(raw.get(2..raw.len().saturating_sub(2))?)
    {
        Some("synthesis")
    } else if matches!(lang, Systemverilog | Vhdl) && vunit(raw) {
        Some("VUnit")
    } else if lang == Sml && first_word(raw.get(2..)?) == b"#line" {
        Some("#line")
    } else if lang == Isabelle && matches!(raw, b"(*<*)" | b"(*>*)") {
        Some("Isabelle document")
    } else if lang == Rocq && rocq_printing(raw) {
        Some("Rocq printing")
    } else if lang == Rocq && rocq_visibility(raw) {
        Some("Rocq visibility")
    } else {
        None
    }
}

pub(super) fn protected_name(lang: Language, raw: &[u8]) -> Option<&'static str> {
    if let Some(tail) = line_body(lang, raw) {
        line_instruction(lang, tail)
    } else {
        block_instruction(lang, raw)
    }
}

fn block_kind(lang: Language, raw: &[u8], after: &[u8]) -> CommentKind {
    use Language::*;
    if block_instruction(lang, raw).is_some() && (lang != Lean || lean_guard_follows(after)) {
        CommentKind::LoadBearing
    } else if (lang == Lean && (raw.starts_with(b"/--") || raw.starts_with(b"/-!")))
        || (lang == Beluga && raw.starts_with(b"%{{"))
        || (lang == Easycrypt && (raw.starts_with(b"(*&") || raw.starts_with(b"(*^")))
        || (lang == Agda && raw.starts_with(b"{- |"))
        || (lang == Dafny && raw.starts_with(b"/**"))
        || (lang == Cryptol && raw.starts_with(b"/**") && !raw.starts_with(b"/***"))
        || (matches!(lang, Rocq | Fstar | Whyml)
            && raw.starts_with(b"(**")
            && !raw.starts_with(b"(***"))
    {
        CommentKind::DocBlock
    } else {
        CommentKind::Block
    }
}

fn dedukti_pragma(bytes: &[u8], at: usize) -> Option<End> {
    let body = &bytes[at + 1..];
    if [
        b"NAME".as_slice(),
        b"REQUIRE",
        b"EVAL",
        b"INFER",
        b"CHECK",
        b"ASSERT",
        b"PRINT",
        b"GDT",
    ]
    .iter()
    .any(|keyword| body.starts_with(keyword))
    {
        return None;
    }
    let end = body.iter().enumerate().find_map(|(i, &byte)| {
        (byte == b'.' && matches!(body.get(i + 1), None | Some(b' ' | b'\t' | b'\n' | b'\r')))
            .then_some(at + 2 + i)
    });
    Some(end.ok_or(Unclosed::Region(at)))
}

fn opaque(bytes: &[u8], i: usize, lang: Language) -> Option<End> {
    use Language::*;
    let s = &bytes[i..];
    match (lang, s[0]) {
        (Tptp | Tamarin, b'\'' | b'"') => Some(escaped_quote(bytes, i)),
        (Systemverilog, b'\\') => Some(Ok(super::regions::token_end(bytes, i))),
        (Dedukti, b'#') => dedukti_pragma(bytes, i),
        (Dedukti | Lambdapi, _) if s.starts_with(b"{|") => {
            Some(super::regions::raw(bytes, i, i + 2, b"|}"))
        }
        (Twelf, _) if s.starts_with(b"%.") => Some(Ok(bytes.len())),
        (Viper | Quint | Lambdapi | Abella | Prism, b'"') => {
            Some(super::regions::raw(bytes, i, i + 1, b"\""))
        }
        (Abella, _) => abella_name(s).map(|len| Ok(i + len)),
        (Bmethod, _) if s.starts_with(b"'''") || s.starts_with(b"```") => {
            Some(super::regions::escaped_region(bytes, i, &s[..3]))
        }
        (Bmethod, b'`') => Some(escaped_quote(bytes, i)),
        (Dafny, _) if s.starts_with(b"@\"") => Some(repeated_quote(bytes, i + 1)),
        (Whyml, _) if s.starts_with(b"(*)") => Some(Ok(i + 3)),
        (Fstar, _) if s.starts_with(b"#lang-") => Some(Ok(bytes.len())),
        (Fstar, _) if s.starts_with(b"```") => Some(super::regions::raw(bytes, i, i + 3, b"```")),
        (Lean, b'"') => Some(lean_string(bytes, i, 0)),
        (Idris, b'%') if s.starts_with(b"%cg") => Some(idris_backend_end(bytes, i)),
        (Idris, b'"' | b'#') => Some(idris_string(bytes, i, 0)),
        (Tamarin, _) if s.starts_with(b"{*") => {
            Some(super::regions::escaped_region(bytes, i, b"*}"))
        }
        (Isabelle, _) if s.starts_with(b"{*") => Some(super::regions::raw(bytes, i, i + 2, b"*}")),
        (Isabelle, _) if s.starts_with("‹".as_bytes()) || s.starts_with(b"\\<open>") => {
            Some(cartouche(bytes, i))
        }
        (Isabelle, b'"' | b'`')
        | (
            Agda | Sml | Fstar | Whyml | Dafny | Boogie | Tla | Alloy | Pvs | Nusmv | Promela
            | Systemverilog | Cryptol | Saw | Dedukti | Beluga | Easycrypt | Proverif | Bmethod,
            b'"',
        ) => Some(escaped_quote(bytes, i)),
        (Agda, b'\'') => Some(super::haskell::character_end(bytes, i).ok_or(Unclosed::Literal(i))),
        (Vhdl, b'\'') if s.starts_with(b"'\"'") || s.starts_with(b"'\\'") => Some(Ok(i + 3)),
        (Lean | Idris | Fstar | Dafny | Promela | Ada | Cryptol | Saw, b'\'') => {
            super::haskell::character_end(bytes, i).map(Ok)
        }
        (Lean, _) => lean_name_or_raw(bytes, i),
        (Sml, _) => [("``", "``"), ("`", "`"), ("‘", "’"), ("“", "”")]
            .into_iter()
            .find(|(left, _)| s.starts_with(left.as_bytes()))
            .map(|(left, right)| super::regions::raw(bytes, i, i + left.len(), right.as_bytes())),
        (Acl2, b'#') if s.starts_with(b"#\\") => Some(Ok((i + 3).min(bytes.len()))),
        (Acl2, b'\\') => Some(Ok((i + 2).min(bytes.len()))),
        (Acl2, b'|' | b'"') => Some(escaped_quote(bytes, i)),
        (Smtlib, b'|') => Some(super::regions::raw(bytes, i, i + 1, b"|")),
        (Rocq | Smtlib | Ada | Vhdl, b'"') | (Vhdl, b'\\') => Some(repeated_quote(bytes, i)),
        _ => None,
    }
}

fn package_word_end(bytes: &[u8], start: usize) -> usize {
    let extended = |i| {
        crate::transform::utf8_character(bytes, i, bytes.len())
            .filter(|(c, _)| *c > '\u{a0}')
            .map(|(_, width)| width)
    };
    let initial = |i| match bytes.get(i)? {
        b'A'..=b'Z' => Some((true, 1)),
        b'a'..=b'z' | b'_' => Some((false, 1)),
        _ => extended(i).map(|width| (true, width)),
    };
    let Some((mut namespace, width)) = initial(start) else {
        return start + 1;
    };
    let dashes = !namespace;
    let mut i = start + width;
    while let Some(&b) = bytes.get(i) {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'\'') || (b == b'-' && dashes) {
            i += 1;
        } else if let Some(width) = extended(i) {
            i += width;
        } else if namespace
            && b == b'.'
            && let Some((capital, width)) = initial(i + 1)
        {
            namespace = capital;
            i += 1 + width;
        } else {
            break;
        }
    }
    i
}

fn idris_backend_end(bytes: &[u8], start: usize) -> End {
    let space = |mut pos| loop {
        if matches!(bytes.get(pos), Some(b' ' | b'\t'..=b'\r')) {
            pos += 1;
        } else if starts(bytes, pos, b"\xc2\xa0") {
            pos += 2;
        } else {
            break pos;
        }
    };
    let name = space(start + 3);
    let mut end = name;
    while bytes.get(end).is_some_and(u8::is_ascii_alphanumeric) {
        end += 1;
    }
    let open = space(end);
    if name == start + 3 || end == name || bytes.get(open) != Some(&b'{') {
        return Ok(super::lf_line_end(bytes, start));
    }
    super::regions::raw(bytes, start, open + 1, b"}").map_err(|_| Unclosed::Region(start))
}

fn idris_symbol_end(bytes: &[u8], start: usize) -> usize {
    if matches!(
        bytes.get(start..start + 2),
        Some(b"[<" | b"[>" | b"[|" | b"@{" | b"`{")
    ) {
        return start + 2;
    }
    let mut end = start;
    while bytes
        .get(end)
        .is_some_and(|b| b":!#$%&*+./<=>?@\\^|-~".contains(b))
    {
        end += 1;
    }
    end.max(start + 1)
}

fn idris_string(bytes: &[u8], start: usize, depth: usize) -> End {
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    let n = bytes[start..].iter().take_while(|&&b| b == b'#').count();
    let at = start + n;
    if bytes.get(at) != Some(&b'"') {
        return Ok(idris_symbol_end(bytes, start));
    }
    let width = if starts(bytes, at, b"\"\"\"")
        && bytes[at + 3..line_end(bytes, at + 3)]
            .trim_ascii()
            .is_empty()
    {
        3
    } else {
        1
    };
    let hashes = &bytes[start..at];
    let close = &bytes[at..at + width];
    let mut i = at + width;
    while let Some(&b) = bytes.get(i) {
        if b == b'\\' && starts(bytes, i + 1, hashes) {
            let escaped = i + n + 1;
            i = if bytes.get(escaped) == Some(&b'{') {
                idris_expression(bytes, escaped, depth)?
            } else {
                escaped + 1
            };
        } else if starts(bytes, i, close) && starts(bytes, i + width, hashes) {
            return Ok(i + width + n);
        } else if width == 1 && matches!(b, b'\r' | b'\n') {
            break;
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Literal(start))
}

fn idris_expression(bytes: &[u8], start: usize, depth: usize) -> End {
    let mut level = 1;
    let mut i = start + 1;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'{' if starts(bytes, i, b"{-") => i = nested_comment(bytes, i, Language::Idris)?,
            b'@' | b'`' if bytes.get(i + 1) == Some(&b'{') => {
                level += 1;
                i += 2;
            }
            b'{' => {
                level += 1;
                i += 1;
            }
            b'}' => {
                level -= 1;
                i += 1;
                if level == 0 {
                    return Ok(i);
                }
            }
            b'"' | b'#' => i = idris_string(bytes, i, depth + 1)?,
            b'\'' => i = super::haskell::character_end(bytes, i).unwrap_or(i + 1),
            b'-' if starts(bytes, i, b"--") => i = super::lf_line_end(bytes, i),
            _ => i = idris_symbol_end(bytes, i),
        }
    }
    Err(Unclosed::Region(start))
}

fn nested_comment(bytes: &[u8], start: usize, lang: Language) -> End {
    let idris = lang == Language::Idris;
    let (open, close) = if idris {
        (b"{-", b"-}")
    } else {
        (b"(*", b"*)")
    };
    let mut depth = 1;
    let mut i = start + 2;
    while i < bytes.len() {
        if lang == Language::Whyml && starts(bytes, i, b"(*)") {
            i += 3;
        } else if starts(bytes, i, open) {
            depth += 1;
            i += 2;
        } else if starts(bytes, i, close) {
            i += 2;
            depth -= 1;
            if depth == 0 {
                return Ok(i);
            }
        } else if lang != Language::Whyml && bytes[i] == b'"' {
            i = if idris {
                escaped_quote(bytes, i)
            } else {
                repeated_quote(bytes, i)
            }
            .map_err(|_| Unclosed::Block(start))?;
        } else if idris && bytes[i] == b'\'' {
            i = super::haskell::character_end(bytes, i).unwrap_or(i + 1);
        } else if idris && starts(bytes, i, b"--") {
            i += bytes[i..].iter().take_while(|&&b| b == b'-').count();
            if bytes.get(i) == Some(&b'}') {
                i -= 1;
            } else {
                i = super::lf_line_end(bytes, i);
            }
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Block(start))
}

fn cartouche(bytes: &[u8], start: usize) -> End {
    let mut depth = 0;
    let mut i = start;
    while i < bytes.len() {
        let width = |a: &str, b: &str| {
            [a, b]
                .into_iter()
                .find(|m| starts(bytes, i, m.as_bytes()))
                .map(str::len)
        };
        if let Some(n) = width("‹", "\\<open>") {
            depth += 1;
            i += n;
        } else if let Some(n) = width("›", "\\<close>") {
            depth -= 1;
            i += n;
            if depth == 0 {
                return Ok(i);
            }
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Literal(start))
}

fn metamath_comment(bytes: &[u8], start: usize, mut i: usize) -> End {
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            i += 1;
        } else {
            let end = super::regions::token_end(bytes, i);
            if &bytes[i..end] == b"$)" {
                return Ok(end);
            }
            i = end;
        }
    }
    Err(Unclosed::Block(start))
}

pub(crate) fn hardware_source(bytes: &[u8]) -> bool {
    let mut i = byte_order_mark_width(bytes);
    let mut hardware_comment = false;
    loop {
        let rest = bytes[i..].trim_ascii_start();
        i = bytes.len() - rest.len();
        if rest.starts_with(b"(*") {
            let Ok(end) = nested_comment(bytes, i, Language::Rocq) else {
                return false;
            };
            i = end;
        } else if rest.starts_with(b"//") {
            hardware_comment = true;
            i = line_end(bytes, i);
        } else if rest.starts_with(b"/*") {
            hardware_comment = true;
            let Ok(end) = block(bytes, i, b"/*", b"*/", false) else {
                return true;
            };
            i = end;
        } else {
            let word = first_word(rest);
            return match word {
                b"module" | b"macromodule" | b"interface" | b"primitive" | b"program" => rest
                    [word.len()..]
                    .iter()
                    .any(|c| matches!(c, b';' | b'(' | b'#')),
                b"endmodule" | b"endinterface" | b"wire" | b"always" | b"assign"
                | b"`timescale" | b"`include" | b"`define" | b"`ifndef" | b"`ifdef"
                | b"`default_nettype" | b"`celldefine" | b"`resetall" => true,
                _ => hardware_comment,
            };
        }
    }
}
