use crate::{
    atomic::{WritePlan, apply_transaction},
    config::ResolvedConfig,
    files::SkippedFile,
    output::{
        self, AnnotationLevel, Operation, OutputFormat, Presentation, ProcessedFile,
        ProcessedResult, ReadBy, RenderOptions, Verbosity, Writes,
    },
    plugin::PluginHost,
};
use anyhow::{Context, Result, anyhow, bail};
use ocomment_core::{
    ByteSpan, CommentKind, Diagnostic, Edit, PreparedScanner, Severity, TransformPlan, apply_edits,
};
use std::{
    borrow::Cow,
    collections::{BTreeSet, HashMap},
    ffi::{OsStr, OsString},
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
};
use tempfile::NamedTempFile;

struct IndexEntry {
    path: PathBuf,
    mode: String,
    processed: ProcessedFile,
}

pub struct StagedRequest<'a> {
    pub operation: Operation,
    pub paths: &'a [PathBuf],
    pub resolved: &'a ResolvedConfig,
    pub format: OutputFormat,
    pub index_only: bool,
    pub plugin_host: &'a PluginHost,
    pub forced_language: Option<ocomment_core::Language>,
    pub forced_dialect: Option<ocomment_core::Dialect>,
    pub presentation: Presentation,
    pub verbosity: Verbosity,
    pub preview: bool,
    pub json: crate::output::JsonOptions,
    pub annotation_level: Option<AnnotationLevel>,
    pub deny_skipped: Option<&'a [output::SkipReason]>,
    pub dry_run: bool,
}

pub fn run_staged(request: StagedRequest<'_>) -> Result<u8> {
    let StagedRequest {
        operation,
        paths,
        resolved,
        format,
        index_only,
        plugin_host,
        forced_language,
        forced_dialect,
        presentation,
        verbosity,
        preview,
        json,
        annotation_level,
        deny_skipped,
        dry_run,
    } = request;
    let root = repository_root()?;
    let generated = crate::generated::Generated::load()?;
    let (blobs, mut skipped) = configured_paths(&root, staged_paths(&root, paths)?, resolved)?;
    if blobs.is_empty() && skipped.is_empty() {
        let stderr = std::io::stderr();
        let mut sink = stderr.lock();
        output::note(
            &mut sink,
            verbosity,
            crate::output::Detail::Normal,
            "--staged: nothing is staged, so nothing was examined. A runner that \
             stages nothing of its own -- `pre-commit run --all-files`, say -- needs \
             a run without --staged.",
        )?;
    }
    let materialize_output =
        operation.writes() || (matches!(operation, Operation::Diff(_)) && format.for_a_person());
    let materialize_source_map =
        json.source_map && matches!(format, OutputFormat::Json | OutputFormat::Jsonl);
    let mut scanners = HashMap::new();
    let mut entries = Vec::new();
    for StagedBlob { path, named, mode } in blobs {
        let source = index_blob(&root, &path)?;
        if source.iter().take(8192).any(|byte| *byte == 0) {
            skipped.push(skipped_blob(
                path,
                "binary file (NUL byte)".to_owned(),
                named,
            ));
            continue;
        }
        if !resolved.config.files.include_generated && generated.claims(&path, &source) {
            skipped.push(skipped_blob(
                path,
                crate::generated::REASON.to_owned(),
                named,
            ));
            continue;
        }
        let detection = forced_language
            .map(|language| ocomment_core::Detection {
                language,
                dialect: forced_dialect.unwrap_or(ocomment_core::Dialect::Standard),
                reason: "command-line",
            })
            .or_else(|| crate::files::detect_for_path(&path, &source, resolved));
        let detected_language = detection
            .as_ref()
            .map_or(ocomment_core::Language::Unknown, |value| value.language);
        let detected_dialect = detection
            .as_ref()
            .map_or(ocomment_core::Dialect::Standard, |value| value.dialect);
        let (language, options) = resolved.for_path(&path, detected_language, detected_dialect)?;
        if !resolved.language_is_enabled(language) {
            skipped.push(skipped_blob(
                path,
                "language disabled by configuration".to_owned(),
                named,
            ));
            continue;
        }
        let scanner = if let Some(scanner) = scanners.get(&options.scan) {
            Arc::clone(scanner)
        } else {
            let scanner = Arc::new(
                PreparedScanner::new(options.scan.clone())
                    .context("cannot prepare staged comment policy")?,
            );
            scanners.insert(options.scan.clone(), Arc::clone(&scanner));
            scanner
        };
        let profile = (language == ocomment_core::Language::Unknown)
            .then(|| crate::files::profile_for_path(&path, resolved))
            .flatten();
        let routed_plugin = (language == ocomment_core::Language::Unknown && profile.is_none())
            .then(|| crate::files::plugin_for_path(&path, resolved))
            .flatten();
        if language == ocomment_core::Language::Unknown
            && profile.is_none()
            && routed_plugin.is_none()
        {
            skipped.push(skipped_blob(
                path,
                crate::files::NO_LANGUAGE.to_owned(),
                named,
            ));
            continue;
        }
        let report = if let Some(profile) = &profile {
            scanner
                .scan_profile(&source, profile)
                .expect("profiles were validated while loading configuration")
        } else if let Some(name) = &routed_plugin {
            let language_name = path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("unknown")
                .to_ascii_lowercase();
            plugin_host.scan_report(name, &source, &language_name, &path, &options, &scanner)?
        } else {
            scanner.scan(&source, language)
        };
        let full = match operation.half() {
            Some(Writes::RewritesOnly) => {
                ocomment_core::plan_rewrites(&source, report, options.scan.force_invalid)
            }
            Some(Writes::Everything) | None => ocomment_core::plan_report(
                &source,
                report,
                options.layout,
                options.scan.force_invalid,
            ),
        };
        let ranges = added_line_ranges(&root, &path)?;
        let lines = LineNumberIndex::new(&source);
        let mut selected_comments = Vec::new();
        let mut conflict = None;
        for comment in &full.report.comments {
            let start_line = lines.line_number(comment.span.start);
            let end_line = lines.line_number(comment.span.end.saturating_sub(1));
            let starts_added = ranges.iter().any(|range| range.contains(&start_line));
            let intersects = ranges
                .iter()
                .any(|range| range.start <= end_line && start_line < range.end);
            if starts_added {
                selected_comments.push(comment.clone());
            } else if intersects
                && comment.disposition().action().changes_bytes()
                && matches!(comment.kind, CommentKind::Block | CommentKind::DocBlock)
            {
                conflict = Some(comment.span);
                selected_comments.push(comment.clone());
            }
        }
        let selected_edits: Vec<Edit> = full
            .edits
            .iter()
            .filter(|edit| {
                let line = lines.line_number(edit.span.start);
                ranges.iter().any(|range| range.contains(&line))
            })
            .cloned()
            .collect();
        let selected_runs = full
            .report
            .runs
            .iter()
            .filter(|run| {
                let line = lines.line_number(run.span.start);
                let end = lines.line_number(run.span.end.saturating_sub(1));
                ranges
                    .iter()
                    .any(|range| range.start <= end && line < range.end)
            })
            .cloned()
            .collect();
        let mut report = full.report;
        report.comments = selected_comments;
        report.runs = selected_runs;
        if let Some(span) = conflict {
            report.valid = false;
            report.diagnostics.push(Diagnostic {
                code: "staged-existing-block-comment".into(),
                message: "added lines modify the interior of an existing block comment; automatic removal would include pre-existing content".into(),
                severity: Severity::Error, span,
            });
        }
        let selected = TransformPlan {
            edits: selected_edits,
            report,
        };
        let result = ProcessedResult::plan(
            &source,
            selected,
            materialize_output,
            materialize_source_map,
        );
        let read_by = match (&profile, &routed_plugin) {
            (Some(profile), _) => ReadBy::Profile(profile.name.clone()),
            (None, Some(plugin)) => ReadBy::Plugin(plugin.clone()),
            (None, None) => ReadBy::Language,
        };
        let processed = ProcessedFile {
            path: path.clone(),
            source,
            language,
            read_by,
            result,
        };
        entries.push(IndexEntry {
            mode,
            path,
            processed,
        });
    }
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    skipped.sort_by(|left, right| left.path.cmp(&right.path));
    let invalid = entries
        .iter()
        .any(|entry| !entry.processed.result.report.valid);
    let staged_conflict = entries.iter().any(|entry| {
        entry
            .processed
            .result
            .report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "staged-existing-block-comment")
    });
    let applied = operation.writes()
        && (!invalid || (resolved.config.policy.force_invalid && !staged_conflict));
    if applied {
        fix_index(&root, &entries, index_only)?;
    }
    let files: Vec<_> = entries.into_iter().map(|entry| entry.processed).collect();
    output::render(
        &files,
        &skipped,
        &RenderOptions {
            format,
            operation,
            presentation,
            verbosity,
            preview,
            json,
            explain: false,
            dry_run,
            annotation_level,
            force_invalid: resolved.config.policy.force_invalid,
            applied,
            policy: resolved.config.policy.mode,
        },
    )?;
    if invalid {
        return Ok(2);
    }
    let denied = crate::cli::deny_exit_code(&skipped, deny_skipped, verbosity)?;
    Ok(output::exit_code(operation, &files, applied && output::changed(&files)).max(denied))
}

fn fix_index(root: &Path, entries: &[IndexEntry], index_only: bool) -> Result<()> {
    let changed: Vec<_> = entries
        .iter()
        .filter(|entry| entry.processed.result.changed())
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let index_path = git_path(root, "index")?;
    let index_path = if index_path.is_absolute() {
        index_path
    } else {
        root.join(index_path)
    };
    let original_index = fs::read(&index_path)
        .with_context(|| format!("cannot read Git index {}", index_path.display()))?;
    if index_path.with_file_name("index.lock").exists() {
        bail!(
            "Git index is locked; no files were modified; another Git process may be \
             running, or remove a stale .git/index.lock"
        );
    }
    let mut temporary_index = NamedTempFile::new_in(index_path.parent().unwrap_or(root))?;
    temporary_index.write_all(&original_index)?;
    temporary_index.flush()?;
    temporary_index.as_file_mut().sync_all()?;
    let temporary_path = temporary_index.into_temp_path();

    for entry in &changed {
        let oid = hash_object(root, entry.processed.result.output())?;
        let path = path_for_git(&entry.path);
        let status = Command::new("git")
            .current_dir(root)
            .env("GIT_INDEX_FILE", &temporary_path)
            .args(["update-index", "--add", "--cacheinfo", &entry.mode, &oid])
            .arg(path)
            .status()
            .context("cannot update temporary Git index")?;
        if !status.success() {
            bail!("git update-index failed; no files were modified");
        }
    }
    let replacement_index = fs::read(&temporary_path)?;
    let mut plans = Vec::new();
    if !index_only {
        for entry in &changed {
            let working_path = root.join(&entry.path);
            let working = fs::read(&working_path).with_context(|| {
                format!(
                    "cannot map staged fix to {}; use --index-only to update only the index",
                    working_path.display()
                )
            })?;
            let replacement = if working == entry.processed.source {
                Cow::Borrowed(entry.processed.result.output())
            } else {
                Cow::Owned(map_edits_uniquely(&entry.processed.source, &working, &entry.processed.result.edits).with_context(|| {
                    format!("unstaged changes in {} make the staged fix ambiguous; no files were modified (use --index-only)", entry.path.display())
                })?)
            };
            plans.push(WritePlan {
                path: working_path,
                original: Cow::Owned(working),
                replacement,
            });
        }
    }
    plans.push(WritePlan {
        path: index_path,
        original: Cow::Owned(original_index),
        replacement: Cow::Owned(replacement_index),
    });
    apply_transaction(plans)
}

fn map_edits_uniquely(index: &[u8], working: &[u8], edits: &[Edit]) -> Result<Vec<u8>> {
    let mut mapped = Vec::with_capacity(edits.len());
    for edit in edits {
        let context_start = edit.span.start.saturating_sub(24);
        let context_end = (edit.span.end + 24).min(index.len());
        let context = &index[context_start..context_end];
        let occurrences: Vec<_> = working
            .windows(context.len())
            .enumerate()
            .filter_map(|(position, window)| (window == context).then_some(position))
            .collect();
        if occurrences.len() != 1 {
            bail!("edit context does not have one unique working-tree mapping");
        }
        let delta = edit.span.start - context_start;
        mapped.push(Edit {
            span: ByteSpan::new(
                occurrences[0] + delta,
                occurrences[0] + delta + edit.span.len(),
            ),
            replacement: edit.replacement.clone(),
        });
    }
    mapped.sort_by_key(|edit| edit.span.start);
    if mapped
        .windows(2)
        .any(|pair| pair[0].span.end > pair[1].span.start)
    {
        bail!("mapped edits overlap");
    }
    Ok(apply_edits(working, &mapped))
}

fn repository_root() -> Result<PathBuf> {
    let mut output = command_output(
        Command::new("git").args(["rev-parse", "--show-toplevel"]),
        "--staged needs a Git repository",
    )?;
    trim_line_ending(&mut output);
    Ok(bytes_to_path(&output))
}

struct StagedPaths {
    paths: Vec<PathBuf>,
    named: BTreeSet<PathBuf>,
}

struct StagedBlob {
    path: PathBuf,
    named: bool,
    mode: String,
}

fn staged_paths(root: &Path, filters: &[PathBuf]) -> Result<StagedPaths> {
    let base = pathspec_base(root);
    let mut paths = Vec::new();
    let mut named = BTreeSet::new();
    if filters.is_empty() {
        paths = list_staged(&base, None)?;
    } else {
        for pathspec in filters {
            let listed = list_staged(&base, Some(pathspec))?;
            if !names_whole_tree(pathspec, &base, root) {
                named.extend(listed.iter().cloned());
            }
            paths.extend(listed);
        }
    }
    paths.sort();
    paths.dedup();
    Ok(StagedPaths { paths, named })
}

fn list_staged(base: &Path, pathspec: Option<&Path>) -> Result<Vec<PathBuf>> {
    let mut command = Command::new("git");
    command.current_dir(base).args([
        "diff",
        "--cached",
        "--name-only",
        "-z",
        "--diff-filter=ACMR",
        "--",
    ]);
    if let Some(pathspec) = pathspec {
        command.arg(pathspec);
    }
    let output = command_output(&mut command, "cannot list staged paths")?;
    Ok(output
        .split(|byte| *byte == 0)
        .filter(|bytes| !bytes.is_empty())
        .map(bytes_to_path)
        .collect())
}

fn pathspec_base(root: &Path) -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| root.to_path_buf())
}

fn names_whole_tree(pathspec: &Path, base: &Path, root: &Path) -> bool {
    let joined = base.join(pathspec);
    let absolute = std::path::absolute(&joined).unwrap_or(joined);
    crate::config::lexical(&absolute) == crate::config::lexical(root)
}

fn configured_paths(
    root: &Path,
    staged: StagedPaths,
    resolved: &ResolvedConfig,
) -> Result<(Vec<StagedBlob>, Vec<SkippedFile>)> {
    let include = crate::files::compile_globs(&resolved.config.files.include)?;
    let exclude = crate::files::compile_globs(&resolved.config.files.exclude)?;
    let max_size = resolved.config.files.max_size;
    let StagedPaths { paths, named } = staged;
    let mut kept = Vec::new();
    let mut skipped = Vec::new();
    for path in paths {
        let relative = resolved.relative_to_root(&path);
        if (!include.is_empty() && !include.is_match(&relative)) || exclude.is_match(&relative) {
            continue;
        }
        let explicit = named.contains(&path);
        if !explicit && !resolved.config.files.hidden && has_hidden_component(&path) {
            continue;
        }
        let mode = index_mode(root, &path)?;
        let special = match mode.as_str() {
            "120000" => Some("symbolic link"),
            "160000" => Some("Git submodule link"),
            _ => None,
        };
        if let Some(reason) = special {
            skipped.push(skipped_blob(path, reason.to_owned(), explicit));
            continue;
        }
        if !explicit && index_blob_size(root, &path)? > max_size {
            skipped.push(SkippedFile {
                path,
                reason: format!("larger than {max_size} bytes"),
                error: false,
                explicit: false,
            });
            continue;
        }
        kept.push(StagedBlob {
            path,
            named: explicit,
            mode,
        });
    }
    Ok((kept, skipped))
}

fn skipped_blob(path: PathBuf, reason: String, named: bool) -> SkippedFile {
    SkippedFile {
        path,
        reason,
        error: false,
        explicit: named,
    }
}

fn has_hidden_component(path: &Path) -> bool {
    path.components().any(|component| {
        matches!(component, Component::Normal(name) if name.as_encoded_bytes().starts_with(b"."))
    })
}

fn index_specification(path: &Path) -> OsString {
    let mut specification = OsString::from(":");
    specification.push(path_for_git(path));
    specification
}

fn index_blob_size(root: &Path, path: &Path) -> Result<u64> {
    let mut output = command_output(
        Command::new("git")
            .current_dir(root)
            .arg("cat-file")
            .arg("-s")
            .arg(index_specification(path)),
        &format!("cannot measure staged blob {}", path.display()),
    )?;
    trim_line_ending(&mut output);
    std::str::from_utf8(&output)
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .with_context(|| format!("staged blob {} has no size", path.display()))
}

fn index_blob(root: &Path, path: &Path) -> Result<Vec<u8>> {
    command_output(
        Command::new("git")
            .current_dir(root)
            .arg("cat-file")
            .arg("blob")
            .arg(index_specification(path)),
        &format!("cannot read staged blob {}", path.display()),
    )
}

fn index_mode(root: &Path, path: &Path) -> Result<String> {
    let output = command_output(
        Command::new("git")
            .current_dir(root)
            .args(["ls-files", "-s", "--"])
            .arg(path_for_git(path)),
        "cannot read staged file mode",
    )?;
    output
        .split(|byte| byte.is_ascii_whitespace())
        .next()
        .filter(|value| !value.is_empty())
        .map(std::str::from_utf8)
        .transpose()
        .context("Git index mode is not ASCII")?
        .map(str::to_owned)
        .context("staged file has no index mode")
}

fn added_line_ranges(root: &Path, path: &Path) -> Result<Vec<std::ops::Range<usize>>> {
    let output = command_output(
        Command::new("git")
            .current_dir(root)
            .args(["diff", "--cached", "--unified=0", "--no-color", "--"])
            .arg(path_for_git(path)),
        "cannot read staged diff",
    )?;
    let text = String::from_utf8_lossy(&output);
    let mut ranges = Vec::new();
    for line in text.lines().filter(|line| line.starts_with("@@ ")) {
        let Some(plus) = line
            .split_ascii_whitespace()
            .find(|part| part.starts_with('+'))
        else {
            continue;
        };
        let range = plus.trim_start_matches('+');
        let (start, length) = range.split_once(',').unwrap_or((range, "1"));
        let start: usize = start.parse()?;
        let length: usize = length.parse()?;
        if length > 0 {
            ranges.push(start..start + length);
        }
    }
    Ok(ranges)
}

struct LineNumberIndex {
    starts: Vec<usize>,
    source_len: usize,
}

impl LineNumberIndex {
    fn new(source: &[u8]) -> Self {
        let starts = source
            .iter()
            .enumerate()
            .filter_map(|(index, byte)| (*byte == b'\n').then_some(index + 1))
            .collect();
        Self {
            starts,
            source_len: source.len(),
        }
    }

    fn line_number(&self, offset: usize) -> usize {
        let offset = offset.min(self.source_len);
        self.starts.partition_point(|start| *start <= offset) + 1
    }
}

fn hash_object(root: &Path, bytes: &[u8]) -> Result<String> {
    let mut child = Command::new("git")
        .current_dir(root)
        .args(["hash-object", "-w", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(bytes)
        .context("cannot write the rewritten blob to git hash-object")?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        bail!(
            "git hash-object failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(String::from_utf8(output.stdout)?.trim().into())
}

fn git_path(root: &Path, name: &str) -> Result<PathBuf> {
    let mut output = command_output(
        Command::new("git")
            .current_dir(root)
            .args(["rev-parse", "--git-path", name]),
        "cannot locate Git index",
    )?;
    trim_line_ending(&mut output);
    Ok(bytes_to_path(&output))
}

fn trim_line_ending(bytes: &mut Vec<u8>) {
    while matches!(bytes.last(), Some(b'\r' | b'\n')) {
        bytes.pop();
    }
}

fn command_output(command: &mut Command, context: &str) -> Result<Vec<u8>> {
    let output = command.output().with_context(|| context.to_owned())?;
    if !output.status.success() {
        return Err(anyhow!(
            "{context}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}

fn path_for_git(path: &Path) -> &OsStr {
    path.as_os_str()
}

#[cfg(unix)]
fn bytes_to_path(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(OsString::from_vec(bytes.to_vec()))
}

#[cfg(not(unix))]
fn bytes_to_path(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

pub fn changed_since(base: &str) -> Result<(PathBuf, Vec<PathBuf>)> {
    let root = repository_root()?;
    let merge_base = command_output(
        Command::new("git")
            .current_dir(&root)
            .args(["merge-base", "HEAD"])
            .arg(base),
        &format!("--base {base}: cannot find a merge base with HEAD"),
    )?;
    let mut merge_base = merge_base;
    trim_line_ending(&mut merge_base);
    let merge_base = String::from_utf8(merge_base).context("git printed a non-UTF-8 revision")?;
    let listing = command_output(
        Command::new("git").current_dir(&root).args([
            "diff",
            "--name-only",
            "-z",
            "--diff-filter=d",
            &merge_base,
        ]),
        &format!("--base {base}: cannot list the changed files"),
    )?;
    let paths = listing
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
        .map(|entry| root.join(bytes_to_path(entry)))
        .filter(|path| path.is_file())
        .collect();
    Ok((root, paths))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_line_index_matches_the_previous_walk_at_every_offset() {
        for source in [&b""[..], &b"a\n\nb\r\nc\r"[..], &b"\nfirst\nsecond\n"[..]] {
            let lines = LineNumberIndex::new(source);
            for offset in 0..=source.len() + 2 {
                let bounded = offset.min(source.len());
                let expected = source[..bounded]
                    .iter()
                    .filter(|byte| **byte == b'\n')
                    .count()
                    + 1;
                assert_eq!(lines.line_number(offset), expected);
            }
        }
    }

    #[test]
    fn mapped_edits_can_touch_but_must_not_overlap() {
        let context = b"abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        let repeated = context.repeat(2);
        let edit = |start| Edit {
            span: ByteSpan::new(start, start + 2),
            replacement: Vec::new(),
        };
        let mapped = |offset| {
            map_edits_uniquely(
                &repeated,
                context,
                &[edit(26), edit(context.len() + offset)],
            )
        };
        assert_eq!(
            mapped(28).unwrap(),
            [&context[..26], &context[30..]].concat()
        );
        assert_eq!(
            mapped(29).unwrap(),
            [&context[..26], &context[28..29], &context[31..]].concat()
        );
        assert_eq!(mapped(27).unwrap_err().to_string(), "mapped edits overlap");
    }

    #[test]
    fn unique_context_mapping_preserves_unstaged_prefix() {
        let index = b"a\nlet x; /* remove */\nz\n";
        let working = b"unstaged\na\nlet x; /* remove */\nz\n";
        let start = index.windows(2).position(|window| window == b"/*").unwrap();
        let end = index.windows(2).position(|window| window == b"*/").unwrap() + 2;
        let output = map_edits_uniquely(
            index,
            working,
            &[Edit {
                span: ByteSpan::new(start, end),
                replacement: Vec::new(),
            }],
        )
        .unwrap();
        assert_eq!(output, b"unstaged\na\nlet x; \nz\n");
    }
}
