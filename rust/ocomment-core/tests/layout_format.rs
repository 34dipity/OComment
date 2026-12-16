//! What a removal leaves behind, measured against a real formatter.

use ocomment_core::{Language, Layout, Policy, ScanOptions, TransformOptions, transform};
use std::{
    io::Write,
    process::{Command, Stdio},
};

struct Formatter {
    name: &'static str,
    program: &'static str,
    arguments: &'static [&'static str],
    language: Language,
    fixtures: &'static [(&'static str, &'static str)],
}

const FORMATTERS: [Formatter; 2] = [
    Formatter {
        name: "gofmt",
        program: "gofmt",
        arguments: &[],
        language: Language::Go,
        fixtures: &[
            (
                "above an item",
                "package main\n\n// a remark\nfunc a() {}\n",
            ),
            (
                "beside code",
                "package main\n\nfunc a() int {\n\tx := 1 // a remark\n\treturn x\n}\n",
            ),
            (
                "between items",
                "package main\n\nfunc a() {}\n\n// a remark\n\nfunc b() {}\n",
            ),
            (
                "inside a block",
                "package main\n\nfunc a() {\n\t// a remark\n\tprintln(\"x\")\n}\n",
            ),
            (
                "a run of them",
                "package main\n\n// one\n// two\n// three\nfunc a() {}\n",
            ),
            (
                "a block comment",
                "package main\n\n/*\nA remark that runs on.\n*/\nfunc a() {}\n",
            ),
        ],
    },
    Formatter {
        name: "rustfmt",
        program: "rustfmt",
        arguments: &["--emit", "stdout", "--edition", "2021", "--quiet"],
        language: Language::Rust,
        fixtures: &[
            ("above an item", "// a remark\nfn a() {}\n"),
            (
                "beside code",
                "fn a() -> i32 {\n    let x = 1; // a remark\n    x\n}\n",
            ),
            ("between items", "fn a() {}\n\n// a remark\n\nfn b() {}\n"),
            (
                "inside a block",
                "fn a() {\n    // a remark\n    println!(\"x\");\n}\n",
            ),
            ("a run of them", "// one\n// two\n// three\nfn a() {}\n"),
            (
                "inside an expression",
                "fn a() -> i32 {\n    1 + /* a remark */ 2\n}\n",
            ),
            (
                "a block comment",
                "/*\nA remark that runs on.\n*/\nfn a() {}\n",
            ),
        ],
    },
];

fn formatted(formatter: &Formatter, source: &str) -> Option<String> {
    let mut child = Command::new(formatter.program)
        .args(formatter.arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    child
        .stdin
        .as_mut()
        .expect("a piped standard input")
        .write_all(source.as_bytes())
        .ok()?;
    let output = child.wait_with_output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn available(formatter: &Formatter) -> bool {
    Command::new(formatter.program)
        .arg("--help")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

#[test]
fn only_compact_leaves_a_formatter_nothing_to_do() {
    let required = std::env::var_os("OCOMMENT_REQUIRE_FORMATTERS").is_some();
    let mut measured = 0usize;
    let mut wrong = Vec::new();
    for formatter in &FORMATTERS {
        if !available(formatter) {
            assert!(
                !required,
                "{} is not installed and OCOMMENT_REQUIRE_FORMATTERS is set",
                formatter.name
            );
            continue;
        }
        for (position, source) in formatter.fixtures.iter().copied() {
            let normal = formatted(formatter, source).unwrap_or_else(|| {
                panic!(
                    "{}: the fixture `{position}` is not valid input",
                    formatter.name
                )
            });
            assert_eq!(
                normal, source,
                "{}: the fixture `{position}` is not already in normal form",
                formatter.name
            );
            for layout in Layout::ALL {
                let result = transform(
                    source.as_bytes(),
                    formatter.language,
                    TransformOptions {
                        scan: ScanOptions {
                            policy: Policy::All,
                            ..Default::default()
                        },
                        layout,
                    },
                );
                assert!(
                    result.report.valid,
                    "{}: {position} did not scan",
                    formatter.name
                );
                let stripped = String::from_utf8_lossy(&result.output).into_owned();
                measured += 1;
                let conformed =
                    formatted(formatter, &stripped).is_some_and(|normal| normal == stripped);
                let expected = layout == Layout::Compact;
                if conformed != expected {
                    wrong.push(format!(
                        "{} / {layout} / {position}: {}\n{}",
                        formatter.name,
                        if expected {
                            "a removal left bytes the formatter would rewrite, which is a \
                             caller's `gofmt -l` failing on a diff OComment produced"
                        } else {
                            "this layout is documented as keeping line numbers or columns \
                             and therefore as leaving a formatter something to do; it no \
                             longer does, so what it promises has changed"
                        },
                        indent(&stripped)
                    ));
                }
            }
        }
    }
    assert!(
        measured > 0 || !required,
        "no formatter was reachable, so nothing was measured"
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|line| format!("    |{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}
