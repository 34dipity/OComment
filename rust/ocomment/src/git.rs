mod objects;

use self::objects::ObjectBatch;
use crate::{
    atomic::{WritePlan, apply_transaction},
    config::ResolvedConfig,
    files::SkippedFile,
    output::{
        self, AnnotationLevel, Operation, OutputFormat, Presentation, ProcessedFile,
        ProcessedResult, RenderOptions, Verbosity, Writes,
    },
    plugin::PluginHost,
};
use anyhow::{Context, Result, anyhow, bail};
use ocomment_core::{
    Action, ByteSpan, Diagnostic, Edit, PreparedScanner, Severity, TransformPlan, apply_edits,
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashMap},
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
    pub command_args: Option<Vec<String>>,
    pub operation: Operation,
    pub paths: &'a [PathBuf],
    pub resolved: &'a mut ResolvedConfig,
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
    pub summary: Option<&'a Path>,
    pub dry_run: bool,
}

struct StagedSources {
    files: Vec<(StagedObject, crate::files::SourceFile)>,
    skipped: Vec<SkippedFile>,
}

fn staged_sources(
    root: &Path,
    paths: &[PathBuf],
    resolved: &mut ResolvedConfig,
    forced_language: Option<ocomment_core::Language>,
    forced_dialect: Option<ocomment_core::Dialect>,
    verbosity: Verbosity,
) -> Result<StagedSources> {
    resolved.cwd = root.to_path_buf();
    let generated = crate::generated::Generated::load()?;
    let (blobs, mut skipped) = configured_paths(staged_paths(root, paths)?, resolved)?;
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
    let mut files = Vec::with_capacity(blobs.len());
    let mut contents = ObjectBatch::new("--batch");
    for StagedBlob {
        path,
        named,
        object,
        size,
    } in blobs
    {
        let source = contents
            .blob(&object.id, size)
            .with_context(|| format!("cannot read staged blob {}", path.display()))?;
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
        let file = crate::files::route_source(&path, source, resolved, detection)?;
        if !resolved.language_is_enabled(&path, file.policy_language) {
            skipped.push(skipped_blob(
                path,
                "language disabled by configuration".to_owned(),
                named,
            ));
            continue;
        }
        if !file.has_reader() {
            skipped.push(skipped_blob(
                path,
                crate::files::NO_LANGUAGE.to_owned(),
                named,
            ));
            continue;
        }
        files.push((object, file));
    }
    contents.finish()?;
    skipped.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(StagedSources { files, skipped })
}

pub fn discover_staged(
    paths: &[PathBuf],
    resolved: &mut ResolvedConfig,
    language: Option<ocomment_core::Language>,
    dialect: Option<ocomment_core::Dialect>,
    verbosity: Verbosity,
) -> Result<crate::files::Discovery> {
    let sources = staged_sources(
        &repository_root()?,
        paths,
        resolved,
        language,
        dialect,
        verbosity,
    )?;
    let mut discovery = crate::files::Discovery::default();
    discovery.files = sources.files.into_iter().map(|(_, file)| file).collect();
    discovery.skipped = sources.skipped;
    Ok(discovery)
}

pub fn run_staged(request: StagedRequest<'_>) -> Result<u8> {
    let StagedRequest {
        command_args,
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
        summary,
        dry_run,
    } = request;
    let root = repository_root()?;
    let snapshot = if operation.writes() {
        index_snapshot()?
    } else {
        None
    };
    let StagedSources { files, skipped } = staged_sources(
        &root,
        paths,
        resolved,
        forced_language,
        forced_dialect,
        verbosity,
    )?;
    let materialize_output =
        operation.writes() || (matches!(operation, Operation::Diff(_)) && format.for_a_person());
    let materialize_source_map =
        json.source_map && matches!(format, OutputFormat::Json | OutputFormat::Jsonl);
    let mut scanners = HashMap::new();
    let mut entries = Vec::new();
    for (object, file) in files {
        let options = &file.options;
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
        let report = crate::cli::scan_bytes(&file.source, &file, &scanner, plugin_host)?;
        let read_by = file.read_by();
        let path = file.path;
        let source = file.source;
        let language = file.language;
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
        let ranges = if object.rename_or_copy_source.as_ref() == Some(&object.id)
            || (full.report.comments.is_empty()
                && full.report.runs.is_empty()
                && full.edits.is_empty())
        {
            Vec::new()
        } else {
            added_line_ranges(&root, &path, &object)?
        };
        let lines = LineNumberIndex::new(&source);
        let fully_added = |span: ByteSpan| {
            let first = lines.line_number(span.start);
            let last = lines.line_number(span.end.saturating_sub(1).max(span.start));
            ranges
                .iter()
                .any(|range| range.contains(&first) && range.contains(&last))
        };
        let mut selected_comments = Vec::new();
        let mut conflict = None;
        for comment in &full.report.comments {
            let start_line = lines.line_number(comment.span.start);
            let end_line = lines.line_number(comment.span.end.saturating_sub(1));
            let planned = match comment.disposition().action() {
                Action::Remove => !matches!(operation.half(), Some(Writes::RewritesOnly)),
                Action::Rewrite => true,
                Action::Keep => false,
            };
            if planned
                && !fully_added(comment.span)
                && ranges
                    .iter()
                    .any(|range| range.start <= end_line && start_line < range.end)
            {
                conflict = Some(comment.span);
            } else if !ranges.iter().any(|range| range.contains(&start_line)) {
                continue;
            }
            selected_comments.push(comment.clone());
        }
        let selected_edits: Vec<Edit> = full
            .edits
            .iter()
            .filter(|edit| conflict.is_none() && fully_added(edit.span))
            .cloned()
            .collect();
        let selected_runs = full
            .report
            .runs
            .iter()
            .filter(|run| conflict.is_none() && fully_added(run.span))
            .cloned()
            .collect();
        let mut report = full.report;
        report.comments = selected_comments;
        report.runs = selected_runs;
        report
            .diagnostics
            .retain(|diagnostic| !diagnostic.is_rust_summary() || fully_added(diagnostic.span));
        if let Some(span) = conflict {
            report.valid = false;
            report.diagnostics.push(Diagnostic {
                code: "staged-existing-block-comment".into(),
                message: "editing a comment across staged and unchanged lines would change existing content".into(),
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
        let processed = ProcessedFile {
            path: path.clone(),
            source,
            language,
            read_by,
            result,
        };
        entries.push(IndexEntry {
            mode: object.mode,
            path,
            processed,
        });
    }
    entries.sort_by(|left, right| left.path.cmp(&right.path));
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
        fix_index(&root, &entries, index_only, snapshot)?;
    }
    let files: Vec<_> = entries.into_iter().map(|entry| entry.processed).collect();
    let denied = crate::coverage::denied(&skipped, deny_skipped);
    output::render(
        &files,
        &skipped,
        &RenderOptions {
            settings_file: resolved.settings_file.clone(),
            command_args,
            denied_skips: denied.len(),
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
    if let Some(path) = summary {
        output::write_summary(
            path,
            &files,
            &skipped,
            operation,
            deny_skipped.map(|_| denied.len()),
        )?;
    }
    if invalid {
        return Ok(2);
    }
    let denied = crate::cli::deny_exit_code(&denied, verbosity, true)?;
    Ok(output::exit_code(operation, &files, applied && output::changed(&files)).max(denied))
}

struct IndexSnapshot {
    path: PathBuf,
    bytes: Vec<u8>,
}

fn index_snapshot() -> Result<Option<IndexSnapshot>> {
    let path = std::path::absolute(git_path("index")?)?;
    match fs::read(&path) {
        Ok(bytes) => Ok(Some(IndexSnapshot { path, bytes })),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => {
            Err(error).with_context(|| format!("cannot read Git index {}", path.display()))
        }
    }
}

fn fix_index(
    root: &Path,
    entries: &[IndexEntry],
    index_only: bool,
    snapshot: Option<IndexSnapshot>,
) -> Result<()> {
    let changed: Vec<_> = entries
        .iter()
        .filter(|entry| entry.processed.result.changed())
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let IndexSnapshot {
        path: index_path,
        bytes: original_index,
    } = snapshot.context("Git index changed during the scan; no files were modified")?;
    let _lock = match tempfile::Builder::new()
        .prefix(
            index_path
                .file_name()
                .context("missing Git index filename")?,
        )
        .suffix(".lock")
        .rand_bytes(0)
        .tempfile_in(index_path.parent().unwrap_or(root))
    {
        Ok(lock) => lock,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let index = if index_path == root.join(".git/index") {
                Path::new(".git/index")
            } else {
                &index_path
            };
            bail!(
                "Git index is locked; no files were modified; another Git process may be \
                 running, or remove a stale {}.lock",
                index.display()
            );
        }
        Err(error) => return Err(error).context("cannot lock Git index"),
    };
    let mut temporary_index = NamedTempFile::new_in(index_path.parent().unwrap_or(root))?;
    temporary_index.write_all(&original_index)?;
    temporary_index.flush()?;
    temporary_index.as_file_mut().sync_all()?;
    let temporary_path = temporary_index.into_temp_path();

    for entry in &changed {
        let oid = hash_object(entry.processed.result.output())?;
        let status = Command::new("git")
            .env("GIT_INDEX_FILE", &temporary_path)
            .args(["update-index", "--add", "--cacheinfo", &entry.mode, &oid])
            .arg(&entry.path)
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
    paths: BTreeMap<PathBuf, StagedObject>,
    named: BTreeSet<PathBuf>,
}

struct StagedObject {
    mode: String,
    id: String,
    rename_or_copy_source: Option<String>,
}

struct StagedBlob {
    path: PathBuf,
    named: bool,
    object: StagedObject,
    size: Option<u64>,
}

fn staged_paths(root: &Path, filters: &[PathBuf]) -> Result<StagedPaths> {
    let base = pathspec_base(root);
    let mut paths = list_staged(&base, &[])?;
    let mut named = BTreeSet::new();
    if !filters.is_empty() {
        let selected = list_staged(&base, filters)?;
        paths.retain(|path, _| selected.contains_key(path));
        let literal = literal_pathspecs()?;
        let mut explicit: Vec<_> = filters
            .iter()
            .filter(|path| !names_whole_tree(path, &base, root, literal))
            .cloned()
            .collect();
        let has_plain_path = explicit
            .iter()
            .any(|path| !path.as_os_str().as_encoded_bytes().starts_with(b":"));
        if has_plain_path && explicit.len() == filters.len() {
            named.extend(selected.into_keys());
        } else if !explicit.is_empty() {
            let untrackable_path = PathBuf::from(".git");
            explicit.push(untrackable_path);
            named.extend(list_staged(&base, &explicit)?.into_keys());
        }
    }
    Ok(StagedPaths { paths, named })
}

fn list_staged(base: &Path, filters: &[PathBuf]) -> Result<BTreeMap<PathBuf, StagedObject>> {
    let mut command = Command::new("git");
    command.current_dir(base).args([
        "diff",
        "--cached",
        "--raw",
        "--no-relative",
        "--no-abbrev",
        "-z",
        "--diff-filter=ACMR",
        "--",
    ]);
    command.args(filters);
    let output = command_output(&mut command, "cannot list staged paths")?;
    parse_staged_paths(&output)
}

fn parse_staged_paths(output: &[u8]) -> Result<BTreeMap<PathBuf, StagedObject>> {
    let mut paths = BTreeMap::new();
    if output.is_empty() {
        return Ok(paths);
    }
    let records = output
        .strip_suffix(&[0])
        .context("unterminated staged path")?;
    let mut fields = records.split(|byte| *byte == 0);
    while let Some(header) = fields.next() {
        let parts: Vec<_> = std::str::from_utf8(header)?.split(' ').collect();
        let [source, mode, previous, object, status] = parts.as_slice() else {
            bail!("invalid staged entry header");
        };
        if !matches!(
            *source,
            ":000000" | ":100644" | ":100755" | ":120000" | ":160000"
        ) || previous.len() != object.len()
            || !previous.bytes().all(|b| b.is_ascii_hexdigit())
            || !matches!(*mode, "100644" | "100755" | "120000" | "160000")
            || !matches!(object.len(), 40 | 64)
            || !object.bytes().all(|b| b.is_ascii_hexdigit())
            || object.bytes().all(|b| b == b'0')
        {
            bail!("invalid staged mode or object ID");
        }
        let mut next_path = || {
            fields
                .next()
                .filter(|name| !name.is_empty())
                .context("missing staged path")
        };
        let mut rename_or_copy_source = None;
        match status.as_bytes() {
            b"A" | b"M" => {}
            [kind @ (b'C' | b'R' | b'M'), score @ ..]
                if score.len() <= 3
                    && score.iter().all(u8::is_ascii_digit)
                    && status[1..].parse::<u8>().is_ok_and(|value| value <= 100) =>
            {
                if *kind != b'M' {
                    if *source == ":000000" || previous.bytes().all(|b| b == b'0') {
                        bail!("missing staged rename or copy source");
                    }
                    next_path()?;
                    rename_or_copy_source = Some((*previous).to_owned());
                }
            }
            _ => bail!("unexpected staged diff status"),
        }
        let staged = StagedObject {
            mode: (*mode).to_owned(),
            id: (*object).to_owned(),
            rename_or_copy_source,
        };
        if paths.insert(bytes_to_path(next_path()?), staged).is_some() {
            bail!("duplicate staged destination");
        }
    }
    Ok(paths)
}

fn pathspec_base(root: &Path) -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| root.to_path_buf())
}

fn literal_pathspecs() -> Result<bool> {
    if std::env::var_os("GIT_LITERAL_PATHSPECS").is_none() {
        return Ok(false);
    }
    let value = command_output(
        Command::new("git").args([
            "--config-env=ocomment.literalpaths=GIT_LITERAL_PATHSPECS",
            "config",
            "--type=bool",
            "--get",
            "ocomment.literalpaths",
        ]),
        "cannot read Git literal pathspec setting",
    )?;
    match value.trim_ascii() {
        b"true" => Ok(true),
        b"false" => Ok(false),
        _ => bail!("invalid Git literal pathspec setting"),
    }
}

fn names_whole_tree(pathspec: &Path, base: &Path, root: &Path, literal: bool) -> bool {
    let pathspec = match (literal, pathspec.to_str()) {
        (false, Some(":" | ":/" | ":(top)")) => return true,
        (false, Some(":." | ":./")) => Path::new("."),
        _ => pathspec,
    };
    let joined = base.join(pathspec);
    let absolute = std::path::absolute(&joined).unwrap_or(joined);
    crate::config::lexical(&absolute) == crate::config::lexical(root)
}

fn configured_paths(
    staged: StagedPaths,
    resolved: &ResolvedConfig,
) -> Result<(Vec<StagedBlob>, Vec<SkippedFile>)> {
    let include = crate::files::compile_globs(&resolved.config.files.include)?;
    let exclude = crate::files::compile_globs(&resolved.config.files.exclude)?;
    let max_size = resolved.config.files.max_size;
    let StagedPaths { paths, named } = staged;
    let mut kept = Vec::new();
    let mut skipped = Vec::new();
    let mut sizes = ObjectBatch::new("--batch-check");
    for (path, object) in paths {
        let relative = resolved.relative_to_root(&path);
        if (!include.is_empty() && !include.is_match(&relative)) || exclude.is_match(&relative) {
            continue;
        }
        let explicit = named.contains(&path);
        if !explicit && !resolved.config.files.hidden && has_hidden_component(&path) {
            continue;
        }
        let special = match object.mode.as_str() {
            "120000" => Some("symbolic link"),
            "160000" => Some("Git submodule link"),
            _ => None,
        };
        if let Some(reason) = special {
            skipped.push(skipped_blob(path, reason.to_owned(), explicit));
            continue;
        }
        let size = if explicit {
            None
        } else {
            Some(
                sizes
                    .size(&object.id)
                    .with_context(|| format!("cannot measure staged blob {}", path.display()))?,
            )
        };
        if size.is_some_and(|bytes| bytes > max_size) {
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
            object,
            size,
        });
    }
    sizes.finish()?;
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

fn added_line_ranges(
    root: &Path,
    path: &Path,
    object: &StagedObject,
) -> Result<Vec<std::ops::Range<usize>>> {
    let mut diff = Command::new("git");
    diff.env_remove("GIT_DIFF_OPTS")
        .env_remove("GIT_GLOB_PATHSPECS")
        .env_remove("GIT_ICASE_PATHSPECS")
        .args([
            "--literal-pathspecs",
            "diff",
            "--no-relative",
            "--unified=0",
            "--inter-hunk-context=0",
            "--no-color",
            "--no-textconv",
            "--no-ext-diff",
        ]);
    if let Some(previous) = &object.rename_or_copy_source {
        diff.arg(previous).arg(&object.id).arg("--");
    } else {
        diff.args(["--cached", "--"]).arg(root.join(path));
    }
    let output = command_output(&mut diff, "cannot read staged diff")?;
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

fn hash_object(bytes: &[u8]) -> Result<String> {
    let mut child = Command::new("git")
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

fn git_path(name: &str) -> Result<PathBuf> {
    let mut output = command_output(
        Command::new("git").args(["rev-parse", "--git-path", name]),
        "cannot locate Git index",
    )?;
    trim_line_ending(&mut output);
    Ok(bytes_to_path(&output))
}

fn trim_line_ending(bytes: &mut Vec<u8>) {
    if bytes.ends_with(b"\n") {
        bytes.pop();
        if cfg!(windows) && bytes.ends_with(b"\r") {
            bytes.pop();
        }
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

#[cfg(unix)]
fn bytes_to_path(bytes: &[u8]) -> PathBuf {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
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
    fn missing_index_directory_reports_the_lock_error_without_stale_lock_advice() {
        let root = tempfile::tempdir().unwrap();
        let path = PathBuf::from("value.rs");
        let source = b"let value = 1; // remove\n".to_vec();
        let language = ocomment_core::Language::Rust;
        let result = ProcessedResult::complete(ocomment_core::transform(
            &source,
            language,
            ocomment_core::TransformOptions::default(),
        ));
        let entry = IndexEntry {
            path: path.clone(),
            mode: "100644".into(),
            processed: ProcessedFile {
                path,
                source,
                language,
                read_by: output::ReadBy::Language,
                result,
            },
        };
        let snapshot = IndexSnapshot {
            path: root.path().join("missing/index"),
            bytes: Vec::new(),
        };
        let error = fix_index(root.path(), &[entry], true, Some(snapshot)).unwrap_err();
        assert_eq!(error.to_string(), "cannot lock Git index");
        assert_eq!(
            error.downcast_ref::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::NotFound
        );
    }

    #[test]
    fn staged_headers_require_a_valid_mode_and_full_object_id() {
        let oid = "a".repeat(40);
        let header = |mode: &str, id: &str| format!(":100644 {mode} {oid} {id} M\0file.rs\0");
        for (mode, id) in [
            ("bogus", oid.clone()),
            ("1006 4", oid.clone()),
            ("000000", oid.clone()),
            ("100644", "1".repeat(7)),
            ("100644", "z".repeat(40)),
            ("100644", "0".repeat(40)),
            ("100644", "a".repeat(39) + "\n"),
        ] {
            assert!(
                parse_staged_paths(header(mode, &id).as_bytes()).is_err(),
                "{mode} {id}"
            );
        }
        for id in [&oid, &"b".repeat(64)] {
            let entry = format!(":100644 100755 {id} {id} R100\0before\0after\nname.rs\0");
            let paths = parse_staged_paths(entry.as_bytes()).unwrap();
            assert_eq!(paths.len(), 1);
            let object = &paths[Path::new("after\nname.rs")];
            assert_eq!(object.mode, "100755");
            assert_eq!(&object.id, id);
        }
    }

    #[test]
    fn staged_records_require_a_complete_destination_for_the_requested_status() {
        let oid = "a".repeat(40);
        let header = format!(":100644 100644 {oid} {oid}");
        for entry in [
            format!("{header} D\0removed.rs\0"),
            format!("{header} A1\0src.rs\0"),
            format!("{header} M\0src.rs"),
            format!("{header} R100\0src.rs\0"),
            format!("{header} C100\0src.rs\0\0"),
            format!("{header} M\0same.rs\0{header} M\0same.rs\0"),
            format!("{header} M\0src.rs\0garbage\0"),
            format!("{} M\0src.rs\0", &header[1..]),
        ] {
            assert!(parse_staged_paths(entry.as_bytes()).is_err(), "{entry:?}");
        }
        let copy = format!("{header} C075\0source.rs\0copy.rs\0");
        let paths = parse_staged_paths(copy.as_bytes()).unwrap();
        assert_eq!(paths.keys().collect::<Vec<_>>(), [Path::new("copy.rs")]);
    }

    #[test]
    fn staged_renames_and_copies_need_a_source_object() {
        let id = "1".repeat(40);
        let absent = "0".repeat(40);
        for status in ["R100", "C085"] {
            for (mode, previous) in [("100644", &absent), ("000000", &id)] {
                let entry = format!(":{mode} 100644 {previous} {id} {status}\0source\0target\0");
                assert!(parse_staged_paths(entry.as_bytes()).is_err(), "{entry:?}");
            }
        }
        let addition = format!(":000000 100644 {absent} {id} A\0target\0");
        assert!(parse_staged_paths(addition.as_bytes()).is_ok());
    }

    #[test]
    fn staged_similarity_scores_must_be_percentages() {
        let id = "2".repeat(40);
        for status in ["R101", "C999", "M101", "R+50", "C0100"] {
            let names = if status.starts_with('M') { "a" } else { "a\0b" };
            let entry = format!(":100644 100644 {id} {id} {status}\0{names}\0");
            assert!(parse_staged_paths(entry.as_bytes()).is_err(), "{status}");
        }
        let rewrite = format!(":100644 100644 {id} {id} M100\0file.rs\0");
        assert!(parse_staged_paths(rewrite.as_bytes()).is_ok());
    }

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
