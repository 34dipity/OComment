//! Deadlines on the tags that are promises.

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

fn git(directory: &Path, arguments: &[&str], date: Option<&str>) {
    let mut command = common::isolated("git");
    command.current_dir(directory).args(arguments);
    if let Some(date) = date {
        command
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date);
    }
    let output = command.output().expect("git runs");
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
    git(path, &["init", "-q"], None);
    git(path, &["config", "user.email", "test@example.test"], None);
    git(path, &["config", "user.name", "OComment Test"], None);
    git(path, &["config", "commit.gpgsign", "false"], None);
    fs::write(
        path.join(".ocomment.toml"),
        b"version = 1\n\n[policy]\nmode = \"conservative\"\n\n[policy.allow]\ntags = [\"NOTE\"]\n\n[policy.allow.expiry]\nTODO = \"14d\"\n",
    )
    .expect("the fixture is writable");
    directory
}

fn buffer(directory: &Path, arguments: &[&str], source: &[u8]) -> Output {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = common::isolated(binary())
        .env("XDG_CONFIG_HOME", no_user_config())
        .current_dir(directory)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(source).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn named_buffers_use_the_tracked_history_and_the_supplied_bytes() {
    let directory = repository();
    let root = directory.path();
    let cwd = root.join("src");
    fs::create_dir(&cwd).unwrap();
    let file = cwd.join("sample.rs");
    let old = b"// TODO: old promise\nfn f() {}\n";
    fs::write(&file, old).unwrap();
    git(root, &["add", "-A"], None);
    git(
        root,
        &["commit", "-qm", "old"],
        Some("2000-01-01T00:00:00 +0000"),
    );
    let disk = b"fn changed() {}\n";
    fs::write(&file, disk).unwrap();
    for name in ["sample.rs", "../src/sample.rs", file.to_str().unwrap()] {
        let args = ["check", "--format", "human", "--stdin-filename", name, "-"];
        let output = buffer(&cwd, &args, old);
        assert_eq!(output.status.code(), Some(1), "{name}: {output:?}");
        let findings = String::from_utf8(output.stdout).unwrap();
        assert!(findings.contains("<stdin>:1:1:"), "{findings}");
        assert!(findings.contains("old promise"), "{findings}");
        let fresh = buffer(&cwd, &args, b"// TODO: new promise\nfn f() {}\n");
        assert!(fresh.status.success(), "{fresh:?}");
    }
    assert_eq!(fs::read(&file).unwrap(), disk);
}

#[cfg(unix)]
#[test]
fn an_unnamed_buffer_has_no_history_even_when_the_report_label_is_tracked() {
    let directory = repository();
    let root = directory.path();
    let source = b"// TODO: tracked label\n";
    fs::write(root.join("<stdin>"), source).unwrap();
    git(root, &["add", "-A"], None);
    git(
        root,
        &["commit", "-qm", "old"],
        Some("2000-01-01T00:00:00 +0000"),
    );
    let output = buffer(root, &["check", "--language", "rust", "-"], source);
    assert!(output.status.success(), "{output:?}");
    let tracked = run(root, &["check", "--language", "rust", "<stdin>"]);
    assert_eq!(tracked.status.code(), Some(1), "{tracked:?}");
}

#[test]
fn a_promise_is_fine_until_its_time_is_up() {
    let directory = repository();
    let path = directory.path();
    fs::write(
        path.join("sample.rs"),
        b"// TODO: an old promise\n\nfn a() {}\n\n// NOTE: a rationale\n",
    )
    .expect("the fixture is writable");
    git(path, &["add", "-A"], None);
    git(
        path,
        &["commit", "-qm", "old"],
        Some("2000-01-01T00:00:00 +0000"),
    );

    let output = run(path, &["check", "--explain", "sample.rs"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(
        stdout.contains("removable line comment: // TODO: an old promise"),
        "a promise long past its deadline was kept:\n{stdout}"
    );
    assert!(
        stdout.contains("`TODO` is a promise with 14d to keep it, and this line is"),
        "the reason does not name the rule that decided it:\n{stdout}"
    );
    assert!(
        stdout.contains("; do it, or delete the comment"),
        "the reason does not say what to do about it:\n{stdout}"
    );
    assert!(
        stdout.contains("kept line comment: // NOTE: a rationale"),
        "a tag with no deadline was given one:\n{stdout}"
    );
    assert!(
        stderr.contains("1 comment past its deadline: 1 TODO. Do it or delete it."),
        "the run never complained about it:\n{stderr}"
    );
}

#[test]
fn a_promise_written_just_now_has_not_started_counting() {
    let directory = repository();
    let path = directory.path();
    fs::write(path.join("sample.rs"), b"fn a() {}\n").expect("the fixture is writable");
    git(path, &["add", "-A"], None);
    git(
        path,
        &["commit", "-qm", "old"],
        Some("2000-01-01T00:00:00 +0000"),
    );
    fs::write(
        path.join("sample.rs"),
        b"fn a() {}\n\n// TODO: written just now\n",
    )
    .expect("the fixture is writable");

    let output = run(path, &["check", "sample.rs"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        !stderr.contains("deadline"),
        "an uncommitted promise was called overdue:\n{stderr}"
    );
}

#[test]
fn a_tree_that_is_not_a_repository_leaves_every_promise_alone() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();
    fs::write(
        path.join(".ocomment.toml"),
        b"version = 1\n\n[policy]\nmode = \"conservative\"\n\n[policy.allow.expiry]\nTODO = \"0d\"\n",
    )
    .expect("the fixture is writable");
    fs::write(path.join("sample.rs"), b"// TODO: a promise\nfn a() {}\n")
        .expect("the fixture is writable");

    let output = run(path, &["check", "sample.rs"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
}

#[test]
fn fix_deletes_a_promise_whose_time_is_up() {
    let directory = repository();
    let path = directory.path();
    fs::write(
        path.join("sample.rs"),
        b"// TODO: an old promise\n\nfn a() {}\n",
    )
    .expect("the fixture is writable");
    git(path, &["add", "-A"], None);
    git(
        path,
        &["commit", "-qm", "old"],
        Some("2000-01-01T00:00:00 +0000"),
    );

    let output = run(path, &["fix", "sample.rs"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(path.join("sample.rs")).expect("the file is readable"),
        "\n\nfn a() {}\n",
        "the promise is still in the file"
    );
}

#[test]
fn a_proposed_edit_is_judged_against_the_history_of_the_file_it_would_change() {
    let directory = repository();
    let path = directory.path();
    let file = path.join("sample.rs");
    fs::write(&file, b"// TODO: an old promise\n\nfn a() {}\n").expect("the fixture is writable");
    git(path, &["add", "-A"], None);
    git(
        path,
        &["commit", "-qm", "old"],
        Some("2000-01-01T00:00:00 +0000"),
    );

    let payload = serde_json::json!({
        "cwd": path.to_string_lossy(),
        "hook_event_name": "PreToolUse",
        "tool_name": "Edit",
        "tool_input": {
            "file_path": file.to_string_lossy(),
            "old_string": "fn a() {}",
            "new_string": "fn a() {}\n\nfn b() {}",
        },
    })
    .to_string();
    let mut child = common::isolated(binary())
        .env("XDG_CONFIG_HOME", no_user_config())
        .current_dir(path)
        .args(["hook", "claude-code"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the binary runs");
    {
        use std::io::Write;
        child
            .stdin
            .as_mut()
            .expect("a piped standard input")
            .write_all(payload.as_bytes())
            .expect("the child accepts its input");
    }
    let output = child.wait_with_output().expect("the binary finishes");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let decision: serde_json::Value =
        serde_json::from_str(&stdout).expect("the decision parses as JSON");
    let reason = decision["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .expect("a reason the model can read");
    assert!(
        reason.contains("do it or drop it"),
        "a promise the edit left in place stopped being overdue:\n{reason}"
    );
}
