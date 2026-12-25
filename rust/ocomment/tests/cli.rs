//! The command line, exercised through the built binary.

mod common;
#[path = "common/language_inputs.rs"]
mod language_inputs;
#[path = "common/plugin_route.rs"]
mod plugin_route;

use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Write},
    path::Path,
    process::{Command, ExitStatus, Output, Stdio},
};
use tempfile::TempDir;

fn test_path() -> std::ffi::OsString {
    if cfg!(unix) {
        std::ffi::OsString::from("/usr/bin:/bin")
    } else {
        std::env::var_os("PATH").unwrap_or_default()
    }
}

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_ocomment")
}

fn command() -> Command {
    static EMPTY: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    let empty = EMPTY.get_or_init(|| tempfile::tempdir().expect("a temporary directory"));
    let mut command = common::isolated(binary());
    command.env("XDG_CONFIG_HOME", empty.path());
    command
}

#[cfg(unix)]
fn write_non_utf8_file(
    directory: &Path,
    name: &[u8],
    contents: &[u8],
) -> Option<std::ffi::OsString> {
    use std::os::unix::ffi::OsStringExt;

    let name = std::ffi::OsString::from_vec(name.to_vec());
    let Err(error) = fs::write(directory.join(&name), contents) else {
        return Some(name);
    };
    let probe = directory.join("probe-utf8-name.rs");
    match fs::write(&probe, contents) {
        Ok(()) => drop(fs::remove_file(&probe)),
        Err(other) => panic!("the test directory is not writable at all: {other}"),
    }
    assert!(
        std::env::var_os("OCOMMENT_REQUIRE_NON_UTF8_PATHS").is_none(),
        "this filesystem rejected a non-UTF-8 filename, and \
         OCOMMENT_REQUIRE_NON_UTF8_PATHS says that is not allowed here: {error}"
    );
    eprintln!(
        "skipping: this filesystem rejects non-UTF-8 filenames ({error}); \
         set OCOMMENT_REQUIRE_NON_UTF8_PATHS to make that a failure"
    );
    None
}

fn run(directory: &Path, arguments: &[&str]) -> Output {
    let mut arguments: Vec<&str> = arguments.to_vec();
    if !arguments
        .iter()
        .any(|argument| *argument == "--format" || argument.starts_with("--format="))
    {
        arguments.push("--format");
        arguments.push("human");
    }
    command()
        .current_dir(directory)
        .env("PATH", test_path())
        .args(&arguments)
        .output()
        .unwrap()
}

#[test]
fn early_argument_errors_survive_a_large_stdin_write() {
    let root = tempfile::tempdir().unwrap();
    let output = run_stdin(
        root.path(),
        &["strip", "--invalid-argument"],
        &vec![b'x'; 2 * 1024 * 1024],
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--invalid-argument"));
    assert!(output.stdout.is_empty());
}

fn run_stdin(directory: &Path, arguments: &[&str], input: &[u8]) -> Output {
    let mut arguments: Vec<&str> = arguments.to_vec();
    if !arguments
        .iter()
        .any(|argument| *argument == "--format" || argument.starts_with("--format="))
    {
        arguments.push("--format");
        arguments.push("human");
    }
    let mut child = command()
        .current_dir(directory)
        .env("PATH", test_path())
        .args(&arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let write = child
        .stdin
        .take()
        .expect("standard input was piped")
        .write_all(input);
    let output = child.wait_with_output().unwrap();
    if let Err(error) = write {
        assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe);
        assert_eq!(output.status.code(), Some(2), "{error}: {output:?}");
    }
    output
}

fn git_program() -> &'static str {
    if cfg!(unix) { "/usr/bin/git" } else { "git" }
}

fn git(directory: &Path, arguments: &[&str]) -> Vec<u8> {
    let output = common::isolated(git_program())
        .current_dir(directory)
        .args(arguments)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {:?}: {}",
        arguments,
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[cfg(unix)]
fn git_with_path(directory: &Path, arguments: &[&str], path: &std::ffi::OsStr) -> Vec<u8> {
    let output = common::isolated(git_program())
        .current_dir(directory)
        .args(arguments)
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {:?}: {}",
        arguments,
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

const NO_LANGUAGE: &str =
    "no built-in language for this file (see `ocomment languages`; use --language to force)";

fn repository() -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), &["init", "-q"]);
    let hooks = directory.path().join(".git/no-hooks");
    fs::create_dir(&hooks).unwrap();
    git(
        directory.path(),
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );
    git(
        directory.path(),
        &["config", "user.email", "test@example.test"],
    );
    git(directory.path(), &["config", "user.name", "OComment Test"]);
    git(directory.path(), &["config", "commit.gpgsign", "false"]);
    directory
}

fn tidy_preview_inputs() -> TempDir {
    let directory = tidy_repository();
    let root = directory.path();
    fs::write(root.join("other.rs"), b"let y = 1; // remove\n").unwrap();
    let sample = root.join("sample.rs");
    let mut broken = fs::read(sample).unwrap();
    broken.extend_from_slice(b"let broken = \"unclosed\n");
    fs::write(root.join("broken.rs"), broken).unwrap();
    directory
}

#[test]
fn tidy_dry_run_keeps_removal_findings_out_of_the_patch() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    let source = b"let x = 1; // remove\n";
    fs::write(&path, source).unwrap();
    for format in ["review", "human"] {
        let preview = run(
            directory.path(),
            &[
                "fix",
                "--dry-run",
                "--tidy",
                "--format",
                format,
                "sample.rs",
            ],
        );
        assert_eq!(preview.status.code(), Some(0));
        assert!(
            preview.stdout.is_empty(),
            "{}",
            String::from_utf8_lossy(&preview.stdout)
        );
        assert_eq!(fs::read(&path).unwrap(), source);
    }
}

#[test]
fn tidy_dry_run_counts_only_files_with_style_edits() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    let mixed = run(
        root,
        &["fix", "--tidy", "--dry-run", "sample.rs", "other.rs"],
    );
    assert_eq!(mixed.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(mixed.stderr).unwrap(),
        "Would rewrite comments in 1 file.\n"
    );
    let no_edits = run(root, &["fix", "--tidy", "--dry-run", "other.rs"]);
    assert_eq!(no_edits.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(no_edits.stderr).unwrap(),
        "Nothing to tidy in 1 file.\n"
    );
}

#[test]
fn tidy_preview_exit_status_follows_edits_in_every_format() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    let help = String::from_utf8(run(root, &["diff", "-h"]).stdout).unwrap();
    let (_, option) = help.split_once("--format <FORMAT>").unwrap();
    let (_, choices) = option.split_once("[possible values: ").unwrap();
    let (formats, _) = choices.split_once(']').unwrap();
    git(root, &["add", "sample.rs", "other.rs", "broken.rs"]);
    let index = git(root, &["write-tree"]);
    for format in formats.split(", ") {
        for (file, expected) in [("other.rs", 0), ("sample.rs", 1), ("broken.rs", 2)] {
            for source in [&[][..], &["--staged"]] {
                let target = [source, &["--format", format, file]].concat();
                let dry = run(
                    root,
                    &[&["fix", "--tidy", "--dry-run"][..], &target].concat(),
                );
                let preview = run(root, &[&["diff", "--tidy"][..], &target].concat());
                let case = format!("{format} {file} {source:?}");
                assert_eq!(dry.status.code(), Some(expected), "{case}");
                assert_eq!(preview.status.code(), Some(expected), "{case}");
                assert_eq!(preview.stdout, dry.stdout, "{case}");
                assert_eq!(preview.stderr, dry.stderr, "{case}");
            }
        }
    }
    assert_eq!(git(root, &["write-tree"]), index);
}

#[test]
fn diff_tidy_previews_only_the_edits_fix_tidy_writes() {
    let directory = tidy_repository();
    let root = directory.path();
    let path = root.join("sample.rs");
    let before = fs::read(&path).unwrap();
    let dry = run(root, &["fix", "--tidy", "--dry-run", "sample.rs"]);
    let preview = run(root, &["diff", "--tidy", "sample.rs"]);
    assert_eq!(
        preview.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    assert_eq!(preview.stdout, dry.stdout);
    assert_eq!(preview.stderr, dry.stderr);
    assert_eq!(fs::read(&path).unwrap(), before);
    let patch = String::from_utf8(preview.stdout).unwrap();
    assert!(patch.contains("+// NOTE: A second sentence.\n"));
    assert!(patch.contains(" let x = 1; // NOTE: beside the code\n"));
    let full = run(root, &["diff", "sample.rs"]);
    assert!(
        String::from_utf8(full.stdout)
            .unwrap()
            .contains("-let x = 1; // NOTE: beside the code\n")
    );
    let applied = run(root, &["fix", "--tidy", "sample.rs"]);
    assert_eq!(applied.status.code(), Some(1));
    let again = run(root, &["diff", "--tidy", "sample.rs"]);
    assert!(again.status.success());
    assert!(again.stdout.is_empty());
}

#[test]
fn diff_tidy_uses_the_buffer_instead_of_the_named_file() {
    let directory = tidy_repository();
    let root = directory.path();
    let path = root.join("sample.rs");
    let source = fs::read(&path).unwrap();
    fs::write(&path, b"let untouched = 1;\n").unwrap();
    let preview = run_stdin(
        root,
        &["diff", "--tidy", "--stdin-filename", "sample.rs", "-q", "-"],
        &source,
    );
    assert_eq!(
        preview.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    assert!(preview.stderr.is_empty());
    let patch = String::from_utf8(preview.stdout).unwrap();
    assert!(patch.starts_with("--- a/<stdin>\n"));
    assert!(patch.contains("+// NOTE: A second sentence.\n"));
    assert!(patch.contains(" let x = 1; // NOTE: beside the code\n"));
    assert_eq!(fs::read(path).unwrap(), b"let untouched = 1;\n");
}

#[test]
fn diff_tidy_reads_the_index_and_leaves_both_copies_untouched() {
    let directory = tidy_repository();
    let root = directory.path();
    let path = root.join("sample.rs");
    let staged = fs::read(&path).unwrap();
    git(root, &["add", "sample.rs"]);
    let working = b"let untouched = 1;\n";
    fs::write(&path, working).unwrap();
    let preview = run(root, &["diff", "--tidy", "--staged", "sample.rs"]);
    assert_eq!(
        preview.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let dry = run(
        root,
        &["fix", "--tidy", "--dry-run", "--staged", "sample.rs"],
    );
    assert_eq!(dry.stdout, preview.stdout);
    assert!(
        String::from_utf8(preview.stdout)
            .unwrap()
            .contains("+// NOTE: A second sentence.\n")
    );
    assert_eq!(git(root, &["show", ":sample.rs"]), staged);
    assert_eq!(fs::read(path).unwrap(), working);
}

#[test]
fn diff_tidy_leaves_check_and_scan_unchanged() {
    let directory = tempfile::tempdir().unwrap();
    for command in ["diff", "check", "scan"] {
        let help = run(directory.path(), &[command, "--help"]);
        assert_eq!(
            String::from_utf8(help.stdout).unwrap().contains("--tidy"),
            command == "diff"
        );
        if command != "diff" {
            let rejected = run(directory.path(), &[command, "--tidy"]);
            assert_eq!(rejected.status.code(), Some(2));
        }
    }
}

#[test]
fn tidy_previews_offer_no_removal_commands_to_agents() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    for args in [&["diff", "--tidy"][..], &["fix", "--dry-run", "--tidy"]] {
        let mixed = run(root, &[args, &["--format", "agent", "sample.rs"]].concat());
        assert_eq!(mixed.status.code(), Some(1));
        let plan = String::from_utf8(mixed.stdout).unwrap();
        assert!(plan.lines().any(|line| line.starts_with("TIDY ")), "{plan}");
        assert!(
            !plan
                .lines()
                .any(|line| line.starts_with("REMOVE-ALL ") || line.starts_with("DECIDE ")),
            "{plan}"
        );
        let none = run(root, &[args, &["--format", "agent", "other.rs"]].concat());
        assert!(none.status.success());
        assert!(none.stdout.is_empty());
    }
}

#[test]
fn diff_tidy_rejects_style_results_for_the_removal_action() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    for (file, status) in [("other.rs", 0), ("sample.rs", 1)] {
        for (format, upload) in [("github", "false"), ("sarif", "true")] {
            let summary = root.join("counts.json");
            let action = [
                ("OCOMMENT_BIN", binary()),
                ("INPUT_COMMAND", "diff"),
                ("INPUT_UPLOAD_SARIF", upload),
            ];
            let mut preview = command();
            preview
                .current_dir(root)
                .env("GITHUB_ACTIONS", "true")
                .envs(action)
                .args(["diff", file, "--format", format, "--tidy"]);
            if format == "sarif" {
                preview.arg("--summary").arg(&summary);
            }
            let result = preview.output().unwrap();
            assert_eq!(result.status.code(), Some(2), "{file} {format}");
            assert!(result.stdout.is_empty());
            assert!(!summary.exists());
            let message = String::from_utf8(result.stderr).unwrap();
            assert!(
                message.contains("--tidy") && message.contains("action"),
                "{message}"
            );

            for (key, value) in action {
                let direct = preview.env_remove(key).output().unwrap();
                assert_eq!(direct.status.code(), Some(status), "{file} {format} {key}");
                if format == "sarif" {
                    let sarif: serde_json::Value = serde_json::from_slice(&direct.stdout).unwrap();
                    assert!(sarif["runs"].is_array());
                    fs::remove_file(&summary).unwrap();
                }
                preview.env(key, value);
            }
        }
    }
}

#[test]
fn sarif_tidy_previews_offer_only_planned_fixes() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    for (file, status) in [("sample.rs", 1), ("broken.rs", 2)] {
        let result = run(root, &["diff", "--tidy", "--format", "sarif", file]);
        assert_eq!(result.status.code(), Some(status));
        let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        let results = report["runs"][0]["results"].as_array().unwrap();
        assert_eq!(results.len(), 1, "{file}");
        let result = &results[0];
        if status == 2 {
            assert_eq!(result["ruleId"], "unterminated-string");
            assert!(result.get("fixes").is_none());
        } else {
            let fix = &result["fixes"][0]["artifactChanges"][0]["replacements"][0];
            assert_eq!(
                fix["insertedContent"]["text"],
                "// NOTE: A first sentence wrapped to a column.\n// NOTE: A second sentence."
            );
        }
    }
}

#[test]
fn github_tidy_previews_annotate_only_planned_edits() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    for (file, status, message) in [
        ("sample.rs", 1, "reflowed comment paragraph"),
        ("broken.rs", 2, "unterminated-string"),
    ] {
        let result = run(root, &["diff", "--tidy", "--format", "github", file]);
        assert_eq!(result.status.code(), Some(status));
        let annotations = String::from_utf8(result.stdout).unwrap();
        assert!(annotations.contains(message), "{annotations}");
        assert_eq!(annotations.lines().count(), 1, "{annotations}");
    }
}

#[test]
fn tidy_preview_advice_matches_the_edits_and_keeps_the_scan_report() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    let mixed = run(root, &["diff", "--tidy", "--format", "json", "sample.rs"]);
    assert_eq!(mixed.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&mixed.stdout).unwrap();
    let file = &report["files"][0];
    assert!(
        file["report"]["comments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|comment| comment["disposition"]["action"] == "remove")
    );
    let choices = report["decisions"].as_array().unwrap();
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0]["decision"], "wrap");
    assert_eq!(choices[0]["findings"][0]["span"], file["edits"][0]["span"]);
    let broken = run(root, &["diff", "--tidy", "--format", "json", "broken.rs"]);
    assert_eq!(broken.status.code(), Some(2));
    let report: serde_json::Value = serde_json::from_slice(&broken.stdout).unwrap();
    assert!(report.get("decisions").is_none());
    let broken = run(root, &["diff", "--tidy", "--format", "agent", "broken.rs"]);
    assert_eq!(broken.status.code(), Some(2));
    let plan = String::from_utf8(broken.stdout).unwrap();
    assert!(plan.lines().any(|line| line.starts_with("BROKEN ")));
    assert!(!plan.lines().any(|line| line.starts_with("TIDY")));
}

#[test]
fn diff_help_distinguishes_reading_staged_files_from_writing_them() {
    let directory = tempfile::tempdir().unwrap();
    let help = run(directory.path(), &["diff", "--help"]);
    assert!(help.status.success());
    let text = String::from_utf8(help.stdout).unwrap();
    assert!(
        text.contains("Read staged files from the Git index"),
        "{text}"
    );
    assert!(text.contains("Preview only the style changes that `fix --tidy` would make"));
}

#[test]
fn style_preview_examples_match_the_json_dry_run() {
    let directory = tidy_preview_inputs();
    let preview = run(
        directory.path(),
        &[
            "fix",
            "--tidy",
            "--dry-run",
            "--format",
            "json",
            "sample.rs",
        ],
    );
    assert_eq!(preview.status.code(), Some(1));
    let actual: serde_json::Value = serde_json::from_slice(&preview.stdout).unwrap();
    let examples: Vec<serde_json::Value> = include_str!("../../../docs/reports.md")
        .replace("\r\n", "\n")
        .split("```json\n")
        .skip(1)
        .map(|block| serde_json::from_str(block.split_once("\n```").unwrap().0).unwrap())
        .collect();
    let decision = examples
        .iter()
        .find(|item| item["decision"] == "wrap")
        .unwrap();
    let runs = examples.iter().find_map(|item| item.get("runs")).unwrap();
    assert_eq!(decision, &actual["decisions"][0]);
    assert_eq!(runs, &actual["files"][0]["report"]["runs"]);
}

#[test]
fn tidy_preview_marks_shortened_advice_as_excerpts() {
    let directory = tidy_repository();
    let root = directory.path();
    let source = b"// NOTE: These words should stay together when shown as one sentence even if\n// NOTE: the following fragment extends far beyond the length of one display line.\n";
    fs::write(root.join("long.rs"), source).unwrap();
    let preview = |format| {
        let output = run(root, &["diff", "--tidy", "--format", format, "long.rs"]);
        assert_eq!(output.status.code(), Some(1));
        String::from_utf8(output.stdout).unwrap()
    };
    let patch = preview("human");
    let report: serde_json::Value = serde_json::from_str(&preview("json")).unwrap();
    let edit = &report["files"][0]["edits"][0];
    let decision = &report["decisions"][0];
    let finding = &decision["findings"][0];
    let replacement = edit["replacement"].as_str().unwrap();
    assert_eq!(edit["span"], finding["span"]);
    assert!(replacement.ends_with("one display line."));
    assert!(patch.contains(&format!("+{replacement}\n")));
    let excerpt = finding["new"][0].as_str().unwrap();
    assert!(excerpt.ends_with('…'));
    let agent = preview("agent");
    assert!(agent.contains(&format!("+ {excerpt}\n")));
    assert!(
        agent.contains("# The `-` and `+` lines show excerpts"),
        "{agent}"
    );
    let instruction = decision["instruction"].as_str().unwrap();
    assert!(agent.contains(&format!("TIDY {instruction}")));
    assert!(instruction.contains("excerpts only"), "{instruction}");
    assert!(instruction.contains("full patch"), "{instruction}");
    assert!(instruction.contains("`--format human`"), "{instruction}");
}

#[test]
fn tidy_preview_guidance_stays_within_the_selected_files() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    git(root, &["add", "sample.rs"]);
    for format in ["agent", "json"] {
        let preview = run(
            root,
            &[
                "diff",
                "--tidy",
                "--format",
                format,
                "--staged",
                "sample.rs",
            ],
        );
        assert_eq!(preview.status.code(), Some(1));
        let plan = String::from_utf8(preview.stdout).unwrap();
        assert!(plan.contains("sample.rs"), "{plan}");
        assert!(!plan.contains("ocomment fix --tidy"), "{plan}");
        assert!(
            !plan.lines().any(|line| line.starts_with("TIDY-ALL ")),
            "{plan}"
        );
    }
}

#[test]
fn quiet_tidy_previews_report_only_the_skipped_files_with_errors() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    fs::write(root.join("notes.unknownext"), b"text").unwrap();
    for args in [&["diff", "--tidy"][..], &["fix", "--dry-run", "--tidy"]] {
        for format in ["human", "review"] {
            let target = ["-q", "--format", format, "notes.unknownext", "missing.rs"];
            let preview = run(root, &[args, &target].concat());
            assert_eq!(preview.status.code(), Some(2));
            assert!(preview.stdout.is_empty());
            let errors = String::from_utf8(preview.stderr).unwrap();
            assert!(
                errors.contains("missing.rs: error: path does not exist"),
                "{args:?} {format}: {errors:?}"
            );
            assert_eq!(errors.lines().count(), 1, "{errors}");
        }
    }
}

#[test]
fn tidy_preview_keeps_parse_errors_out_of_unified_diffs() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    let patch = run(root, &["diff", "--tidy", "-q", "sample.rs"]);
    assert_eq!(patch.status.code(), Some(1));
    assert!(!patch.stdout.is_empty());
    for args in [&["diff", "--tidy"][..], &["fix", "--dry-run", "--tidy"]] {
        let mixed = run(root, &[args, &["-q", "sample.rs", "broken.rs"]].concat());
        assert_eq!(mixed.status.code(), Some(2));
        let diagnostic = String::from_utf8(mixed.stderr).unwrap();
        assert!(diagnostic.contains("broken.rs:"), "{diagnostic}");
        assert!(
            diagnostic.contains("error[unterminated-string]"),
            "{diagnostic}"
        );
        assert_eq!(mixed.stdout, patch.stdout);
    }
}

#[test]
fn tidy_preview_skips_removal_statistics_and_force_protected_advice() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    let source = format!("#!/usr/bin/env python3\n{}", "x = 1 # remove\n".repeat(12));
    fs::write(root.join("other.py"), source).unwrap();
    let preview = run(
        root,
        &["diff", "--tidy", "--policy", "all", "-v", "other.py"],
    );
    assert_eq!(preview.status.code(), Some(0));
    assert!(preview.stdout.is_empty());
    let report = String::from_utf8(preview.stderr).unwrap();
    assert!(report.contains("Nothing to tidy"), "{report}");
    for text in ["removable", "where they are", "--force-protected"] {
        assert!(!report.contains(text), "{report}");
    }
}

#[test]
fn tidy_preview_explains_named_skips_on_standard_error() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(root.join("notes.unknownext"), b"# notes\n").unwrap();
    let expected = format!("notes.unknownext: skipped: {NO_LANGUAGE}\nNothing to tidy.\n");
    for args in [&["diff", "--tidy"][..], &["fix", "--dry-run", "--tidy"]] {
        let preview = run(root, &[args, &["notes.unknownext"]].concat());
        assert!(preview.status.success());
        assert!(preview.stdout.is_empty());
        assert_eq!(String::from_utf8(preview.stderr).unwrap(), expected);
    }
}

#[test]
fn tidy_preview_keeps_diagnostics_when_forced_edits_are_available() {
    let directory = tidy_preview_inputs();
    let root = directory.path();
    let source = fs::read(root.join("broken.rs")).unwrap();
    for args in [&["diff", "--tidy"][..], &["fix", "--dry-run", "--tidy"]] {
        let preview = run(
            root,
            &[args, &["--force-invalid", "-q", "broken.rs"]].concat(),
        );
        assert_eq!(preview.status.code(), Some(2));
        let patch = String::from_utf8(preview.stdout).unwrap();
        assert!(patch.contains("+// NOTE: A second sentence."), "{patch}");
        assert!(!patch.contains("unterminated-string"), "{patch}");
        let diagnostic = String::from_utf8(preview.stderr).unwrap();
        assert!(
            diagnostic.contains("error[unterminated-string]"),
            "{diagnostic}"
        );
        assert_eq!(fs::read(root.join("broken.rs")).unwrap(), source);
    }
}

#[test]
fn fix_help_distinguishes_tidy_previews_from_writes() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["fix", "--help"]);
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        help.contains("With `--dry-run`, preview the same edits as `diff --tidy`."),
        "{help}"
    );
    assert!(
        help.contains("Removal candidates alone leave the preview status at 0."),
        "{help}"
    );
}

#[test]
fn diff_starts_a_replacement_before_the_first_blank_line_at_one() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("test.rs");
    for ending in ["\n", "\r\n"] {
        fs::write(&path, format!("// c{ending}{ending}")).unwrap();
        let result = run(directory.path(), &["diff", "--layout", "lines", "test.rs"]);
        assert_eq!(result.status.code(), Some(1));
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            format!(
                "--- a/test.rs\n+++ b/test.rs\n@@ -1,2 +1,2 @@\n-// c{ending} {ending}+{ending}"
            )
        );
    }
}

#[test]
fn compact_diff_retains_the_first_of_two_matching_blank_lines() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("test.rs");
    for ending in ["\n", "\r\n"] {
        let source = ["// c", "x", "", "// c", "", "// c", ""].join(ending);
        fs::write(&path, source).unwrap();
        let result = run(
            directory.path(),
            &["diff", "--layout", "compact", "test.rs"],
        );
        assert_eq!(result.status.code(), Some(1));
        let body = ["-// c", " x", " ", "-// c", "-", "-// c", ""].join(ending);
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            format!("--- a/test.rs\n+++ b/test.rs\n@@ -1,6 +1,2 @@\n{body}")
        );
    }
}

#[test]
fn check_diff_and_fix_follow_the_exit_contract() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    fs::write(&path, b"fn main() { // remove\r\n}\r\n").unwrap();

    let checked = run(directory.path(), &["check", "sample.rs"]);
    assert_eq!(checked.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&checked.stdout).contains("removable"));

    let diff = run(directory.path(), &["diff", "sample.rs"]);
    assert_eq!(diff.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&diff.stdout).contains("--- a/sample.rs"));

    let fixed = run(directory.path(), &["fix", "sample.rs"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(fs::read(&path).unwrap(), b"fn main() { \r\n}\r\n");
    assert_eq!(
        run(directory.path(), &["check", "sample.rs"]).status.code(),
        Some(0)
    );
}

#[test]
#[cfg(unix)]
fn a_repository_named_by_the_callers_environment_is_left_alone() {
    let sentinel = tempfile::tempdir().unwrap();
    git(sentinel.path(), &["init", "-q"]);
    let config = sentinel.path().join(".git/config");
    let before = fs::read(&config).unwrap();

    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_tidy_and_a_staged_write_both_exit_one"])
        .env("GIT_DIR", sentinel.path().join(".git"))
        .env("GIT_WORK_TREE", sentinel.path())
        .env("GIT_INDEX_FILE", sentinel.path().join(".git/index"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("1 passed"), "{stdout}");
    assert_eq!(fs::read(&config).unwrap(), before);
}

fn tidy_repository() -> TempDir {
    let directory = repository();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[policy]\nmode = \"conservative\"\n\n[policy.allow]\ntags = [\"NOTE\"]\ntrailing = false\n\n[style]\nwrap = \"sentence\"\n",
    )
    .unwrap();
    let path = directory.path().join("sample.rs");
    let source = b"// NOTE: A first sentence wrapped to a\n// NOTE: column. A second sentence.\nlet x = 1; // NOTE: beside the code\n";
    fs::write(path, source).unwrap();
    directory
}

#[test]
fn a_tidy_and_a_staged_write_both_exit_one() {
    let directory = tidy_repository();
    let path = directory.path().join("sample.rs");

    let tidied = run(directory.path(), &["fix", "--tidy", "sample.rs"]);
    assert_eq!(
        tidied.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&tidied.stderr)
    );
    let after = fs::read(&path).unwrap();
    assert_eq!(
        after,
        b"// NOTE: A first sentence wrapped to a column.\n// NOTE: A second sentence.\nlet x = 1; // NOTE: beside the code\n"
    );

    let again = run(directory.path(), &["fix", "--tidy", "sample.rs"]);
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(fs::read(&path).unwrap(), after);

    git(directory.path(), &["add", "."]);
    let staged = run(directory.path(), &["fix", "--staged", "--index-only"]);
    assert_eq!(
        staged.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&staged.stderr)
    );
    assert_eq!(
        git(directory.path(), &["show", ":sample.rs"]),
        b"// NOTE: A first sentence wrapped to a column.\n// NOTE: A second sentence.\nlet x = 1; \n"
    );
}

#[cfg(unix)]
#[test]
fn diff_is_byte_preserving_and_git_applies_quoted_non_utf8_paths() {
    let directory = repository();
    let original = b"let raw = b\"\xff\"; // remove me\n";
    let Some(name) = write_non_utf8_file(directory.path(), b"odd\n\xfe.rs", original) else {
        return;
    };
    let path = directory.path().join(&name);

    let output = command()
        .current_dir(directory.path())
        .env("PATH", test_path())
        .arg("diff")
        .arg(&name)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stdout.contains(&0xff),
        "the invalid source byte was replaced in the patch: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        output
            .stdout
            .windows(b"\"a/odd\\n\\376.rs\"".len())
            .any(|window| window == b"\"a/odd\\n\\376.rs\""),
        "the path was not Git C-quoted: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );

    let mut apply = common::isolated(git_program())
        .current_dir(directory.path())
        .args(["apply", "--whitespace=nowarn", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    apply
        .stdin
        .take()
        .unwrap()
        .write_all(&output.stdout)
        .unwrap();
    let applied = apply.wait_with_output().unwrap();
    assert!(
        applied.status.success(),
        "git apply failed: {}\npatch: {:?}",
        String::from_utf8_lossy(&applied.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(fs::read(path).unwrap(), b"let raw = b\"\xff\"; \n");
}

#[test]
fn a_toml_lock_file_is_scanned_under_its_reserved_name() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Cargo.lock");
    fs::write(&path, b"# generated\nname = \"# opaque\" # remove\n").unwrap();

    let scanned = run(
        directory.path(),
        &[
            "scan",
            "Cargo.lock",
            "--format",
            "json",
            "--include-generated",
        ],
    );
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "toml");
    assert_eq!(report["comments"].as_array().unwrap().len(), 2);

    let fixed = run(
        directory.path(),
        &["fix", "Cargo.lock", "--include-generated"],
    );
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(fs::read(&path).unwrap(), b"\nname = \"# opaque\" \n");
}

#[test]
fn mise_lockfiles_are_generated_inputs() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("mise.lock");
    let source = b"# Tool-owned note.\nversion = 1\n";
    fs::write(&path, source).unwrap();

    let checked = run(
        directory.path(),
        &["check", "--deny-skipped", "--format", "json", "mise.lock"],
    );
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&checked.stdout).unwrap();
    assert_eq!(report["files"], serde_json::json!([]));
    assert_eq!(fs::read(&path).unwrap(), source);

    let scanned = run(
        directory.path(),
        &[
            "scan",
            "--include-generated",
            "--language",
            "toml",
            "--format",
            "json",
            "mise.lock",
        ],
    );
    assert!(
        scanned.status.success(),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    assert_eq!(report["files"].as_array().unwrap().len(), 1);
}

#[test]
fn summaries_count_denied_skips_only_for_requested_coverage_checks() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("mise.lock"), b"version = 1\n").unwrap();
    for (selection, denied, code) in [
        (None, None, 0),
        (Some("--deny-skipped"), Some(0), 0),
        (Some("--deny-skipped=generated-file"), Some(1), 1),
    ] {
        let mut args = vec!["check", "mise.lock", "--summary", "counts.json"];
        args.extend(selection);
        let output = run(root, &args);
        assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
        let summary: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("counts.json")).unwrap()).unwrap();
        assert_eq!(summary["skipped_files"], 1);
        assert_eq!(summary["removable_comments"], 0);
        assert_eq!(
            summary
                .get("denied_skips")
                .and_then(serde_json::Value::as_u64),
            denied,
            "{args:?}: {summary}"
        );
    }
}

#[test]
fn staged_summaries_count_denied_skips_from_the_index() {
    let directory = repository();
    let root = directory.path();
    let staged = b"// Code generated by a tool. DO NOT EDIT.\n";
    let path = root.join("sample.rs");
    fs::write(&path, staged).unwrap();
    git(root, &["add", "sample.rs"]);
    fs::write(&path, b"fn clean() {}\n").unwrap();
    let output = run(
        root,
        &[
            "check",
            "--staged",
            "--deny-skipped=generated-file",
            "--summary",
            "counts.json",
        ],
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let counts = fs::read(root.join("counts.json")).expect("staged summary");
    let summary: serde_json::Value = serde_json::from_slice(&counts).unwrap();
    assert_eq!(summary["denied_skips"], 1);
    assert_eq!(summary["files_scanned"], 0);
    assert_eq!(git(root, &["show", ":sample.rs"]), staged);
    assert_eq!(fs::read(path).unwrap(), b"fn clean() {}\n");
}

#[test]
fn generated_skips_can_fail_a_staged_check_or_fix_without_writing() {
    let directory = repository();
    let root = directory.path();
    let staged = b"// Code generated by a tool. DO NOT EDIT.\nfn a() { /* staged */ }\n";
    let working = b"fn a() { /* unstaged */ }\n";
    let path = root.join("sample.rs");
    fs::write(&path, staged).unwrap();
    git(root, &["add", "sample.rs"]);
    fs::write(&path, working).unwrap();

    for command in ["check", "fix"] {
        let output = run(
            root,
            &[
                command,
                "--staged",
                "--deny-skipped=generated-file",
                "sample.rs",
            ],
        );
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let notes = String::from_utf8(output.stderr).unwrap();
        assert!(
            notes.contains("sample.rs")
                && notes.contains("--deny-skipped")
                && notes.contains("ocomment check --include-generated --staged")
                && !notes.contains("teach the language"),
            "{notes}"
        );
        assert_eq!(git(root, &["show", ":sample.rs"]), staged);
        assert_eq!(fs::read(&path).unwrap(), working);
    }
}

#[test]
fn review_marks_denied_generated_skips_as_incomplete() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("mise.lock"), b"version = 1\n").unwrap();
    git(root, &["add", "mise.lock"]);
    for command in ["check", "fix"] {
        for staged in [false, true] {
            let mut args = vec![
                command,
                "--deny-skipped=generated-file",
                "--format",
                "review",
                "mise.lock",
            ];
            if staged {
                args.push("--staged");
            }
            let output = run(root, &args);
            assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
            let text = String::from_utf8(output.stdout).unwrap();
            assert!(!text.contains("  OK  "), "{args:?}: {text}");
            assert!(text.contains("INCOMPLETE"), "{args:?}: {text}");
        }
    }
}

#[test]
fn generated_skips_use_the_selected_reasons_on_disk_and_in_coverage() {
    let directory = repository();
    let root = directory.path();
    let source = b"version = 1\n";
    fs::write(root.join("mise.lock"), source).unwrap();
    for command in ["check", "coverage"] {
        for (flags, expected) in [
            (&["--deny-skipped"][..], 0),
            (&["--deny-skipped=unknown-language,generated-file"], 1),
            (
                &[
                    "--deny-skipped=generated-file",
                    "--include-generated",
                    "--language",
                    "toml",
                ],
                0,
            ),
        ] {
            let mut args = vec![command];
            args.extend_from_slice(flags);
            args.push("mise.lock");
            let output = run(root, &args);
            assert_eq!(output.status.code(), Some(expected), "{args:?}: {output:?}");
            if expected == 1 {
                let notes = String::from_utf8(output.stderr).unwrap();
                assert!(
                    notes.contains("mise.lock")
                        && notes.contains("--deny-skipped")
                        && notes.contains("ocomment check --include-generated")
                        && !notes.contains("teach the language"),
                    "{notes}"
                );
            }
        }
    }
    assert_eq!(fs::read(root.join("mise.lock")).unwrap(), source);
}

#[test]
fn staged_generated_lockfiles_preserve_index_and_working_tree() {
    let directory = repository();
    let source = b"# Tool-owned note.\nversion = 1\n";
    for name in ["Cargo.lock", "mise.lock"] {
        fs::write(directory.path().join(name), source).unwrap();
        git(directory.path(), &["add", name]);
    }
    let fixed = run(
        directory.path(),
        &[
            "fix",
            "--tidy",
            "--staged",
            "--deny-skipped",
            "--format",
            "json",
            "Cargo.lock",
            "mise.lock",
        ],
    );
    assert!(
        fixed.status.success(),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&fixed.stdout).unwrap();
    assert_eq!(report["files"], serde_json::json!([]));
    for name in ["Cargo.lock", "mise.lock"] {
        assert_eq!(fs::read(directory.path().join(name)).unwrap(), source);
        assert_eq!(
            git(directory.path(), &["show", &format!(":{name}")]),
            source
        );
    }

    let scanned = run(
        directory.path(),
        &[
            "scan",
            "--staged",
            "--include-generated",
            "--language",
            "toml",
            "--format",
            "json",
            "mise.lock",
        ],
    );
    assert!(
        scanned.status.success(),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    assert_eq!(report["files"].as_array().unwrap().len(), 1);

    fs::write(
        directory.path().join("notes.unknownext"),
        b"# Ordinary notes\n",
    )
    .unwrap();
    git(directory.path(), &["add", "notes.unknownext"]);
    let checked = run(
        directory.path(),
        &["check", "--staged", "--deny-skipped", "notes.unknownext"],
    );
    assert_eq!(checked.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&checked.stdout).contains(NO_LANGUAGE));
}

#[test]
fn staged_summary_locations_follow_applied_edits() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[style]\nwrap = \"sentence\"\n",
    )
    .unwrap();
    let path = root.join("api.rs");
    let staged = format!(
        "/// Read input. Return it.\npub fn read() {{}}\n/// Short summary. {}\npub fn other() {{}}\n",
        "x".repeat(186)
    );
    fs::write(&path, &staged).unwrap();
    git(root, &["add", "api.rs"]);
    let working = format!("{staged}pub fn local() {{}}\n");
    fs::write(&path, &working).unwrap();
    for (command, line) in [("check", 3), ("fix", 4)] {
        let output = run(root, &[command, "--staged", "--format", "human", "api.rs"]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            text.contains(&format!("api.rs:{line}:1: warning[rust-summary]")),
            "{text}"
        );
    }
    let written = staged.replace("input. Return", "input.\n/// Return");
    assert_eq!(git(root, &["show", ":api.rs"]), written.as_bytes());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("{written}pub fn local() {{}}\n")
    );
}

#[test]
fn staged_summary_warnings_only_cover_added_lines() {
    let directory = repository();
    let root = directory.path();
    let path = root.join("api.rs");
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[style]\nwrap = \"sentence\"\n",
    )
    .unwrap();
    let first = format!("/// Short summary. {}\n", "x".repeat(186));
    fs::write(&path, format!("{first}pub fn first() {{}}\n")).unwrap();
    git(root, &["add", "api.rs"]);
    git(root, &["commit", "-qm", "base"]);
    for (summary, code) in [(first.clone(), 0), (first.replace("Short", "Other"), 1)] {
        let staged = format!("{summary}pub fn edited() {{}}\n");
        fs::write(&path, &staged).unwrap();
        git(root, &["add", "api.rs"]);
        for args in [
            &["check", "--staged", "--format", "agent"][..],
            &["fix", "--staged", "--tidy", "--format", "agent"],
        ] {
            let output = run(root, args);
            assert_eq!(output.status.code(), Some(code), "{output:?}");
            let text = String::from_utf8_lossy(&output.stdout);
            assert_eq!(text.contains("DECIDE "), code == 1, "{text}");
            assert_eq!(git(root, &["show", ":api.rs"]), staged.as_bytes());
            assert_eq!(fs::read(&path).unwrap(), staged.as_bytes());
        }
    }
}

#[test]
fn staged_generated_headers_use_index_bytes() {
    let generated = b"// Code generated by the test tool. DO NOT EDIT.\nlet n = 1; // note\n";
    let authored = b"let n = 1; // authored note\n";
    for (staged, working, scanned_files) in [
        (generated.as_slice(), authored.as_slice(), 0),
        (authored.as_slice(), generated.as_slice(), 1),
    ] {
        let directory = repository();
        let path = directory.path().join("api.rs");
        fs::write(&path, staged).unwrap();
        git(directory.path(), &["add", "api.rs"]);
        fs::write(&path, working).unwrap();
        let scanned = run(
            directory.path(),
            &["scan", "--staged", "--format", "json", "api.rs"],
        );
        assert!(
            scanned.status.success(),
            "{}",
            String::from_utf8_lossy(&scanned.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
        assert_eq!(report["files"].as_array().unwrap().len(), scanned_files);
        assert_eq!(fs::read(&path).unwrap(), working);
        assert_eq!(git(directory.path(), &["show", ":api.rs"]), staged);
    }
}

#[test]
fn a_yaml_configuration_is_scanned_under_its_reserved_name() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(".clang-format");
    fs::write(
        &path,
        b"# yamllint disable-line rule:line-length\nColumnLimit: 100 # remove\n",
    )
    .unwrap();

    let scanned = run(
        directory.path(),
        &["scan", ".clang-format", "--format", "json"],
    );
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "yaml");
    assert_eq!(report["comments"].as_array().unwrap().len(), 2);

    let fixed = run(directory.path(), &["fix", ".clang-format"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"# yamllint disable-line rule:line-length\nColumnLimit: 100 \n"
    );
}

#[test]
fn a_lua_script_is_scanned_from_its_shebang_alone() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("hook");
    fs::write(
        &path,
        b"#!/usr/bin/env lua\nprint(\"-- opaque\") -- remove\n",
    )
    .unwrap();

    let scanned = run(directory.path(), &["scan", "hook", "--format", "json"]);
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "lua");
    assert_eq!(report["comments"].as_array().unwrap().len(), 2);

    let fixed = run(directory.path(), &["fix", "hook"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"#!/usr/bin/env lua\nprint(\"-- opaque\") \n"
    );
}

#[test]
fn a_php_template_is_scanned_only_inside_its_tags() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("page.phtml");
    fs::write(
        &path,
        b"<!-- inline html -->\n<?php // remove\necho \"# opaque\";\n?>\n",
    )
    .unwrap();

    let scanned = run(
        directory.path(),
        &["scan", "page.phtml", "--format", "json"],
    );
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "php");
    assert_eq!(report["comments"].as_array().unwrap().len(), 1);

    let fixed = run(directory.path(), &["fix", "page.phtml"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"<!-- inline html -->\n<?php \necho \"# opaque\";\n?>\n"
    );
}

#[test]
fn a_zig_file_keeps_its_fmt_directive_and_its_multiline_string() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("main.zig");
    fs::write(
        &path,
        b"// zig fmt: off\nconst text =\n    \\\\a // not a comment\n;\nconst n: u32 = 1; // remove\n",
    )
    .unwrap();

    let scanned = run(directory.path(), &["scan", "main.zig", "--format", "json"]);
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "zig");
    assert_eq!(report["comments"].as_array().unwrap().len(), 2);
    assert_eq!(report["comments"][0]["kind"], "directive");
    assert_eq!(report["comments"][0]["disposition"]["action"], "keep");
    assert_eq!(report["comments"][1]["disposition"]["action"], "remove");

    let fixed = run(directory.path(), &["fix", "main.zig"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"// zig fmt: off\nconst text =\n    \\\\a // not a comment\n;\nconst n: u32 = 1; \n"
    );
}

#[test]
fn a_dart_file_keeps_its_format_directive_and_nests_its_block_comment() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("main.dart");
    fs::write(
        &path,
        b"// dart format off\nvar greeting = 'hi ${'there' /* who */}'; // remove\n/* outer /* inner */ still outer */\n",
    )
    .unwrap();

    let scanned = run(directory.path(), &["scan", "main.dart", "--format", "json"]);
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "dart");
    assert_eq!(report["comments"].as_array().unwrap().len(), 4);
    assert_eq!(report["comments"][0]["kind"], "directive");
    assert_eq!(report["comments"][0]["disposition"]["action"], "keep");
    assert_eq!(report["comments"][1]["span"]["start"], 48);
    assert_eq!(report["comments"][1]["span"]["end"], 57);
    assert_eq!(report["comments"][3]["span"]["start"], 71);
    assert_eq!(report["comments"][3]["span"]["end"], 106);

    let fixed = run(directory.path(), &["fix", "main.dart"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"// dart format off\nvar greeting = 'hi ${'there' }'; \n\n"
    );
}

#[test]
fn a_swift_file_keeps_its_tools_version_and_hides_a_slash_pair_in_a_regex() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Package.swift");
    fs::write(
        &path,
        b"// swift-tools-version:5.9\nlet url = #/https://x/#  // remove\nlet greeting = \"hi \\( \"there\" /* who */ )\" // remove\n/* outer /* inner */ still outer */\n",
    )
    .unwrap();

    let scanned = run(
        directory.path(),
        &["scan", "Package.swift", "--format", "json"],
    );
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "swift");
    assert_eq!(report["comments"].as_array().unwrap().len(), 5);
    assert_eq!(report["comments"][0]["kind"], "load-bearing");
    assert_eq!(report["comments"][0]["disposition"]["action"], "keep");
    assert_eq!(report["comments"][1]["span"]["start"], 52);
    assert_eq!(report["comments"][2]["span"]["start"], 92);
    assert_eq!(report["comments"][2]["span"]["end"], 101);
    assert_eq!(report["comments"][4]["span"]["start"], 115);
    assert_eq!(report["comments"][4]["span"]["end"], 150);

    let fixed = run(directory.path(), &["fix", "Package.swift"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"// swift-tools-version:5.9\nlet url = #/https://x/#  \nlet greeting = \"hi \\( \"there\"  )\" \n\n"
    );

    let stripped = run(
        directory.path(),
        &["fix", "Package.swift", "--policy", "all"],
    );
    assert_eq!(
        stripped.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&stripped.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"// swift-tools-version:5.9\nlet url = #/https://x/#  \nlet greeting = \"hi \\( \"there\"  )\" \n\n",
        "--policy all took the line SwiftPM reads before it reads the manifest"
    );
    assert!(
        String::from_utf8_lossy(&stripped.stderr)
            .contains("1 load-bearing comment kept; add --force-protected to remove it."),
        "--policy all kept the line without saying so:\n{}",
        String::from_utf8_lossy(&stripped.stderr)
    );
}

#[test]
fn a_csharp_file_keeps_its_generated_marker_and_its_directive_lines() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Program.cs");
    fs::write(
        &path,
        b"// <auto-generated/>\n#region Helpers // not a comment\nvar path = @\"C:\\dir // no\";\nvar text = $\"{path.Length:D4 // no} tail\"; // remove\n/* outer /* inner */ // remove\n#endregion // remove\n",
    )
    .unwrap();

    let scanned = run(
        directory.path(),
        &[
            "scan",
            "Program.cs",
            "--format",
            "json",
            "--include-generated",
        ],
    );
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "csharp");
    assert_eq!(report["comments"].as_array().unwrap().len(), 5);
    assert_eq!(report["comments"][0]["kind"], "directive");
    assert_eq!(report["comments"][0]["disposition"]["action"], "keep");
    assert_eq!(report["comments"][1]["span"]["start"], 125);
    assert_eq!(report["comments"][2]["kind"], "block");
    assert_eq!(report["comments"][2]["span"]["start"], 135);
    assert_eq!(report["comments"][2]["span"]["end"], 155);
    assert_eq!(report["comments"][4]["span"]["start"], 177);
    assert_eq!(report["comments"][4]["span"]["end"], 186);

    let fixed = run(
        directory.path(),
        &["fix", "Program.cs", "--include-generated"],
    );
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"// <auto-generated/>\n#region Helpers // not a comment\nvar path = @\"C:\\dir // no\";\nvar text = $\"{path.Length:D4 // no} tail\"; \n \n#endregion \n"
    );
}

#[test]
fn an_r_file_keeps_its_lint_directive_and_its_raw_string() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("analysis.R");
    fs::write(
        &path,
        b"#' Add two numbers.\n#' @export\nadd <- function(a, b) a + b  # nolint\npattern <- r\"(\\d+ # not a comment)\"\ntotal <- 1 # remove\n",
    )
    .unwrap();

    let scanned = run(
        directory.path(),
        &["scan", "analysis.R", "--format", "json"],
    );
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "r");
    assert_eq!(report["comments"].as_array().unwrap().len(), 4);
    assert_eq!(report["comments"][0]["kind"], "doc-line");
    assert_eq!(report["comments"][2]["kind"], "directive");
    assert_eq!(report["comments"][2]["disposition"]["action"], "keep");
    assert_eq!(report["comments"][3]["disposition"]["action"], "remove");

    let fixed = run(directory.path(), &["fix", "analysis.R"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"#' Add two numbers.\n#' @export\nadd <- function(a, b) a + b  # nolint\npattern <- r\"(\\d+ # not a comment)\"\ntotal <- 1 \n"
    );
}

#[test]
fn a_gemfile_is_scanned_as_ruby_by_its_name_alone() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Gemfile");
    fs::write(
        &path,
        b"# frozen_string_literal: true\nsource '# opaque' # remove\n=begin\nnotes\n=end\n",
    )
    .unwrap();

    let scanned = run(directory.path(), &["scan", "Gemfile", "--format", "json"]);
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "ruby");
    assert_eq!(report["comments"].as_array().unwrap().len(), 3);
    assert_eq!(report["comments"][0]["kind"], "load-bearing");
    assert_eq!(report["comments"][0]["disposition"]["action"], "keep");

    let fixed = run(directory.path(), &["fix", "Gemfile"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"# frozen_string_literal: true\nsource '# opaque' \n\n\n\n"
    );
}

#[test]
fn a_heredoc_in_a_fence_under_a_list_item_is_fixed_in_place() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("steps.md");
    fs::write(
        &path,
        b"1. Step:\n\n   ```sh\n   cat <<'EOF'\n   # heredoc text\n   EOF\n   echo done # remove\n   ```\n",
    )
    .unwrap();

    let fixed = run(directory.path(), &["fix", "steps.md"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"1. Step:\n\n   ```sh\n   cat <<'EOF'\n   # heredoc text\n   EOF\n   echo done \n   ```\n"
    );
}

#[test]
fn invalid_input_returns_two_and_fix_is_non_destructive() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("broken.c");
    let original = b"int x; /* unterminated";
    fs::write(&path, original).unwrap();
    let output = run(directory.path(), &["fix", "broken.c"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn force_invalid_applies_known_spans_but_keeps_error_exit() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("broken.c");
    fs::write(&path, b"int x; // remove\n\"unterminated").unwrap();
    let output = run(directory.path(), &["fix", "broken.c", "--force-invalid"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(path).unwrap(), b"int x; \n\"unterminated");
}

#[test]
fn json_and_jsonl_are_machine_readable() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("x.py"), b"x = 1 # remove\n").unwrap();
    let json = run(directory.path(), &["scan", "x.py", "--format", "json"]);
    assert_eq!(json.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(value["files"][0]["language"], "python");
    let jsonl = run(directory.path(), &["scan", "x.py", "--format", "jsonl"]);
    assert_eq!(
        jsonl
            .stdout
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .count(),
        1
    );
}

#[test]
fn strict_configuration_suggests_unknown_keys() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\npolciy = \"safe\"\n",
    )
    .unwrap();
    let output = run(directory.path(), &["config", "show"]);
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("unknown field"));
    assert!(error.contains("policy"));
}

#[test]
fn explicit_config_replaces_discovery_and_roots_its_own_globs() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"this project configuration must not be parsed\n",
    )
    .unwrap();
    let xdg = directory.path().join("xdg/ocomment");
    fs::create_dir_all(&xdg).unwrap();
    fs::write(
        xdg.join("config.toml"),
        b"this user configuration must not be parsed\n",
    )
    .unwrap();
    let explicit = directory.path().join("configuration");
    fs::create_dir(&explicit).unwrap();
    fs::write(
        explicit.join("only.toml"),
        b"version = 1\n[[overrides]]\npaths = [\"source.odd\"]\nlanguage = \"rust\"\n",
    )
    .unwrap();
    fs::write(
        explicit.join("source.odd"),
        b"let value = 1; // remove me\n",
    )
    .unwrap();

    let output = command()
        .current_dir(directory.path())
        .env("PATH", test_path())
        .env("XDG_CONFIG_HOME", directory.path().join("xdg"))
        .args([
            "check",
            "--config",
            "configuration/only.toml",
            "configuration/source.odd",
            "--format",
            "human",
        ])
        .output()
        .unwrap();

    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("removable line comment"),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn path_language_override_uses_its_language_policy_and_cli_stays_final() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n[languages.rust]\npolicy = \"all\"\n\
          [[overrides]]\npaths = [\"*.odd\"]\nlanguage = \"rust\"\npolicy = \"safe\"\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("source.odd"),
        b"let value = 1; // rustfmt::skip\n",
    )
    .unwrap();

    let safe = run(directory.path(), &["check", "source.odd"]);
    assert_eq!(safe.status.code(), Some(0));
    assert!(
        safe.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&safe.stdout)
    );

    let all = run(
        directory.path(),
        &["check", "--policy", "all", "source.odd"],
    );
    assert_eq!(all.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&all.stdout).contains("removable directive comment"),
        "{}",
        String::from_utf8_lossy(&all.stdout)
    );
}

#[test]
fn shell_exclusions_still_cover_build_files_that_used_the_shell_scanner() {
    let directory = repository();
    let root = directory.path();
    let config = root.join(".ocomment.toml");
    fs::write(&config, "version = 1\n[languages.shell]\nenabled = false\n").unwrap();
    let former = ["Dockerfile", "Containerfile", "Makefile", "GNUmakefile"];
    let source = b"# remove\n";
    for name in former {
        fs::write(root.join(name), source).unwrap();
        git(root, &["add", "--", name]);
    }
    let staged = run(root, &["fix", "--staged", "--index-only"]);
    for name in former {
        assert_eq!(
            git(root, &["show", &format!(":{name}")]),
            source,
            "{name}: {staged:?}"
        );
        let fixed = run(root, &["fix", name]);
        assert!(fixed.status.success(), "{fixed:?}");
        assert_eq!(fs::read(root.join(name)).unwrap(), source, "{name}");
        let buffer = run_stdin(root, &["check", "--stdin-filename", name, "-"], source);
        assert!(buffer.status.success(), "{buffer:?}");
        assert!(
            String::from_utf8_lossy(&buffer.stdout).contains("language disabled"),
            "{name}"
        );
    }
    assert!(staged.status.success(), "{staged:?}");
}

#[test]
fn only_former_shell_filenames_inherit_the_shell_exclusion() {
    let directory = repository();
    let root = directory.path();
    let config = root.join(".ocomment.toml");
    let settings = "version = 1\n[languages.shell]\nenabled = false\n";
    fs::write(&config, settings).unwrap();
    let check = |name: &str, options: &[&str]| {
        let mut args = vec!["check", "--stdin-filename", name, "-"];
        args.extend_from_slice(options);
        let output = run_stdin(root, &args, b"# remove\n");
        output.status.code()
    };
    for name in [
        "base.mk",
        "BSDmakefile",
        "Makefile.am",
        "Makefile.ci",
        "Dockerfile.prod",
        "app.containerfile",
    ] {
        assert_eq!(check(name, &[]), Some(1), "{name}");
    }
    assert_eq!(check("makefile", &["--language", "makefile"]), Some(1));
    for (language, enabled, excluded) in [
        ("dockerfile", "dockerfile", "MAKEFILE"),
        ("makefile", "GNUMakefile", "containerfile"),
    ] {
        fs::write(
            &config,
            format!("{settings}[languages.{language}]\nenabled = true\n"),
        )
        .unwrap();
        assert_eq!(check(enabled, &[]), Some(1), "{enabled}");
        assert_eq!(check(excluded, &[]), Some(0), "{excluded}");
    }
}

#[test]
fn disabled_path_language_is_skipped_but_explicit_cli_language_wins() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n[languages.rust]\nenabled = false\n\
          [[overrides]]\npaths = [\"*.odd\"]\nlanguage = \"rust\"\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("source.odd"),
        b"let value = 1; // remove me\n",
    )
    .unwrap();

    let configured = run(directory.path(), &["check", "source.odd"]);
    assert_eq!(configured.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&configured.stdout).contains("language disabled"),
        "{}",
        String::from_utf8_lossy(&configured.stdout)
    );

    let forced = run(
        directory.path(),
        &["check", "--language", "rust", "source.odd"],
    );
    assert_eq!(forced.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&forced.stdout).contains("removable line comment"),
        "{}",
        String::from_utf8_lossy(&forced.stdout)
    );
}

#[test]
fn staged_edits_match_stdin_and_files_for_every_language() {
    let repository = repository();
    let root = repository.path();
    fs::write(
        root.join(".ocomment.toml"),
        "version = 1\n[files]\nhidden = true\n",
    )
    .unwrap();
    let mut languages = std::collections::BTreeSet::new();
    for &(name, _, input, _) in language_inputs::EXAMPLES {
        let file = root.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, input).unwrap();
        let found = ocomment_core::detect_language(Some(&file), input.as_bytes())
            .unwrap_or_else(|| panic!("no language for {name}"));
        languages.insert(found.language.as_str());
    }
    let all = ocomment_core::Language::ALL
        .into_iter()
        .map(ocomment_core::Language::as_str)
        .collect();
    assert_eq!(languages, all);
    git(root, &["add", "-f", "--", "."]);
    let staged = run(root, &["fix", "--staged", "--index-only"]);
    assert_eq!(staged.status.code(), Some(1), "{staged:?}");
    for &(name, _, input, _) in language_inputs::EXAMPLES {
        assert_eq!(
            fs::read_to_string(root.join(name)).unwrap(),
            input,
            "{name}"
        );
    }
    let fixed = run(root, &["fix", "."]);
    assert!(fixed.status.success(), "{fixed:?}");
    for &(name, _, input, marker) in language_inputs::EXAMPLES {
        let expected = if name == "Case.fst" {
            input.replace(marker, &" ".repeat(marker.len()))
        } else {
            input.replace(marker, "")
        };
        assert_eq!(
            git(root, &["show", &format!(":{name}")]),
            expected.as_bytes(),
            "{name}"
        );
        let stripped = run_stdin(root, &["strip", "--stdin-filename", name], input.as_bytes());
        assert!(stripped.status.success(), "{name}: {stripped:?}");
        assert_eq!(stripped.stdout, expected.as_bytes(), "{name}: {stripped:?}");
        assert_eq!(
            fs::read_to_string(root.join(name)).unwrap(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn haskell_fix_keeps_ghc_pragmas_and_whole_operators() {
    let directory = repository();
    let root = directory.path();
    let input = "{-# LANGUAGE LambdaCase #-}\n{-# INLINE f #-}\nx <-- y = x + y -- remove\n";
    let expected = input.replace("-- remove", "");
    for name in ["Math.hs", "Math.hs-boot", "Math.hsig"] {
        fs::write(root.join(name), input).unwrap();
        let fixed = run(root, &["fix", name]);
        assert!(fixed.status.success(), "{fixed:?}");
        assert_eq!(fs::read_to_string(root.join(name)).unwrap(), expected);
    }
    let stripped = run_stdin(root, &["strip", "--language", "haskell"], input.as_bytes());
    assert!(stripped.status.success(), "{stripped:?}");
    assert_eq!(stripped.stdout, expected.as_bytes());
    fs::write(root.join("Math.hs"), input).unwrap();
    git(root, &["add", "Math.hs"]);
    let staged = run(root, &["fix", "--staged", "--index-only", "Math.hs"]);
    assert_eq!(staged.status.code(), Some(1), "{staged:?}");
    assert_eq!(git(root, &["show", ":Math.hs"]), expected.as_bytes());
    assert_eq!(fs::read_to_string(root.join("Math.hs")).unwrap(), input);
}

#[test]
fn choosing_a_proof_language_preserves_the_literate_dialect_on_every_input() {
    let directory = repository();
    let root = directory.path();
    for (name, language, marker) in [
        ("Proof.lagda.md", "agda", "--"),
        ("Proof.idr.md", "idris", "--"),
        ("Proof.cry.md", "cryptol", "//"),
    ] {
        let input = format!("Text {marker} keep\n\n```{language}\nx = 1 {marker} drop\n```\n");
        let expected = input.replace(&format!("{marker} drop"), "");
        let mut args = vec!["strip", "--stdin-filename", name, "--language", language];
        let stripped = run_stdin(root, &args, input.as_bytes());
        assert!(stripped.status.success(), "{name}: {stripped:?}");
        assert_eq!(
            String::from_utf8(stripped.stdout).unwrap(),
            expected,
            "{name}"
        );
        args.extend(["--dialect", "standard"]);
        let plain = run_stdin(root, &args, input.as_bytes());
        assert!(plain.status.success(), "{name}: {plain:?}");
        assert_eq!(
            plain.stdout,
            expected.replace(&format!("{marker} keep"), "").as_bytes(),
            "{name}"
        );

        let path = root.join(name);
        fs::write(&path, &input).unwrap();
        git(root, &["add", name]);
        let mut fix = vec!["fix", "--language", language, name];
        let edited = run(root, &fix);
        assert!(edited.status.success(), "{name}: {edited:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), expected, "{name}");
        fix.extend(["--staged", "--index-only"]);
        let staged = run(root, &fix);
        assert_eq!(staged.status.code(), Some(1), "{name}: {staged:?}");
        assert_eq!(
            git(root, &["show", &format!(":{name}")]),
            expected.as_bytes()
        );
    }
}

#[test]
fn selecting_haskell_keeps_the_literate_dialect_unless_the_dialect_is_forced() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        r#"version = 1
[profiles.project]
extensions = ["lhs", "lhs-boot"]
line_comments = [{ start = ";;" }]
[[overrides]]
paths = ["Configured.lhs"]
language = "haskell"
"#,
    )
    .unwrap();
    let input = b"Title -- prose\n\n> f = 1 -- remove\n";
    let expected = b"Title -- prose\n\n> f = 1 \n";
    for (name, selection) in [
        ("Explicit.lhs", &["--language", "haskell"][..]),
        ("Boot.lhs-boot", &["--language", "haskell"][..]),
        ("Configured.lhs", &[][..]),
    ] {
        let path = root.join(name);
        fs::write(&path, input).unwrap();
        git(root, &["add", name]);
        let mut args = vec!["fix", name];
        args.extend_from_slice(selection);
        let output = run(root, &args);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(fs::read(&path).unwrap(), expected, "{name}");
        args.extend(["--staged", "--index-only"]);
        let staged = run(root, &args);
        assert_eq!(staged.status.code(), Some(1), "{staged:?}");
        assert_eq!(git(root, &["show", &format!(":{name}")]), expected);
    }
    let standard = run(
        root,
        &[
            "fix",
            "--language",
            "haskell",
            "--dialect",
            "standard",
            "Explicit.lhs",
        ],
    );
    assert!(standard.status.success(), "{standard:?}");
    assert_eq!(
        fs::read(root.join("Explicit.lhs")).unwrap(),
        b"Title \n\n> f = 1 \n"
    );
}

#[test]
fn haskell_tidy_preserves_haddock_and_literate_structure() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[policy]\nmode = 'none'\n[style]\nwrap = 'sentence'\nspace_after_marker = true\ntrailing_whitespace = false\n",
    ).unwrap();
    for (name, marker) in [("Doc.hs", ""), ("Doc.lhs", "> "), ("Doc.lhs-boot", "> ")] {
        let input = format!(
            "{marker}-- | A long description.\n{marker}--   More text. With a list.\n{marker}--\n{marker}-- > print 1  \n{marker}f = 1\n{marker}--ordinary  \n"
        );
        let path = root.join(name);
        fs::write(&path, &input).unwrap();
        let fixed = run(root, &["fix", "--tidy", name]);
        assert!(fixed.status.success(), "{fixed:?}");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            input.replace("--ordinary  ", "-- ordinary")
        );
        assert!(run(root, &["fix", "--tidy", name]).status.success());
    }
}

fn configure_ledger(root: &Path) {
    let config = root.join(".ocomment.toml");
    let mut settings = fs::read_to_string(&config).unwrap();
    settings.push_str("\n[ratchet]\nledger = '.ledger'\n");
    fs::write(config, settings).unwrap();
}

fn ledger_counts(root: &Path) -> Vec<String> {
    fs::read_to_string(root.join(".ledger"))
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(str::to_owned)
        .collect()
}

#[test]
fn ratchet_counts_plugin_spans_under_the_detected_language_policy() {
    let directory = repository();
    let root = directory.path();
    plugin_route::install(root);
    configure_ledger(root);
    for name in ["a.rs", "b.lean"] {
        fs::write(root.join(name), b"a##b\n").unwrap();
    }
    let result = run(root, &["ratchet", "--update", "a.rs", "b.lean"]);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(ledger_counts(root), ["1 b.lean"]);
}

#[test]
fn routed_plugins_keep_language_patterns_on_disk_and_in_buffers() {
    let directory = repository();
    let root = directory.path();
    plugin_route::install(root);
    let source = b"a##b // keep\n";
    let path = root.join("a.rs");
    fs::write(&path, source).unwrap();
    let fixed = run(root, &["fix", "a.rs"]);
    assert!(fixed.status.success(), "{fixed:?}");
    assert_eq!(fs::read(&path).unwrap(), source);
    let buffer = run_stdin(root, &["strip", "--stdin-filename", "a.rs"], source);
    assert!(buffer.status.success(), "{buffer:?}");
    assert_eq!(buffer.stdout, source);
    let check = run(root, &["check", "--explain", "a.rs"]);
    assert!(check.status.success(), "{check:?}");
    let report = String::from_utf8(check.stdout).unwrap();
    assert!(
        report.contains("matched keep_regex #0 `^##$` ([languages.rust])"),
        "{report}"
    );
}

#[test]
fn staged_reports_keep_generated_file_retries_on_the_index() {
    let directory = repository();
    let root = directory.path();
    let staged = b"// Code generated by a tool. DO NOT EDIT.\n// INDEX: generated\n";
    let working = b"fn clean() {}\n";
    let path = root.join("selected.rs");
    fs::write(&path, staged).unwrap();
    git(root, &["add", "selected.rs"]);
    fs::write(&path, working).unwrap();
    for command in ["coverage", "tags"] {
        let output = run(
            root,
            &[command, "--staged", "--deny-skipped=generated-file"],
        );
        assert_eq!(output.status.code(), Some(1), "{command}: {output:?}");
        let notes = String::from_utf8(output.stderr).unwrap();
        assert!(
            notes.contains("ocomment check --include-generated --staged"),
            "{command}: {notes}"
        );
    }
    assert_eq!(git(root, &["show", ":selected.rs"]), staged);
    assert_eq!(fs::read(&path).unwrap(), working);
}

#[test]
fn staged_coverage_classifies_index_bytes_without_a_working_tree_walk() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("picked.rs"), b"\0staged\n").unwrap();
    git(root, &["add", "picked.rs"]);
    fs::write(root.join("picked.rs"), b"fn clean() {}\n").unwrap();
    fs::write(root.join("outside.rs"), b"fn other() {}\n").unwrap();
    fs::write(root.join(".hidden.rs"), b"fn hidden() {}\n").unwrap();
    let output = run(
        root,
        &[
            "coverage",
            "--staged",
            "--deny-skipped=binary",
            "--format",
            "json",
        ],
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["scanned"], 0, "{report}");
    assert_eq!(report["files"], 1);
    assert_eq!(report["skipped"][0]["reason"], "binary");
    assert_eq!(report["not_walked"], serde_json::json!([]));
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(git(root, &["show", ":picked.rs"]), b"\0staged\n");
    assert_eq!(
        fs::read(root.join("picked.rs")).unwrap(),
        b"fn clean() {}\n"
    );
}

#[test]
fn staged_tags_count_only_indexed_files_matching_the_pathspec() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("selected.rs"), b"// INDEX: staged\n").unwrap();
    fs::write(root.join("other.rs"), b"// OTHER: staged\n").unwrap();
    git(root, &["add", "selected.rs", "other.rs"]);
    fs::write(root.join("selected.rs"), b"// WORKING: later\n").unwrap();

    let output = run(
        root,
        &["tags", "--staged", "--format", "json", "selected.rs"],
    );
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["counts"], serde_json::json!({"INDEX": 1}));
    assert_eq!(report["scope"], "staged");
}

#[test]
fn selected_tag_reports_limit_unused_tags_to_the_selection() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[policy.allow]\ntags = ['NOTE']\n",
    )
    .unwrap();
    fs::write(root.join("same.rs"), b"// NOTE: present\n").unwrap();
    git(root, &["add", "same.rs"]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(root.join("selected.rs"), b"fn f() {}\n").unwrap();
    git(root, &["add", "selected.rs"]);
    for (args, scope, selection) in [
        (vec!["tags", "--staged"], "staged", "staged files"),
        (
            vec!["tags", "--base", "HEAD"],
            "base",
            "changed working files",
        ),
        (vec!["tags", "selected.rs"], "paths", "specified paths"),
    ] {
        let output = run(root, &args);
        assert!(output.status.success(), "{output:?}");
        let message = String::from_utf8(output.stdout).unwrap();
        assert!(message.contains(selection), "{message}");
        assert!(!message.contains("never written"), "{message}");
        assert!(message.contains("NOTE"), "{message}");
        let mut json = args;
        json.extend(["--format", "json"]);
        let output = run(root, &json);
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["scope"], scope, "{report}");
        assert_eq!(report["unused"], serde_json::json!(["NOTE"]));
    }
    let output = run(root, &["tags", "--format", "json"]);
    assert!(output.status.success(), "{output:?}");
    let full: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(full.get("scope").is_none(), "{full}");
    assert_eq!(full["counts"]["NOTE"], 1);
    assert_eq!(full["unused"], serde_json::json!([]));
}

#[test]
fn tree_reports_limit_a_base_comparison_to_changed_working_files() {
    let directory = repository();
    let root = directory.path();
    for name in ["changed.rs", "same.rs"] {
        fs::write(root.join(name), b"// SAME: untouched\n").unwrap();
    }
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(root.join("changed.rs"), b"// CHANGED: working\n").unwrap();
    let run_base = |command: &str| {
        let output = run(root, &[command, "--base", "HEAD", "--format", "json"]);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    assert_eq!(run_base("coverage")["files"], 1);
    assert_eq!(
        run_base("tags")["counts"],
        serde_json::json!({"CHANGED": 1})
    );
    let selected = run(
        root,
        &["coverage", "--base", "HEAD", "same.rs", "--format", "json"],
    );
    assert!(selected.status.success(), "{selected:?}");
    let report: serde_json::Value = serde_json::from_slice(&selected.stdout).unwrap();
    assert_eq!(report["files"], 0);
    assert_eq!(report["not_walked"], serde_json::json!([]));
    for command in ["coverage", "tags"] {
        let invalid = run(root, &[command, "--base", "never-committed"]);
        assert_eq!(invalid.status.code(), Some(2), "{invalid:?}");
        assert!(invalid.stdout.is_empty());
    }
}

#[test]
fn ratchet_rejects_git_selections_before_checking_or_writing_a_ledger() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[ratchet]\nledger = '.ledger'\n",
    )
    .unwrap();
    let ledger = root.join(".ledger");
    let contents = b"ledger must stay intact\n";
    fs::write(&ledger, contents).unwrap();
    for flags in [&["--staged"][..], &["--base", "HEAD"]] {
        for update in [true, false] {
            let mut args = vec!["ratchet"];
            args.extend_from_slice(flags);
            if update {
                args.push("--update");
            }
            let output = run(root, &args);
            assert_eq!(fs::read(&ledger).unwrap(), contents, "{args:?}");
            assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert!(
                stderr.contains("ratchet") && stderr.contains(flags[0]),
                "{stderr}"
            );
        }
    }
}

#[test]
fn tags_reports_denied_skips_in_both_trees() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("data.parquet"), b"unknown\n").unwrap();
    fs::write(root.join("src.rs"), b"// TAG: note\n").unwrap();
    git(root, &["add", "data.parquet", "src.rs"]);
    for staged in [true, false] {
        let mut args = vec!["tags", "--format", "json", "--deny-skipped"];
        if staged {
            args.push("--staged");
        }
        let output = run(root, &args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["counts"], serde_json::json!({"TAG": 1}));
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("data.parquet")
        );
    }
}

#[test]
fn ratchet_leaves_the_ledger_alone_after_a_denied_skip() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[ratchet]\nledger = '.ledger'\n",
    )
    .unwrap();
    fs::write(root.join("data.parquet"), b"unknown\n").unwrap();
    let ledger = root.join(".ledger");
    for update in [true, false] {
        let mut args = vec!["ratchet", "--deny-skipped", "data.parquet"];
        if update {
            args.push("--update");
        }
        let output = run(root, &args);
        assert!(!ledger.exists(), "{args:?}: {output:?}");
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("data.parquet")
        );
    }
    let original = b"previous contents\n";
    fs::write(&ledger, original).unwrap();
    let output = run(
        root,
        &["ratchet", "--update", "--deny-skipped", "data.parquet"],
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(fs::read(&ledger).unwrap(), original);
}

#[test]
fn explicit_staged_reports_read_files_missing_from_disk() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[git]\nstaged = true\n",
    )
    .unwrap();
    fs::write(root.join("source.rs"), b"// INDEX: staged\n").unwrap();
    git(root, &["add", "source.rs"]);
    fs::remove_file(root.join("source.rs")).unwrap();
    fs::write(root.join(".extra.rs"), b"// EXTRA: hidden\n").unwrap();
    let report = |command: &str| {
        let output = run(root, &[command, "--staged", "--format", "json"]);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    assert_eq!(report("tags")["counts"], serde_json::json!({"INDEX": 1}));
    let coverage = report("coverage");
    assert_eq!(coverage["scanned"], 1, "{coverage}");
    assert_eq!(coverage["read_by"][0]["names"][0]["name"], ".rs");
    assert_eq!(coverage["not_walked"], serde_json::json!([]));
}

#[test]
fn coverage_gate_keeps_the_working_tree_with_configured_staging() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[git]\nstaged = true\n",
    )
    .unwrap();
    fs::write(root.join("data.parquet"), b"unknown\n").unwrap();
    let gate = run(root, &["coverage", "--deny-skipped", "--quiet"]);
    assert_eq!(gate.status.code(), Some(1), "{gate:?}");
    let explicit = run(root, &["coverage", "--deny-skipped", "--quiet", "--staged"]);
    assert!(explicit.status.success(), "{explicit:?}");
}

#[test]
fn tags_keep_working_files_with_configured_staging() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[git]\nstaged = true\n[policy.allow]\ntags = ['NOTE']\n",
    )
    .unwrap();
    fs::write(root.join("source.rs"), b"// NOTE: allowed\n").unwrap();
    git(root, &["add", "source.rs"]);
    git(root, &["commit", "-qm", "base"]);
    let output = run(root, &["tags", "--format", "json"]);
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["counts"]["NOTE"], 1, "{report}");
    assert_eq!(report["unused"], serde_json::json!([]));
}

#[test]
fn a_base_does_not_redirect_configured_index_only_fixes() {
    let directory = repository();
    let root = directory.path();
    let path = root.join("selected.rs");
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[git]\nstaged = true\nindex_only = true\n",
    )
    .unwrap();
    fs::write(&path, b"fn f() {} // keep\n").unwrap();
    git(root, &["add", "selected.rs"]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(&path, b"fn f() {} // keep\nfn g() {} // staged\n").unwrap();
    git(root, &["add", "selected.rs"]);
    let working = b"fn f() {} // keep\nfn g() {} // working\n";
    fs::write(&path, working).unwrap();
    let output = run(root, &["fix", "--base", "HEAD"]);
    assert_eq!(fs::read(&path).unwrap(), working, "{output:?}");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        git(root, &["show", ":selected.rs"]),
        b"fn f() {} // keep\nfn g() {} \n"
    );
}

#[test]
fn explicit_base_selects_changed_reports_and_preserves_staged_scans() {
    let directory = repository();
    let root = directory.path();
    let path = root.join("selected.rs");
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[git]\nstaged = true\n",
    )
    .unwrap();
    fs::write(&path, b"fn f() {}\n").unwrap();
    git(root, &["add", "selected.rs"]);
    git(root, &["commit", "-qm", "base"]);
    let source = b"// WORKING: later\nfn f() {}\n";
    fs::write(&path, source).unwrap();
    for command in ["tags", "coverage", "scan"] {
        let output = run(root, &[command, "--base", "HEAD", "--format", "json"]);
        assert!(output.status.success(), "{command}: {output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        match command {
            "tags" => assert_eq!(report["counts"], serde_json::json!({"WORKING": 1})),
            "coverage" => assert_eq!(report["scanned"], 1),
            _ => assert_eq!(report["files"].as_array().unwrap().len(), 0),
        }
    }
    assert_eq!(fs::read(&path).unwrap(), source);
    assert_eq!(git(root, &["show", ":selected.rs"]), b"fn f() {}\n");
}

#[test]
fn ratchet_rejects_a_configured_index_without_creating_a_ledger() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[git]\nstaged = true\n[ratchet]\nledger = '.ledger'\n",
    )
    .unwrap();
    let output = run(root, &["ratchet", "--update"]);
    assert!(!root.join(".ledger").exists(), "{output:?}");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(
        message.contains("ratchet") && message.contains("staged"),
        "{message}"
    );
}

#[test]
fn base_report_paths_start_at_the_invocation_directory() {
    let directory = repository();
    let root = directory.path();
    let sub = root.join("nested");
    fs::create_dir(&sub).unwrap();
    for path in [root, &sub] {
        fs::write(path.join("a.rs"), b"fn f() {}\n").unwrap();
    }
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(root.join("a.rs"), b"// ROOT: outside\n").unwrap();
    fs::write(sub.join("a.rs"), b"// NESTED: inside\n").unwrap();
    for path in ["a.rs", "./a.rs", "."] {
        let output = run(&sub, &["tags", "--base", "HEAD", "--format", "json", path]);
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["counts"], serde_json::json!({"NESTED": 1}), "{path}");
    }
}

#[test]
fn staged_coverage_reports_a_single_file_in_the_singular() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("only.rs"), b"fn f() {}\n").unwrap();
    git(root, &["add", "only.rs"]);
    let output = run(root, &["coverage", "--staged"]);
    assert!(output.status.success(), "{output:?}");
    let summary = String::from_utf8(output.stdout).unwrap();
    assert!(
        summary.starts_with("1 of 1 file scanned (100.0%)"),
        "{summary}"
    );
}

#[test]
fn coverage_honors_an_explicit_language_over_a_disabled_plugin_route() {
    let directory = repository();
    let root = directory.path();
    plugin_route::route_disabled_rust(root);
    fs::write(root.join("a.rs"), b"a##b // remove\n").unwrap();
    let coverage = run(
        root,
        &["coverage", "--language", "rust", "--format", "json", "a.rs"],
    );
    assert!(coverage.status.success(), "{coverage:?}");
    let report: serde_json::Value = serde_json::from_slice(&coverage.stdout).unwrap();
    assert_eq!(report["scanned"], 1, "{report}");
    assert_eq!(report["read_by"][0]["kind"], "language");
}

#[test]
fn ratchet_honors_an_explicit_language_over_a_disabled_plugin_route() {
    let directory = repository();
    let root = directory.path();
    plugin_route::route_disabled_rust(root);
    configure_ledger(root);
    fs::write(root.join("a.rs"), b"a##b // remove\n").unwrap();
    let result = run(root, &["ratchet", "--update", "--language", "rust", "a.rs"]);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(ledger_counts(root), ["1 a.rs"]);
}

#[test]
fn a_plugin_route_cannot_enable_edits_to_a_disabled_language() {
    let directory = repository();
    let root = directory.path();
    plugin_route::route_disabled_rust(root);
    let source = b"a##b // remove\n";
    let path = root.join("a.rs");
    fs::write(&path, source).unwrap();
    git(root, &["add", "a.rs"]);
    let staged = run(root, &["fix", "--staged", "--index-only"]);
    assert_eq!(git(root, &["show", ":a.rs"]), source, "{staged:?}");
    assert!(staged.status.success(), "{staged:?}");
    let fixed = run(root, &["fix", "a.rs"]);
    assert!(fixed.status.success(), "{fixed:?}");
    assert_eq!(fs::read(&path).unwrap(), source);
    let check = run_stdin(root, &["check", "--stdin-filename", "a.rs", "-"], source);
    assert!(check.status.success(), "{check:?}");
    assert!(String::from_utf8_lossy(&check.stdout).contains("language disabled"));
    let forced = run(root, &["fix", "a.rs", "--language", "rust"]);
    assert!(forced.status.success(), "{forced:?}");
    assert_eq!(fs::read(&path).unwrap(), b"a##b \n");
}

#[test]
fn plugin_routes_precede_detected_languages_on_disk() {
    let directory = repository();
    let root = directory.path();
    plugin_route::install(root);
    let source = b"a##b ;; scan -- keep\n";
    for (name, args, expected) in [
        ("Explicit.lean", &[][..], &b"a##b ;; scan \n"[..]),
        ("Profile.lean", &[][..], b"a##b \n"),
        (
            "Forced.lean",
            &["--language", "lean"][..],
            b"a##b ;; scan \n",
        ),
        ("Project.LEAN", &[][..], b"a b ;; scan -- keep\n"),
    ] {
        let file = root.join(name);
        fs::write(&file, source).unwrap();
        let mut command = vec!["fix", name];
        command.extend_from_slice(args);
        let result = run(root, &command);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(fs::read(file).unwrap(), expected, "{name}");
    }
}

#[test]
fn plugin_routes_precede_detected_languages_in_named_buffers() {
    let directory = repository();
    let root = directory.path();
    plugin_route::install(root);
    let result = run_stdin(
        root,
        &["strip", "--stdin-filename", "Proof.lean"],
        b"a##b -- keep\n",
    );
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout, b"a b -- keep\n");
}

#[test]
fn plugin_routes_validate_path_dialects_against_the_detected_language() {
    let directory = repository();
    let root = directory.path();
    plugin_route::install(root);
    let source = b"a##b -- keep\n";
    let path = root.join("view.sql");
    fs::write(&path, source).unwrap();
    git(root, &["add", "view.sql"]);
    let stripped = run_stdin(root, &["strip", "--stdin-filename", "view.sql"], source);
    assert!(stripped.status.success(), "{stripped:?}");
    assert_eq!(stripped.stdout, b"a b -- keep\n");
    let fixed = run(root, &["fix", "--staged"]);
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_eq!(fs::read(&path).unwrap(), stripped.stdout);
    assert_eq!(git(root, &["show", ":view.sql"]), stripped.stdout);
}

#[test]
fn plugin_routes_precede_bundled_profiles() {
    let directory = repository();
    let root = directory.path();
    plugin_route::install(root);
    let result = run_stdin(
        root,
        &["strip", "--stdin-filename", "iface.wit"],
        b"a##b // keep\n",
    );
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout, b"a b // keep\n");
}

#[test]
fn routed_plugins_leave_literate_prose_outside_the_edit_plan() {
    let directory = repository();
    let root = directory.path();
    let source = b"{- prose -}\n\n> answer = 42\n";
    plugin_route::block(root, 0..11);
    fs::write(root.join("A.lhs"), source).unwrap();
    let stripped = run_stdin(root, &["strip", "--stdin-filename", "A.lhs"], source);
    assert!(stripped.status.success(), "{stripped:?}");
    assert_eq!(stripped.stdout, source);
    let checked = run(root, &["check", "A.lhs"]);
    assert!(checked.status.success(), "{checked:?}");
    let control = run_stdin(root, &["strip", "--stdin-filename", "A.hs"], source);
    assert!(control.status.success(), "{control:?}");
    assert_ne!(control.stdout, source);
}

#[test]
fn routed_plugins_preserve_haskell_binding_columns() {
    let directory = repository();
    let root = directory.path();
    let source = b"f = let {- x -} a = 1\n                b = 2\n    in a + b\n";
    plugin_route::block(root, 8..15);
    for layout in ["lines", "compact", "columns"] {
        let routed = run_stdin(
            root,
            &["strip", "--stdin-filename", "A.hs", "--layout", layout],
            source,
        );
        assert!(routed.status.success(), "{routed:?}");
        assert_eq!(
            routed.stdout, b"f = let         a = 1\n                b = 2\n    in a + b\n",
            "{layout}"
        );
    }
}

#[test]
fn routed_plugins_cannot_remove_all_or_part_of_a_pragma_without_force() {
    let source = b"{-# LANGUAGE LambdaCase #-}\n";
    for span in [0..source.len() - 1, 4..12] {
        let directory = repository();
        let root = directory.path();
        plugin_route::block(root, span.clone());
        let mut args = vec!["strip", "--stdin-filename", "A.hs", "--policy", "all"];
        let kept = run_stdin(root, &args, source);
        assert!(kept.status.success(), "{kept:?}");
        assert_eq!(kept.stdout, source, "{span:?}");
        args.push("--force-protected");
        let forced = run_stdin(root, &args, source);
        assert!(forced.status.success(), "{forced:?}");
        assert_ne!(forced.stdout, source, "{span:?}");
    }
}

#[test]
fn routed_plugins_keep_haskell_line_markers_in_files_buffers_and_the_index() {
    let directory = repository();
    let root = directory.path();
    let source = b"{-\n#line 7\n-}\n";
    plugin_route::block(root, 0..source.len() - 1);
    fs::write(root.join("A.hs"), source).unwrap();
    git(root, &["add", "A.hs"]);
    for args in [
        &["check", "--format", "json", "A.hs"][..],
        &["check", "--format", "json", "--staged"],
    ] {
        let result = run(root, args);
        let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        let file = &report["files"][0];
        assert_eq!(file["language"], "unknown");
        assert_eq!(file["report"]["language"], "unknown");
        assert_eq!(file["read_by"]["kind"], "plugin");
        assert_eq!(file["report"]["comments"][0]["kind"], "load-bearing");
        assert!(result.status.success(), "{result:?}");
    }
    let buffer = run_stdin(root, &["strip", "--stdin-filename", "A.hs"], source);
    assert!(buffer.status.success(), "{buffer:?}");
    assert_eq!(buffer.stdout, source);
    let fixed = run(root, &["fix", "--staged"]);
    assert!(fixed.status.success(), "{fixed:?}");
    assert_eq!(git(root, &["show", ":A.hs"]), source);
    assert_eq!(fs::read(root.join("A.hs")).unwrap(), source);
}

#[test]
fn a_staged_plugin_edit_cannot_cross_an_unchanged_line() {
    let directory = repository();
    let root = directory.path();
    let file = root.join("a.rs");
    fs::write(&file, b"original\nshared\nend\n").unwrap();
    git(root, &["add", "a.rs"]);
    git(root, &["commit", "-qm", "base"]);
    let staged = b"changed\nshared\nnew\n";
    fs::write(&file, staged).unwrap();
    git(root, &["add", "a.rs"]);
    plugin_route::block(root, 0..staged.len() - 1);
    let before = git(root, &["write-tree"]);
    for args in [
        &["fix", "--staged", "--index-only"][..],
        &["fix", "--staged", "--force-invalid"],
        &["diff", "--staged"],
    ] {
        let result = run(root, args);
        assert_eq!(git(root, &["write-tree"]), before, "{args:?} {result:?}");
        assert_eq!(fs::read(&file).unwrap(), staged, "{args:?}");
        assert_eq!(result.status.code(), Some(2), "{args:?} {result:?}");
        let report = String::from_utf8(result.stdout).unwrap();
        assert!(report.contains("staged-existing-block-comment"), "{report}");
        assert!(!report.contains("-shared"), "{report}");
    }
    let tidy = run(root, &["fix", "--staged", "--tidy"]);
    assert_eq!(tidy.status.code(), Some(1), "{tidy:?}");
    assert!(tidy.stdout.is_empty());
    assert_eq!(git(root, &["write-tree"]), before);
    assert_eq!(fs::read(&file).unwrap(), staged);
}

#[test]
fn routed_plugins_keep_language_patterns_in_the_index() {
    let directory = repository();
    let root = directory.path();
    plugin_route::install(root);
    let source = b"a##b // keep\n";
    let path = root.join("a.rs");
    fs::write(&path, source).unwrap();
    git(root, &["add", "a.rs"]);
    fs::write(&path, b"unstaged\n").unwrap();
    let fixed = run(root, &["fix", "--staged", "--index-only"]);
    assert_eq!(git(root, &["show", ":a.rs"]), source, "{fixed:?}");
    assert!(fixed.status.success(), "{fixed:?}");
    assert_eq!(fs::read(path).unwrap(), b"unstaged\n");
}

#[test]
fn plugin_routes_precede_detected_languages_in_the_index() {
    let directory = repository();
    let root = directory.path();
    plugin_route::install(root);
    let path = root.join("Proof.lean");
    fs::write(&path, b"a##b -- keep\n").unwrap();
    git(root, &["add", "Proof.lean"]);
    fs::write(&path, b"a##b -- unstaged\n").unwrap();
    let result = run(root, &["fix", "--staged", "--index-only"]);
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert_eq!(git(root, &["show", ":Proof.lean"]), b"a b -- keep\n");
    assert_eq!(fs::read(path).unwrap(), b"a##b -- unstaged\n");
}

#[test]
fn configured_profiles_precede_detection_but_yield_to_explicit_languages() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        r#"version = 1
[profiles.project]
extensions = ["rs", "hs"]
line_comments = [{ start = ";;" }]
"#,
    )
    .unwrap();
    let input = b"value ;; profile // rust\n";
    for name in ["custom.rs", "custom.hs"] {
        let path = root.join(name);
        fs::write(&path, input).unwrap();
        git(root, &["add", name]);
        let staged = run(root, &["fix", "--staged", "--index-only", name]);
        assert_eq!(staged.status.code(), Some(1), "{staged:?}");
        assert_eq!(git(root, &["show", &format!(":{name}")]), b"value \n");
        assert_eq!(fs::read(&path).unwrap(), input);
        assert!(run(root, &["fix", name]).status.success());
        assert_eq!(fs::read(&path).unwrap(), b"value \n");
        fs::write(&path, input).unwrap();
        assert!(
            run(root, &["fix", "--language", "rust", name])
                .status
                .success()
        );
        assert_eq!(fs::read(&path).unwrap(), b"value ;; profile \n");
    }
}

#[test]
fn declarative_profile_is_used_by_extension() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        br#"version = 1

[profiles.demo]
extensions = ["demo"]

[[profiles.demo.line_comments]]
start = ";;"

[[profiles.demo.strings]]
start = "\""
end = "\""
escape = "\\"
"#,
    )
    .unwrap();
    let path = directory.path().join("x.demo");
    fs::write(&path, b"\";; string\" ;; remove\n").unwrap();
    let output = run(directory.path(), &["fix", "x.demo"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(path).unwrap(), b"\";; string\" \n");
}

#[test]
fn a_profile_claim_outranks_html_markers_in_string_literals() {
    let directory = repository();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[style]\nwrap = \"sentence\"\n",
    )
    .unwrap();
    let source = b"pub fn page(notice: String) -> String {\n  \"<!doctype html>\\n<html>\\n\"\n  <> \"<!-- \"\n  <> notice\n  <> \" -->\\n\"\n  <> \"<script>\\\"x\\\"</script>\\n</html>\\n\"\n}\n";
    let path = directory.path().join("page.gleam");
    fs::write(&path, source).unwrap();

    let walked = run(directory.path(), &["fix", "--tidy", "page.gleam"]);
    assert_eq!(
        walked.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&walked.stdout),
        String::from_utf8_lossy(&walked.stderr)
    );
    assert_eq!(fs::read(&path).unwrap(), source);

    git(directory.path(), &["add", "page.gleam"]);
    let staged = run(
        directory.path(),
        &["fix", "--tidy", "--staged", "page.gleam"],
    );
    assert_eq!(
        staged.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&staged.stdout),
        String::from_utf8_lossy(&staged.stderr)
    );
    assert_eq!(git(directory.path(), &["show", ":page.gleam"]), source);
}

#[test]
fn markup_in_patch_hunks_is_literal_input() {
    let directory = repository();
    let patch = b"diff --git a/page b/page\n--- a/page\n+++ b/page\n@@ -1 +1 @@\n-<html>old</html>\n+<html><!-- input --></html>\n";
    let unified = b"--- a/page\n+++ b/page\n@@ -1 +1 @@\n-<html>\n+<html\n";
    for (name, patch) in [
        ("site.patch", unified.as_slice()),
        ("site.diff", patch.as_slice()),
    ] {
        let path = directory.path().join(name);
        fs::write(&path, patch).unwrap();
        git(directory.path(), &["add", name]);
        for options in [
            vec!["fix", "--policy", "all", name],
            vec!["fix", "--policy", "all", "--staged", name],
        ] {
            let output = run(directory.path(), &options);
            assert_eq!(output.status.code(), Some(0), "{output:?}");
            assert_eq!(fs::read(&path).unwrap(), patch);
            assert_eq!(git(directory.path(), &["show", &format!(":{name}")]), patch);
        }
    }
}

#[test]
fn html_markers_still_identify_a_file_no_profile_claims() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("page"),
        b"<!doctype html>\n<html><body><p>x</p></body></html>\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "page"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(!stderr.contains("no built-in language"), "{stderr}");
}

#[test]
fn init_lefthook_preserves_partial_stage_contract() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["init", "lefthook", "--fix"]);
    assert_eq!(output.status.code(), Some(0));
    let generated = fs::read_to_string(directory.path().join("lefthook.yml")).unwrap();
    assert!(generated.contains("ocomment fix --staged"));
    assert!(!generated.contains("stage_fixed"));
}

#[test]
fn init_config_refuses_to_overwrite_an_existing_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(".ocomment.toml");
    let mine = b"version = 1\n[policy]\nmode = \"all\"\n";
    fs::write(&path, mine).unwrap();

    let output = run(directory.path(), &["init", "config"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains(
            ".ocomment.toml already exists; use --force to overwrite or --stdout to print the \
             template"
        ),
        "{error}"
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        mine,
        "the refusal edited the file"
    );
}

#[test]
fn init_force_overwrites_an_existing_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(".ocomment.toml");
    fs::write(&path, b"stale\n").unwrap();

    let output = run(directory.path(), &["init", "config", "--force"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let written = fs::read_to_string(&path).unwrap();
    assert!(written.contains("version = 1"), "{written}");
    assert!(
        !written.contains("stale"),
        "the old bytes survived: {written}"
    );

    let hook = directory.path().join("lefthook.yml");
    fs::write(&hook, b"stale\n").unwrap();
    let refused = run(directory.path(), &["init", "lefthook"]);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("lefthook.yml already exists"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
    assert_eq!(fs::read(&hook).unwrap(), b"stale\n");
    let forced = run(directory.path(), &["init", "lefthook", "--force"]);
    assert_eq!(forced.status.code(), Some(0));
    assert!(fs::read_to_string(&hook).unwrap().contains("pre-commit:"));
}

#[test]
fn init_stdout_prints_the_template_and_writes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["init", "config", "--stdout"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed = String::from_utf8(output.stdout).unwrap();
    assert!(printed.contains("version = 1"), "{printed}");
    assert!(
        !printed.contains("created "),
        "nothing was created, so nothing may claim it was: {printed}"
    );
    assert!(!directory.path().join(".ocomment.toml").exists());

    let hook = run(directory.path(), &["init", "lefthook", "--fix", "--stdout"]);
    assert_eq!(hook.status.code(), Some(0));
    let printed = String::from_utf8(hook.stdout).unwrap();
    assert!(printed.contains("ocomment fix --staged"), "{printed}");
    assert!(!directory.path().join("lefthook.yml").exists());
}

#[test]
fn init_notes_a_project_config_that_already_applies() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n[policy]\nmode = \"all\"\n",
    )
    .unwrap();
    let nested = directory.path().join("crate");
    fs::create_dir(&nested).unwrap();

    let output = run(&nested, &["init", "config"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let note = String::from_utf8_lossy(&output.stderr);
    assert!(
        note.contains("note: ")
            && note.contains(".ocomment.toml already applies to this directory"),
        "{note}"
    );
    assert!(
        nested.join(".ocomment.toml").is_file(),
        "the note replaced the file"
    );

    let bare = tempfile::tempdir().unwrap();
    let quiet = run(bare.path(), &["init", "config"]);
    assert_eq!(quiet.status.code(), Some(0));
    assert!(
        !String::from_utf8_lossy(&quiet.stderr).contains("already applies"),
        "{}",
        String::from_utf8_lossy(&quiet.stderr)
    );

    let refused = run(&nested, &["init", "config"]);
    assert_eq!(refused.status.code(), Some(2));
    let error = String::from_utf8_lossy(&refused.stderr);
    assert!(error.contains(".ocomment.toml already exists"), "{error}");
    assert!(
        !error.contains("already applies"),
        "a refused init still advised about the inherited config:\n{error}"
    );
}

#[test]
fn init_success_messages_name_the_next_step() {
    let directory = tempfile::tempdir().unwrap();
    let config = run(directory.path(), &["init", "config"]);
    assert_eq!(config.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&config.stdout).trim_end(),
        "created .ocomment.toml \u{2014} edit [policy] and run `ocomment check`"
    );

    let hook = run(directory.path(), &["init", "lefthook"]);
    assert_eq!(hook.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&hook.stdout).trim_end(),
        "created lefthook.yml \u{2014} run `lefthook install` to activate the hook"
    );
}

#[test]
fn init_refuses_force_together_with_stdout() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["init", "config", "--force", "--stdout"]);
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("--force"), "{error}");
    assert!(error.contains("--stdout"), "{error}");
    assert!(!directory.path().join(".ocomment.toml").exists());
}

#[test]
fn init_help_documents_force_and_stdout() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["init", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    for needle in ["--force", "--stdout"] {
        assert!(help.contains(needle), "`{needle}` is missing from:\n{help}");
    }
}

#[test]
fn a_staged_filename_cannot_borrow_added_lines_from_a_glob_match() {
    let directory = repository();
    let root = directory.path();
    let path = root.join("entry[1].rs");
    fs::write(&path, b"// existing\nfn a() {}\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    let staged = b"// existing\nfn b() {}\n";
    fs::write(&path, staged).unwrap();
    fs::write(root.join("entry1.rs"), b"fn other() {}\n").unwrap();
    git(root, &["add", "."]);

    let output = run(
        root,
        &["fix", "--staged", "--index-only", "--policy", "all"],
    );
    assert_eq!(git(root, &["show", ":entry[1].rs"]), staged);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn staged_edits_preserve_modes_for_similarly_named_files() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("entry[1].rs"), b"fn a() {} // trim\n").unwrap();
    fs::write(root.join("entry1.rs"), b"fn b() {}\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["update-index", "--chmod=+x", "entry1.rs"]);
    let modes = || {
        String::from_utf8(git(root, &["ls-files", "--stage"]))
            .unwrap()
            .lines()
            .map(|line| line.split_once(' ').unwrap().0.to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(modes(), ["100755", "100644"]);
    let output = run(
        root,
        &["fix", "--staged", "--index-only", "--policy", "all"],
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(modes(), ["100755", "100644"]);
}

fn staged_git_trace() -> Vec<String> {
    let directory = repository();
    let root = directory.path();
    for index in 0..8 {
        fs::write(
            root.join(format!("example{index}.rs")),
            format!("fn f{index}() {{}}\n"),
        )
        .unwrap();
    }
    git(root, &["add", "."]);
    let path = root.join(".git/staged.trace");
    let output = command()
        .current_dir(root)
        .env("PATH", test_path())
        .env("GIT_TRACE", &path)
        .args(["check", "--staged", "--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["files"].as_array().unwrap().len(), 8);
    let commands: Vec<_> = fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter_map(|line| {
            line.split_once("built-in: git ")
                .map(|(_, command)| command.to_owned())
        })
        .collect();
    assert!(
        commands.iter().any(|cmd| cmd.starts_with("diff ")),
        "{commands:?}"
    );
    commands
}

#[test]
fn staged_files_without_comments_skip_line_diffs() {
    let commands = staged_git_trace();
    let diffs = commands
        .iter()
        .filter(|cmd| cmd.starts_with("diff "))
        .count();
    assert_eq!(diffs, 1, "{commands:?}");
}

#[test]
fn staged_modes_come_from_the_path_listing() {
    let commands = staged_git_trace();
    let modes = commands
        .iter()
        .filter(|cmd| cmd.starts_with("ls-files "))
        .count();
    assert_eq!(modes, 0, "{commands:?}");
}

#[test]
fn staged_reads_use_the_listed_object_ids() {
    let commands = staged_git_trace();
    let reads = commands
        .iter()
        .filter(|cmd| cmd.starts_with("cat-file "))
        .collect::<Vec<_>>();
    assert!(!reads.is_empty());
    assert!(
        !reads.iter().any(|cmd| cmd.contains(":example")),
        "{reads:?}"
    );
}

#[test]
fn staged_sizes_share_one_batch() {
    let commands = staged_git_trace();
    let queries = commands
        .iter()
        .filter(|cmd| cmd.starts_with("cat-file -s ") || cmd.starts_with("cat-file --batch-check"))
        .map(String::as_str)
        .collect::<Vec<_>>();
    assert_eq!(queries, ["cat-file --batch-check"]);
}

#[test]
fn staged_contents_share_one_batch() {
    let commands = staged_git_trace();
    let reads = commands
        .iter()
        .filter(|cmd| cmd.starts_with("cat-file ") && !cmd.starts_with("cat-file --batch-check"))
        .map(String::as_str)
        .collect::<Vec<_>>();
    assert_eq!(reads, ["cat-file --batch"]);
}

#[cfg(unix)]
fn staged_fix_with_git(root: &Path, behavior: &str) -> Output {
    use std::os::unix::fs::PermissionsExt;

    let bin = tempfile::tempdir().unwrap();
    let script = bin.path().join("git");
    fs::write(
        &script,
        format!("#!/bin/sh\n{behavior}\nexec \"$REAL_GIT\" \"$@\"\n"),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    command()
        .current_dir(root)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.path().display()))
        .env("REAL_GIT", git_program())
        .args(["fix", "--staged"])
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn staged_fix_rejects_a_size_change_between_batches() {
    let directory = repository();
    let root = directory.path();
    let source = b"let value = 1; // remove\n";
    fs::write(root.join("value.rs"), source).unwrap();
    git(root, &["add", "value.rs"]);
    let output = staged_fix_with_git(
        root,
        r#"if [ "$1" = cat-file ] && [ "$2" = --batch-check ]; then
  read -r oid
  printf '%s blob 1\n' "$oid"
  exit 0
fi"#,
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("staged blob size"));
    assert_eq!(git(root, &["show", ":value.rs"]), source);
    assert_eq!(fs::read(root.join("value.rs")).unwrap(), source);
}

#[cfg(unix)]
#[test]
fn staged_fix_requires_complete_batch_replies_before_writing() {
    let directory = repository();
    let root = directory.path();
    let source = b"let value = 1; // remove\n";
    fs::write(root.join("value.rs"), source).unwrap();
    git(root, &["add", "value.rs"]);
    let replies = [
        ("--batch-check", r#"printf '%s blob %s' "$oid" "$size""#),
        ("--batch-check", r#"printf '%s tree %s\n' "$oid" "$size""#),
        ("--batch-check", r#"printf '%s missing\n' "$oid""#),
        ("--batch-check", r#"printf 'wrong blob %s\n' "$size""#),
        ("--batch", r#"header; printf 'let'"#),
        ("--batch", r#"header; cat value.rs; printf 'X'"#),
        ("--batch", r#"header; cat value.rs; printf '\nextra'"#),
        ("--batch", r#"header; cat value.rs; printf '\n'; exit 3"#),
        ("--batch-check", r#"printf '%s blob +%s\n' "$oid" "$size""#),
    ];
    for (option, reply) in replies {
        let behavior = format!(
            r#"if [ "$1" = cat-file ] && [ "$2" = {option} ]; then
  read -r oid
  size={}
  header() {{ printf '%s blob %s\n' "$oid" "$size"; }}
  {reply}
  exit 0
fi"#,
            source.len()
        );
        let output = staged_fix_with_git(root, &behavior);
        assert_eq!(output.status.code(), Some(2), "{reply}: {output:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("staged blob") || error.contains("git cat-file"),
            "{reply}: {error}"
        );
        assert_eq!(git(root, &["show", ":value.rs"]), source);
        assert_eq!(fs::read(root.join("value.rs")).unwrap(), source);
    }
}

#[cfg(unix)]
#[test]
fn staged_fix_preserves_an_index_updated_during_line_selection() {
    let directory = repository();
    let root = directory.path();
    let path = root.join("value.rs");
    let staged = b"let value = 1; // remove\n";
    let newer = b"let value = 1; // remove\nlet other = 2;\n";
    fs::write(&path, staged).unwrap();
    git(root, &["add", "value.rs"]);
    fs::write(&path, newer).unwrap();
    let output = staged_fix_with_git(
        root,
        r#"case " $* " in
  *" --unified=0 "*) "$REAL_GIT" add -- value.rs || exit 4 ;;
esac"#,
    );
    assert_eq!(git(root, &["show", ":value.rs"]), newer, "{output:?}");
    assert_eq!(fs::read(&path).unwrap(), newer);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("changed"));
}

#[cfg(unix)]
#[test]
fn staged_fix_excludes_other_index_writers_until_the_transaction_ends() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("value.rs"), b"let value = 1; // remove\n").unwrap();
    git(root, &["add", "value.rs"]);
    fs::write(root.join("other.rs"), b"let other = 2;\n").unwrap();
    let output = staged_fix_with_git(
        root,
        r#"if [ "$1" = hash-object ]; then
  if "$REAL_GIT" add -- other.rs 2>/dev/null; then
    exit 5
  fi
  test -f .git/index.lock || exit 6
fi"#,
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(git(root, &["ls-files"]), b"value.rs\n");
    assert_eq!(git(root, &["show", ":value.rs"]), b"let value = 1; \n");
    assert!(!root.join(".git/index.lock").exists());
    git(root, &["add", "other.rs"]);
}

#[cfg(unix)]
#[test]
fn staged_fix_keeps_line_breaks_in_the_selected_index_name() {
    let directory = repository();
    let root = directory.path();
    let source = b"let value = 1; // remove\n";
    fs::write(root.join("value.rs"), source).unwrap();
    git(root, &["add", "value.rs"]);
    let default = root.join(".git/index");
    let original = fs::read(&default).unwrap();
    for suffix in ["\n", "\r", "\r\n"] {
        let selected = root.join(format!(".git/index{suffix}"));
        fs::copy(&default, &selected).unwrap();
        let fixed = command()
            .current_dir(root)
            .env("PATH", test_path())
            .env("GIT_INDEX_FILE", &selected)
            .args(["fix", "--staged", "--index-only"])
            .output()
            .unwrap();
        assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
        assert_eq!(
            fs::read(&default).unwrap(),
            original,
            "changed the default index"
        );
        let staged = common::isolated(git_program())
            .current_dir(root)
            .env("GIT_INDEX_FILE", &selected)
            .args(["show", ":value.rs"])
            .output()
            .unwrap();
        assert!(staged.status.success(), "{staged:?}");
        assert_eq!(staged.stdout, b"let value = 1; \n");
    }
    assert_eq!(fs::read(root.join("value.rs")).unwrap(), source);
}

#[test]
fn staged_fix_obeys_the_lock_of_the_selected_index() {
    let directory = repository();
    let root = directory.path();
    let source = b"let value = 1; // remove\n";
    fs::write(root.join("value.rs"), source).unwrap();
    git(root, &["add", "value.rs"]);
    let index = root.join(".git/alternate.index");
    fs::copy(root.join(".git/index"), &index).unwrap();
    let before = fs::read(&index).unwrap();
    let lock = root.join(".git/alternate.index.lock");
    fs::write(&lock, b"busy").unwrap();
    let fix = || {
        command()
            .current_dir(root)
            .env("PATH", test_path())
            .env("GIT_INDEX_FILE", &index)
            .args(["fix", "--staged", "--index-only"])
            .output()
            .unwrap()
    };
    let blocked = fix();
    assert_eq!(blocked.status.code(), Some(2), "{blocked:?}");
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("alternate.index.lock"));
    assert_eq!(fs::read(&lock).unwrap(), b"busy");
    assert_eq!(fs::read(&index).unwrap(), before);
    fs::remove_file(&lock).unwrap();
    fs::write(root.join(".git/index.lock"), b"unrelated").unwrap();
    let fixed = fix();
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_ne!(fs::read(&index).unwrap(), before);
    assert!(!lock.exists());
    assert_eq!(
        fs::read(root.join(".git/index.lock")).unwrap(),
        b"unrelated"
    );
    assert_eq!(git(root, &["show", ":value.rs"]), source);
    assert_eq!(fs::read(root.join("value.rs")).unwrap(), source);
}

fn staged_from_subdirectory(directory: &Path, args: &[&str]) -> Output {
    command()
        .current_dir(directory)
        .env("PATH", test_path())
        .env("GIT_DIR", "../.git")
        .env("GIT_WORK_TREE", "..")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn staged_batch_reads_resolve_relative_git_directories_at_the_call_site() {
    let directory = repository();
    let root = directory.path();
    let sub = root.join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(root.join("value.rs"), b"let value = 1;\n").unwrap();
    git(root, &["add", "value.rs"]);
    let checked = staged_from_subdirectory(&sub, &["check", "--staged"]);
    assert_eq!(checked.status.code(), Some(0), "{checked:?}");
    assert!(String::from_utf8_lossy(&checked.stderr).contains("1 file"));
}

#[test]
fn staged_line_selection_keeps_the_callers_git_directory() {
    let directory = repository();
    let root = directory.path();
    let sub = root.join("src");
    fs::create_dir(&sub).unwrap();
    fs::write(root.join("v[1].rs"), b"let value = 1; // remove\n").unwrap();
    git(root, &["add", "v[1].rs"]);
    git(root, &["config", "diff.relative", "true"]);
    let preview = staged_from_subdirectory(&sub, &["diff", "--staged"]);
    assert_eq!(preview.status.code(), Some(1), "{preview:?}");
    assert!(String::from_utf8_lossy(&preview.stdout).contains("// remove"));
}

#[test]
fn staged_writes_keep_the_callers_git_directory() {
    let directory = repository();
    let root = directory.path();
    let sub = root.join("src");
    fs::create_dir(&sub).unwrap();
    let source = b"let value = 1; // remove\n";
    fs::write(sub.join("value.rs"), source).unwrap();
    git(root, &["add", "src/value.rs"]);
    let fixed = staged_from_subdirectory(&sub, &["fix", "--staged", "--index-only"]);
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_eq!(git(root, &["ls-files"]), b"src/value.rs\n");
    assert_eq!(git(root, &["show", ":src/value.rs"]), b"let value = 1; \n");
    assert_eq!(fs::read(sub.join("value.rs")).unwrap(), source);
    assert!(!root.join(".git/index.lock").exists());
}

#[test]
fn staged_filenames_stay_root_relative_when_git_prefers_relative_diffs() {
    let directory = repository();
    let root = directory.path();
    let sub = root.join("src");
    fs::create_dir(&sub).unwrap();
    let outside = b"let root = 0; // keep\n";
    fs::write(root.join("value.rs"), outside).unwrap();
    fs::write(sub.join("value.rs"), b"let inner = 1; // remove\n").unwrap();
    git(root, &["add", "value.rs", "src/value.rs"]);
    git(root, &["config", "diff.relative", "true"]);
    let fixed = run(&sub, &["fix", "--staged", "--index-only", "."]);
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_eq!(git(root, &["show", ":value.rs"]), outside);
    assert_eq!(git(root, &["show", ":src/value.rs"]), b"let inner = 1; \n");
}

#[test]
fn staged_line_selection_ignores_display_conversions() {
    let directory = repository();
    let root = directory.path();
    let path = root.join("value.rs");
    fs::write(root.join(".gitattributes"), b"*.rs diff=summary\n").unwrap();
    git(
        root,
        &["config", "diff.summary.textconv", "git hash-object"],
    );
    fs::write(&path, b"let old = 1; // existing\n").unwrap();
    git(root, &["add", "value.rs"]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(
        &path,
        b"let old = 1; // existing\nlet added = 2; // remove\n",
    )
    .unwrap();
    git(root, &["add", "value.rs"]);
    let fixed = run(root, &["fix", "--staged", "--index-only"]);
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_eq!(
        git(root, &["show", ":value.rs"]),
        b"let old = 1; // existing\nlet added = 2; \n"
    );
}

#[test]
fn staged_line_selection_ignores_external_diff_output() {
    let directory = repository();
    let root = directory.path();
    git(root, &["config", "diff.external", "git --version"]);
    fs::write(root.join("value.rs"), b"let value = 1; // remove\n").unwrap();
    git(root, &["add", "value.rs"]);
    let fixed = run(root, &["fix", "--staged", "--index-only"]);
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_eq!(git(root, &["show", ":value.rs"]), b"let value = 1; \n");
}

#[test]
fn staged_line_selection_excludes_context_between_hunks() {
    let directory = repository();
    let root = directory.path();
    let path = root.join("value.rs");
    git(root, &["config", "diff.interHunkContext", "3"]);
    fs::write(&path, b"let middle = 1; // existing\n").unwrap();
    git(root, &["add", "value.rs"]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(
        &path,
        b"let first = 0; // drop\nlet middle = 1; // existing\nlet last = 2; // drop\n",
    )
    .unwrap();
    git(root, &["add", "value.rs"]);
    let fixed = run(root, &["fix", "--staged", "--index-only"]);
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_eq!(
        git(root, &["show", ":value.rs"]),
        b"let first = 0; \nlet middle = 1; // existing\nlet last = 2; \n"
    );
}

fn tracked_source_for_move(contents: &[u8], detection: &str) -> TempDir {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("before.rs"), contents).unwrap();
    git(root, &["config", "diff.renames", detection]);
    git(root, &["add", "before.rs"]);
    git(root, &["commit", "-qm", "base"]);
    directory
}

#[test]
fn staged_rename_leaves_unchanged_lines_alone() {
    let source = b"let value = 1; // already committed\n";
    let directory = tracked_source_for_move(source, "true");
    let root = directory.path();
    git(root, &["mv", "before.rs", "after.rs"]);
    assert!(git(root, &["diff", "--cached", "--name-status"]).starts_with(b"R100"));
    let fixed = run(root, &["fix", "--staged", "--policy", "all"]);
    assert_eq!(fixed.status.code(), Some(0), "{fixed:?}");
    assert_eq!(git(root, &["show", ":after.rs"]), source);
    assert_eq!(fs::read(root.join("after.rs")).unwrap(), source);
}

#[test]
fn staged_rename_only_edits_added_lines() {
    let original = "let value = 1; // existing\nlet other = value + 2;\n";
    let staged = format!("{original}let added = 3; // remove\n");
    let directory = tracked_source_for_move(original.as_bytes(), "true");
    let root = directory.path();
    git(root, &["mv", "before.rs", "after.rs"]);
    fs::write(root.join("after.rs"), &staged).unwrap();
    git(root, &["add", "after.rs"]);
    assert!(git(root, &["diff", "--cached", "--name-status"]).starts_with(b"R"));
    let fixed = run(
        root,
        &["fix", "--staged", "--index-only", "--policy", "all"],
    );
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    let updated = String::from_utf8(git(root, &["show", ":after.rs"])).unwrap();
    assert_eq!(updated, format!("{original}let added = 3; \n"));
    assert_eq!(fs::read_to_string(root.join("after.rs")).unwrap(), staged);
}

#[test]
fn staged_path_filters_preserve_the_source_of_a_rename() {
    let original = "let value = 1; // keep\nlet other = value + 2;\n";
    let directory = tracked_source_for_move(original.as_bytes(), "true");
    let root = directory.path();
    git(root, &["mv", "before.rs", "after[1].rs"]);
    let staged = format!("{original}let added = 3; // remove\n");
    let unrelated = b"let new = 4; // outside\n";
    fs::write(root.join("after[1].rs"), &staged).unwrap();
    fs::write(root.join("after1.rs"), unrelated).unwrap();
    git(root, &["add", "."]);
    let fixed = run(
        root,
        &[
            "fix",
            "--staged",
            "--index-only",
            "--policy",
            "all",
            ":(literal)after[1].rs",
        ],
    );
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    let updated = String::from_utf8(git(root, &["show", ":after[1].rs"])).unwrap();
    assert_eq!(updated, format!("{original}let added = 3; \n"));
    assert_eq!(git(root, &["show", ":after1.rs"]), unrelated);
    assert_eq!(
        fs::read_to_string(root.join("after[1].rs")).unwrap(),
        staged
    );
}

#[test]
fn staged_copies_preserve_comments_in_inherited_lines() {
    let original = "let value = 1; // existing\nlet other = value + 2;\n";
    let directory = tracked_source_for_move(original.as_bytes(), "copies");
    let root = directory.path();
    let source = format!("{original}let source = 3; // outside\n");
    let copied = format!("{original}let added = 4; // remove\n");
    fs::write(root.join("before.rs"), &source).unwrap();
    fs::write(root.join("copied.rs"), &copied).unwrap();
    git(root, &["add", "."]);
    assert!(
        String::from_utf8(git(root, &["diff", "--cached", "--name-status"]))
            .unwrap()
            .lines()
            .any(|line| line.starts_with('C'))
    );
    let fixed = run(
        root,
        &[
            "fix",
            "--staged",
            "--index-only",
            "--policy",
            "all",
            "copied.rs",
        ],
    );
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    let updated = String::from_utf8(git(root, &["show", ":copied.rs"])).unwrap();
    assert_eq!(updated, format!("{original}let added = 4; \n"));
    assert_eq!(git(root, &["show", ":before.rs"]), source.as_bytes());
    assert_eq!(fs::read_to_string(root.join("copied.rs")).unwrap(), copied);
}

fn assert_staged_filter(variable: &str, pattern: &str) {
    let directory = repository();
    let root = directory.path();
    fs::create_dir_all(root.join("src/deep")).unwrap();
    let original = b"fn test() {} // remove\n";
    fs::write(root.join("src/value.rs"), original).unwrap();
    fs::write(root.join("src/deep/other.rs"), original).unwrap();
    git(root, &["add", "."]);
    let fixed = command()
        .current_dir(root)
        .env("PATH", test_path())
        .env(variable, "1")
        .args([
            "fix",
            "--staged",
            "--index-only",
            "--policy",
            "all",
            pattern,
        ])
        .output()
        .unwrap();
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_eq!(git(root, &["show", ":src/value.rs"]), b"fn test() {} \n");
    assert_eq!(git(root, &["show", ":src/deep/other.rs"]), original);
    assert_eq!(fs::read(root.join("src/value.rs")).unwrap(), original);
}

#[test]
fn staged_glob_pathspecs_limit_the_filter_to_one_directory() {
    assert_staged_filter("GIT_GLOB_PATHSPECS", "src/*.rs");
}

#[test]
fn staged_case_insensitive_pathspecs_select_the_original_spelling() {
    assert_staged_filter("GIT_ICASE_PATHSPECS", "SRC/VALUE.RS");
}

#[test]
fn staged_line_selection_ignores_git_diff_opts() {
    let directory = repository();
    let root = directory.path();
    let path = root.join("value.rs");
    fs::write(&path, "let value = 1; // existing\n").unwrap();
    git(root, &["add", "value.rs"]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(
        &path,
        "let value = 1; // existing\nlet added = 2; // drop\n",
    )
    .unwrap();
    git(root, &["add", "value.rs"]);
    let fixed = command()
        .current_dir(root)
        .env("PATH", test_path())
        .env("GIT_DIFF_OPTS", "--unified=10")
        .args(["fix", "--staged", "--index-only", "--policy", "all"])
        .output()
        .unwrap();
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    let updated = String::from_utf8(git(root, &["show", ":value.rs"])).unwrap();
    assert_eq!(updated, "let value = 1; // existing\nlet added = 2; \n");
}

#[test]
fn staged_tidy_leaves_paragraphs_crossing_unchanged_lines_intact() {
    let original = "/// Original sentence. Existing note.\n";
    let new = "/// Added sentence. Added note.\n";
    let separator = "fn documented() {}\n";
    let old = format!("{original}{separator}");
    for (first, second) in [(new, original), (original, new)] {
        let directory = tracked_source_for_move(old.as_bytes(), "true");
        let root = directory.path();
        let file = root.join("before.rs");
        fs::write(
            root.join(".ocomment.toml"),
            "version = 1\n[style]\nwrap = 'sentence'\n",
        )
        .unwrap();
        let staged = format!("{first}{second}{separator}/// One. Two.\n");
        let expected = format!("{first}{second}{separator}/// One.\n/// Two.\n");
        fs::write(&file, &staged).unwrap();
        git(root, &["add", "before.rs"]);
        let preview = run(root, &["diff", "--tidy", "--staged"]);
        assert_eq!(preview.status.code(), Some(1), "{preview:?}");
        let diff = String::from_utf8(preview.stdout).unwrap();
        assert!(diff.contains("+/// Two."), "{diff}");
        assert!(!diff.contains("-/// Original"), "{diff}");
        let fixed = run(root, &["fix", "--tidy", "--staged", "--index-only"]);
        assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
        assert_eq!(git(root, &["show", ":before.rs"]), expected.as_bytes());
        assert_eq!(fs::read(&file).unwrap(), staged.as_bytes());
        let clean = run(root, &["diff", "--tidy", "--staged"]);
        assert!(clean.status.success(), "{clean:?}");
        assert!(clean.stdout.is_empty(), "{clean:?}");
    }
}

#[test]
fn staged_fix_does_not_stage_unrelated_working_tree_changes() {
    let directory = repository();
    let path = directory.path().join("partial stage.rs");
    fs::write(&path, b"let a = 1; // existing\nlet b = 2;\n").unwrap();
    git(directory.path(), &["add", "partial stage.rs"]);
    git(
        directory.path(),
        &["commit", "--quiet", "--message", "base"],
    );

    fs::write(&path, b"let a = 1; // existing\nlet b = 2; // staged\n").unwrap();
    git(directory.path(), &["add", "partial stage.rs"]);
    fs::write(
        &path,
        b"let a = 1; // existing\nlet b = 2; // staged\nlet c = 3; // unstaged\n",
    )
    .unwrap();

    let output = run(directory.path(), &["fix", "--staged"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let staged = git(directory.path(), &["show", ":partial stage.rs"]);
    assert_eq!(staged, b"let a = 1; // existing\nlet b = 2; \n");
    assert_eq!(
        fs::read(&path).unwrap(),
        b"let a = 1; // existing\nlet b = 2; \nlet c = 3; // unstaged\n"
    );
    let unstaged =
        String::from_utf8(git(directory.path(), &["diff", "--", "partial stage.rs"])).unwrap();
    assert!(unstaged.contains("// unstaged"));
    let cached = String::from_utf8(git(
        directory.path(),
        &["diff", "--cached", "--", "partial stage.rs"],
    ))
    .unwrap();
    assert!(!cached.contains("// unstaged"));
}

#[test]
fn staged_haskell_retry_preserves_changes_outside_the_edit_context() {
    let directory = repository();
    let root = directory.path();
    let source = root.join("Math.hs");
    let other = root.join("Main.hs");
    let prefix = "{-# LANGUAGE LambdaCase #-}\nmodule Math where\nx = 1 ";
    let suffix = "\ny = x + 1\nz = x + 2\nw = x + 3\n";
    let staged = format!("{prefix}-- remove{suffix}lastValue = 4\n");
    let partial = format!("\n{prefix}-- remove{suffix}lastValue = 5\n");
    let second = b"module Main where\nmain = pure () -- remove\n";
    fs::write(&source, &staged).unwrap();
    fs::write(&other, second).unwrap();
    git(root, &["add", "Math.hs", "Main.hs"]);

    let conflict = partial.replace("-- remove", "-- local edit");
    fs::write(&source, &conflict).unwrap();
    let lock = root.join(".git/index.lock");
    fs::write(&lock, b"busy").unwrap();
    for reason in ["Git index is locked", "make the staged fix ambiguous"] {
        let result = run(root, &["fix", "--staged"]);
        assert_eq!(result.status.code(), Some(2));
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(reason),
            "{result:?}"
        );
        assert_eq!(fs::read_to_string(&source).unwrap(), conflict);
        assert_eq!(fs::read(&other).unwrap(), second);
        assert_eq!(git(root, &["show", ":Math.hs"]), staged.as_bytes());
        assert_eq!(git(root, &["show", ":Main.hs"]), second);
        if lock.exists() {
            assert_eq!(fs::read(&lock).unwrap(), b"busy");
            fs::remove_file(&lock).unwrap();
        }
    }

    fs::write(&source, &partial).unwrap();
    let result = run(root, &["fix", "--staged"]);
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert_eq!(
        fs::read_to_string(&source).unwrap(),
        partial.replace("-- remove", "")
    );
    assert_eq!(
        git(root, &["show", ":Math.hs"]),
        staged.replace("-- remove", "").as_bytes()
    );
    assert_eq!(
        fs::read(&other).unwrap(),
        b"module Main where\nmain = pure () \n"
    );
    assert_eq!(git(root, &["show", ":Main.hs"]), fs::read(other).unwrap());
}

#[test]
fn staged_runs_honour_the_files_exclude_globs() {
    let directory = repository();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\nexclude = [\"vendor/**\"]\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join("vendor")).unwrap();
    fs::create_dir(directory.path().join("src")).unwrap();
    fs::write(
        directory.path().join("vendor/x.rs"),
        b"let a = 1; // vendored\n",
    )
    .unwrap();
    fs::write(directory.path().join("src/y.rs"), b"let b = 2; // ours\n").unwrap();
    git(directory.path(), &["add", "vendor/x.rs", "src/y.rs"]);

    let checked = run(directory.path(), &["check", "--staged"]);
    let report = String::from_utf8(checked.stdout).unwrap();
    assert_eq!(
        checked.status.code(),
        Some(1),
        "`check --staged` said:\n{report}"
    );
    assert!(report.contains("src/y.rs"), "{report}");
    assert!(
        !report.contains("vendor/x.rs"),
        "an excluded path was reported:\n{report}"
    );

    let fixed = run(directory.path(), &["fix", "--staged"]);
    assert_eq!(
        fixed.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        git(directory.path(), &["show", ":vendor/x.rs"]),
        b"let a = 1; // vendored\n",
        "an excluded blob was rewritten"
    );
    assert_eq!(
        git(directory.path(), &["show", ":src/y.rs"]),
        b"let b = 2; \n"
    );
}

#[test]
fn staged_runs_honour_the_files_include_globs() {
    let directory = repository();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\ninclude = [\"src/**\"]\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join("vendor")).unwrap();
    fs::create_dir(directory.path().join("src")).unwrap();
    fs::write(
        directory.path().join("vendor/x.rs"),
        b"let a = 1; // vendored\n",
    )
    .unwrap();
    fs::write(directory.path().join("src/y.rs"), b"let b = 2; // ours\n").unwrap();
    git(directory.path(), &["add", "vendor/x.rs", "src/y.rs"]);

    let checked = run(directory.path(), &["check", "--staged"]);
    let report = String::from_utf8(checked.stdout).unwrap();
    assert_eq!(
        checked.status.code(),
        Some(1),
        "`check --staged` said:\n{report}"
    );
    assert!(report.contains("src/y.rs"), "{report}");
    assert!(
        !report.contains("vendor/x.rs"),
        "a path outside the include list was reported:\n{report}"
    );
}

#[test]
fn staged_globs_stay_root_relative_from_a_subdirectory() {
    let directory = repository();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\nexclude = [\"vendor/**\"]\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join("vendor")).unwrap();
    fs::create_dir(directory.path().join("src")).unwrap();
    fs::write(
        directory.path().join("vendor/x.rs"),
        b"let a = 1; // vendored\n",
    )
    .unwrap();
    fs::write(directory.path().join("src/y.rs"), b"let b = 2; // ours\n").unwrap();
    git(directory.path(), &["add", "vendor/x.rs", "src/y.rs"]);

    let checked = run(&directory.path().join("src"), &["check", "--staged"]);
    let report = String::from_utf8(checked.stdout).unwrap();
    assert_eq!(
        checked.status.code(),
        Some(1),
        "`check --staged` said:\n{report}"
    );
    assert!(report.contains("src/y.rs"), "{report}");
    assert!(
        !report.contains("vendor/x.rs"),
        "an excluded path was reported from a subdirectory:\n{report}"
    );
}

#[test]
fn staged_runs_honour_the_hidden_and_size_limits() {
    let directory = repository();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\nmax_size = 20\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join(".hidden")).unwrap();
    fs::create_dir(directory.path().join("src")).unwrap();
    fs::write(directory.path().join(".hidden/x.rs"), b"let a = 1; // x\n").unwrap();
    fs::write(
        directory.path().join("big.rs"),
        b"let big = 3; // past the limit\n",
    )
    .unwrap();
    fs::write(directory.path().join("src/y.rs"), b"let b = 2; // ours\n").unwrap();
    git(
        directory.path(),
        &["add", ".hidden/x.rs", "big.rs", "src/y.rs"],
    );

    let checked = run(directory.path(), &["check", "--staged"]);
    let report = String::from_utf8(checked.stdout).unwrap();
    let summary = String::from_utf8(checked.stderr).unwrap();
    assert_eq!(
        checked.status.code(),
        Some(1),
        "`check --staged` said:\n{report}{summary}"
    );
    assert!(report.contains("src/y.rs"), "{report}");
    assert!(
        !report.contains(".hidden/x.rs"),
        "a hidden staged path was reported while `hidden` is off:\n{report}"
    );
    assert!(
        !report.contains("big.rs"),
        "a staged blob past `max_size` was reported:\n{report}"
    );
    assert!(
        summary.contains("1 file skipped (too large: 1"),
        "the oversized staged blob was passed over silently:\n{summary}"
    );

    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\nmax_size = 20\nhidden = true\n",
    )
    .unwrap();
    let visible = run(directory.path(), &["check", "--staged"]);
    let report = String::from_utf8(visible.stdout).unwrap();
    assert_eq!(
        visible.status.code(),
        Some(1),
        "`check --staged` said:\n{report}"
    );
    assert!(
        report.contains(".hidden/x.rs"),
        "`hidden = true` did not reach the staged run:\n{report}"
    );
    assert!(
        !report.contains("big.rs"),
        "`hidden = true` also lifted the size limit:\n{report}"
    );
}

#[test]
fn staged_paths_the_caller_names_bypass_the_hidden_and_size_limits() {
    let directory = repository();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\nmax_size = 20\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join(".hidden")).unwrap();
    fs::write(directory.path().join(".hidden/x.rs"), b"let a = 1; // x\n").unwrap();
    fs::write(
        directory.path().join("big.rs"),
        b"let big = 3; // past the limit\n",
    )
    .unwrap();
    git(directory.path(), &["add", ".hidden/x.rs", "big.rs"]);

    for named in [".hidden/x.rs", "big.rs"] {
        let checked = run(directory.path(), &["check", "--staged", named]);
        let report = String::from_utf8(checked.stdout).unwrap();
        assert_eq!(
            checked.status.code(),
            Some(1),
            "`check --staged {named}` said:\n{report}{}",
            String::from_utf8_lossy(&checked.stderr)
        );
        assert!(
            report.contains(named),
            "the caller named {named} and it was filtered out anyway:\n{report}"
        );
    }

    let named_directory = run(directory.path(), &["check", "--staged", ".hidden"]);
    let report = String::from_utf8(named_directory.stdout).unwrap();
    assert_eq!(named_directory.status.code(), Some(1), "{report}");
    assert!(
        report.contains(".hidden/x.rs"),
        "a staged path under a named directory was filtered out:\n{report}"
    );

    let bare = run(directory.path(), &["check", "--staged"]);
    let report = String::from_utf8(bare.stdout).unwrap();
    assert_eq!(
        bare.status.code(),
        Some(0),
        "a bare staged run reported a hidden or oversized path:\n{report}"
    );
    assert!(!report.contains(".hidden/x.rs"), "{report}");
    assert!(!report.contains("big.rs"), "{report}");
}

#[test]
fn a_staged_pathspec_names_its_paths_however_it_is_spelled() {
    let directory = repository();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\nmax_size = 20\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join(".hidden")).unwrap();
    fs::write(directory.path().join(".hidden/x.rs"), b"let a = 1; // x\n").unwrap();
    git(directory.path(), &["add", ".hidden/x.rs"]);

    let absolute = directory.path().join(".hidden/x.rs");
    let named = run(
        directory.path(),
        &["check", "--staged", absolute.to_str().unwrap()],
    );
    let report = String::from_utf8(named.stdout).unwrap();
    assert_eq!(
        named.status.code(),
        Some(1),
        "an absolute staged pathspec named nothing:\n{report}"
    );
    assert!(report.contains(".hidden/x.rs"), "{report}");

    let expanded = run(directory.path(), &["check", "--staged", ".hidden/*.rs"]);
    let report = String::from_utf8(expanded.stdout).unwrap();
    assert_eq!(
        expanded.status.code(),
        Some(1),
        "a wildcard staged pathspec named nothing:\n{report}"
    );
    assert!(report.contains(".hidden/x.rs"), "{report}");
}

fn repository_with_limits() -> TempDir {
    let directory = repository();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\nmax_size = 20\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join(".hidden")).unwrap();
    fs::create_dir(directory.path().join("src")).unwrap();
    fs::write(directory.path().join(".hidden/x.rs"), b"let a = 1; // x\n").unwrap();
    fs::write(
        directory.path().join("wide.rs"),
        b"let wide = 3; // past the limit\n",
    )
    .unwrap();
    fs::write(directory.path().join("src/y.rs"), b"let b = 2; // ours\n").unwrap();
    fs::write(
        directory.path().join("src/tall.rs"),
        b"let tall = 4; // past the limit\n",
    )
    .unwrap();
    git(
        directory.path(),
        &["add", ".hidden/x.rs", "wide.rs", "src/y.rs", "src/tall.rs"],
    );
    directory
}

#[test]
fn staged_fixes_apply_exclusions_to_the_requested_paths() {
    let directory = repository_with_limits();
    let root = directory.path();
    let fixed = run(
        root,
        &[
            "fix",
            "--staged",
            "--index-only",
            "--policy",
            "all",
            "src",
            ":(exclude)src/tall.rs",
        ],
    );
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_eq!(git(root, &["show", ":src/y.rs"]), b"let b = 2; \n");
    for path in ["src/tall.rs", ".hidden/x.rs", "wide.rs"] {
        assert_eq!(
            git(root, &["show", &format!(":{path}")]),
            fs::read(root.join(path)).unwrap(),
            "{path}"
        );
    }
}

#[test]
fn staged_root_and_exclusion_filters_preserve_implicit_limits() {
    let directory = repository_with_limits();
    let root = directory.path();
    let bare = run(root, &["check", "--staged"]);
    assert_eq!(bare.status.code(), Some(1));
    for filters in [
        &["check", "--staged", ":!absent.rs"][..],
        &["check", "--staged", ".", ":(exclude)absent.rs"],
        &["check", "--staged", ":"],
        &["check", "--staged", ":/"],
        &["check", "--staged", ":(top)"],
        &["check", "--staged", ":."],
    ] {
        assert_eq!(run(root, filters), bare, "{filters:?}");
    }
}

#[cfg(unix)]
#[test]
fn staged_root_magic_respects_the_literal_pathspec_setting() {
    let directory = repository_with_limits();
    let root = directory.path();
    fs::create_dir(root.join(":")).unwrap();
    fs::write(root.join(":/wide.rs"), b"fn test() {} // over the limit\n").unwrap();
    git(root, &["add", "./:/wide.rs"]);
    for (flag, literal) in [("yes", true), ("0", false)] {
        let checked = command()
            .current_dir(root)
            .env("PATH", test_path())
            .env("GIT_LITERAL_PATHSPECS", flag)
            .args(["check", "--staged", ":", "--format", "human"])
            .output()
            .unwrap();
        assert_eq!(checked.status.code(), Some(1), "{checked:?}");
        let report = String::from_utf8(checked.stdout).unwrap();
        assert_eq!(report.contains(":/wide.rs"), literal, "{report}");
        assert_eq!(report.contains("src/y.rs"), !literal, "{report}");
    }
}

#[test]
fn a_staged_pathspec_is_resolved_where_it_was_typed() {
    let directory = repository_with_limits();

    let checked = run(&directory.path().join("src"), &["check", "--staged", "."]);
    let report = String::from_utf8(checked.stdout).unwrap();
    assert_eq!(
        checked.status.code(),
        Some(1),
        "`check --staged .` from a subdirectory said:\n{report}"
    );
    assert!(report.contains("src/y.rs"), "{report}");
    assert!(
        report.contains("src/tall.rs"),
        "`.` named the subtree and the size limit was applied to it anyway:\n{report}"
    );
    assert!(
        !report.contains(".hidden/x.rs") && !report.contains("wide.rs"),
        "`.` typed in src/ reached outside it:\n{report}"
    );
}

#[test]
fn a_whole_tree_staged_pathspec_keeps_the_project_limits() {
    let directory = repository_with_limits();

    let whole_tree = run(directory.path(), &["check", "--staged", "."]);
    let report = String::from_utf8(whole_tree.stdout).unwrap();
    let summary = String::from_utf8(whole_tree.stderr).unwrap();
    assert_eq!(
        whole_tree.status.code(),
        Some(1),
        "`check --staged .` said:\n{report}{summary}"
    );
    assert!(report.contains("src/y.rs"), "{report}");
    assert!(
        !report.contains(".hidden/x.rs"),
        "a bare `.` lifted `hidden` from the whole tree:\n{report}"
    );
    assert!(
        !report.contains("wide.rs") && !report.contains("src/tall.rs"),
        "a bare `.` lifted `max_size` from the whole tree:\n{report}"
    );
    assert!(
        summary.contains("2 files skipped (too large: 2"),
        "the oversized staged blobs were passed over silently:\n{summary}"
    );

    let bare = run(directory.path(), &["check", "--staged"]);
    assert_eq!(bare.status.code(), whole_tree.status.code());
    assert_eq!(
        String::from_utf8(bare.stdout).unwrap(),
        report,
        "`check --staged .` and `check --staged` disagreed about the same tree"
    );
    assert_eq!(String::from_utf8(bare.stderr).unwrap(), summary);
}

#[test]
fn a_named_staged_path_without_a_scanner_gets_its_own_line() {
    let directory = repository();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    git(directory.path(), &["add", "notes.unknownext"]);

    let named = run(directory.path(), &["check", "--staged", "notes.unknownext"]);
    let report = String::from_utf8(named.stdout).unwrap();
    assert_eq!(named.status.code(), Some(0), "{report}");
    assert!(
        report.contains(&format!("notes.unknownext: skipped: {NO_LANGUAGE}")),
        "a staged path the caller named was passed over without a word:\n{report}"
    );

    let bare = run(directory.path(), &["check", "--staged"]);
    let folded = String::from_utf8(bare.stdout).unwrap();
    assert!(
        !folded.contains("notes.unknownext: skipped"),
        "a staged path nobody named was listed per file:\n{folded}"
    );
}

#[test]
fn staged_blobs_without_a_scanner_are_counted_in_the_summary() {
    let directory = repository();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    fs::write(directory.path().join("image.dat"), b"\x89PNG\0\r\n").unwrap();
    fs::write(directory.path().join("y.rs"), b"let b = 2; // ours\n").unwrap();
    git(
        directory.path(),
        &["add", "notes.unknownext", "image.dat", "y.rs"],
    );

    let checked = run(directory.path(), &["check", "--staged"]);
    let report = String::from_utf8(checked.stdout).unwrap();
    let summary = String::from_utf8(checked.stderr).unwrap();
    assert_eq!(
        checked.status.code(),
        Some(1),
        "`check --staged` said:\n{report}{summary}"
    );
    assert!(report.contains("y.rs"), "{report}");
    assert!(
        summary.contains("2 files skipped (binary: 1, unknown language: 1"),
        "the staged blobs nothing could read were passed over silently:\n{summary}"
    );
    assert!(
        !report.contains("notes.unknownext") && !report.contains("image.dat"),
        "a folded skip was reported per file:\n{report}"
    );

    let verbose = run(directory.path(), &["check", "--staged", "-v"]);
    let listed = String::from_utf8(verbose.stdout).unwrap();
    assert!(
        listed.contains(&format!("notes.unknownext: skipped: {NO_LANGUAGE}")),
        "-v did not list the staged path with no language:\n{listed}"
    );
    assert!(
        listed.contains("image.dat: skipped: binary file (NUL byte)"),
        "-v did not list the staged binary blob:\n{listed}"
    );
}

#[cfg(unix)]
#[test]
fn staged_symlinks_and_gitlinks_are_skipped_by_index_mode() {
    use std::os::unix::fs::symlink;

    let directory = repository();
    fs::write(directory.path().join("seed.rs"), b"let seed = 1;\n").unwrap();
    git(directory.path(), &["add", "seed.rs"]);
    git(
        directory.path(),
        &["commit", "--quiet", "--message", "seed"],
    );
    fs::write(
        directory.path().join("target.rs"),
        b"let value = 1; // target comment\n",
    )
    .unwrap();
    symlink("target.rs", directory.path().join("link.rs")).unwrap();
    git(directory.path(), &["add", "link.rs"]);
    let head = String::from_utf8(git(directory.path(), &["rev-parse", "HEAD"]))
        .unwrap()
        .trim()
        .to_owned();
    let cacheinfo = format!("160000,{head},vendor");
    git(
        directory.path(),
        &["update-index", "--add", "--cacheinfo", &cacheinfo],
    );
    let before = git(directory.path(), &["ls-files", "-s", "-z"]);

    for (path, reason) in [
        ("link.rs", "symbolic link"),
        ("vendor", "Git submodule link"),
    ] {
        let checked = run(directory.path(), &["check", "--staged", path]);
        assert_eq!(
            checked.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&checked.stderr)
        );
        assert!(
            String::from_utf8_lossy(&checked.stdout).contains(reason),
            "{}",
            String::from_utf8_lossy(&checked.stdout)
        );
    }

    let fixed = run(directory.path(), &["fix", "--staged"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(git(directory.path(), &["ls-files", "-s", "-z"]), before);
    assert!(
        directory
            .path()
            .join("link.rs")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[test]
fn staged_tidy_does_not_treat_unplanned_removals_as_write_conflicts() {
    let directory = tracked_source_for_move(b"/* old\nunchanged\n*/\n", "true");
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        "version = 1\n[style]\nspace_after_marker = true\n",
    )
    .unwrap();
    let file = root.join("before.rs");
    let staged = b"/* edited\nunchanged\n*/\n///Public interface\n";
    fs::write(&file, staged).unwrap();
    git(root, &["add", "before.rs"]);
    let preview = run(root, &["diff", "--staged", "--tidy"]);
    assert_eq!(preview.status.code(), Some(1), "{preview:?}");
    assert!(String::from_utf8_lossy(&preview.stdout).contains("+/// Public interface"));
    let fix = run(root, &["fix", "--staged", "--tidy", "--index-only"]);
    assert_eq!(fix.status.code(), Some(1), "{fix:?}");
    assert_eq!(
        git(root, &["show", ":before.rs"]),
        b"/* edited\nunchanged\n*/\n/// Public interface\n"
    );
    assert_eq!(fs::read(&file).unwrap(), staged);
    let clean = run(root, &["diff", "--staged", "--tidy"]);
    assert!(clean.status.success(), "{clean:?}");
    assert!(clean.stdout.is_empty(), "{clean:?}");
}

#[test]
fn staged_fix_refuses_to_remove_an_unchanged_block_suffix() {
    for (name, open, close) in [("example.c", "/*", "*/"), ("example.html", "<!--", "-->")] {
        let directory = repository();
        let root = directory.path();
        let file = root.join(name);
        let base = format!("{open} old\nunchanged\n{close}\n");
        fs::write(&file, base).unwrap();
        git(root, &["add", name]);
        git(root, &["commit", "-qm", "base"]);
        let edited = format!("{open} new\nunchanged\n{close}\n{open} independent {close}\n");
        fs::write(&file, &edited).unwrap();
        git(root, &["add", name]);
        for layout in ["lines", "columns", "compact"] {
            for operation in ["diff", "fix"] {
                let result = run(
                    root,
                    &[
                        operation,
                        "--staged",
                        "--policy",
                        "all",
                        "--force-invalid",
                        "--layout",
                        layout,
                    ],
                );
                assert_eq!(result.status.code(), Some(2), "{name} {layout} {result:?}");
                let stdout = String::from_utf8(result.stdout).unwrap();
                assert!(stdout.contains("staged-existing-block-comment"), "{stdout}");
                assert!(!stdout.contains("-unchanged"), "{stdout}");
                assert_eq!(git(root, &["show", &format!(":{name}")]), edited.as_bytes());
                assert_eq!(fs::read(&file).unwrap(), edited.as_bytes());
            }
        }
    }
}

#[test]
fn staged_fix_stops_on_existing_block_comment_interior() {
    let directory = repository();
    let path = directory.path().join("block.c");
    fs::write(&path, b"/* existing\nbase\n*/\nint x;\n").unwrap();
    git(directory.path(), &["add", "block.c"]);
    git(
        directory.path(),
        &["commit", "--quiet", "--message", "base"],
    );
    let staged_source = b"/* existing\nbase\nadded\n*/\nint x;\n";
    fs::write(&path, staged_source).unwrap();
    git(directory.path(), &["add", "block.c"]);
    let before_index = git(directory.path(), &["show", ":block.c"]);

    let output = run(directory.path(), &["fix", "--staged"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stdout).contains("staged-existing-block-comment"));
    assert_eq!(git(directory.path(), &["show", ":block.c"]), before_index);
    assert_eq!(fs::read(path).unwrap(), staged_source);
}

#[test]
fn staged_new_rename_delete_and_unusual_paths_are_handled_from_index_blobs() {
    let directory = repository();
    fs::write(directory.path().join("renamed.rs"), b"let base = 1;\n").unwrap();
    fs::write(directory.path().join("deleted.rs"), b"let deleted = 1;\n").unwrap();
    git(directory.path(), &["add", "."]);
    git(
        directory.path(),
        &["commit", "--quiet", "--message", "base"],
    );

    git(directory.path(), &["mv", "renamed.rs", "renamed target.rs"]);
    fs::write(
        directory.path().join("renamed target.rs"),
        b"let base = 1;\nlet renamed = 2; // staged rename\n",
    )
    .unwrap();
    git(directory.path(), &["add", "renamed target.rs"]);
    fs::remove_file(directory.path().join("deleted.rs")).unwrap();
    git(directory.path(), &["add", "deleted.rs"]);
    let unusual = if cfg!(windows) {
        "odd 名前.rs"
    } else {
        "odd\n名前.rs"
    };
    fs::write(
        directory.path().join(unusual),
        b"let new = 1; // new file\n",
    )
    .unwrap();
    git(directory.path(), &["add", unusual]);

    let output = run(directory.path(), &["fix", "--staged", "--index-only"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        git(directory.path(), &["show", ":renamed target.rs"]),
        b"let base = 1;\nlet renamed = 2; \n"
    );
    assert_eq!(
        git(directory.path(), &["show", &format!(":{unusual}")]),
        b"let new = 1; \n"
    );
    assert_eq!(
        fs::read(directory.path().join("renamed target.rs")).unwrap(),
        b"let base = 1;\nlet renamed = 2; // staged rename\n"
    );
    assert_eq!(
        fs::read(directory.path().join(unusual)).unwrap(),
        b"let new = 1; // new file\n"
    );
}

#[cfg(unix)]
#[test]
fn staged_non_utf8_paths_remain_os_native() {
    use std::os::unix::ffi::OsStrExt;

    let directory = repository();
    let Some(name) = write_non_utf8_file(
        directory.path(),
        b"non-\xff.rs",
        b"let value = 1; // remove\n",
    ) else {
        return;
    };
    git_with_path(directory.path(), &["add", "--"], &name);

    let output = run(directory.path(), &["fix", "--staged", "--index-only"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut specification = std::ffi::OsString::from(":");
    specification.push(&name);
    assert_eq!(
        git_with_path(
            directory.path(),
            &["cat-file", "blob"],
            specification.as_os_str()
        ),
        b"let value = 1; \n"
    );
    assert_eq!(name.as_bytes(), b"non-\xff.rs");
}

#[test]
fn ambiguous_staged_mapping_changes_nothing_and_suggests_index_only() {
    let directory = repository();
    let path = directory.path().join("ambiguous.rs");
    fs::write(&path, b"let base = 1;\n").unwrap();
    git(directory.path(), &["add", "ambiguous.rs"]);
    git(
        directory.path(),
        &["commit", "--quiet", "--message", "base"],
    );

    let staged = b"let base = 1;\nlet staged = 2; // remove\n";
    fs::write(&path, staged).unwrap();
    git(directory.path(), &["add", "ambiguous.rs"]);
    let working = [staged.as_slice(), staged.as_slice()].concat();
    fs::write(&path, &working).unwrap();
    let before_index = git(directory.path(), &["show", ":ambiguous.rs"]);

    let output = run(directory.path(), &["fix", "--staged"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--index-only"));
    assert_eq!(
        git(directory.path(), &["show", ":ambiguous.rs"]),
        before_index
    );
    assert_eq!(fs::read(&path).unwrap(), working);

    let index_only = run(directory.path(), &["fix", "--staged", "--index-only"]);
    assert_eq!(index_only.status.code(), Some(1));
    assert_eq!(
        git(directory.path(), &["show", ":ambiguous.rs"]),
        b"let base = 1;\nlet staged = 2; \n"
    );
    assert_eq!(fs::read(path).unwrap(), working);
}

#[test]
fn normal_walk_respects_gitignore() {
    let directory = repository();
    fs::write(directory.path().join(".gitignore"), b"ignored.rs\n").unwrap();
    fs::write(directory.path().join("ignored.rs"), b"// ignored\n").unwrap();
    fs::write(directory.path().join("seen.rs"), b"// seen\n").unwrap();
    let output = run(directory.path(), &[]);
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("seen.rs"));
    assert!(!text.contains("ignored.rs"));
}

#[test]
fn explicit_io_failure_returns_two_and_blocks_the_whole_fix() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("good.rs");
    let original = b"let x = 1; // remove\n";
    fs::write(&path, original).unwrap();
    let output = run(directory.path(), &["fix", "good.rs", "missing.rs"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(path).unwrap(), original);
    assert!(String::from_utf8_lossy(&output.stdout).contains("path does not exist"));
}

#[test]
fn no_argument_scan_uses_the_current_directory_not_the_repository_root() {
    let directory = repository();
    fs::write(directory.path().join("root.rs"), b"// root comment\n").unwrap();
    let nested = directory.path().join("nested/deeper");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("deep.rs"), b"// deep comment\n").unwrap();

    let output = run(&nested, &[]);
    assert_eq!(output.status.code(), Some(1));
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(
        !report.contains("root.rs"),
        "the bare command reached above the current directory:\n{report}"
    );
    assert!(
        report.contains("deep.rs:1:1: removable"),
        "the bare command never checked the current directory:\n{report}"
    );
    assert!(
        !report.contains("./"),
        "the implicit target leaked its `./` into the report:\n{report}"
    );

    let traced = run(&nested, &["-v"]);
    let trace = String::from_utf8(traced.stderr).unwrap();
    let repository_name = directory.path().file_name().unwrap().to_str().unwrap();
    assert!(
        trace
            .lines()
            .any(|line| line.starts_with("root: ") && line.ends_with(repository_name)),
        "the trace did not root the run at the repository:\n{trace}"
    );
    assert!(
        trace.lines().any(|line| line == "target: ."),
        "the trace did not name the implicit target:\n{trace}"
    );
}

#[test]
fn project_config_and_overrides_apply_from_a_subdirectory() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\nexclude = [\"nested/skip/**\"]\n\n[[overrides]]\npaths = [\"nested/**\"]\npolicy = \"all\"\n",
    )
    .unwrap();
    let nested = directory.path().join("nested");
    fs::create_dir_all(nested.join("skip")).unwrap();
    fs::write(nested.join("kept.rs"), b"let x = 1; // rustfmt::skip\n").unwrap();
    fs::write(nested.join("skip/ignored.rs"), b"let y = 2; // remove\n").unwrap();

    for arguments in [&[][..], &["check", "."][..], &["check", "kept.rs"][..]] {
        let output = run(&nested, arguments);
        let report = String::from_utf8(output.stdout).unwrap();
        assert_eq!(
            output.status.code(),
            Some(1),
            "`ocomment {}` did not apply the override:\n{report}",
            arguments.join(" ")
        );
        assert!(
            report.contains("kept.rs:1:12: removable directive comment"),
            "`ocomment {}` did not apply the override:\n{report}",
            arguments.join(" ")
        );
        assert!(
            !report.contains("ignored.rs"),
            "`ocomment {}` walked into the excluded directory:\n{report}",
            arguments.join(" ")
        );
    }
}

#[test]
fn fix_from_a_subdirectory_leaves_the_repository_root_alone() {
    let directory = repository();
    let untouched = directory.path().join("root.rs");
    let original = b"let a = 1; // root comment\n";
    fs::write(&untouched, original).unwrap();
    let nested = directory.path().join("nested");
    fs::create_dir(&nested).unwrap();
    let rewritten = nested.join("deep.rs");
    fs::write(&rewritten, b"let b = 2; // deep comment\n").unwrap();

    let output = run(&nested, &["fix"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read(&untouched).unwrap(),
        original,
        "`fix` from a subdirectory rewrote the repository root"
    );
    assert_eq!(fs::read(&rewritten).unwrap(), b"let b = 2; \n");
}

#[test]
fn fix_from_a_subdirectory_notes_the_project_root() {
    let directory = repository();
    let nested = directory.path().join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("deep.rs"), b"let b = 2; // deep comment\n").unwrap();

    let output = run(&nested, &["fix"]);
    assert_eq!(output.status.code(), Some(0));
    let note = String::from_utf8(output.stderr).unwrap();
    assert!(
        note.contains("note: fixing files under . (project root: "),
        "`fix` never said what it was pointed at:\n{note}"
    );
    assert_eq!(
        note.matches("note: fixing files under").count(),
        1,
        "the scope was noted more than once:\n{note}"
    );

    let from_root = run(directory.path(), &["fix"]);
    assert_eq!(from_root.status.code(), Some(0));
    let quiet = String::from_utf8(from_root.stderr).unwrap();
    assert!(
        !quiet.contains("note: fixing files under"),
        "the note was printed where the target and the root agree:\n{quiet}"
    );
}

#[test]
fn explicit_directory_bypasses_hidden_and_size_limits() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n[files]\nmax_size = 1\n",
    )
    .unwrap();
    fs::write(
        directory.path().join(".hidden.rs"),
        b"// hidden and larger than one byte\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "."]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains(".hidden.rs"));
}

#[test]
fn an_implicit_target_keeps_the_hidden_and_size_limits() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n[files]\nmax_size = 1000\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join(".hidden")).unwrap();
    fs::write(
        directory.path().join(".hidden/b.rs"),
        b"let b = 1; // hidden\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join("src")).unwrap();
    fs::write(
        directory.path().join("src/a.rs"),
        b"let a = 1; // remove me\n",
    )
    .unwrap();
    let mut big = String::from("// oversized\n");
    while big.len() <= 100_000 {
        big.push_str("let x = 1;\n");
    }
    fs::write(directory.path().join("src/big.rs"), big.as_bytes()).unwrap();

    let bare = run(directory.path(), &[]);
    let stdout = String::from_utf8_lossy(&bare.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&bare.stderr).into_owned();
    assert_eq!(
        bare.status.code(),
        Some(1),
        "bare run said:\n{stdout}{stderr}"
    );
    assert!(
        stdout.contains(&format!(
            "{}:1:12: removable line comment",
            Path::new("src").join("a.rs").display()
        )),
        "a bare run missed the one file it should report:\n{stdout}"
    );
    assert!(
        !stdout.contains(".hidden"),
        "a bare run reached into a hidden directory:\n{stdout}"
    );
    assert!(
        !stdout.contains("big.rs"),
        "a bare run scanned a file over files.max_size:\n{stdout}"
    );
    assert!(
        stderr.contains("Found 1 removable comment in 1 file (1 file scanned)."),
        "a bare run counted more than the one file it may walk:\n{stderr}"
    );
    assert!(
        stderr.contains("1 file skipped (too large: 1"),
        "a bare run did not fold the oversized file into its skips:\n{stderr}"
    );
}

#[test]
fn a_bare_run_never_reaches_into_the_git_directory() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), &["init"]);
    fs::write(directory.path().join(".ocomment.toml"), b"version = 1\n").unwrap();
    let hook = directory.path().join(".git/hooks/x.sample");
    fs::write(&hook, b"let x = 1; // sample hook comment\n").unwrap();
    let before = fs::read(&hook).unwrap();
    fs::write(directory.path().join("a.rs"), b"let a = 1; // remove me\n").unwrap();

    let check = run(directory.path(), &[]);
    let listing = String::from_utf8_lossy(&check.stdout).into_owned();
    assert!(
        !listing.contains(".git"),
        "a bare check listed something under .git:\n{listing}"
    );

    let fixed = run(directory.path(), &["fix"]);
    let report = String::from_utf8_lossy(&fixed.stdout).into_owned();
    assert!(
        !report.contains(".git"),
        "a bare fix reported something under .git:\n{report}"
    );
    assert_eq!(
        fs::read(&hook).unwrap(),
        before,
        "a bare fix rewrote a file under .git"
    );
}

#[test]
fn a_named_directory_never_reaches_into_the_git_directory() {
    for configuration in ["version = 1\n", "version = 1\n[files]\nhidden = true\n"] {
        let directory = tempfile::tempdir().unwrap();
        git(directory.path(), &["init", "-q"]);
        fs::write(directory.path().join(".ocomment.toml"), configuration).unwrap();
        let hook = directory.path().join(".git/hooks/x.sample");
        fs::write(&hook, b"#!/bin/sh\necho hi # sample hook comment\n").unwrap();
        let before = fs::read(&hook).unwrap();
        fs::create_dir(directory.path().join("vendor")).unwrap();
        fs::write(
            directory.path().join("vendor/.git"),
            b"gitdir: ../.git/modules/vendor\n",
        )
        .unwrap();
        fs::write(directory.path().join("a.rs"), b"let a = 1; // remove me\n").unwrap();

        let checked = run(directory.path(), &["check", "-v", "."]);
        let listing = format!(
            "{}{}",
            String::from_utf8_lossy(&checked.stdout),
            String::from_utf8_lossy(&checked.stderr)
        );
        assert!(
            !listing.contains(".git"),
            "`check .` under {configuration:?} reached into git's storage:\n{listing}"
        );
        assert!(
            listing.contains("a.rs:1:12: removable line comment"),
            "`check .` under {configuration:?} missed the project file:\n{listing}"
        );

        let fixed = run(directory.path(), &["fix", "."]);
        let report = format!(
            "{}{}",
            String::from_utf8_lossy(&fixed.stdout),
            String::from_utf8_lossy(&fixed.stderr)
        );
        assert!(
            !report.contains(".git"),
            "`fix .` under {configuration:?} reported something under .git:\n{report}"
        );
        assert_eq!(
            fs::read(&hook).unwrap(),
            before,
            "`fix .` under {configuration:?} rewrote a file under .git"
        );
    }
}

#[test]
fn a_path_named_inside_the_git_directory_is_still_honoured() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), &["init", "-q"]);
    let hook = directory.path().join(".git/hooks/x.sample");
    fs::write(&hook, b"#!/bin/sh\necho hi # sample hook comment\n").unwrap();

    let output = run(directory.path(), &["check", ".git/hooks/x.sample"]);
    let listing = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(
        output.status.code(),
        Some(1),
        "a named hook was not reported:\n{listing}"
    );
    assert!(
        listing.contains(".git/hooks/x.sample:2:9: removable line comment"),
        "a named hook was not reported:\n{listing}"
    );
}

#[cfg(unix)]
#[test]
fn symlink_following_is_explicitly_configurable() {
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("source.txt"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    symlink("source.txt", directory.path().join("link.rs")).unwrap();

    let skipped = run(directory.path(), &["check", "link.rs"]);
    assert_eq!(skipped.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&skipped.stdout).contains("symbolic link"));

    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n[files]\nfollow_symlinks = true\n",
    )
    .unwrap();
    let followed = run(directory.path(), &["check", "link.rs"]);
    assert_eq!(followed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&followed.stdout).contains("removable"));

    let scanned = run(directory.path(), &["scan", "link.rs"]);
    assert_eq!(scanned.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&scanned.stdout).contains("line remove"));
    for arguments in [
        &["diff", "link.rs"][..],
        &["fix", "--dry-run", "link.rs"][..],
    ] {
        let preview = run(directory.path(), arguments);
        assert_eq!(preview.status.code(), Some(1));
        assert!(preview.stdout.starts_with(b"--- a/link.rs\n"));
    }

    let target_before = fs::read(directory.path().join("source.txt")).unwrap();
    let fixed = run(directory.path(), &["fix", "link.rs"]);
    assert_eq!(fixed.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&fixed.stderr).contains("refusing to rewrite symbolic link"),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(directory.path().join("source.txt")).unwrap(),
        target_before,
        "the link target was rewritten"
    );
    assert!(
        directory
            .path()
            .join("link.rs")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink(),
        "the link was replaced"
    );
}

#[cfg(unix)]
#[test]
fn a_wide_transaction_completes_under_a_low_file_descriptor_limit() {
    let directory = tempfile::tempdir().unwrap();
    for index in 0..128 {
        fs::write(
            directory.path().join(format!("source-{index:03}.rs")),
            b"let value = 1; // remove me\n",
        )
        .unwrap();
    }

    let output = common::isolated("/bin/bash")
        .current_dir(directory.path())
        .env("PATH", test_path())
        .env("XDG_CONFIG_HOME", directory.path().join("no-user-config"))
        .args([
            "-c",
            "ulimit -n 64; exec \"$1\" fix .",
            "ocomment-low-fd",
            binary(),
        ])
        .output()
        .unwrap();

    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    for index in 0..128 {
        assert_eq!(
            fs::read(directory.path().join(format!("source-{index:03}.rs"))).unwrap(),
            b"let value = 1; \n"
        );
    }
}

fn subcommand_lines(help: &str) -> Vec<(String, String)> {
    let mut lines = help.lines().skip_while(|line| *line != "Commands:");
    lines.next();
    lines
        .take_while(|line| !line.trim().is_empty())
        .map(|line| {
            let trimmed = line.trim_start();
            match trimmed.split_once("  ") {
                Some((name, description)) => (name.to_owned(), description.trim().to_owned()),
                None => (trimmed.to_owned(), String::new()),
            }
        })
        .collect()
}

#[test]
fn help_describes_every_subcommand() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    let listed = subcommand_lines(&help);
    assert!(!listed.is_empty(), "no Commands section in:\n{help}");
    for (name, description) in &listed {
        assert!(
            !description.is_empty(),
            "subcommand `{name}` has no description in:\n{help}"
        );
    }
    let expected = [
        (
            "check",
            "Report removals, rewrites, and Rust summary warnings",
        ),
        (
            "fix",
            "Remove comments in place through an atomic, rollback-backed transaction",
        ),
        ("diff", "Print a unified diff of the changes fix would make"),
        (
            "scan",
            "List every comment with its kind, disposition and byte span",
        ),
        (
            "strip",
            "Read source on stdin and write the stripped result to stdout",
        ),
        ("lsp", "Run the LSP 3.18 server over stdio"),
        (
            "init",
            "Write a starter .ocomment.toml or Lefthook configuration",
        ),
        (
            "config",
            "Show, locate, explain, or export the resolved configuration",
        ),
        (
            "languages",
            "List built-in languages, extensions, and dialects",
        ),
        ("plugin", "Manage sandboxed WASM scanner plugins"),
        ("completions", "Generate shell completions"),
        (
            "doctor",
            "Diagnose the environment (config, git, plugins, tools)",
        ),
        ("man", "Render the roff manual page to stdout"),
    ];
    for (name, description) in expected {
        let found = listed
            .iter()
            .find(|(listed_name, _)| listed_name == name)
            .unwrap_or_else(|| panic!("subcommand `{name}` is missing from:\n{help}"));
        assert_eq!(found.1, description, "wrong description for `{name}`");
    }
    assert!(
        listed.iter().any(|(name, _)| name == "man"),
        "the `man` subcommand must be documented in:\n{help}"
    );
}

#[test]
fn help_documents_exit_status_files_and_examples() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    for needle in [
        "Run the default command, `check`, on the current directory.",
        "EXIT STATUS",
        "`check` or `fix` needs a decision on a Rust summary.",
        "FILES",
        "EXAMPLES",
        ".ocomment.toml",
        ".ocommentignore",
        ".ocomment.lock",
    ] {
        assert!(help.contains(needle), "`--help` lacks {needle}:\n{help}");
    }
}

#[test]
fn check_help_groups_options_and_lists_possible_values() {
    let directory = tempfile::tempdir().unwrap();
    let short = run(directory.path(), &["check", "-h"]);
    assert_eq!(short.status.code(), Some(0));
    let short = String::from_utf8(short.stdout).unwrap();
    assert!(
        short.contains("[possible values: none, conservative, standard, all]"),
        "`check -h` lacks the policy values:\n{short}"
    );
    assert!(short.contains("Policy:"), "no Policy heading:\n{short}");
    assert!(short.contains("Output:"), "no Output heading:\n{short}");

    let long = run(directory.path(), &["check", "--help"]);
    assert_eq!(long.status.code(), Some(0));
    let long = String::from_utf8(long.stdout).unwrap();
    assert!(long.contains("Policy:"), "no Policy heading:\n{long}");
    assert!(long.contains("Output:"), "no Output heading:\n{long}");
    for needle in [
        "- conservative:",
        "- standard:",
        "- all:",
        "- lines:",
        "- rust:",
        "- doc-line:",
    ] {
        assert!(
            long.contains(needle),
            "`check --help` lacks documented value {needle}:\n{long}"
        );
    }
}

#[test]
fn unknown_policy_value_reports_the_possible_values() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["--policy", "foo"]);
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("invalid value 'foo'"), "{error}");
    assert!(
        error.contains("[possible values: none, conservative, standard, all]"),
        "{error}"
    );
}

#[test]
fn language_aliases_are_accepted_on_the_command_line() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    for alias in ["rs", "c++", "RUST"] {
        let output = run(
            directory.path(),
            &["check", "sample.rs", "--language", alias],
        );
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            !error.contains("invalid value"),
            "`--language {alias}` was rejected: {error}"
        );
        assert_eq!(
            output.status.code(),
            Some(1),
            "`--language {alias}`: {error}"
        );
    }
}

#[test]
fn unsupported_dialect_names_the_supported_ones() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(
        directory.path(),
        &[
            "check",
            "sample.rs",
            "--language",
            "rust",
            "--dialect",
            "jsx",
        ],
    );
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("unsupported dialect `jsx` for rust"),
        "{error}"
    );
    assert!(error.contains("supported: standard"), "{error}");
}

#[test]
fn man_subcommand_renders_a_roff_page() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["man"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let page = String::from_utf8(output.stdout).unwrap();
    let header = page
        .lines()
        .find(|line| !line.starts_with(".ie ") && !line.starts_with(".el "))
        .unwrap_or_default();
    assert!(
        header.starts_with(".TH"),
        "man page starts with:\n{page:.120}"
    );
    assert!(
        header.contains("ocomment"),
        "the .TH header does not name the tool"
    );
    assert!(page.contains(".SH NAME"), "man page has no NAME section");
}

#[test]
fn man_page_keeps_the_shipped_title_manual_and_see_also() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["man"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let page = String::from_utf8(output.stdout).unwrap();
    for needle in [
        ".TH OCOMMENT 1",
        "User Commands",
        "SEE ALSO",
        "The complete schemas and guides are available in the OComment repository.",
    ] {
        assert!(page.contains(needle), "man page lacks {needle}:\n{page}");
    }
}

#[cfg(unix)]
#[test]
fn bash_completions_preserve_literal_path_candidates() {
    let root = tempfile::tempdir().unwrap();
    let script = run(root.path(), &["completions", "bash"]);
    assert!(script.status.success(), "{script:?}");
    fs::write(root.path().join("complete.bash"), script.stdout).unwrap();
    let cases = [
        ("--stdin-filename", "Proof", "Proof Notes.lean"),
        ("--stdin-filename", "Spec", "Spec[ab].v"),
        ("--config", "Build", "Build\tconfig.toml"),
        ("--config", "New", "New\\file.toml"),
    ];
    fs::write(root.path().join("Speca.v"), b"").unwrap();
    for (option, prefix, path) in cases {
        fs::write(root.path().join(path), b"").unwrap();
        let output = common::isolated("/bin/bash")
            .current_dir(root.path())
            .env_clear()
            .env("PATH", test_path())
            .args([
                "--noprofile",
                "--norc",
                "-c",
                r#"
source ./complete.bash
COMP_WORDS=(ocomment check "$1" "$2")
COMP_CWORD=3
COMP_LINE="ocomment check $1 $2"
compopt() { requested="$*"; }
_ocomment ocomment "$2" "$1"
if [[ ${BASH_VERSINFO[0]} -lt 4 ]]; then
    requested=$(complete -p ocomment)
fi
[[ $requested == *"-o filenames"* ]] || { echo "unquoted filenames" >&2; exit 1; }
printf '%s\0' "${COMPREPLY[@]}"
"#,
                "test",
                option,
                prefix,
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let mut candidates: Vec<_> = output
            .stdout
            .strip_suffix(&[0])
            .unwrap()
            .split(|&b| b == 0)
            .collect();
        candidates.sort();
        let mut expected = vec![path.as_bytes()];
        if prefix == "Spec" {
            expected.push(b"Speca.v");
        }
        assert_eq!(candidates, expected, "{option} {prefix}");
    }
}

#[cfg(unix)]
#[test]
fn bash_completions_keep_policy_choices_separate_with_a_custom_ifs() {
    let root = tempfile::tempdir().unwrap();
    let script = run(root.path(), &["completions", "bash"]);
    assert!(script.status.success(), "{script:?}");
    fs::write(root.path().join("complete.bash"), script.stdout).unwrap();
    let result = common::isolated("/bin/bash")
        .current_dir(root.path())
        .env_clear()
        .env("PATH", test_path())
        .args([
            "--noprofile",
            "--norc",
            "-c",
            r#"
source ./complete.bash
IFS=:
COMP_WORDS=(ocomment check --policy "")
COMP_CWORD=3
_ocomment ocomment "" --policy
printf '%s\n' "${COMPREPLY[@]}"
[[ $IFS == : ]]
"#,
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let mut choices: Vec<_> = std::str::from_utf8(&result.stdout)
        .unwrap()
        .lines()
        .collect();
    choices.sort_unstable();
    assert_eq!(choices, ["all", "conservative", "none", "standard"]);
}

#[test]
fn bash_completions_carry_the_policy_values() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["completions", "bash"]);
    assert_eq!(output.status.code(), Some(0));
    let script = String::from_utf8(output.stdout).unwrap();
    for value in ["conservative", "standard", "all"] {
        assert!(
            script.contains(value),
            "bash completions lack the policy value {value}"
        );
    }
}

const DEBUG_LEAKS: [&str; 3] = ["DocBlock", "Keep {", "Shebang"];

fn assert_no_debug_leak(context: &str, text: &str) {
    for leak in DEBUG_LEAKS {
        assert!(
            !text.contains(leak),
            "{context} leaks the Rust Debug token `{leak}`:\n{text}"
        );
    }
}

#[test]
fn human_check_names_comment_kinds_in_canonical_spelling() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("doc.rs"),
        b"/** doc */\nfn main() {}\n",
    )
    .unwrap();
    let output = run(
        directory.path(),
        &["check", "doc.rs", "--policy", "standard"],
    );
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("removable doc-block comment"),
        "check output is:\n{stdout}"
    );
    assert_no_debug_leak("human check output", &stdout);
    assert!(!stdout.contains("Remove"), "check output is:\n{stdout}");
}

#[test]
fn human_scan_lines_use_canonical_kinds_and_dispositions() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("a.py"),
        b"#!/usr/bin/env python3\nx = 1  # remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["scan", "a.py"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout,
        "a.py:1:1: shebang keep (required source preamble) 0..22: #!/usr/bin/env python3\n\
         a.py:2:8: line remove 30..38: # remove\n"
    );
    assert_no_debug_leak("human scan output", &stdout);
}

#[test]
fn human_diagnostics_lowercase_the_severity() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("broken.c"), b"int x; /* open").unwrap();
    let output = run(directory.path(), &["check", "broken.c"]);
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("error[unterminated-comment]: unterminated block comment"),
        "check output is:\n{stdout}"
    );
    assert!(
        !stdout.contains("Error["),
        "check output still Debug-prints the severity:\n{stdout}"
    );
}

#[test]
fn config_explain_prints_canonical_policy_and_layout() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["config", "explain"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("policy: conservative; layout: lines"),
        "config explain output is:\n{stdout}"
    );
    let policy_line = stdout
        .lines()
        .find(|line| line.starts_with("policy:"))
        .unwrap_or_else(|| panic!("config explain has no policy line:\n{stdout}"));
    assert!(
        !policy_line.contains("Safe") && !policy_line.contains("Lines"),
        "config explain still Debug-prints the enums:\n{policy_line}"
    );
    assert!(
        stdout.contains("no keep_kind, remove_kind, keep_regex or remove_regex is set"),
        "config explain said nothing about the lists it resolved:\n{stdout}"
    );
}

#[test]
fn config_explain_names_every_pattern_and_kind_it_resolved() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[policy]\nmode = \"all\"\nkeep_kind = [\"directive\"]\nkeep_regex = ['^// *determinism:allow']\n",
    )
    .unwrap();

    let output = run(directory.path(), &["config", "explain"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("keep_kind #0 `directive` ([policy] in "),
        "config explain lost the kind it resolved:\n{stdout}"
    );
    assert!(
        stdout.contains("keep_regex #0 `^// *determinism:allow` ([policy] in "),
        "config explain lost the pattern it resolved:\n{stdout}"
    );
    assert!(
        stdout.contains("`ocomment check` over the root is that walk"),
        "config explain did not say where to learn which of them fire:\n{stdout}"
    );
}

#[test]
fn a_reason_deny_skipped_does_not_know_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join(".ocomment.toml"), b"version = 1\n").unwrap();
    fs::write(directory.path().join("clean.rs"), b"fn a() {}\n").unwrap();
    fs::write(directory.path().join("data.parquet"), b"not source\n").unwrap();

    let quiet = run(directory.path(), &["check", "."]);
    assert_eq!(quiet.status.code(), Some(0));

    let named = run(
        directory.path(),
        &["check", "--deny-skipped=unknown-language", "."],
    );
    assert_eq!(
        named.status.code(),
        Some(1),
        "the reason a caller would type did not refuse the skip:\n{}",
        String::from_utf8_lossy(&named.stderr)
    );

    let unknown = run(directory.path(), &["check", "--deny-skipped=banana", "."]);
    let stderr = String::from_utf8_lossy(&unknown.stderr).into_owned();
    assert_eq!(
        unknown.status.code(),
        Some(2),
        "a reason with no skip behind it was accepted:\n{stderr}"
    );
    assert!(
        stderr.contains("unknown-language") && stderr.contains("language-disabled"),
        "the refusal does not say which reasons there are:\n{stderr}"
    );

    let bare = run(directory.path(), &["check", "--deny-skipped", "."]);
    assert_eq!(
        bare.status.code(),
        Some(1),
        "the bare flag swallowed the path:\n{}",
        String::from_utf8_lossy(&bare.stderr)
    );
}

#[test]
fn a_path_override_that_matched_nothing_is_reported() {
    let directory = tempfile::tempdir().unwrap();
    let write_config = |globs: &str| {
        fs::write(
            directory.path().join(".ocomment.toml"),
            format!("version = 1\n\n[[overrides]]\npaths = [{globs}]\nkeep_kind = [\"line\"]\n"),
        )
        .unwrap();
    };
    fs::write(directory.path().join("a.rs"), b"// ordinary\nfn a() {}\n").unwrap();
    fs::write(directory.path().join(".gitignore"), b"# prose\n/target\n").unwrap();

    write_config("\".gitignore\"");
    let matched = run(directory.path(), &["check", "."]);
    let stderr = String::from_utf8(matched.stderr).unwrap();
    assert!(
        !stderr.contains("[[overrides]]"),
        "an override that is doing its job was reported as doing nothing:\n{stderr}"
    );

    write_config("\".gitignor\"");
    let typo = run(directory.path(), &["check", "."]);
    let stderr = String::from_utf8(typo.stderr).unwrap();
    assert!(
        stderr.contains("[[overrides]] #0 (`.gitignor`) matched none of the"),
        "the glob that matches no file was not reported:\n{stderr}"
    );
    assert!(
        stderr.contains("left unapplied"),
        "the report does not say what the consequence was:\n{stderr}"
    );
}

#[test]
fn a_setting_that_matched_nothing_is_reported() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[policy]\nmode = \"all\"\nkeep_regex = ['^\\s*rustfmt::', 'neverMatchesAnything']\nkeep_kind = [\"html-comment\"]\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("a.rs"),
        b"// rustfmt::skip\nfn main() {} // ordinary\n",
    )
    .unwrap();

    let walked = run(directory.path(), &["check"]);
    let stderr = String::from_utf8(walked.stderr).unwrap();
    assert!(
        stderr.contains(
            "keep_regex #0 `^\\s*rustfmt::` matched none of the 2 comments this run scanned"
        ),
        "the pattern that protects nothing was not reported:\n{stderr}"
    );
    assert!(
        stderr.contains("keep_regex #1 `neverMatchesAnything` matched none of the"),
        "{stderr}"
    );
    assert!(
        stderr.contains("keep_kind `html-comment` met no comment of that kind"),
        "{stderr}"
    );
    assert!(
        stderr.contains("matched against the whole comment token"),
        "the report did not say why the pattern missed:\n{stderr}"
    );
    let stdout = String::from_utf8(walked.stdout).unwrap();
    assert!(!stdout.contains("keep_regex"), "{stdout}");
}

#[test]
fn an_unused_setting_is_not_reported_for_a_narrowed_or_quiet_run() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[policy]\nmode = \"all\"\nkeep_regex = ['neverMatchesAnything']\n",
    )
    .unwrap();
    fs::write(directory.path().join("a.rs"), b"fn main() {} // ordinary\n").unwrap();

    let named = run(directory.path(), &["check", "a.rs"]);
    assert!(
        !String::from_utf8(named.stderr)
            .unwrap()
            .contains("keep_regex"),
        "a run over one named file reported a pattern as unused"
    );

    let quiet = run(directory.path(), &["check", "-q"]);
    assert!(
        !String::from_utf8(quiet.stderr)
            .unwrap()
            .contains("keep_regex"),
        "-q kept a note"
    );
}

#[test]
fn github_annotations_use_kebab_comment_kinds() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("doc.rs"),
        b"/** doc */\nfn main() {}\n",
    )
    .unwrap();
    let output = run(
        directory.path(),
        &[
            "check", "doc.rs", "--format", "github", "--policy", "standard",
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout,
        "::error file=doc.rs,line=1,col=1::removable doc-block comment\n"
    );
    assert_no_debug_leak("github annotations", &stdout);
    assert!(!stdout.contains("Remove"), "github output is:\n{stdout}");
}

#[test]
fn sarif_keeps_kebab_rule_ids_and_canonical_messages() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("doc.rs"),
        b"/** doc */\nfn main() {}\n",
    )
    .unwrap();
    let output = run(
        directory.path(),
        &[
            "check", "doc.rs", "--format", "sarif", "--policy", "standard",
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let result = &value["runs"][0]["results"][0];
    assert_eq!(result["ruleId"], "removable-doc-block");
    assert_eq!(result["message"]["text"], "removable doc-block comment");
    assert_no_debug_leak("SARIF report", &String::from_utf8(output.stdout).unwrap());
}

#[test]
fn a_sarif_fix_reproduces_what_fix_writes_under_compact_layout() {
    let directory = tempfile::tempdir().unwrap();
    let source = "fn main() {\n    // note\n    let x = 1; // trailing\n}\n";
    fs::write(directory.path().join("main.rs"), source).unwrap();
    let reported = run(
        directory.path(),
        &[
            "check", "main.rs", "--layout", "compact", "--format", "sarif",
        ],
    );
    assert_eq!(reported.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_slice(&reported.stdout).unwrap();
    let results = value["runs"][0]["results"].as_array().unwrap();
    let mut replacements: Vec<(usize, usize, String)> = Vec::new();
    for result in results {
        let replacement = &result["fixes"][0]["artifactChanges"][0]["replacements"][0];
        let region = &replacement["deletedRegion"];
        let number = |name: &str| usize::try_from(region[name].as_u64().unwrap()).unwrap();
        replacements.push((
            byte_offset(source, number("startLine"), number("startColumn")),
            byte_offset(source, number("endLine"), number("endColumn")),
            replacement["insertedContent"]["text"]
                .as_str()
                .unwrap()
                .to_owned(),
        ));
    }
    assert_eq!(
        replacements[0],
        (12, 24, String::new()),
        "the whole-line comment's fix is not the compact edit"
    );
    let mut patched = String::new();
    let mut cursor = 0;
    for (start, end, inserted) in &replacements {
        assert!(*start >= cursor, "the SARIF fixes overlap");
        patched.push_str(&source[cursor..*start]);
        patched.push_str(inserted);
        cursor = *end;
    }
    patched.push_str(&source[cursor..]);
    let fixed = run(directory.path(), &["fix", "main.rs", "--layout", "compact"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    let written = fs::read_to_string(directory.path().join("main.rs")).unwrap();
    assert_eq!(
        patched, written,
        "applying the SARIF fixes is not what `ocomment fix --layout compact` writes"
    );
}

fn byte_offset(source: &str, line: usize, column: usize) -> usize {
    let mut offset = 0;
    for _ in 1..line {
        offset += source[offset..]
            .find('\n')
            .expect("the region names a line the source has")
            + 1;
    }
    offset + column - 1
}

#[test]
fn strip_and_config_refuse_the_formats_they_cannot_honour() {
    let directory = tempfile::tempdir().unwrap();
    for format in ["json", "jsonl", "sarif", "github"] {
        let stripped = run_stdin(
            directory.path(),
            &["strip", "--language", "rust", "--format", format],
            b"let x = 1; // note\n",
        );
        assert_eq!(
            stripped.status.code(),
            Some(2),
            "`strip --format {format}` was accepted"
        );
        assert!(
            stripped.stdout.is_empty(),
            "`strip --format {format}` stripped the source anyway"
        );
        let error = String::from_utf8(stripped.stderr).unwrap();
        assert!(
            error.contains("`ocomment strip` is only available with --format human"),
            "`strip --format {format}` said:\n{error}"
        );
        for action in ["show", "locate", "explain", "schema"] {
            let answered = run(directory.path(), &["config", action, "--format", format]);
            assert_eq!(
                answered.status.code(),
                Some(2),
                "`config {action} --format {format}` was accepted"
            );
            assert!(
                answered.stdout.is_empty(),
                "`config {action} --format {format}` answered anyway"
            );
            let error = String::from_utf8(answered.stderr).unwrap();
            assert!(
                error.contains("`ocomment config` is only available with --format human"),
                "`config {action} --format {format}` said:\n{error}"
            );
        }
    }
    let stripped = run_stdin(
        directory.path(),
        &["strip", "--language", "rust", "--format", "human"],
        b"let x = 1; // note\n",
    );
    assert_eq!(
        stripped.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&stripped.stderr)
    );
    assert_eq!(stripped.stdout, b"let x = 1; \n");
    for action in ["show", "locate", "explain", "schema"] {
        let answered = run(directory.path(), &["config", action, "--format", "human"]);
        assert_eq!(
            answered.status.code(),
            Some(0),
            "`config {action}` was refused: {}",
            String::from_utf8_lossy(&answered.stderr)
        );
        assert!(
            !answered.stdout.is_empty(),
            "`config {action}` answered with nothing"
        );
    }
}

const SARIF_KINDS: [&str; 12] = [
    "line",
    "block",
    "doc-line",
    "doc-block",
    "directive",
    "license",
    "html-comment",
    "shebang",
    "encoding",
    "optimizer-hint",
    "version-comment",
    "load-bearing",
];

const SARIF_LEVELS: [&str; 3] = ["error", "warning", "note"];

#[test]
fn sarif_describes_every_rule_it_reports() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("a.rs"), b"let value = 1; // remove\n").unwrap();
    fs::write(directory.path().join("bad.rs"), b"/* never ends\n").unwrap();
    fs::write(directory.path().join("plain.txt"), b"nothing to scan\n").unwrap();
    let output = run(
        directory.path(),
        &["check", "a.rs", "bad.rs", "plain.txt", "--format", "sarif"],
    );
    assert_eq!(output.status.code(), Some(2));
    let report = String::from_utf8(output.stdout).unwrap();
    let document: serde_json::Value = serde_json::from_str(&report).unwrap();
    let driver = &document["runs"][0]["tool"]["driver"];
    assert_eq!(driver["name"], "ocomment");
    assert_eq!(
        driver["version"],
        env!("CARGO_PKG_VERSION"),
        "the driver does not report the version that produced the run:\n{report}"
    );
    assert_eq!(
        driver["informationUri"],
        "https://github.com/34dipity/OComment"
    );

    let rules = driver["rules"]
        .as_array()
        .unwrap_or_else(|| panic!("tool.driver.rules is not an array:\n{report}"));
    let mut described = BTreeSet::new();
    for rule in rules {
        let id = rule["id"]
            .as_str()
            .unwrap_or_else(|| panic!("a rule has no string id:\n{report}"));
        assert!(described.insert(id.to_owned()), "`{id}` is described twice");
        for field in ["shortDescription", "fullDescription"] {
            let text = rule[field]["text"].as_str().unwrap_or_default();
            assert!(!text.is_empty(), "rule `{id}` has no {field}:\n{report}");
        }
        let help = rule["helpUri"].as_str().unwrap_or_default();
        assert!(
            help.starts_with("https://github.com/34dipity/OComment"),
            "rule `{id}` links nowhere: {help:?}"
        );
        let level = rule["defaultConfiguration"]["level"]
            .as_str()
            .unwrap_or_default();
        assert!(
            SARIF_LEVELS.contains(&level),
            "rule `{id}` defaults to {level:?}, which is not a SARIF level"
        );
    }
    let removable: BTreeSet<String> = described
        .iter()
        .filter(|id| id.starts_with("removable-"))
        .cloned()
        .collect();
    let expected: BTreeSet<String> = SARIF_KINDS
        .iter()
        .map(|kind| format!("removable-{kind}"))
        .collect();
    assert_eq!(
        removable, expected,
        "the rules do not describe exactly one removable kind each"
    );
    let doc_block = rules
        .iter()
        .find(|rule| rule["id"] == "removable-doc-block")
        .expect("`removable-doc-block` is described");
    assert_eq!(
        doc_block["shortDescription"]["text"],
        "Removable doc-block comment"
    );
    assert_eq!(doc_block["defaultConfiguration"]["level"], "note");

    let results = document["runs"][0]["results"].as_array().unwrap();
    let mut reported = BTreeSet::new();
    for result in results {
        let id = result["ruleId"]
            .as_str()
            .unwrap_or_else(|| panic!("a result has no ruleId:\n{report}"));
        let index = result["ruleIndex"]
            .as_u64()
            .unwrap_or_else(|| panic!("the `{id}` result has no ruleIndex:\n{report}"));
        assert_eq!(
            rules[index as usize]["id"], id,
            "the `{id}` result points at rule {index}, which describes something else"
        );
        let level = result["level"].as_str().unwrap_or_default();
        assert!(
            SARIF_LEVELS.contains(&level),
            "the `{id}` result is at level {level:?}, which is not a SARIF level"
        );
        reported.insert(id.to_owned());
    }
    for id in [
        "removable-line",
        "removable-block",
        "unterminated-comment",
        "skipped-file",
    ] {
        assert!(
            reported.contains(id),
            "the run reported no `{id}` result:\n{report}"
        );
    }
    assert_no_debug_leak("SARIF report", &report);
}

#[cfg(unix)]
#[test]
fn sarif_describes_the_io_error_rule_when_it_reports_one() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let unreadable = directory.path().join("locked.rs");
    fs::write(&unreadable, b"let value = 1; // remove\n").unwrap();
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
    let output = run(
        directory.path(),
        &["check", "locked.rs", "--format", "sarif"],
    );
    assert_eq!(output.status.code(), Some(2));
    let report = String::from_utf8(output.stdout).unwrap();
    let document: serde_json::Value = serde_json::from_str(&report).unwrap();
    let result = &document["runs"][0]["results"][0];
    assert_eq!(result["ruleId"], "io-error");
    assert_eq!(result["level"], "error");
    let index = result["ruleIndex"]
        .as_u64()
        .unwrap_or_else(|| panic!("the io-error result has no ruleIndex:\n{report}"));
    let rule = &document["runs"][0]["tool"]["driver"]["rules"][index as usize];
    assert_eq!(rule["id"], "io-error");
    assert_eq!(rule["defaultConfiguration"]["level"], "error");
}

#[test]
fn sarif_locates_reported_files_under_the_source_root() {
    let directory = tempfile::tempdir().unwrap();
    fs::create_dir(directory.path().join("sub")).unwrap();
    fs::write(
        directory.path().join("sub/doc.rs"),
        b"/** doc */\nfn main() {}\n",
    )
    .unwrap();
    let output = run(
        directory.path(),
        &[
            "check",
            "sub/./doc.rs",
            "--format",
            "sarif",
            "--policy",
            "standard",
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    let report = String::from_utf8(output.stdout).unwrap();
    let document: serde_json::Value = serde_json::from_str(&report).unwrap();
    let locations = artifact_locations(&document);
    assert!(
        !locations.is_empty(),
        "the report locates nothing:\n{report}"
    );
    for location in &locations {
        let uri = location["uri"].as_str().unwrap_or_default();
        assert_eq!(uri, "sub/doc.rs", "a location is spelled {uri:?}");
        assert_eq!(
            location["uriBaseId"], "%SRCROOT%",
            "a relative location says nothing about what it is relative to:\n{report}"
        );
    }
}

#[test]
fn sarif_leaves_an_absolute_path_absolute_and_unbased() {
    let directory = tempfile::tempdir().unwrap();
    let absolute = directory.path().join("a.rs");
    fs::write(&absolute, b"let value = 1; // remove\n").unwrap();
    let output = run(
        directory.path(),
        &["check", absolute.to_str().unwrap(), "--format", "sarif"],
    );
    assert_eq!(output.status.code(), Some(1));
    let report = String::from_utf8(output.stdout).unwrap();
    let document: serde_json::Value = serde_json::from_str(&report).unwrap();
    let expected = absolute.to_string_lossy().replace('\\', "/");
    for location in artifact_locations(&document) {
        assert_eq!(location["uri"], expected);
        assert!(
            location.get("uriBaseId").is_none(),
            "an absolute location claims a base id:\n{report}"
        );
    }
}

#[test]
fn sarif_leaves_the_stdin_pseudo_path_unbased() {
    let directory = tempfile::tempdir().unwrap();
    let output = run_stdin(
        directory.path(),
        &["check", "-", "--language", "rust", "--format", "sarif"],
        b"let value = 1; // remove\n",
    );
    assert_eq!(output.status.code(), Some(1));
    let report = String::from_utf8(output.stdout).unwrap();
    let document: serde_json::Value = serde_json::from_str(&report).unwrap();
    for location in artifact_locations(&document) {
        assert_eq!(location["uri"], "<stdin>");
        assert!(
            location.get("uriBaseId").is_none(),
            "the standard-input pseudo-path claims a base id:\n{report}"
        );
    }
}

#[cfg(unix)]
#[test]
fn sarif_disambiguates_a_leading_segment_that_reads_as_a_drive_letter() {
    let directory = tempfile::tempdir().unwrap();
    fs::create_dir(directory.path().join("c:")).unwrap();
    fs::write(
        directory.path().join("c:/a.rs"),
        b"let value = 1; // remove\n",
    )
    .unwrap();

    let output = run(directory.path(), &["check", "c:/a.rs", "--format", "sarif"]);
    let report = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "`check --format sarif` said:\n{report}"
    );
    let document: serde_json::Value = serde_json::from_str(&report).unwrap();
    let locations = artifact_locations(&document);
    assert!(
        !locations.is_empty(),
        "the report locates nothing:\n{report}"
    );
    for location in &locations {
        assert_eq!(
            location["uri"], "./c:/a.rs",
            "a drive-letter first segment was left ambiguous:\n{report}"
        );
        assert_eq!(
            location["uriBaseId"], "%SRCROOT%",
            "the disambiguated path lost the base it is measured from:\n{report}"
        );
    }

    let annotated = run(
        directory.path(),
        &["check", "c:/a.rs", "--format", "github"],
    );
    let stdout = String::from_utf8(annotated.stdout).unwrap();
    assert!(
        stdout.contains("::error file=c%3A/a.rs,"),
        "a GitHub annotation lost the path the repository spells:\n{stdout}"
    );
}

fn artifact_locations(document: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut found = Vec::new();
    for run in document["runs"].as_array().into_iter().flatten() {
        for result in run["results"].as_array().into_iter().flatten() {
            for location in result["locations"].as_array().into_iter().flatten() {
                found.push(location["physicalLocation"]["artifactLocation"].clone());
            }
            for fix in result["fixes"].as_array().into_iter().flatten() {
                for change in fix["artifactChanges"].as_array().into_iter().flatten() {
                    found.push(change["artifactLocation"].clone());
                }
            }
        }
    }
    found
}

#[test]
fn github_annotations_report_repository_paths() {
    let directory = tempfile::tempdir().unwrap();
    fs::create_dir(directory.path().join("sub")).unwrap();
    fs::write(
        directory.path().join("sub/doc.rs"),
        b"/** doc */\nfn main() {}\n",
    )
    .unwrap();
    let output = run(
        directory.path(),
        &[
            "check",
            "sub/./doc.rs",
            "--format",
            "github",
            "--policy",
            "standard",
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout,
        "::error file=sub/doc.rs,line=1,col=1::removable doc-block comment\n"
    );
}

#[test]
fn github_annotations_follow_the_exit_status() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("a.rs"), b"fn main() {} // remove\n").unwrap();

    let checked = run(directory.path(), &["check", "a.rs", "--format", "github"]);
    assert_eq!(checked.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(checked.stdout).unwrap(),
        "::error file=a.rs,line=1,col=14::removable line comment\n"
    );

    let scanned = run(directory.path(), &["scan", "a.rs", "--format", "github"]);
    assert_eq!(scanned.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(scanned.stdout).unwrap(),
        "::notice file=a.rs,line=1,col=14::removable line comment\n"
    );

    let overruled = run(
        directory.path(),
        &[
            "check",
            "a.rs",
            "--format",
            "github",
            "--annotation-level",
            "warning",
        ],
    );
    assert_eq!(overruled.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(overruled.stdout).unwrap(),
        "::warning file=a.rs,line=1,col=14::removable line comment\n"
    );
}

#[test]
fn json_carries_the_position_and_text_the_human_report_prints() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("a.rs"),
        b"fn main() {}\nlet s = \"ok\"; // hello\n",
    )
    .unwrap();

    let human = run(directory.path(), &["check", "a.rs"]);
    let reported = String::from_utf8(human.stdout).unwrap();
    assert!(
        reported.starts_with("a.rs:2:15: removable line comment: // hello"),
        "the human report moved: {reported}"
    );

    let scanned = run(directory.path(), &["scan", "a.rs", "--format", "json"]);
    assert_eq!(scanned.status.code(), Some(0));
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let comment = &document["files"][0]["report"]["comments"][0];
    assert_eq!(comment["line"], 2);
    assert_eq!(comment["column"], 15);
    assert_eq!(comment["text"], "// hello");
    assert_eq!(comment["end_line"], 2);
    assert_eq!(
        comment["end_column"].as_u64().unwrap(),
        comment["column"].as_u64().unwrap()
            + (comment["span"]["end"].as_u64().unwrap()
                - comment["span"]["start"].as_u64().unwrap())
    );

    let terse = run(
        directory.path(),
        &["scan", "a.rs", "--format", "json", "--no-preview"],
    );
    let document: serde_json::Value = serde_json::from_slice(&terse.stdout).unwrap();
    let comment = &document["files"][0]["report"]["comments"][0];
    assert!(comment.get("text").is_none(), "{comment}");
    assert_eq!(comment["line"], 2);
}

#[cfg(unix)]
#[test]
fn machine_reports_encode_raw_unix_paths_without_loss() {
    let directory = tempfile::tempdir().unwrap();
    if write_non_utf8_file(
        directory.path(),
        b"odd \xff,\n.rs",
        b"let value = 1; // remove\n",
    )
    .is_none()
    {
        return;
    }

    let sarif = run(directory.path(), &["check", ".", "--format", "sarif"]);
    assert_eq!(sarif.status.code(), Some(1));
    let report = String::from_utf8(sarif.stdout).unwrap();
    assert!(
        !report.contains('\u{fffd}'),
        "SARIF replaced a path byte:\n{report}"
    );
    let document: serde_json::Value = serde_json::from_str(&report).unwrap();
    let locations = artifact_locations(&document);
    assert!(!locations.is_empty(), "SARIF locates nothing:\n{report}");
    for location in locations {
        assert_eq!(location["uri"], "odd%20%FF%2C%0A.rs");
        assert_eq!(location["uriBaseId"], "%SRCROOT%");
    }

    let github = run(directory.path(), &["check", ".", "--format", "github"]);
    assert_eq!(github.status.code(), Some(1));
    let annotations = String::from_utf8(github.stdout).unwrap();
    assert!(
        annotations.contains("::error file=odd %FF%2C%0A.rs,"),
        "GitHub output lost or mis-encoded the path:\n{annotations}"
    );
    assert!(!annotations.contains('\u{fffd}'));
}

#[test]
fn json_and_jsonl_serde_names_are_frozen() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.py"),
        b"#!/usr/bin/env python3\n# SPDX-License-Identifier: MIT\nx = 1  # remove\n",
    )
    .unwrap();

    let jsonl = run(
        directory.path(),
        &["scan", "sample.py", "--format", "jsonl", "--source-map"],
    );
    assert_eq!(jsonl.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(jsonl.stdout).unwrap(),
        concat!(
            r#"{"path":"sample.py","language":"python","read_by":{"kind":"language","name":"python"},"#,
            r#""changed":true,"report":{"language":"python","#,
            r##""comments":[{"span":{"start":0,"end":22},"line":1,"column":1,"end_line":1,"end_column":23,"##,
            r##""kind":"shebang","text":"#!/usr/bin/env python3","disposition":{"action":"keep","##,
            r##""reason":"required source preamble"}},{"span":{"start":23,"end":53},"##,
            r##""line":2,"column":1,"end_line":2,"end_column":31,"kind":"license","##,
            r##""text":"# SPDX-License-Identifier: MIT","##,
            r##""disposition":{"action":"keep","reason":"conservative policy"}},"##,
            r##"{"span":{"start":61,"end":69},"line":3,"column":8,"end_line":3,"end_column":16,"##,
            r##""kind":"line","text":"# remove","##,
            r##""disposition":{"action":"remove"}}],"diagnostics":[],"valid":true},"##,
            r#""edits":[{"span":{"start":61,"end":69},"replacement":""}],"#,
            r#""source_map":{"segments":[{"original":{"start":0,"end":61},"output":{"start":0,"end":61},"exact":true},"#,
            r#"{"original":{"start":61,"end":69},"output":{"start":61,"end":61},"exact":false},"#,
            r#"{"original":{"start":69,"end":70},"output":{"start":61,"end":62},"exact":true}]}}"#,
            "\n"
        ),
        "the JSONL protocol changed"
    );

    let without = run(
        directory.path(),
        &["scan", "sample.py", "--format", "jsonl"],
    );
    let line = String::from_utf8(without.stdout).unwrap();
    assert!(
        !line.contains("source_map"),
        "the source map is written without being asked for:\n{line}"
    );
    assert!(
        line.contains(r#""edits":[{"span":{"start":61,"end":69},"replacement":""}]}"#),
        "the report after the edits changed:\n{line}"
    );

    let json = run(directory.path(), &["scan", "sample.py", "--format", "json"]);
    assert_eq!(json.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let comments = value["files"][0]["report"]["comments"].as_array().unwrap();
    assert_eq!(
        comments
            .iter()
            .map(|comment| comment["kind"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["shebang", "license", "line"]
    );
    assert_eq!(comments[0]["disposition"]["action"], "keep");
    assert_eq!(
        comments[0]["disposition"]["reason"],
        "required source preamble"
    );
    assert_eq!(comments[1]["disposition"]["action"], "keep");
    assert_eq!(
        comments[1]["disposition"]["reason"], "conservative policy",
        "the default policy keeps a licence notice"
    );
    assert_eq!(comments[2]["disposition"]["action"], "remove");
    assert_eq!(value["files"][0]["language"], "python");
}

#[test]
fn json_diagnostics_keep_the_lower_case_serde_severity() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("broken.c"), b"int x; /* open").unwrap();
    let output = run(directory.path(), &["scan", "broken.c", "--format", "json"]);
    assert_eq!(output.status.code(), Some(2));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostic = &value["files"][0]["report"]["diagnostics"][0];
    assert_eq!(diagnostic["severity"], "error");
    assert_eq!(diagnostic["code"], "unterminated-comment");
}

#[test]
fn only_default_checks_suggest_a_bare_fix() {
    let directory = repository();
    let root = directory.path();
    git(root, &["commit", "--allow-empty", "-qm", "base"]);
    fs::write(root.join(".ocomment.toml"), "version = 1\n").unwrap();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join("src/foo.rs"), "// remove\nfn f() {}\n").unwrap();
    git(root, &["add", "src"]);
    for flags in [
        &["check"][..],
        &["check", "src"],
        &["check", "--base", "HEAD"],
        &["check", "--policy", "all"],
        &["check", "--config", ".ocomment.toml"],
        &["check", "--staged", "--index-only"],
    ] {
        let output = run(root, flags);
        assert_eq!(output.status.code(), Some(1), "{flags:?}: {output:?}");
        let summary = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            summary.contains("Run `ocomment fix` to remove it."),
            flags.len() == 1,
            "{flags:?}: {summary}"
        );
        assert_eq!(
            summary.contains("with the same targets and settings"),
            flags.len() > 1,
            "{flags:?}: {summary}"
        );
    }
}

#[test]
fn a_summary_never_suggests_an_in_place_fix_for_standard_input() {
    let root = tempfile::tempdir().unwrap();
    let output = run_stdin(
        root.path(),
        &["check", "--language", "rust", "-"],
        b"// remove\nfn f() {}\n",
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let summary = String::from_utf8(output.stderr).unwrap();
    assert!(!summary.contains("fix"), "{summary}");
    assert!(summary.contains("Review the selected input"), "{summary}");
}

#[test]
fn style_explanations_do_not_suggest_adding_removals_or_widening_the_selection() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join("settings.toml"),
        "version = 1\n[style]\nspace_after_marker = true\n",
    )
    .unwrap();
    fs::write(
        root.join("sample.rs"),
        "///Docs.\npub fn f() {} // remove\n",
    )
    .unwrap();
    for format in ["human", "review", "json", "jsonl"] {
        let output = run(
            root,
            &[
                "check",
                "--explain",
                "--format",
                format,
                "--config",
                "settings.toml",
                "sample.rs",
            ],
        );
        assert_eq!(output.status.code(), Some(1), "{format}: {output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(!text.contains("ocomment fix"), "{format}: {text}");
        assert!(
            text.contains("review the suggested style change"),
            "{format}: {text}"
        );
    }
}

#[test]
fn tidy_keeps_the_same_selection_for_remaining_removals() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join("settings.toml"),
        "version = 1\n[style]\nspace_after_marker = true\n",
    )
    .unwrap();
    fs::write(
        root.join("sample.rs"),
        "///Docs.\npub fn f() {} // remove\n",
    )
    .unwrap();
    let output = run(
        root,
        &["fix", "--tidy", "--config", "settings.toml", "sample.rs"],
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let summary = String::from_utf8(output.stderr).unwrap();
    assert!(!summary.contains("ocomment check"), "{summary}");
    assert!(
        summary.contains("Repeat `check` with the same targets and settings"),
        "{summary}"
    );
}

fn keep_hints(root: &Path, selection: &[&str]) -> Vec<String> {
    let mut files = Vec::new();
    for format in ["agent", "json"] {
        let mut arguments = vec!["check", "--format", format];
        arguments.extend(selection);
        let output = run(root, &arguments);
        assert_eq!(output.status.code(), Some(1), "{arguments:?}: {output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        if format == "agent" {
            files.extend(
                text.lines()
                    .filter_map(|line| line.strip_prefix("KEEP ").map(String::from)),
            );
        } else {
            let document: serde_json::Value = serde_json::from_str(&text).unwrap();
            let groups = document["decisions"].as_array().unwrap();
            assert_eq!(groups.len(), 1, "{text}");
            if let Some(hint) = groups[0].get("keep_instead") {
                files.push(hint["file"].as_str().unwrap().to_owned());
            }
        }
    }
    files
}

#[test]
fn keep_hints_name_the_explicit_configuration() {
    let directory = repository();
    let root = directory.path();
    let file = "my policy.toml";
    fs::write(root.join(file), "version = 1\n").unwrap();
    fs::write(root.join("sample.rs"), "fn f() {} // remove\n").unwrap();
    git(root, &["add", "sample.rs"]);
    for selection in [
        ["--config", file, "sample.rs"],
        ["--config", file, "--staged"],
    ] {
        assert_eq!(keep_hints(root, &selection), [file, file], "{selection:?}");
    }
}

#[test]
fn keep_hints_skip_missing_directories_removed_by_config_resolution() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("settings.toml"), "version = 1\n").unwrap();
    fs::write(root.join("sample.rs"), "fn f() {} // remove\n").unwrap();
    let selection = ["--config", "missing/../settings.toml", "sample.rs"];
    assert_eq!(keep_hints(root, &selection), ["settings.toml"; 2]);
}

#[cfg(unix)]
#[test]
fn keep_hints_follow_the_same_parent_as_config_resolution() {
    let directory = repository();
    let root = directory.path();
    fs::create_dir_all(root.join("other/work")).unwrap();
    std::os::unix::fs::symlink(root.join("other/work"), root.join("link")).unwrap();
    fs::write(root.join("settings.toml"), "version = 1\n").unwrap();
    fs::write(
        root.join("other/settings.toml"),
        "version = 1\n[policy]\nmode = 'none'\n",
    )
    .unwrap();
    fs::write(root.join("sample.rs"), "fn f() {} // remove\n").unwrap();
    let selection = ["--config", "link/../settings.toml", "sample.rs"];
    assert_eq!(keep_hints(root, &selection), ["settings.toml"; 2]);
}

#[test]
fn keep_hints_resolve_parent_configuration_from_the_invocation_directory() {
    let directory = repository();
    let root = directory.path();
    git(root, &["commit", "--allow-empty", "-qm", "base"]);
    let child = root.join("src/module");
    fs::create_dir_all(&child).unwrap();
    fs::write(root.join(".ocomment.toml"), "version = 1\n").unwrap();
    fs::write(child.join("sample.rs"), "fn f() {} // remove\n").unwrap();
    git(root, &["add", "src"]);
    let file = Path::new("..").join("..").join(".ocomment.toml");
    let expected = file.to_str().unwrap();
    for selection in [&["--staged"][..], &["--base", "HEAD"], &["sample.rs"]] {
        assert_eq!(
            keep_hints(&child, selection),
            [expected, expected],
            "{selection:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn keep_hints_omit_configuration_paths_that_would_break_a_report_line() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(root.join("sample.rs"), "fn f() {} // remove\n").unwrap();
    for file in [
        "my\npolicy.toml",
        "my\u{85}policy.toml",
        "my\u{202e}policy.toml",
    ] {
        fs::write(root.join(file), "version = 1\n").unwrap();
        let hints = keep_hints(root, &["--config", file, "sample.rs"]);
        assert!(hints.is_empty(), "{hints:?}");
    }
}

#[test]
fn a_mixed_check_distinguishes_removals_from_rewrites() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        "version = 1\n[style]\nspace_after_marker = true\n",
    )
    .unwrap();
    fs::write(
        root.join("sample.rs"),
        "///Docs.\npub fn f() {} // remove\n",
    )
    .unwrap();
    for command in [&["check"][..], &["check", "sample.rs"]] {
        let output = run(root, command);
        assert_eq!(output.status.code(), Some(1), "{command:?}: {output:?}");
        let summary = String::from_utf8(output.stderr).unwrap();
        assert!(
            summary.contains("to apply the removals and rewrites."),
            "{summary}"
        );
    }
}

#[test]
fn style_explanations_name_the_selected_configuration() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join("my rules.toml"),
        "version = 1\n[style]\nspace_after_marker = true\n",
    )
    .unwrap();
    fs::write(root.join("sample.rs"), "///Docs.\npub fn f() {}\n").unwrap();
    for format in ["human", "review", "json", "jsonl"] {
        let output = run(
            root,
            &[
                "check",
                "--config",
                "my rules.toml",
                "--format",
                format,
                "--explain",
                "sample.rs",
            ],
        );
        assert_eq!(output.status.code(), Some(1), "{format}: {output:?}");
        let report = String::from_utf8(output.stdout).unwrap();
        assert!(
            report.contains("[style] in my rules.toml"),
            "{format}: {report}"
        );
    }
}

#[test]
fn style_explanations_trace_each_rule_across_configuration_layers() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let xdg = root.join("xdg");
    fs::create_dir_all(xdg.join("ocomment")).unwrap();
    fs::write(
        xdg.join("ocomment/config.toml"),
        "[style]\nspace_after_marker = true\n",
    )
    .unwrap();
    fs::write(
        root.join(".ocomment.toml"),
        "version = 1\n[style]\ntrailing_whitespace = false\n",
    )
    .unwrap();
    fs::write(
        root.join("sample.rs"),
        "///Docs.\npub fn f() {}\n/// More.  \npub fn g() {}\n",
    )
    .unwrap();
    let output = command()
        .current_dir(root)
        .env("XDG_CONFIG_HOME", xdg)
        .args(["check", "--format", "human", "--explain", "sample.rs"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    let sources: Vec<_> = report
        .lines()
        .filter(|line| line.contains("rewritten:"))
        .collect();
    assert_eq!(sources.len(), 2, "{report}");
    assert!(sources[0].contains("config.toml)"), "{report}");
    assert!(sources[1].contains("[style] in .ocomment.toml"), "{report}");
}

#[test]
fn explanations_identify_the_last_override_for_each_settings_table() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        r#"version = 1
[[overrides]]
paths = ["*.rs"]
[overrides.style]
space_after_marker = false
[overrides.allow]
tags = ["NOTE"]

[[overrides]]
paths = ["sample.rs"]
[overrides.style]
space_after_marker = true
"#,
    )
    .unwrap();
    fs::write(
        root.join("sample.rs"),
        "///Docs.\npub fn f() {} // NOTE: keep\n",
    )
    .unwrap();
    let output = run(root, &["check", "--explain", "sample.rs"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(
        report.contains("comment marker ([[overrides]] #1, paths = [\"sample.rs\"])"),
        "{report}"
    );
    assert!(
        report.contains("allowed tag `NOTE` ([[overrides]] #0, paths = [\"*.rs\"])"),
        "{report}"
    );
}

#[test]
fn explanations_trace_each_allowance_to_its_file_even_with_equal_limits() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let xdg = root.join("xdg");
    fs::create_dir_all(xdg.join("ocomment")).unwrap();
    fs::write(
        xdg.join("ocomment/config.toml"),
        "[policy.allow]\ntags = [\"NOTE\"]\nmax_doc_lines = 1\n",
    )
    .unwrap();
    fs::write(
        root.join(".ocomment.toml"),
        "version = 1\n[policy.allow]\nmax_lines = 1\ntrailing = false\n",
    )
    .unwrap();
    fs::write(root.join("sample.rs"), "// NOTE: keep\nfn f() {} // NOTE: trailing\n\n// a\n// b\nfn g() {}\n/// x\n/// y\npub fn h() {}\n").unwrap();
    let output = command()
        .current_dir(root)
        .env("XDG_CONFIG_HOME", xdg)
        .args([
            "check",
            "--format",
            "human",
            "--explain",
            "--trace",
            "human",
            "sample.rs",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    for bytes in [output.stdout, output.stderr] {
        let report = String::from_utf8(bytes).unwrap();
        let locations: Vec<_> = report
            .lines()
            .filter(|line| line.contains("[policy.allow] in "))
            .map(|line| line.contains("config.toml)"))
            .collect();
        assert_eq!(
            locations,
            [true, false, false, false, true, true],
            "{report}"
        );
    }
}

#[test]
fn explanations_trace_expiration_rules_by_tag() {
    let directory = repository();
    let root = directory.path();
    let xdg = root.join("xdg");
    fs::create_dir_all(xdg.join("ocomment")).unwrap();
    fs::write(
        xdg.join("ocomment/config.toml"),
        "[policy.allow.expiry]\nTODO = \"30d\"\nFIXME = \"1d\"\n",
    )
    .unwrap();
    fs::write(
        root.join(".ocomment.toml"),
        "version = 1\n[policy.allow.expiry]\nFIXME = \"7d\"\n",
    )
    .unwrap();
    fs::write(
        root.join("sample.rs"),
        "// TODO: track\nfn f() {}\n// FIXME: decide\nfn g() {}\n",
    )
    .unwrap();
    let mut settings = Vec::new();
    for committed in [false, true] {
        if committed {
            git(root, &["add", "sample.rs"]);
            let date = "2001-01-01T00:00:00 +0000";
            let result = common::isolated(git_program())
                .current_dir(root)
                .env("GIT_AUTHOR_DATE", date)
                .env("GIT_COMMITTER_DATE", date)
                .args(["commit", "-qm", "base"])
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
        }
        let output = command()
            .current_dir(root)
            .env("XDG_CONFIG_HOME", &xdg)
            .args(["check", "--format", "human", "--explain", "sample.rs"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(i32::from(committed)),
            "{output:?}"
        );
        let report = String::from_utf8(output.stdout).unwrap();
        let locations: Vec<_> = report
            .lines()
            .filter(|line| line.contains("[policy.allow.expiry] in "))
            .map(|line| line.contains("config.toml)"))
            .collect();
        settings.push(locations);
    }
    assert_eq!(settings, [[true, false], [true, false]]);
}

#[test]
fn check_writes_its_summary_to_standard_error() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "sample.rs"]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stdout.contains("removable line comment"),
        "check output is:\n{stdout}"
    );
    assert!(
        !stdout.contains("Found"),
        "the summary leaked onto stdout:\n{stdout}"
    );
    assert_eq!(
        stderr,
        "Found 1 removable comment in 1 file (1 file scanned). \
         Use `fix` with the same targets and settings to remove it.\n"
    );
}

#[test]
fn a_clean_check_summarizes_the_files_it_scanned() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("sample.rs"), b"let x = 1;\n").unwrap();
    let output = run(directory.path(), &["check", "sample.rs"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "No removable comments in 1 file.\n"
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "");
}

#[test]
fn diff_keeps_the_patch_on_stdout_and_summarizes_on_stderr() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["diff", "sample.rs"]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("--- a/sample.rs"), "diff is:\n{stdout}");
    assert!(
        !stdout.contains("Found"),
        "the summary leaked into the patch:\n{stdout}"
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Found 1 removable comment in 1 file (1 file scanned). \
         Use `fix` with the same targets and settings to apply the patch.\n"
    );
}

#[test]
fn fix_reports_every_changed_file_and_summarizes_on_stderr() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["fix", "sample.rs"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "fixed sample.rs: removed 1 comment\n"
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Removed 1 comment in 1 file (1 file scanned); each re-scanned clean and idempotent before writing.\n"
    );
}

#[test]
fn a_clean_fix_says_there_was_nothing_to_do() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("sample.rs"), b"let x = 1;\n").unwrap();
    let output = run(directory.path(), &["fix", "sample.rs"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "");
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Nothing to fix in 1 file.\n"
    );
}

#[test]
fn scan_summarizes_the_comment_counts() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("a.py"),
        b"#!/usr/bin/env python3\nx = 1  # remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["scan", "a.py"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Scanned 1 file: 2 comments (1 removable, 1 kept).\n"
    );
}

#[test]
fn quiet_drops_the_commentary_and_keeps_the_findings() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "-q", "sample.rs"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "sample.rs:1:12: removable line comment: // remove\n"
    );
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
}

#[test]
fn quiet_and_verbose_cannot_be_combined() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["check", "-q", "-v"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("cannot be used with"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn verbose_traces_the_root_target_config_and_kinds() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "-v", "sample.rs"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("root: "), "verbose trace is:\n{stderr}");
    assert!(
        stderr.contains("target: sample.rs"),
        "verbose trace is:\n{stderr}"
    );
    assert!(stderr.contains("config: "), "verbose trace is:\n{stderr}");
    assert!(
        stderr.contains("kinds: line 1 removable"),
        "verbose trace is:\n{stderr}"
    );
}

#[test]
fn directory_walks_fold_skipped_files_into_the_summary() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    let output = run(directory.path(), &["check", "."]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        !stdout.contains("notes.unknownext"),
        "a walked skip was listed individually:\n{stdout}"
    );
    assert!(
        stderr.contains("1 file skipped (unknown language: 1; use -v to list)."),
        "summary is:\n{stderr}"
    );
}

#[test]
fn verbose_lists_the_folded_skips() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    let output = run(directory.path(), &["check", "-v", "."]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains(&format!("notes.unknownext: skipped: {NO_LANGUAGE}")),
        "verbose check output is:\n{stdout}"
    );
}

#[test]
fn an_explicit_unknown_language_argument_is_still_listed() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    let output = run(directory.path(), &["check", "notes.unknownext"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains(&format!("notes.unknownext: skipped: {NO_LANGUAGE}")),
        "check output is:\n{stdout}"
    );
}

#[test]
fn machine_formats_never_emit_the_summary() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    for format in ["json", "jsonl", "sarif", "github"] {
        let output = run(
            directory.path(),
            &[
                "check",
                "sample.rs",
                "-v",
                "--progress",
                "always",
                "--format",
                format,
            ],
        );
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            "",
            "the {format} format wrote to standard error"
        );
    }
}

#[test]
fn a_blocked_fix_does_not_claim_removals() {
    let directory = tempfile::tempdir().unwrap();
    let good = directory.path().join("good.rs");
    let original = b"let x = 1; // remove\n";
    fs::write(&good, original).unwrap();
    fs::write(directory.path().join("broken.c"), b"int x; /* open").unwrap();
    let output = run(directory.path(), &["fix", "."]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(&good).unwrap(), original);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        !stdout.contains("fixed "),
        "fix claimed a write that was blocked:\n{stdout}"
    );
    assert!(
        stderr.contains("1 file has invalid syntax; nothing was written for it (use --force-invalid to apply known-safe edits)."),
        "summary is:\n{stderr}"
    );
    assert!(
        !stderr.contains("Removed "),
        "summary claims removals that were blocked:\n{stderr}"
    );
}

#[test]
fn staged_runs_also_emit_the_summary() {
    let directory = repository();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    git(directory.path(), &["add", "sample.rs"]);
    let output = run(directory.path(), &["check", "--staged"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Found 1 removable comment in 1 file (1 file scanned). \
         Use `fix` with the same targets and settings to remove it.\n"
    );
}

#[test]
fn help_lists_the_verbosity_and_progress_flags() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["check", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    for needle in ["-q, --quiet", "-v, --verbose", "--progress <WHEN>"] {
        assert!(
            help.contains(needle),
            "`check --help` lacks {needle}:\n{help}"
        );
    }
    assert!(
        help.contains("live scanning counter"),
        "`--progress` does not say that it draws the live counter:\n{help}"
    );
    assert!(
        !help.contains("progress indicator"),
        "`--progress` describes the live counter it draws, not a vague \
         indicator:\n{help}"
    );
}

#[test]
fn quiet_help_says_what_it_keeps() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["check", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(
        help.contains("Drop the run summary and notes"),
        "`-q` does not say what it drops:\n{help}"
    );
    assert!(
        help.contains("still written"),
        "`-q` does not say what it keeps:\n{help}"
    );
    assert!(
        !help.contains("Print nothing but errors"),
        "`-q` still claims to print nothing:\n{help}"
    );
}

fn many_files(count: usize) -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    for index in 0..count {
        fs::write(
            directory.path().join(format!("file{index:03}.rs")),
            b"let x = 1; // remove\n",
        )
        .unwrap();
    }
    directory
}

#[test]
fn progress_always_draws_a_live_counter_and_keeps_the_summary() {
    let directory = many_files(120);
    let output = run(directory.path(), &["check", "--progress", "always", "."]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("ocomment: scanning 120/120 files"),
        "progress counter is missing from:\n{stderr:?}"
    );
    assert!(
        stderr.contains("\r\x1b[2K"),
        "the counter line was never cleared:\n{stderr:?}"
    );
    assert!(
        stderr.contains(
            "Found 120 removable comments in 120 files (120 files scanned). \
             Use `fix` with the same targets and settings to remove them.\n"
        ),
        "summary is missing from:\n{stderr:?}"
    );
}

#[test]
fn progress_never_draws_nothing_and_quiet_wins_over_progress() {
    let directory = many_files(120);
    let output = run(directory.path(), &["check", "--progress", "never", "."]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        !stderr.contains("scanning"),
        "`--progress never` still drew a counter:\n{stderr:?}"
    );
    let quiet = run(
        directory.path(),
        &["check", "-q", "--progress", "always", "."],
    );
    assert_eq!(quiet.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(quiet.stderr).unwrap(),
        "",
        "`-q` did not silence the progress counter"
    );
}

#[test]
fn check_previews_the_comment_text_on_the_reported_line() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // TODO remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "sample.rs"]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains(": removable line comment: // TODO remove"),
        "check output is:\n{stdout}"
    );
    assert_eq!(
        stdout,
        "sample.rs:1:12: removable line comment: // TODO remove\n"
    );
}

#[test]
fn no_preview_restores_the_bare_reported_line() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // TODO remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "--no-preview", "sample.rs"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "sample.rs:1:12: removable line comment\n"
    );
}

#[test]
fn scan_previews_the_comment_text_folded_onto_one_line() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("block.c"),
        b"int x; /* first\n   second */\n",
    )
    .unwrap();
    let output = run(directory.path(), &["scan", "block.c"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.starts_with("block.c:1:8: block "),
        "scan output is:\n{stdout}"
    );
    assert!(
        stdout.contains("7..28: /* first second */\n"),
        "scan output is:\n{stdout}"
    );
    assert_eq!(stdout.lines().count(), 1, "scan output is:\n{stdout}");
}

#[test]
fn a_previewed_comment_cannot_inject_escape_sequences() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("evil.rs"),
        b"let x = 1; // \x1b[31mred\x1b[0m boom\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "evil.rs"]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        !stdout.contains('\x1b'),
        "an escape byte reached the terminal:\n{stdout:?}"
    );
    assert!(
        stdout.contains("// \u{fffd}[31mred\u{fffd}[0m boom"),
        "check output is:\n{stdout:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_reported_path_cannot_inject_escape_sequences() {
    use std::os::unix::ffi::OsStringExt;

    let directory = tempfile::tempdir().unwrap();
    let name = std::ffi::OsString::from_vec(b"evil\x1b[2Jname.rs".to_vec());
    fs::write(directory.path().join(&name), b"let x = 1; // remove me\n").unwrap();
    let unreadable = std::ffi::OsString::from_vec(b"evil\x1b[2Jskip.bin".to_vec());
    fs::write(directory.path().join(&unreadable), b"\x00\x01binary\n").unwrap();

    let output = run(directory.path(), &["check", "-v", "."]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !output.stdout.contains(&0x1b),
        "an escape byte reached the report: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        !output.stderr.contains(&0x1b),
        "an escape byte reached the summary: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("evil\u{fffd}[2Jname.rs:1:12: removable line comment"),
        "the report lost the file it names:\n{stdout}"
    );
    assert!(
        stdout.contains("evil\u{fffd}[2Jskip.bin: skipped: binary file"),
        "the skip lost the file it names:\n{stdout}"
    );

    let linked = run(
        directory.path(),
        &["check", "-v", ".", "--hyperlinks", "always"],
    );
    assert_eq!(
        linked.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&linked.stderr)
    );
    let linked_stdout = String::from_utf8(linked.stdout).unwrap();
    assert!(
        linked_stdout.contains("\x1b]8;;file://"),
        "no hyperlink was written to link a path with:\n{linked_stdout}"
    );
    let unframed = linked_stdout.replace("\x1b]8;;", "").replace("\x1b\\", "");
    assert!(
        !unframed.contains('\x1b'),
        "an escape byte reached the report outside the hyperlink frame: {unframed:?}"
    );
    assert!(
        linked_stdout.contains("%1B%5B2Jname.rs"),
        "the link target forwarded the name instead of encoding it:\n{linked_stdout}"
    );
}

#[cfg(unix)]
#[test]
fn a_reported_path_keeps_the_spacing_of_the_name_it_reports() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("ta\tb.rs"),
        b"let x = 1; // remove me\n",
    )
    .unwrap();
    fs::write(
        directory.path().join(" lead.rs"),
        b"let x = 1; // remove me\n",
    )
    .unwrap();

    let output = run(directory.path(), &["check", "."]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("ta\u{fffd}b.rs:1:12: removable line comment"),
        "the tab in a file name vanished from the report:\n{stdout}"
    );
    assert!(
        stdout
            .lines()
            .any(|line| line == " lead.rs:1:12: removable line comment: // remove me"),
        "the leading space in a file name vanished from the report:\n{stdout}"
    );
}

#[test]
fn a_file_reached_twice_is_skipped_once() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("plain.txt"), b"nothing to scan\n").unwrap();

    let output = run(
        directory.path(),
        &["check", ".", "plain.txt", "--format", "github"],
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let annotations: Vec<_> = stdout
        .lines()
        .filter(|line| line.contains("plain.txt"))
        .collect();
    assert_eq!(
        annotations.len(),
        1,
        "one file was annotated more than once:\n{stdout}"
    );
    assert!(
        annotations[0].starts_with("::notice file=plain.txt,title=OComment skipped file::"),
        "the skip was not reported as a notice:\n{stdout}"
    );
}

#[test]
fn an_invalid_policy_regex_cannot_inject_escape_sequences() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("a.rs"), b"let x = 1; // remove me\n").unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        "version = 1\n[policy]\nkeep_regex = [\"\\u001B[2J(\"]\n",
    )
    .unwrap();

    let output = run(directory.path(), &["check", "a.rs"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "an invalid regex was accepted:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !output.stderr.contains(&0x1b),
        "an escape byte reached the terminal: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("invalid comment policy regex `\u{fffd}[2J(`"),
        "the error lost the pattern it rejects:\n{error}"
    );
}

#[test]
fn an_invalid_file_glob_cannot_inject_escape_sequences() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("a.rs"), b"let x = 1; // remove me\n").unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        "version = 1\n[files]\nexclude = [\"\\u001B[2J[\"]\n",
    )
    .unwrap();

    let output = run(directory.path(), &["check", "a.rs"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "an invalid glob was accepted:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !output.stderr.contains(&0x1b),
        "an escape byte reached the terminal: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("invalid file glob `\u{fffd}[2J[`"),
        "the error lost the pattern it rejects:\n{error}"
    );
    assert!(
        error.lines().count() == 1,
        "the error spread over more than one line:\n{error}"
    );
}

#[test]
fn github_annotations_fold_walked_skips_away_unless_asked() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("a.rs"), b"let x = 1; // remove\n").unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();

    let quiet = run(directory.path(), &["check", "--format", "github"]);
    let stdout = String::from_utf8(quiet.stdout).unwrap();
    assert!(stdout.contains("::error file=a.rs"), "{stdout}");
    assert!(
        !stdout.contains("notes.unknownext"),
        "a walked skip was annotated without -v:\n{stdout}"
    );

    let loud = run(directory.path(), &["check", "--format", "github", "-v"]);
    let verbose = String::from_utf8(loud.stdout).unwrap();
    assert!(
        verbose.contains("::notice file=notes.unknownext,title=OComment skipped file::"),
        "-v lost the walked skip:\n{verbose}"
    );

    let named = run(
        directory.path(),
        &["check", "notes.unknownext", "--format", "github"],
    );
    let explicit = String::from_utf8(named.stdout).unwrap();
    assert!(
        explicit.contains("::notice file=notes.unknownext,title=OComment skipped file::"),
        "a path the caller named lost its annotation:\n{explicit}"
    );

    let missing = run(
        directory.path(),
        &["check", "gone.rs", "--format", "github"],
    );
    let failure = String::from_utf8(missing.stdout).unwrap();
    assert!(
        failure.contains("::error file=gone.rs,title=OComment I/O error::"),
        "an I/O error lost its annotation:\n{failure}"
    );
}

#[test]
fn quiet_does_not_take_annotations_off_a_machine_format() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("a.rs"), b"let x = 1; // remove\n").unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();

    let named = run(
        directory.path(),
        &["check", "notes.unknownext", "--format", "github", "-q"],
    );
    let explicit = String::from_utf8(named.stdout).unwrap();
    assert!(
        explicit.contains("::notice file=notes.unknownext,title=OComment skipped file::"),
        "-q took the annotation off a path the caller named:\n{explicit}"
    );

    let missing = run(
        directory.path(),
        &["check", "gone.rs", "--format", "github", "-q"],
    );
    let failure = String::from_utf8(missing.stdout).unwrap();
    assert!(
        failure.contains("::error file=gone.rs,title=OComment I/O error::"),
        "-q took the annotation off an I/O error:\n{failure}"
    );

    let walked = run(directory.path(), &["check", "--format", "github", "-q"]);
    let stdout = String::from_utf8(walked.stdout).unwrap();
    assert!(stdout.contains("::error file=a.rs"), "{stdout}");
    assert!(
        !stdout.contains("notes.unknownext"),
        "a walked skip was annotated without -v:\n{stdout}"
    );
}

#[test]
fn an_invalid_policy_regex_is_reported_whole_on_one_line() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        "version = 1\n[policy]\nkeep_regex = [\"[\\u001Ba-\"]\n",
    )
    .unwrap();

    let output = run(directory.path(), &["check"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        !output.stderr.contains(&0x1b),
        "an escape byte reached the terminal: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        error.trim_end().lines().count(),
        1,
        "the parse error spilled over more than one line:\n{error}"
    );
    assert!(
        error.contains(
            "invalid comment policy regex `[\u{fffd}a-`: \
             regex parse error: [\u{fffd}a- ^ error: unclosed character class"
        ),
        "the parse error was not folded, or was cut short of the reason:\n{error}"
    );
}

#[test]
fn an_invalid_configuration_is_reported_whole_on_one_line() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[files]\ninclude = [\"a\x07 b\"]\n",
    )
    .unwrap();

    let output = run(directory.path(), &["check"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        !output.stderr.contains(&0x07),
        "a control byte reached the terminal: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        error.trim_end().lines().count(),
        1,
        "the parse error spilled over more than one line:\n{error}"
    );
    assert!(
        error.contains("invalid configuration "),
        "the error lost the file it rejects:\n{error}"
    );
    assert!(
        error.contains("include = [\"a\u{fffd} b\"]"),
        "the quoted line was not folded, or lost the byte that is wrong with it:\n{error}"
    );
    assert!(
        error.contains("invalid basic string"),
        "the error was cut short of the reason:\n{error}"
    );
}

#[test]
fn an_invalid_configuration_names_its_file_without_ringing_the_terminal() {
    let parent = tempfile::tempdir().unwrap();
    let control = if cfg!(windows) { '\u{202e}' } else { '\u{7}' };
    let directory = parent.path().join(format!("ring{control}ing"));
    fs::create_dir(&directory).unwrap();
    fs::write(
        directory.join(".ocomment.toml"),
        b"version = 1\n\n[files]\ninclude = [\n",
    )
    .unwrap();

    let output = run(&directory, &["check"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        !error.contains(control),
        "a control from the path reached the terminal: {error:?}"
    );
    assert!(
        error.contains("invalid configuration ") && error.contains(".ocomment.toml"),
        "the error lost the file it rejects:\n{error}"
    );
    assert!(
        error.contains("ring\u{fffd}ing"),
        "the directory the file was found in was dropped from the error:\n{error}"
    );
}

#[test]
fn a_long_comment_preview_is_truncated_with_an_ellipsis() {
    let directory = tempfile::tempdir().unwrap();
    let comment = "x".repeat(200);
    fs::write(
        directory.path().join("long.rs"),
        format!("let x = 1; // {comment}\n"),
    )
    .unwrap();
    let output = run(directory.path(), &["check", "long.rs"]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let (_, preview) = stdout.trim_end().rsplit_once(": ").unwrap();
    assert!(preview.ends_with('…'), "preview is:\n{preview}");
    assert_eq!(preview.chars().count(), 72, "preview is:\n{preview}");
}

#[test]
fn help_documents_the_preview_switch() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["check", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(
        help.contains("--no-preview"),
        "`check --help` lacks --no-preview:\n{help}"
    );
}

#[test]
fn man_page_renders_real_sections_instead_of_one_extra_blob() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["man"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let page = String::from_utf8(output.stdout).unwrap();
    for needle in [
        ".SH EXIT STATUS",
        r"\fBcheck\fR or \fBfix\fR needs a decision on a Rust summary.",
        ".SH FILES",
        ".SH EXAMPLES",
        r"Run the default command, \fBcheck\fR, on the current directory.",
        ".SH SEE ALSO",
    ] {
        assert!(page.contains(needle), "man page lacks {needle}:\n{page}");
    }
    assert!(
        !page.contains(".SH EXTRA"),
        "the help blob is still dumped verbatim:\n{page}"
    );
}

#[test]
fn a_previewed_comment_cannot_reorder_the_line_with_bidi_controls() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("bidi.rs"),
        "let x = 1; // \u{202e}drowssap\u{202c} end\n".as_bytes(),
    )
    .unwrap();
    let output = run(directory.path(), &["check", "bidi.rs"]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        !stdout.contains('\u{202e}'),
        "a bidi override reached the terminal:\n{stdout:?}"
    );
    assert_eq!(
        stdout,
        "bidi.rs:1:12: removable line comment: // \u{fffd}drowssap\u{fffd} end\n"
    );
}

#[test]
fn a_named_skip_is_not_counted_twice_in_the_summary() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    let output = run(
        directory.path(),
        &["check", "sample.rs", "notes.unknownext"],
    );
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stdout.contains(&format!("notes.unknownext: skipped: {NO_LANGUAGE}")),
        "check output is:\n{stdout}"
    );
    assert_eq!(
        stderr,
        "Found 1 removable comment in 1 file (1 file scanned). \
         Use `fix` with the same targets and settings to remove it.\n"
    );
}

#[test]
fn a_run_that_scans_nothing_reports_the_skips_instead() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    let output = run(directory.path(), &["check", "."]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Nothing to check: 1 file skipped (unknown language: 1; use -v to list).\n"
    );
}

#[test]
fn the_summary_pluralizes_every_noun() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("a.rs"),
        b"let x = 1; // one\nlet y = 2; // two\n",
    )
    .unwrap();
    fs::write(directory.path().join("b.rs"), b"let z = 3; // three\n").unwrap();
    let output = run(directory.path(), &["check", "a.rs", "b.rs"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        stderr,
        "Found 3 removable comments in 2 files (2 files scanned). \
         Use `fix` with the same targets and settings to remove them.\n"
    );
    assert!(!stderr.contains("(s)"), "summary is:\n{stderr}");
}

#[cfg(unix)]
#[test]
fn the_summary_counts_io_errors() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "sample.rs", "missing.rs"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("1 I/O error."),
        "the summary hides the I/O error:\n{stderr}"
    );
}

#[test]
fn quiet_diff_still_writes_the_patch() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["diff", "-q", "sample.rs"]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("--- a/sample.rs"), "diff is:\n{stdout}");
    assert!(
        stdout.contains("-let x = 1; // remove"),
        "diff is:\n{stdout}"
    );
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
}

#[test]
fn quiet_scan_still_writes_the_listing() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("a.py"),
        b"#!/usr/bin/env python3\nx = 1  # remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["scan", "-q", "a.py"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.lines().count(), 2, "scan output is:\n{stdout}");
    assert!(
        stdout.contains("a.py:2:8: line remove "),
        "scan output is:\n{stdout}"
    );
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
}

#[test]
fn a_run_of_only_named_skips_does_not_repeat_them() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    let output = run(directory.path(), &["check", "notes.unknownext"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains(&format!("notes.unknownext: skipped: {NO_LANGUAGE}"))
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Nothing to check.\n"
    );
}

#[test]
fn stdin_filename_selects_a_reader_without_opening_the_named_path() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(root.join("sample.rs"), b"let x = 1; // disk\n").unwrap();
    for (name, input, output) in [
        (
            "sample.rs",
            "let s = \"// data\"; // drop\n",
            "let s = \"// data\"; \n",
        ),
        ("demo.py", "x = '# text' # drop\n", "x = '# text' \n"),
        (
            "Jenkinsfile",
            "echo '// source' // drop\n",
            "echo '// source' \n",
        ),
        (
            "proof.lean",
            "def s := \"-- text\" -- drop\n",
            "def s := \"-- text\" \n",
        ),
        (
            "a.lagda.md",
            "Prose -- keep\n```agda\nx -- drop\n```\n",
            "Prose -- keep\n```agda\nx \n```\n",
        ),
    ] {
        let stripped = run_stdin(root, &["strip", "--stdin-filename", name], input.as_bytes());
        assert!(stripped.status.success(), "{name}: {stripped:?}");
        assert_eq!(stripped.stdout, output.as_bytes());
        for command in ["check", "diff", "scan"] {
            let result = run_stdin(
                root,
                &[command, "--stdin-filename", name, "-"],
                input.as_bytes(),
            );
            assert_eq!(
                result.status.code(),
                Some(if command == "scan" { 0 } else { 1 }),
                "{result:?}"
            );
            let text = String::from_utf8(result.stdout).unwrap();
            assert!(text.contains("<stdin>") && !text.contains("disk"), "{text}");
        }
    }
    assert_eq!(
        fs::read(root.join("sample.rs")).unwrap(),
        b"let x = 1; // disk\n"
    );
    for name in ["demo.py", "proof.lean", "Jenkinsfile", "a.lagda.md"] {
        assert!(!root.join(name).exists(), "{name}");
    }
}

#[test]
fn github_codeowners_resolves_named_buffers_from_the_working_directory() {
    let directory = repository();
    let root = directory.path();
    let cwd = root.join(".github");
    fs::create_dir(&cwd).unwrap();
    let source = b"file#part @team # note\n";
    let expected = b"file#part @team \n";
    for name in [
        "CODEOWNERS",
        "./CODEOWNERS",
        "missing/../CODEOWNERS",
        "../.github/CODEOWNERS",
        cwd.join("CODEOWNERS").to_str().unwrap(),
    ] {
        let result = run_stdin(&cwd, &["strip", "--stdin-filename", name], source);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, expected, "{name}");
    }
    let parent = run_stdin(
        &cwd,
        &["strip", "--stdin-filename", "../CODEOWNERS"],
        source,
    );
    assert!(parent.status.success(), "{parent:?}");
    assert_eq!(parent.stdout, source);
    assert!(!cwd.join("CODEOWNERS").exists());
}

#[test]
fn github_codeowners_resolves_relative_files_without_rebasing_index_paths() {
    let directory = repository();
    let root = directory.path();
    let cwd = root.join(".github");
    fs::create_dir(&cwd).unwrap();
    let source = b"* @team # note\n";
    fs::write(root.join("CODEOWNERS"), source).unwrap();
    fs::write(cwd.join("CODEOWNERS"), source).unwrap();
    git(root, &["add", ".github/CODEOWNERS", "CODEOWNERS"]);
    let staged = run(
        &cwd,
        &[
            "fix",
            "--staged",
            "--index-only",
            "CODEOWNERS",
            "../CODEOWNERS",
        ],
    );
    assert_eq!(staged.status.code(), Some(1), "{staged:?}");
    assert_eq!(git(root, &["show", ":CODEOWNERS"]), source);
    assert_eq!(git(root, &["show", ":.github/CODEOWNERS"]), b"* @team \n");
    let fixed = run(&cwd, &["fix", "CODEOWNERS"]);
    assert!(fixed.status.success(), "{fixed:?}");
    assert_eq!(fs::read(cwd.join("CODEOWNERS")).unwrap(), b"* @team \n");
}

#[test]
fn github_codeowners_recognizes_only_separate_hashes() {
    let dir = repository();
    let root = dir.path();
    fs::create_dir_all(root.join(".github")).unwrap();
    let path = ".github/CODEOWNERS";
    let input = "# team\nfile#name @dev # review\n*.rs @lib\t#other\n";
    let expected = "\nfile#name @dev \n*.rs @lib\t\n";
    fs::write(root.join(path), input).unwrap();
    git(root, &["add", path]);
    let stripped = run_stdin(root, &["strip", "--stdin-filename", path], input.as_bytes());
    assert!(stripped.status.success(), "{stripped:?}");
    assert_eq!(stripped.stdout, expected.as_bytes());
    let fixed = run(root, &["fix", "--staged", "--index-only", path]);
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    assert_eq!(
        git(root, &["show", ":.github/CODEOWNERS"]),
        expected.as_bytes()
    );
    assert_eq!(fs::read_to_string(root.join(path)).unwrap(), input);
    for name in [
        "CODEOWNERS",
        ".gitlab/CODEOWNERS",
        "docs/CODEOWNERS",
        ".gitignore",
    ] {
        let parent = run_stdin(root, &["strip", "--stdin-filename", name], input.as_bytes());
        assert!(parent.status.success(), "{name}: {parent:?}");
        assert_eq!(
            parent.stdout,
            input.trim_start_matches("# team").as_bytes(),
            "{name}"
        );
    }
    fs::write(
        root.join(".ocomment.toml"),
        "version = 1\n[profiles.local]\nfilenames = [\"CODEOWNERS\"]\nline_comments = [{start = \";;\"}]\n",
    )
    .unwrap();
    let local = run_stdin(
        root,
        &["strip", "--stdin-filename", path],
        b"* @dev # team ;; drop\n",
    );
    assert!(local.status.success(), "{local:?}");
    assert_eq!(local.stdout, b"* @dev # team \n");
}

#[cfg(unix)]
#[test]
fn profile_filenames_keep_literal_backslashes_in_unix_names() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        r#"version = 1
[profiles.local]
filenames = ['prod\RULES']
line_comments = [{ start = "@@" }]
"#,
    )
    .unwrap();
    let out = run_stdin(
        root,
        &["strip", "--stdin-filename", r"prod\RULES"],
        b"x @@ note\n",
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"x \n");
}

#[test]
fn staged_profiles_use_the_git_work_tree_with_an_external_git_directory() {
    let directory = repository();
    let root = directory.path();
    let cwd = root.join("sub");
    fs::create_dir(&cwd).unwrap();
    fs::write(
        root.join(".ocomment.toml"),
        r##"version = 1
[profiles.base]
filenames = ["Example.custom"]
line_comments = [{ start = ";;" }]
[profiles.nested]
filenames = ["sub/Example.custom"]
line_comments = [{ start = "#" }]
"##,
    )
    .unwrap();
    let source = b"x # value ;; note\n";
    fs::write(root.join("Example.custom"), source).unwrap();
    fs::write(cwd.join("Example.custom"), source).unwrap();
    git(root, &["add", "Example.custom", "sub/Example.custom"]);
    fs::rename(root.join(".git"), root.join("metadata")).unwrap();
    let fixed = command()
        .current_dir(&cwd)
        .env("PATH", test_path())
        .env("GIT_DIR", root.join("metadata"))
        .env("GIT_WORK_TREE", root)
        .args(["fix", "--staged", "--index-only"])
        .output()
        .unwrap();
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    let staged = |path| git(root, &["--git-dir=metadata", "show", path]);
    assert_eq!(staged(":Example.custom"), b"x # value \n");
    assert_eq!(staged(":sub/Example.custom"), b"x \n");
    assert_eq!(fs::read(root.join("Example.custom")).unwrap(), source);
    assert_eq!(fs::read(cwd.join("Example.custom")).unwrap(), source);
}

#[test]
fn profile_filenames_match_the_longest_component_suffix() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        r#"version = 1
[profiles.base]
filenames = ["RULES"]
line_comments = [{ start = "//" }]
[profiles.directory]
filenames = ["build/RULES"]
line_comments = [{ start = ";;" }]
[profiles.nested]
filenames = ["ci/build/RULES"]
line_comments = [{ start = "--" }]
[profiles.invalid]
filenames = ["", "/ci/build/RULES", "build//RULES", "ci/./build/RULES"]
line_comments = [{ start = "!" }]
"#,
    )
    .unwrap();
    for (name, expected) in [
        ("ci/build/RULES", "x ! \n"),
        ("a/ci/build/RULES", "x ! \n"),
        ("other/build/RULES", "x ! -- \n"),
        ("other/rebuild/RULES", "x ! -- ;; \n"),
        ("RULES", "x ! -- ;; \n"),
    ] {
        let out = run_stdin(
            root,
            &["strip", "--stdin-filename", name],
            b"x ! -- ;; // note\n",
        );
        assert!(out.status.success(), "{name}: {out:?}");
        assert_eq!(out.stdout, expected.as_bytes(), "{name}");
    }
}

#[test]
fn stdin_filename_obeys_profile_override_and_explicit_language_precedence() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        r#"version = 1
[profiles.local]
extensions = ["hs"]
line_comments = [{ start = ";;" }]

[[overrides]]
paths = ["generated/**"]
policy = "none"
"#,
    )
    .unwrap();
    let source = b"x = 1 ;; profile -- ordinary\n";
    let strip = |args: &[&str]| {
        let out = run_stdin(root, args, source);
        assert!(out.status.success(), "{out:?}");
        out.stdout
    };
    assert_eq!(strip(&["strip", "--stdin-filename", "x.hs"]), b"x = 1 \n");
    assert_eq!(
        strip(&["strip", "--stdin-filename", "x.hs", "--language", "haskell"]),
        b"x = 1 ;; profile \n"
    );
    assert_eq!(
        strip(&["strip", "--stdin-filename", "generated/x.hs"]),
        source
    );
    let traced = run_stdin(
        root,
        &[
            "check",
            "--stdin-filename",
            "generated/x.hs",
            "--explain",
            "-",
        ],
        source,
    );
    assert!(traced.status.success(), "{traced:?}");
}

#[test]
fn stdin_filename_honors_disabled_languages_unless_explicitly_selected() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[languages.rust]\nenabled = false\n",
    )
    .unwrap();
    let source = b"fn main() {} // drop\n";
    let skipped = run_stdin(
        root,
        &["check", "--stdin-filename", "x.rs", "--format", "json", "-"],
        source,
    );
    assert!(skipped.status.success(), "{skipped:?}");
    assert!(String::from_utf8_lossy(&skipped.stdout).contains("language disabled"));
    let refused = run_stdin(root, &["strip", "--stdin-filename", "x.rs"], source);
    assert_eq!(refused.status.code(), Some(2), "{refused:?}");
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("language disabled"));
    let explicit = run_stdin(
        root,
        &["strip", "--stdin-filename", "x.rs", "--language", "rust"],
        source,
    );
    assert!(explicit.status.success(), "{explicit:?}");
    assert_eq!(explicit.stdout, b"fn main() {} \n");
}

#[test]
fn stdin_filename_requires_standard_input_and_never_becomes_a_target() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let path = root.join("x.hs");
    let before = b"x = 1 -- note\n";
    fs::write(&path, before).unwrap();
    for args in [
        vec!["check", "--stdin-filename", "x.hs"],
        vec!["fix", "--stdin-filename", "x.hs", "x.hs"],
        vec!["check", "--base", "HEAD", "--stdin-filename", "x.hs", "-"],
        vec!["scan", "--staged", "--stdin-filename", "x.hs", "-"],
    ] {
        let result = run_stdin(root, &args, before);
        assert_eq!(result.status.code(), Some(2), "{args:?}: {result:?}");
        let message = if args.contains(&"--base") {
            "cannot read standard input with --base"
        } else if args.contains(&"--staged") {
            "cannot read standard input with --staged"
        } else {
            "--stdin-filename requires"
        };
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(message),
            "{result:?}"
        );
    }
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn a_dash_reads_standard_input_as_a_file() {
    let directory = tempfile::tempdir().unwrap();
    let output = run_stdin(
        directory.path(),
        &["check", "--language", "rust", "-"],
        b"let x = 1; // note\n",
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "<stdin>:1:12: removable line comment: // note\n"
    );
}

#[test]
fn a_dash_diffs_standard_input_under_the_pseudo_path() {
    let directory = tempfile::tempdir().unwrap();
    let output = run_stdin(
        directory.path(),
        &["diff", "--language", "rust", "-"],
        b"let x = 1; // note\n",
    );
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("--- a/<stdin>\n"), "diff is:\n{stdout}");
    assert!(stdout.contains("-let x = 1; // note"), "diff is:\n{stdout}");
}

#[test]
fn a_dash_names_standard_input_in_json() {
    let directory = tempfile::tempdir().unwrap();
    let output = run_stdin(
        directory.path(),
        &["check", "--format", "json", "--language", "rust", "-"],
        b"let x = 1; // note\n",
    );
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("\"path\": \"<stdin>\""),
        "json is:\n{stdout}"
    );
}

#[test]
fn undetectable_standard_input_asks_for_a_language() {
    let directory = tempfile::tempdir().unwrap();
    let output = run_stdin(directory.path(), &["check", "-"], b"let x = 1; // note\n");
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "ocomment: cannot detect the language of standard input; \
         pass --language <LANGUAGE> or --stdin-filename <PATH> (see `ocomment languages`)\n"
    );
}

#[test]
fn strip_and_check_agree_on_the_undetectable_input_message() {
    let directory = tempfile::tempdir().unwrap();
    let expected = "ocomment: cannot detect the language of standard input; \
                    pass --language <LANGUAGE> or --stdin-filename <PATH> (see `ocomment languages`)\n";
    for arguments in [
        vec!["strip"],
        vec!["check", "-"],
        vec!["diff", "-"],
        vec!["scan", "-"],
    ] {
        let output = run_stdin(directory.path(), &arguments, b"let x = 1; // note\n");
        assert_eq!(output.status.code(), Some(2), "`ocomment {arguments:?}`");
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            expected,
            "`ocomment {arguments:?}`"
        );
    }
}

#[test]
fn fix_refuses_standard_input() {
    let directory = tempfile::tempdir().unwrap();
    let output = run_stdin(
        directory.path(),
        &["fix", "--language", "rust", "-"],
        b"let x = 1; // note\n",
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "ocomment: cannot rewrite standard input in place; use `ocomment strip`\n"
    );
}

#[test]
fn standard_input_may_be_named_only_once() {
    let directory = tempfile::tempdir().unwrap();
    let output = run_stdin(
        directory.path(),
        &["check", "--language", "rust", "-", "-"],
        b"let x = 1; // note\n",
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("cannot read standard input twice"),
        "the second `-` was accepted"
    );
}

#[test]
fn standard_input_conflicts_with_a_git_base() {
    let directory = repository();
    git(
        directory.path(),
        &["commit", "--allow-empty", "-qm", "base"],
    );
    for command in ["check", "scan", "diff"] {
        let output = run_stdin(
            directory.path(),
            &[command, "--base", "HEAD", "--language", "rust", "-"],
            b"let x = 1; // note\n",
        );
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            "ocomment: cannot read standard input with --base\n"
        );
    }
}

#[test]
fn standard_input_conflicts_with_staged() {
    let directory = repository();
    let output = run_stdin(
        directory.path(),
        &["check", "--staged", "--language", "rust", "-"],
        b"let x = 1; // note\n",
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "ocomment: cannot read standard input with --staged; the index is the source\n"
    );
}

#[test]
fn fix_dry_run_writes_a_patch_and_leaves_the_file_alone() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    let before = b"let x = 1; // remove\n";
    fs::write(&path, before).unwrap();

    let output = run(directory.path(), &["fix", "--dry-run", "sample.rs"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(fs::read(&path).unwrap(), before);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.starts_with("--- a/sample.rs\n"),
        "diff is:\n{stdout}"
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Would remove 1 comment in 1 file. Rerun without --dry-run to apply.\n"
    );
}

#[test]
fn fix_dry_run_on_a_clean_file_reports_nothing_to_fix() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("clean.rs");
    fs::write(&path, b"let x = 1;\n").unwrap();

    let output = run(directory.path(), &["fix", "--dry-run", "clean.rs"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "");
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Nothing to fix in 1 file.\n"
    );
}

#[test]
fn fix_dry_run_lists_a_skipped_path_the_way_fix_does() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();

    let skip = format!("notes.unknownext: skipped: {NO_LANGUAGE}\n");
    let previewed = run(directory.path(), &["fix", "--dry-run", "notes.unknownext"]);
    assert_eq!(previewed.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(previewed.stdout).unwrap(),
        "",
        "the preview put prose on the standard output it promises as a patch"
    );
    assert_eq!(
        String::from_utf8(previewed.stderr).unwrap(),
        format!("{skip}Nothing to fix.\n"),
        "the preview never said why it had nothing to fix"
    );

    let fixed = run(directory.path(), &["fix", "notes.unknownext"]);
    assert_eq!(
        String::from_utf8(fixed.stdout).unwrap(),
        skip,
        "`fix` stopped listing the skip on standard output"
    );

    let diffed = run(directory.path(), &["diff", "notes.unknownext"]);
    assert_eq!(diffed.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(diffed.stdout).unwrap(),
        "",
        "`diff` reserves its standard output for the patch"
    );
    assert_eq!(
        String::from_utf8(diffed.stderr).unwrap(),
        "Nothing to diff.\n",
        "plain `diff` folds a skip into its summary rather than listing it"
    );
}

#[test]
fn help_documents_standard_input_and_the_dry_run() {
    let directory = tempfile::tempdir().unwrap();
    let checked = run(directory.path(), &["check", "--help"]);
    assert_eq!(checked.status.code(), Some(0));
    let help = String::from_utf8(checked.stdout).unwrap();
    assert!(
        help.contains("`-` reads standard input"),
        "`check --help` does not document `-`:\n{help}"
    );
    let fixed = run(directory.path(), &["fix", "--help"]);
    assert_eq!(fixed.status.code(), Some(0));
    let help = String::from_utf8(fixed.stdout).unwrap();
    assert!(
        help.contains("--dry-run"),
        "`fix --help` does not document --dry-run:\n{help}"
    );
}

#[test]
fn a_dash_can_be_mixed_with_named_paths() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("sample.rs"), b"let y = 2; // named\n").unwrap();
    let output = run_stdin(
        directory.path(),
        &["check", "--language", "rust", "sample.rs", "-"],
        b"let x = 1; // piped\n",
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "<stdin>:1:12: removable line comment: // piped\n\
         sample.rs:1:12: removable line comment: // named\n"
    );
}

#[test]
fn the_default_command_also_reads_a_dash() {
    let directory = tempfile::tempdir().unwrap();
    let output = run_stdin(
        directory.path(),
        &["--language", "rust", "-"],
        b"let x = 1; // note\n",
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "<stdin>:1:12: removable line comment: // note\n"
    );
}

#[test]
fn fix_dry_run_previews_the_staged_patch_without_writing_the_index() {
    let directory = repository();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    git(directory.path(), &["add", "sample.rs"]);
    let output = run(directory.path(), &["fix", "--dry-run", "--staged"]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.starts_with("--- a/sample.rs\n"),
        "diff is:\n{stdout}"
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Would remove 1 comment in 1 file. Rerun without --dry-run to apply.\n"
    );
    assert_eq!(
        git(directory.path(), &["show", ":sample.rs"]),
        b"let x = 1; // remove\n"
    );
}

fn wide_tree(files: usize, comments: usize) -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    let mut source = String::new();
    for index in 0..comments {
        source.push_str(&format!("let value{index} = {index}; // remove {index}\n"));
    }
    for index in 0..files {
        fs::write(directory.path().join(format!("file{index}.rs")), &source).unwrap();
    }
    directory
}

fn run_closed_pipe(directory: &Path, arguments: &[&str], head: usize) -> (ExitStatus, String) {
    let mut child = command()
        .current_dir(directory)
        .env("PATH", test_path())
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut output = child.stdout.take().expect("standard output was piped");
    let mut taken = vec![0u8; head];
    if head > 0 {
        output.read_exact(&mut taken).unwrap();
    }
    drop(output);
    let mut message = String::new();
    child
        .stderr
        .take()
        .expect("standard error was piped")
        .read_to_string(&mut message)
        .unwrap();
    (child.wait().unwrap(), message)
}

#[test]
fn a_closed_pipe_ends_the_json_report_quietly() {
    let directory = wide_tree(100, 50);
    let (status, stderr) =
        run_closed_pipe(directory.path(), &["check", "--format", "json", "."], 10);
    assert!(
        status.success(),
        "expected a quiet exit, got {status:?} with stderr:\n{stderr}"
    );
    assert_eq!(stderr, "");
}

#[test]
fn a_closed_pipe_ends_the_human_report_quietly() {
    let directory = wide_tree(100, 50);
    let (status, stderr) =
        run_closed_pipe(directory.path(), &["check", "--format", "human", "."], 10);
    assert!(
        status.success(),
        "expected a quiet exit, got {status:?} with stderr:\n{stderr}"
    );
    assert_eq!(stderr, "");
}

#[test]
fn a_closed_pipe_ends_the_sarif_report_quietly() {
    let directory = wide_tree(100, 50);
    let (status, stderr) =
        run_closed_pipe(directory.path(), &["check", "--format", "sarif", "."], 10);
    assert!(
        status.success(),
        "expected a quiet exit, got {status:?} with stderr:\n{stderr}"
    );
    assert_eq!(stderr, "");
}

#[test]
fn a_pipe_closed_before_the_first_byte_ends_languages_quietly() {
    let directory = tempfile::tempdir().unwrap();
    let (status, stderr) = run_closed_pipe(directory.path(), &["languages"], 0);
    assert!(
        status.success(),
        "expected a quiet exit, got {status:?} with stderr:\n{stderr}"
    );
    assert_eq!(stderr, "");
}

#[test]
fn a_pipe_closed_before_the_first_byte_ends_completions_quietly() {
    let directory = tempfile::tempdir().unwrap();
    let (status, stderr) = run_closed_pipe(directory.path(), &["completions", "zsh"], 0);
    assert!(
        status.success(),
        "expected a quiet exit, got {status:?} with stderr:\n{stderr}"
    );
    assert_eq!(stderr, "");
}

fn run_closed_error_pipe(directory: &Path, arguments: &[&str]) -> ExitStatus {
    let mut child = command()
        .current_dir(directory)
        .env("PATH", test_path())
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stderr.take().expect("standard error was piped"));
    child.wait().unwrap()
}

#[test]
fn a_closed_error_pipe_does_not_end_the_run() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let status = run_closed_error_pipe(directory.path(), &["check", "-v", "."]);
    assert_eq!(
        status.code(),
        Some(1),
        "a closed standard error changed the verdict: {status:?}"
    );
}

#[cfg(unix)]
fn real_git() -> std::path::PathBuf {
    std::env::var_os("PATH")
        .and_then(|path| {
            std::env::split_paths(&path)
                .map(|directory| directory.join("git"))
                .find(|candidate| candidate.is_file())
        })
        .unwrap_or_else(|| std::path::PathBuf::from("/usr/bin/git"))
}

#[cfg(unix)]
#[test]
fn a_broken_pipe_from_git_hash_object_fails_the_staged_fix() {
    use std::os::unix::fs::PermissionsExt;

    let directory = repository();
    let padding = "x".repeat(200);
    let mut source = String::new();
    let mut stripped = 0;
    let mut index = 0;
    while stripped < 96 * 1024 {
        let code = format!("let value{index} = \"{padding}\";");
        stripped += code.len() + 1;
        source.push_str(&format!("{code} // remove {index}\n"));
        index += 1;
    }
    let path = directory.path().join("wide.rs");
    fs::write(&path, &source).unwrap();
    git(directory.path(), &["add", "wide.rs"]);
    let staged_before = git(directory.path(), &["show", ":wide.rs"]);

    let fake = tempfile::tempdir().unwrap();
    let script = fake.path().join("git");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             if [ \"$1\" = hash-object ]; then\n\
             exec 0<&-\n\
             exit 1\n\
             fi\n\
             exec {} \"$@\"\n",
            real_git().display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    let output = command()
        .current_dir(directory.path())
        .env("PATH", format!("{}:/usr/bin:/bin", fake.path().display()))
        .args(["fix", "--staged"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(2),
        "a failed blob write ended the run quietly; stderr was:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.is_empty(),
        "the failed staged fix was never reported on standard error"
    );
    assert!(
        stderr.contains("git hash-object"),
        "the report does not say which write failed:\n{stderr}"
    );
    assert!(
        stderr.contains("cannot write the rewritten blob"),
        "the run failed before the blob was ever written, so the broken pipe \
         went untested:\n{stderr}"
    );
    assert_eq!(
        git(directory.path(), &["show", ":wide.rs"]),
        staged_before,
        "the index changed although no blob was written"
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        source.as_bytes(),
        "the working tree changed although no blob was written"
    );
}

#[test]
fn fix_help_does_not_advertise_the_standard_input_it_refuses() {
    let directory = tempfile::tempdir().unwrap();
    let fixed = run(directory.path(), &["fix", "--help"]);
    assert_eq!(fixed.status.code(), Some(0));
    let help = String::from_utf8(fixed.stdout).unwrap();
    assert!(
        !help.contains("reads standard input"),
        "`fix --help` advertises a target it refuses:\n{help}"
    );
    assert!(
        help.contains("Files or directories to rewrite"),
        "`fix --help` does not describe its PATH list:\n{help}"
    );
    let checked = run(directory.path(), &["check", "--help"]);
    assert_eq!(checked.status.code(), Some(0));
    let help = String::from_utf8(checked.stdout).unwrap();
    assert!(
        help.contains("reads standard input"),
        "`check --help` stopped documenting `-`:\n{help}"
    );
}

#[test]
fn progress_clears_the_counter_only_when_one_was_drawn() {
    let empty = tempfile::tempdir().unwrap();
    let output = run(empty.path(), &["check", "--progress", "always", "."]);
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        !stderr.contains("\r\x1b[2K"),
        "a counter that was never drawn was cleared anyway:\n{stderr:?}"
    );

    let directory = many_files(120);
    let output = run(directory.path(), &["check", "--progress", "always", "."]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("\r\x1b[2K"),
        "the counter line was never cleared:\n{stderr:?}"
    );
}

#[test]
fn an_empty_run_summarizes_itself_in_the_vocabulary_of_its_command() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    let skip = format!("notes.unknownext: skipped: {NO_LANGUAGE}\n");
    for (arguments, expected) in [
        (
            vec!["check", "notes.unknownext"],
            "Nothing to check.\n".to_owned(),
        ),
        (
            vec!["fix", "notes.unknownext"],
            "Nothing to fix.\n".to_owned(),
        ),
        (
            vec!["fix", "--dry-run", "notes.unknownext"],
            format!("{skip}Nothing to fix.\n"),
        ),
        (
            vec!["diff", "notes.unknownext"],
            "Nothing to diff.\n".to_owned(),
        ),
        (
            vec!["scan", "notes.unknownext"],
            "Nothing to scan.\n".to_owned(),
        ),
    ] {
        let output = run(directory.path(), &arguments);
        assert_eq!(output.status.code(), Some(0), "`ocomment {arguments:?}`");
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            expected,
            "`ocomment {arguments:?}`"
        );
    }
    let output = run(directory.path(), &["scan", "."]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Nothing to scan: 1 file skipped (unknown language: 1; use -v to list).\n"
    );
}

#[test]
fn an_unknown_language_skip_says_how_to_force_one() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    fs::write(directory.path().join("notes.unknownext"), b"# notes\n").unwrap();
    let output = run(directory.path(), &["check", "-v", "."]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stdout.contains(
            "notes.unknownext: skipped: no built-in language for this file \
             (see `ocomment languages`; use --language to force)"
        ),
        "the skip line never said what to do about it:\n{stdout}"
    );
    assert!(
        stderr.contains("1 file skipped (unknown language: 1)."),
        "the folded clause stopped using the short key:\n{stderr}"
    );
}

fn reports_path(report: &str, prefix: &str, suffix: &str, expected: &Path) -> bool {
    let expected = expected.canonicalize().unwrap();
    report.lines().any(|line| {
        let Some(value) = line
            .strip_prefix(prefix)
            .and_then(|s| s.strip_suffix(suffix))
        else {
            return false;
        };
        let path = Path::new(value);
        path.is_absolute() && path.canonicalize().is_ok_and(|actual| actual == expected)
    })
}

#[test]
fn diagnostic_paths_match_an_absolute_path_and_a_complete_line() {
    let root = tempfile::tempdir().unwrap();
    let actual = root.path().join("crate");
    let sibling = root.path().join("crate-backup");
    fs::create_dir(&actual).unwrap();
    fs::create_dir(&sibling).unwrap();
    let line = format!("cwd: {}", actual.display());
    assert!(reports_path(&line, "cwd: ", "", &actual));
    for wrong in [
        format!("cwd: {}", sibling.display()),
        format!("cwd: {} extra", actual.display()),
        format!("ignored: {line}"),
    ] {
        assert!(!reports_path(&wrong, "cwd: ", "", &actual), "{wrong}");
    }
    assert!(!reports_path("cwd: .", "cwd: ", "", Path::new(".")));
}

#[cfg(unix)]
#[test]
fn diagnostic_paths_recognize_a_temporary_directory_through_a_symlink() {
    let root = tempfile::tempdir().unwrap();
    let alias = root.path().join("workspace");
    let target = root.path().join("source files");
    fs::create_dir(&target).unwrap();
    std::os::unix::fs::symlink(&target, &alias).unwrap();
    assert_missing_path(&alias);
}

#[test]
fn a_missing_path_says_where_it_was_looked_for() {
    let directory = tempfile::tempdir().unwrap();
    assert_missing_path(directory.path());
}

fn assert_missing_path(directory: &Path) {
    let output = run(directory, &["check", "missing.rs"]);
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        reports_path(
            &stdout,
            "missing.rs: error: path does not exist (checked relative to ",
            ")",
            directory,
        ),
        "check output is:\n{stdout}"
    );
}

fn reports_missing_version(report: &str, config: &Path) -> bool {
    report.lines().any(|line| {
        line.split_once(" must contain `version = 1` (add `version = 1` at the top of ")
            .is_some_and(|(path, hint)| {
                reports_path(path, "ocomment: ", "", config) && reports_path(hint, "", ")", config)
            })
    })
}

#[test]
fn diagnostic_paths_identify_the_same_configuration_in_both_places() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join(".ocomment.toml");
    fs::write(&config, "").unwrap();
    let other = directory.path().join("other.toml");
    fs::write(&other, "").unwrap();
    let report = format!(
        "ocomment: {} must contain `version = 1` (add `version = 1` at the top of {})",
        other.display(),
        config.display()
    );
    assert!(!reports_missing_version(&report, &config));
    for newline in ["\n", "\r\n"] {
        let split = format!("ocomment: {}{newline}{report}", config.display());
        assert!(!reports_missing_version(&split, &config));
    }
}

#[test]
fn a_configuration_without_a_version_says_how_to_add_one() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let config = root.join(".ocomment.toml");
    fs::write(&config, b"[policy]\nmode = \"all\"\n").unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(root, &["check", "sample.rs"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        reports_missing_version(&stderr, &config),
        "the version error never said what to write:\n{stderr}"
    );
}

#[test]
fn an_unknown_language_key_points_at_the_language_list() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n[languages.klingon]\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "sample.rs"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "ocomment: unknown language configuration key `klingon`; see `ocomment languages`\n"
    );
}

#[test]
fn staged_outside_a_repository_names_the_flag_and_quotes_git() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["check", "--staged"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("--staged needs a Git repository:"),
        "the failure never named the flag that needed one:\n{stderr}"
    );
    assert!(
        stderr.contains("not a git repository"),
        "Git's own explanation was dropped:\n{stderr}"
    );
}

#[test]
fn a_locked_git_index_says_what_to_do_about_the_lock() {
    let directory = repository();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    git(directory.path(), &["add", "sample.rs"]);
    fs::write(directory.path().join(".git/index.lock"), b"").unwrap();
    let output = run(directory.path(), &["fix", "--staged"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains(
            "Git index is locked; no files were modified; another Git process may be \
             running, or remove a stale .git/index.lock"
        ),
        "the lock failure never said what to do about it:\n{stderr}"
    );
}

#[test]
fn a_missing_plugin_tool_names_it_its_purpose_and_doctor() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join(".ocomment.toml"), b"version = 1\n").unwrap();
    let empty = tempfile::tempdir().unwrap();
    let https_source = if cfg!(windows) {
        "https://"
    } else {
        "https://example.invalid/scanner.wasm"
    };
    for (source, expected) in [
        (
            https_source,
            "cannot run `curl` (needed for https:// plugin sources); run `ocomment doctor`",
        ),
        (
            "gh:owner/repo@v1#scanner.wasm",
            "cannot run `gh` (needed for gh: plugin sources); run `ocomment doctor`",
        ),
        (
            "oci:example.invalid/scanner:1",
            "cannot run `oras` (needed for oci: plugin sources); run `ocomment doctor`",
        ),
    ] {
        let output = command()
            .current_dir(directory.path())
            .env("PATH", empty.path())
            .args([
                "plugin",
                "add",
                source,
                "--sha256",
                "0000000000000000000000000000000000000000000000000000000000000000",
                "--identity",
                "publisher@example.test",
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "`plugin add {source}`");
        let stderr = String::from_utf8(output.stderr).unwrap();
        let invalid_system_url = cfg!(windows)
            && source == https_source
            && stderr.contains("plugin retrieval failed with exit code: 3");
        assert!(
            stderr.contains(expected) || invalid_system_url,
            "`plugin add {source}` said:\n{stderr}"
        );
    }
}

#[cfg(unix)]
fn fake_tool_lines(directory: &Path, name: &str, lines: &[&str]) {
    use std::os::unix::fs::PermissionsExt;
    let path = directory.join(name);
    let arguments: String = lines
        .iter()
        .map(|line| {
            assert!(
                !line.contains(['"', '\\', '$', '`']),
                "the fake tool writes a shell script, so `{line}` needs quoting it does not do"
            );
            format!(" \"{line}\"")
        })
        .collect();
    fs::write(&path, format!("#!/bin/sh\nprintf '%s\\n'{arguments}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
fn fake_tool(directory: &Path, name: &str, line: &str) {
    fake_tool_lines(directory, name, &[line]);
}

#[cfg(unix)]
fn run_with_tools(directory: &Path, tools: &Path, arguments: &[&str]) -> Output {
    command()
        .current_dir(directory)
        .env("PATH", tools)
        .args(arguments)
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn doctor_probes_the_optional_tools_it_shells_out_to() {
    let directory = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    fake_tool(tools.path(), "git", "git version 9.9.9");

    let output = run_with_tools(directory.path(), tools.path(), &["doctor"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "a missing optional tool failed the run: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(
        report.contains("git: git version 9.9.9"),
        "doctor did not report the one tool on PATH:\n{report}"
    );
    for missing in [
        "curl: not found (needed for https:// plugin sources)",
        "gh: not found (needed for gh: plugin sources)",
        "oras: not found (needed for oci: plugin sources)",
        "cosign: not found (needed for --identity verification)",
    ] {
        assert!(
            report.contains(missing),
            "doctor never reported `{missing}`:\n{report}"
        );
    }
}

#[cfg(unix)]
#[test]
fn doctor_reports_a_probed_tools_own_version_line() {
    let directory = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    fake_tool(tools.path(), "cosign", "cosign v9.9.9");

    let output = run_with_tools(directory.path(), tools.path(), &["doctor"]);
    assert_eq!(output.status.code(), Some(0));
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(
        report.contains("cosign: cosign v9.9.9"),
        "doctor did not carry the tool's own version line:\n{report}"
    );
    assert!(
        report.contains("git: not found (needed for --staged)"),
        "a missing `git` never named the flag that needs it:\n{report}"
    );
}

#[cfg(unix)]
#[test]
fn doctor_looks_past_a_banner_for_the_version_line() {
    let directory = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    fake_tool_lines(
        tools.path(),
        "cosign",
        &[
            "  ______   ______",
            " |      | |  __  |",
            "cosign: A tool for Container Signing",
            "",
            "GitVersion:    v9.9.9",
        ],
    );

    let output = run_with_tools(directory.path(), tools.path(), &["doctor"]);
    assert_eq!(output.status.code(), Some(0));
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(
        report.contains("cosign: GitVersion: v9.9.9"),
        "doctor reported the banner instead of the version behind it:\n{report}"
    );
    assert!(
        !report.contains("GitVersion:    v9.9.9"),
        "the tool's own alignment survived into the row:\n{report}"
    );
    assert!(
        !report.contains("cosign:   ______"),
        "the top of the banner reached the report:\n{report}"
    );
}

#[cfg(unix)]
#[test]
fn doctor_strips_control_sequences_from_a_probed_tools_version_line() {
    let directory = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    fake_tool(
        tools.path(),
        "cosign",
        "\u{1b}[2J\u{1b}[1;31mv1.0 PWNED\u{1b}[0m",
    );

    let output = run_with_tools(directory.path(), tools.path(), &["doctor"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "a tool that answered with control sequences failed the run: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !output.stdout.contains(&0x1b),
        "an escape byte reached the report: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(
        report.contains("cosign: \u{fffd}[2J\u{fffd}[1;31mv1.0 PWNED\u{fffd}[0m\n"),
        "doctor did not report the version line with its controls replaced:\n{report}"
    );
}

#[test]
fn doctor_reports_the_environment_it_resolved() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    let empty = tempfile::tempdir().unwrap();
    let doctor = |no_color: Option<&str>| {
        let mut command = command();
        command
            .current_dir(cwd)
            .env("PATH", test_path())
            .env("XDG_CONFIG_HOME", empty.path())
            .arg("doctor");
        match no_color {
            Some(value) => command.env("NO_COLOR", value),
            None => command.env_remove("NO_COLOR"),
        };
        let output = command.output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };

    let report = doctor(None);
    assert!(
        reports_path(&report, "cwd: ", "", cwd),
        "doctor never said where it was standing:\n{report}"
    );
    assert!(
        reports_path(&report, "root: ", "", cwd),
        "doctor never said what it took as the root:\n{report}"
    );
    assert!(
        report.contains("config: built-in defaults"),
        "doctor never traced the configuration it merged:\n{report}"
    );
    assert!(
        report.contains("stdout: not a terminal"),
        "doctor never said whether its output is a terminal:\n{report}"
    );
    assert!(
        report.contains("NO_COLOR: unset"),
        "doctor never said whether NO_COLOR is set:\n{report}"
    );
    assert!(
        doctor(Some("1")).contains("NO_COLOR: set"),
        "doctor ignored the NO_COLOR that silences its colour"
    );

    let created = run(cwd, &["init", "config"]);
    assert_eq!(created.status.code(), Some(0));
    let report = doctor(None);
    assert!(
        reports_path(&report, "config: project ", "", &cwd.join(".ocomment.toml")),
        "doctor did not name the project configuration it found:\n{report}"
    );
    assert!(
        reports_path(&report, "root: ", "", cwd),
        "the project file did not move the root with it:\n{report}"
    );
}

#[cfg(unix)]
#[test]
fn doctor_sanitises_the_directories_it_reports_without_cutting_them_short() {
    let name = format!("ocomment\u{1b}{}", "a".repeat(90));
    let directory = tempfile::Builder::new()
        .prefix(&name)
        .tempdir()
        .expect("a directory name may carry an escape on this platform");
    fs::write(directory.path().join(".ocomment.toml"), b"version = 1\n").unwrap();
    let empty = tempfile::tempdir().unwrap();
    let output = command()
        .current_dir(directory.path())
        .env("PATH", test_path())
        .env("XDG_CONFIG_HOME", empty.path())
        .arg("doctor")
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !output.stdout.contains(&0x1b),
        "an escape byte reached the report: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    let sanitised = name.replace('\u{1b}', "\u{fffd}");
    for row in ["cwd", "root"] {
        let prefix = format!("{row}: ");
        let named = report
            .lines()
            .find(|line| line.starts_with(&prefix))
            .unwrap_or_else(|| panic!("doctor printed no `{row}` row:\n{report}"));
        assert!(
            named.contains(&sanitised),
            "the `{row}` row lost the directory it names:\n{report}"
        );
        assert!(
            !named.contains('\u{2026}'),
            "the `{row}` row was cut to the preview width:\n{report}"
        );
    }
}

#[test]
fn plugin_new_keeps_instructions_in_the_readme() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let created = run(root, &["plugin", "new", "scanner"]);
    assert!(created.status.success(), "{created:?}");
    let readme = fs::read_to_string(root.join("scanner/README.md")).unwrap();
    assert!(readme.contains("lexical rules"));
    let result = run(root, &["check", "--policy", "all", "scanner/src/lib.rs"]);
    assert!(result.status.success(), "{result:?}");
}

#[test]
fn plugin_new_refuses_an_existing_directory_and_says_what_to_do() {
    let directory = tempfile::tempdir().unwrap();
    let taken = directory.path().join("scanner");
    fs::create_dir(&taken).unwrap();

    let output = run(directory.path(), &["plugin", "new", "scanner"]);
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("refusing to overwrite plugin directory"),
        "{error}"
    );
    assert!(
        error.contains("remove it or run `ocomment plugin remove <name>` first"),
        "the refusal never said what to do about it:\n{error}"
    );
    assert_eq!(
        fs::read_dir(&taken).unwrap().count(),
        0,
        "the refusal wrote into the directory it refused"
    );
}

#[test]
fn policy_all_says_how_to_remove_a_kept_preamble() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("a.py"),
        b"#!/usr/bin/env python3\n# note\nx = 1\n",
    )
    .unwrap();
    let hint = "1 protected preamble comment kept; add --force-protected to remove it.";

    let all = run(directory.path(), &["check", "--policy", "all", "a.py"]);
    assert_eq!(all.status.code(), Some(1));
    let stderr = String::from_utf8(all.stderr).unwrap();
    assert!(
        stderr.contains(hint),
        "`--policy all` never explained the comment it kept:\n{stderr}"
    );

    let forced = run(
        directory.path(),
        &["check", "--policy", "all", "--force-protected", "a.py"],
    );
    let stderr = String::from_utf8(forced.stderr).unwrap();
    assert!(
        !stderr.contains("--force-protected"),
        "the hint outlived the flag that answers it:\n{stderr}"
    );

    let safe = run(directory.path(), &["check", "a.py"]);
    let stderr = String::from_utf8(safe.stderr).unwrap();
    assert!(
        !stderr.contains("--force-protected"),
        "a policy that keeps much more than preambles advertised the flag:\n{stderr}"
    );

    fs::write(directory.path().join("b.py"), b"# note\nx = 1\n").unwrap();
    let plain = run(directory.path(), &["check", "--policy", "all", "b.py"]);
    let stderr = String::from_utf8(plain.stderr).unwrap();
    assert!(
        !stderr.contains("--force-protected"),
        "a run that kept no preamble advertised the flag anyway:\n{stderr}"
    );

    fs::write(
        directory.path().join("c.py"),
        b"#!/usr/bin/env python3\nx = 2\n",
    )
    .unwrap();
    let both = run(
        directory.path(),
        &["check", "--policy", "all", "a.py", "c.py"],
    );
    let stderr = String::from_utf8(both.stderr).unwrap();
    assert!(
        stderr
            .contains("2 protected preamble comments kept; add --force-protected to remove them."),
        "the plural hint does not agree with the two preambles it counted:\n{stderr}"
    );
}

fn shipped(relative: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn roff_option(flag: &str) -> String {
    format!("\\fB{}\\fR", flag.replace('-', "\\-"))
}

fn long_flags_in_help(directory: &Path, path: &[&str], found: &mut BTreeSet<String>) {
    let mut arguments = path.to_vec();
    arguments.push("--help");
    let output = run(directory, &arguments);
    assert_eq!(
        output.status.code(),
        Some(0),
        "`ocomment {}` did not print help",
        arguments.join(" ")
    );
    let help = String::from_utf8(output.stdout).unwrap();
    let mut rest = help.as_str();
    while let Some(start) = rest.find("--") {
        let tail = &rest[start + 2..];
        let end = tail
            .find(|character: char| {
                !(character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
            })
            .unwrap_or(tail.len());
        let name = tail[..end].trim_end_matches('-');
        if name.starts_with(|character: char| character.is_ascii_lowercase()) {
            found.insert(format!("--{name}"));
        }
        rest = tail;
    }
    let children = subcommand_lines(&help);
    for (name, _) in &children {
        if name == "help" {
            continue;
        }
        let mut child = path.to_vec();
        child.push(name.as_str());
        long_flags_in_help(directory, &child, found);
    }
}

#[test]
fn the_manual_page_documents_every_long_flag() {
    let directory = tempfile::tempdir().unwrap();
    let mut flags = BTreeSet::new();
    long_flags_in_help(directory.path(), &[], &mut flags);
    assert!(
        flags.len() >= 20,
        "the help walk stopped finding flags, so this test proves nothing: {flags:?}"
    );
    for reached in ["--dry-run", "--sha256"] {
        assert!(
            flags.contains(reached),
            "the help walk never reached `{reached}`, so it is not descending: {flags:?}"
        );
    }
    let page = fs::read_to_string(shipped("docs/ocomment.1")).unwrap();
    let missing: Vec<&String> = flags
        .iter()
        .filter(|flag| !page.contains(&roff_option(flag)))
        .collect();
    assert!(
        missing.is_empty(),
        "docs/ocomment.1 has no entry for {missing:?}; regenerate it with `ocomment man`"
    );
}

#[test]
fn the_checked_in_manual_page_is_the_one_the_binary_renders() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["man"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for path in ["docs/ocomment.1", "release-extras/ocomment.1"] {
        let checked_in = fs::read(shipped(path)).unwrap();
        assert!(
            checked_in == output.stdout,
            "{path} is stale; regenerate it with \
             `python3 tools/release_extras.py --binary rust/target/debug/ocomment` \
             and copy release-extras/ocomment.1 to docs/"
        );
    }
}

#[test]
fn the_checked_in_completions_are_the_ones_the_binary_generates() {
    let directory = tempfile::tempdir().unwrap();
    for (shell, path) in [
        ("bash", "release-extras/ocomment.bash"),
        ("zsh", "release-extras/_ocomment"),
        ("fish", "release-extras/ocomment.fish"),
        ("powershell", "release-extras/_ocomment.ps1"),
        ("elvish", "release-extras/ocomment.elv"),
    ] {
        let output = run(directory.path(), &["completions", shell]);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let checked_in = fs::read(shipped(path)).unwrap();
        assert!(
            checked_in == output.stdout,
            "{path} is stale; regenerate it with \
             `python3 tools/release_extras.py --binary rust/target/debug/ocomment`"
        );
    }
}

#[test]
fn check_explain_names_the_override_and_the_pattern_that_kept_a_comment() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[policy]\nkeep_regex = [\"(?i)^// api\"]\n\n\
          [[overrides]]\npaths = [\"gen/**\"]\nkeep_regex = [\"(?i)generated\"]\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join("gen")).unwrap();
    fs::write(
        directory.path().join("gen/b.rs"),
        b"/* generated */\nlet x = 1; // TODO\n",
    )
    .unwrap();
    fs::write(directory.path().join("a.rs"), b"// API stays\n").unwrap();

    let plain = run(directory.path(), &["check"]);
    assert_eq!(plain.status.code(), Some(1));
    let plain = String::from_utf8(plain.stdout).unwrap();
    assert!(
        !plain.contains("kept"),
        "a plain `check` listed a kept comment:\n{plain}"
    );

    let output = run(directory.path(), &["check", "--explain"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    let generated = Path::new("gen").join("b.rs");
    let kept = format!(
        "{}:1:1: kept block comment: /* generated */",
        generated.display()
    );
    let removable = format!(
        "{}:2:12: removable line comment: // TODO",
        generated.display()
    );
    for needle in [
        kept.as_str(),
        "kept: matched keep_regex #1 `(?i)generated` ([[overrides]] #0, paths = [\"gen/**\"])",
        removable.as_str(),
        "removed: policy `conservative` removes ordinary comments (built-in defaults)",
        "a.rs:1:1: kept line comment: // API stays",
        "kept: matched keep_regex #0 `(?i)^// api` ([policy] in .ocomment.toml)",
    ] {
        assert!(
            report.contains(needle),
            "`check --explain` lacks {needle:?}:\n{report}"
        );
    }
}

#[test]
fn check_explain_says_what_would_remove_a_preamble_or_a_directive() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("script.py"),
        b"#!/usr/bin/env python3\n# note\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("app.js"),
        b"// eslint-disable-next-line\nlet x = 1;\n",
    )
    .unwrap();

    let output = run(directory.path(), &["check", "--explain"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    for needle in [
        "script.py:1:1: kept shebang comment: #!/usr/bin/env python3",
        "required source preamble",
        "add --force-protected to remove it",
        "app.js:1:1: kept directive comment: // eslint-disable-next-line",
        "kept: tool or language directive `eslint`; use --remove-kind directive \
         or --policy all to remove it",
    ] {
        assert!(
            report.contains(needle),
            "`check --explain` lacks {needle:?}:\n{report}"
        );
    }
}

#[test]
fn check_explain_names_the_block_scalar_a_kept_comment_separates() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("values.yaml"),
        b"k: |\n  a\n# ends the block\n  # yamllint disable\nz: 1\n",
    )
    .unwrap();

    let output = run(directory.path(), &["check", "--explain"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    for needle in [
        "values.yaml:3:1: kept line comment: # ends the block",
        "kept: it separates a `yaml` block scalar from the kept comment below \
         it; the comment under it has to go first",
    ] {
        assert!(
            report.contains(needle),
            "`check --explain` lacks {needle:?}:\n{report}"
        );
    }
    let widened = run(directory.path(), &["check", "--explain", "--policy", "all"]);
    let widened = String::from_utf8(widened.stdout).unwrap();
    assert!(
        widened.contains("values.yaml:3:1: removable line comment"),
        "`--policy all` still kept it:\n{widened}"
    );
}

#[test]
fn explain_names_the_command_line_when_a_flag_set_the_policy() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("notice.rs"),
        b"// Copyright 2026 Example\nlet x = 1; // TODO\n",
    )
    .unwrap();

    let output = run(
        directory.path(),
        &["check", "--explain", "--policy", "conservative"],
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    for needle in [
        "notice.rs:1:1: kept license comment: // Copyright 2026 Example",
        "kept: policy conservative protects license comments, and this one says `copyright` \
         (--policy on the command line)",
        "removed: policy `conservative` removes ordinary comments (--policy on the command line)",
    ] {
        assert!(
            report.contains(needle),
            "`check --explain --policy conservative` lacks {needle:?}:\n{report}"
        );
    }
}

#[test]
fn explain_is_refused_by_the_formats_with_nowhere_to_put_it() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("a.rs"), b"let x = 1; // TODO\n").unwrap();
    for format in ["json", "jsonl"] {
        let output = run(
            directory.path(),
            &["scan", "--explain", "--format", format, "a.rs"],
        );
        assert_eq!(
            output.status.code(),
            Some(0),
            "`--format {format} --explain`"
        );
        let report = String::from_utf8_lossy(&output.stdout);
        assert!(
            report.contains(r#""rule":"removed-by-default""#)
                || report.contains(r#""rule": "removed-by-default""#),
            "`--format {format} --explain` carried no reason:\n{report}"
        );
    }
    for format in ["sarif", "github"] {
        let output = run(
            directory.path(),
            &["check", "--explain", "--format", format],
        );
        assert_eq!(
            output.status.code(),
            Some(2),
            "`--format {format} --explain` was accepted"
        );
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error
                .contains("--explain is only available with --format human, review, json or jsonl"),
            "`--format {format} --explain` said:\n{error}"
        );
        assert!(
            output.stdout.is_empty(),
            "`--format {format} --explain` wrote a report anyway"
        );
    }
}

#[test]
fn explain_is_refused_by_the_commands_that_write_no_report() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("a.rs"), b"let x = 1; // TODO\n").unwrap();
    let refused: [&[&str]; 12] = [
        &["fix", "--explain", "--dry-run"],
        &["fix", "--explain"],
        &["diff", "--explain"],
        &["strip", "--explain", "--language", "rust"],
        &["lsp", "--explain"],
        &["init", "--explain"],
        &["config", "--explain"],
        &["languages", "--explain"],
        &["plugin", "--explain", "list"],
        &["completions", "--explain", "bash"],
        &["doctor", "--explain"],
        &["man", "--explain"],
    ];
    for arguments in refused {
        let output = run_stdin(directory.path(), arguments, b"let x = 1; // TODO\n");
        assert_eq!(
            output.status.code(),
            Some(2),
            "`ocomment {}` was accepted",
            arguments.join(" ")
        );
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("--explain is only available with `check` and `scan`"),
            "`ocomment {}` said:\n{error}",
            arguments.join(" ")
        );
        assert!(
            output.stdout.is_empty(),
            "`ocomment {}` wrote a report anyway",
            arguments.join(" ")
        );
    }
    assert_eq!(
        fs::read(directory.path().join("a.rs")).unwrap(),
        b"let x = 1; // TODO\n",
        "a refused run rewrote the file anyway"
    );
    assert!(
        !directory.path().join(".ocomment.toml").exists(),
        "a refused `init` wrote its starter file anyway"
    );
    for command in ["check", "scan"] {
        let output = run(directory.path(), &[command, "--explain"]);
        assert!(
            output.status.code() != Some(2),
            "`ocomment {command} --explain` was refused:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("a.rs"),
            "`ocomment {command} --explain` wrote no report"
        );
    }
}

#[test]
fn scan_explain_annotates_every_listed_comment() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("a.py"),
        b"#!/usr/bin/env python3\nx = 1  # remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["scan", "a.py", "--explain"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some("a.py:1:1: shebang keep (required source preamble) 0..22: #!/usr/bin/env python3"),
        "`scan --explain` changed the listing:\n{stdout}"
    );
    assert!(
        lines
            .get(1)
            .is_some_and(|line| line.starts_with("    kept: required source preamble")),
        "`scan --explain` did not explain the shebang:\n{stdout}"
    );
    assert_eq!(
        lines.get(2).copied(),
        Some("a.py:2:8: line remove 30..38: # remove"),
        "`scan --explain` changed the listing:\n{stdout}"
    );
    assert!(
        lines
            .get(3)
            .is_some_and(|line| line
                .starts_with("    removed: policy `conservative` removes ordinary comments")),
        "`scan --explain` did not explain the removal:\n{stdout}"
    );
    assert_no_debug_leak("human scan --explain output", &stdout);
}

#[test]
fn explain_is_refused_by_a_staged_run() {
    let directory = repository();
    fs::write(directory.path().join("a.rs"), b"let x = 1; // TODO\n").unwrap();
    git(directory.path(), &["add", "a.rs"]);
    let output = run(directory.path(), &["check", "--staged", "--explain"]);
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("--explain is not available with --staged"),
        "`check --staged --explain` said:\n{error}"
    );
}

#[test]
fn fix_interactive_without_a_terminal_refuses_and_writes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    let before = b"let x = 1; // remove\n";
    fs::write(&path, before).unwrap();

    let output = run_stdin(directory.path(), &["fix", "-i", "sample.rs"], b"y\n");
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "");
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "ocomment: --interactive needs a terminal; run without -i or use `ocomment diff`\n"
    );
}

#[test]
fn fix_interactive_long_spelling_refuses_without_a_terminal() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.rs"),
        b"let x = 1; // remove\n",
    )
    .unwrap();
    let output = run(directory.path(), &["fix", "--interactive", "sample.rs"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "ocomment: --interactive needs a terminal; run without -i or use `ocomment diff`\n"
    );
}

#[test]
fn fix_interactive_refuses_a_machine_format() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    let before = b"let x = 1; // remove\n";
    fs::write(&path, before).unwrap();

    let output = run(
        directory.path(),
        &["fix", "-i", "--format", "json", "sample.rs"],
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "ocomment: --interactive is only available with --format human or review\n"
    );
}

#[test]
fn fix_interactive_conflicts_with_the_flags_that_contradict_it() {
    let directory = repository();
    let path = directory.path().join("sample.rs");
    let before = b"let x = 1; // remove\n";
    fs::write(&path, before).unwrap();
    git(directory.path(), &["add", "sample.rs"]);

    for conflicting in ["--staged", "--dry-run", "--quiet", "-q"] {
        let output = run(directory.path(), &["fix", "-i", conflicting]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "`fix -i {conflicting}` was accepted"
        );
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(
            error.contains("cannot be used with"),
            "`fix -i {conflicting}` did not report a conflict:\n{error}"
        );
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "`fix -i {conflicting}` reached the file"
        );
    }
}

#[test]
fn help_documents_the_interactive_fix() {
    let directory = tempfile::tempdir().unwrap();
    let fixed = run(directory.path(), &["fix", "--help"]);
    assert_eq!(fixed.status.code(), Some(0));
    let help = String::from_utf8(fixed.stdout).unwrap();
    assert!(
        help.contains("-i, --interactive"),
        "`fix --help` does not document --interactive:\n{help}"
    );
}

#[test]
fn languages_refuses_the_formats_that_carry_no_table() {
    let directory = tempfile::tempdir().unwrap();
    for format in ["jsonl", "sarif", "github"] {
        let output = run(directory.path(), &["languages", "--format", format]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "`languages --format {format}` was accepted"
        );
        assert!(
            output.stdout.is_empty(),
            "`languages --format {format}` wrote a listing anyway"
        );
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(
            error.contains("only available with --format human or --format json"),
            "`languages --format {format}` said:\n{error}"
        );
    }
    for format in ["human", "json"] {
        let output = run(directory.path(), &["languages", "--format", format]);
        assert_eq!(
            output.status.code(),
            Some(0),
            "`languages --format {format}` was refused: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let listing = String::from_utf8(output.stdout).unwrap();
        for language in ["rust", "objective-cpp", "xhtml", "kotlin", "toml"] {
            assert!(
                listing.contains(language),
                "`languages --format {format}` omits `{language}`:\n{listing}"
            );
        }
    }
}

#[test]
fn a_scala_file_keeps_its_directive_and_hides_xml_text() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Main.scala");
    fs::write(
        &path,
        b"//> using scala \"3.3.0\"\nval a = <a>// text</a>\nval b = s\"${1 /* keep */}\" // remove\n/* outer /* inner */ */\n",
    )
    .unwrap();

    let scanned = run(
        directory.path(),
        &["scan", "Main.scala", "--format", "json"],
    );
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "scala");
    assert_eq!(report["comments"].as_array().unwrap().len(), 4);
    assert_eq!(report["comments"][0]["kind"], "load-bearing");
    assert_eq!(report["comments"][0]["disposition"]["action"], "keep");
    assert_eq!(report["comments"][0]["span"]["start"], 0);
    assert_eq!(report["comments"][0]["span"]["end"], 23);
    assert_eq!(report["comments"][1]["span"]["start"], 61);
    assert_eq!(report["comments"][1]["span"]["end"], 71);
    assert_eq!(report["comments"][2]["span"]["start"], 74);
    assert_eq!(report["comments"][2]["span"]["end"], 83);
    assert_eq!(report["comments"][3]["span"]["start"], 84);
    assert_eq!(report["comments"][3]["span"]["end"], 107);

    let fixed = run(directory.path(), &["fix", "Main.scala"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"//> using scala \"3.3.0\"\nval a = <a>// text</a>\nval b = s\"${1 }\" \n\n"
    );
}

#[test]
fn a_vue_file_scans_its_template_script_and_style_blocks() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("App.vue");
    fs::write(
        &path,
        b"<template>\n<!-- note -->\n<div>{{ x /* c */ }}</div>\n</template>\n<script setup lang=\"ts\">\n// ts\n</script>\n<style lang=\"scss\">\n// scss\n</style>\n",
    )
    .unwrap();

    let scanned = run(directory.path(), &["scan", "App.vue", "--format", "json"]);
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "vue");
    assert_eq!(report["comments"].as_array().unwrap().len(), 4);
    assert_eq!(report["comments"][0]["kind"], "html-comment");
    assert_eq!(report["comments"][0]["disposition"]["action"], "keep");
    assert_eq!(report["comments"][1]["span"]["start"], 35);
    assert_eq!(report["comments"][1]["span"]["end"], 42);
    assert_eq!(report["comments"][2]["span"]["start"], 89);
    assert_eq!(report["comments"][3]["span"]["start"], 125);

    let fixed = run(directory.path(), &["fix", "App.vue"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"<template>\n<!-- note -->\n<div>{{ x  }}</div>\n</template>\n<script setup lang=\"ts\">\n\n</script>\n<style lang=\"scss\">\n\n</style>\n"
    );
}

#[test]
fn a_markdown_file_scans_its_fenced_code_blocks() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("README.md");
    fs::write(
        &path,
        b"# notes\n<!-- note -->\n```rust\n// c\n```\n`// inline`\n",
    )
    .unwrap();

    let scanned = run(directory.path(), &["scan", "README.md", "--format", "json"]);
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "markdown");
    assert_eq!(report["comments"].as_array().unwrap().len(), 2);
    assert_eq!(report["comments"][0]["kind"], "html-comment");
    assert_eq!(report["comments"][0]["disposition"]["action"], "keep");
    assert_eq!(report["comments"][1]["span"]["start"], 30);
    assert_eq!(report["comments"][1]["span"]["end"], 34);

    let fixed = run(directory.path(), &["fix", "README.md"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"# notes\n<!-- note -->\n```rust\n\n```\n`// inline`\n"
    );
}

#[test]
fn a_perl_file_hides_quote_words_and_keeps_pod_opaque() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("script.pl");
    fs::write(
        &path,
        b"=head1 NAME\n# not a comment\n=cut\nmy $x = 'a#b';\nmy $y = $x / 2; # division\n",
    )
    .unwrap();

    let scanned = run(directory.path(), &["scan", "script.pl", "--format", "json"]);
    assert_eq!(
        scanned.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&scanned.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
    let report = &document["files"][0]["report"];
    assert_eq!(report["language"], "perl");
    assert_eq!(report["comments"].as_array().unwrap().len(), 1);
    assert_eq!(report["comments"][0]["span"]["start"], 64);
    assert_eq!(report["comments"][0]["span"]["end"], 74);

    let fixed = run(directory.path(), &["fix", "script.pl"]);
    assert_eq!(
        fixed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fixed.stderr)
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"=head1 NAME\n# not a comment\n=cut\nmy $x = 'a#b';\nmy $y = $x / 2; \n"
    );
}

#[test]
fn force_invalid_leaves_the_code_under_an_unterminated_comment_alone() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("sample.c");
    let source = "int x = 1; // a real comment\nint y = 2; /* never closed\nint z = 3;\n";
    fs::write(&file, source).unwrap();

    let output = run(directory.path(), &["fix", "--force-invalid", "sample.c"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "int x = 1; \nint y = 2; /* never closed\nint z = 3;\n",
        "a forced run acted on a verdict the failed scan could not support"
    );

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("removed 1 comment"),
        "the count reports removals that did not happen:\n{stdout}"
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("written from a scan that failed"),
        "the summary does not say which writes nothing checked:\n{stderr}"
    );
    assert!(
        !stderr.contains("re-scanned clean and idempotent"),
        "the summary claims a check that `--force-invalid` skips:\n{stderr}"
    );
}

#[test]
fn json_marks_the_verdicts_a_failed_scan_did_not_establish() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("sample.c"),
        b"int x = 1; // a real comment\nint y = 2; /* never closed\nint z = 3;\n",
    )
    .unwrap();
    let output = run(directory.path(), &["scan", "sample.c", "--format", "json"]);
    assert_eq!(output.status.code(), Some(2));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let report = &value["files"][0]["report"];
    assert_eq!(report["valid"], false);
    let comments = report["comments"].as_array().unwrap();
    assert_eq!(comments[0]["span"]["end"], 28);
    assert_eq!(comments[0]["disposition"]["action"], "remove");
    assert!(
        comments[0].get("established").is_none(),
        "a comment away from the failure was marked as a guess: {}",
        comments[0]
    );
    assert_eq!(comments[1]["span"]["start"], 40);
    assert_eq!(
        comments[1]["disposition"]["action"], "remove",
        "the verdict is what the scanner concluded and belongs in the report"
    );
    assert_eq!(
        comments[1]["established"], false,
        "the report does not say that this verdict rests on a failed lex: {}",
        comments[1]
    );
}

#[test]
fn a_report_that_established_everything_marks_nothing() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("sample.c"), b"int a = 1; // gone\n").unwrap();
    let output = run(directory.path(), &["scan", "sample.c", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let comment = &value["files"][0]["report"]["comments"][0];
    assert!(
        comment.get("established").is_none(),
        "a clean scan carries a field it has no use for: {comment}"
    );
}

#[test]
fn an_error_the_lexer_recovered_from_does_not_hold_back_a_forced_run() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("Sample.java");
    fs::write(&file, "int x = 1; \\u00G0 // known\n").unwrap();
    let output = run(directory.path(), &["fix", "--force-invalid", "Sample.java"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "int x = 1; \\u00G0 \n",
        "a complaint about four bytes stopped a removal it says nothing about"
    );
}

#[test]
fn a_profile_reader_classifies_a_licence_the_way_every_other_reader_does() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    fs::write(
        path.join(".gitignore"),
        b"# SPDX-License-Identifier: MIT\n# shellcheck disable=SC2012\n# ordinary\ntarget/\n",
    )
    .unwrap();
    fs::write(path.join("same.py"), b"# SPDX-License-Identifier: MIT\n").unwrap();

    let output = run(path, &["scan", "--format", "json", ".gitignore", "same.py"]);
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let kinds: Vec<(&str, &str)> = value["files"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|file| file["report"]["comments"].as_array().unwrap())
        .map(|comment| {
            (
                comment["kind"].as_str().unwrap(),
                comment["disposition"]["action"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("license", "keep"),
            ("directive", "keep"),
            ("line", "remove"),
            ("license", "keep"),
        ],
        "a profile's reader reached a different verdict from every other reader"
    );
}

fn assert_profile_rewrite(path: &str, input: &str, expected: &str) {
    let dir = repository();
    let root = dir.path();
    fs::write(root.join(path), input).unwrap();
    git(root, &["add", "--force", "--", path]);
    let output = run_stdin(root, &["strip", "--stdin-filename", path], input.as_bytes());
    assert!(output.status.success(), "{path}: {output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        expected,
        "{path}"
    );
    let fixed = run(root, &["fix", "--staged", "--index-only", "--", path]);
    assert_eq!(fixed.status.code(), Some(1), "{path}: {fixed:?}");
    assert_eq!(
        git(root, &["show", &format!(":{path}")]),
        expected.as_bytes(),
        "{path}"
    );
    assert_eq!(
        fs::read_to_string(root.join(path)).unwrap(),
        input,
        "{path}"
    );
}

#[test]
fn dockerfile_ignore_patterns_only_open_comments_in_column_one() {
    for name in [
        "Dockerfile.prod.dockerignore",
        "build.Dockerfile.dockerignore",
        ".dockerignore",
    ] {
        assert_profile_rewrite(
            name,
            "# trim\nnode_modules\n  #literal\nfile#name\n!keep # suffix\n",
            "\nnode_modules\n  #literal\nfile#name\n!keep # suffix\n",
        );
    }
}

#[test]
fn search_ignore_profiles_keep_hashes_inside_patterns() {
    for name in [".rgignore", ".ignore"] {
        assert_profile_rewrite(
            name,
            "# trim\n\\#keep\n  #data\npath#file\n",
            "\n\\#keep\n  #data\npath#file\n",
        );
    }
}

#[test]
fn editorconfig_profile_recognizes_indented_comments_and_preserves_values() {
    assert_profile_rewrite(
        ".editorconfig",
        "  ; remove\nroot = true\n\t# trim\n[*.{c,h}]\nx = #value ; text\n; end\n",
        "  \nroot = true\n\t\n[*.{c,h}]\nx = #value ; text\n\n",
    );
}

#[test]
fn attributes_profile_retains_pattern_hashes_and_indented_paths() {
    assert_profile_rewrite(
        ".gitattributes",
        " \t# trim\n\"#file\" text\npath#file -text\n  ;file export-ignore\n",
        " \t\n\"#file\" text\npath#file -text\n  ;file export-ignore\n",
    );
}

#[test]
fn helmignore_allows_indentation_before_comments() {
    assert_profile_rewrite(
        ".helmignore",
        "\t# trim\n*.txt\n  # skip\n!chart#name\n;data\n",
        "\t\n*.txt\n  \n!chart#name\n;data\n",
    );
}

#[test]
fn profiles_distinguish_exact_names_from_matching_extensions() {
    let dir = tempfile::tempdir().unwrap();
    let human = run(dir.path(), &["profiles"]);
    assert!(human.status.success(), "{human:?}");
    let table = String::from_utf8(human.stdout).unwrap();
    let names = table
        .lines()
        .find(|line| line.starts_with("hash-line\tbundled\t"))
        .unwrap()
        .split('\t')
        .nth(2)
        .unwrap()
        .split(',')
        .filter(|entry| entry.ends_with(".dockerignore"))
        .collect::<Vec<_>>();
    assert_eq!(names, [".dockerignore", "*.dockerignore"]);
    let json = run(dir.path(), &["profiles", "--format", "json"]);
    let rows: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "hash-line")
        .unwrap();
    assert!(
        row["filenames"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == ".dockerignore")
    );
    assert!(
        row["extensions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|ext| ext == "dockerignore")
    );
}

#[test]
fn a_hash_inside_a_pattern_is_not_a_comment() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    fs::write(path.join(".ocomment.toml"), b"version = 1\n").unwrap();
    let patterns = concat!(
        "# a real comment\n",
        "build/\n",
        "file#name\n",
        "\\#literal-hash\n",
        "trailing  # not a comment in git\n",
    );
    fs::write(path.join(".gitignore"), patterns).unwrap();

    let fixed = run(path, &["fix", "--policy", "all", ".gitignore"]);
    assert_eq!(fixed.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(path.join(".gitignore")).unwrap(),
        concat!(
            "\n",
            "build/\n",
            "file#name\n",
            "\\#literal-hash\n",
            "trailing  # not a comment in git\n",
        ),
        "a removal rewrote what the file matches"
    );

    fs::write(path.join(".gitmodules"), b"\tpath = vendor  # why\n").unwrap();
    let anywhere =
        String::from_utf8(run(path, &["scan", "--format", "human", ".gitmodules"]).stdout).unwrap();
    assert!(
        anywhere.contains("# why"),
        "a comment git's config syntax allows was not read:\n{anywhere}"
    );
}

#[test]
fn submodule_urls_keep_fragments_and_semicolons() {
    let directory = repository();
    let root = directory.path();
    let source = "[submodule \"tools\"]\n\turl = \"https://example.test/a#b;c\" ; remove\n";
    let expected = source.replace("; remove", "");
    fs::write(root.join(".gitmodules"), source).unwrap();
    let fixed = run(root, &["fix", ".gitmodules"]);
    assert!(fixed.status.success(), "{fixed:?}");
    assert_eq!(
        fs::read_to_string(root.join(".gitmodules")).unwrap(),
        expected
    );
    let stripped = run_stdin(
        root,
        &["strip", "--stdin-filename", ".gitmodules"],
        source.as_bytes(),
    );
    assert!(stripped.status.success(), "{stripped:?}");
    assert_eq!(stripped.stdout, expected.as_bytes());
}

#[test]
fn dune_atoms_preserve_hash_pipe_pairs() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let input = "(alias (name build#|test|#)) ; drop\n(rule (action (echo \"x\\\"; y\")))\n";
    let expected = input.replace("; drop", "");
    for name in ["dune", "dune-project", "dune-workspace", "library.dune"] {
        let path = root.join(name);
        fs::write(&path, input).unwrap();
        let fixed = run(root, &["fix", name]);
        assert!(fixed.status.success(), "{name}: {fixed:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), expected, "{name}");
    }
}

#[test]
fn opam_descriptions_keep_embedded_hashes() {
    let root = tempfile::tempdir().unwrap();
    let source =
        "opam-version: \"2.0\"\ndescription: \"\"\"\n# Markdown\n(* literal *)\n\"\"\"\n# trim\n";
    let expected = source.replace("# trim", "");
    for name in ["sample.opam", "sample.opam.locked", "opam", "opam.locked"] {
        let path = root.path().join(name);
        fs::write(&path, source).unwrap();
        let fixed = run(root.path(), &["fix", name]);
        assert!(fixed.status.success(), "{fixed:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }
}

#[test]
fn build_manifests_preserve_the_index_and_working_tree_unless_requested() {
    let directory = repository();
    let root = directory.path();
    for (name, language, source) in [
        (
            ".terraform.lock.hcl",
            "hcl",
            "# Manual edits may be lost in future updates.\n",
        ),
        ("MODULE.bazel.lock", "jsonc", "{\"lockFileVersion\": 18}\n"),
        ("lake-manifest.json", "jsonc", "{\"packages\": []}\n"),
    ] {
        fs::write(root.join(name), source).unwrap();
        git(root, &["add", "--", name]);
        let changed = format!("{source}\n");
        fs::write(root.join(name), &changed).unwrap();
        for staged in [false, true] {
            let mut args = vec!["fix", "--tidy", "--deny-skipped", "--format", "json", name];
            if staged {
                args.push("--staged");
            }
            let fixed = run(root, &args);
            assert!(
                fixed.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&fixed.stderr)
            );
            let report: serde_json::Value = serde_json::from_slice(&fixed.stdout).unwrap();
            assert_eq!(report["files"], serde_json::json!([]), "{name}");
            assert_eq!(fs::read(root.join(name)).unwrap(), changed.as_bytes());
            assert_eq!(git(root, &["show", &format!(":{name}")]), source.as_bytes());
            let mut args = vec!["scan", "--include-generated", "--format", "json", name];
            if staged {
                args.push("--staged");
            }
            let scanned = run(root, &args);
            assert!(
                scanned.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&scanned.stderr)
            );
            let report: serde_json::Value = serde_json::from_slice(&scanned.stdout).unwrap();
            assert_eq!(report["files"][0]["report"]["language"], language, "{name}");
        }
    }
    for name in ["main.tf", "custom.lock.hcl", "manifest.json"] {
        fs::write(root.join(name), "// ordinary\n").unwrap();
        let checked = run(root, &["check", name]);
        assert_eq!(checked.status.code(), Some(1), "{name}");
    }
    fs::write(root.join("custom.lock"), "notes\n").unwrap();
    let checked = run(root, &["check", "--deny-skipped", "custom.lock"]);
    assert_eq!(checked.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&checked.stdout).contains(NO_LANGUAGE));
}

#[test]
fn bazelignore_only_skips_hashes_in_column_one() {
    let root = tempfile::tempdir().unwrap();
    let input = b"# remove\n #actual-path\nsub#folder\n";
    let file = root.path().join(".bazelignore");
    fs::write(&file, input).unwrap();
    let edited = run(root.path(), &["fix", ".bazelignore"]);
    assert!(edited.status.success(), "{edited:?}");
    let expected = b"\n #actual-path\nsub#folder\n";
    assert_eq!(fs::read(file).unwrap(), expected);
    let result = run_stdin(
        root.path(),
        &["strip", "--stdin-filename", ".bazelignore"],
        input,
    );
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout, expected);
}

#[test]
fn rocq_project_comments_hide_entries_until_line_feed() {
    let root = tempfile::tempdir().unwrap();
    let input = b"# note\rExtra.v\nMain.v# hide\rGhost.v\r\n# normal\r\nKeep.v\n# final\rLast.v";
    for name in ["_CoqProject", "_RocqProject"] {
        for layout in ["lines", "columns", "compact"] {
            let args = ["strip", "--stdin-filename", name, "--layout", layout];
            let result = run_stdin(root.path(), &args, input);
            assert!(result.status.success(), "{result:?}");
            let output = String::from_utf8(result.stdout).unwrap();
            let entries: Vec<_> = output.split_ascii_whitespace().collect();
            assert_eq!(entries, ["Main.v", "Keep.v"], "{name} {layout}");
            let file = root.path().join(name);
            fs::write(&file, input).unwrap();
            let edit = run(root.path(), &["fix", "--layout", layout, name]);
            assert!(edit.status.success(), "{edit:?}");
            assert_eq!(fs::read(file).unwrap(), output.as_bytes());
        }
    }
}

#[test]
fn rocq_projects_keep_hashes_in_quoted_arguments() {
    let root = tempfile::tempdir().unwrap();
    let input = b"# remove\n-arg \"name\n# data\" # note\nProof.v# drop\n";
    let expected = b"\n-arg \"name\n# data\" \nProof.v\n";
    for name in ["_CoqProject", "_RocqProject"] {
        let file = root.path().join(name);
        fs::write(&file, input).unwrap();
        let edited = run(root.path(), &["fix", name]);
        assert!(edited.status.success(), "{edited:?}");
        assert_eq!(fs::read(file).unwrap(), expected);
        let result = run_stdin(root.path(), &["strip", "--stdin-filename", name], input);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, expected);
    }
}

#[test]
fn a_go_module_file_is_read_and_its_markers_are_kept_by_strength() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    fs::write(path.join(".ocomment.toml"), b"version = 1\n").unwrap();
    let module = concat!(
        "// SPDX-License-Identifier: Apache-2.0\n",
        "// Deprecated: use example.com/x/v2 instead.\n",
        "module example.com/x\n",
        "\n",
        "go 1.24\n",
        "\n",
        "// The pin is not arbitrary: v1.3.0 changed the signature of Walk.\n",
        "require (\n",
        "\tgolang.org/x/sys v0.28.0 // indirect\n",
        ")\n",
    );
    fs::write(path.join("go.mod"), module).unwrap();
    fs::write(path.join("go.work"), b"go 1.24\n\nuse .\n").unwrap();

    let coverage = String::from_utf8(run(path, &["coverage", "."]).stdout).unwrap();
    assert!(
        coverage.contains("read by the `go-module` profile"),
        "the module files were not read:\n{coverage}"
    );

    let default = run(path, &["check", "--format", "human", "go.mod"]);
    let report = String::from_utf8(default.stdout).unwrap();
    assert!(
        report.contains("The pin is not arbitrary") && report.lines().count() == 1,
        "the default policy did not report the prose alone:\n{report}"
    );

    let scanned = String::from_utf8(run(path, &["scan", "--format", "json", "go.mod"]).stdout)
        .expect("the report is UTF-8");
    let value: serde_json::Value = serde_json::from_str(&scanned).expect("the report parses");
    let licence = value["files"][0]["report"]["comments"][0].clone();
    assert_eq!(
        (
            licence["kind"].as_str(),
            licence["disposition"]["action"].as_str()
        ),
        (Some("license"), Some("keep")),
        "a licence header is a licence header whichever reader found it:\n{licence}"
    );

    let all = String::from_utf8(
        run(
            path,
            &["check", "--policy", "all", "--format", "human", "go.mod"],
        )
        .stdout,
    )
    .unwrap();
    assert!(
        all.contains("// indirect"),
        "`--policy all` did not reach the marker go mod tidy puts back:\n{all}"
    );
    assert!(
        !all.contains("Deprecated:"),
        "a published deprecation was reported as removable:\n{all}"
    );
}

#[test]
fn a_run_steered_by_the_old_name_of_a_policy_says_so() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("sample.c"), b"int x = 1;\n").unwrap();

    for (spelling, name) in [("legal", "conservative"), ("safe", "standard")] {
        let output = run(
            directory.path(),
            &["check", "--policy", spelling, "sample.c"],
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.contains(&format!(
                "`--policy {spelling}` is the old name for `{name}`"
            )),
            "a run under the old name said nothing about it:\n{stderr}"
        );
    }

    let output = run(
        directory.path(),
        &["check", "--policy", "conservative", "sample.c"],
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        !stderr.contains("is the old name for"),
        "a run under the current name was told it had moved:\n{stderr}"
    );
}

#[test]
fn doctor_names_the_binary_that_answered() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(directory.path(), &["doctor"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let line = stdout
        .lines()
        .find(|line| line.starts_with("binary: "))
        .unwrap_or_else(|| panic!("doctor did not say which binary it is:\n{stdout}"));
    assert!(
        line.contains("sha256:") && line.contains("ocomment"),
        "the line does not identify the running binary: {line}"
    );
    let digest = line.rsplit("sha256:").next().unwrap().trim_end_matches(')');
    assert_eq!(digest.len(), 64, "not a whole digest: {digest:?}");
    assert!(
        digest
            .chars()
            .all(|character| character.is_ascii_hexdigit()),
        "not a digest: {digest:?}"
    );

    let again = run(directory.path(), &["doctor"]);
    assert!(
        String::from_utf8_lossy(&again.stdout).contains(line),
        "two runs of one binary reported different bytes"
    );
}
