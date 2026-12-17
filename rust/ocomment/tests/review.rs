//! The two formats a reader decides from, pinned byte for byte.

#[path = "common/agent.rs"]
mod agent;
mod common;

use agent::{assert_no_commands, suggested_command};

use std::{path::Path, process::Output};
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

fn no_user_config() -> &'static std::path::Path {
    static EMPTY: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    EMPTY
        .get_or_init(|| tempfile::tempdir().expect("a temporary directory"))
        .path()
}

fn run(directory: &Path, arguments: &[&str]) -> Output {
    common::isolated(binary())
        .env("XDG_CONFIG_HOME", no_user_config())
        .current_dir(directory)
        .env("PATH", test_path())
        .env_remove("NO_COLOR")
        .args(arguments)
        .output()
        .expect("the binary runs")
}

fn project() -> TempDir {
    let directory = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(directory.path().join(".ocomment.toml"), b"version = 1\n")
        .expect("the fixture is writable");
    std::fs::create_dir(directory.path().join("src")).expect("the fixture is writable");
    std::fs::write(
        directory.path().join("src/budget.rs"),
        b"use std::time::Duration;\n\
          \n\
          // The retry budget is per connection, not per request, because the\n\
          // server counts attempts against the socket it sees.\n\
          pub struct Budget {\n\
          \x20   remaining: u32,\n\
          }\n\
          \n\
          // TODO: make this configurable\n\
          const DEFAULT: u32 = 3;\n\
          \n\
          impl Budget {\n\
          \x20   /// A fresh budget.\n\
          \x20   pub fn new() -> Self {\n\
          \x20       Self { remaining: DEFAULT } // start full\n\
          \x20   }\n\
          }\n\
          \n\
          fn backoff(attempt: u32) -> Duration {\n\
          \x20   // self.remaining = 0;\n\
          \x20   Duration::from_millis(100 << attempt)\n\
          }\n",
    )
    .expect("the fixture is writable");
    directory
}

const REVIEW: &str = r#"
  NO  5 comments in 1 file · 1 file scanned · policy conservative

  DECIDE  make it a documentation comment                 2 comments
    src/budget.rs:3-4
      - // The retry budget is per connection, not per request, because the
      - // server counts attempts against the socket it sees.
      + /// The retry budget is per connection, not per request, because the
      + /// server counts attempts against the socket it sees.
        pub struct Budget {
    or keep them  [policy.allow]
                  tags = ["NOTE"]

  DECIDE  do what it promises, or delete it                1 comment
    src/budget.rs:9
      - // TODO: make this configurable
    or keep them  [policy.allow]
                  tags = ["TODO"]

  DECIDE  move it above the code, or drop it               1 comment
    src/budget.rs:15
      -         Self { remaining: DEFAULT } // start full
    or keep them  [policy.allow]
                  trailing = true

  DECIDE  delete it — the history has the code             1 comment
    src/budget.rs:20
      -     // self.remaining = 0;

  ALLOWED 1 comment this run did not report; `--explain` names the rule that kept each

  ──────────────────────────────────────────────────────────────────────
   Review 5 removal candidates before applying changes.

"#;

const AGENT: &str = r#"# ocomment: 5 comments to answer for in 1 of 1 file scanned, policy conservative.
# Every line starts with a marker. DECIDE opens one question, asked of each
# FINDING under it, and only you can answer it. TIDY opens one this tool has
# already answered and is offering to write; TIDY-ALL applies every one of
# them and removes nothing. A FINDING names a path and the first and last line
# of one comment, which may span several, and the column when the comment does
# not open its line. `-` is what is there now, `+` what would replace it, `=`
# the code the comment is about. KEEP names a file and `|` the setting that
# would stop the question being asked. BROKEN is a file that did not parse.
# The argv lines are commands, ready to run.

DECIDE make it a documentation comment | 2 comments
FINDING src/budget.rs:3-4
- // The retry budget is per connection, not per request, because the
- // server counts attempts against the socket it sees.
+ /// The retry budget is per connection, not per request, because the
+ /// server counts attempts against the socket it sees.
= pub struct Budget {
KEEP .ocomment.toml
| [policy.allow]
| tags = ["NOTE"]

DECIDE do what it promises, or delete it | 1 comment
FINDING src/budget.rs:9
- // TODO: make this configurable
KEEP .ocomment.toml
| [policy.allow]
| tags = ["TODO"]

DECIDE move it above the code, or drop it | 1 comment
FINDING src/budget.rs:15:37
-         Self { remaining: DEFAULT } // start full
KEEP .ocomment.toml
| [policy.allow]
| trailing = true

DECIDE delete it — the history has the code | 1 comment
FINDING src/budget.rs:20
-     // self.remaining = 0;

# rule: policy `conservative` removes line and block comments.
RECHECK ["ocomment","check","--","src/budget.rs"]
REMOVE-ALL ["ocomment","fix","--","src/budget.rs"] removes 5 comments, including any above that were worth keeping
"#;

fn long_summary() -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n[style]\nwrap = \"sentence\"\n",
    )
    .unwrap();
    std::fs::write(
        directory.path().join("summary.rs"),
        format!(
            "/// Short summary. {}\npub fn example() {{}}\n",
            "x".repeat(186)
        ),
    )
    .unwrap();
    directory
}

#[test]
fn summary_decisions_stop_checks_without_changing_source() {
    let directory = long_summary();
    let path = directory.path();
    let file = path.join("summary.rs");
    let original = std::fs::read(&file).unwrap();
    for args in [
        &["check", "summary.rs"][..],
        &["fix", "--tidy", "summary.rs"],
        &["fix", "summary.rs"],
    ] {
        let output = run(path, args);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert_eq!(std::fs::read(&file).unwrap(), original);
    }
    for operation in ["scan", "diff"] {
        let output = run(path, &[operation, "summary.rs"]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
    }
}

#[test]
fn summary_review_only_stops_a_split_the_documentation_limit_allows() {
    let directory = long_summary();
    let path = directory.path();
    let file = path.join("summary.rs");
    let original = std::fs::read(&file).unwrap();
    for (limit, status) in [(1, 0), (2, 1)] {
        std::fs::write(
            path.join(".ocomment.toml"),
            format!("version = 1\n[style]\nwrap = \"sentence\"\n[policy.allow]\nmax_doc_lines = {limit}\n"),
        )
        .unwrap();
        for args in [
            &["check", "summary.rs"][..],
            &["fix", "--tidy", "summary.rs"],
            &["fix", "summary.rs"],
        ] {
            let output = run(path, args);
            assert_eq!(output.status.code(), Some(status), "{output:?}");
            assert_eq!(std::fs::read(&file).unwrap(), original);
        }
    }
}

#[test]
fn summary_review_keeps_automatic_marker_spacing_independent() {
    let directory = long_summary();
    let path = directory.path();
    std::fs::write(
        path.join(".ocomment.toml"),
        b"version = 1\n[style]\nwrap = \"sentence\"\nspace_after_marker = true\n",
    )
    .unwrap();
    let file = path.join("summary.rs");
    let expected = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, expected.replacen("/// ", "///", 1)).unwrap();
    for _ in 0..2 {
        let result = run(path, &["fix", "--tidy", "summary.rs"]);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), expected);
    }
}

#[test]
fn a_summary_warning_asks_for_a_decision_without_offering_a_deletion() {
    let directory = long_summary();
    for args in [
        &["check", "--format", "agent", "summary.rs"][..],
        &["check", "--format", "review", "summary.rs"],
        &["fix", "--tidy", "summary.rs"],
    ] {
        let output = run(directory.path(), args);
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!(output.status.code(), Some(1));
        assert!(
            text.lines()
                .any(|line| line.trim_start().starts_with("DECIDE ")
                    && line.contains("Rust summary")),
            "{text}"
        );
        assert!(text.contains("summary.rs:1"), "{text}");
        assert!(!text.contains("BROKEN summary.rs"), "{text}");
        assert!(!text.contains("  OK  "), "{text}");
        assert!(
            !text.lines().any(|line| line.starts_with("REMOVE-ALL ")),
            "{text}"
        );
    }
}

#[test]
fn fixed_summaries_point_to_the_file_the_writer_opens() {
    let directory = long_summary();
    let root = directory.path();
    let file = root.join("summary.rs");
    let summary = std::fs::read_to_string(&file).unwrap();
    let before = "/// Read the input. Return the value.\npub fn read() {}\n";
    let after = "/// Read the input.\n/// Return the value.\npub fn read() {}\n";
    let tail = "// TODO: review\n/// Ready.\npub fn last() {}\n";
    std::fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[style]\nwrap = \"sentence\"\nspace_after_marker = true\n",
    )
    .unwrap();
    let unspaced = summary.replace("/// Short", "///Short");
    std::fs::write(&file, format!("{before}{unspaced}{tail}")).unwrap();
    let output = run(root, &["fix", "--tidy", "--format", "review", "summary.rs"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        format!("{after}{summary}{tail}")
    );
    assert!(text.contains("summary.rs:4  /// Short summary."), "{text}");
    assert!(text.contains("summary.rs:6  // TODO: review"), "{text}");
    assert!(text.contains("summary.rs:7  /// Ready."), "{text}");
}

#[test]
fn agent_fixes_keep_unanswered_decisions_and_drop_applied_ones() {
    let directory = long_summary();
    let root = directory.path();
    let file = root.join("summary.rs");
    let summary = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        root.join(".ocomment.toml"),
        b"version = 1\n[style]\nwrap = \"sentence\"\nspace_after_marker = true\n",
    )
    .unwrap();
    let summary = summary.replace("/// Short", "///Short");
    let input =
        format!("/// Read input. Return it.\npub fn read() {{}}\n{summary}// TODO: review\n");
    for (args, pending) in [
        (
            &["fix", "--tidy", "--format", "agent", "summary.rs"][..],
            true,
        ),
        (&["fix", "--format", "agent", "summary.rs"], false),
    ] {
        std::fs::write(&file, &input).unwrap();
        let output = run(root, args);
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!(output.status.code(), Some(1), "{text}");
        assert!(
            text.contains("DECIDE choose where the Rust summary ends"),
            "{text}"
        );
        assert!(!text.lines().any(|line| line.starts_with("TIDY")), "{text}");
        assert!(
            text.contains("FINDING summary.rs:4\n- /// Short summary."),
            "{text}"
        );
        assert_eq!(
            text.contains("FINDING summary.rs:6\n- // TODO: review"),
            pending,
            "{text}"
        );
        assert_eq!(
            text.lines().any(|line| line.starts_with("REMOVE-ALL ")),
            pending,
            "{text}"
        );
    }
}

#[test]
fn summary_decisions_starting_beyond_the_preview_survive() {
    let directory = long_summary();
    let root = directory.path();
    let path = root.join("summary.rs");
    let source = std::fs::read_to_string(&path).unwrap();
    for indent in [" ".repeat(80), "\t".repeat(80)] {
        std::fs::write(&path, format!("{indent}{source}")).unwrap();
        let output = run(root, &["check", "--format", "json", "summary.rs"]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let decision = &report["decisions"][0];
        assert_eq!(decision["decision"], "rust-summary", "{report}");
        let finding = &decision["findings"][0];
        assert_eq!(finding["column"], 81);
        assert_eq!(finding["span"]["start"], 80);
        for command in ["check", "fix"] {
            let out = run(root, &[command, "--format", "agent", "summary.rs"]);
            let text = String::from_utf8(out.stdout).unwrap();
            assert_eq!(out.status.code(), Some(1), "{text}");
            assert!(
                text.contains("DECIDE choose where the Rust summary ends"),
                "{text}"
            );
            assert!(text.contains("FINDING summary.rs:1\n"), "{text}");
        }
    }
}

#[test]
fn the_summary_decision_has_no_replacement_or_removal_route() {
    let directory = long_summary();
    let output = run(
        directory.path(),
        &["check", "--format", "json", "summary.rs"],
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let decision = &report["decisions"][0];
    assert_eq!(decision["decision"], "rust-summary", "{report}");
    assert_eq!(decision["comments"], 1);
    assert_eq!(decision["findings"][0]["line"], 1);
    assert!(decision.get("keep_instead").is_none());
    assert!(decision["findings"][0].get("new").is_none());
}

#[test]
fn rust_summary_annotations_distinguish_warnings_from_parse_errors() {
    let directory = long_summary();
    let github = run(
        directory.path(),
        &["check", "--format", "github", "summary.rs"],
    );
    let output = String::from_utf8_lossy(&github.stdout);
    assert!(
        output.contains("::warning file=summary.rs,line=1,col=1,title=rust-summary::"),
        "{output}"
    );
    let sarif = run(
        directory.path(),
        &["check", "--format", "sarif", "summary.rs"],
    );
    let log: serde_json::Value = serde_json::from_slice(&sarif.stdout).unwrap();
    let results = log["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["level"], "warning");
    assert_eq!(results[0]["ruleId"], "rust-summary");
    std::fs::write(directory.path().join("broken.rs"), b"/*").unwrap();
    let github = run(
        directory.path(),
        &["check", "--format", "github", "broken.rs"],
    );
    let output = String::from_utf8_lossy(&github.stdout);
    assert!(output.contains("::error file=broken.rs,"), "{output}");
}

#[test]
fn a_summary_decision_counts_as_a_finding_without_counting_as_an_edit() {
    let directory = long_summary();
    for args in [
        &["check", "--summary", "counts.json", "summary.rs"][..],
        &["fix", "--tidy", "--summary", "counts.json", "summary.rs"],
    ] {
        let output = run(directory.path(), args);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let bytes = std::fs::read(directory.path().join("counts.json")).unwrap();
        let counts: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(counts["files_with_findings"], 1, "{counts}");
        assert_eq!(counts["files_changed"], 0);
        assert_eq!(counts["invalid_files"], 0);
        assert_eq!(counts["removable_comments"], 0);
        assert_eq!(counts["kept_comments"], 1);
        let summary = String::from_utf8_lossy(&output.stderr);
        assert!(summary.contains("1 Rust summary"), "{summary}");
        assert!(!summary.contains("Run `ocomment fix`"), "{summary}");
    }
}

#[test]
fn decisions_use_the_same_line_breaks_as_diagnostics() {
    let directory = long_summary();
    let file = directory.path().join("summary.rs");
    let summary = std::fs::read_to_string(&file).unwrap();
    for newline in ["\n", "\r\n", "\r"] {
        let prefix = format!("fn a() {{}}{newline}fn b() {{}}\n");
        let note = "// TODO: check";
        let source = format!("{prefix}{note}\n{summary}");
        std::fs::write(&file, &source).unwrap();
        let result = run(
            directory.path(),
            &["check", "--format", "json", "summary.rs"],
        );
        assert_eq!(result.status.code(), Some(1));
        let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        let groups = report["decisions"].as_array().unwrap();
        for (name, line, beginning) in [
            ("promise", 3, note),
            ("rust-summary", 4, "/// Short summary."),
        ] {
            let decision = groups
                .iter()
                .find(|group| group["decision"] == name)
                .unwrap_or_else(|| panic!("{groups:?}"));
            let finding = &decision["findings"][0];
            assert_eq!(finding["line"], line);
            assert_eq!(finding["end_line"], line);
            assert_eq!(finding["column"], 1);
            assert!(
                finding["old"][0].as_str().unwrap().starts_with(beginning),
                "{finding}"
            );
            assert_eq!(finding["span"]["start"], source.find(beginning).unwrap());
        }
    }
}

#[test]
fn a_comment_beyond_the_preview_keeps_its_decision() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("example.rs");
    let cases = [
        (" ".repeat(80), "// TODO: check", "promise"),
        ("\t".repeat(80), "// check", "explains-the-item-below"),
        (
            format!("let name = \"{}\"; ", "字".repeat(70)),
            "// check",
            "beside-code",
        ),
        ("\tfn f() {} ".to_owned(), "// TODO: check", "promise"),
    ];
    for (prefix, comment, expected) in cases {
        let source = format!("{prefix}{comment}\npub fn example() {{}}\n");
        std::fs::write(&file, &source).unwrap();
        let output = run(
            directory.path(),
            &["check", "--format", "json", "example.rs"],
        );
        assert_eq!(output.status.code(), Some(1));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let token = &json["files"][0]["report"]["comments"][0];
        assert_eq!(token["disposition"]["action"], "remove");
        let group = &json["decisions"][0];
        assert_eq!(group["decision"], expected, "{json}");
        let finding = &group["findings"][0];
        assert_eq!(finding["line"], 1);
        assert_eq!(finding["end_line"], 1);
        assert_eq!(finding["column"], prefix.len() + 1);
        assert_eq!(finding["span"], token["span"]);
        assert_eq!(finding["span"]["start"], prefix.len());
        assert_eq!(finding["span"]["end"], prefix.len() + comment.len());
    }
}

#[test]
fn a_label_after_a_block_cannot_supply_its_promise_tag() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("labels.c");
    for (content, expected) in [
        ("/* */TODO: for (;;) {}", false),
        ("/* TODO: stop */ for (;;) {}", true),
    ] {
        std::fs::write(&file, format!("void f(void) {{\n{content}\n}}\n")).unwrap();
        let output = run(directory.path(), &["check", "--format", "json", "labels.c"]);
        assert_eq!(output.status.code(), Some(1));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let group = &json["decisions"][0];
        assert_eq!(group["decision"] == "promise", expected, "{group}");
        assert_eq!(group["findings"][0]["line"], 2);
    }
}

#[test]
fn blocks_sharing_a_line_with_code_keep_their_own_decision() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("items.rs");
    for block in ["/* explain */", "/* explain\n   the type */"] {
        let code = format!("{block} pub struct Item;\n/* next */\npub fn next() {{}}\n");
        std::fs::write(&file, &code).unwrap();
        let output = run(directory.path(), &["check", "--format", "json", "items.rs"]);
        assert_eq!(output.status.code(), Some(1));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let groups = json["decisions"].as_array().unwrap();
        let first = groups
            .iter()
            .find(|group| group["findings"][0]["span"]["start"] == 0)
            .unwrap();
        assert_eq!(first["decision"], "among-statements", "{groups:?}");
        let finding = &first["findings"][0];
        assert_eq!(finding["span"]["end"], block.len());
        assert!(finding.get("new").is_none());
        assert_eq!(groups.len(), 2);
    }
}

#[test]
fn documentation_hints_do_not_replace_block_delimiters_with_line_markers() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("items.rs");
    for block in ["/* explain */", "/* explain\n   the type */"] {
        std::fs::write(&file, format!("{block}\nstruct Item;\n")).unwrap();
        let output = run(directory.path(), &["check", "--format", "json", "items.rs"]);
        assert_eq!(output.status.code(), Some(1));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let group = &json["decisions"][0];
        assert_eq!(group["decision"], "explains-the-item-below");
        let finding = &group["findings"][0];
        assert!(finding.get("new").is_none(), "{finding}");
        assert_eq!(finding["span"]["end"], block.len());
    }
}

#[test]
fn promise_tags_use_the_block_text_from_the_scanner() {
    let directory = tempfile::tempdir().unwrap();
    for (name, token) in [
        ("proof.v", "(* TODO: verify *)"),
        ("guide.thy", "(* TODO: verify *)"),
        ("logic.tla", "(* TODO: verify *)"),
        ("model.hs", "{- TODO: verify -}"),
        ("proof.agda", "{- TODO: verify -}"),
        ("proof.idr", "{- TODO: verify -}"),
        ("proof.lean", "/- TODO: verify -/"),
        ("task.ml", "(* TODO: verify *)"),
        ("task.lua", "--[=[ TODO: verify ]=]"),
        ("task.acl2", "#| TODO: verify |#"),
        ("task.cmake", "#[=[ TODO: verify ]=]"),
        ("task.ps1", "<# TODO: verify #>"),
    ] {
        std::fs::write(directory.path().join(name), token).unwrap();
        let output = run(directory.path(), &["check", "--format", "json", name]);
        assert_eq!(output.status.code(), Some(1), "{name}");
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let group = &json["decisions"][0];
        assert_eq!(group["decision"], "promise", "{name}: {group}");
        assert_eq!(group["findings"][0]["span"]["end"], token.len());
        assert_eq!(
            group["keep_instead"]["add"],
            "[policy.allow]\ntags = [\"TODO\"]"
        );
    }
}

#[test]
fn a_line_break_ends_a_promise_tag_in_a_block() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("block.rs");
    for newline in ["\n", "\r\n", "\r"] {
        let token = format!("/* TODO{newline}   finish */");
        std::fs::write(&file, &token).unwrap();
        let output = run(directory.path(), &["check", "--format", "json", "block.rs"]);
        assert_eq!(output.status.code(), Some(1));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let group = &json["decisions"][0];
        assert_eq!(group["decision"], "promise", "{token:?}: {group}");
        assert_eq!(group["findings"][0]["end_line"], 2);
        assert_eq!(group["findings"][0]["span"]["end"], token.len());
    }
}

#[test]
fn long_prefixes_leave_the_comment_visible_in_bounded_excerpts() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("wide.rs");
    let note = "// check \u{1b}[2J\u{202e} output";
    for prefix in [
        " ".repeat(80),
        "\t".repeat(9),
        format!("let language = \"{}\"; ", "日".repeat(44)),
    ] {
        std::fs::write(&file, format!("{prefix}{note}\npub fn f() {{}}\n")).unwrap();
        for format in ["json", "agent", "review"] {
            let result = run(
                directory.path(),
                &["check", "--format", format, "--color", "never", "wide.rs"],
            );
            let text = String::from_utf8(result.stdout).unwrap();
            assert_eq!(result.status.code(), Some(1), "{text}");
            let text = if format == "json" {
                let json: serde_json::Value = serde_json::from_str(&text).unwrap();
                let finding = &json["decisions"][0]["findings"][0];
                ["old", "new"]
                    .iter()
                    .filter_map(|key| finding[*key][0].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                text
            };
            assert!(text.contains("… // check �[2J� output"), "{text}");
            assert!(!text.contains(['\u{1b}', '\u{202e}']), "{text}");
            if prefix.trim().is_empty() {
                assert!(text.contains("… /// check �[2J� output"), "{text}");
            }
        }
    }
}

#[test]
fn edited_lines_and_their_subjects_keep_visible_text_after_indentation() {
    let directory = long_summary();
    let file = directory.path().join("summary.rs");
    for indent in [" ".repeat(80), "\t".repeat(9)] {
        let before = format!("{indent}/// Read input. Return it.\npub fn read() {{}}\n");
        let tail = format!("{indent}// describe\n{indent}pub fn example() {{}}\n");
        std::fs::write(&file, format!("{before}{tail}")).unwrap();
        let output = run(
            directory.path(),
            &["check", "--format", "json", "summary.rs"],
        );
        assert_eq!(output.status.code(), Some(1));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let groups = json["decisions"].as_array().unwrap();
        let finding = |name: &str| {
            &groups
                .iter()
                .find(|group| group["decision"] == name)
                .unwrap()["findings"][0]
        };
        let wrap = finding("wrap");
        assert_eq!(
            wrap["old"],
            serde_json::json!(["… /// Read input. Return it."])
        );
        assert_eq!(
            wrap["new"],
            serde_json::json!(["… /// Read input.", "… /// Return it."])
        );
        let comment = finding("explains-the-item-below");
        assert_eq!(comment["line"], 3);
        assert_eq!(comment["subject"], "… pub fn example() {}");
        for format in ["agent", "review"] {
            std::fs::write(&file, format!("{before}{tail}")).unwrap();
            let output = run(
                directory.path(),
                &["fix", "--tidy", "--format", format, "summary.rs"],
            );
            assert_eq!(output.status.code(), Some(1));
            let text = String::from_utf8(output.stdout).unwrap();
            assert!(text.contains("summary.rs:4"), "{text}");
            assert!(text.contains("// describe"), "{text}");
            let after = format!(
                "{indent}/// Read input.\n{indent}/// Return it.\npub fn read() {{}}\n{tail}"
            );
            assert_eq!(std::fs::read_to_string(&file).unwrap(), after);
        }
    }
}

#[test]
fn the_review_report_is_the_one_recorded_here() {
    let directory = project();
    let output = run(
        directory.path(),
        &[
            "check",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), REVIEW);
}

#[test]
fn the_agent_distinguishes_documentation_limits_from_ordinary_limits() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join(".ocomment.toml"),
        b"version = 1\n[policy]\nmode = \"legal\"\n[policy.allow]\nmax_lines = 1\nmax_doc_lines = 1\n",
    )
    .unwrap();
    std::fs::write(
        directory.path().join("demo.go"),
        b"package demo\n// A returns one.\n// It never fails.\nfunc A() int { return 1 }\n\n// first\n// second\n// third\n",
    )
    .unwrap();
    let output = run(directory.path(), &["check", "--format", "agent", "demo.go"]);
    assert_eq!(output.status.code(), Some(1));
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(report.contains("max_doc_lines = 2"), "{report}");
    assert!(
        report.contains("at most 1 line of documentation"),
        "{report}"
    );
    assert!(report.contains("max_lines = 3"), "{report}");
    assert!(
        report.contains("shorten the documentation to 1 line"),
        "{report}"
    );
}

#[test]
fn keep_routes_use_the_longest_counted_run_across_mixed_markers() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join(".ocomment.toml");
    let settings =
        "version = 1\n[policy]\nmode = \"conservative\"\n[policy.allow]\ntags = [\"NOTE\"]\n";
    std::fs::write(
        &config,
        format!("{settings}max_lines = 1\nmax_doc_lines = 1\n"),
    )
    .unwrap();
    std::fs::write(
        directory.path().join("demo.rs"),
        b"/// First.\n/** Second. */\nfn f() {}\n\
          /// Third.\n/** Fourth. */\n/// Fifth.\nfn g() {}\n\
          // NOTE: Sixth.\n/* NOTE: Seventh. */\nfn h() {}\n",
    )
    .unwrap();
    for format in ["agent", "review", "json"] {
        let output = run(directory.path(), &["check", "--format", format, "demo.rs"]);
        assert_eq!(output.status.code(), Some(1));
        let report = String::from_utf8_lossy(&output.stdout);
        assert!(report.contains("max_doc_lines = 3"), "{format}: {report}");
        assert!(report.contains("max_lines = 2"), "{format}: {report}");
    }
    std::fs::write(
        config,
        format!("{settings}max_lines = 2\nmax_doc_lines = 3\n"),
    )
    .unwrap();
    let output = run(directory.path(), &["check", "demo.rs"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

fn repeat_command(root: &Path, command: &[String]) -> Output {
    let arguments: Vec<_> = command[1..].iter().map(String::as_str).collect();
    run(root, &arguments)
}

#[test]
fn agent_commands_keep_the_original_file_selection() {
    let directory = project();
    let root = directory.path();
    let filename = "-selected file.rs";
    let other = root.join("src/budget.rs");
    let original = std::fs::read(&other).unwrap();
    std::fs::write(root.join(filename), "// remove\nfn f() {}\n").unwrap();
    let output = run(root, &["check", "--format", "agent", "--", filename]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    let fix = suggested_command(&report, "REMOVE-ALL ");
    let result = repeat_command(root, &fix);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(std::fs::read(&other).unwrap(), original);
    assert_eq!(
        std::fs::read(root.join(filename)).unwrap(),
        b"\nfn f() {}\n"
    );
    let check = suggested_command(&report, "RECHECK ");
    assert!(repeat_command(root, &check).status.success());
}

fn git(root: &Path, arguments: &[&str]) -> Vec<u8> {
    let output = common::isolated("git")
        .current_dir(root)
        .args(arguments)
        .output()
        .expect("Git runs");
    assert!(output.status.success(), "{arguments:?}: {output:?}");
    output.stdout
}

#[test]
fn agent_commands_respect_the_index_and_unstaged_edits() {
    let directory = project();
    let root = directory.path();
    git(root, &["init", "-q", "-b", "main"]);
    let path = root.join("selected file.rs");
    let working = b"fn a() {} // staged\nfn b() {} // unstaged\n";
    let other = std::fs::read(root.join("src/budget.rs")).unwrap();
    std::fs::write(&path, "fn a() {} // staged\n").unwrap();
    git(root, &["add", "--", "selected file.rs", "src/budget.rs"]);
    std::fs::write(&path, working).unwrap();
    let output = run(
        root,
        &[
            "check",
            "--format",
            "agent",
            "--staged",
            "--index-only",
            "selected file.rs",
        ],
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    let result = repeat_command(root, &suggested_command(&report, "REMOVE-ALL "));
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert_eq!(std::fs::read(&path).unwrap(), working);
    assert_eq!(git(root, &["show", ":selected file.rs"]), b"fn a() {} \n");
    assert_eq!(git(root, &["show", ":src/budget.rs"]), other);
    assert_eq!(std::fs::read(root.join("src/budget.rs")).unwrap(), other);
    let check = suggested_command(&report, "RECHECK ");
    assert!(repeat_command(root, &check).status.success());
}

#[test]
fn agent_commands_respect_the_comparison_base() {
    let directory = project();
    let root = directory.path();
    git(root, &["init", "-q", "-b", "main"]);
    let path = root.join("src/changed.rs");
    let other = root.join("src/budget.rs");
    let original = std::fs::read(&other).unwrap();
    std::fs::write(&path, "fn f() {}\n").unwrap();
    git(root, &["add", "src"]);
    git(
        root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-qm",
            "base",
        ],
    );
    std::fs::write(&path, "// remove\nfn f() {}\n").unwrap();
    let output = run(
        root,
        &["check", "--format", "agent", "--base", "HEAD", "src"],
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    let result = repeat_command(root, &suggested_command(&report, "REMOVE-ALL "));
    assert!(result.status.success(), "{result:?}");
    assert_eq!(std::fs::read(&other).unwrap(), original);
    assert_eq!(std::fs::read(path).unwrap(), b"\nfn f() {}\n");
    let check = suggested_command(&report, "RECHECK ");
    assert!(repeat_command(root, &check).status.success());
}

#[test]
fn agent_commands_reuse_the_style_configuration_without_writing_a_summary() {
    let directory = project();
    let root = directory.path();
    let path = root.join("selected.rs");
    std::fs::write(
        root.join("style rules.toml"),
        "version = 1\n[style]\nspace_after_marker = true\n",
    )
    .unwrap();
    std::fs::write(&path, "///Note.\npub fn f() {}\n").unwrap();
    let output = run(
        root,
        &[
            "check",
            "--format",
            "agent",
            "--config",
            "style rules.toml",
            "--summary",
            "counts.json",
            "selected.rs",
        ],
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    let counts = root.join("counts.json");
    std::fs::remove_file(&counts).unwrap();
    let check = suggested_command(&report, "RECHECK ");
    assert_eq!(repeat_command(root, &check).status.code(), Some(1));
    let result = repeat_command(root, &suggested_command(&report, "TIDY-ALL "));
    assert!(result.status.success(), "{result:?}");
    assert_eq!(std::fs::read(path).unwrap(), b"/// Note.\npub fn f() {}\n");
    assert!(repeat_command(root, &check).status.success());
    assert!(!counts.exists());
}

#[test]
fn agent_commands_keep_the_language_and_removal_policy() {
    let directory = project();
    let root = directory.path();
    let path = root.join("snippet");
    std::fs::write(&path, "/// Remove.\n// keep\npub fn f() {}\n").unwrap();
    let options = [
        "--policy=all",
        "--layout=compact",
        "--language=rust",
        "--dialect=standard",
        "--keep-kind=line,block",
        "--remove-kind=doc-line,doc-block",
        "--include-generated",
        "--deny-skipped=unreadable,unknown-language",
        "--force-invalid",
        "--force-protected",
    ];
    let mut arguments = vec!["check", "--format", "agent"];
    arguments.extend(options);
    arguments.push("snippet");
    let output = run(root, &arguments);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    let fix = suggested_command(&report, "REMOVE-ALL ");
    let check = suggested_command(&report, "RECHECK ");
    for command in [&check, &fix] {
        assert!(
            command[2..].starts_with(&options.map(String::from)),
            "{command:?}"
        );
    }
    let result = repeat_command(root, &fix);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(std::fs::read(path).unwrap(), b"// keep\npub fn f() {}\n");
    assert!(repeat_command(root, &check).status.success());
}

#[cfg(unix)]
#[test]
fn agent_commands_escape_control_characters_without_changing_the_path() {
    let directory = project();
    let root = directory.path();
    let name = "two  spaces\"\\\n\u{85}\u{2028}\u{202e}.rs";
    let path = root.join(name);
    std::fs::write(&path, "fn f() {} // remove\n").unwrap();
    let output = run(root, &["check", "--format", "agent", "--", name]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(
        !report.contains(['\u{85}', '\u{2028}', '\u{202e}']),
        "{report:?}"
    );
    let fix = suggested_command(&report, "REMOVE-ALL ");
    assert_eq!(fix, ["ocomment", "fix", "--", name]);
    let result = repeat_command(root, &fix);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(std::fs::read(path).unwrap(), b"fn f() {} \n");
}

fn assert_findings_without_commands(output: &Output) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = std::str::from_utf8(&output.stdout).unwrap();
    assert!(report.contains("FINDING "), "{report}");
    assert_no_commands(report);
}

#[test]
fn agent_commands_require_disk_input_even_when_a_buffer_is_clean() {
    let directory = project();
    let output = run(
        directory.path(),
        &[
            "check",
            "--format",
            "agent",
            "--language",
            "rust",
            "src/budget.rs",
            "-",
        ],
    );
    assert_findings_without_commands(&output);
}

#[cfg(unix)]
#[test]
fn agent_commands_require_lossless_path_arguments() {
    use std::os::unix::ffi::OsStrExt;
    let directory = project();
    let root = directory.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "src"]);
    let output = common::isolated(binary())
        .env("XDG_CONFIG_HOME", no_user_config())
        .env("PATH", test_path())
        .current_dir(root)
        .args(["check", "--staged", "--format", "agent", "src/budget.rs"])
        .arg(std::ffi::OsStr::from_bytes(b"invalid\xff.rs"))
        .output()
        .expect("the binary runs");
    assert_findings_without_commands(&output);
}

#[test]
fn the_agent_guide_quotes_the_cli_output() {
    let guide = include_str!("../../../docs/agents.md").replace("\r\n", "\n");
    let summary = long_summary();
    let output = run(
        summary.path(),
        &["check", "--format", "agent", "summary.rs"],
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let warning = String::from_utf8(output.stdout).unwrap();
    for (marker, report) in [
        ("DECIDE do what it promises", AGENT),
        (
            "DECIDE choose where the Rust summary ends",
            warning.as_str(),
        ),
        ("RECHECK ", AGENT),
    ] {
        let excerpt = guide
            .split("```text\n")
            .skip(1)
            .find(|block| block.starts_with(marker))
            .and_then(|block| block.split_once("\n```"))
            .map(|(excerpt, _)| excerpt)
            .unwrap_or_else(|| panic!("missing {marker} in the guide"));
        assert!(report.contains(&format!("\n{excerpt}\n")), "{excerpt}");
    }
}

#[test]
fn agent_commands_never_compete_with_an_unscoped_style_instruction() {
    let directory = project();
    let root = directory.path();
    std::fs::write(
        root.join(".ocomment.toml"),
        "version = 1\n[style]\nspace_after_marker = true\n",
    )
    .unwrap();
    std::fs::write(root.join("selected.rs"), "///Note.\npub fn f() {}\n").unwrap();
    let run_report = |format| {
        let output = run(root, &["check", "--format", format, "selected.rs"]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let structured: serde_json::Value = serde_json::from_str(&run_report("json")).unwrap();
    let instruction = structured["decisions"][0]["instruction"].as_str().unwrap();
    let report = run_report("agent");
    assert!(report.contains(&format!("TIDY {instruction}")), "{report}");
    assert!(!instruction.contains("ocomment fix"), "{instruction}");
    assert_eq!(
        suggested_command(&report, "TIDY-ALL "),
        ["ocomment", "fix", "--tidy", "--", "selected.rs"]
    );
}

#[test]
fn a_review_of_the_index_or_a_buffer_omits_working_tree_commands() {
    let directory = project();
    let root = directory.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "src"]);
    for args in [
        &["check", "--staged"][..],
        &["check", "--language", "rust", "src/budget.rs", "-"],
    ] {
        let output = run(root, args);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        for bytes in [&output.stdout, &output.stderr] {
            let text = String::from_utf8_lossy(bytes);
            assert!(!text.contains("ocomment fix"), "{args:?}: {text}");
        }
    }
}

#[test]
fn report_examples_match_the_selected_file_and_settings() {
    let guide = include_str!("../../../docs/reports.md").replace("\r\n", "\n");
    let directory = project();
    for format in ["review", "human", "agent", "json"] {
        let output = run(
            directory.path(),
            &["check", "--format", format, "src/budget.rs"],
        );
        assert_eq!(output.status.code(), Some(1), "{format}: {output:?}");
        let report = String::from_utf8(output.stdout).unwrap();
        let command = format!("$ ocomment check --format {format} src/budget.rs\n");
        if format == "json" {
            let document: serde_json::Value = serde_json::from_str(&report).unwrap();
            let sample = guide
                .split("```json\n")
                .skip(1)
                .filter_map(|block| block.split_once("\n```"))
                .map(|(code, _)| serde_json::from_str::<serde_json::Value>(code).unwrap())
                .find(|value| value["decision"] == "explains-the-item-below")
                .unwrap();
            assert_eq!(sample, document["decisions"][0]);
        } else {
            let (_, rest) = guide
                .split_once(&command)
                .unwrap_or_else(|| panic!("missing {command}"));
            let (excerpt, _) = rest.split_once("\n```").unwrap();
            assert!(!excerpt.trim().is_empty());
            assert!(report.contains(excerpt), "{format}: {excerpt}");
        }
    }
}

#[test]
fn the_agent_report_is_the_one_recorded_here() {
    let directory = project();
    let output = run(
        directory.path(),
        &["check", "--format", "agent", "src/budget.rs"],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), AGENT);
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "",
        "a machine format wrote to standard error"
    );
}

#[test]
fn the_default_format_is_the_one_a_reader_decides_from() {
    let directory = project();
    let piped = run(
        directory.path(),
        &[
            "check",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    let named = run(
        directory.path(),
        &[
            "check",
            "--format",
            "review",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    assert_eq!(
        String::from_utf8_lossy(&piped.stdout),
        String::from_utf8_lossy(&named.stdout),
        "the default through a pipe is not the format it names"
    );
}

#[test]
fn the_line_per_finding_stream_is_still_reachable() {
    let directory = project();
    let output = run(
        directory.path(),
        &["check", "--format", "human", "src/budget.rs"],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("src/budget.rs:3:1: removable line comment:"),
        "the grep-able stream changed shape:\n{stdout}"
    );
    assert_eq!(stdout.lines().count(), 5, "one line per finding:\n{stdout}");
}

#[test]
fn a_fix_says_what_it_left_behind() {
    let directory = project();
    let output = run(
        directory.path(),
        &[
            "fix",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "\n  OK  5 comments removed from 1 file · 1 file scanned\n\
         \n  KEPT    1 comment, still in the files\n    \
         src/budget.rs:13  /// A fresh budget.\n\n"
    );
    assert!(
        !String::from_utf8_lossy(&output.stdout).contains("DECIDE"),
        "a fix asked again for decisions it had already answered"
    );
}

#[test]
fn the_summary_is_written_whichever_format_wrote_the_report() {
    let directory = project();
    for format in ["human", "review", "agent"] {
        let output = run(
            directory.path(),
            &["check", "--format", format, "src/budget.rs"],
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        let expected = format != "agent";
        assert_eq!(
            stderr.contains("Found 5 removable comments in 1 file"),
            expected,
            "`--format {format}` wrote the wrong commentary:\n{stderr}"
        );
    }
}

#[test]
fn a_report_too_large_to_read_becomes_one_to_navigate() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(directory.path().join(".ocomment.toml"), b"version = 1\n")
        .expect("the fixture is writable");
    let mut crowded = String::new();
    for index in 0..40 {
        crowded.push_str(&format!("let value{index} = {index}; // a note\n"));
    }
    std::fs::write(directory.path().join("crowded.rs"), crowded.as_bytes())
        .expect("the fixture is writable");
    std::fs::write(directory.path().join("quiet.rs"), b"let a = 1; // one\n")
        .expect("the fixture is writable");

    let output = run(
        directory.path(),
        &["check", "--color", "never", "--hyperlinks", "never", "."],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.lines().count() < 30,
        "41 findings printed in full:\n{stdout}"
    );
    assert!(
        stdout.contains("crowded.rs") && stdout.contains("40"),
        "the report does not say where they are:\n{stdout}"
    );
    assert!(
        stdout.contains("Start with crowded.rs") && !stdout.contains("ocomment check crowded.rs"),
        "the report does not say where to start:\n{stdout}"
    );
    assert!(
        stdout.contains("41 comments"),
        "the headline lost the total:\n{stdout}"
    );
}

#[test]
fn a_report_small_enough_to_read_stays_one_to_read() {
    let directory = project();
    let output = run(
        directory.path(),
        &[
            "check",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("more file") && !stdout.contains("in full"),
        "a five-finding report was summarised:\n{stdout}"
    );
}

#[test]
fn explain_names_the_rule_under_each_finding() {
    let directory = project();
    let output = run(
        directory.path(),
        &[
            "check",
            "--explain",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("removed: policy `conservative` removes ordinary comments"),
        "the rule that decided a finding is not under it:\n{stdout}"
    );
    let plain = run(
        directory.path(),
        &[
            "check",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    assert_ne!(
        stdout,
        String::from_utf8_lossy(&plain.stdout),
        "`--explain` was accepted and changed nothing"
    );
}

#[test]
fn explain_turns_the_allowed_count_into_the_list() {
    let directory = project();
    let output = run(
        directory.path(),
        &[
            "check",
            "--explain",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("ALLOWED 1 comment this run did not report"),
        "{stdout}"
    );
    assert!(
        stdout.contains("src/budget.rs:13  /// A fresh budget."),
        "the kept comment is not named:\n{stdout}"
    );
    assert!(
        stdout.contains("kept: policy conservative protects documentation comments"),
        "the rule that kept it is not given:\n{stdout}"
    );
}

#[test]
fn a_policy_stricter_than_the_kind_is_a_decision_about_the_policy() {
    let directory = project();
    let output = run(
        directory.path(),
        &[
            "check",
            "--policy",
            "all",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("keep `doc-line` comments with `conservative`"),
        "a doc comment removed by `all` got advice about where it sits:\n{stdout}"
    );
    assert!(
        stdout.contains("[policy]") && stdout.contains("mode = \"conservative\""),
        "the way to keep it is not the policy that keeps it:\n{stdout}"
    );

    let default = run(
        directory.path(),
        &[
            "check",
            "--color",
            "never",
            "--hyperlinks",
            "never",
            "src/budget.rs",
        ],
    );
    assert!(
        !String::from_utf8_lossy(&default.stdout).contains("mean to remove them"),
        "the default policy reached a decision that is only about a stricter one"
    );
}

#[test]
fn a_headline_counts_what_was_read_and_not_what_was_passed_over() {
    let directory = project();
    for index in 0..5 {
        std::fs::write(
            directory.path().join(format!("data{index}.parquet")),
            b"not source\n",
        )
        .expect("the fixture is writable");
    }

    let review = run(directory.path(), &["check", "."]);
    let headline = String::from_utf8_lossy(&review.stdout)
        .lines()
        .find(|line| line.contains("scanned"))
        .expect("the headline says what was scanned")
        .to_owned();
    assert!(
        headline.contains("2 of 7 files scanned"),
        "the headline counted the files it skipped as files it scanned:\n{headline}"
    );

    let agent = run(directory.path(), &["check", ".", "--format", "agent"]);
    let first = String::from_utf8_lossy(&agent.stdout)
        .lines()
        .next()
        .expect("the agent report opens with its counts")
        .to_owned();
    assert!(
        first.contains("of 2 files scanned") && first.contains("5 files reached and not read"),
        "the agent headline does not separate what was read from what was not:\n{first}"
    );

    let coverage = run(directory.path(), &["coverage", "."]);
    assert!(
        String::from_utf8_lossy(&coverage.stdout).contains("2 of 7 files scanned"),
        "`coverage` and the headline disagree about the same run"
    );
}

#[test]
fn every_report_says_which_reader_answered() {
    let directory = project();
    std::fs::write(
        directory.path().join(".gitignore"),
        b"# The second pattern is not redundant: the first has an inner slash.\n/target\n",
    )
    .expect("the fixture is writable");

    let scan = run(directory.path(), &["scan", ".", "--format", "json"]);
    let document: serde_json::Value =
        serde_json::from_slice(&scan.stdout).expect("the report parses as JSON");
    let ignored = document["files"]
        .as_array()
        .expect("a file array")
        .iter()
        .find(|file| file["path"] == ".gitignore")
        .expect("the profile read the file");
    assert_eq!(
        ignored["language"], "unknown",
        "no built-in language claims this file, and saying otherwise would be the lie the other way"
    );
    assert_eq!(
        ignored["read_by"],
        serde_json::json!({ "kind": "profile", "name": "hash-line" }),
        "the report does not say what read a file it read in full:\n{ignored}"
    );

    let coverage =
        String::from_utf8_lossy(&run(directory.path(), &["coverage", "."]).stdout).into_owned();
    assert!(
        coverage.contains("read by the `hash-line` profile"),
        "`coverage` counts a profile-read file as scanned without saying so:\n{coverage}"
    );
    assert!(
        coverage.contains("read by a built-in language"),
        "the readers are only legible beside each other:\n{coverage}"
    );

    let profiles =
        String::from_utf8_lossy(&run(directory.path(), &["profiles"]).stdout).into_owned();
    assert!(
        profiles.contains("hash-line\tbundled\t") && profiles.contains(".gitignore"),
        "`ocomment profiles` does not say this build can read the file:\n{profiles}"
    );
    assert!(
        !profiles.contains("\tconfigured\t"),
        "a shipped profile is reported as one this project declared:\n{profiles}"
    );
}

#[test]
fn explain_asks_about_the_comment_the_finding_was_built_from() {
    let directory = project();
    std::fs::write(
        directory.path().join("a.js"),
        b"let x = 1; /* eslint-disable-line no-x */ /* plain prose */\n",
    )
    .expect("the fixture is writable");
    let output = run(
        directory.path(),
        &["check", "--policy", "all", "--explain", "a.js"],
    );
    let report = String::from_utf8_lossy(&output.stdout).into_owned();
    let reasons: Vec<&str> = report
        .lines()
        .filter(|line| line.trim_start().starts_with("removed:"))
        .collect();
    assert_eq!(
        reasons.len(),
        2,
        "the fixture is meant to produce one finding per comment:\n{report}"
    );
    assert!(
        reasons[0].contains("`directive`"),
        "the directive was not explained as one:\n{report}"
    );
    assert!(
        reasons[1].contains("`block`"),
        "the plain comment was explained as the directive beside it:\n{report}"
    );
}
