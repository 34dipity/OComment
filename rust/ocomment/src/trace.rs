use crate::{
    files::{SkippedFile, SourceFile},
    output::{Detail, Explanations, ProcessedFile, Verbosity, note},
};
use anyhow::Result;
use ocomment_core::{Comment, DispositionPatterns, explain_comment_with};
use serde::Serialize;
use std::{io::Write, path::Path};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TraceMode {
    #[default]
    Off,
    Human,
    Json,
}

impl TraceMode {
    pub const fn is_on(self) -> bool {
        !matches!(self, Self::Off)
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum TraceEvent<'a> {
    ConfigResolved {
        root: String,
        sources: &'a [String],
    },
    FileDetected {
        path: String,
        language: &'static str,
        dialect: &'static str,
        how: &'static str,
        bytes: usize,
    },
    FileSkipped {
        path: String,
        reason: &'a str,
        error: bool,
    },
    CommentDecided {
        path: String,
        line: usize,
        column: usize,
        kind: &'static str,
        action: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        rule: Option<String>,
    },
    EditPlanned {
        path: String,
        start: usize,
        end: usize,
        replacement_bytes: usize,
    },
    FileSummary {
        path: String,
        comments: usize,
        removable: usize,
        changed: bool,
        valid: bool,
    },
}

impl TraceEvent<'_> {
    const fn name(&self) -> &'static str {
        match self {
            Self::ConfigResolved { .. } => "config-resolved",
            Self::FileDetected { .. } => "file-detected",
            Self::FileSkipped { .. } => "file-skipped",
            Self::CommentDecided { .. } => "comment-decided",
            Self::EditPlanned { .. } => "edit-planned",
            Self::FileSummary { .. } => "file-summary",
        }
    }

    #[cfg(test)]
    const ALL_NAMES: [&'static str; 6] = [
        "config-resolved",
        "file-detected",
        "file-skipped",
        "comment-decided",
        "edit-planned",
        "file-summary",
    ];
}

pub fn emit(writer: &mut impl Write, mode: TraceMode, event: &TraceEvent<'_>) -> Result<()> {
    match mode {
        TraceMode::Off => Ok(()),
        TraceMode::Json => {
            let line = serde_json::to_string(event).expect("a trace event serializes");
            note(writer, Verbosity::default(), Detail::Normal, &line)
        }
        TraceMode::Human => note(writer, Verbosity::default(), Detail::Normal, &human(event)),
    }
}

fn human(event: &TraceEvent<'_>) -> String {
    let body = match event {
        TraceEvent::ConfigResolved { root, sources } => {
            format!("root {root}; layers: {}", sources.join(" < "))
        }
        TraceEvent::FileDetected {
            path,
            language,
            dialect,
            how,
            bytes,
        } => format!("{path}: {language}/{dialect} by {how}, {bytes} bytes"),
        TraceEvent::FileSkipped { path, reason, .. } => format!("{path}: skipped, {reason}"),
        TraceEvent::CommentDecided {
            path,
            line,
            column,
            kind,
            action,
            rule,
        } => match rule {
            Some(rule) => format!("{path}:{line}:{column}: {kind} {action} — {rule}"),
            None => format!("{path}:{line}:{column}: {kind} {action}"),
        },
        TraceEvent::EditPlanned {
            path,
            start,
            end,
            replacement_bytes,
        } => format!("{path}: edit {start}..{end} leaves {replacement_bytes} bytes"),
        TraceEvent::FileSummary {
            path,
            comments,
            removable,
            changed,
            valid,
        } => format!(
            "{path}: {comments} comments, {removable} removable, changed={changed}, valid={valid}"
        ),
    };
    format!("trace {}: {body}", event.name())
}

fn position(source: &[u8], offset: usize) -> (usize, usize) {
    let offset = offset.min(source.len());
    let line = source[..offset]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1;
    let start = source[..offset]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    (line, offset - start + 1)
}

pub fn trace_discovery(
    writer: &mut impl Write,
    mode: TraceMode,
    files: &[SourceFile],
    skipped: &[SkippedFile],
) -> Result<()> {
    if !mode.is_on() {
        return Ok(());
    }
    for file in files {
        emit(
            writer,
            mode,
            &TraceEvent::FileDetected {
                path: display(&file.path),
                language: file.language.as_str(),
                dialect: file.dialect.as_str(),
                how: file.detection,
                bytes: file.source.len(),
            },
        )?;
    }
    for item in skipped {
        emit(
            writer,
            mode,
            &TraceEvent::FileSkipped {
                path: display(&item.path),
                reason: &item.reason,
                error: item.error,
            },
        )?;
    }
    Ok(())
}

pub fn trace_decisions(
    writer: &mut impl Write,
    mode: TraceMode,
    files: &[ProcessedFile],
    explanations: &Explanations,
) -> Result<()> {
    if !mode.is_on() {
        return Ok(());
    }
    for file in files {
        let path = display(&file.path);
        let material = explanations.get(&file.path);
        let patterns = material.map(|material| {
            DispositionPatterns::compile(&material.options)
                .unwrap_or_else(|_| DispositionPatterns::empty())
        });
        for comment in &file.result.report.comments {
            let (line, column) = position(&file.source, comment.span.start);
            emit(
                writer,
                mode,
                &TraceEvent::CommentDecided {
                    path: path.clone(),
                    line,
                    column,
                    kind: comment.kind.as_str(),
                    action: if comment.action().removes() {
                        "remove"
                    } else {
                        "keep"
                    },
                    rule: rule_for(file, comment, material, patterns.as_ref()),
                },
            )?;
        }
        for edit in &file.result.edits {
            emit(
                writer,
                mode,
                &TraceEvent::EditPlanned {
                    path: path.clone(),
                    start: edit.span.start,
                    end: edit.span.end,
                    replacement_bytes: edit.replacement.len(),
                },
            )?;
        }
        emit(
            writer,
            mode,
            &TraceEvent::FileSummary {
                path,
                comments: file.result.report.comments.len(),
                removable: file
                    .result
                    .report
                    .comments
                    .iter()
                    .filter(|comment| comment.action().removes())
                    .count(),
                changed: file.result.changed(),
                valid: file.result.report.valid,
            },
        )?;
    }
    Ok(())
}

fn rule_for(
    file: &ProcessedFile,
    comment: &Comment,
    material: Option<&crate::output::FileExplanation>,
    patterns: Option<&DispositionPatterns>,
) -> Option<String> {
    let (material, patterns) = (material?, patterns?);
    let start = comment.span.start.min(file.source.len());
    let end = comment.span.end.clamp(start, file.source.len());
    let verdict = explain_comment_with(
        patterns,
        comment,
        &file.source[start..end],
        file.language,
        &material.options,
    );
    Some(
        match material
            .trace
            .origin_of(&verdict, &material.options, comment.kind)
        {
            Some(origin) => format!("{verdict} ({origin})"),
            None => verdict.to_string(),
        },
    )
}

fn display(path: &Path) -> String {
    crate::output::sanitize_path(&path.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tag_is_listed() {
        let events = [
            TraceEvent::ConfigResolved {
                root: String::new(),
                sources: &[],
            },
            TraceEvent::FileDetected {
                path: String::new(),
                language: "rust",
                dialect: "standard",
                how: "extension",
                bytes: 0,
            },
            TraceEvent::FileSkipped {
                path: String::new(),
                reason: "",
                error: false,
            },
            TraceEvent::CommentDecided {
                path: String::new(),
                line: 1,
                column: 1,
                kind: "line",
                action: "remove",
                rule: None,
            },
            TraceEvent::EditPlanned {
                path: String::new(),
                start: 0,
                end: 0,
                replacement_bytes: 0,
            },
            TraceEvent::FileSummary {
                path: String::new(),
                comments: 0,
                removable: 0,
                changed: false,
                valid: true,
            },
        ];
        let names: Vec<&str> = events.iter().map(TraceEvent::name).collect();
        assert_eq!(
            names,
            TraceEvent::ALL_NAMES,
            "a trace event was added without its tag reaching ALL_NAMES"
        );
    }

    #[test]
    fn the_serialized_tag_is_the_name() {
        let event = TraceEvent::FileSummary {
            path: "a.rs".to_owned(),
            comments: 1,
            removable: 1,
            changed: true,
            valid: true,
        };
        let value: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&event).expect("serializes"))
                .expect("is JSON");
        assert_eq!(value["event"], event.name());
    }

    #[test]
    fn positions_are_one_based() {
        let source = b"one\ntwo\nthree";
        assert_eq!(position(source, 0), (1, 1));
        assert_eq!(position(source, 4), (2, 1));
        assert_eq!(position(source, 6), (2, 3));
        assert_eq!(position(source, 9_999), (3, 6));
    }
}
