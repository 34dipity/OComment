use crate::{
    files::SourceFile,
    output::{self, OutputFormat, wrote},
};
use anyhow::Result;
use ocomment_core::{AllowRules, CommentKind, ScanReport};
use serde_json::json;
use std::collections::BTreeMap;
use std::io::Write;

#[derive(Debug, Default)]
pub struct Inventory {
    pub counts: BTreeMap<String, usize>,
    pub configured: Vec<String>,
}

impl Inventory {
    pub fn new(rules: &AllowRules) -> Self {
        Self {
            counts: BTreeMap::new(),
            configured: rules
                .every_tag()
                .into_iter()
                .map(str::to_ascii_uppercase)
                .collect(),
        }
    }

    pub fn absorb(&mut self, file: &SourceFile, report: &ScanReport) {
        for comment in &report.comments {
            if !is_commentary(comment.kind) {
                continue;
            }
            if let Some(tag) = comment.text(&file.source).and_then(opening_tag) {
                *self.counts.entry(tag).or_default() += 1;
            }
        }
    }

    pub fn unused(&self) -> Vec<&str> {
        self.configured
            .iter()
            .filter(|tag| !self.counts.contains_key(*tag))
            .map(String::as_str)
            .collect()
    }

    pub fn unconfigured(&self) -> Vec<(&str, usize)> {
        self.counts
            .iter()
            .filter(|(tag, _)| !self.configured.contains(tag))
            .map(|(tag, count)| (tag.as_str(), *count))
            .collect()
    }
}

const fn is_commentary(kind: CommentKind) -> bool {
    matches!(
        kind,
        CommentKind::Line | CommentKind::Block | CommentKind::HtmlComment
    )
}

fn opening_tag(raw: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(raw);
    let body = text.trim_start_matches(|character: char| {
        character.is_whitespace() || matches!(character, '*' | '!' | '-' | '/' | '#')
    });
    let word: String = body
        .chars()
        .take_while(|character| {
            character.is_ascii_uppercase() || character.is_ascii_digit() || *character == '_'
        })
        .collect();
    if word.len() < 2 || !word.starts_with(|character: char| character.is_ascii_uppercase()) {
        return None;
    }
    let rest = &body[word.len()..];
    rest.chars()
        .next()
        .is_none_or(|next| !next.is_alphanumeric())
        .then_some(word)
}

pub enum Scope {
    Walk,
    Paths,
    Staged,
    Base,
}

pub fn render(inventory: &Inventory, format: OutputFormat, scope: Scope) -> Result<()> {
    let selection = match scope {
        Scope::Walk => None,
        Scope::Paths => Some(("paths", "specified paths")),
        Scope::Staged => Some(("staged", "staged files")),
        Scope::Base => Some(("base", "changed working files")),
    };
    let mut stdout = output::stdout();
    let unused = inventory.unused();
    let unconfigured = inventory.unconfigured();
    if matches!(format, OutputFormat::Json | OutputFormat::Jsonl) {
        let mut document = json!({
            "version": 1,
            "counts": inventory.counts,
            "configured": inventory.configured,
            "unused": unused,
            "unconfigured": unconfigured
                .iter()
                .map(|(tag, count)| json!({ "tag": tag, "count": count }))
                .collect::<Vec<_>>(),
        });
        if let Some((key, _)) = selection {
            document["scope"] = json!(key);
        }
        let rendered = serde_json::to_string_pretty(&document)?;
        wrote(writeln!(stdout, "{rendered}"))?;
        return output::finish(&mut stdout);
    }
    if let Some((_, description)) = selection {
        wrote(writeln!(stdout, "Tag counts cover {description} only."))?;
    }
    for (tag, count) in &inventory.counts {
        let mark = if inventory.configured.contains(tag) {
            " "
        } else {
            "!"
        };
        wrote(writeln!(stdout, "{mark} {tag}\t{count}"))?;
    }
    if inventory.counts.is_empty() {
        wrote(writeln!(stdout, "No tagged comments."))?;
    }
    if !unused.is_empty() && selection.is_some() {
        wrote(writeln!(
            stdout,
            "\nNo uses of {} in the selection.",
            unused.join(", ")
        ))?;
    } else if !unused.is_empty() {
        wrote(writeln!(
            stdout,
            "\nAllowed and never written: {}.",
            unused.join(", ")
        ))?;
    }
    if !unconfigured.is_empty() {
        wrote(writeln!(
            stdout,
            "\nWritten and not allowed: {}. These are comments this run removes \
             today; add one to `[policy.allow] tags` to keep it, or to \
             `[policy.allow.expiry]` to keep it for a while.",
            unconfigured
                .iter()
                .map(|(tag, count)| format!("{tag} ({count})"))
                .collect::<Vec<_>>()
                .join(", ")
        ))?;
    }
    output::finish(&mut stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_is_an_upper_case_word_at_the_start() {
        assert_eq!(opening_tag(b"// NOTE: a reason").as_deref(), Some("NOTE"));
        assert_eq!(opening_tag(b"/* TODO(alice) */").as_deref(), Some("TODO"));
        assert_eq!(opening_tag(b"# XXX").as_deref(), Some("XXX"));
        assert_eq!(opening_tag(b"-- FIXME - later").as_deref(), Some("FIXME"));
    }

    #[test]
    fn prose_is_not_a_tag() {
        assert_eq!(opening_tag(b"// A remark"), None);
        assert_eq!(opening_tag(b"// nothing here"), None);
        assert_eq!(opening_tag(b"//"), None);
    }

    #[test]
    fn the_inventory_reads_the_word_rather_than_matching_a_list() {
        assert_eq!(
            opening_tag(b"// NOTEBOOK entry").as_deref(),
            Some("NOTEBOOK")
        );
    }
}
