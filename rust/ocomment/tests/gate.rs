//! The three things a gate needs besides a verdict: a way to narrow itself to what a branch changed, a refusal to be silently green, and numbers a later step can read.

mod common;

use std::{fs, path::Path, process::Output};
use tempfile::TempDir;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_ocomment")
}

fn no_user_config() -> &'static std::path::Path {
    static EMPTY: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    EMPTY
        .get_or_init(|| tempfile::tempdir().expect("a temporary directory"))
        .path()
}

fn git(directory: &Path, arguments: &[&str]) {
    let output = common::isolated("git")
        .current_dir(directory)
        .args(arguments)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn run(directory: &Path, arguments: &[&str]) -> Output {
    let mut arguments: Vec<&str> = arguments.to_vec();
    if !arguments.contains(&"--format") {
        arguments.push("--format");
        arguments.push("human");
    }
    common::isolated(binary())
        .env("XDG_CONFIG_HOME", no_user_config())
        .current_dir(directory)
        .args(&arguments)
        .output()
        .expect("the binary runs")
}

fn repository() -> TempDir {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();
    git(path, &["init", "-q", "-b", "main"]);
    git(path, &["config", "user.email", "test@example.test"]);
    git(path, &["config", "user.name", "OComment Test"]);
    git(path, &["config", "commit.gpgsign", "false"]);
    directory
}

#[test]
fn base_reports_the_files_this_branch_changed_and_no_others() {
    let directory = repository();
    let path = directory.path();
    fs::write(path.join("old.rs"), b"fn a() {} // an old comment\n").expect("writable");
    git(path, &["add", "-A"]);
    git(path, &["commit", "-qm", "first"]);
    git(path, &["checkout", "-q", "-b", "work"]);
    fs::write(path.join("new.rs"), b"fn b() {} // a new comment\n").expect("writable");
    git(path, &["add", "-A"]);
    git(path, &["commit", "-qm", "second"]);

    let whole = run(path, &["check", "--quiet"]);
    assert_eq!(whole.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&whole.stdout).lines().count(),
        2,
        "the whole tree holds two findings"
    );

    let narrowed = run(path, &["check", "--quiet", "--base", "main"]);
    let stdout = String::from_utf8_lossy(&narrowed.stdout);
    assert_eq!(narrowed.status.code(), Some(1));
    assert!(
        stdout.contains("new.rs") && !stdout.contains("old.rs"),
        "--base reported a file the branch never touched:\n{stdout}"
    );
}

#[test]
fn base_and_a_path_are_an_intersection() {
    let directory = repository();
    let path = directory.path();
    fs::create_dir(path.join("src")).expect("writable");
    fs::write(path.join("root.rs"), b"fn a() {}\n").expect("writable");
    fs::write(path.join("src/inner.rs"), b"fn b() {}\n").expect("writable");
    git(path, &["add", "-A"]);
    git(path, &["commit", "-qm", "first"]);
    fs::write(path.join("root.rs"), b"fn a() {} // outside\n").expect("writable");
    fs::write(path.join("src/inner.rs"), b"fn b() {} // inside\n").expect("writable");

    let output = run(path, &["check", "--quiet", "--base", "HEAD", "src"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("inner.rs") && !stdout.contains("root.rs"),
        "the path did not narrow the diff:\n{stdout}"
    );
}

#[test]
fn a_gate_that_examined_nothing_says_so() {
    let directory = repository();
    let path = directory.path();
    fs::write(path.join("a.rs"), b"fn a() {} // a comment\n").expect("writable");
    git(path, &["add", "-A"]);
    git(path, &["commit", "-qm", "first"]);

    let base = run(path, &["check", "--base", "HEAD"]);
    assert_eq!(base.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&base.stderr).contains("no changed files to check"),
        "an empty --base run said nothing:\n{}",
        String::from_utf8_lossy(&base.stderr)
    );

    let staged = run(path, &["check", "--staged"]);
    assert_eq!(staged.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&staged.stderr);
    assert!(
        stderr.contains("nothing is staged") && stderr.contains("--all-files"),
        "an empty --staged run said nothing, which is how it becomes a gate that \
         is green forever:\n{stderr}"
    );
}

#[test]
fn the_summary_is_the_same_whatever_format_the_product_took() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();
    fs::write(path.join("a.rs"), b"fn a() {}\n// one\n// two\n").expect("writable");
    fs::write(path.join("b.rs"), b"fn b() {} // three\n").expect("writable");

    let elsewhere = tempfile::tempdir().expect("a temporary directory");
    let mut written = Vec::new();
    for format in ["human", "json", "jsonl", "sarif", "github", "agent"] {
        let file = elsewhere.path().join(format!("{format}.json"));
        let output = run(
            path,
            &[
                "check",
                "--quiet",
                "--format",
                format,
                "--summary",
                file.to_str().expect("a UTF-8 temporary path"),
            ],
        );
        assert_eq!(output.status.code(), Some(1), "{format}");
        written.push(fs::read_to_string(&file).expect("the summary was written"));
    }
    for other in &written[1..] {
        assert_eq!(&written[0], other, "two formats reported different counts");
    }
    let summary: serde_json::Value =
        serde_json::from_str(&written[0]).expect("the summary parses as JSON");
    assert_eq!(summary["version"], 1);
    assert_eq!(summary["operation"], "check");
    assert_eq!(summary["files_scanned"], 2);
    assert_eq!(summary["files_with_findings"], 2);
    assert_eq!(summary["removable_comments"], 3);
    assert_eq!(summary["comments_removed"], 0);
    assert_eq!(summary["removable_by_kind"]["line"], 3);
    assert_eq!(summary["top_files"][0]["path"], "a.rs");
    assert_eq!(summary["top_files"][0]["removable"], 2);
}

#[test]
fn only_a_fix_reports_comments_removed() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();
    fs::write(path.join("a.rs"), b"fn a() {}\n// one\n").expect("writable");
    let elsewhere = tempfile::tempdir().expect("a temporary directory");
    let file = elsewhere.path().join("summary.json");
    let argument = file.to_str().expect("a UTF-8 temporary path");

    run(path, &["check", "--quiet", "--summary", argument]);
    let checked: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).expect("written")).expect("parses");
    assert_eq!(checked["comments_removed"], 0);

    run(path, &["fix", "--quiet", "--summary", argument]);
    let fixed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).expect("written")).expect("parses");
    assert_eq!(fixed["operation"], "fix");
    assert_eq!(fixed["comments_removed"], 1);
    assert_eq!(fixed["files_changed"], 1);
}

#[test]
fn a_project_can_name_the_markers_its_own_tools_read() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();
    fs::write(
        path.join(".ocomment.toml"),
        br#"version = 1

[policy]
mode = "all"
keep_regex = ['^// pattern-only']
protected = [
  { contains = "rust-mutants:", reason = "read by the mutation tester", tier = "load-bearing" },
  { contains = "my-linter:", reason = "read by our linter" },
]
"#,
    )
    .expect("writable");
    fs::write(
        path.join("a.rs"),
        b"// rust-mutants: skip\nfn a() {}\n// my-linter: allow\nfn b() {}\n// pattern-only\nfn c() {}\n",
    )
    .expect("writable");

    let output = run(path, &["scan", "a.rs"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("load-bearing keep (read by the mutation tester)"),
        "the stronger tier did not survive `--policy all`, and the project's own \
         words are not on the line:\n{stdout}"
    );
    assert!(
        stdout.contains("directive remove"),
        "the weaker tier was not reached:\n{stdout}"
    );
    assert!(
        stdout.contains("line keep"),
        "a keep_regex no longer holds a comment back:\n{stdout}"
    );
}

#[test]
fn the_tag_inventory_distinguishes_blocks_from_similar_line_comments() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    for name in ["proof.acl2", "script.sh"] {
        fs::write(path.join(name), b"#| NOTE: keep |#\n").unwrap();
    }
    let output = run(path, &["tags", "--format", "json"]);
    assert!(output.status.success(), "{output:?}");
    let inventory: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(inventory["counts"], serde_json::json!({"NOTE": 1}));
}

#[test]
fn the_tag_inventory_reads_tags_after_batch_commands() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    fs::write(
        path.join("run.cmd"),
        b"REM NOTE: first\r\n@rEm NOTE: second\r\nREMEMBER NOTE\r\n",
    )
    .unwrap();
    let output = run(path, &["tags", "--format", "json"]);
    assert!(output.status.success(), "{output:?}");
    let inventory: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(inventory["counts"], serde_json::json!({"NOTE": 2}));
}

#[test]
fn the_tag_inventory_reports_both_kinds_of_drift() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();
    fs::write(
        path.join(".ocomment.toml"),
        b"version = 1\n\n[policy.allow]\ntags = [\"NOTE\", \"SAFETY\"]\n",
    )
    .expect("writable");
    fs::write(
        path.join("a.rs"),
        b"// NOTE: a reason\n// XXX: undone\n// XXX: again\nfn a() {}\n",
    )
    .expect("writable");

    let output = run(path, &["tags"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "an inventory is not a gate");
    assert!(stdout.contains("  NOTE\t1"), "{stdout}");
    assert!(stdout.contains("! XXX\t2"), "{stdout}");
    assert!(
        stdout.contains("Allowed and never written: SAFETY."),
        "a tag the configuration protects and nothing writes went unreported:\n{stdout}"
    );
    assert!(
        stdout.contains("Written and not allowed: XXX (2)."),
        "a tag this tree writes and nothing allows went unreported, which is \
         usually the first anybody hears of it:\n{stdout}"
    );

    let json = run(path, &["tags", "--format", "json"]);
    let document: serde_json::Value =
        serde_json::from_slice(&json.stdout).expect("the inventory parses as JSON");
    assert_eq!(document["counts"]["XXX"], 2);
    assert_eq!(document["unused"][0], "SAFETY");
    assert_eq!(document["unconfigured"][0]["tag"], "XXX");
}

#[test]
fn coverage_counts_the_files_the_walk_never_reached() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();
    fs::create_dir_all(path.join(".github/workflows")).expect("writable");
    fs::write(path.join("a.rs"), b"fn a() {}\n").expect("writable");
    fs::write(
        path.join(".github/workflows/ci.yml"),
        b"on: [push]  # here\n",
    )
    .expect("writable");
    fs::write(path.join(".hidden.toml"), b"# and here\n").expect("writable");

    let output = run(path, &["coverage"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.starts_with("1 of 3 files scanned (33.3%)"),
        "the percentage is of the walk rather than of the tree:\n{stdout}"
    );
    assert!(
        stdout.contains("2: hidden file or directory ([files] hidden = false)"),
        "the reason does not name the setting a reader would change:\n{stdout}"
    );

    fs::write(
        path.join(".ocomment.toml"),
        b"version = 1\n\n[files]\nhidden = true\n",
    )
    .expect("writable");
    let walked = run(path, &["coverage"]);
    let stdout = String::from_utf8_lossy(&walked.stdout);
    assert!(
        stdout.starts_with("4 of 4 files scanned (100.0%)"),
        "lifting the rule did not walk them:\n{stdout}"
    );
    assert!(!stdout.contains("hidden file"), "{stdout}");
}
