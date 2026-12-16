//! What `--trace` records, and what it must not disturb.

mod common;

use std::path::Path;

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

fn no_user_config() -> &'static std::path::Path {
    static EMPTY: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    EMPTY
        .get_or_init(|| tempfile::tempdir().expect("a temporary directory"))
        .path()
}

fn fixture() -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(
        directory.path().join("sample.rs"),
        b"// SPDX-License-Identifier: MIT\nlet value = 1; // removable\n",
    )
    .expect("the fixture is writable");
    std::fs::write(
        directory.path().join("opaque.unknownext"),
        b"not a language\n",
    )
    .expect("the fixture is writable");
    directory
}

fn run(directory: &Path, arguments: &[&str]) -> (String, String) {
    let mut arguments: Vec<&str> = arguments.to_vec();
    if !arguments.contains(&"--format") {
        arguments.push("--format");
        arguments.push("human");
    }
    let output = common::isolated(binary())
        .env("XDG_CONFIG_HOME", no_user_config())
        .current_dir(directory)
        .env("PATH", test_path())
        .args(&arguments)
        .output()
        .expect("the binary runs");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn the_trace_is_off_until_it_is_asked_for() {
    let directory = fixture();
    let (_, stderr) = run(directory.path(), &["check", "."]);
    assert!(
        !stderr.contains("trace "),
        "a run that asked for no trace wrote one:\n{stderr}"
    );
    let (_, explicit) = run(directory.path(), &["check", ".", "--trace", "off"]);
    assert!(
        !explicit.contains("trace "),
        "`--trace off` wrote a trace:\n{explicit}"
    );
}

#[test]
fn the_trace_leaves_the_product_alone() {
    let directory = fixture();
    let (plain, _) = run(directory.path(), &["scan", ".", "--format", "json"]);
    let (traced, stderr) = run(
        directory.path(),
        &["scan", ".", "--format", "json", "--trace", "json"],
    );
    assert_eq!(
        plain, traced,
        "asking for a trace changed the document on standard output"
    );
    serde_json::from_str::<serde_json::Value>(&traced).expect("the product is still one document");
    assert!(
        stderr.contains("\"event\""),
        "the trace did not reach standard error:\n{stderr}"
    );
}

#[test]
fn every_recorded_event_is_reached_by_a_fixture() {
    let directory = fixture();
    let (_, stderr) = run(
        directory.path(),
        &["diff", ".", "--quiet", "--trace", "json"],
    );
    let mut seen: Vec<String> = stderr
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let value: serde_json::Value =
                serde_json::from_str(line).unwrap_or_else(|_| panic!("not a JSON line: {line}"));
            value["event"]
                .as_str()
                .expect("every event is tagged")
                .to_owned()
        })
        .collect();
    seen.sort_unstable();
    seen.dedup();
    let mut expected: Vec<String> = [
        "config-resolved",
        "file-detected",
        "file-skipped",
        "comment-decided",
        "edit-planned",
        "file-summary",
    ]
    .iter()
    .map(|name| (*name).to_owned())
    .collect();
    expected.sort_unstable();
    assert_eq!(
        seen, expected,
        "the fixture no longer reaches every kind of trace event"
    );
}

#[test]
fn quiet_makes_every_error_line_an_event() {
    let directory = fixture();
    let (_, stderr) = run(
        directory.path(),
        &["check", ".", "--quiet", "--trace", "json"],
    );
    for line in stderr.lines().filter(|line| !line.trim().is_empty()) {
        serde_json::from_str::<serde_json::Value>(line)
            .unwrap_or_else(|_| panic!("`--quiet --trace json` wrote a non-event line: {line}"));
    }
}

#[test]
fn the_human_trace_names_the_evidence_for_a_language() {
    let directory = fixture();
    let (_, stderr) = run(directory.path(), &["check", ".", "--trace", "human"]);
    assert!(
        stderr.contains("sample.rs: rust/standard by extension"),
        "the trace did not say how the language was chosen:\n{stderr}"
    );
}

#[test]
fn selftest_checks_the_embedded_corpus_and_accounts_for_what_it_skips() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let output = common::isolated(binary())
        .env("XDG_CONFIG_HOME", no_user_config())
        .current_dir(directory.path())
        .env("PATH", test_path())
        .args(["selftest", "--format", "json"])
        .output()
        .expect("the binary runs");
    assert_eq!(
        output.status.code(),
        Some(0),
        "selftest failed:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the report is one JSON document");
    assert_eq!(report["failures"].as_array().expect("failures").len(), 0);
    let cases = report["cases"].as_u64().expect("a case count");
    let checked = report["checked"].as_u64().expect("a checked count");
    let out_of_reach = report["out_of_reach"].as_u64().expect("a skipped count");
    assert_eq!(
        checked + out_of_reach,
        cases,
        "every case is either checked or accounted for as out of reach"
    );
    assert!(
        checked > 100,
        "selftest checked only {checked} cases, so the corpus did not reach the binary"
    );
}

#[test]
fn a_concentrated_report_says_where_the_findings_are() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    for (name, count) in [("many.rs", 12), ("few.rs", 4)] {
        let mut source = String::new();
        for index in 0..count {
            source.push_str(&format!("/// doc {index}\npub fn f{index}() {{}}\n"));
        }
        std::fs::write(directory.path().join(name), source).expect("the fixture is writable");
    }
    let (_, stderr) = run(directory.path(), &["check", ".", "--policy", "standard"]);
    assert!(
        stderr.contains("where they are: many.rs 12, few.rs 4"),
        "the summary did not rank the files:\n{stderr}"
    );
}

#[test]
fn a_run_whose_findings_one_policy_keeps_is_told_so() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    for index in 0..6 {
        std::fs::write(
            directory.path().join(format!("f{index}.rs")),
            format!("// SPDX-License-Identifier: MIT\n/// doc {index}\npub fn f{index}() {{}}\n"),
        )
        .expect("the fixture is writable");
    }
    let (_, stderr) = run(directory.path(), &["check", ".", "--policy", "standard"]);
    assert!(
        stderr.contains("every one of these is a kind `--policy conservative` keeps"),
        "the summary did not name the policy that keeps every kind found:\n{stderr}"
    );
}

#[test]
fn a_run_no_policy_answers_is_not_offered_a_way_to_silence_it() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    for index in 0..6 {
        std::fs::write(
            directory.path().join(format!("f{index}.rs")),
            format!("// ordinary {index}\n/* block {index} */\npub fn f{index}() {{}}\n"),
        )
        .expect("the fixture is writable");
    }
    let (_, stderr) = run(directory.path(), &["check", "."]);
    assert!(
        stderr.contains("where they are:"),
        "the summary did not say where the findings are:\n{stderr}"
    );
    assert!(
        !stderr.contains("--keep-kind"),
        "the summary offered the flag that would silence it:\n{stderr}"
    );
    assert!(
        !stderr.contains("would make this run clean"),
        "the summary offered a way to a green run:\n{stderr}"
    );
}

#[test]
fn a_short_report_gets_no_summary_of_itself() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(
        directory.path().join("small.rs"),
        b"// one\n// two\nfn main() {}\n",
    )
    .expect("the fixture is writable");
    let (_, stderr) = run(directory.path(), &["check", "."]);
    assert!(
        !stderr.contains("where they are"),
        "a two-finding run summarised itself:\n{stderr}"
    );
}

#[test]
fn fix_verifies_the_bytes_it_is_about_to_write() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(
        directory.path().join("edge.rs"),
        br#"fn main() {
    let s = "// not a comment";
    let joined = 7/*x*/+ 8;
    let negate = -/*x*/-9_i32;
    let _ = (s, joined, negate); // trailing
}
"#,
    )
    .expect("the fixture is writable");
    let (stdout, stderr) = run(directory.path(), &["fix", "."]);
    assert!(
        !stderr.contains("defect in OComment"),
        "the rewrite failed its own check:\n{stderr}"
    );
    assert!(stdout.contains("fixed edge.rs"), "{stdout}");
    let rewritten =
        std::fs::read_to_string(directory.path().join("edge.rs")).expect("the file was written");
    assert!(
        rewritten.contains(r#""// not a comment""#),
        "the string lost its contents:\n{rewritten}"
    );
    assert!(
        rewritten.contains("- -9_i32"),
        "the two minus signs joined:\n{rewritten}"
    );
    let (_, second) = run(directory.path(), &["check", "."]);
    assert!(
        second.contains("No removable comments"),
        "the rewrite was not a fixed point:\n{second}"
    );
}

#[test]
fn a_ledger_fails_when_a_count_rises_and_when_it_falls() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n\n[ratchet]\nledger = \".ledger\"\n",
    )
    .expect("the fixture is writable");
    std::fs::write(
        directory.path().join("a.rs"),
        b"// one\n// two\nfn main() {}\n",
    )
    .expect("the fixture is writable");

    let (_, recorded) = run(directory.path(), &["ratchet", "--update"]);
    assert!(recorded.contains("Recorded 2 comment(s)"), "{recorded}");
    let (_, agreed) = run(directory.path(), &["ratchet"]);
    assert!(agreed.contains("matches its ledger"), "{agreed}");

    std::fs::write(
        directory.path().join("a.rs"),
        b"// one\n// two\n// three\nfn main() {}\n",
    )
    .expect("the fixture is writable");
    let grew = common::isolated(binary())
        .env("XDG_CONFIG_HOME", no_user_config())
        .current_dir(directory.path())
        .env("PATH", test_path())
        .args(["ratchet"])
        .output()
        .expect("the binary runs");
    assert_eq!(grew.status.code(), Some(1), "a risen count did not fail");
    assert!(
        String::from_utf8_lossy(&grew.stdout).contains("3 removable, and the ledger allows 2"),
        "{}",
        String::from_utf8_lossy(&grew.stdout)
    );

    std::fs::write(directory.path().join("a.rs"), b"fn main() {}\n")
        .expect("the fixture is writable");
    let shrank = common::isolated(binary())
        .env("XDG_CONFIG_HOME", no_user_config())
        .current_dir(directory.path())
        .env("PATH", test_path())
        .args(["ratchet"])
        .output()
        .expect("the binary runs");
    assert_eq!(shrank.status.code(), Some(1), "a fallen count did not fail");
    assert!(
        String::from_utf8_lossy(&shrank.stdout).contains("in the ledger, and not in the tree"),
        "{}",
        String::from_utf8_lossy(&shrank.stdout)
    );
}
