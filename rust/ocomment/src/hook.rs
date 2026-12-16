use crate::{
    cli::CommonArgs,
    config, deadline, files, output,
    output::{Explanations, FileExplanation, Operation, OutputFormat, RenderOptions},
    plugin,
};
use anyhow::{Context, Result};
use clap::ValueEnum;
use ocomment_core::PreparedScanner;
use serde::Deserialize;
use serde_json::json;
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum Surface {
    /// Claude Code's `PreToolUse` and `PostToolUse` hooks.
    ClaudeCode,
}

type Subject = Option<(PathBuf, Vec<u8>)>;

pub fn run(surface: Surface, common: &CommonArgs) -> Result<u8> {
    let mut payload = String::new();
    std::io::stdin()
        .read_to_string(&mut payload)
        .context("cannot read the hook payload from standard input")?;
    match surface {
        Surface::ClaudeCode => claude_code(&payload, common),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ClaudeCodeHook {
    hook_event_name: String,
    tool_name: String,
    tool_input: ToolInput,
    cwd: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ToolInput {
    file_path: Option<String>,
    content: Option<String>,
    old_string: Option<String>,
    new_string: Option<String>,
    replace_all: bool,
    edits: Vec<Replacement>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Replacement {
    old_string: String,
    new_string: String,
    replace_all: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum When {
    Before,
    After,
}

fn claude_code(payload: &str, common: &CommonArgs) -> Result<u8> {
    let hook: ClaudeCodeHook =
        serde_json::from_str(payload).context("cannot read the hook payload as JSON")?;
    let when = match hook.hook_event_name.as_str() {
        "PreToolUse" => When::Before,
        "PostToolUse" => When::After,
        _ => return Ok(0),
    };
    let Some((path, bytes)) = subject(&hook, when)? else {
        return Ok(0);
    };
    let subject = match when {
        When::Before => output::Subject::Proposed,
        When::After => output::Subject::OnDisk,
    };
    let Some(report) = judge(
        &path,
        bytes,
        hook.cwd.as_deref().map(Path::new),
        common,
        subject,
    )?
    else {
        return Ok(0);
    };
    match when {
        When::Before => {
            let decision = json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": report,
                }
            });
            let mut stdout = output::stdout();
            output::wrote(writeln!(stdout, "{decision}"))?;
            output::finish(&mut stdout)?;
            Ok(0)
        }
        When::After => {
            let stderr = std::io::stderr();
            let mut sink = stderr.lock();
            output::wrote(writeln!(sink, "{report}"))?;
            Ok(2)
        }
    }
}

const EDITING_TOOLS: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];

fn subject(hook: &ClaudeCodeHook, when: When) -> Result<Subject> {
    if !EDITING_TOOLS.contains(&hook.tool_name.as_str()) {
        return Ok(None);
    }
    let Some(path) = hook.tool_input.file_path.as_deref().map(PathBuf::from) else {
        return Ok(None);
    };
    let disk_path = Path::new(hook.cwd.as_deref().unwrap_or_default()).join(&path);
    if when == When::After {
        return Ok(std::fs::read(disk_path).ok().map(|bytes| (path, bytes)));
    }
    let input = &hook.tool_input;
    if let Some(content) = &input.content {
        return Ok(Some((path, content.clone().into_bytes())));
    }
    let replacements: Vec<Replacement> = match (&input.old_string, &input.new_string) {
        (Some(old), Some(new)) => vec![Replacement {
            old_string: old.clone(),
            new_string: new.clone(),
            replace_all: input.replace_all,
        }],
        _ if !input.edits.is_empty() => input
            .edits
            .iter()
            .map(|edit| Replacement {
                old_string: edit.old_string.clone(),
                new_string: edit.new_string.clone(),
                replace_all: edit.replace_all,
            })
            .collect(),
        _ => return Ok(None),
    };
    let Ok(current) = std::fs::read_to_string(disk_path) else {
        return Ok(None);
    };
    let mut proposed = current;
    for replacement in replacements {
        if !proposed.contains(&replacement.old_string) {
            return Ok(None);
        }
        proposed = if replacement.replace_all {
            proposed.replace(&replacement.old_string, &replacement.new_string)
        } else {
            proposed.replacen(&replacement.old_string, &replacement.new_string, 1)
        };
    }
    Ok(Some((path, proposed.into_bytes())))
}

fn judge(
    path: &Path,
    bytes: Vec<u8>,
    cwd: Option<&Path>,
    common: &CommonArgs,
    subject: output::Subject,
) -> Result<Option<String>> {
    let mut resolved = match cwd {
        Some(cwd) => config::load_from(cwd, common.config())?,
        None => config::load(common.config())?,
    };
    crate::cli::apply_cli_overrides(&mut resolved, common);
    let plugin_host = plugin::PluginHost::load(&resolved.root, &resolved.config.plugins)?;
    let discovery =
        files::proposed_source(path, bytes, &resolved, common.language(), common.dialect())?;
    let mut processed = Vec::new();
    let mut explanations = Explanations::new();
    for file in discovery.files {
        let scanner = PreparedScanner::new(file.options.scan.clone())
            .context("cannot prepare comment policy")?;
        let mut report = crate::cli::scan_bytes(&file.source, &file, &scanner, &plugin_host)?;
        deadline::apply(
            &resolved.root,
            &file.path,
            &file.source,
            &mut report,
            &file.options.scan.allow,
            std::time::SystemTime::now(),
        )?;
        let changed = (report.valid || scanner.options().force_invalid) && report.changes_bytes();
        let (_, _, trace) =
            resolved.for_path_traced(&file.path, file.policy_language, file.dialect)?;
        explanations.insert(
            file.path.clone(),
            FileExplanation {
                options: file.options.scan.clone(),
                trace,
            },
        );
        let read_by = file.read_by();
        processed.push(output::ProcessedFile {
            path: file.path,
            source: file.source,
            language: file.language,
            read_by,
            result: output::ProcessedResult::report(report, changed),
        });
    }
    let cwd = cwd.unwrap_or(&resolved.cwd);
    let through_link = cwd.ancestors().any(Path::is_symlink);
    let target = resolved.cwd.join(path);
    let options = RenderOptions {
        settings_file: if through_link {
            config::lexical(&resolved.cwd.join(&resolved.settings_file))
        } else {
            resolved.settings_file.clone()
        },
        command_args: if subject == output::Subject::OnDisk
            && !resolved.config.git.staged
            && !through_link
            && target.symlink_metadata().is_ok_and(|meta| meta.is_file())
        {
            common.hook_arguments(target)
        } else {
            None
        },
        denied_skips: crate::coverage::denied(&discovery.skipped, common.deny_skipped()).len(),
        format: OutputFormat::Agent,
        operation: Operation::Check,
        presentation: output::Presentation::default(),
        verbosity: output::Verbosity::default(),
        preview: common.preview(),
        json: common.json_options(),
        explain: false,
        dry_run: false,
        force_invalid: resolved.config.policy.force_invalid,
        applied: false,
        policy: resolved.config.policy.mode,
        annotation_level: None,
    };
    Ok(output::agent_report(
        &processed,
        &discovery.skipped,
        &options,
        &explanations,
        subject,
    ))
}
