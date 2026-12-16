use crate::output::{Detail, OutputFormat, ProcessedFile, Verbosity, note, plural, stdout, wrote};
use anyhow::{Context, Result};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    io::Write,
    path::{Path, PathBuf},
};

pub type Counts = BTreeMap<String, usize>;

#[derive(Debug, Default)]
pub struct Drift {
    grew: Vec<(String, usize, usize)>,
    shrank: Vec<(String, usize, usize)>,
    absent: Vec<String>,
}

impl Drift {
    pub fn is_empty(&self) -> bool {
        self.grew.is_empty() && self.shrank.is_empty() && self.absent.is_empty()
    }
}

pub fn count(files: &[ProcessedFile], root: &Path) -> Counts {
    let mut counts = Counts::new();
    for file in files {
        let removable = file
            .result
            .report
            .comments
            .iter()
            .filter(|comment| comment.disposition().action().changes_bytes())
            .count();
        if removable == 0 {
            continue;
        }
        let key = file
            .path
            .strip_prefix(root)
            .unwrap_or(&file.path)
            .to_string_lossy()
            .replace('\\', "/");
        counts.insert(key, removable);
    }
    counts
}

pub fn read(path: &Path) -> Result<Counts> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Counts::new()),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {}", path.display()));
        }
    };
    let mut counts = Counts::new();
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (count, file) = trimmed.split_once(' ').with_context(|| {
            format!(
                "{}:{}: expected `<count> <path>`, got {trimmed:?}",
                path.display(),
                number + 1
            )
        })?;
        let count: usize = count.parse().with_context(|| {
            format!(
                "{}:{}: {count:?} is not a count",
                path.display(),
                number + 1
            )
        })?;
        counts.insert(file.trim().to_owned(), count);
    }
    Ok(counts)
}

pub fn render(counts: &Counts) -> String {
    let total: usize = counts.values().sum();
    let mut text = String::new();
    let _ = writeln!(
        text,
        "# Written by `ocomment ratchet update`. Each line is a count and a path,\n\
         # and a count may only fall: a file holding more fails the gate, and a\n\
         # file holding fewer fails it too, asking for this file to be updated.\n\
         #\n\
         # {total} comment(s) in {} file(s) left to remove.",
        counts.len()
    );
    for (file, count) in counts {
        let _ = writeln!(text, "{count} {file}");
    }
    text
}

pub fn compare(recorded: &Counts, found: &Counts) -> Drift {
    let mut drift = Drift::default();
    for (file, allowed) in recorded {
        match found.get(file) {
            Some(count) if count > allowed => {
                drift.grew.push((file.clone(), *count, *allowed));
            }
            Some(count) if count < allowed => {
                drift.shrank.push((file.clone(), *count, *allowed));
            }
            Some(_) => {}
            None => drift.absent.push(file.clone()),
        }
    }
    for (file, count) in found {
        if !recorded.contains_key(file) {
            drift.grew.push((file.clone(), *count, 0));
        }
    }
    drift
}

pub fn report(
    drift: &Drift,
    ledger: &Path,
    format: OutputFormat,
    verbosity: Verbosity,
) -> Result<()> {
    let mut out = stdout();
    if matches!(format, OutputFormat::Json | OutputFormat::Jsonl) {
        let document = json!({
            "version": 1,
            "ledger": ledger.to_string_lossy(),
            "grew": drift.grew.iter()
                .map(|(file, found, allowed)| json!({"path": file, "found": found, "allowed": allowed}))
                .collect::<Vec<_>>(),
            "shrank": drift.shrank.iter()
                .map(|(file, found, allowed)| json!({"path": file, "found": found, "allowed": allowed}))
                .collect::<Vec<_>>(),
            "absent": drift.absent,
        });
        wrote(writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&document).expect("the report serializes")
        ))?;
        return crate::output::finish(&mut out);
    }

    for (file, found, allowed) in &drift.grew {
        wrote(writeln!(
            out,
            "{file}: {found} removable, and the ledger allows {allowed}"
        ))?;
    }
    for (file, found, allowed) in &drift.shrank {
        wrote(writeln!(
            out,
            "{file}: {found} removable, and the ledger still says {allowed}"
        ))?;
    }
    for file in &drift.absent {
        wrote(writeln!(out, "{file}: in the ledger, and not in the tree"))?;
    }
    crate::output::finish(&mut out)?;

    let stderr = std::io::stderr();
    let mut summary = stderr.lock();
    if drift.is_empty() {
        note(
            &mut summary,
            verbosity,
            Detail::Normal,
            "The tree matches its ledger.",
        )?;
        return Ok(());
    }
    if !drift.grew.is_empty() {
        note(
            &mut summary,
            verbosity,
            Detail::Normal,
            &format!(
                "{} {} more than the ledger allows.",
                plural(drift.grew.len(), "file"),
                if drift.grew.len() == 1 {
                    "holds"
                } else {
                    "hold"
                }
            ),
        )?;
    }
    if !drift.shrank.is_empty() || !drift.absent.is_empty() {
        note(
            &mut summary,
            verbosity,
            Detail::Normal,
            &format!(
                "The ledger is out of date in {}; \
                 run `ocomment ratchet update` to record the progress.",
                plural(drift.shrank.len() + drift.absent.len(), "place")
            ),
        )?;
    }
    Ok(())
}

pub fn write(path: &Path, counts: &Counts, verbosity: Verbosity) -> Result<()> {
    std::fs::write(path, render(counts))
        .with_context(|| format!("cannot write {}", path.display()))?;
    let stderr = std::io::stderr();
    let mut summary = stderr.lock();
    let total: usize = counts.values().sum();
    note(
        &mut summary,
        verbosity,
        Detail::Normal,
        &format!(
            "Recorded {total} comment(s) in {} file(s) in {}.",
            counts.len(),
            crate::output::sanitize_path(&path.to_string_lossy())
        ),
    )
}

pub fn path(root: &Path, configured: &str) -> PathBuf {
    root.join(configured)
}
