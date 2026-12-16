use crate::{
    files::{NotWalked, SkippedFile, SourceFile},
    output::{OutputFormat, ReadBy, SkipReason, skip_label, stdout, wrote},
};
use anyhow::Result;
use serde_json::json;
use std::{
    collections::BTreeMap,
    io::Write,
    path::{Path, PathBuf},
};

const TOP_EXTENSIONS: usize = 8;

#[derive(Default)]
pub struct Coverage {
    scanned: BTreeMap<ReadBy, Group>,
    skipped: BTreeMap<String, Group>,
    not_walked: BTreeMap<String, Group>,
    io_errors: usize,
}

#[derive(Default)]
struct Group {
    files: usize,
    extensions: BTreeMap<String, usize>,
}

fn label_of(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .map_or_else(
            || {
                path.file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("<unnamed>")
                    .to_owned()
            },
            |extension| format!(".{extension}"),
        )
}

impl Coverage {
    pub fn compute(
        files: &[SourceFile],
        skipped: &[SkippedFile],
        not_walked: &[(PathBuf, NotWalked)],
    ) -> Self {
        let mut coverage = Self::default();
        for file in files {
            let group = coverage.scanned.entry(file.read_by()).or_default();
            group.files += 1;
            *group.extensions.entry(label_of(&file.path)).or_default() += 1;
        }
        for item in skipped {
            if item.error {
                coverage.io_errors += 1;
                continue;
            }
            let group = coverage
                .skipped
                .entry(skip_label(&item.reason).to_owned())
                .or_default();
            group.files += 1;
            *group.extensions.entry(label_of(&item.path)).or_default() += 1;
        }
        for (path, reason) in not_walked {
            let group = coverage
                .not_walked
                .entry(reason.reason().to_owned())
                .or_default();
            group.files += 1;
            *group.extensions.entry(label_of(path)).or_default() += 1;
        }
        coverage
    }

    fn total(&self) -> usize {
        self.scanned()
            + self.io_errors
            + self
                .skipped
                .values()
                .chain(self.not_walked.values())
                .map(|group| group.files)
                .sum::<usize>()
    }

    fn tenths_of_a_percent(&self) -> usize {
        let total = self.total();
        if total == 0 {
            return 1000;
        }
        self.scanned() * 1000 / total
    }

    fn scanned(&self) -> usize {
        self.scanned.values().map(|group| group.files).sum()
    }

    fn reader_label(read_by: &ReadBy) -> String {
        match *read_by {
            ReadBy::Language => "read by a built-in language".to_owned(),
            ReadBy::Profile(ref name) => format!("read by the `{name}` profile"),
            ReadBy::Plugin(ref name) => format!("read by the `{name}` plugin"),
        }
    }
}

fn names_of(out: &mut impl Write, group: &Group) -> Result<()> {
    let mut names: Vec<_> = group.extensions.iter().collect();
    names.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
    for (name, count) in names.iter().take(TOP_EXTENSIONS) {
        wrote(writeln!(out, "    {count:>4}  {name}"))?;
    }
    if names.len() > TOP_EXTENSIONS {
        wrote(writeln!(
            out,
            "    {:>4}  more kinds of file",
            names.len() - TOP_EXTENSIONS
        ))?;
    }
    Ok(())
}

pub fn render(coverage: &Coverage, format: OutputFormat) -> Result<()> {
    let mut out = stdout();
    match format {
        OutputFormat::Json | OutputFormat::Jsonl => {
            let document = json!({
                "version": 1,
                "files": coverage.total(),
                "scanned": coverage.scanned(),
                "read_by": coverage
                    .scanned
                    .iter()
                    .map(|(read_by, group)| {
                        let (kind, name) = match *read_by {
                            ReadBy::Language => ("language", None),
                            ReadBy::Profile(ref name) => ("profile", Some(name)),
                            ReadBy::Plugin(ref name) => ("plugin", Some(name)),
                        };
                        let mut entry = json!({
                            "kind": kind,
                            "files": group.files,
                            "names": group
                                .extensions
                                .iter()
                                .map(|(name, count)| json!({"name": name, "files": count}))
                                .collect::<Vec<_>>(),
                        });
                        if let Some(name) = name {
                            entry["name"] = json!(name);
                        }
                        entry
                    })
                    .collect::<Vec<_>>(),
                "io_errors": coverage.io_errors,
                "not_walked": coverage
                    .not_walked
                    .iter()
                    .map(|(reason, group)| {
                        json!({
                            "reason": reason,
                            "files": group.files,
                            "names": group
                                .extensions
                                .iter()
                                .map(|(name, count)| json!({"name": name, "files": count}))
                                .collect::<Vec<_>>(),
                        })
                    })
                    .collect::<Vec<_>>(),
                "skipped": coverage
                    .skipped
                    .iter()
                    .map(|(reason, group)| {
                        json!({
                            "reason": reason,
                            "files": group.files,
                            "names": group
                                .extensions
                                .iter()
                                .map(|(name, count)| json!({"name": name, "files": count}))
                                .collect::<Vec<_>>(),
                        })
                    })
                    .collect::<Vec<_>>(),
            });
            wrote(writeln!(
                out,
                "{}",
                serde_json::to_string_pretty(&document).expect("the report serializes")
            ))?;
        }
        OutputFormat::Human
        | OutputFormat::Review
        | OutputFormat::Sarif
        | OutputFormat::Github
        | OutputFormat::Agent => {
            let tenths = coverage.tenths_of_a_percent();
            wrote(writeln!(
                out,
                "{} of {} scanned ({}.{}%)",
                coverage.scanned(),
                crate::output::plural(coverage.total(), "file"),
                tenths / 10,
                tenths % 10
            ))?;
            if coverage.scanned.len() > 1 {
                for (read_by, group) in &coverage.scanned {
                    wrote(writeln!(
                        out,
                        "{}: {}",
                        group.files,
                        Coverage::reader_label(read_by)
                    ))?;
                    names_of(&mut out, group)?;
                }
            }
            for (reason, group) in coverage.skipped.iter().chain(&coverage.not_walked) {
                wrote(writeln!(out, "{}: {reason}", group.files))?;
                names_of(&mut out, group)?;
            }
            if coverage.io_errors > 0 {
                wrote(writeln!(out, "{}: could not be read", coverage.io_errors))?;
            }
        }
    }
    crate::output::finish(&mut out)
}

pub fn denied<'a>(
    skipped: &'a [SkippedFile],
    reasons: Option<&[SkipReason]>,
) -> Vec<&'a SkippedFile> {
    let Some(reasons) = reasons else {
        return Vec::new();
    };
    skipped
        .iter()
        .filter(|item| {
            let label = if item.error {
                SkipReason::Unreadable.label()
            } else {
                skip_label(&item.reason)
            };
            reasons.iter().any(|reason| reason.label() == label)
        })
        .collect()
}
