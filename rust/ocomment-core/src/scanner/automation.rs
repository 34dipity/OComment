use super::regions::block;
use super::regions::escaped_region;
use super::regions::hash_string;
use super::{
    CommentKind, Language, Scanner, byte_order_mark_width, line_end,
    regions::{End, Unclosed, escaped_quote, first_word, raw},
    starts,
};

impl Scanner<'_> {
    pub(super) fn scan_automation(&mut self) {
        if self.language == Language::Dune && self.source.starts_with(super::DUNE_SCRIPT) {
            self.track_checkpoints = false;
            return self.scan_ocaml();
        }
        if matches!(
            self.language,
            Language::Batch
                | Language::Cabal
                | Language::Ini
                | Language::Ninja
                | Language::Properties
                | Language::Dockerfile
                | Language::Makefile
                | Language::Dotenv
        ) {
            return self.scan_manifest();
        }
        let result = if self.language == Language::Xcconfig {
            self.scan_xcconfig()
        } else if self.language == Language::Powershell {
            self.scan_powershell()
        } else if self.language == Language::Bazelrc {
            self.scan_bazelrc()
        } else if self.language == Language::Gotemplate {
            self.scan_gotemplate()
        } else if self.language == Language::Jinja {
            self.scan_jinja()
        } else if self.language == Language::Xml {
            self.scan_xml()
        } else {
            self.script_tokens()
        };
        if let Err(error) = result {
            self.report_unclosed(error);
        }
    }

    fn fish_continuation(&mut self, mut i: usize) -> usize {
        let bytes = self.source;
        let boundary = argument_start(bytes, i, b";|(&", Some(b'\\'));
        while starts(bytes, i, b"\\\n") {
            i += 2;
        }
        if !boundary {
            return if bytes.get(i) == Some(&b'#') {
                line_end(bytes, i)
            } else {
                i
            };
        }
        loop {
            while matches!(bytes.get(i), Some(b' ' | b'\t')) {
                i += 1;
            }
            if bytes.get(i) != Some(&b'#') {
                return i;
            }
            let end = line_end(bytes, i);
            self.add_comment(i, end, CommentKind::LoadBearing);
            i = super::consume_newline(bytes, end);
        }
    }

    fn script_tokens(&mut self) -> Result<(), Unclosed> {
        let bytes = self.source;
        let lang = self.language;
        let mut i = byte_order_mark_width(bytes);
        if starts(bytes, i, b"#!") {
            let end = line_end(bytes, i);
            self.add_comment(i, end, CommentKind::Shebang);
            i = end;
        }
        let mut doc_group = (0, false);
        let mut rego_annotation = None;
        let mut heredocs = Vec::new();
        let mut groovy_prefix = Some(i);
        while i < bytes.len() {
            let start = i;
            let b = bytes[i];
            if lang == Language::Just && matches!(b, b' ' | b'\t') && line_start(bytes, i) {
                i = line_end(bytes, i);
                continue;
            }
            if lang == Language::Fish && starts(bytes, i, b"\\\n") {
                i = self.fish_continuation(i);
                continue;
            }
            if lang == Language::Opam && starts(bytes, i, b"(*") {
                i = block(bytes, i, b"(*", b"*)", true)?;
                self.add_comment(start, i, CommentKind::Block);
                continue;
            }
            if matches!(
                lang,
                Language::Protobuf
                    | Language::Puppet
                    | Language::Groovy
                    | Language::Bicep
                    | Language::Jsonnet
                    | Language::Nix
                    | Language::Hcl
            ) && starts(bytes, i, b"/*")
            {
                i = block(bytes, i, b"/*", b"*/", false)?;
                let kind = if matches!(lang, Language::Nix | Language::Groovy)
                    && starts(bytes, start, b"/**")
                    && !matches!(bytes.get(start + 3), Some(b'/' | b'*'))
                {
                    CommentKind::DocBlock
                } else {
                    CommentKind::Block
                };
                self.add_comment(start, i, kind);
                continue;
            }
            if lang == Language::Dhall && starts(bytes, i, b"{-") {
                i = block(bytes, i, b"{-", b"-}", true)?;
                self.add_comment(start, i, CommentKind::Block);
                continue;
            }
            if lang == Language::Bicep
                && b == b'#'
                && let Some(name) = bicep_pragma(&bytes[i..])
            {
                i = bicep_codes(bytes, i + name.len());
                self.add_comment(start, i, CommentKind::LoadBearing);
                continue;
            }
            if lang == Language::Puppet && starts(bytes, i, b"@(") {
                let (end, label) = puppet_tag(bytes, i)?;
                heredocs.push((i, label));
                i = end;
                continue;
            }
            if !heredocs.is_empty() && matches!(b, b'\r' | b'\n') {
                i = super::consume_newline(bytes, i);
                for (at, label) in heredocs.drain(..) {
                    i = puppet_body(bytes, i, at, label)?;
                }
                continue;
            }
            if lang == Language::Cmake
                && b == b'#'
                && let Some(end) = bracket(bytes, i + 1)
            {
                i = end.map_err(|_| Unclosed::Block(start))?;
                self.add_comment(start, i, CommentKind::Block);
            } else if starts_line(bytes, i, lang) {
                i = line_end(bytes, i);
                if matches!(lang, Language::Earthly | Language::Puppet) && start >= doc_group.0 {
                    doc_group = doc_block(lang, bytes, start, i);
                }
                let kind = if lang == Language::Rego
                    && line_start(bytes, start)
                    && (rego_annotation == Some(start)
                        || bytes[start + 1..i].trim_ascii() == b"METADATA")
                {
                    rego_annotation = Some(super::consume_newline(bytes, i));
                    CommentKind::LoadBearing
                } else if doc_group.1
                    || (lang == Language::Just && line_start(bytes, start) && just_doc(bytes, i))
                {
                    CommentKind::DocLine
                } else {
                    CommentKind::Line
                };
                self.add_comment(start, i, kind);
            } else if lang == Language::Groovy
                && b == b'/'
                && groovy_prefix.is_some_and(|end| slashy(bytes, end))
            {
                i = groovy_slash(bytes, i, 0)?;
                groovy_prefix = None;
                continue;
            } else if let Some(end) = string_end(lang, bytes, i) {
                i = end?;
            } else {
                i += 1;
            }
            if lang == Language::Groovy && !matches!(b, b' ' | b'\t' | 0x0c) {
                groovy_prefix = Some(i);
            }
        }
        if let Some(&(first, _)) = heredocs.first() {
            return Err(Unclosed::Heredoc(first));
        }
        Ok(())
    }
}

fn starts_line(bytes: &[u8], i: usize, lang: Language) -> bool {
    use Language::*;
    (matches!(lang, Protobuf | Groovy | Bicep | Cue | Jsonnet | Hcl) && starts(bytes, i, b"//"))
        || (lang == Dhall && starts(bytes, i, b"--"))
        || (lang == Nushell && bytes[i] == b'#' && argument_start(bytes, i, b";|({[", None))
        || (lang == Fish && bytes[i] == b'#' && argument_start(bytes, i, b";|(&", Some(b'\\')))
        || (lang == Earthly
            && bytes[i] == b'#'
            && (line_start(bytes, i)
                || i.checked_sub(1)
                    .is_some_and(|j| bytes[j].is_ascii_whitespace())))
        || (matches!(lang, Dune | Gitconfig) && bytes[i] == b';')
        || (bytes[i] == b'#'
            && matches!(
                lang,
                Cmake
                    | Jsonnet
                    | Puppet
                    | Hcl
                    | Nix
                    | Meson
                    | Gn
                    | Starlark
                    | Just
                    | Gitconfig
                    | Opam
                    | Rego
            ))
}

fn string_end(lang: Language, bytes: &[u8], i: usize) -> Option<End> {
    use Language::*;
    match (lang, bytes[i]) {
        (Meson, b'\'') if starts(bytes, i, b"'''") => Some(raw(bytes, i, i + 3, b"'''")),
        (Meson, b'\'') => Some(escaped_quote(bytes, i)),
        (Starlark, b'\'' | b'"') | (Just | Opam, b'"') => {
            let triple = [bytes[i]; 3];
            Some(if starts(bytes, i, &triple) {
                escaped_region(bytes, i, &triple)
            } else {
                escaped_quote(bytes, i)
            })
        }
        (Just, q @ (b'\'' | b'`')) => {
            let n = if starts(bytes, i, &[q; 3]) { 3 } else { 1 };
            Some(raw(bytes, i, i + n, &bytes[i..i + n]))
        }
        (Gitconfig | Earthly | Fish, b'\\') => Some(Ok(i + 2)),
        (Fish, b'"') => Some(shell_string(lang, bytes, i, 0)),
        (Nushell, b'$') if matches!(bytes.get(i + 1), Some(b'\'' | b'"')) => {
            Some(shell_string(lang, bytes, i + 1, 0))
        }
        (Earthly | Jsonnet | Protobuf, b'\'' | b'"') | (Fish, b'\'') => {
            Some(escaped_quote(bytes, i))
        }
        (Nushell, b'r') if starts(bytes, i, b"r#") => hash_string(bytes, i, 1, b'\''),
        (Nushell, q @ (b'\'' | b'`')) => Some(raw(bytes, i, i + 1, &[q])),
        (Rego, b'`') => Some(raw(bytes, i, i + 1, b"`")),
        (Rego, b'$') if matches!(bytes.get(i + 1), Some(b'"' | b'`')) => {
            Some(template(lang, bytes, i + 1, 1, 0))
        }
        (Hcl, b'"') => Some(template(lang, bytes, i, 1, 0)),
        (Hcl, b'<') if starts(bytes, i, b"<<") => Some(hcl_body(bytes, i, 0)),
        (Nix | Dhall, b'"') => Some(template(lang, bytes, i, 1, 0)),
        (Nix | Dhall, b'\'') if starts(bytes, i, b"''") => Some(template(lang, bytes, i, 2, 0)),
        (Nix, b'a'..=b'z' | b'A'..=b'Z' | b'_') => Some(Ok(nix_name(bytes, i))),
        (Dhall, b'`') => Some(raw(bytes, i, i + 1, b"`")),
        (Dhall, b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'/') => Some(Ok(dhall_name(bytes, i))),
        (Jsonnet, b'@') if matches!(bytes.get(i + 1), Some(b'\'' | b'"')) => {
            Some(super::regions::repeated_quote(bytes, i + 1))
        }
        (Jsonnet, b'|') if starts(bytes, i, b"|||") => Some(jsonnet_block(bytes, i)),
        (Cue, b'#' | b'\'' | b'"') => Some(cue_string(bytes, i, 0)),
        (Bicep, b'\'' | b'$') => Some(bicep_string(bytes, i, 0)),
        (Groovy, b'"' | b'\'') => Some(groovy_quote(bytes, i, 0)),
        (Groovy, b'$') if starts(bytes, i, b"$/") => Some(groovy_slash(bytes, i, 0)),
        (Puppet, b'"') => Some(template(lang, bytes, i, 1, 0)),
        (Puppet, b'\'') => Some(escaped_quote(bytes, i)),
        (Puppet, b'/') if slashy(bytes, i) => Some(escaped_quote(bytes, i)),
        (Cmake, b'\\') => Some(Ok(i + 2)),
        (Cmake, b'[') => bracket(bytes, i),
        (Dune, b'"') if starts(bytes, i, br#""\|"#) || starts(bytes, i, br#""\>"#) => {
            let end = bytes[i + 3..].iter().position(|&b| b == b'\n');
            Some(Ok(end.map_or(bytes.len(), |len| i + 3 + len)))
        }
        (Cmake | Dune | Gn | Gitconfig | Nushell | Rego, b'"') => Some(escaped_quote(bytes, i)),
        _ => None,
    }
}

fn bracket(bytes: &[u8], start: usize) -> Option<End> {
    let rest = bytes.get(start..)?.strip_prefix(b"[")?;
    let equals = rest.iter().take_while(|&&b| b == b'=').count();
    if rest.get(equals) != Some(&b'[') {
        return None;
    }
    let mut closing = vec![b'='; equals + 2];
    closing[0] = b']';
    closing[equals + 1] = b']';
    Some(raw(bytes, start, start + equals + 2, &closing))
}

pub(super) fn instruction(lang: Language, raw: &[u8]) -> Option<(&'static str, CommentKind)> {
    use CommentKind::{Directive, LoadBearing};
    use Language::*;
    let body = raw
        .strip_prefix(b"//")
        .or_else(|| raw.strip_prefix(b"#"))
        .unwrap_or(raw)
        .trim_ascii();
    let body = if lang == Groovy && raw.starts_with(b"/*") && raw.ends_with(b"*/") && raw.len() >= 4
    {
        raw[2..raw.len() - 2].trim_ascii()
    } else {
        body
    };
    let body = if lang == Cmake && raw.starts_with(b"#[[") {
        body.strip_prefix(b"[[").unwrap_or(body).trim_ascii_start()
    } else {
        body
    };
    let word = first_word(body);
    match (lang, word) {
        (Gn, b"NOSORT") => Some(("NOSORT", Directive)),
        (Gn, b"KEEPDUPS") => Some(("KEEPDUPS", Directive)),
        (Starlark, _) if body == b"keep" || word == b"keep:" => Some(("keep", LoadBearing)),
        (Starlark, b"buildifier:") => Some(("buildifier:", Directive)),
        (Starlark, w) if w.starts_with(b"gazelle:") => Some(("gazelle:", LoadBearing)),
        (Protobuf, b"buf:lint:ignore") => Some(("buf:lint:ignore", Directive)),
        (Rego, _) if body.starts_with(b"regal ignore:") => Some(("regal", Directive)),
        (Hcl, b"tflint-ignore:" | b"tflint-ignore-file:") => Some(("tflint-ignore", Directive)),
        (Hcl, w) if w.starts_with(b"tfsec:ignore:") => Some(("tfsec:ignore", Directive)),
        (Hcl, w) if w.starts_with(b"terrascan:skip=") => Some(("terrascan:skip", Directive)),
        (Hcl, w) if w.starts_with(b"checkov:skip=") => Some(("checkov:skip", Directive)),
        (Hcl, w) if w.starts_with(b"trivy:ignore:") => Some(("trivy:ignore", Directive)),
        (Nix, _)
            if raw
                .strip_prefix(b"#!")
                .is_some_and(|r| first_word(r.trim_ascii_start()) == b"nix-shell") =>
        {
            Some(("nix-shell", LoadBearing))
        }
        (Bicep, _) => bicep_pragma(raw).map(|name| (name, LoadBearing)),
        (
            Groovy,
            b"groovylint-enable"
            | b"groovylint-disable"
            | b"groovylint-disable-next-line"
            | b"groovylint-disable-line",
        ) => Some(("groovylint", Directive)),
        (Powershell, _) if first_word(raw).eq_ignore_ascii_case(b"#requires") => {
            Some(("#Requires", LoadBearing))
        }
        (Powershell, _)
            if raw.starts_with(b"# SIG # Begin signature block")
                && raw.ends_with(b"# SIG # End signature block") =>
        {
            Some(("PowerShell signature", LoadBearing))
        }
        (Powershell, _)
            if [b"#region".as_slice(), b"#endregion"]
                .iter()
                .any(|word| first_word(raw).eq_ignore_ascii_case(word)) =>
        {
            Some(("#region", Directive))
        }
        (Puppet, w)
            if raw.starts_with(b"#")
                && (w.starts_with(b"lint:ignore:") || w == b"lint:endignore") =>
        {
            Some(("lint:ignore", Directive))
        }
        (Cmake, b"cmake-format:" | b"cmf:") => Some(("cmake-format:", Directive)),
        _ => None,
    }
}

fn line_start(bytes: &[u8], i: usize) -> bool {
    i == byte_order_mark_width(bytes) || (i > 0 && matches!(bytes[i - 1], b'\r' | b'\n'))
}

fn just_doc(bytes: &[u8], end: usize) -> bool {
    let mut pos = end;
    while pos < bytes.len() {
        let first = super::consume_newline(bytes, pos);
        pos = line_end(bytes, first);
        let line = &bytes[first..pos];
        if let Some(attr) = line.strip_prefix(b"[") {
            let attr = attr.trim_ascii_start();
            if attr.starts_with(b"doc(") || attr.starts_with(b"doc]") {
                return false;
            }
            continue;
        }
        if matches!(line.first(), None | Some(b' ' | b'\t' | b'#')) {
            return false;
        }
        return line
            .iter()
            .position(|&b| b == b':')
            .is_some_and(|at| line.get(at + 1) != Some(&b'='));
    }
    false
}

fn puppet_doc_tag(text: &[u8]) -> bool {
    matches!(
        first_word(text),
        b"@summary"
            | b"@api"
            | b"@author"
            | b"@example"
            | b"@param"
            | b"@option"
            | b"@raise"
            | b"@return"
            | b"@see"
            | b"@since"
            | b"@deprecated"
            | b"@note"
            | b"@private"
            | b"@type"
            | b"@yield"
    )
}

fn doc_block(lang: Language, bytes: &[u8], start: usize, mut end: usize) -> (usize, bool) {
    let mut before = start;
    while before > 0 && matches!(bytes[before - 1], b' ' | b'\t') {
        before -= 1;
    }
    if !line_start(bytes, before) {
        return (end, false);
    }
    let mut tagged = lang == Language::Puppet && puppet_doc_tag(&bytes[start + 1..end]);
    while end < bytes.len() {
        let next = super::consume_newline(bytes, end);
        let finish = line_end(bytes, next);
        let text = bytes[next..finish].trim_ascii_start();
        if lang == Language::Puppet {
            if let Some(body) = text.strip_prefix(b"#") {
                tagged |= puppet_doc_tag(body);
            } else {
                return (end, tagged);
            }
        } else if !text.starts_with(b"#") {
            let word = first_word(text);
            return (
                end,
                word.ends_with(b":")
                    || (word != b"VERSION" && word.first().is_some_and(u8::is_ascii_uppercase)),
            );
        }
        end = finish;
    }
    (end, tagged)
}

fn argument_start(bytes: &[u8], i: usize, separators: &[u8], escape: Option<u8>) -> bool {
    if line_start(bytes, i) {
        return true;
    }
    let Some((last, head)) = bytes[..i].split_last() else {
        return false;
    };
    (last.is_ascii_whitespace() || separators.contains(last))
        && !escape.is_some_and(|b| head.iter().rev().take_while(|&&c| c == b).count() % 2 == 1)
}

fn shell_string(lang: Language, bytes: &[u8], start: usize, depth: usize) -> End {
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    let quote = bytes[start];
    let mut i = start + 1;
    while let Some(&b) = bytes.get(i) {
        match b {
            c if c == quote => return Ok(i + 1),
            b'\\' if quote == b'"' => i += 2,
            b'$' if lang == Language::Fish && starts(bytes, i, b"$(") => {
                i = shell_substitution(lang, bytes, i + 1, depth)?;
            }
            b'(' if lang == Language::Nushell => i = shell_substitution(lang, bytes, i, depth)?,
            _ => i += 1,
        }
    }
    Err(Unclosed::Literal(start))
}

fn shell_substitution(lang: Language, bytes: &[u8], start: usize, depth: usize) -> End {
    let mut i = start + 1;
    let mut balance = 1usize;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'(' => balance += 1,
            b')' => {
                balance -= 1;
                if balance == 0 {
                    return Ok(i + 1);
                }
            }
            b'"' if lang == Language::Fish => {
                i = shell_string(lang, bytes, i, depth + 1)?;
                continue;
            }
            b'$' if lang == Language::Nushell && matches!(bytes.get(i + 1), Some(b'\'' | b'"')) => {
                i = shell_string(lang, bytes, i + 1, depth + 1)?;
                continue;
            }
            b'#' if starts_line(bytes, i, lang) => {
                i = line_end(bytes, i);
                continue;
            }
            _ => {
                if let Some(end) = string_end(lang, bytes, i) {
                    i = end?;
                    continue;
                }
            }
        }
        i += 1;
    }
    Err(Unclosed::Region(start))
}

fn template(lang: Language, bytes: &[u8], start: usize, width: usize, depth: usize) -> End {
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    let close = &bytes[start..start + width];
    let mut i = start + width;
    while let Some(&b) = bytes.get(i) {
        if lang == Language::Dhall && close == b"''" {
            if starts(bytes, i, b"'''") {
                i += 3;
                continue;
            }
            if starts(bytes, i, b"''${") {
                i += 4;
                continue;
            }
        }
        if lang == Language::Nix && close == b"''" {
            if starts(bytes, i, b"'''") || starts(bytes, i, b"''$") {
                i += 3;
                continue;
            }
            if starts(bytes, i, b"''\\") {
                i += 4;
                continue;
            }
        }
        if lang == Language::Nix && starts(bytes, i, b"$$") {
            i += 2;
            continue;
        }
        if starts(bytes, i, close) {
            return Ok(i + width);
        }
        if b == b'\\' && close != b"''" && (close != b"`" || bytes.get(i + 1) == Some(&b'{')) {
            i += 2;
        } else if lang == Language::Hcl && (starts(bytes, i, b"$${") || starts(bytes, i, b"%%{")) {
            i += 3;
        } else if ((lang == Language::Hcl && matches!(b, b'$' | b'%'))
            || (matches!(
                lang,
                Language::Nix
                    | Language::Dhall
                    | Language::Bicep
                    | Language::Groovy
                    | Language::Puppet
            ) && b == b'$'))
            && bytes.get(i + 1) == Some(&b'{')
        {
            i = expression(lang, bytes, i + 1, depth)?;
        } else if lang == Language::Rego && b == b'{' {
            i = expression(lang, bytes, i, depth)?;
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Literal(start))
}

fn expression(lang: Language, bytes: &[u8], at: usize, depth: usize) -> End {
    let mut count = 1usize;
    let mut i = at + 1;
    let mut groovy_prefix = Some(i);
    while let Some(&b) = bytes.get(i) {
        match (lang, b) {
            (Language::Dhall, b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'/') => {
                i = dhall_name(bytes, i);
                continue;
            }
            (Language::Dhall, b'{') if starts(bytes, i, b"{-") => {
                i = block(bytes, i, b"{-", b"-}", true)?;
                continue;
            }
            (Language::Dhall, b'-') if starts(bytes, i, b"--") => {
                i = line_end(bytes, i);
                continue;
            }
            (Language::Dhall, b'`') => {
                i = raw(bytes, i, i + 1, b"`")?;
                continue;
            }
            (_, b'{') => count += 1,
            (_, b'}') => {
                count -= 1;
                if count == 0 {
                    return Ok(i + 1);
                }
            }
            (Language::Rego, b'$') if matches!(bytes.get(i + 1), Some(b'"' | b'`')) => {
                i = template(lang, bytes, i + 1, 1, depth + 1)?;
                continue;
            }
            (Language::Rego, b'"') => {
                i = escaped_quote(bytes, i)?;
                continue;
            }
            (Language::Rego, b'`') => {
                i = raw(bytes, i, i + 1, b"`")?;
                continue;
            }
            (Language::Hcl, b'<') if starts(bytes, i, b"<<") => {
                i = hcl_body(bytes, i, depth + 1)?;
                continue;
            }
            (Language::Nix, b'a'..=b'z' | b'A'..=b'Z' | b'_') => {
                i = nix_name(bytes, i);
                continue;
            }
            (Language::Groovy, b'\'' | b'"') => {
                i = groovy_quote(bytes, i, depth + 1)?;
                groovy_prefix = None;
                continue;
            }
            (Language::Bicep, b'\'' | b'$') => {
                i = bicep_string(bytes, i, depth + 1)?;
                continue;
            }
            (Language::Nix | Language::Dhall, b'\'') if starts(bytes, i, b"''") => {
                i = template(lang, bytes, i, 2, depth + 1)?;
                continue;
            }
            (Language::Puppet, b'\'') => {
                i = escaped_quote(bytes, i)?;
                continue;
            }
            (Language::Hcl | Language::Nix | Language::Dhall | Language::Puppet, b'"') => {
                i = template(lang, bytes, i, 1, depth + 1)?;
                continue;
            }
            (
                Language::Hcl
                | Language::Nix
                | Language::Bicep
                | Language::Groovy
                | Language::Puppet,
                b'/',
            ) if starts(bytes, i, b"/*") => {
                i = block(bytes, i, b"/*", b"*/", false)?;
                continue;
            }
            (Language::Hcl | Language::Bicep | Language::Groovy, b'/')
                if starts(bytes, i, b"//") =>
            {
                i = line_end(bytes, i);
                continue;
            }
            (Language::Puppet, b'/') if slashy(bytes, i) => {
                i = escaped_quote(bytes, i)?;
                continue;
            }
            (Language::Groovy, b'/') if groovy_prefix.is_some_and(|end| slashy(bytes, end)) => {
                i = groovy_slash(bytes, i, depth + 1)?;
                groovy_prefix = None;
                continue;
            }
            (Language::Groovy, b'$') if starts(bytes, i, b"$/") => {
                i = groovy_slash(bytes, i, depth + 1)?;
                groovy_prefix = None;
                continue;
            }
            (Language::Hcl | Language::Nix | Language::Rego | Language::Puppet, b'#') => {
                i = line_end(bytes, i);
                continue;
            }
            _ => {}
        }
        i += 1;
        if lang == Language::Groovy && !matches!(b, b' ' | b'\t' | 0x0c) {
            groovy_prefix = Some(i);
        }
    }
    Err(Unclosed::Region(at))
}

fn hcl_body(bytes: &[u8], start: usize, depth: usize) -> End {
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    let end = line_end(bytes, start + 2);
    let value = &bytes[start + 2..end];
    let tag = value.strip_prefix(b"-").unwrap_or(value);
    if tag.is_empty() || tag.iter().any(u8::is_ascii_whitespace) {
        return Err(Unclosed::Heredoc(start));
    }
    let mut i = super::consume_newline(bytes, end);
    while i < bytes.len() {
        if line_start(bytes, i) {
            let end = line_end(bytes, i);
            if bytes[i..end].trim_ascii() == tag {
                return Ok(end);
            }
        }
        if starts(bytes, i, b"$${") || starts(bytes, i, b"%%{") {
            i += 3;
        } else if starts(bytes, i, b"${") || starts(bytes, i, b"%{") {
            i = expression(Language::Hcl, bytes, i + 1, depth)?;
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Heredoc(start))
}

fn nix_name(bytes: &[u8], mut i: usize) -> usize {
    while bytes
        .get(i)
        .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'\''))
    {
        i += 1;
    }
    i
}

fn dhall_name(bytes: &[u8], mut i: usize) -> usize {
    while bytes
        .get(i)
        .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'/'))
    {
        i += 1;
    }
    i
}

fn jsonnet_block(bytes: &[u8], start: usize) -> End {
    let end = line_end(bytes, start);
    let intro = bytes[start + 3..end]
        .strip_prefix(b"-")
        .unwrap_or(&bytes[start + 3..end]);
    if !intro.trim_ascii().is_empty() {
        return Err(Unclosed::Literal(start));
    }
    let mut prefix = None;
    let mut i = super::consume_newline(bytes, end);
    while i < bytes.len() {
        let end = line_end(bytes, i);
        let line = &bytes[i..end];
        if !line.is_empty() {
            let body = line.trim_ascii_start();
            let indent = &line[..line.len() - body.len()];
            match prefix {
                None if indent.is_empty() => return Err(Unclosed::Literal(start)),
                Some(p) if !line.starts_with(p) => {
                    return body
                        .starts_with(b"|||")
                        .then_some(i + indent.len() + 3)
                        .ok_or(Unclosed::Literal(start));
                }
                None => prefix = Some(indent),
                _ => {}
            }
        }
        i = super::consume_newline(bytes, end);
    }
    Err(Unclosed::Literal(start))
}

fn cue_string(bytes: &[u8], start: usize, depth: usize) -> End {
    let hashes = bytes[start..].iter().take_while(|&&b| b == b'#').count();
    let at = start + hashes;
    let Some(&q @ (b'\'' | b'"')) = bytes.get(at) else {
        return Ok(at);
    };
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    let size = if starts(bytes, at, &[q; 3]) { 3 } else { 1 };
    let marks = &bytes[start..at];
    let quote = &bytes[at..at + size];
    let mut i = at + size;
    let mut indent = false;
    while let Some(&b) = bytes.get(i) {
        if (size == 1 || indent) && starts(bytes, i, quote) && starts(bytes, i + size, marks) {
            return Ok(i + size + hashes);
        }
        if matches!(b, b'\r' | b'\n') {
            if size == 1 {
                break;
            }
            indent = true;
        } else if !matches!(b, b' ' | b'\t') {
            indent = false;
        }
        if b == b'\\' && starts(bytes, i + 1, marks) {
            let escape = i + 1 + hashes;
            i = if bytes.get(escape) == Some(&b'(') {
                cue_term(bytes, escape, depth)?
            } else if bytes.get(escape).is_some_and(u8::is_ascii_whitespace) {
                escape
            } else {
                escape + 1
            };
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Literal(start))
}

fn cue_term(bytes: &[u8], start: usize, depth: usize) -> End {
    let mut level = 1_usize;
    let mut i = start + 1;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'(' => level += 1,
            b')' => {
                level -= 1;
                if level == 0 {
                    return Ok(i + 1);
                }
            }
            b'"' | b'\'' | b'#' => {
                i = cue_string(bytes, i, depth + 1)?;
                continue;
            }
            b'/' if starts(bytes, i, b"//") => {
                i = line_end(bytes, i);
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    Err(Unclosed::Region(start))
}

fn bicep_pragma(bytes: &[u8]) -> Option<&'static str> {
    [
        "#disable-next-line",
        "#disable-diagnostics",
        "#restore-diagnostics",
    ]
    .into_iter()
    .find(|name| {
        bytes.starts_with(name.as_bytes())
            && bytes.get(name.len()).is_none_or(u8::is_ascii_whitespace)
    })
}

fn bicep_codes(bytes: &[u8], mut end: usize) -> usize {
    loop {
        let mut i = end;
        while matches!(bytes.get(i), Some(b' ' | b'\t')) {
            i += 1;
        }
        if !bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return end;
        }
        while bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            i += 1;
        }
        end = i;
    }
}

fn bicep_string(bytes: &[u8], start: usize, depth: usize) -> End {
    let mut i = start;
    while bytes.get(i) == Some(&b'$') {
        i += 1;
    }
    let count = i - start;
    if !starts(bytes, i, b"'''") {
        return if count > 0 {
            Ok(i)
        } else {
            template(Language::Bicep, bytes, i, 1, depth)
        };
    }
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    i += 3;
    while let Some(&b) = bytes.get(i) {
        let begin = i;
        if b == b'\'' {
            while bytes.get(i) == Some(&b'\'') {
                i += 1;
            }
            if i - begin >= 3 {
                return Ok(i);
            }
        } else if b == b'$' {
            while bytes.get(i) == Some(&b'$') {
                i += 1;
            }
            if count > 0 && i - begin >= count && bytes.get(i) == Some(&b'{') {
                i = expression(Language::Bicep, bytes, i, depth)?;
            }
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Literal(start))
}

fn groovy_quote(bytes: &[u8], i: usize, depth: usize) -> End {
    let q = bytes[i];
    let width = if starts(bytes, i, &[q; 3]) { 3 } else { 1 };
    if q == b'"' {
        template(Language::Groovy, bytes, i, width, depth)
    } else {
        escaped_region(bytes, i, &bytes[i..i + width])
    }
}

fn slashy(bytes: &[u8], i: usize) -> bool {
    let before = bytes[..i].trim_ascii_end();
    if bytes[before.len()..i]
        .iter()
        .any(|b| matches!(b, b'\r' | b'\n'))
    {
        return true;
    }
    if before.ends_with(b"++") || before.ends_with(b"--") {
        return false;
    }
    if before
        .last()
        .is_none_or(|b| b"=(:,~!&|[{?;+-*/%^<>".contains(b))
    {
        return true;
    }
    let n = before
        .iter()
        .rev()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$' | b'.'))
        .count();
    matches!(
        &before[before.len() - n..],
        b"return" | b"case" | b"in" | b"throw" | b"assert" | b"yield"
    )
}

fn groovy_slash(bytes: &[u8], start: usize, depth: usize) -> End {
    if depth > 48 {
        return Err(Unclosed::Region(start));
    }
    let dollar = bytes[start] == b'$';
    let mut i = start + if dollar { 2 } else { 1 };
    while i < bytes.len() {
        if starts(bytes, i, b"${") {
            i = expression(Language::Groovy, bytes, i + 1, depth)?;
        } else if dollar && starts(bytes, i, b"/$") {
            return Ok(i + 2);
        } else if !dollar && bytes[i] == b'/' {
            return Ok(i + 1);
        } else if dollar && starts(bytes, i, b"$/$") {
            i += 3;
        } else if (dollar && (starts(bytes, i, b"$$") || starts(bytes, i, b"$/")))
            || (!dollar && starts(bytes, i, b"\\/"))
        {
            i += 2;
        } else {
            i += 1;
        }
    }
    Err(Unclosed::Literal(start))
}

fn puppet_tag(bytes: &[u8], start: usize) -> Result<(usize, &[u8]), Unclosed> {
    let tail = &bytes[start + 2..];
    let end = tail
        .iter()
        .position(|b| matches!(b, b')' | b'\n' | b'\r'))
        .filter(|&i| tail[i] == b')')
        .ok_or(Unclosed::Heredoc(start))?;
    let label = tail[..end]
        .split(|b| matches!(b, b'/' | b':'))
        .next()
        .unwrap_or_default()
        .trim_ascii();
    let label = match label {
        [b'"', text @ .., b'"'] => text,
        [b'"', ..] | [] => return Err(Unclosed::Heredoc(start)),
        _ => label,
    };
    if label.is_empty() {
        return Err(Unclosed::Heredoc(start));
    }
    Ok((start + end + 3, label))
}

fn puppet_body(bytes: &[u8], mut i: usize, start: usize, label: &[u8]) -> End {
    while i < bytes.len() {
        let end = line_end(bytes, i);
        let line = bytes[i..end].trim_ascii();
        let margin = line.strip_prefix(b"|").unwrap_or(line).trim_ascii_start();
        i = super::consume_newline(bytes, end);
        if line == label
            || margin == label
            || margin
                .strip_prefix(b"-")
                .is_some_and(|s| s.trim_ascii_start() == label)
        {
            return Ok(i);
        }
    }
    Err(Unclosed::Heredoc(start))
}
